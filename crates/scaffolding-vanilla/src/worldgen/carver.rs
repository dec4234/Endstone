//! The vanilla 26.3 carvers (`generateCarvers`): a port of `WorldCarver`, `CaveWorldCarver`,
//! `CanyonWorldCarver`, and `CarvingMask` from the bytecode.
//!
//! In 26.3 a carver does not change blocks. It only marks the blocks of its tunnels in a carving
//! mask (`CarverOutput.carve`). `NoiseBasedChunkGenerator.applyCarvingMask` then sets the blocks
//! of the mask with the aquifer, and replaces the dirt under carved grass with the top material.
//! This module has the first part: the carvers, the start loop, and the mask. The overworld
//! generator applies the mask.
//!
//! The math is in `float` and `double` as in vanilla, with the sine table of `Mth`.
//!
//! In 26.3 the Nether cave carver (`minecraft:nether_cave`) is a `minecraft:cave` carver with its
//! own configuration. The Nether generator applies its mask with the disabled aquifer.

use super::material::VerticalAnchor;
use super::random::{LegacyRandom, RandomSource, WorldgenRandom};
use super::seed::GenerationSeeds;
use scaffolding_core::ChunkPos;
use serde_json::{Value, json};
use std::sync::OnceLock;

/// A `float` as the data pack writes it: the shortest decimal form of the float.
fn float_json(value: f32) -> Value {
	value.to_string().parse::<f64>().map_or(Value::Null, |v| json!(v))
}

/// The sine table of `Mth`: `(float) Math.sin(i / 10430.378350470453)` for 65536 steps.
fn sin_table() -> &'static [f32] {
	static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
	TABLE.get_or_init(|| (0..65536).map(|i| (i as f64 / 10430.378350470453).sin() as f32).collect())
}

/// `Mth.sin(double)`: a value from the sine table.
pub fn mth_sin(value: f64) -> f32 {
	sin_table()[((value * 10430.378350470453) as i64 & 65535) as usize]
}

/// `Mth.cos(double)`: a value from the sine table, a quarter turn later.
pub fn mth_cos(value: f64) -> f32 {
	sin_table()[((value * 10430.378350470453 + 16384.0) as i64 & 65535) as usize]
}

/// `WorldGenerationContext`: the generation starts at `min_y` and is `height` blocks high.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerationContext {
	pub min_y: i32,
	pub height: i32,
}

/// `FloatProvider`: the float value providers that the carvers use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FloatProvider {
	/// `ConstantFloat`. It does not use the random.
	Constant(f32),
	/// `UniformFloat`: `min` (inclusive) to `max` (exclusive).
	Uniform { min: f32, max: f32 },
	/// `TrapezoidFloat`.
	Trapezoid { min: f32, max: f32, plateau: f32 },
}

impl FloatProvider {
	/// `FloatProvider.sample`.
	pub fn sample(&self, random: &mut impl RandomSource) -> f32 {
		match *self {
			Self::Constant(value) => value,
			Self::Uniform {
				min,
				max,
			} => random_between(random, min, max),
			Self::Trapezoid {
				min,
				max,
				plateau,
			} => {
				let range = max - min;
				let half = (range - plateau) / 2.0;
				let rest = range - half;
				min + random.next_float() * rest + random.next_float() * half
			}
		}
	}
}

impl FloatProvider {
	/// The data pack form: a constant is a bare number.
	pub fn to_json(&self) -> Value {
		match *self {
			Self::Constant(value) => float_json(value),
			Self::Uniform {
				min,
				max,
			} => json!({ "type": "minecraft:uniform", "min_inclusive": float_json(min), "max_exclusive": float_json(max) }),
			Self::Trapezoid {
				min,
				max,
				plateau,
			} => json!({ "type": "minecraft:trapezoid", "min": float_json(min), "max": float_json(max), "plateau": float_json(plateau) }),
		}
	}
}

/// `Mth.randomBetween(random, min, max)` for floats.
fn random_between(random: &mut impl RandomSource, min: f32, max: f32) -> f32 {
	random.next_float() * (max - min) + min
}

/// `UniformHeight`: a Y from `min` to `max` (both inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UniformHeight {
	pub min: VerticalAnchor,
	pub max: VerticalAnchor,
}

impl UniformHeight {
	/// `UniformHeight.sample`. An empty range gives `min` and does not use the random.
	pub fn sample(&self, random: &mut impl RandomSource, context: &GenerationContext) -> i32 {
		let min = self.min.resolve(context.min_y, context.height);
		let max = self.max.resolve(context.min_y, context.height);
		if min > max {
			return min;
		}
		random.next_int_bounded(max - min + 1) + min
	}
}

/// `VeryBiasedToBottomInt`: an integer from `min` to `max` (both inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VeryBiasedToBottom {
	pub min: i32,
	pub max: i32,
}

impl VeryBiasedToBottom {
	/// `VeryBiasedToBottomInt.sample`.
	pub fn sample(&self, random: &mut impl RandomSource) -> i32 {
		let a = random.next_int_bounded(self.max - self.min + 1) + 1;
		let b = random.next_int_bounded(a) + 1;
		self.min + random.next_int_bounded(b)
	}
}

/// `CarvingMask`: the blocks of one chunk that the carvers mark. The Y range of the mask is
/// `min_y..=max_y`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarvingMask {
	min_y: i32,
	max_y: i32,
	height: i32,
	bits: Vec<u64>,
}

impl CarvingMask {
	/// An empty mask for `min_y..=max_y`. `max_y` must not be less than `min_y`.
	pub fn new(min_y: i32, max_y: i32) -> Self {
		let height = (max_y - min_y + 1).max(0);
		Self {
			min_y,
			max_y,
			height,
			bits: vec![0; (256 * height as usize).div_ceil(64)],
		}
	}

	pub fn min_y(&self) -> i32 {
		self.min_y
	}

	pub fn max_y(&self) -> i32 {
		self.max_y
	}

	/// `getIndex`: the bit of a block. `x` and `z` are local to the chunk.
	fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
		let inside = (0..16).contains(&x) && (0..16).contains(&z) && (self.min_y..=self.max_y).contains(&y);
		inside.then(|| ((y - self.min_y) + (z + (x << 4)) * self.height) as usize)
	}

	/// `carve`: mark a block. `x` and `z` are local to the chunk. A block outside the mask is
	/// ignored.
	pub fn carve(&mut self, x: i32, y: i32, z: i32) {
		if let Some(index) = self.index(x, y, z) {
			self.bits[index / 64] |= 1 << (index % 64);
		}
	}

	/// True if the block is marked. `x` and `z` are local to the chunk.
	pub fn get(&self, x: i32, y: i32, z: i32) -> bool {
		self.index(x, y, z).is_some_and(|index| self.bits[index / 64] & (1 << (index % 64)) != 0)
	}

	/// `isEmpty`.
	pub fn is_empty(&self) -> bool {
		self.bits.iter().all(|&word| word == 0)
	}

	/// The number of marked blocks.
	pub fn count(&self) -> usize {
		self.bits.iter().map(|word| word.count_ones() as usize).sum()
	}

	fn is_set(&self, index: usize) -> bool {
		self.bits[index / 64] & (1 << (index % 64)) != 0
	}

	/// `visit`: call `visitor(x, z, min_y, max_y)` for each run of marked blocks in a column, in
	/// the vanilla order. The columns come in the order X, then Z, and the runs of a column from
	/// the bottom up. `x` and `z` are local to the chunk.
	pub fn visit(&self, mut visitor: impl FnMut(u8, u8, i32, i32)) {
		let total = 256 * self.height as usize;
		let mut start = 0;
		while start < total {
			if start % 64 == 0 && self.bits[start / 64] == 0 {
				start += 64;
				continue;
			}
			if !self.is_set(start) {
				start += 1;
				continue;
			}
			let mut end = start;
			while end + 1 < total && self.is_set(end + 1) {
				end += 1;
			}
			// `visitSegment`: split the run at the column edges.
			let height = self.height as usize;
			for column in start / height..=end / height {
				let base = column * height;
				let min = start.saturating_sub(base) as i32 + self.min_y;
				let max = (end - base).min(height - 1) as i32 + self.min_y;
				visitor(((column >> 4) & 15) as u8, (column & 15) as u8, min, max);
			}
			start = end + 1;
		}
	}
}

/// `WorldCarver.carveEllipsoid`: mark the blocks of one ellipsoid in the chunk. `skip` is the
/// `CarveSkipChecker`: it gets the relative position in the ellipsoid and the Y of the block.
#[allow(clippy::too_many_arguments)]
fn carve_ellipsoid(chunk: ChunkPos, x: f64, y: f64, z: f64, horizontal_radius: f64, vertical_radius: f64, mask: &mut CarvingMask, skip: impl Fn(f64, f64, f64, i32) -> bool) {
	let (min_block_x, min_block_z) = (chunk.x * 16, chunk.z * 16);
	let (middle_x, middle_z) = ((min_block_x + 8) as f64, (min_block_z + 8) as f64);
	let max_distance = 16.0 + horizontal_radius * 2.0;
	if (x - middle_x).abs() > max_distance || (z - middle_z).abs() > max_distance {
		return;
	}
	let min_x = ((x - horizontal_radius).floor() as i32 - min_block_x - 1).max(0);
	let max_x = ((x + horizontal_radius).floor() as i32 - min_block_x).min(15);
	let min_y = ((y - vertical_radius).floor() as i32 - 1).max(mask.min_y());
	let max_y = ((y + vertical_radius).floor() as i32 + 1).min(mask.max_y());
	let min_z = ((z - horizontal_radius).floor() as i32 - min_block_z - 1).max(0);
	let max_z = ((z + horizontal_radius).floor() as i32 - min_block_z).min(15);
	for local_x in min_x..=max_x {
		let dx = ((min_block_x + local_x) as f64 + 0.5 - x) / horizontal_radius;
		for local_z in min_z..=max_z {
			let dz = ((min_block_z + local_z) as f64 + 0.5 - z) / horizontal_radius;
			if dx * dx + dz * dz >= 1.0 {
				continue;
			}
			let mut block_y = max_y;
			while block_y > min_y {
				let dy = (block_y as f64 - 0.5 - y) / vertical_radius;
				if !skip(dx, dy, dz, block_y) {
					mask.carve(local_x, block_y, local_z);
				}
				block_y -= 1;
			}
		}
	}
}

/// `WorldCarver.canReach`: true if the rest of a tunnel can still reach the chunk.
fn can_reach(chunk: ChunkPos, x: f64, z: f64, step: i32, count: i32, thickness: f32) -> bool {
	let dx = x - (chunk.x * 16 + 8) as f64;
	let dz = z - (chunk.z * 16 + 8) as f64;
	let remaining = (count - step) as f64;
	let reach = (thickness + 2.0 + 16.0) as f64;
	dx * dx + dz * dz - remaining * remaining <= reach * reach
}

/// `CaveWorldCarver`: caves with rooms and branching tunnels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaveCarver {
	pub probability: f32,
	pub y: UniformHeight,
	pub count: VeryBiasedToBottom,
	pub thickness: FloatProvider,
	pub weird_thickness_bias: bool,
	pub room_vertical_radius_multiplier: FloatProvider,
	pub horizontal_radius_multiplier: FloatProvider,
	pub vertical_radius_multiplier: FloatProvider,
	pub start_vertical_radius_multiplier: FloatProvider,
	pub floor_level: FloatProvider,
}

/// The cave skip check: below the floor level, or outside the ellipsoid.
fn cave_should_skip(floor_level: f64, dx: f64, dy: f64, dz: f64) -> bool {
	dy <= floor_level || dx * dx + dy * dy + dz * dz >= 1.0
}

impl CaveCarver {
	/// `getRange() * 2 - 1` chunks, in blocks: the length of the tunnels.
	const MAX_DISTANCE: i32 = (4 * 2 - 1) * 16;

	fn thickness(&self, random: &mut impl RandomSource) -> f32 {
		let mut thickness = self.thickness.sample(random);
		if self.weird_thickness_bias && random.next_int_bounded(10) == 0 {
			let a = random.next_float();
			let b = random.next_float();
			thickness *= a * b * 3.0 + 1.0;
		}
		thickness
	}

	/// `carve`: the caves that start in `source` and reach `chunk`.
	pub fn carve(&self, context: &GenerationContext, random: &mut impl RandomSource, chunk: ChunkPos, source: ChunkPos, mask: &mut CarvingMask) {
		let count = self.count.sample(random);
		for _ in 0..count {
			let x = (source.x * 16 + random.next_int_bounded(16)) as f64;
			let y = self.y.sample(random, context) as f64;
			let z = (source.z * 16 + random.next_int_bounded(16)) as f64;
			let horizontal = self.horizontal_radius_multiplier.sample(random) as f64;
			let vertical = self.vertical_radius_multiplier.sample(random) as f64;
			let start_vertical = self.start_vertical_radius_multiplier.sample(random) as f64;
			let floor_level = self.floor_level.sample(random) as f64;
			let skip = move |dx: f64, dy: f64, dz: f64, _y: i32| cave_should_skip(floor_level, dx, dy, dz);
			let mut tunnels = 1;
			if random.next_int_bounded(4) == 0 {
				let room_vertical = self.room_vertical_radius_multiplier.sample(random) as f64;
				let thickness = 1.0 + random.next_float() * 6.0;
				let horizontal_radius = 1.5 + (mth_sin(std::f32::consts::FRAC_PI_2 as f64) * thickness) as f64;
				let vertical_radius = horizontal_radius * room_vertical;
				carve_ellipsoid(chunk, x + 1.0, y, z, horizontal_radius, vertical_radius, mask, skip);
				tunnels += random.next_int_bounded(4);
			}
			for _ in 0..tunnels {
				let yaw = random.next_float() * (std::f32::consts::PI * 2.0);
				let pitch = (random.next_float() - 0.5) / 4.0;
				let thickness = self.thickness(random);
				let branch_count = Self::MAX_DISTANCE - random.next_int_bounded(Self::MAX_DISTANCE / 4);
				let tunnel = Tunnel {
					x,
					y,
					z,
					horizontal_multiplier: horizontal,
					vertical_multiplier: vertical,
					thickness,
					yaw,
					pitch,
					start: 0,
					count: branch_count,
					vertical_ratio: start_vertical,
				};
				self.create_tunnel(chunk, random.next_long(), tunnel, mask, &skip);
			}
		}
	}

	/// `createTunnel`: one tunnel, which can split in two.
	fn create_tunnel(&self, chunk: ChunkPos, seed: i64, tunnel: Tunnel, mask: &mut CarvingMask, skip: &impl Fn(f64, f64, f64, i32) -> bool) {
		let Tunnel {
			mut x,
			mut y,
			mut z,
			horizontal_multiplier,
			vertical_multiplier,
			thickness,
			mut yaw,
			mut pitch,
			start,
			count,
			vertical_ratio,
		} = tunnel;
		let mut random = LegacyRandom::new(seed);
		let split = random.next_int_bounded(count / 2) + count / 4;
		let steep = random.next_int_bounded(6) == 0;
		let mut yaw_delta = 0.0f32;
		let mut pitch_delta = 0.0f32;
		for step in start..count {
			let horizontal_radius = 1.5 + (mth_sin((std::f32::consts::PI * step as f32 / count as f32) as f64) * thickness) as f64;
			let vertical_radius = horizontal_radius * vertical_ratio;
			let cos_pitch = mth_cos(pitch as f64);
			x += (mth_cos(yaw as f64) * cos_pitch) as f64;
			y += mth_sin(pitch as f64) as f64;
			z += (mth_sin(yaw as f64) * cos_pitch) as f64;
			pitch *= if steep {
				0.92
			} else {
				0.7
			};
			pitch += pitch_delta * 0.1;
			yaw += yaw_delta * 0.1;
			pitch_delta *= 0.9;
			yaw_delta *= 0.75;
			pitch_delta += next_delta(&mut random) * 2.0;
			yaw_delta += next_delta(&mut random) * 4.0;
			if step == split && thickness > 1.0 {
				for side in [-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2] {
					let seed = random.next_long();
					let branch = Tunnel {
						x,
						y,
						z,
						horizontal_multiplier,
						vertical_multiplier,
						thickness: random.next_float() * 0.5 + 0.5,
						yaw: yaw + side,
						pitch: pitch / 3.0,
						start: step,
						count,
						vertical_ratio: 1.0,
					};
					self.create_tunnel(chunk, seed, branch, mask, skip);
				}
				return;
			}
			if random.next_int_bounded(4) == 0 {
				continue;
			}
			if !can_reach(chunk, x, z, step, count, thickness) {
				return;
			}
			carve_ellipsoid(chunk, x, y, z, horizontal_radius * horizontal_multiplier, vertical_radius * vertical_multiplier, mask, skip);
		}
	}
}

/// `(nextFloat() - nextFloat()) * nextFloat()`, in the Java order.
fn next_delta(random: &mut impl RandomSource) -> f32 {
	let a = random.next_float();
	let b = random.next_float();
	(a - b) * random.next_float()
}

/// The arguments of `createTunnel`.
#[derive(Debug, Clone, Copy)]
struct Tunnel {
	x: f64,
	y: f64,
	z: f64,
	horizontal_multiplier: f64,
	vertical_multiplier: f64,
	thickness: f32,
	yaw: f32,
	pitch: f32,
	start: i32,
	count: i32,
	vertical_ratio: f64,
}

/// `CanyonWorldCarver.Shape`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanyonShape {
	pub distance_factor: FloatProvider,
	pub thickness: FloatProvider,
	pub width_smoothness: i32,
	pub horizontal_radius_factor: FloatProvider,
	pub vertical_radius_default_factor: f32,
	pub vertical_radius_center_factor: f32,
	pub y_scale: FloatProvider,
}

/// `CanyonWorldCarver`: long and deep ravines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanyonCarver {
	pub probability: f32,
	pub y: UniformHeight,
	pub vertical_rotation: FloatProvider,
	pub shape: CanyonShape,
}

impl CanyonCarver {
	/// `carve`: the canyon that starts in `source`, in `chunk`.
	pub fn carve(&self, context: &GenerationContext, random: &mut impl RandomSource, chunk: ChunkPos, source: ChunkPos, mask: &mut CarvingMask) {
		let max_distance = (4 * 2 - 1) * 16;
		let x = (source.x * 16 + random.next_int_bounded(16)) as f64;
		let y = self.y.sample(random, context);
		let z = (source.z * 16 + random.next_int_bounded(16)) as f64;
		let yaw = random.next_float() * (std::f32::consts::PI * 2.0);
		let pitch = self.vertical_rotation.sample(random);
		let y_scale = self.shape.y_scale.sample(random) as f64;
		let thickness = self.shape.thickness.sample(random);
		let count = (max_distance as f32 * self.shape.distance_factor.sample(random)) as i32;
		let seed = random.next_long();
		self.do_carve(context, chunk, seed, x, y as f64, z, thickness, yaw, pitch, count, y_scale, mask);
	}

	/// `doCarve`.
	#[allow(clippy::too_many_arguments)]
	fn do_carve(
		&self,
		context: &GenerationContext,
		chunk: ChunkPos,
		seed: i64,
		mut x: f64,
		mut y: f64,
		mut z: f64,
		thickness: f32,
		mut yaw: f32,
		mut pitch: f32,
		count: i32,
		y_scale: f64,
		mask: &mut CarvingMask,
	) {
		let mut random = LegacyRandom::new(seed);
		let width_factors = self.width_factors(context, &mut random);
		let mut yaw_delta = 0.0f32;
		let mut pitch_delta = 0.0f32;
		let min_y = context.min_y;
		let skip = |dx: f64, dy: f64, dz: f64, block_y: i32| {
			let factor = width_factors.get((block_y - min_y - 1) as usize).copied().unwrap_or(1.0);
			(dx * dx + dz * dz) * factor as f64 + dy * dy / 6.0 >= 1.0
		};
		for step in 0..count {
			let mut horizontal_radius = 1.5 + (mth_sin((step as f32 * std::f32::consts::PI / count as f32) as f64) * thickness) as f64;
			let mut vertical_radius = horizontal_radius * y_scale;
			horizontal_radius *= self.shape.horizontal_radius_factor.sample(&mut random) as f64;
			vertical_radius = self.update_vertical_radius(&mut random, vertical_radius, count as f32, step as f32);
			let cos_pitch = mth_cos(pitch as f64);
			let sin_pitch = mth_sin(pitch as f64);
			x += (mth_cos(yaw as f64) * cos_pitch) as f64;
			y += sin_pitch as f64;
			z += (mth_sin(yaw as f64) * cos_pitch) as f64;
			pitch *= 0.7;
			pitch += pitch_delta * 0.05;
			yaw += yaw_delta * 0.05;
			pitch_delta *= 0.8;
			yaw_delta *= 0.5;
			pitch_delta += next_delta(&mut random) * 2.0;
			yaw_delta += next_delta(&mut random) * 4.0;
			if random.next_int_bounded(4) == 0 {
				continue;
			}
			if !can_reach(chunk, x, z, step, count, thickness) {
				return;
			}
			carve_ellipsoid(chunk, x, y, z, horizontal_radius, vertical_radius, mask, skip);
		}
	}

	/// `initWidthFactors`: the squared width factor of each Y of the generation.
	fn width_factors(&self, context: &GenerationContext, random: &mut impl RandomSource) -> Vec<f32> {
		let mut factors = Vec::with_capacity(context.height.max(0) as usize);
		let mut factor = 1.0f32;
		for i in 0..context.height {
			if i == 0 || random.next_int_bounded(self.shape.width_smoothness) == 0 {
				let a = random.next_float();
				factor = 1.0 + a * random.next_float();
			}
			factors.push(factor * factor);
		}
		factors
	}

	/// `updateVerticalRadius`.
	fn update_vertical_radius(&self, random: &mut impl RandomSource, vertical_radius: f64, count: f32, step: f32) -> f64 {
		let center = 1.0 - (0.5 - step / count).abs() * 2.0;
		let factor = self.shape.vertical_radius_default_factor + self.shape.vertical_radius_center_factor * center;
		factor as f64 * vertical_radius * random_between(random, 0.75, 1.0) as f64
	}
}

/// A configured carver (`worldgen/carver`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Carver {
	Cave(CaveCarver),
	Canyon(CanyonCarver),
}

impl Carver {
	/// The data pack form of a cave carver (`worldgen/carver`), or `None` for a canyon carver.
	pub fn to_json(&self) -> Option<Value> {
		let Self::Cave(cave) = self else { return None };
		let mut value = json!({
			"type": "minecraft:cave",
			"probability": float_json(cave.probability),
			"y": { "type": "minecraft:uniform", "min_inclusive": cave.y.min.to_json(), "max_inclusive": cave.y.max.to_json() },
			"count": { "type": "minecraft:very_biased_to_bottom", "min_inclusive": cave.count.min, "max_inclusive": cave.count.max },
			"thickness": cave.thickness.to_json(),
			"room_vertical_radius_multiplier": cave.room_vertical_radius_multiplier.to_json(),
			"horizontal_radius_multiplier": cave.horizontal_radius_multiplier.to_json(),
			"vertical_radius_multiplier": cave.vertical_radius_multiplier.to_json(),
			"floor_level": cave.floor_level.to_json(),
		});
		if cave.start_vertical_radius_multiplier != FloatProvider::Constant(1.0) {
			value["start_vertical_radius_multiplier"] = cave.start_vertical_radius_multiplier.to_json();
		}
		if cave.weird_thickness_bias {
			value["weird_thickness_bias"] = json!(true);
		}
		Some(value)
	}

	/// `isStartChunk`: `nextFloat() <= probability`.
	pub fn is_start_chunk(&self, random: &mut impl RandomSource) -> bool {
		let probability = match self {
			Self::Cave(c) => c.probability,
			Self::Canyon(c) => c.probability,
		};
		random.next_float() <= probability
	}

	/// `carve`: mark the blocks in `chunk` of the carver that starts in `source`.
	pub fn carve(&self, context: &GenerationContext, random: &mut impl RandomSource, chunk: ChunkPos, source: ChunkPos, mask: &mut CarvingMask) {
		match self {
			Self::Cave(c) => c.carve(context, random, chunk, source, mask),
			Self::Canyon(c) => c.carve(context, random, chunk, source, mask),
		}
	}
}

const CAVE_THICKNESS: FloatProvider = FloatProvider::Trapezoid {
	min: 0.0,
	max: 3.0,
	plateau: 1.0,
};

/// The configured carver `minecraft:cave`.
pub const CAVE: Carver = Carver::Cave(CaveCarver {
	probability: 0.15,
	y: UniformHeight {
		min: VerticalAnchor::AboveBottom(8),
		max: VerticalAnchor::Absolute(180),
	},
	count: VeryBiasedToBottom {
		min: 0,
		max: 14,
	},
	thickness: CAVE_THICKNESS,
	weird_thickness_bias: true,
	room_vertical_radius_multiplier: FloatProvider::Uniform {
		min: 0.1,
		max: 0.9,
	},
	horizontal_radius_multiplier: FloatProvider::Uniform {
		min: 0.7,
		max: 1.4,
	},
	vertical_radius_multiplier: FloatProvider::Uniform {
		min: 0.8,
		max: 1.3,
	},
	start_vertical_radius_multiplier: FloatProvider::Constant(1.0),
	floor_level: FloatProvider::Uniform {
		min: -1.0,
		max: -0.4,
	},
});

/// The configured carver `minecraft:cave_extra_underground`: `cave` below Y 48, with a lower
/// probability.
pub const CAVE_EXTRA_UNDERGROUND: Carver = Carver::Cave(CaveCarver {
	probability: 0.07,
	y: UniformHeight {
		min: VerticalAnchor::AboveBottom(8),
		max: VerticalAnchor::Absolute(47),
	},
	count: VeryBiasedToBottom {
		min: 0,
		max: 14,
	},
	thickness: CAVE_THICKNESS,
	weird_thickness_bias: true,
	room_vertical_radius_multiplier: FloatProvider::Uniform {
		min: 0.1,
		max: 0.9,
	},
	horizontal_radius_multiplier: FloatProvider::Uniform {
		min: 0.7,
		max: 1.4,
	},
	vertical_radius_multiplier: FloatProvider::Uniform {
		min: 0.8,
		max: 1.3,
	},
	start_vertical_radius_multiplier: FloatProvider::Constant(1.0),
	floor_level: FloatProvider::Uniform {
		min: -1.0,
		max: -0.4,
	},
});

/// The configured carver `minecraft:canyon`.
pub const CANYON: Carver = Carver::Canyon(CanyonCarver {
	probability: 0.01,
	y: UniformHeight {
		min: VerticalAnchor::Absolute(10),
		max: VerticalAnchor::Absolute(67),
	},
	vertical_rotation: FloatProvider::Uniform {
		min: -0.125,
		max: 0.125,
	},
	shape: CanyonShape {
		distance_factor: FloatProvider::Uniform {
			min: 0.75,
			max: 1.0,
		},
		thickness: FloatProvider::Trapezoid {
			min: 0.0,
			max: 6.0,
			plateau: 2.0,
		},
		width_smoothness: 3,
		horizontal_radius_factor: FloatProvider::Uniform {
			min: 0.75,
			max: 1.0,
		},
		vertical_radius_default_factor: 1.0,
		vertical_radius_center_factor: 0.0,
		y_scale: FloatProvider::Constant(3.0),
	},
});

/// The configured carver `minecraft:nether_cave`: wider and taller caves in the whole Nether
/// generation range.
pub const NETHER_CAVE: Carver = Carver::Cave(CaveCarver {
	probability: 0.2,
	y: UniformHeight {
		min: VerticalAnchor::Absolute(0),
		max: VerticalAnchor::BelowTop(1),
	},
	count: VeryBiasedToBottom {
		min: 0,
		max: 9,
	},
	thickness: FloatProvider::Trapezoid {
		min: 0.0,
		max: 6.0,
		plateau: 2.0,
	},
	weird_thickness_bias: false,
	room_vertical_radius_multiplier: FloatProvider::Constant(0.5),
	horizontal_radius_multiplier: FloatProvider::Constant(1.0),
	vertical_radius_multiplier: FloatProvider::Constant(1.0),
	start_vertical_radius_multiplier: FloatProvider::Constant(5.0),
	floor_level: FloatProvider::Constant(-0.7),
});

/// The carvers of each Nether biome. In 26.3 each Nether biome has only `nether_cave`.
pub const NETHER_CARVERS: [Carver; 1] = [NETHER_CAVE];

/// The carvers of each overworld biome, in the order of the biome (`carvers` of the biome JSON).
/// In 26.3 each overworld biome has the same list.
pub const OVERWORLD_CARVERS: [Carver; 3] = [CAVE, CAVE_EXTRA_UNDERGROUND, CANYON];

/// The first part of `NoiseBasedChunkGenerator.generateCarvers`: the carving mask of `chunk`.
///
/// Each chunk in a radius of 8 chunks (X first, then Z, from -8 to 8) can start each carver of
/// its biome. The random of a carver is `GenerationSeeds::carver` with the index of the carver
/// in the list. `carvers` gives the list of the biome of a chunk. `upgrading` is
/// `ChunkAccess.isUpgrading` (false for a new chunk).
pub fn carving_mask<'c>(seeds: &GenerationSeeds, context: &GenerationContext, chunk: ChunkPos, upgrading: bool, mut carvers: impl FnMut(ChunkPos) -> &'c [Carver]) -> CarvingMask {
	let top_margin = if upgrading {
		0
	} else {
		7
	};
	let max_y = context.min_y + context.height - 1 - top_margin;
	let mut mask = CarvingMask::new(context.min_y + 1, max_y);
	for dx in -8..=8 {
		for dz in -8..=8 {
			let source = ChunkPos::new(chunk.x + dx, chunk.z + dz);
			for (index, carver) in carvers(source).iter().enumerate() {
				let mut random: WorldgenRandom = seeds.carver(index as i32, source.x, source.z);
				if carver.is_start_chunk(&mut random) {
					carver.carve(context, &mut random, chunk, source, &mut mask);
				}
			}
		}
	}
	mask
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The sine table is the table of `Mth` in 26.3. The value is `h = h * 31 + bits` over the
	/// float bits of the 65536 entries, from `Mth.SIN` in Java.
	#[test]
	fn the_sine_table_matches_vanilla() {
		let hash = sin_table().iter().fold(0i64, |h, v| h.wrapping_mul(31).wrapping_add(v.to_bits() as i32 as i64));
		assert_eq!(hash, 9167626833669154782);
		assert_eq!(mth_sin(0.0), 0.0);
		assert_eq!(mth_cos(0.0), 1.0);
		assert_eq!(mth_sin(-std::f64::consts::FRAC_PI_2), -1.0);
	}

	#[test]
	fn the_mask_visits_runs_of_each_column() {
		let mut mask = CarvingMask::new(-63, 312);
		assert!(mask.is_empty());
		mask.carve(0, 312, 0);
		mask.carve(0, -63, 1);
		mask.carve(0, -62, 1);
		mask.carve(0, 10, 1);
		mask.carve(15, 0, 15);
		mask.carve(16, 0, 0);
		mask.carve(0, 313, 0);
		assert_eq!(mask.count(), 5);
		let mut runs = Vec::new();
		mask.visit(|x, z, min, max| runs.push((x, z, min, max)));
		assert_eq!(runs, vec![(0, 0, 312, 312), (0, 1, -63, -62), (0, 1, 10, 10), (15, 15, 0, 0)]);
	}

	#[test]
	fn the_value_providers_match_the_java_math() {
		let mut random = LegacyRandom::new(42);
		let a = random.next_float();
		let b = random.next_float();
		let mut random = LegacyRandom::new(42);
		assert_eq!(CAVE_THICKNESS.sample(&mut random), 0.0 + a * 2.0 + b * 1.0);
		let mut random = LegacyRandom::new(42);
		let uniform = FloatProvider::Uniform {
			min: 0.7,
			max: 1.4,
		};
		assert_eq!(uniform.sample(&mut random), a * (1.4f32 - 0.7) + 0.7);
		let context = GenerationContext {
			min_y: -64,
			height: 384,
		};
		let height = UniformHeight {
			min: VerticalAnchor::AboveBottom(8),
			max: VerticalAnchor::BelowTop(1),
		};
		let mut random = LegacyRandom::new(7);
		for _ in 0..100 {
			assert!((-56..=318).contains(&height.sample(&mut random, &context)));
		}
	}
}
