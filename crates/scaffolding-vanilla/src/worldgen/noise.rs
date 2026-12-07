//! The vanilla 26.3 noise samplers (`net.minecraft.world.level.levelgen.synth`) and the float math
//! helpers of `Mth` that the density functions use.
//!
//! Since 26.1, the density functions calculate in `float`, so each value here is an `f32` and
//! each operation has the same order as in vanilla. A different order can change the last bit
//! of a value, and then a block at the edge of the terrain can change.
//!
//! - `SimplexNoise`: the 2D simplex noise of the end islands.
//! - `SmearedPerlinNoise`: the Perlin noise with the "smeared" Y of the legacy terrain noise.
//! - `BlendedNoise`: the density function `minecraft:old_blended_noise` (the 3D terrain noise).
//!
//! The 3D samplers use the arithmetic of the volume path (`addToVolume`), because chunk
//! generation fills its densities with that path.

use super::interval::Interval;
use super::random::RandomSource;

/// `Mth.floor(double)`: `(int) Math.floor(value)`. The Rust cast saturates like the Java cast.
pub fn floor(value: f64) -> i32 {
	value.floor() as i32
}

/// `Math.max(float, float)`: NaN wins, and 0.0 is more than -0.0.
pub fn java_max(a: f32, b: f32) -> f32 {
	if a.is_nan() || b.is_nan() {
		return f32::NAN;
	}
	if a == 0.0 && b == 0.0 {
		return if a.is_sign_negative() {
			b
		} else {
			a
		};
	}
	if a >= b {
		a
	} else {
		b
	}
}

/// `Math.min(float, float)`: NaN wins, and -0.0 is less than 0.0.
pub fn java_min(a: f32, b: f32) -> f32 {
	if a.is_nan() || b.is_nan() {
		return f32::NAN;
	}
	if a == 0.0 && b == 0.0 {
		return if a.is_sign_negative() {
			a
		} else {
			b
		};
	}
	if a <= b {
		a
	} else {
		b
	}
}

/// `Mth.clamp(float, float, float)`.
pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
	if value < min {
		min
	} else {
		java_min(value, max)
	}
}

/// `Mth.lerp(float, float, float)`: `start + delta * (end - start)`.
pub fn lerp(delta: f32, start: f32, end: f32) -> f32 {
	start + delta * (end - start)
}

/// `Mth.lerp2`.
pub fn lerp2(dx: f32, dy: f32, x0y0: f32, x1y0: f32, x0y1: f32, x1y1: f32) -> f32 {
	lerp(dy, lerp(dx, x0y0, x1y0), lerp(dx, x0y1, x1y1))
}

/// `Mth.lerp3`. The corner names are `x y z`, so `v101` is at x 1, y 0, z 1.
#[allow(clippy::too_many_arguments)]
pub fn lerp3(dx: f32, dy: f32, dz: f32, v000: f32, v100: f32, v010: f32, v110: f32, v001: f32, v101: f32, v011: f32, v111: f32) -> f32 {
	lerp(dz, lerp2(dx, dy, v000, v100, v010, v110), lerp2(dx, dy, v001, v101, v011, v111))
}

/// The `lerp` density function: it does not calculate when `alpha` is exactly 0 or 1.
pub fn lerp_density(alpha: f32, first: f32, second: f32) -> f32 {
	if alpha == 0.0 {
		first
	} else if alpha == 1.0 {
		second
	} else {
		lerp(alpha, first, second)
	}
}

/// `Mth.smoothstep(float)`: `t³ (t (6t - 15) + 10)`.
pub fn smoothstep(t: f32) -> f32 {
	t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// `Mth.sqrt(float)`: the double square root, cast to float.
pub fn sqrt(value: f32) -> f32 {
	(value as f64).sqrt() as f32
}

/// `GradientNoise.GRADIENT`: 12 edge directions of a cube, then 4 again for a table of 16.
const GRADIENT: [[i32; 3]; 16] = [
	[1, 1, 0],
	[-1, 1, 0],
	[1, -1, 0],
	[-1, -1, 0],
	[1, 0, 1],
	[-1, 0, 1],
	[1, 0, -1],
	[-1, 0, -1],
	[0, 1, 1],
	[0, -1, 1],
	[0, 1, -1],
	[0, -1, -1],
	[1, 1, 0],
	[0, -1, 1],
	[-1, 1, 0],
	[0, -1, -1],
];

/// `GradientNoise.ROUND_OFF`: coordinates wrap at this value, so that large coordinates keep
/// their precision.
const ROUND_OFF: f64 = 33554432.0;

/// `GradientNoise.wrap`. A value in `[-2^24, 2^24)` does not change.
fn wrap(value: f64) -> f64 {
	// Math.nextDown(16777216.0).
	let half = f64::from_bits(16777216.0f64.to_bits() - 1);
	if value >= -half && value < half {
		return value;
	}
	value - (value / ROUND_OFF + 0.5).floor() * ROUND_OFF
}

/// `GradientNoise`: a random permutation table and a random offset.
#[derive(Debug, Clone)]
struct GradientNoise {
	perms: [u8; 256],
	offset_x: f64,
	offset_y: f64,
	offset_z: f64,
}

impl GradientNoise {
	/// The offsets are `nextDouble() * offset_scale` (vanilla uses 256, and 0 for the end islands).
	fn new(random: &mut impl RandomSource, offset_scale: f64) -> Self {
		let offset_x = random.next_double() * offset_scale;
		let offset_y = random.next_double() * offset_scale;
		let offset_z = random.next_double() * offset_scale;
		let mut perms = [0u8; 256];
		for (i, p) in perms.iter_mut().enumerate() {
			*p = i as u8;
		}
		for i in 0..256 {
			let j = random.next_int_bounded(256 - i as i32) as usize;
			perms.swap(i, i + j);
		}
		Self {
			perms,
			offset_x,
			offset_y,
			offset_z,
		}
	}

	fn permute(&self, i: i32) -> i32 {
		self.perms[(i & 0xFF) as usize] as i32
	}

	fn permute_to_grad(&self, i: i32) -> [i32; 3] {
		GRADIENT[(self.permute(i) & 15) as usize]
	}

	/// `PerlinNoise.sampleAndLerp`: the point path. `ry` is the relative Y of the gradients, and
	/// `original_ry` is the relative Y of the interpolation (they differ for the smeared noise).
	#[allow(clippy::too_many_arguments)]
	fn sample_and_lerp(&self, x: i32, y: i32, z: i32, rx: f32, ry: f32, rz: f32, original_ry: f32) -> f32 {
		let n = self;
		let x0 = n.permute(x);
		let x1 = n.permute(x.wrapping_add(1));
		let xy00 = n.permute(x0.wrapping_add(y));
		let xy01 = n.permute(x0.wrapping_add(y).wrapping_add(1));
		let xy10 = n.permute(x1.wrapping_add(y));
		let xy11 = n.permute(x1.wrapping_add(y).wrapping_add(1));
		let d000 = grad_dot(n.permute(xy00.wrapping_add(z)), rx, ry, rz);
		let d100 = grad_dot(n.permute(xy10.wrapping_add(z)), rx - 1.0, ry, rz);
		let d010 = grad_dot(n.permute(xy01.wrapping_add(z)), rx, ry - 1.0, rz);
		let d110 = grad_dot(n.permute(xy11.wrapping_add(z)), rx - 1.0, ry - 1.0, rz);
		let d001 = grad_dot(n.permute(xy00.wrapping_add(z).wrapping_add(1)), rx, ry, rz - 1.0);
		let d101 = grad_dot(n.permute(xy10.wrapping_add(z).wrapping_add(1)), rx - 1.0, ry, rz - 1.0);
		let d011 = grad_dot(n.permute(xy01.wrapping_add(z).wrapping_add(1)), rx, ry - 1.0, rz - 1.0);
		let d111 = grad_dot(n.permute(xy11.wrapping_add(z).wrapping_add(1)), rx - 1.0, ry - 1.0, rz - 1.0);
		lerp3(smoothstep(rx), smoothstep(original_ry), smoothstep(rz), d000, d100, d010, d110, d001, d101, d011, d111)
	}
}

/// `GradientNoise.Gradient.dotXz(float, float)`.
fn dot_xz(g: [i32; 3], x: f32, z: f32) -> f32 {
	g[0] as f32 * x + g[2] as f32 * z
}

/// `GradientNoise.gradDot(int, float, float, float)`.
fn grad_dot(hash: i32, x: f32, y: f32, z: f32) -> f32 {
	let g = GRADIENT[(hash & 15) as usize];
	g[0] as f32 * x + g[1] as f32 * y + g[2] as f32 * z
}

/// `DensityVolume`: a box of blocks with a step on each axis. A buffer for the box has the
/// values in the order Y, then X, then Z (Y changes fastest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DensityVolume {
	pub size_x: i32,
	pub size_y: i32,
	pub size_z: i32,
	pub min_x: i32,
	pub min_y: i32,
	pub min_z: i32,
	pub step_x: i32,
	pub step_y: i32,
	pub step_z: i32,
}

impl DensityVolume {
	/// A box with a step of one block on each axis.
	pub fn new(size_x: i32, size_y: i32, size_z: i32, min_x: i32, min_y: i32, min_z: i32) -> Self {
		Self::with_steps(size_x, size_y, size_z, min_x, min_y, min_z, 1, 1, 1)
	}

	#[allow(clippy::too_many_arguments)]
	pub fn with_steps(size_x: i32, size_y: i32, size_z: i32, min_x: i32, min_y: i32, min_z: i32, step_x: i32, step_y: i32, step_z: i32) -> Self {
		assert!(size_x > 0 && size_y > 0 && size_z > 0, "Size must be positive");
		assert!(step_x > 0 && step_y > 0 && step_z > 0, "Step must be positive");
		Self {
			size_x,
			size_y,
			size_z,
			min_x,
			min_y,
			min_z,
			step_x,
			step_y,
			step_z,
		}
	}

	/// `indexUnchecked`.
	pub fn index(&self, x: i32, y: i32, z: i32) -> usize {
		(y + (x + z * self.size_x) * self.size_y) as usize
	}

	pub fn block_x(&self, x: i32) -> i32 {
		self.min_x.wrapping_add(x.wrapping_mul(self.step_x))
	}

	pub fn block_y(&self, y: i32) -> i32 {
		self.min_y.wrapping_add(y.wrapping_mul(self.step_y))
	}

	pub fn block_z(&self, z: i32) -> i32 {
		self.min_z.wrapping_add(z.wrapping_mul(self.step_z))
	}

	pub fn size(&self) -> usize {
		(self.size_x * self.size_y * self.size_z) as usize
	}

	/// `indexOfBlock`: the buffer index of a block, or `None` if the box does not have it.
	pub fn index_of_block(&self, x: i32, y: i32, z: i32) -> Option<usize> {
		let (rx, ry, rz) = (x.wrapping_sub(self.min_x), y.wrapping_sub(self.min_y), z.wrapping_sub(self.min_z));
		let inside = rx >= 0
			&& ry >= 0
			&& rz >= 0
			&& rx < self.size_x * self.step_x
			&& ry < self.size_y * self.step_y
			&& rz < self.size_z * self.step_z
			&& rx % self.step_x == 0
			&& ry % self.step_y == 0
			&& rz % self.step_z == 0;
		inside.then(|| self.index(rx / self.step_x, ry / self.step_y, rz / self.step_z))
	}
}

/// `PerlinNoise`: 3D gradient noise with smoothstep interpolation (the octave of a `NormalNoise`).
#[derive(Debug, Clone)]
pub struct PerlinNoise {
	base: GradientNoise,
}

impl PerlinNoise {
	pub fn new(random: &mut impl RandomSource) -> Self {
		Self {
			base: GradientNoise::new(random, 256.0),
		}
	}

	/// `get(double, double)`: the noise on the plane Y 0.
	pub fn get_2d(&self, x: f64, y: f64) -> f32 {
		self.get(wrap(x), 0.0, wrap(y))
	}

	/// `get(double, double, double)`: the noise at one point (the path of `sampleValue`).
	pub fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		let n = &self.base;
		let x = wrap(x) + n.offset_x;
		let y = wrap(y) + n.offset_y;
		let z = wrap(z) + n.offset_z;
		let (fx, fy, fz) = (floor(x), floor(y), floor(z));
		let rx = (x - fx as f64) as f32;
		let ry = (y - fy as f64) as f32;
		let rz = (z - fz as f64) as f32;
		self.base.sample_and_lerp(fx, fy, fz, rx, ry, rz, ry)
	}

	/// `addToVolume`: add `amplitude` times the noise at each block of `volume` to `buffer`. The
	/// coordinates are `block * scale`. This is the path of `sampleVolume`, which fills chunks.
	pub fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz_scale: f64, y_scale: f64, amplitude: f32) {
		let n = &self.base;
		let mut d = [0.0f32; 8];
		let mut g = [0.0f32; 8];
		let mut index = 0;
		for iz in 0..volume.size_z {
			let z = wrap(volume.block_z(iz) as f64 * xz_scale) + n.offset_z;
			let fz = floor(z);
			let rz = (z - fz as f64) as f32;
			let az = smoothstep(rz);
			for ix in 0..volume.size_x {
				let x = wrap(volume.block_x(ix) as f64 * xz_scale) + n.offset_x;
				let fx = floor(x);
				let rx = (x - fx as f64) as f32;
				let x0 = n.permute(fx);
				let x1 = n.permute(fx.wrapping_add(1));
				let ax = smoothstep(rx);
				let mut last_fy = i32::MIN;
				for iy in 0..volume.size_y {
					let y = wrap(volume.block_y(iy) as f64 * y_scale) + n.offset_y;
					let fy = floor(y);
					let ry = (y - fy as f64) as f32;
					let ay = smoothstep(ry);
					if last_fy != fy {
						let xy00 = n.permute(x0.wrapping_add(fy));
						let xy01 = n.permute(x0.wrapping_add(fy).wrapping_add(1));
						let xy10 = n.permute(x1.wrapping_add(fy));
						let xy11 = n.permute(x1.wrapping_add(fy).wrapping_add(1));
						// Corners in the order 000, 100, 010, 110, 001, 101, 011, 111.
						let corners = [
							(xy00, 0, false),
							(xy10, 0, true),
							(xy01, 0, false),
							(xy11, 0, true),
							(xy00, 1, false),
							(xy10, 1, true),
							(xy01, 1, false),
							(xy11, 1, true),
						];
						for (i, (p, dz, dx)) in corners.into_iter().enumerate() {
							let grad = n.permute_to_grad(p.wrapping_add(fz).wrapping_add(dz));
							let cx = if dx {
								rx - 1.0
							} else {
								rx
							};
							let cz = if dz == 1 {
								rz - 1.0
							} else {
								rz
							};
							d[i] = dot_xz(grad, cx, cz);
							g[i] = grad[1] as f32;
						}
						last_fy = fy;
					}
					let value = lerp3(
						ax,
						ay,
						az,
						d[0] + g[0] * ry,
						d[1] + g[1] * ry,
						d[2] + g[2] * (ry - 1.0),
						d[3] + g[3] * (ry - 1.0),
						d[4] + g[4] * ry,
						d[5] + g[5] * ry,
						d[6] + g[6] * (ry - 1.0),
						d[7] + g[7] * (ry - 1.0),
					);
					buffer[index] += amplitude * value;
					index += 1;
				}
			}
		}
	}
}

/// `NoiseStack` of `PerlinNoise` layers: the sum of each layer at its frequency, times its
/// amplitude.
#[derive(Debug, Clone, Default)]
pub struct NoiseStack {
	/// Each layer: the noise, its frequency, and its amplitude.
	layers: Vec<(PerlinNoise, f64, f32)>,
}

impl NoiseStack {
	pub fn add(&mut self, noise: PerlinNoise, frequency: f64, amplitude: f32) {
		self.layers.push((noise, frequency, amplitude));
	}

	/// `Builder.addStack`: add each layer of `stack` with its frequency and amplitude scaled.
	pub fn add_stack(&mut self, stack: NoiseStack, frequency: f64, amplitude: f32) {
		for (noise, f, a) in stack.layers {
			self.layers.push((noise, f * frequency, a * amplitude));
		}
	}

	pub fn layer_count(&self) -> usize {
		self.layers.len()
	}

	pub fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		let mut value = 0.0f32;
		for (noise, frequency, amplitude) in &self.layers {
			value += amplitude * noise.get(x * frequency, y * frequency, z * frequency);
		}
		value
	}

	pub fn get_2d(&self, x: f64, y: f64) -> f32 {
		let mut value = 0.0f32;
		for (noise, frequency, amplitude) in &self.layers {
			value += amplitude * noise.get_2d(x * frequency, y * frequency);
		}
		value
	}

	pub fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz_scale: f64, y_scale: f64, amplitude: f32) {
		for (noise, frequency, layer_amplitude) in &self.layers {
			noise.add_to_volume(buffer, volume, xz_scale * frequency, y_scale * frequency, amplitude * layer_amplitude);
		}
	}
}

/// `NormalNoise.INPUT_FACTOR`: the second noise of each octave has this frequency factor.
const INPUT_FACTOR: f64 = 1.0181268882175227;
/// `NormalNoise.TARGET_DEVIATION`.
const TARGET_DEVIATION: f64 = 0.3333333333333333;
/// `PerlinNoise.STANDARD_DEVIATION`.
const PERLIN_STANDARD_DEVIATION: f64 = 0.2702247831245211;

/// `NormalNoise.Normalization`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Normalization {
	Disabled,
	Enabled,
	Legacy,
}

/// `NormalNoise.Parameters`: the fields of a `worldgen/noise` file.
#[derive(Debug, Clone, PartialEq)]
pub struct NoiseParameters {
	pub base_amplitude: f64,
	pub base_octave: i32,
	pub octave_count: i32,
	pub normalize: Normalization,
	/// Empty, or one value for each octave.
	pub amplitude_modifiers: Vec<f64>,
}

impl NoiseParameters {
	/// `NormalNoise.createParity(firstOctave, amplitudes)`: the parameters that give the same
	/// noise as the old `NormalNoise` with these octave amplitudes.
	pub fn parity(first_octave: i32, amplitudes: &[f64]) -> Self {
		assert!(!amplitudes.is_empty(), "Need at least 1 amplitude");
		let modifiers = if amplitudes.iter().all(|a| *a == 1.0) {
			Vec::new()
		} else {
			amplitudes.to_vec()
		};
		Self {
			base_amplitude: parity_base_amplitude(first_octave, amplitudes),
			base_octave: first_octave,
			octave_count: amplitudes.len() as i32,
			normalize: Normalization::Enabled,
			amplitude_modifiers: modifiers,
		}
	}

	/// The value as the vanilla codec writes it: fields with the default value are left out.
	pub fn to_json(&self) -> serde_json::Value {
		let mut map = serde_json::Map::new();
		if !self.amplitude_modifiers.is_empty() {
			map.insert("amplitude_modifiers".into(), self.amplitude_modifiers.clone().into());
		}
		if self.base_amplitude != 1.0 {
			map.insert("base_amplitude".into(), self.base_amplitude.into());
		}
		map.insert("base_octave".into(), self.base_octave.into());
		match self.normalize {
			Normalization::Enabled => {}
			Normalization::Disabled => {
				map.insert("normalize".into(), false.into());
			}
			Normalization::Legacy => {
				map.insert("normalize".into(), "legacy".into());
			}
		}
		if self.octave_count != 1 {
			map.insert("octave_count".into(), self.octave_count.into());
		}
		serde_json::Value::Object(map)
	}

	fn modifier(&self, index: usize) -> f64 {
		amplitude_modifier(&self.amplitude_modifiers, index)
	}
}

fn amplitude_modifier(modifiers: &[f64], index: usize) -> f64 {
	if modifiers.is_empty() {
		1.0
	} else {
		modifiers[index]
	}
}

/// `NormalNoise.OctaveInfo`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OctaveInfo {
	index: i32,
	frequency: f64,
	amplitude: f64,
}

/// `NormalNoise.buildOctaves`.
fn build_octaves(base_octave: i32, base_amplitude: f64, octave_count: i32, normalize: bool, modifiers: &[f64]) -> Vec<OctaveInfo> {
	let mut frequency = 2.0f64.powi(base_octave);
	let mut amplitude = base_amplitude;
	if normalize {
		amplitude = base_amplitude * (0.5f64.powi(-(octave_count - 1)) / (0.5f64.powi(-octave_count) - 1.0));
	}
	let mut octaves = Vec::with_capacity(octave_count as usize);
	for i in 0..octave_count {
		let modifier = amplitude_modifier(modifiers, i as usize);
		if modifier != 0.0 {
			octaves.push(OctaveInfo {
				index: base_octave + i,
				frequency,
				amplitude: amplitude * modifier,
			});
		}
		frequency *= 2.0;
		amplitude *= 0.5;
	}
	octaves
}

/// `DoubleStream.sum`: Java adds with Kahan compensation (`Collectors.sumWithCompensation`).
fn java_double_sum(values: impl IntoIterator<Item = f64>) -> f64 {
	let (mut high, mut low, mut simple) = (0.0f64, 0.0f64, 0.0f64);
	for value in values {
		let tmp = value - low;
		let velvel = high + tmp;
		low = (velvel - high) - tmp;
		high = velvel;
		simple += value;
	}
	let sum = high - low;
	if sum.is_nan() && simple.is_infinite() {
		simple
	} else {
		sum
	}
}

/// The sum of the absolute octave amplitudes.
fn target_amplitude(octaves: &[OctaveInfo]) -> f64 {
	java_double_sum(octaves.iter().map(|o| o.amplitude.abs()))
}

/// `NormalNoise.computeNormalizationFactor`.
fn normalization_factor(target_amplitude: f64, octaves: &[OctaveInfo]) -> f64 {
	let mut variance = 0.0f64;
	for octave in octaves {
		let deviation = PERLIN_STANDARD_DEVIATION * octave.amplitude.abs();
		variance += deviation * deviation;
	}
	let input_deviation = variance.sqrt();
	if input_deviation == 0.0 {
		return 0.0;
	}
	let input_sum_deviation = input_deviation * 2.0f64.sqrt();
	target_amplitude * TARGET_DEVIATION / input_sum_deviation
}

/// `NormalNoise.computeParityNormalizationFactor`.
fn parity_normalization_factor(base_amplitude: f64, octave_count: i32, modifiers: &[f64]) -> f64 {
	let (mut min, mut max) = (i32::MAX, i32::MIN);
	for i in 0..octave_count {
		if amplitude_modifier(modifiers, i as usize) != 0.0 {
			min = min.min(i);
			max = max.max(i);
		}
	}
	let span = max.wrapping_sub(min);
	let expected_deviation = 0.1 * (1.0 + 1.0 / span.wrapping_add(1) as f64);
	base_amplitude * 0.5 * TARGET_DEVIATION / expected_deviation
}

/// `NormalNoise.computeParityBaseAmplitude`.
fn parity_base_amplitude(base_octave: i32, amplitudes: &[f64]) -> f64 {
	let octaves = build_octaves(base_octave, 1.0, amplitudes.len() as i32, true, amplitudes);
	let new_factor = normalization_factor(target_amplitude(&octaves), &octaves);
	if new_factor == 0.0 {
		return 1.0;
	}
	parity_normalization_factor(1.0, amplitudes.len() as i32, amplitudes) / new_factor
}

/// `NormalNoise`: the octaves and the normalization of a noise. `create` makes the sampler for
/// one seed.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalNoise {
	parameters: NoiseParameters,
	octaves: Vec<OctaveInfo>,
	normalization_factor: f64,
	max_value: f32,
}

impl NormalNoise {
	pub fn new(parameters: NoiseParameters) -> Self {
		let p = &parameters;
		let octaves = build_octaves(p.base_octave, p.base_amplitude, p.octave_count, p.normalize != Normalization::Disabled, &p.amplitude_modifiers);
		let mut target = target_amplitude(&octaves);
		let mut factor = normalization_factor(target, &octaves);
		if p.normalize == Normalization::Legacy && factor != 0.0 {
			let parity = parity_normalization_factor(p.base_amplitude, p.octave_count, &p.amplitude_modifiers);
			target *= parity / factor;
			factor = parity;
		}
		Self {
			max_value: (target * TARGET_DEVIATION * 6.0) as f32,
			parameters,
			octaves,
			normalization_factor: factor,
		}
	}

	pub fn parameters(&self) -> &NoiseParameters {
		&self.parameters
	}

	/// The value range is `-max_value..=max_value` (`range()`).
	pub fn max_value(&self) -> f32 {
		self.max_value
	}

	/// `create(random)`: two Perlin noises for each octave, from two positional forks of `random`
	/// and the octave seed `octave_<index>`.
	pub fn create(&self, random: &mut impl RandomSource) -> NoiseStack {
		let first = random.fork_positional();
		let second = random.fork_positional();
		let mut stack = NoiseStack::default();
		for octave in &self.octaves {
			let seed = format!("octave_{}", octave.index);
			let first_noise = PerlinNoise::new(&mut first.from_hash_of(&seed));
			let second_noise = PerlinNoise::new(&mut second.from_hash_of(&seed));
			let value_factor = (self.normalization_factor * octave.amplitude) as f32;
			stack.add(first_noise, octave.frequency, value_factor);
			stack.add(second_noise, octave.frequency * INPUT_FACTOR, value_factor);
		}
		stack
	}

	/// `createForLegacyNetherBiome(random)`: the octaves of the old nether biome noises, which
	/// take each Perlin noise from `random` in order.
	pub fn create_for_legacy_nether_biome(&self, random: &mut impl RandomSource) -> NoiseStack {
		let p = &self.parameters;
		let amplitudes: Vec<f64> = (0..p.octave_count as usize).map(|i| p.modifier(i)).collect();
		let first = legacy_fbm(random, p.base_octave, &amplitudes);
		let second = legacy_fbm(random, p.base_octave, &amplitudes);
		let value_factor = (self.normalization_factor * p.base_amplitude) as f32;
		let mut stack = NoiseStack::default();
		stack.add_stack(first, 1.0, value_factor);
		stack.add_stack(second, INPUT_FACTOR, value_factor);
		stack
	}
}

/// `LegacyFbmInitializer.createForLegacyNetherBiome`.
fn legacy_fbm(random: &mut impl RandomSource, first_octave: i32, amplitudes: &[f64]) -> NoiseStack {
	let octaves = amplitudes.len() as i32;
	let zero_index = -first_octave;
	let mut levels: Vec<Option<PerlinNoise>> = (0..octaves).map(|_| None).collect();
	let zero = PerlinNoise::new(random);
	if zero_index >= 0 && zero_index < octaves && amplitudes[zero_index as usize] != 0.0 {
		levels[zero_index as usize] = Some(zero);
	}
	for i in (0..zero_index).rev() {
		if i < octaves && amplitudes[i as usize] != 0.0 {
			levels[i as usize] = Some(PerlinNoise::new(random));
		} else {
			// `skipOctave`.
			random.consume_count(262);
		}
	}
	assert!(zero_index >= octaves - 1, "Positive octaves are temporarily disabled");
	let mut factor = 2.0f64.powi(-zero_index);
	let mut value_factor = 2.0f64.powi(octaves - 1) / (2.0f64.powi(octaves) - 1.0);
	let mut stack = NoiseStack::default();
	for (i, level) in levels.into_iter().enumerate() {
		if let Some(noise) = level {
			stack.add(noise, factor, (value_factor * amplitudes[i]) as f32);
		}
		factor *= 2.0;
		value_factor /= 2.0;
	}
	stack
}

/// The density function `minecraft:noise` without shifts (`NoiseFunction.Sampler`).
#[derive(Debug, Clone)]
pub struct NoiseSampler {
	pub noise: NoiseStack,
	pub xz_scale: f64,
	pub y_scale: f64,
}

impl NoiseSampler {
	/// `sampleValue`: the noise at `block * scale`.
	pub fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
		self.noise.get(x as f64 * self.xz_scale, y as f64 * self.y_scale, z as f64 * self.xz_scale)
	}

	/// `sampleVolume`: the buffer is set to the noise at each block of `volume`.
	pub fn sample_volume(&self, buffer: &mut [f32], volume: &DensityVolume) {
		buffer[..volume.size()].fill(0.0);
		self.noise.add_to_volume(buffer, volume, self.xz_scale, self.y_scale, 1.0);
	}

	/// `NoiseFunction.ShiftedXzSampler` and `ShiftedXyzSampler`: the noise at
	/// `block * scale + shift`. `shift_y` is `None` when the function has no Y shift (then Y is
	/// only `block * y_scale`).
	pub fn sample_shifted(&self, x: i32, y: i32, z: i32, shift_x: f32, shift_y: Option<f32>, shift_z: f32) -> f32 {
		let nx = x as f64 * self.xz_scale + shift_x as f64;
		let ny = match shift_y {
			Some(shift) => y as f64 * self.y_scale + shift as f64,
			None => y as f64 * self.y_scale,
		};
		let nz = z as f64 * self.xz_scale + shift_z as f64;
		self.noise.get(nx, ny, nz)
	}

	/// The `sampleVolume` of the shifted samplers: `shift_x`, `shift_y`, and `shift_z` are the
	/// volume values of the shift functions. Each block then uses the point path of the noise.
	pub fn sample_shifted_volume(&self, buffer: &mut [f32], volume: &DensityVolume, shift_x: &[f32], shift_y: Option<&[f32]>, shift_z: &[f32]) {
		let mut index = 0;
		for iz in 0..volume.size_z {
			let base_z = volume.block_z(iz) as f64 * self.xz_scale;
			for ix in 0..volume.size_x {
				let base_x = volume.block_x(ix) as f64 * self.xz_scale;
				for iy in 0..volume.size_y {
					let nx = base_x + shift_x[index] as f64;
					let ny = match shift_y {
						Some(shift) => volume.block_y(iy) as f64 * self.y_scale + shift[index] as f64,
						None => volume.block_y(iy) as f64 * self.y_scale,
					};
					let nz = base_z + shift_z[index] as f64;
					buffer[index] = self.noise.get(nx, ny, nz);
					index += 1;
				}
			}
		}
	}
}

/// `ShiftNoiseFunction.COORDINATE_FACTOR` and `VALUE_FACTOR`.
const SHIFT_COORDINATE_FACTOR: f64 = 0.25;
const SHIFT_VALUE_FACTOR: f32 = 4.0;

/// The kind of a shift function (`ShiftNoiseFunction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftKind {
	/// `minecraft:shift`: the noise at `(x, y, z) / 4`.
	Shift,
	/// `minecraft:shift_a`: the noise at `(x, 0, z) / 4`.
	ShiftA,
	/// `minecraft:shift_b`: the noise at `(z, x, 0) / 4`.
	ShiftB,
}

/// A shift function: 4 times its noise at a quarter of the block coordinates.
#[derive(Debug, Clone)]
pub struct ShiftSampler {
	pub kind: ShiftKind,
	pub noise: NoiseStack,
}

impl ShiftSampler {
	pub fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
		let s = SHIFT_COORDINATE_FACTOR;
		match self.kind {
			ShiftKind::Shift => self.noise.get(x as f64 * s, y as f64 * s, z as f64 * s) * SHIFT_VALUE_FACTOR,
			ShiftKind::ShiftA => self.noise.get(x as f64 * s, y as f64 * 0.0, z as f64 * s) * SHIFT_VALUE_FACTOR,
			ShiftKind::ShiftB => self.noise.get(z as f64 * s, x as f64 * s, 0.0) * SHIFT_VALUE_FACTOR,
		}
	}

	/// `sampleVolume`. `shift` and `shift_a` are a `NoiseFunction.Sampler` times 4. `shift_b`
	/// fills a transposed Z by X plane with the factor 4 in each layer amplitude, then copies each
	/// value to the Y column.
	pub fn sample_volume(&self, buffer: &mut [f32], volume: &DensityVolume) {
		let s = SHIFT_COORDINATE_FACTOR;
		match self.kind {
			ShiftKind::Shift | ShiftKind::ShiftA => {
				let y_scale = if self.kind == ShiftKind::Shift {
					s
				} else {
					0.0
				};
				buffer[..volume.size()].fill(0.0);
				self.noise.add_to_volume(buffer, volume, s, y_scale, 1.0);
				for value in &mut buffer[..volume.size()] {
					*value *= SHIFT_VALUE_FACTOR;
				}
			}
			ShiftKind::ShiftB => {
				let transposed = DensityVolume::with_steps(volume.size_z, volume.size_x, 1, volume.min_z, volume.min_x, 0, volume.step_z, volume.step_x, 1);
				let mut plane = vec![0.0f32; transposed.size()];
				self.noise.add_to_volume(&mut plane, &transposed, s, s, SHIFT_VALUE_FACTOR);
				for z in 0..volume.size_z {
					for x in 0..volume.size_x {
						let value = plane[transposed.index(z, x, 0)];
						let start = volume.index(x, 0, z);
						buffer[start..start + volume.size_y as usize].fill(value);
					}
				}
			}
		}
	}
}

/// `SimplexNoise`: 2D simplex noise.
#[derive(Debug, Clone)]
pub struct SimplexNoise {
	base: GradientNoise,
}

impl SimplexNoise {
	/// `new SimplexNoise(random, zeroOffset)`: with `zero_offset`, the noise takes the three
	/// offset values from `random` but does not use them (the end islands do this).
	pub fn new(random: &mut impl RandomSource, zero_offset: bool) -> Self {
		Self {
			base: GradientNoise::new(
				random,
				if zero_offset {
					0.0
				} else {
					256.0
				},
			),
		}
	}

	fn corner(index: i32, x: f64, y: f64, z: f64, base: f64) -> f64 {
		let mut d = base - x * x - y * y - z * z;
		if d < 0.0 {
			0.0
		} else {
			d *= d;
			let g = GRADIENT[index as usize];
			d * d * (g[0] as f64 * x + g[1] as f64 * y + g[2] as f64 * z)
		}
	}

	/// `SimplexNoise.get(double, double)`.
	pub fn get(&self, x: f64, y: f64) -> f32 {
		let sqrt_3 = 3.0f64.sqrt();
		let f2 = 0.5 * (sqrt_3 - 1.0);
		let g2 = (3.0 - sqrt_3) / 6.0;

		let x = x + self.base.offset_x;
		let y = y + self.base.offset_y;
		let skew = (x + y) * f2;
		let i = floor(x + skew);
		let j = floor(y + skew);
		let unskew = i.wrapping_add(j) as f64 * g2;
		let x0 = x - (i as f64 - unskew);
		let y0 = y - (j as f64 - unskew);
		let (i1, j1) = if x0 > y0 {
			(1, 0)
		} else {
			(0, 1)
		};
		let x1 = x0 - i1 as f64 + g2;
		let y1 = y0 - j1 as f64 + g2;
		let x2 = x0 - 1.0 + 2.0 * g2;
		let y2 = y0 - 1.0 + 2.0 * g2;
		let ii = i & 0xFF;
		let jj = j & 0xFF;
		let p = |v: i32| self.base.permute(v);
		let gi0 = p(ii + p(jj)) % 12;
		let gi1 = p(ii + i1 + p(jj + j1)) % 12;
		let gi2 = p(ii + 1 + p(jj + 1)) % 12;
		let n0 = Self::corner(gi0, x0, y0, 0.0, 0.5);
		let n1 = Self::corner(gi1, x1, y1, 0.0, 0.5);
		let n2 = Self::corner(gi2, x2, y2, 0.0, 0.5);
		(70.0 * (n0 + n1 + n2)) as f32
	}
}

/// `SmearedPerlinNoise`: Perlin noise where the Y fraction moves to a grid of `fudge_y_scale`,
/// which gives the legacy terrain its flat layers.
#[derive(Debug, Clone)]
pub struct SmearedPerlinNoise {
	base: GradientNoise,
	fudge_y_scale: f64,
}

impl SmearedPerlinNoise {
	pub fn new(random: &mut impl RandomSource, fudge_y_scale: f64) -> Self {
		Self {
			base: GradientNoise::new(random, 256.0),
			fudge_y_scale,
		}
	}

	/// `computeFudgeY(yRaw, yFraction)`.
	fn fudge_y(&self, y_raw: f64, y_fraction: f64) -> f64 {
		let value = if y_raw >= 0.0 && y_raw < y_fraction {
			y_raw
		} else {
			y_fraction
		};
		floor(value / self.fudge_y_scale + 1.0e-7f32 as f64) as f64 * self.fudge_y_scale
	}

	/// `SmearedPerlinNoise.range(fudgeYScale)`.
	pub fn range_of(fudge_y_scale: f64) -> Interval {
		Interval::of_symmetric((fudge_y_scale.abs() + 2.0) as f32)
	}

	/// `get(double, double, double)`: the point path (`sampleValue`). The gradients use the
	/// smeared relative Y, and the interpolation uses the plain relative Y.
	pub fn get(&self, x_raw: f64, y_raw: f64, z_raw: f64) -> f32 {
		let n = &self.base;
		let x = wrap(x_raw) + n.offset_x;
		let y = wrap(y_raw) + n.offset_y;
		let z = wrap(z_raw) + n.offset_z;
		let (fx, fy, fz) = (floor(x), floor(y), floor(z));
		let rx = (x - fx as f64) as f32;
		let ry = y - fy as f64;
		let rz = (z - fz as f64) as f32;
		let fudged = (ry - self.fudge_y(y_raw, ry)) as f32;
		n.sample_and_lerp(fx, fy, fz, rx, fudged, rz, ry as f32)
	}

	/// `addToVolume`: add `amplitude` times the noise at each block of `volume` to `buffer`.
	pub fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz_scale: f64, y_scale: f64, amplitude: f32) {
		let mut index = 0;
		for iz in 0..volume.size_z {
			let z = volume.block_z(iz) as f64 * xz_scale;
			for ix in 0..volume.size_x {
				let x = volume.block_x(ix) as f64 * xz_scale;
				for iy in 0..volume.size_y {
					buffer[index] += amplitude * self.sample(x, volume.block_y(iy) as f64 * y_scale, z);
					index += 1;
				}
			}
		}
	}

	/// The noise at the scaled coordinates (`block * scale`), as `addToVolume` calculates it.
	pub fn sample(&self, x_raw: f64, y_raw: f64, z_raw: f64) -> f32 {
		let n = &self.base;
		let z = wrap(z_raw) + n.offset_z;
		let zi = floor(z);
		let zf = (z - zi as f64) as f32;
		let sz = smoothstep(zf);

		let x = wrap(x_raw) + n.offset_x;
		let xi = floor(x);
		let xf = (x - xi as f64) as f32;
		let px0 = n.permute(xi);
		let px1 = n.permute(xi.wrapping_add(1));
		let sx = smoothstep(xf);

		let y = wrap(y_raw) + n.offset_y;
		let yi = floor(y);
		let y_fraction = y - yi as f64;
		let sy = smoothstep(y_fraction as f32);

		let p00 = n.permute(px0.wrapping_add(yi));
		let p01 = n.permute(px0.wrapping_add(yi).wrapping_add(1));
		let p10 = n.permute(px1.wrapping_add(yi));
		let p11 = n.permute(px1.wrapping_add(yi).wrapping_add(1));
		let corner = |p: i32, dz: i32, fx: f32, fz: f32| {
			let g = n.permute_to_grad(p.wrapping_add(zi).wrapping_add(dz));
			(dot_xz(g, fx, fz), g[1] as f32)
		};
		let (d000, y000) = corner(p00, 0, xf, zf);
		let (d100, y100) = corner(p10, 0, xf - 1.0, zf);
		let (d010, y010) = corner(p01, 0, xf, zf);
		let (d110, y110) = corner(p11, 0, xf - 1.0, zf);
		let (d001, y001) = corner(p00, 1, xf, zf - 1.0);
		let (d101, y101) = corner(p10, 1, xf - 1.0, zf - 1.0);
		let (d011, y011) = corner(p01, 1, xf, zf - 1.0);
		let (d111, y111) = corner(p11, 1, xf - 1.0, zf - 1.0);

		let yf = (y_fraction - self.fudge_y(y_raw, y_fraction)) as f32;
		lerp3(
			sx,
			sy,
			sz,
			d000 + y000 * yf,
			d100 + y100 * yf,
			d010 + y010 * (yf - 1.0),
			d110 + y110 * (yf - 1.0),
			d001 + y001 * yf,
			d101 + y101 * yf,
			d011 + y011 * (yf - 1.0),
			d111 + y111 * (yf - 1.0),
		)
	}
}

/// A `NoiseStack` of `SmearedPerlinNoise` layers (fractal Brownian motion), as
/// `BlendedNoise.createFbm` makes it.
#[derive(Debug, Clone)]
pub struct SmearedFbm {
	/// Each layer: the noise, its frequency, and its amplitude.
	layers: Vec<(SmearedPerlinNoise, f64, f32)>,
}

impl SmearedFbm {
	/// `BlendedNoise.createFbm(random, firstOctave, fudgeYScale, totalAmplitude)`. The first layer
	/// has frequency 1, and each next layer has half the frequency and twice the amplitude.
	pub fn new(random: &mut impl RandomSource, first_octave: i32, fudge_y_scale: f64, total_amplitude: f64) -> Self {
		assert!(first_octave <= 0, "firstOctave>0");
		let octaves = -first_octave + 1;
		let mut frequency = 1.0;
		let mut amplitude = total_amplitude / (2.0f64.powi(octaves) - 1.0);
		let mut layers = Vec::with_capacity(octaves as usize);
		for _ in 0..octaves {
			layers.push((SmearedPerlinNoise::new(random, fudge_y_scale * frequency), frequency, amplitude as f32));
			frequency /= 2.0;
			amplitude *= 2.0;
		}
		Self {
			layers,
		}
	}

	/// `NoiseStack.get`: the point path, at `(x, y, z) * frequency` for each layer.
	pub fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		let mut value = 0.0f32;
		for (noise, frequency, amplitude) in &self.layers {
			value += amplitude * noise.get(x * frequency, y * frequency, z * frequency);
		}
		value
	}

	/// `NoiseStack.addToVolume`: the volume path, with the scales times the frequency of each layer.
	pub fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz_scale: f64, y_scale: f64, amplitude: f32) {
		for (noise, frequency, layer_amplitude) in &self.layers {
			noise.add_to_volume(buffer, volume, xz_scale * frequency, y_scale * frequency, amplitude * layer_amplitude);
		}
	}

	/// `BlendedNoise.computeFbmRange`: the range of a stack that `new` makes with these values.
	pub fn range_of(first_octave: i32, fudge_y_scale: f64, total_amplitude: f64) -> Interval {
		let octaves = -first_octave + 1;
		let mut frequency = 1.0;
		let mut amplitude = total_amplitude / (2.0f64.powi(octaves) - 1.0);
		let mut range = Interval::of_exact(0.0);
		for _ in 0..octaves {
			let layer = Interval::mul(SmearedPerlinNoise::range_of(fudge_y_scale * frequency), Interval::of_exact(amplitude as f32));
			range = Interval::add(range, layer);
			frequency /= 2.0;
			amplitude *= 2.0;
		}
		range
	}

	/// The value at a block, with the coordinate scales of a `NoiseFunction` sampler.
	pub fn sample(&self, x: i32, y: i32, z: i32, xz_scale: f64, y_scale: f64) -> f32 {
		let mut total = 0.0f32;
		for (noise, frequency, amplitude) in &self.layers {
			let xz = xz_scale * frequency;
			let ys = y_scale * frequency;
			total += amplitude * noise.sample(x as f64 * xz, y as f64 * ys, z as f64 * xz);
		}
		total
	}
}

/// The settings of `minecraft:old_blended_noise`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendedNoiseSettings {
	pub xz_scale: f64,
	pub y_scale: f64,
	pub xz_factor: f64,
	pub y_factor: f64,
	pub smear_scale_multiplier: f64,
}

/// The density function `minecraft:old_blended_noise`: two limit noises (16 octaves) and a main
/// noise (8 octaves) that selects between them.
#[derive(Debug, Clone)]
pub struct BlendedNoise {
	min_limit: SmearedFbm,
	max_limit: SmearedFbm,
	main: SmearedFbm,
	xz_multiplier: f64,
	y_multiplier: f64,
	main_xz_scale: f64,
	main_y_scale: f64,
}

impl BlendedNoiseSettings {
	/// `xzMultiplier` and `yMultiplier`.
	pub fn multipliers(&self) -> (f64, f64) {
		(684.412 * self.xz_scale, 684.412 * self.y_scale)
	}

	/// `createFbmSet`: the min limit, max limit, and main noise stacks, in this order from `random`.
	pub fn create_fbm_set(&self, random: &mut impl RandomSource) -> [SmearedFbm; 3] {
		let (_, y_multiplier) = self.multipliers();
		let limit_smear = y_multiplier * self.smear_scale_multiplier;
		let main_smear = limit_smear / self.y_factor;
		let min_limit = SmearedFbm::new(random, -15, limit_smear, BLENDED_LIMIT_FACTOR);
		let max_limit = SmearedFbm::new(random, -15, limit_smear, BLENDED_LIMIT_FACTOR);
		let main = SmearedFbm::new(random, -7, main_smear, 12.75);
		[min_limit, max_limit, main]
	}

	/// `BlendedNoise.range`: the range of the limit noise.
	pub fn range(&self) -> Interval {
		let (_, y_multiplier) = self.multipliers();
		SmearedFbm::range_of(-15, y_multiplier * self.smear_scale_multiplier, BLENDED_LIMIT_FACTOR)
	}
}

/// `BlendedNoise.LIMIT_FACTOR`: `(double) 0.99998474F`.
const BLENDED_LIMIT_FACTOR: f64 = 0.9999847412109375;

impl BlendedNoise {
	/// `compileSampler(random)`: `random` is the source of `BlendedNoise.NOISE_SEED`.
	pub fn new(settings: BlendedNoiseSettings, random: &mut impl RandomSource) -> Self {
		let (xz_multiplier, y_multiplier) = settings.multipliers();
		let [min_limit, max_limit, main] = settings.create_fbm_set(random);
		Self {
			min_limit,
			max_limit,
			main,
			xz_multiplier,
			y_multiplier,
			main_xz_scale: xz_multiplier / settings.xz_factor,
			main_y_scale: y_multiplier / settings.y_factor,
		}
	}

	/// `lerp(clamp(main + 0.5, 0, 1), min, max)`.
	pub fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
		let alpha = clamp(self.main.sample(x, y, z, self.main_xz_scale, self.main_y_scale) + 0.5, 0.0, 1.0);
		let min = self.min_limit.sample(x, y, z, self.xz_multiplier, self.y_multiplier);
		let max = self.max_limit.sample(x, y, z, self.xz_multiplier, self.y_multiplier);
		lerp_density(alpha, min, max)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn wrap_keeps_small_values() {
		assert_eq!(wrap(12345.5), 12345.5);
		assert_eq!(wrap(-16777216.0), -16777216.0);
		assert_eq!(wrap(16777216.0), 16777216.0 - ROUND_OFF);
		assert_eq!(wrap(50000000.0), 50000000.0 - ROUND_OFF);
	}

	#[test]
	fn java_min_and_max_order_signed_zeros() {
		assert!(java_max(-0.0, 0.0).is_sign_positive());
		assert!(java_max(0.0, -0.0).is_sign_positive());
		assert!(java_min(0.0, -0.0).is_sign_negative());
		assert!(java_max(f32::NAN, 1.0).is_nan());
		assert_eq!(clamp(5.0, -1.0, 1.0), 1.0);
		assert_eq!(clamp(-5.0, -1.0, 1.0), -1.0);
	}

	#[test]
	fn smoothstep_ends() {
		assert_eq!(smoothstep(0.0), 0.0);
		assert_eq!(smoothstep(1.0), 1.0);
		assert_eq!(smoothstep(0.5), 0.5);
	}
}
