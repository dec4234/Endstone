//! The vanilla 26.3 aquifers (`Aquifer`, milestone O5 of `OVERWORLD.md`): the global fluid picker
//! of the noise settings and `Aquifer.NoiseBasedAquifer`.
//!
//! The port follows the bytecode of 26.3. The aquifer samples its density functions with the
//! point path, in the caching context of the `NoiseChunk` (the same context as the noise fill).
//! The cache cells of that context give the values of their last volume, so the order of the
//! calls is the vanilla order: the aquifer is made (it samples the surface level volume) before
//! the noise fill samples `final_density`.

use super::noise::DensityVolume;
use super::random::{PositionalRandom, RandomSource};
use super::router::OverworldNoise;
use super::sampler::{Sampler, SamplerContext};
use sandstone::protocol::game::world::block_states::{AIR, LAVA, WATER};
use std::collections::HashMap;
use std::sync::Arc;

/// `DimensionType.WAY_BELOW_MIN_Y` (`MIN_Y << 4`, with `MIN_Y` -2032): the fluid level of an
/// aquifer with no fluid.
pub const WAY_BELOW_MIN_Y: i32 = -2032 << 4;

/// The global fluid picker gives lava below this Y, or below the sea level if it is lower.
pub const LAVA_LEVEL: i32 = -54;

/// `Aquifer.FluidStatus`: a fluid up to (not including) a Y level, with air above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidStatus {
	pub fluid_level: i32,
	/// The default state of the fluid block.
	pub fluid_type: i32,
}

impl FluidStatus {
	pub const fn new(fluid_level: i32, fluid_type: i32) -> Self {
		Self {
			fluid_level,
			fluid_type,
		}
	}

	/// `at(y)`: the fluid below the fluid level, and air at and above it.
	pub fn at(&self, y: i32) -> i32 {
		if y < self.fluid_level {
			self.fluid_type
		} else {
			AIR
		}
	}
}

/// The global fluid picker of `NoiseBasedChunkGenerator.createFluidPicker`: lava (level -54)
/// below `min(-54, sea_level)`, and else the default fluid at the sea level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidPicker {
	pub sea_level: i32,
	pub default_fluid: i32,
}

impl FluidPicker {
	pub const fn new(sea_level: i32, default_fluid: i32) -> Self {
		Self {
			sea_level,
			default_fluid,
		}
	}

	/// `computeFluid(x, y, z)`. Only Y changes the result.
	pub fn compute_fluid(&self, _x: i32, y: i32, _z: i32) -> FluidStatus {
		if y < LAVA_LEVEL.min(self.sea_level) {
			FluidStatus::new(LAVA_LEVEL, LAVA)
		} else {
			FluidStatus::new(self.sea_level, self.default_fluid)
		}
	}
}

/// `Aquifer.createDisabled(picker).computeSubstance`: `None` (the default block) for a density
/// above 0, and else the fluid of the global picker.
pub fn disabled_substance(picker: &FluidPicker, x: i32, y: i32, z: i32, density: f64) -> Option<i32> {
	if density > 0.0 {
		None
	} else {
		Some(picker.compute_fluid(x, y, z).at(y))
	}
}

/// The compiled functions of `Aquifer.Config` and the positional random `minecraft:aquifer`,
/// made once for each seed. `NoiseBasedAquifer` uses them for one chunk.
pub struct AquiferSamplers {
	barrier: Arc<Sampler>,
	fluid_level_floodedness: Arc<Sampler>,
	fluid_level_spread: Arc<Sampler>,
	lava: Arc<Sampler>,
	exclusion: Arc<Sampler>,
	surface_level: Arc<Sampler>,
	random: PositionalRandom,
}

/// The key of `RandomState.getOrCreateRandomFactory` for the aquifers.
pub const AQUIFER_RANDOM: &str = "minecraft:aquifer";

impl AquiferSamplers {
	/// The samplers of the aquifer functions of `noise` (with the same compiler as the router, so
	/// that equal cache inputs share their cache).
	pub fn new(noise: &mut OverworldNoise) -> Self {
		let functions = noise.aquifers.clone();
		Self {
			barrier: noise.sampler(&functions.barrier),
			fluid_level_floodedness: noise.sampler(&functions.fluid_level_floodedness),
			fluid_level_spread: noise.sampler(&functions.fluid_level_spread),
			lava: noise.sampler(&functions.lava),
			exclusion: noise.sampler(&functions.exclusion),
			surface_level: noise.sampler(&functions.surface_level),
			random: noise.seeds().positional(AQUIFER_RANDOM),
		}
	}
}

// The aquifer grid: one aquifer center in each cell of 16 x 12 x 16 blocks, at a random offset of
// up to 10 x 9 x 10 blocks in the cell.
const X_RANGE: i32 = 10;
const Y_RANGE: i32 = 9;
const Z_RANGE: i32 = 10;
const SAMPLE_OFFSET_X: i32 = -5;
const SAMPLE_OFFSET_Y: i32 = 1;
const SAMPLE_OFFSET_Z: i32 = -5;
const MAX_REASONABLE_DISTANCE_TO_AQUIFER_CENTER: i32 = 11;

/// `FLOWING_UPDATE_SIMULARITY`: `similarity(10 * 10, 12 * 12)`.
fn flowing_update_similarity() -> f64 {
	similarity(10 * 10, 12 * 12)
}

/// The chunk offsets of the surface samples of `computeFluid`, in the vanilla order.
const SURFACE_SAMPLING_OFFSETS_IN_CHUNKS: [(i32, i32); 13] = [(0, 0), (-2, -1), (-1, -1), (0, -1), (1, -1), (-3, 0), (-2, 0), (-1, 0), (1, 0), (-2, 1), (-1, 1), (0, 1), (1, 1)];

fn grid_x(x: i32) -> i32 {
	x >> 4
}

fn from_grid_x(grid: i32, offset: i32) -> i32 {
	(grid << 4) + offset
}

fn grid_y(y: i32) -> i32 {
	y.div_euclid(12)
}

fn from_grid_y(grid: i32, offset: i32) -> i32 {
	grid * 12 + offset
}

fn grid_z(z: i32) -> i32 {
	z >> 4
}

fn from_grid_z(grid: i32, offset: i32) -> i32 {
	(grid << 4) + offset
}

fn adjust_surface_level(level: i32) -> i32 {
	level + 8
}

/// `similarity(a, b)`: `1 - (b - a) / 25`.
fn similarity(a: i32, b: i32) -> f64 {
	1.0 - (b - a) as f64 / 25.0
}

/// `Mth.floor(float)`.
fn floor_f32(value: f32) -> i32 {
	(value as f64).floor() as i32
}

/// `Mth.floor(double)`.
fn floor_f64(value: f64) -> i32 {
	value.floor() as i32
}

/// `Mth.inverseLerp`.
fn inverse_lerp(value: f64, start: f64, end: f64) -> f64 {
	(value - start) / (end - start)
}

/// `Mth.lerp(double, double, double)`.
fn lerp(delta: f64, start: f64, end: f64) -> f64 {
	start + delta * (end - start)
}

/// `Mth.clampedLerp`.
fn clamped_lerp(delta: f64, start: f64, end: f64) -> f64 {
	if delta < 0.0 {
		start
	} else if delta > 1.0 {
		end
	} else {
		lerp(delta, start, end)
	}
}

/// `Mth.map`.
fn map(value: f64, from_start: f64, from_end: f64, to_start: f64, to_end: f64) -> f64 {
	lerp(inverse_lerp(value, from_start, from_end), to_start, to_end)
}

/// `Mth.clampedMap`.
fn clamped_map(value: f64, from_start: f64, from_end: f64, to_start: f64, to_end: f64) -> f64 {
	clamped_lerp(inverse_lerp(value, from_start, from_end), to_start, to_end)
}

/// `Mth.clamp(double, double, double)`: `value < min ? min : Math.min(value, max)`.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
	if value < min {
		min
	} else {
		java_min_f64(value, max)
	}
}

/// `Math.min(double, double)`: NaN if one value is NaN, and -0.0 is less than 0.0.
fn java_min_f64(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == 0.0 && b == 0.0 {
		if a.is_sign_negative() {
			a
		} else {
			b
		}
	} else if a <= b {
		a
	} else {
		b
	}
}

/// `Mth.quantize(value, resolution)`: `floor(value / resolution) * resolution`.
fn quantize(value: f64, resolution: i32) -> i32 {
	floor_f64(value / resolution as f64).wrapping_mul(resolution)
}

/// `Aquifer.NoiseBasedAquifer` for one chunk volume. Each call to `compute_substance` takes the
/// caching context of the chunk.
pub struct NoiseBasedAquifer<'a> {
	samplers: &'a AquiferSamplers,
	picker: FluidPicker,
	/// `aquiferCache`: the fluid status of each aquifer center in the grid.
	statuses: Vec<Option<FluidStatus>>,
	/// `aquiferLocationCache`: the block position of each aquifer center in the grid.
	locations: Vec<Option<(i32, i32, i32)>>,
	should_schedule_fluid_update: bool,
	skip_sampling_above_y: i32,
	min_grid_x: i32,
	min_grid_y: i32,
	min_grid_z: i32,
	grid_size_x: i32,
	grid_size_z: i32,
	/// `surfaceLevelCache`: the floor of the surface level at each quart position (X and Z).
	surface_levels: HashMap<(i32, i32), i32>,
}

impl<'a> NoiseBasedAquifer<'a> {
	/// `Aquifer.Config.create` for a chunk volume. It samples the surface level volume in `ctx`.
	pub fn new(samplers: &'a AquiferSamplers, picker: FluidPicker, ctx: &mut SamplerContext, volume: &DensityVolume) -> Self {
		let max_block_x = volume.min_x + volume.size_x * volume.step_x - 1;
		let max_block_y = volume.min_y + volume.size_y * volume.step_y - 1;
		let max_block_z = volume.min_z + volume.size_z * volume.step_z - 1;
		let min_grid_x = grid_x(volume.min_x + SAMPLE_OFFSET_X);
		let max_grid_x = grid_x(max_block_x + SAMPLE_OFFSET_X) + 1;
		let grid_size_x = max_grid_x - min_grid_x + 1;
		let min_grid_y = grid_y(volume.min_y + SAMPLE_OFFSET_Y) - 1;
		let max_grid_y = grid_y(max_block_y + SAMPLE_OFFSET_Y) + 1;
		let grid_size_y = max_grid_y - min_grid_y + 1;
		let min_grid_z = grid_z(volume.min_z + SAMPLE_OFFSET_Z);
		let max_grid_z = grid_z(max_block_z + SAMPLE_OFFSET_Z) + 1;
		let grid_size_z = max_grid_z - min_grid_z + 1;
		let size = (grid_size_x * grid_size_y * grid_size_z) as usize;
		let mut aquifer = Self {
			samplers,
			picker,
			statuses: vec![None; size],
			locations: vec![None; size],
			should_schedule_fluid_update: false,
			skip_sampling_above_y: 0,
			min_grid_x,
			min_grid_y,
			min_grid_z,
			grid_size_x,
			grid_size_z,
			surface_levels: HashMap::new(),
		};
		let max_surface = aquifer.max_surface_level(
			ctx,
			from_grid_x(min_grid_x, 0),
			from_grid_z(min_grid_z, 0),
			from_grid_x(max_grid_x, X_RANGE - 1),
			from_grid_z(max_grid_z, Z_RANGE - 1),
		);
		let max_adjusted_surface = adjust_surface_level(max_surface);
		let skip_grid_y = grid_y(max_adjusted_surface + 12) + 1;
		aquifer.skip_sampling_above_y = from_grid_y(skip_grid_y, MAX_REASONABLE_DISTANCE_TO_AQUIFER_CENTER) - 1;
		aquifer
	}

	/// `shouldScheduleFluidUpdate`: true if the last fluid needs a fluid update (the
	/// postprocessing of the chunk).
	pub fn should_schedule_fluid_update(&self) -> bool {
		self.should_schedule_fluid_update
	}

	/// `surfaceLevel(x, z)`: the floor of the surface level at the quart position of a block.
	fn surface_level(&mut self, ctx: &mut SamplerContext, x: i32, z: i32) -> i32 {
		let (qx, qz) = ((x >> 2) << 2, (z >> 2) << 2);
		if let Some(&level) = self.surface_levels.get(&(qx, qz)) {
			return level;
		}
		let level = floor_f32(self.samplers.surface_level.sample(ctx, qx, 0, qz));
		self.surface_levels.insert((qx, qz), level);
		level
	}

	/// `maxSurfaceLevel`: sample the surface level volume at each quart position of the box, keep
	/// each value in the cache, and give the highest.
	fn max_surface_level(&mut self, ctx: &mut SamplerContext, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> i32 {
		let (qx0, qx1, qz0, qz1) = (min_x >> 2, max_x >> 2, min_z >> 2, max_z >> 2);
		let volume = DensityVolume::with_steps(qx1 - qx0 + 1, 1, qz1 - qz0 + 1, qx0 << 2, 0, qz0 << 2, 4, 1, 4);
		let mut buffer = vec![0.0f32; volume.size()];
		self.samplers.surface_level.sample_volume(ctx, &mut buffer, &volume);
		let mut max = i32::MIN;
		for z in 0..volume.size_z {
			for x in 0..volume.size_x {
				let level = floor_f32(buffer[volume.index(x, 0, z)]);
				self.surface_levels.insert((volume.block_x(x), volume.block_z(z)), level);
				if level > max {
					max = level;
				}
			}
		}
		max
	}

	fn index(&self, x: i32, y: i32, z: i32) -> usize {
		let (dx, dy, dz) = (x - self.min_grid_x, y - self.min_grid_y, z - self.min_grid_z);
		((dy * self.grid_size_z + dz) * self.grid_size_x + dx) as usize
	}

	/// `computeSubstance`: `None` for the default block, or the state of a fluid or air.
	pub fn compute_substance(&mut self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32, density: f64) -> Option<i32> {
		if density > 0.0 {
			self.should_schedule_fluid_update = false;
			return None;
		}
		let global = self.picker.compute_fluid(x, y, z);
		if y > self.skip_sampling_above_y {
			self.should_schedule_fluid_update = false;
			return Some(global.at(y));
		}
		if global.at(y) == LAVA {
			self.should_schedule_fluid_update = false;
			return Some(LAVA);
		}
		let gx = grid_x(x + SAMPLE_OFFSET_X);
		let gy = grid_y(y + SAMPLE_OFFSET_Y);
		let gz = grid_z(z + SAMPLE_OFFSET_Z);
		// The four nearest aquifer centers: their squared distances and their grid indices.
		let mut distances = [i32::MAX; 4];
		let mut indices = [0usize; 4];
		for dx in 0..=1 {
			for dy in -1..=1 {
				for dz in 0..=1 {
					let (cx, cy, cz) = (gx + dx, gy + dy, gz + dz);
					let index = self.index(cx, cy, cz);
					let (lx, ly, lz) = match self.locations[index] {
						Some(location) => location,
						None => {
							let mut random = self.samplers.random.at(cx, cy, cz);
							let lx = from_grid_x(cx, random.next_int_bounded(X_RANGE));
							let ly = from_grid_y(cy, random.next_int_bounded(Y_RANGE));
							let lz = from_grid_z(cz, random.next_int_bounded(Z_RANGE));
							self.locations[index] = Some((lx, ly, lz));
							(lx, ly, lz)
						}
					};
					let (rx, ry, rz) = (lx - x, ly - y, lz - z);
					let distance = rx * rx + ry * ry + rz * rz;
					// Insert in the sorted list. A tie puts the new center first.
					if let Some(slot) = distances.iter().position(|&d| d >= distance) {
						for i in (slot + 1..4).rev() {
							distances[i] = distances[i - 1];
							indices[i] = indices[i - 1];
						}
						distances[slot] = distance;
						indices[slot] = index;
					}
				}
			}
		}
		let flowing = flowing_update_similarity();
		let status1 = self.aquifer_status(ctx, indices[0]);
		let similarity12 = similarity(distances[0], distances[1]);
		let state = status1.at(y);
		if similarity12 <= 0.0 {
			self.should_schedule_fluid_update = if similarity12 >= flowing {
				let status2 = self.aquifer_status(ctx, indices[1]);
				status1 != status2
			} else {
				false
			};
			return Some(state);
		}
		if state == WATER && self.picker.compute_fluid(x, y - 1, z).at(y - 1) == LAVA {
			self.should_schedule_fluid_update = true;
			return Some(state);
		}
		let mut barrier = f64::NAN;
		let status2 = self.aquifer_status(ctx, indices[1]);
		let pressure12 = similarity12 * self.calculate_pressure(ctx, x, y, z, &mut barrier, status1, status2);
		if density + pressure12 > 0.0 {
			self.should_schedule_fluid_update = false;
			return None;
		}
		let status3 = self.aquifer_status(ctx, indices[2]);
		let similarity13 = similarity(distances[0], distances[2]);
		if similarity13 > 0.0 {
			let pressure13 = similarity12 * similarity13 * self.calculate_pressure(ctx, x, y, z, &mut barrier, status1, status3);
			if density + pressure13 > 0.0 {
				self.should_schedule_fluid_update = false;
				return None;
			}
		}
		let similarity23 = similarity(distances[1], distances[2]);
		if similarity23 > 0.0 {
			let pressure23 = similarity12 * similarity23 * self.calculate_pressure(ctx, x, y, z, &mut barrier, status2, status3);
			if density + pressure23 > 0.0 {
				self.should_schedule_fluid_update = false;
				return None;
			}
		}
		let differ12 = status1 != status2;
		let differ23 = similarity23 >= flowing && status2 != status3;
		let differ13 = similarity13 >= flowing && status1 != status3;
		self.should_schedule_fluid_update = if differ12 || differ23 || differ13 {
			true
		} else {
			similarity13 >= flowing && similarity(distances[0], distances[3]) >= flowing && {
				let status4 = self.aquifer_status(ctx, indices[3]);
				status1 != status4
			}
		};
		Some(state)
	}

	/// `calculatePressure`. `barrier` is the barrier noise at the block, sampled once (NaN until
	/// then).
	#[allow(clippy::too_many_arguments)]
	fn calculate_pressure(&self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32, barrier: &mut f64, first: FluidStatus, second: FluidStatus) -> f64 {
		let (state1, state2) = (first.at(y), second.at(y));
		if (state1 == LAVA && state2 == WATER) || (state1 == WATER && state2 == LAVA) {
			return 2.0;
		}
		let level_difference = (first.fluid_level - second.fluid_level).wrapping_abs();
		if level_difference == 0 {
			return 0.0;
		}
		let middle = 0.5 * first.fluid_level.wrapping_add(second.fluid_level) as f64;
		let offset = y as f64 + 0.5 - middle;
		let half_difference = level_difference as f64 / 2.0;
		let distance = half_difference - offset.abs();
		let gradient = if offset > 0.0 {
			let d = 0.0 + distance;
			if d > 0.0 {
				d / 1.5
			} else {
				d / 2.5
			}
		} else {
			let d = 3.0 + distance;
			if d > 0.0 {
				d / 3.0
			} else {
				d / 10.0
			}
		};
		let noise = if gradient < -2.0 || gradient > 2.0 {
			0.0
		} else if barrier.is_nan() {
			let value = self.samplers.barrier.sample(ctx, x, y, z) as f64;
			*barrier = value;
			value
		} else {
			*barrier
		};
		2.0 * (noise + gradient)
	}

	/// `getAquiferStatus`: the fluid status of an aquifer center, computed once.
	fn aquifer_status(&mut self, ctx: &mut SamplerContext, index: usize) -> FluidStatus {
		if let Some(status) = self.statuses[index] {
			return status;
		}
		let (x, y, z) = self.locations[index].expect("the location of an aquifer center is known before its status");
		let status = self.compute_fluid(ctx, x, y, z);
		self.statuses[index] = Some(status);
		status
	}

	/// `computeFluid`: the fluid status of the aquifer center at a block.
	fn compute_fluid(&mut self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32) -> FluidStatus {
		let global = self.picker.compute_fluid(x, y, z);
		let mut min_surface_level = i32::MAX;
		let top_of_aquifer_cell = y + 12;
		let bottom_of_aquifer_cell = y - 12;
		let mut surface_at_center_is_under_global_fluid_level = false;
		for (ox, oz) in SURFACE_SAMPLING_OFFSETS_IN_CHUNKS {
			let sample_x = x + (ox << 4);
			let sample_z = z + (oz << 4);
			let surface_level = self.surface_level(ctx, sample_x, sample_z);
			let adjusted = adjust_surface_level(surface_level);
			let is_center = ox == 0 && oz == 0;
			if is_center && bottom_of_aquifer_cell > adjusted {
				return global;
			}
			let top_above_surface = top_of_aquifer_cell > adjusted;
			if top_above_surface || is_center {
				let status = self.picker.compute_fluid(sample_x, adjusted, sample_z);
				if status.at(adjusted) != AIR {
					if is_center {
						surface_at_center_is_under_global_fluid_level = true;
					}
					if top_above_surface {
						return status;
					}
				}
			}
			min_surface_level = min_surface_level.min(surface_level);
		}
		let level = self.compute_surface_level(ctx, x, y, z, global, min_surface_level, surface_at_center_is_under_global_fluid_level);
		FluidStatus::new(level, self.compute_fluid_type(ctx, x, y, z, global, level))
	}

	/// `computeSurfaceLevel`: the fluid level of an aquifer center.
	#[allow(clippy::too_many_arguments)]
	fn compute_surface_level(&self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32, global: FluidStatus, min_surface_level: i32, fluid_present: bool) -> i32 {
		let (partially_flooded, fully_flooded) = if self.samplers.exclusion.sample(ctx, x, y, z) as f64 > 0.0 {
			(-1.0, -1.0)
		} else {
			let distance_below_surface = adjust_surface_level(min_surface_level) - y;
			let ratio = if fluid_present {
				clamped_map(distance_below_surface as f64, 0.0, 64.0, 1.0, 0.0)
			} else {
				0.0
			};
			let floodedness = clamp(self.samplers.fluid_level_floodedness.sample(ctx, x, y, z) as f64, -1.0, 1.0);
			let full_threshold = map(ratio, 1.0, 0.0, -0.3, 0.8);
			let partial_threshold = map(ratio, 1.0, 0.0, -0.8, 0.4);
			(floodedness - partial_threshold, floodedness - full_threshold)
		};
		if fully_flooded > 0.0 {
			global.fluid_level
		} else if partially_flooded > 0.0 {
			self.compute_randomized_fluid_surface_level(ctx, x, y, z, min_surface_level)
		} else {
			WAY_BELOW_MIN_Y
		}
	}

	/// `computeRandomizedFluidSurfaceLevel`.
	fn compute_randomized_fluid_surface_level(&self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32, min_surface_level: i32) -> i32 {
		let (cx, cy, cz) = (x.div_euclid(16), y.div_euclid(40), z.div_euclid(16));
		let middle = cy * 40 + 20;
		let spread = (self.samplers.fluid_level_spread.sample(ctx, cx, cy, cz) * 10.0) as f64;
		let offset = quantize(spread, 3);
		min_surface_level.min(middle + offset)
	}

	/// `computeFluidType`: lava in place of water for a low fluid level, where the lava noise is
	/// strong.
	fn compute_fluid_type(&self, ctx: &mut SamplerContext, x: i32, y: i32, z: i32, global: FluidStatus, level: i32) -> i32 {
		if level <= -10 && level != WAY_BELOW_MIN_Y && global.fluid_type != LAVA {
			let (cx, cy, cz) = (x.div_euclid(64), y.div_euclid(40), z.div_euclid(64));
			let lava = self.samplers.lava.sample(ctx, cx, cy, cz) as f64;
			if lava.abs() > 0.3 {
				return LAVA;
			}
		}
		global.fluid_type
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_global_fluid_picker_matches_vanilla() {
		let picker = FluidPicker::new(63, WATER);
		assert_eq!(picker.compute_fluid(0, -55, 0), FluidStatus::new(-54, LAVA));
		assert_eq!(picker.compute_fluid(0, -54, 0), FluidStatus::new(63, WATER));
		assert_eq!(picker.compute_fluid(0, 100, 0).at(100), AIR);
		assert_eq!(disabled_substance(&picker, 0, 62, 0, -1.0), Some(WATER));
		assert_eq!(disabled_substance(&picker, 0, 63, 0, 0.0), Some(AIR));
		assert_eq!(disabled_substance(&picker, 0, -55, 0, 0.0), Some(LAVA));
		assert_eq!(disabled_substance(&picker, 0, -55, 0, 0.5), None);
	}

	#[test]
	fn the_helpers_match_the_java_math() {
		assert_eq!(flowing_update_similarity(), 1.0 - 44.0 / 25.0);
		assert_eq!(quantize(-0.5, 3), -3);
		assert_eq!(quantize(5.9, 3), 3);
		assert_eq!(grid_y(-1), -1);
		assert_eq!(grid_y(11), 0);
		assert_eq!(WAY_BELOW_MIN_Y, -32512);
		assert!(clamp(f64::NAN, -1.0, 1.0).is_nan());
		assert_eq!(clamped_map(70.0, 0.0, 64.0, 1.0, 0.0), 0.0);
		assert_eq!(map(0.0, 1.0, 0.0, -0.3, 0.8), 0.8);
	}
}
