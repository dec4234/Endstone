//! The compiled density functions of vanilla 26.3 (`DensitySampler`) and the compiler that makes
//! them (`DensityFunctionCompiler`).
//!
//! Before it compiles a function, vanilla changes the tree:
//!
//! 1. It replaces each reference with the registry value, and each `cache` with one shared
//!    cache for each input (equal inputs share a cache, also between different functions).
//! 2. `SliceUniformAxes`: where a function does not depend on an axis that its parent depends on,
//!    it puts the function in a `slice` at coordinate 0 of that axis. In the volume path, the
//!    function then samples a smaller volume and copies the values.
//!
//! Then each type gives a sampler. Some types have special samplers when an operand is a constant
//! (for example `x - c` is `x + (-c)`). Each sampler has a point path (`sample`) and a volume path
//! (`sample_volume`), and the two paths can give different float bits. Each sampler here has the
//! operations of the vanilla sampler in the same order.
//!
//! A `SamplerContext` with caches (the context of a `NoiseChunk`) keeps the last volume and the
//! last point of each cache. A point that is in the last volume of a cache gets the volume value.

use super::density::{Axis, BinaryOp, DensityFunction as Df, Registry, UnaryOp, is_zero};
use super::interval::Interval;
use super::noise::{BlendedNoiseSettings, DensityVolume, NoiseStack, ShiftKind, SmearedFbm, clamp, floor, java_max, java_min, lerp, lerp3};
use super::noises::NoiseDefinition;
use super::seed::{BLENDED_NOISE_SEED, GenerationSeeds};
use super::spline::CubicSpline;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// A cache after the compiler made its input sampler.
pub struct PreparedCache {
	pub id: usize,
	pub range: Interval,
	pub axes: u8,
	pub input: Sampler,
}

impl PartialEq for PreparedCache {
	fn eq(&self, other: &Self) -> bool {
		self.id == other.id
	}
}

impl fmt::Debug for PreparedCache {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "PreparedCache({})", self.id)
	}
}

/// The noise of a noise sampler: a `NormalNoise` stack, or the smeared stack of the blended noise.
#[derive(Debug)]
pub enum NoiseSource {
	Normal(NoiseStack),
	Smeared(SmearedFbm),
}

impl NoiseSource {
	fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		match self {
			NoiseSource::Normal(n) => n.get(x, y, z),
			NoiseSource::Smeared(n) => n.get(x, y, z),
		}
	}

	fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz_scale: f64, y_scale: f64, amplitude: f32) {
		match self {
			NoiseSource::Normal(n) => n.add_to_volume(buffer, volume, xz_scale, y_scale, amplitude),
			NoiseSource::Smeared(n) => n.add_to_volume(buffer, volume, xz_scale, y_scale, amplitude),
		}
	}
}

type B = Box<Sampler>;

/// A compiled density function.
#[derive(Debug)]
pub enum Sampler {
	Constant(f32),
	Add(B, B),
	ConstAdd(B, f32),
	Sub(B, B),
	ConstSub(f32, B),
	Mul(B, B),
	ConstMul(B, f32),
	Div(B, B),
	ConstDiv(f32, B),
	/// The left, the right, and the minimum of the right range.
	Min(B, B, f32),
	/// The left, the right, and the maximum of the right range.
	Max(B, B, f32),
	ConstMin(B, f32),
	ConstMax(B, f32),
	Unary(UnaryOp, B),
	Clamp(B, f32, f32),
	Lerp(B, B, B),
	LerpConstFirst(B, f32, B),
	LerpConstSecond(B, B, f32),
	/// `GradientFunction.ClampedSampler`.
	Gradient {
		axis: Axis,
		from_coordinate: i32,
		min_coordinate: i32,
		max_coordinate: i32,
		from_value: f32,
		coordinate_factor: f32,
	},
	RangeChoice {
		input: B,
		min_inclusive: f32,
		max_exclusive: f32,
		when_in_range: B,
		when_out_of_range: B,
	},
	RangeChoiceConst {
		input: B,
		min_inclusive: f32,
		max_exclusive: f32,
		when_in_range: f32,
		when_out_of_range: f32,
	},
	IntervalSelect {
		input: B,
		thresholds: Vec<f32>,
		samplers: Vec<Sampler>,
	},
	IntervalSelectSingle {
		input: B,
		threshold: f32,
		below: B,
		above: B,
	},
	/// The spline with each coordinate as an index into `coordinates`.
	Spline {
		spline: CubicSpline<usize>,
		coordinates: Vec<Sampler>,
	},
	/// `NoiseFunction.Sampler`.
	Noise {
		noise: Arc<NoiseSource>,
		xz_scale: f64,
		y_scale: f64,
	},
	/// `NoiseFunction.ShiftedXzSampler` (`shift_y` is `None`) and `ShiftedXyzSampler`.
	ShiftedNoise {
		shift_x: B,
		shift_y: Option<B>,
		shift_z: B,
		noise: Arc<NoiseSource>,
		xz_scale: f64,
		y_scale: f64,
	},
	/// The sampler of `ShiftNoiseFunction.ShiftB`.
	ShiftB(Arc<NoiseSource>),
	/// `FindTopSurfaceFunction.Sampler` (the compiler puts it in a Y slice).
	FindTopSurface {
		density: B,
		upper_bound: B,
		lower_bound: i32,
		cell_height: i32,
	},
	/// `CachingDensitySampler`.
	Cache(Arc<PreparedCache>),
	Interpolated {
		input: B,
		cell_size_xz: i32,
		cell_size_y: i32,
		cell_size_xz_inv: f32,
		cell_size_y_inv: f32,
	},
	/// `SliceFunction.XSampler`, `YSampler`, `ZSampler`, and `XzSampler`.
	SliceX(B, i32),
	SliceY(B, i32),
	SliceZ(B, i32),
	SliceXz(B, i32, i32),
}

/// `SamplerContext`: the caches of the samplers. A context without caches computes each value.
#[derive(Debug, Default)]
pub struct SamplerContext {
	cells: Option<Vec<CacheCell>>,
}

#[derive(Debug)]
struct CacheCell {
	volume: Option<DensityVolume>,
	buffer: Vec<f32>,
	value_key: i64,
	value: f32,
}

impl Default for CacheCell {
	fn default() -> Self {
		Self {
			volume: None,
			buffer: Vec::new(),
			value_key: 0,
			value: f32::NAN,
		}
	}
}

/// A zeroed buffer of the volume path. The buffers of the nodes are as large as the volume (98,304
/// values for a chunk), so each thread keeps the memory of the buffers that it dropped and gives
/// it to the next buffers. The values do not change.
struct Buffer(Vec<f32>);

/// The largest number of free buffers that one thread keeps.
const MAX_FREE_BUFFERS: usize = 64;

thread_local! {
	static FREE_BUFFERS: std::cell::RefCell<Vec<Vec<f32>>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl Buffer {
	/// A buffer of `size` zeros.
	fn zeroed(size: usize) -> Self {
		let mut buffer = FREE_BUFFERS.try_with(|free| free.borrow_mut().pop()).ok().flatten().unwrap_or_default();
		buffer.clear();
		buffer.resize(size, 0.0);
		Self(buffer)
	}
}

impl Drop for Buffer {
	fn drop(&mut self) {
		let buffer = std::mem::take(&mut self.0);
		// After the thread-local storage is gone (at the end of the thread), the memory is freed.
		let _ = FREE_BUFFERS.try_with(|free| {
			let mut free = free.borrow_mut();
			if free.len() < MAX_FREE_BUFFERS {
				free.push(buffer);
			}
		});
	}
}

impl std::ops::Deref for Buffer {
	type Target = [f32];

	fn deref(&self) -> &[f32] {
		&self.0
	}
}

impl std::ops::DerefMut for Buffer {
	fn deref_mut(&mut self) -> &mut [f32] {
		&mut self.0
	}
}

/// `BlockPos.asLong`.
fn block_pos_key(x: i32, y: i32, z: i32) -> i64 {
	((x as i64 & 0x3FF_FFFF) << 38) | ((z as i64 & 0x3FF_FFFF) << 12) | (y as i64 & 0xFFF)
}

impl SamplerContext {
	/// `SamplerContext.EMPTY_UNCACHED`: the context of `sampleBlockValueUncached`.
	pub fn uncached() -> Self {
		Self {
			cells: None,
		}
	}

	/// A context with caches, as a `NoiseChunk` makes it.
	pub fn cached() -> Self {
		Self {
			cells: Some(Vec::new()),
		}
	}

	fn cell(&mut self, id: usize) -> Option<&mut CacheCell> {
		let cells = self.cells.as_mut()?;
		if id >= cells.len() {
			cells.resize_with(id + 1, CacheCell::default);
		}
		Some(&mut cells[id])
	}

	/// `sampleVolumeCached`.
	fn sample_volume_cached(&mut self, id: usize, input: &Sampler, out: &mut [f32], volume: &DensityVolume) {
		let Some(cell) = self.cell(id) else {
			input.sample_volume(self, out, volume);
			return;
		};
		if cell.volume.as_ref() != Some(volume) {
			// Use the memory of the old buffer again.
			cell.volume = None;
			let mut buffer = std::mem::take(&mut cell.buffer);
			buffer.clear();
			buffer.resize(volume.size(), 0.0);
			input.sample_volume(self, &mut buffer, volume);
			let cell = self.cell(id).expect("a cached context");
			cell.volume = Some(*volume);
			cell.buffer = buffer;
		}
		let cell = self.cell(id).expect("a cached context");
		out.copy_from_slice(&cell.buffer);
	}

	/// `sampleValueCached`: the last point, then the last volume, then the input.
	fn sample_value_cached(&mut self, id: usize, input: &Sampler, x: i32, y: i32, z: i32) -> f32 {
		let Some(cell) = self.cell(id) else {
			return input.sample(self, x, y, z);
		};
		let key = block_pos_key(x, y, z);
		if cell.value_key == key && !cell.value.is_nan() {
			return cell.value;
		}
		if let Some(volume) = &cell.volume
			&& let Some(index) = volume.index_of_block(x, y, z)
		{
			return cell.buffer[index];
		}
		let value = input.sample(self, x, y, z);
		let cell = self.cell(id).expect("a cached context");
		cell.value_key = key;
		cell.value = value;
		value
	}
}

/// `Math.floorMod(int, int)` for a positive divisor.
fn floor_mod(value: i32, divisor: i32) -> i32 {
	value.rem_euclid(divisor)
}

/// `Math.floorDiv(int, int)` for a positive divisor.
fn floor_div(value: i32, divisor: i32) -> i32 {
	value.div_euclid(divisor)
}

impl Sampler {
	/// `sampleValue`: the value at one block.
	pub fn sample(&self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32) -> f32 {
		match self {
			Sampler::Constant(value) => *value,
			Sampler::Add(l, r) => l.sample(ctx, x, y, z) + r.sample(ctx, x, y, z),
			Sampler::ConstAdd(l, c) => l.sample(ctx, x, y, z) + c,
			Sampler::Sub(l, r) => l.sample(ctx, x, y, z) - r.sample(ctx, x, y, z),
			Sampler::ConstSub(c, r) => c - r.sample(ctx, x, y, z),
			Sampler::Mul(l, r) => {
				let left = l.sample(ctx, x, y, z);
				if left == 0.0 {
					0.0
				} else {
					left * r.sample(ctx, x, y, z)
				}
			}
			Sampler::ConstMul(l, c) => l.sample(ctx, x, y, z) * c,
			Sampler::Div(l, r) => {
				let left = l.sample(ctx, x, y, z);
				if left == 0.0 {
					0.0
				} else {
					left / r.sample(ctx, x, y, z)
				}
			}
			Sampler::ConstDiv(c, r) => c / r.sample(ctx, x, y, z),
			Sampler::Min(l, r, right_min) => {
				let left = l.sample(ctx, x, y, z);
				if left <= *right_min {
					left
				} else {
					java_min(left, r.sample(ctx, x, y, z))
				}
			}
			Sampler::Max(l, r, right_max) => {
				let left = l.sample(ctx, x, y, z);
				if left >= *right_max {
					left
				} else {
					java_max(left, r.sample(ctx, x, y, z))
				}
			}
			Sampler::ConstMin(l, c) => java_min(l.sample(ctx, x, y, z), *c),
			Sampler::ConstMax(l, c) => java_max(l.sample(ctx, x, y, z), *c),
			Sampler::Unary(op, input) => op.apply(input.sample(ctx, x, y, z)),
			Sampler::Clamp(input, min, max) => clamp(input.sample(ctx, x, y, z), *min, *max),
			Sampler::Lerp(alpha, first, second) => {
				let a = alpha.sample(ctx, x, y, z);
				if a == 0.0 {
					first.sample(ctx, x, y, z)
				} else if a == 1.0 {
					second.sample(ctx, x, y, z)
				} else {
					lerp(a, first.sample(ctx, x, y, z), second.sample(ctx, x, y, z))
				}
			}
			Sampler::LerpConstFirst(alpha, first, second) => {
				let a = alpha.sample(ctx, x, y, z);
				if a == 0.0 {
					*first
				} else if a == 1.0 {
					second.sample(ctx, x, y, z)
				} else {
					lerp(a, *first, second.sample(ctx, x, y, z))
				}
			}
			Sampler::LerpConstSecond(alpha, first, second) => {
				let a = alpha.sample(ctx, x, y, z);
				if a == 0.0 {
					first.sample(ctx, x, y, z)
				} else if a == 1.0 {
					*second
				} else {
					lerp(a, first.sample(ctx, x, y, z), *second)
				}
			}
			Sampler::Gradient {
				axis,
				..
			} => self.gradient(axis.choose(x, y, z)),
			Sampler::RangeChoice {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => {
				let value = input.sample(ctx, x, y, z);
				if value >= *min_inclusive && value < *max_exclusive {
					when_in_range.sample(ctx, x, y, z)
				} else {
					when_out_of_range.sample(ctx, x, y, z)
				}
			}
			Sampler::RangeChoiceConst {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => {
				let value = input.sample(ctx, x, y, z);
				if value >= *min_inclusive && value < *max_exclusive {
					*when_in_range
				} else {
					*when_out_of_range
				}
			}
			Sampler::IntervalSelect {
				input,
				thresholds,
				samplers,
			} => {
				let value = input.sample(ctx, x, y, z);
				samplers[select_interval(thresholds, samplers.len(), value)].sample(ctx, x, y, z)
			}
			Sampler::IntervalSelectSingle {
				input,
				threshold,
				below,
				above,
			} => {
				if input.sample(ctx, x, y, z) < *threshold {
					below.sample(ctx, x, y, z)
				} else {
					above.sample(ctx, x, y, z)
				}
			}
			Sampler::Spline {
				spline,
				coordinates,
			} => {
				// `PointSplineInput`: each coordinate once for the point.
				let mut cached = vec![f32::NAN; coordinates.len()];
				spline.sample(&mut |&i| {
					if cached[i].is_nan() {
						cached[i] = coordinates[i].sample(ctx, x, y, z);
					}
					cached[i]
				})
			}
			Sampler::Noise {
				noise,
				xz_scale,
				y_scale,
			} => noise.get(x as f64 * xz_scale, y as f64 * y_scale, z as f64 * xz_scale),
			Sampler::ShiftedNoise {
				shift_x,
				shift_y,
				shift_z,
				noise,
				xz_scale,
				y_scale,
			} => {
				let nx = x as f64 * xz_scale + shift_x.sample(ctx, x, y, z) as f64;
				let ny = match shift_y {
					Some(shift) => y as f64 * y_scale + shift.sample(ctx, x, y, z) as f64,
					None => y as f64 * y_scale,
				};
				let nz = z as f64 * xz_scale + shift_z.sample(ctx, x, y, z) as f64;
				noise.get(nx, ny, nz)
			}
			Sampler::ShiftB(noise) => noise.get(z as f64 * 0.25, x as f64 * 0.25, 0.0) * 4.0,
			Sampler::FindTopSurface {
				upper_bound,
				..
			} => {
				let upper = upper_bound.sample(ctx, x, y, z);
				self.find_surface(ctx, x, z, upper) as f32
			}
			Sampler::Cache(prepared) => ctx.sample_value_cached(prepared.id, &prepared.input, x, y, z),
			Sampler::Interpolated {
				input,
				cell_size_xz,
				cell_size_y,
				..
			} => {
				let (cxz, cy) = (*cell_size_xz, *cell_size_y);
				let (x_in, y_in, z_in) = (floor_mod(x, cxz), floor_mod(y, cy), floor_mod(z, cxz));
				if x_in == 0 && y_in == 0 && z_in == 0 {
					return input.sample(ctx, x, y, z);
				}
				let volume = DensityVolume::with_steps(2, 2, 2, x - x_in, y - y_in, z - z_in, cxz, cy, cxz);
				let mut b = Buffer::zeroed(volume.size());
				input.sample_volume(ctx, &mut b, &volume);
				let v = |ix, iy, iz| b[volume.index(ix, iy, iz)];
				lerp3(
					x_in as f32 / cxz as f32,
					y_in as f32 / cy as f32,
					z_in as f32 / cxz as f32,
					v(0, 0, 0),
					v(1, 0, 0),
					v(0, 1, 0),
					v(1, 1, 0),
					v(0, 0, 1),
					v(1, 0, 1),
					v(0, 1, 1),
					v(1, 1, 1),
				)
			}
			Sampler::SliceX(input, sx) => input.sample(ctx, *sx, y, z),
			Sampler::SliceY(input, sy) => input.sample(ctx, x, *sy, z),
			Sampler::SliceZ(input, sz) => input.sample(ctx, x, y, *sz),
			Sampler::SliceXz(input, sx, sz) => input.sample(ctx, *sx, y, *sz),
		}
	}

	/// `ClampedSampler.compute`.
	fn gradient(&self, coordinate: i32) -> f32 {
		let Sampler::Gradient {
			from_coordinate,
			min_coordinate,
			max_coordinate,
			from_value,
			coordinate_factor,
			..
		} = self
		else {
			unreachable!("a gradient sampler")
		};
		let relative = coordinate.clamp(*min_coordinate, *max_coordinate) - from_coordinate;
		from_value + relative as f32 * coordinate_factor
	}

	/// `FindTopSurfaceFunction.Sampler.findSurfaceFrom`: the highest Y of the cell grid at or below
	/// the upper bound where the density is above 0, or the lower bound.
	fn find_surface(&self, ctx: &mut SamplerContext, x: i32, z: i32, upper_bound: f32) -> i32 {
		let Sampler::FindTopSurface {
			density,
			lower_bound,
			cell_height,
			..
		} = self
		else {
			unreachable!("a find_top_surface sampler")
		};
		let top = floor((upper_bound / *cell_height as f32) as f64).wrapping_mul(*cell_height);
		if top <= *lower_bound {
			return *lower_bound;
		}
		let mut probe = top;
		while probe >= *lower_bound {
			if density.sample(ctx, x, probe, z) > 0.0 {
				return probe;
			}
			probe -= cell_height;
		}
		*lower_bound
	}

	/// `sampleVolume`: the values at each block of `volume`, in the buffer order of `DensityVolume`.
	pub fn sample_volume(&self, ctx: &mut SamplerContext, out: &mut [f32], volume: &DensityVolume) {
		debug_assert_eq!(out.len(), volume.size());
		let size = volume.size();
		let other = |ctx: &mut SamplerContext, s: &Sampler| {
			let mut b = Buffer::zeroed(size);
			s.sample_volume(ctx, &mut b, volume);
			b
		};
		match self {
			Sampler::Constant(value) => out.fill(*value),
			Sampler::Add(l, r) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, r)| *o += *r);
			}
			Sampler::ConstAdd(l, c) => {
				l.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o += c);
			}
			Sampler::Sub(l, r) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, r)| *o += -*r);
			}
			Sampler::ConstSub(c, r) => {
				r.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o = c - *o);
			}
			Sampler::Mul(l, r) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, r)| *o *= *r);
			}
			Sampler::ConstMul(l, c) => {
				l.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o *= c);
			}
			Sampler::Div(l, r) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, r)| *o /= *r);
			}
			Sampler::ConstDiv(c, r) => {
				r.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o = c / *o);
			}
			Sampler::Min(l, r, _) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, &r)| {
					if r < *o {
						*o = r;
					}
				});
			}
			Sampler::Max(l, r, _) => {
				l.sample_volume(ctx, out, volume);
				let r = other(ctx, r);
				out.iter_mut().zip(r.iter()).for_each(|(o, &r)| {
					if r > *o {
						*o = r;
					}
				});
			}
			Sampler::ConstMin(l, c) => {
				l.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| {
					if *c < *o {
						*o = *c;
					}
				});
			}
			Sampler::ConstMax(l, c) => {
				l.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| {
					if *c > *o {
						*o = *c;
					}
				});
			}
			Sampler::Unary(op, input) => {
				input.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o = op.apply(*o));
			}
			Sampler::Clamp(input, min, max) => {
				input.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| *o = clamp(*o, *min, *max));
			}
			Sampler::Lerp(alpha, first, second) => {
				alpha.sample_volume(ctx, out, volume);
				let f = other(ctx, first);
				let s = other(ctx, second);
				for i in 0..size {
					out[i] = lerp_value(out[i], f[i], s[i]);
				}
			}
			Sampler::LerpConstFirst(alpha, first, second) => {
				alpha.sample_volume(ctx, out, volume);
				let s = other(ctx, second);
				for i in 0..size {
					out[i] = lerp_value(out[i], *first, s[i]);
				}
			}
			Sampler::LerpConstSecond(alpha, first, second) => {
				alpha.sample_volume(ctx, out, volume);
				let f = other(ctx, first);
				for i in 0..size {
					out[i] = lerp_value(out[i], f[i], *second);
				}
			}
			Sampler::Gradient {
				axis,
				..
			} => match axis {
				Axis::X => {
					for ix in 0..volume.size_x {
						let value = self.gradient(volume.block_x(ix));
						for iz in 0..volume.size_z {
							let start = volume.index(ix, 0, iz);
							out[start..start + volume.size_y as usize].fill(value);
						}
					}
				}
				Axis::Y => {
					for iy in 0..volume.size_y {
						let value = self.gradient(volume.block_y(iy));
						for iz in 0..volume.size_z {
							for ix in 0..volume.size_x {
								out[volume.index(ix, iy, iz)] = value;
							}
						}
					}
				}
				Axis::Z => {
					for iz in 0..volume.size_z {
						let value = self.gradient(volume.block_z(iz));
						let start = volume.index(0, 0, iz);
						out[start..start + (volume.size_x * volume.size_y) as usize].fill(value);
					}
				}
			},
			Sampler::RangeChoice {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => {
				when_in_range.sample_volume(ctx, out, volume);
				let input = other(ctx, input);
				let outside = other(ctx, when_out_of_range);
				for i in 0..size {
					// A NaN input is out of range, as in vanilla.
					let in_range = input[i] >= *min_inclusive && input[i] < *max_exclusive;
					if !in_range {
						out[i] = outside[i];
					}
				}
			}
			Sampler::RangeChoiceConst {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => {
				input.sample_volume(ctx, out, volume);
				out.iter_mut().for_each(|o| {
					*o = if *o >= *min_inclusive && *o < *max_exclusive {
						*when_in_range
					} else {
						*when_out_of_range
					}
				});
			}
			Sampler::IntervalSelect {
				input,
				thresholds,
				samplers,
			} => {
				input.sample_volume(ctx, out, volume);
				let buffers: Vec<Buffer> = samplers.iter().map(|s| other(ctx, s)).collect();
				for i in 0..size {
					out[i] = buffers[select_interval(thresholds, samplers.len(), out[i])][i];
				}
			}
			Sampler::IntervalSelectSingle {
				input,
				threshold,
				below,
				above,
			} => {
				input.sample_volume(ctx, out, volume);
				let b = other(ctx, below);
				let a = other(ctx, above);
				for i in 0..size {
					out[i] = if out[i] < *threshold {
						b[i]
					} else {
						a[i]
					};
				}
			}
			Sampler::Spline {
				spline,
				coordinates,
			} => {
				// `BufferSplineInput`: each coordinate fills its volume when the spline first needs it.
				let mut buffers: Vec<Option<Buffer>> = (0..coordinates.len()).map(|_| None).collect();
				for (i, o) in out.iter_mut().enumerate() {
					*o = spline.sample(&mut |&c| {
						if buffers[c].is_none() {
							buffers[c] = Some(other(ctx, &coordinates[c]));
						}
						buffers[c].as_ref().expect("a filled coordinate")[i]
					});
				}
			}
			Sampler::Noise {
				noise,
				xz_scale,
				y_scale,
			} => {
				out.fill(0.0);
				noise.add_to_volume(out, volume, *xz_scale, *y_scale, 1.0);
			}
			Sampler::ShiftedNoise {
				shift_x,
				shift_y,
				shift_z,
				noise,
				xz_scale,
				y_scale,
			} => {
				shift_x.sample_volume(ctx, out, volume);
				let sy = shift_y.as_ref().map(|s| other(ctx, s));
				let sz = other(ctx, shift_z);
				let mut index = 0;
				for iz in 0..volume.size_z {
					let base_z = volume.block_z(iz) as f64 * xz_scale;
					for ix in 0..volume.size_x {
						let base_x = volume.block_x(ix) as f64 * xz_scale;
						for iy in 0..volume.size_y {
							let nx = base_x + out[index] as f64;
							let ny = match &sy {
								Some(sy) => volume.block_y(iy) as f64 * y_scale + sy[index] as f64,
								None => volume.block_y(iy) as f64 * y_scale,
							};
							let nz = base_z + sz[index] as f64;
							out[index] = noise.get(nx, ny, nz);
							index += 1;
						}
					}
				}
			}
			Sampler::ShiftB(noise) => {
				let transposed = DensityVolume::with_steps(volume.size_z, volume.size_x, 1, volume.min_z, volume.min_x, 0, volume.step_z, volume.step_x, 1);
				let mut plane = Buffer::zeroed(transposed.size());
				noise.add_to_volume(&mut plane, &transposed, 0.25, 0.25, 4.0);
				for iz in 0..volume.size_z {
					for ix in 0..volume.size_x {
						let value = plane[transposed.index(iz, ix, 0)];
						let start = volume.index(ix, 0, iz);
						out[start..start + volume.size_y as usize].fill(value);
					}
				}
			}
			Sampler::FindTopSurface {
				upper_bound,
				..
			} => {
				assert_eq!(volume.size_y, 1, "Cannot sample with sizeY={}", volume.size_y);
				upper_bound.sample_volume(ctx, out, volume);
				let mut index = 0;
				for iz in 0..volume.size_z {
					let z = volume.block_z(iz);
					for ix in 0..volume.size_x {
						let x = volume.block_x(ix);
						out[index] = self.find_surface(ctx, x, z, out[index]) as f32;
						index += 1;
					}
				}
			}
			Sampler::Cache(prepared) => ctx.sample_volume_cached(prepared.id, &prepared.input, out, volume),
			Sampler::Interpolated {
				input,
				cell_size_xz,
				cell_size_y,
				..
			} => {
				let (cxz, cy) = (*cell_size_xz, *cell_size_y);
				let aligned = (volume.step_x == cxz || volume.size_x == 1)
					&& (volume.step_y == cy || volume.size_y == 1)
					&& (volume.step_z == cxz || volume.size_z == 1)
					&& floor_mod(volume.min_x, cxz) == 0
					&& floor_mod(volume.min_y, cy) == 0
					&& floor_mod(volume.min_z, cxz) == 0;
				if aligned {
					input.sample_volume(ctx, out, volume);
				} else if volume.step_x == 1 && volume.step_y == 1 && volume.step_z == 1 {
					self.interpolate_block_step(ctx, out, volume);
				} else {
					let blocks = DensityVolume::new(
						volume.size_x * volume.step_x,
						volume.size_y * volume.step_y,
						volume.size_z * volume.step_z,
						volume.min_x,
						volume.min_y,
						volume.min_z,
					);
					let mut b = Buffer::zeroed(blocks.size());
					self.interpolate_block_step(ctx, &mut b, &blocks);
					for iz in 0..volume.size_z {
						for ix in 0..volume.size_x {
							for iy in 0..volume.size_y {
								out[volume.index(ix, iy, iz)] = b[blocks.index(ix * volume.step_x, iy * volume.step_y, iz * volume.step_z)];
							}
						}
					}
				}
			}
			Sampler::SliceX(input, sx) => {
				if volume.size_x == 1 && volume.min_x == *sx {
					return input.sample_volume(ctx, out, volume);
				}
				let iv = DensityVolume::with_steps(1, volume.size_y, volume.size_z, *sx, volume.min_y, volume.min_z, volume.step_x, volume.step_y, volume.step_z);
				let mut b = Buffer::zeroed(iv.size());
				input.sample_volume(ctx, &mut b, &iv);
				let mut index = 0;
				for iz in 0..volume.size_z {
					for _ in 0..volume.size_x {
						for iy in 0..volume.size_y {
							out[index] = b[iv.index(0, iy, iz)];
							index += 1;
						}
					}
				}
			}
			Sampler::SliceY(input, sy) => {
				if volume.size_y == 1 && volume.min_y == *sy {
					return input.sample_volume(ctx, out, volume);
				}
				let iv = DensityVolume::with_steps(volume.size_x, 1, volume.size_z, volume.min_x, *sy, volume.min_z, volume.step_x, volume.step_y, volume.step_z);
				let mut b = Buffer::zeroed(iv.size());
				input.sample_volume(ctx, &mut b, &iv);
				for iz in 0..volume.size_z {
					for ix in 0..volume.size_x {
						let start = volume.index(ix, 0, iz);
						out[start..start + volume.size_y as usize].fill(b[iv.index(ix, 0, iz)]);
					}
				}
			}
			Sampler::SliceZ(input, sz) => {
				if volume.size_z == 1 && volume.min_z == *sz {
					return input.sample_volume(ctx, out, volume);
				}
				let iv = DensityVolume::with_steps(volume.size_x, volume.size_y, 1, volume.min_x, volume.min_y, *sz, volume.step_x, volume.step_y, volume.step_z);
				let mut b = Buffer::zeroed(iv.size());
				input.sample_volume(ctx, &mut b, &iv);
				let mut index = 0;
				for _ in 0..volume.size_z {
					for ix in 0..volume.size_x {
						for iy in 0..volume.size_y {
							out[index] = b[iv.index(ix, iy, 0)];
							index += 1;
						}
					}
				}
			}
			Sampler::SliceXz(input, sx, sz) => {
				if volume.size_x == 1 && volume.size_z == 1 && volume.min_x == *sx && volume.min_z == *sz {
					return input.sample_volume(ctx, out, volume);
				}
				let iv = DensityVolume::with_steps(1, volume.size_y, 1, *sx, volume.min_y, *sz, volume.step_x, volume.step_y, volume.step_z);
				let mut b = Buffer::zeroed(iv.size());
				input.sample_volume(ctx, &mut b, &iv);
				for iy in 0..volume.size_y {
					let value = b[iv.index(0, iy, 0)];
					let start = volume.index(0, iy, 0);
					for index in (start..size).step_by(volume.size_y as usize) {
						out[index] = value;
					}
				}
			}
		}
	}

	/// `InterpolatedFunction.Sampler.sampleWithBlockStep`: the input at the cell corners, then a
	/// trilinear interpolation in each cell.
	fn interpolate_block_step(&self, ctx: &mut SamplerContext, out: &mut [f32], volume: &DensityVolume) {
		let Sampler::Interpolated {
			input,
			cell_size_xz: cxz,
			cell_size_y: cy,
			..
		} = self
		else {
			unreachable!("an interpolated sampler")
		};
		let (cxz, cy) = (*cxz, *cy);
		let max_x = volume.min_x + volume.size_x * volume.step_x - 1;
		let max_y = volume.min_y + volume.size_y * volume.step_y - 1;
		let max_z = volume.min_z + volume.size_z * volume.step_z - 1;
		let (min_cx, min_cy, min_cz) = (floor_div(volume.min_x, cxz), floor_div(volume.min_y, cy), floor_div(volume.min_z, cxz));
		let count_x = floor_div(max_x, cxz) - min_cx + 1;
		let count_y = floor_div(max_y, cy) - min_cy + 1;
		let count_z = floor_div(max_z, cxz) - min_cz + 1;
		let extra = |max: i32, cell: i32, count: i32| {
			if floor_mod(max, cell) == 0 {
				count
			} else {
				count + 1
			}
		};
		let cells = DensityVolume::with_steps(
			extra(max_x, cxz, count_x),
			extra(max_y, cy, count_y),
			extra(max_z, cxz, count_z),
			min_cx * cxz,
			min_cy * cy,
			min_cz * cxz,
			cxz,
			cy,
			cxz,
		);
		let mut b = Buffer::zeroed(cells.size());
		input.sample_volume(ctx, &mut b, &cells);
		let v = |x, y, z| b[cells.index(x, y, z)];
		for cz in 0..count_z {
			let nz = (cz + 1).min(cells.size_z - 1);
			for cx in 0..count_x {
				let nx = (cx + 1).min(cells.size_x - 1);
				let (mut v000, mut v100, mut v001, mut v101) = (v(cx, 0, cz), v(nx, 0, cz), v(cx, 0, nz), v(nx, 0, nz));
				for cyi in 0..count_y {
					let ny = (cyi + 1).min(cells.size_y - 1);
					let (v010, v110, v011, v111) = (v(cx, ny, cz), v(nx, ny, cz), v(cx, ny, nz), v(nx, ny, nz));
					self.fill_cell(out, volume, &cells, (cx, cyi, cz), [v000, v100, v010, v110, v001, v101, v011, v111]);
					v000 = v010;
					v100 = v110;
					v001 = v011;
					v101 = v111;
				}
			}
		}
	}

	/// `InterpolatedFunction.Sampler.fillCell`. The corners are in the order 000, 100, 010, 110,
	/// 001, 101, 011, 111 (x y z).
	fn fill_cell(&self, out: &mut [f32], volume: &DensityVolume, cells: &DensityVolume, cell: (i32, i32, i32), c: [f32; 8]) {
		let Sampler::Interpolated {
			cell_size_xz: cxz,
			cell_size_y: cy,
			cell_size_xz_inv,
			cell_size_y_inv,
			..
		} = self
		else {
			unreachable!("an interpolated sampler")
		};
		let [v000, v100, v010, v110, v001, v101, v011, v111] = c;
		let ox = cells.block_x(cell.0) - volume.min_x;
		let oy = cells.block_y(cell.1) - volume.min_y;
		let oz = cells.block_z(cell.2) - volume.min_z;
		let (x0, y0, z0) = (0.max(-ox), 0.max(-oy), 0.max(-oz));
		let x1 = (*cxz).min(volume.size_x - ox) - 1;
		let y1 = (*cy).min(volume.size_y - oy) - 1;
		let z1 = (*cxz).min(volume.size_z - oz) - 1;
		for z in z0..=z1 {
			let alpha_z = z as f32 * cell_size_xz_inv;
			let v00 = lerp(alpha_z, v000, v001);
			let v01 = lerp(alpha_z, v010, v011);
			let v10 = lerp(alpha_z, v100, v101);
			let v11 = lerp(alpha_z, v110, v111);
			for x in x0..=x1 {
				let alpha_x = x as f32 * cell_size_xz_inv;
				let low = lerp(alpha_x, v00, v10);
				let high = lerp(alpha_x, v01, v11);
				let step = (high - low) * cell_size_y_inv;
				let mut value = low + step * y0 as f32;
				let start = volume.index(ox + x, oy + y0, oz + z);
				for slot in &mut out[start..start + (y1 - y0 + 1).max(0) as usize] {
					*slot = value;
					value += step;
				}
			}
		}
	}
}

/// The `lerp` sampler step: no arithmetic when alpha is exactly 0 or 1.
fn lerp_value(alpha: f32, first: f32, second: f32) -> f32 {
	if alpha == 0.0 {
		first
	} else if alpha == 1.0 {
		second
	} else {
		lerp(alpha, first, second)
	}
}

/// `IntervalSelectFunction.Sampler.selectSamplerIndex`.
fn select_interval(thresholds: &[f32], count: usize, value: f32) -> usize {
	thresholds.iter().position(|t| value < *t).unwrap_or(count - 1)
}

/// `DensityFunctionCompiler` with the `CompileContext` of `RandomState`: it makes samplers for
/// one world seed.
pub struct Compiler {
	registry: Arc<Registry>,
	seeds: GenerationSeeds,
	noises: HashMap<&'static str, Arc<NoiseSource>>,
	prepared: Vec<(Df, Arc<PreparedCache>)>,
	samplers: Vec<(Df, Arc<Sampler>)>,
	next_cache_id: usize,
}

impl Compiler {
	pub fn new(registry: Arc<Registry>, seeds: GenerationSeeds) -> Self {
		Self {
			registry,
			seeds,
			noises: HashMap::new(),
			prepared: Vec::new(),
			samplers: Vec::new(),
			next_cache_id: 0,
		}
	}

	pub fn registry(&self) -> &Registry {
		&self.registry
	}

	/// The seeds of the world that the samplers are for.
	pub fn seeds(&self) -> GenerationSeeds {
		self.seeds
	}

	/// `getSampler`: the sampler of a function, made once for each equal function.
	pub fn sampler(&mut self, function: &Df) -> Arc<Sampler> {
		if let Some((_, sampler)) = self.samplers.iter().find(|(f, _)| f == function) {
			return sampler.clone();
		}
		let optimized = self.optimize(function);
		let sampler = Arc::new(self.compile(&optimized));
		self.samplers.push((function.clone(), sampler.clone()));
		sampler
	}

	/// The `optimizerRule`: inline the references and prepare the caches, then add the slices.
	fn optimize(&mut self, function: &Df) -> Df {
		let inlined = self.inline_and_prepare(function);
		slice_uniform_axes(crate::worldgen::density::ALL_AXES, &inlined)
	}

	fn inline_and_prepare(&mut self, function: &Df) -> Df {
		let function = match function {
			Df::Reference(key) => self.registry.get(key).unwrap_or_else(|| panic!("no density function {key}")).clone(),
			other => other.clone(),
		};
		match &function {
			Df::Cache(input) => Df::Prepared(self.reuse_or_prepare_cache(input)),
			_ => function.map_children(&mut |c| self.inline_and_prepare(c)),
		}
	}

	/// `reuseOrPrepareCache`: equal cache inputs share one cache.
	fn reuse_or_prepare_cache(&mut self, input: &Df) -> Arc<PreparedCache> {
		if let Some((_, prepared)) = self.prepared.iter().find(|(f, _)| f == input) {
			return prepared.clone();
		}
		let id = self.next_cache_id;
		self.next_cache_id += 1;
		let optimized = self.optimize(input);
		let prepared = Arc::new(PreparedCache {
			id,
			range: optimized.range(),
			axes: optimized.domain_axes(),
			input: self.compile(&optimized),
		});
		self.prepared.push((input.clone(), prepared.clone()));
		prepared
	}

	/// `createNoiseSampler`, one instance for each noise.
	fn noise(&mut self, definition: &NoiseDefinition) -> Arc<NoiseSource> {
		let seeds = &self.seeds;
		self.noises
			.entry(definition.key)
			.or_insert_with(|| Arc::new(NoiseSource::Normal(definition.instantiate(seeds))))
			.clone()
	}

	/// `compileSampler` of each type.
	fn compile(&mut self, function: &Df) -> Sampler {
		let b = |s: Sampler| Box::new(s);
		match function {
			Df::Constant(value) => Sampler::Constant(*value),
			Df::Reference(key) => panic!("the reference {key} must be inlined before compile"),
			Df::Cache(_) => panic!("Cannot compile cache before it has been deduplicated"),
			Df::Binary(op, l, r) => {
				let (ls, rs) = (b(self.compile(l)), b(self.compile(r)));
				let (lc, rc) = (as_constant(l), as_constant(r));
				match op {
					BinaryOp::Add => match (lc, rc) {
						(Some(c), _) => Sampler::ConstAdd(rs, c),
						(_, Some(c)) => Sampler::ConstAdd(ls, c),
						_ => Sampler::Add(ls, rs),
					},
					BinaryOp::Sub => match (lc, rc) {
						(Some(c), _) => Sampler::ConstSub(c, rs),
						(_, Some(c)) => Sampler::ConstAdd(ls, -c),
						_ => Sampler::Sub(ls, rs),
					},
					BinaryOp::Mul => match (lc, rc) {
						(Some(c), _) => Sampler::ConstMul(rs, c),
						(_, Some(c)) => Sampler::ConstMul(ls, c),
						_ => Sampler::Mul(ls, rs),
					},
					BinaryOp::Div => match (lc, rc) {
						(Some(c), _) => Sampler::ConstDiv(c, rs),
						(_, Some(c)) => Sampler::ConstMul(ls, 1.0 / c),
						_ => Sampler::Div(ls, rs),
					},
					BinaryOp::Min => {
						let (lr, rr) = (l.range(), r.range());
						if lr.max() < rr.min() {
							*ls
						} else if rr.max() < lr.min() {
							*rs
						} else {
							match (lc, rc) {
								(Some(c), _) => Sampler::ConstMin(rs, c),
								(_, Some(c)) => Sampler::ConstMin(ls, c),
								_ => Sampler::Min(ls, rs, rr.min()),
							}
						}
					}
					BinaryOp::Max => {
						let (lr, rr) = (l.range(), r.range());
						if lr.min() > rr.max() {
							*ls
						} else if rr.min() > lr.max() {
							*rs
						} else {
							match (lc, rc) {
								(Some(c), _) => Sampler::ConstMax(rs, c),
								(_, Some(c)) => Sampler::ConstMax(ls, c),
								_ => Sampler::Max(ls, rs, rr.max()),
							}
						}
					}
				}
			}
			Df::Unary(op, input) => Sampler::Unary(*op, b(self.compile(input))),
			Df::Clamp {
				input,
				min,
				max,
			} => Sampler::Clamp(b(self.compile(input)), *min, *max),
			Df::Lerp {
				alpha,
				first,
				second,
			} => {
				let a = b(self.compile(alpha));
				let f = b(self.compile(first));
				let s = b(self.compile(second));
				match (as_constant(first), as_constant(second)) {
					(Some(c), _) => Sampler::LerpConstFirst(a, c, s),
					(_, Some(c)) => Sampler::LerpConstSecond(a, f, c),
					_ => Sampler::Lerp(a, f, s),
				}
			}
			Df::Gradient {
				axis,
				from_coordinate,
				to_coordinate,
				from_value,
				to_value,
			} => {
				let range = to_coordinate - from_coordinate;
				Sampler::Gradient {
					axis: *axis,
					from_coordinate: *from_coordinate,
					min_coordinate: (*from_coordinate).min(*to_coordinate),
					max_coordinate: (*from_coordinate).max(*to_coordinate),
					from_value: *from_value,
					coordinate_factor: (to_value - from_value) / range as f32,
				}
			}
			Df::RangeChoice {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => {
				let input = b(self.compile(input));
				match (as_constant(when_in_range), as_constant(when_out_of_range)) {
					(Some(i), Some(o)) => Sampler::RangeChoiceConst {
						input,
						min_inclusive: *min_inclusive,
						max_exclusive: *max_exclusive,
						when_in_range: i,
						when_out_of_range: o,
					},
					_ => Sampler::RangeChoice {
						input,
						min_inclusive: *min_inclusive,
						max_exclusive: *max_exclusive,
						when_in_range: b(self.compile(when_in_range)),
						when_out_of_range: b(self.compile(when_out_of_range)),
					},
				}
			}
			Df::IntervalSelect {
				input,
				thresholds,
				functions,
			} => {
				let input = b(self.compile(input));
				if thresholds.len() == 1 {
					Sampler::IntervalSelectSingle {
						input,
						threshold: thresholds[0],
						below: b(self.compile(&functions[0])),
						above: b(self.compile(functions.last().expect("two functions"))),
					}
				} else {
					Sampler::IntervalSelect {
						input,
						thresholds: thresholds.clone(),
						samplers: functions.iter().map(|f| self.compile(f)).collect(),
					}
				}
			}
			Df::Spline(spline) => {
				let mut keys: Vec<Df> = Vec::new();
				let indexed = spline.map_coordinates(&mut |c| match keys.iter().position(|k| k == c) {
					Some(i) => i,
					None => {
						keys.push(c.clone());
						keys.len() - 1
					}
				});
				Sampler::Spline {
					spline: indexed,
					coordinates: keys.iter().map(|k| self.compile(k)).collect(),
				}
			}
			Df::Noise {
				noise,
				xz_scale,
				y_scale,
				shift_x,
				shift_y,
				shift_z,
			} => {
				let source = self.noise(noise);
				if is_zero(shift_x) && is_zero(shift_y) && is_zero(shift_z) {
					Sampler::Noise {
						noise: source,
						xz_scale: *xz_scale,
						y_scale: *y_scale,
					}
				} else {
					let sx = b(self.compile(shift_x));
					let sz = b(self.compile(shift_z));
					let sy = (!is_zero(shift_y)).then(|| b(self.compile(shift_y)));
					Sampler::ShiftedNoise {
						shift_x: sx,
						shift_y: sy,
						shift_z: sz,
						noise: source,
						xz_scale: *xz_scale,
						y_scale: *y_scale,
					}
				}
			}
			Df::Shift(kind, noise) => {
				let source = self.noise(noise);
				match kind {
					ShiftKind::Shift | ShiftKind::ShiftA => {
						let y_scale = if *kind == ShiftKind::Shift {
							0.25
						} else {
							0.0
						};
						let inner = Sampler::Noise {
							noise: source,
							xz_scale: 0.25,
							y_scale,
						};
						Sampler::ConstMul(b(inner), 4.0)
					}
					ShiftKind::ShiftB => Sampler::ShiftB(source),
				}
			}
			Df::BlendedNoise(settings) => self.compile_blended_noise(settings),
			Df::FindTopSurface {
				density,
				upper_bound,
				lower_bound,
				cell_height,
			} => {
				let inner = Sampler::FindTopSurface {
					density: b(self.compile(density)),
					upper_bound: b(self.compile(upper_bound)),
					lower_bound: *lower_bound,
					cell_height: *cell_height,
				};
				Sampler::SliceY(b(inner), 0)
			}
			Df::Interpolated {
				input,
				cell_size_xz,
				cell_size_y,
			} => Sampler::Interpolated {
				input: b(self.compile(input)),
				cell_size_xz: *cell_size_xz,
				cell_size_y: *cell_size_y,
				cell_size_xz_inv: 1.0 / *cell_size_xz as f32,
				cell_size_y_inv: 1.0 / *cell_size_y as f32,
			},
			// No blending: `blend_density` gives its input, and the context-bound functions give
			// their fallback values.
			Df::BlendDensity(input) => self.compile(input),
			Df::BlendAlpha => Sampler::Constant(1.0),
			Df::BlendOffset | Df::Beardifier => Sampler::Constant(0.0),
			Df::Slice {
				axis,
				coordinate,
				input,
			} => {
				if let Df::Slice {
					axis: inner_axis,
					coordinate: inner_coordinate,
					input: inner_input,
				} = input.as_ref()
				{
					match (axis, inner_axis) {
						(Axis::X, Axis::Z) => return Sampler::SliceXz(b(self.compile(inner_input)), *coordinate, *inner_coordinate),
						(Axis::Z, Axis::X) => return Sampler::SliceXz(b(self.compile(inner_input)), *inner_coordinate, *coordinate),
						_ => {}
					}
				}
				let input = b(self.compile(input));
				match axis {
					Axis::X => Sampler::SliceX(input, *coordinate),
					Axis::Y => Sampler::SliceY(input, *coordinate),
					Axis::Z => Sampler::SliceZ(input, *coordinate),
				}
			}
			Df::Prepared(prepared) => Sampler::Cache(prepared.clone()),
		}
	}

	/// `BlendedNoise.compileSampler`: `lerp(clamp(main + 0.5, 0, 1), min_limit, max_limit)`.
	fn compile_blended_noise(&mut self, settings: &BlendedNoiseSettings) -> Sampler {
		let [min_limit, max_limit, main] = settings.create_fbm_set(&mut self.seeds.named(BLENDED_NOISE_SEED));
		let (xz, y) = settings.multipliers();
		let noise = |n: SmearedFbm, xz_scale: f64, y_scale: f64| {
			Box::new(Sampler::Noise {
				noise: Arc::new(NoiseSource::Smeared(n)),
				xz_scale,
				y_scale,
			})
		};
		let main = noise(main, xz / settings.xz_factor, y / settings.y_factor);
		let choice = Sampler::Clamp(Box::new(Sampler::ConstAdd(main, 0.5)), 0.0, 1.0);
		Sampler::Lerp(Box::new(choice), noise(min_limit, xz, y), noise(max_limit, xz, y))
	}
}

/// The value of a `ConstantFunction`.
fn as_constant(function: &Df) -> Option<f32> {
	match function {
		Df::Constant(value) => Some(*value),
		_ => None,
	}
}

/// `DfRewriteRule.SliceUniformAxes`: a function that depends on fewer axes than its parent goes in
/// slices of the other axes. Constants and gradients do not.
fn slice_uniform_axes(parent_axes: u8, function: &Df) -> Df {
	if matches!(function, Df::Constant(_) | Df::Gradient { .. }) {
		return function.clone();
	}
	let axes = function.domain_axes();
	let rewritten = function.map_children(&mut |c| slice_uniform_axes(axes, c));
	if parent_axes == axes {
		rewritten
	} else {
		remove_axes(rewritten, parent_axes & !axes)
	}
}

/// `SliceUniformAxes.removeAxes`: X first, then Z, then Y (outside).
fn remove_axes(mut function: Df, axes: u8) -> Df {
	let mut existing = 0;
	let mut inner = &function;
	while let Df::Slice {
		axis,
		input,
		..
	} = inner
	{
		existing |= axis.bit();
		inner = input;
	}
	let filtered = axes & !existing;
	for axis in [Axis::X, Axis::Z, Axis::Y] {
		if filtered & axis.bit() != 0 {
			function = Df::Slice {
				axis,
				coordinate: 0,
				input: Box::new(function),
			};
		}
	}
	function
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::density::{ALL_AXES, AXIS_X, AXIS_Z, add, cache, constant, interpolated, noise, sub, y_clamped_gradient};
	use crate::worldgen::noises;

	fn compiler() -> Compiler {
		Compiler::new(Arc::new(Registry::default()), GenerationSeeds::new(42, false))
	}

	#[test]
	fn a_2d_function_goes_in_a_y_slice() {
		let mut c = compiler();
		let flat = c.optimize(&cache(noise(noises::RIDGE, 0.25, 0.0)));
		let Df::Slice {
			axis: Axis::Y,
			coordinate: 0,
			input,
		} = &flat
		else {
			panic!("{flat:?}")
		};
		assert!(matches!(input.as_ref(), Df::Prepared(p) if p.axes == AXIS_X | AXIS_Z));
		// A constant and a gradient never go in a slice.
		assert_eq!(slice_uniform_axes(ALL_AXES, &constant(1.0)), constant(1.0));
		let gradient = y_clamped_gradient(0, 10, 0.0, 1.0);
		assert_eq!(slice_uniform_axes(ALL_AXES, &gradient), gradient);
	}

	#[test]
	fn equal_cache_inputs_share_one_cache() {
		let mut c = compiler();
		let input = noise(noises::CAVE_CHEESE, 1.0, 1.0);
		let both = c.optimize(&add(cache(input.clone()), cache(input)));
		let Df::Binary(_, l, r) = both else { panic!() };
		assert_eq!(l, r);
		assert_eq!(c.next_cache_id, 1);
	}

	#[test]
	fn constant_operands_have_their_own_samplers() {
		let mut c = compiler();
		let y = y_clamped_gradient(-64, 320, -64.0, 320.0);
		assert!(matches!(c.compile(&sub(y.clone(), constant(2.0))), Sampler::ConstAdd(_, v) if v == -2.0));
		assert!(matches!(c.compile(&sub(constant(2.0), y)), Sampler::ConstSub(v, _) if v == 2.0));
	}

	#[test]
	fn a_point_in_the_last_volume_of_a_cache_gets_the_volume_value() {
		let mut c = compiler();
		let sampler = c.sampler(&cache(noise(noises::CAVE_CHEESE, 1.0, 1.0)));
		let volume = DensityVolume::new(4, 4, 4, 0, 0, 0);
		let mut cached = SamplerContext::cached();
		let mut buffer = vec![0.0; volume.size()];
		sampler.sample_volume(&mut cached, &mut buffer, &volume);
		let Sampler::Cache(prepared) = sampler.as_ref() else { panic!() };
		// Change the cell so that a hit is visible.
		cached.cells.as_mut().unwrap()[prepared.id].buffer[volume.index(1, 2, 3)] = 123.0;
		assert_eq!(sampler.sample(&mut cached, 1, 2, 3), 123.0);
		assert_ne!(sampler.sample(&mut SamplerContext::uncached(), 1, 2, 3), 123.0);
	}

	#[test]
	fn interpolation_is_exact_at_cell_corners() {
		let mut c = compiler();
		let input = noise(noises::CAVE_LAYER, 1.0, 1.0);
		let raw = c.sampler(&input);
		let lerped = c.sampler(&interpolated(input, 4, 8));
		let mut context = SamplerContext::uncached();
		for (x, y, z) in [(0, 0, 0), (-4, 8, 12), (16, -64, -32)] {
			assert_eq!(lerped.sample(&mut context, x, y, z), raw.sample(&mut context, x, y, z));
		}
		// The volume path of a chunk column agrees with the point path inside the cells.
		let volume = DensityVolume::new(4, 16, 4, -4, 0, 8);
		let mut buffer = vec![0.0; volume.size()];
		lerped.sample_volume(&mut context, &mut buffer, &volume);
		let point = lerped.sample(&mut context, -3, 5, 10);
		let filled = buffer[volume.index_of_block(-3, 5, 10).unwrap()];
		assert!((point - filled).abs() < 1e-5, "{point} {filled}");
	}
}
