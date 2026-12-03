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
}

/// `GradientNoise.Gradient.dotXz(float, float)`.
fn dot_xz(g: [i32; 3], x: f32, z: f32) -> f32 {
	g[0] as f32 * x + g[2] as f32 * z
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
			base: GradientNoise::new(random, if zero_offset { 0.0 } else { 256.0 }),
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
		let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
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

impl BlendedNoise {
	/// `compileSampler(random)`: `random` is the source of `BlendedNoise.NOISE_SEED`.
	pub fn new(settings: BlendedNoiseSettings, random: &mut impl RandomSource) -> Self {
		let xz_multiplier = 684.412 * settings.xz_scale;
		let y_multiplier = 684.412 * settings.y_scale;
		let limit_smear = y_multiplier * settings.smear_scale_multiplier;
		let main_smear = limit_smear / settings.y_factor;
		let min_limit = SmearedFbm::new(random, -15, limit_smear, 0.9999847412109375);
		let max_limit = SmearedFbm::new(random, -15, limit_smear, 0.9999847412109375);
		let main = SmearedFbm::new(random, -7, main_smear, 12.75);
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
