//! Dripstone and sulfur speleothems.

use super::cave::add;
use super::placement::{IntProvider, Pos};
use super::predicate::BlockSet;
use super::vegetation::{HORIZONTAL, block, relative, set, water_at, with_waterlogged};
use super::{HeightmapType, Region};
use crate::worldgen::carver::{mth_cos, mth_sin};
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{DRIPSTONE_BLOCK, WATER};
use scaffolding_core::instance::block::{ALL_FACES, block_name, is_air, with_property};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub enum FloatProvider {
	Constant(f32),
	Uniform { min: f32, max: f32 },
	ClampedNormal { mean: f32, deviation: f32, min: f32, max: f32 },
}

impl FloatProvider {
	fn sample(&self, random: &mut impl RandomSource) -> f32 {
		match *self {
			Self::Constant(value) => value,
			Self::Uniform {
				min,
				max,
			} => min + random.next_float() * (max - min),
			Self::ClampedNormal {
				mean,
				deviation,
				min,
				max,
			} => (mean + random.next_gaussian() as f32 * deviation).clamp(min, max),
		}
	}
}

fn air_or_water(state: i32) -> bool {
	is_air(state) || block_name(state) == Some("minecraft:water")
}

fn lava(state: i32) -> bool {
	block_name(state) == Some("minecraft:lava")
}

fn base_stone(state: i32) -> bool {
	static STONE: OnceLock<BlockSet> = OnceLock::new();
	STONE.get_or_init(|| BlockSet::tag("minecraft:base_stone_overworld")).contains(state)
}

fn at_y((x, _, z): Pos, y: i32) -> Pos {
	(x, y, z)
}

/// Scan from an open position, checking the first obstruction in each direction.
fn scan_column(region: &Region, pos: Pos, range: i32, valid_edge: impl Fn(i32) -> bool) -> (Option<i32>, Option<i32>) {
	if !air_or_water(block(region, pos)) {
		return (None, None);
	}
	let scan = |direction| {
		let mut y = pos.1;
		for _ in 1..range {
			if !air_or_water(block(region, at_y(pos, y))) {
				break;
			}
			y += direction;
		}
		valid_edge(block(region, at_y(pos, y))).then_some(y)
	};
	(scan(-1), scan(1))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeleothemBlocks {
	pub base: i32,
	pub pointed: i32,
	pub replaceable: BlockSet,
}

impl SpeleothemBlocks {
	fn is_base(&self, state: i32) -> bool {
		state == self.base || self.replaceable.contains(state)
	}

	fn place_base(&self, region: &mut Region, pos: Pos) -> bool {
		if !self.replaceable.contains(block(region, pos)) {
			return false;
		}
		set(region, pos, self.base);
		true
	}

	fn grow(&self, region: &mut Region, mut pos: Pos, direction: i32, height: i32, merge: bool) {
		if !self.is_base(block(region, at_y(pos, pos.1 - direction))) {
			return;
		}
		let tip_direction = if direction == 1 {
			"up"
		} else {
			"down"
		};
		let pointed = with_property(self.pointed, "vertical_direction", tip_direction).unwrap_or(self.pointed);
		for i in 0..height {
			let thickness = match height - i {
				1 if merge => "tip_merge",
				1 => "tip",
				2 => "frustum",
				_ if i == 0 => "base",
				_ => "middle",
			};
			let state = with_property(pointed, "thickness", thickness).unwrap_or(pointed);
			set(region, pos, with_waterlogged(state, water_at(block(region, pos))));
			pos.1 += direction;
		}
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Speleothem {
	pub blocks: SpeleothemBlocks,
	pub tall_chance: f32,
	pub spread_chance: f32,
	pub radius_two_chance: f32,
	pub radius_three_chance: f32,
}

impl Speleothem {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		let above = self.blocks.is_base(block(region, at_y(origin, origin.1 + 1)));
		let below = self.blocks.is_base(block(region, at_y(origin, origin.1 - 1)));
		let direction = match (above, below) {
			(true, true) => {
				if random.next_bool() {
					-1
				} else {
					1
				}
			}
			(true, false) => -1,
			(false, true) => 1,
			(false, false) => return false,
		};
		let root = at_y(origin, origin.1 - direction);
		self.blocks.place_base(region, root);
		for face in HORIZONTAL {
			if random.next_float() > self.spread_chance {
				continue;
			}
			let pos = relative(root, face);
			self.blocks.place_base(region, pos);
			if random.next_float() <= self.radius_two_chance {
				let pos = relative(pos, ALL_FACES[random.next_int_bounded(6) as usize]);
				self.blocks.place_base(region, pos);
				if random.next_float() <= self.radius_three_chance {
					let pos = relative(pos, ALL_FACES[random.next_int_bounded(6) as usize]);
					self.blocks.place_base(region, pos);
				}
			}
		}
		let tall = random.next_float() < self.tall_chance && air_or_water(block(region, at_y(origin, origin.1 + direction)));
		self.blocks.grow(region, origin, direction, 1 + i32::from(tall), false);
		true
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeleothemCluster {
	pub blocks: SpeleothemBlocks,
	pub search_range: i32,
	pub height: IntProvider,
	pub radius: IntProvider,
	pub max_height_difference: i32,
	pub height_deviation: i32,
	pub base_thickness: IntProvider,
	pub density: FloatProvider,
	pub wetness: FloatProvider,
	pub edge_chance: f32,
	pub edge_distance: i32,
	pub height_bias_distance: i32,
}

impl SpeleothemCluster {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		if !air_or_water(block(region, origin)) {
			return false;
		}
		let height = self.height.sample(random);
		let wetness = self.wetness.sample(random);
		let density = self.density.sample(random);
		let xr = self.radius.sample(random);
		let zr = self.radius.sample(random);
		for dx in -xr..=xr {
			for dz in -zr..=zr {
				let edge = (xr - dx.abs()).min(zr - dz.abs());
				let fraction = (edge as f32 / self.edge_distance as f32).clamp(0.0, 1.0);
				let chance = f64::from(self.edge_chance + fraction * (1.0 - self.edge_chance));
				let pos = add(origin, (dx, 0, dz));
				self.place_column(region, random, pos, dx.abs() + dz.abs(), (height, wetness, density), chance);
			}
		}
		true
	}

	fn place_column(&self, region: &mut Region, random: &mut impl RandomSource, pos: Pos, distance: i32, (height, wetness, density): (i32, f32, f32), chance: f64) {
		let (mut floor, ceiling) = scan_column(region, pos, self.search_range, |state| !air_or_water(state));
		if floor.is_none() && ceiling.is_none() {
			return;
		}
		if random.next_float() < wetness
			&& let Some(y) = floor
			&& self.can_place_pool(region, at_y(pos, y))
		{
			set(region, at_y(pos, y), WATER);
			floor = Some(y - 1);
		}
		let mut down = 0;
		if random.next_double() < chance
			&& let Some(y) = ceiling
			&& !lava(block(region, at_y(pos, y)))
		{
			self.place_base_layer(region, random, at_y(pos, y), 1);
			down = self.sample_height(random, distance, density, floor.map_or(height, |floor| height.min(y - floor)));
		}
		let mut up = 0;
		if random.next_double() < chance
			&& let Some(y) = floor
			&& !lava(block(region, at_y(pos, y)))
		{
			self.place_base_layer(region, random, at_y(pos, y), -1);
			up = if ceiling.is_some() {
				(down + random.next_int_between_inclusive(-self.max_height_difference, self.max_height_difference)).max(0)
			} else {
				self.sample_height(random, distance, density, height)
			};
		}
		let bounds = floor.zip(ceiling);
		if let Some((lo, hi)) = bounds
			&& hi - down <= lo + up
		{
			let bottom = random.next_int_between_inclusive((hi - down).max(lo + 1), (lo + up).min(hi - 1) + 1);
			down = hi - bottom;
			up = bottom - 1 - lo;
		}
		let merge = random.next_bool() && down > 0 && up > 0 && bounds.is_some_and(|(lo, hi)| down + up == hi - lo - 1);
		if let Some(y) = ceiling {
			self.blocks.grow(region, at_y(pos, y - 1), -1, down, merge);
		}
		if let Some(y) = floor {
			self.blocks.grow(region, at_y(pos, y + 1), 1, up, merge);
		}
	}

	fn sample_height(&self, random: &mut impl RandomSource, distance: i32, density: f32, max: i32) -> i32 {
		if random.next_float() > density {
			return 0;
		}
		let fraction = (f64::from(distance) / f64::from(self.height_bias_distance)).clamp(0.0, 1.0);
		let half = f64::from(max) / 2.0;
		let mean = (half + fraction * -half) as f32;
		(mean + random.next_gaussian() as f32 * self.height_deviation as f32).clamp(0.0, max as f32) as i32
	}

	fn place_base_layer(&self, region: &mut Region, random: &mut impl RandomSource, mut pos: Pos, direction: i32) {
		for _ in 0..self.base_thickness.sample(random) {
			if !self.blocks.place_base(region, pos) {
				break;
			}
			pos.1 += direction;
		}
	}

	fn can_place_pool(&self, region: &Region, pos: Pos) -> bool {
		let state = block(region, pos);
		block_name(state) != Some("minecraft:water")
			&& state != self.blocks.base
			&& block_name(state) != block_name(self.blocks.pointed)
			&& !water_at(block(region, at_y(pos, pos.1 + 1)))
			&& HORIZONTAL.into_iter().all(|face| {
				let state = block(region, relative(pos, face));
				base_stone(state) || water_at(state)
			})
			&& {
				let below = block(region, at_y(pos, pos.1 - 1));
				base_stone(below) || water_at(below)
			}
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct LargeDripstone {
	pub replaceable: BlockSet,
	pub search_range: i32,
	pub min_radius: i32,
	pub max_radius: i32,
	pub height_scale: FloatProvider,
	pub radius_to_height: f32,
	pub ceiling_bluntness: FloatProvider,
	pub floor_bluntness: FloatProvider,
	pub wind_speed: FloatProvider,
	pub min_wind_radius: i32,
	pub min_wind_bluntness: f32,
}

impl LargeDripstone {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		let (Some(floor), Some(ceiling)) = scan_column(region, origin, self.search_range, |state| state == DRIPSTONE_BLOCK || lava(state) || self.replaceable.contains(state)) else {
			return false;
		};
		let height = ceiling - floor - 1;
		if height < 4 {
			return false;
		}
		let max = ((height as f32 * self.radius_to_height) as i32).clamp(self.min_radius, self.max_radius);
		let radius = random.next_int_between_inclusive(self.min_radius, max);
		let mut stalactite = ColumnShape {
			root: at_y(origin, ceiling - 1),
			direction: -1,
			radius,
			bluntness: f64::from(self.ceiling_bluntness.sample(random)),
			scale: f64::from(self.height_scale.sample(random)),
		};
		let mut stalagmite = ColumnShape {
			root: at_y(origin, floor + 1),
			direction: 1,
			radius,
			bluntness: f64::from(self.floor_bluntness.sample(random)),
			scale: f64::from(self.height_scale.sample(random)),
		};
		let wind = (radius >= self.min_wind_radius && stalactite.bluntness >= f64::from(self.min_wind_bluntness) && stalagmite.bluntness >= f64::from(self.min_wind_bluntness)).then(|| {
			let speed = self.wind_speed.sample(random);
			let angle = f64::from(random.next_float() * std::f32::consts::PI);
			Wind {
				y: origin.1,
				x_speed: f64::from(mth_cos(angle) * speed),
				z_speed: f64::from(mth_sin(angle) * speed),
				max: 16 - radius,
			}
		});
		let ceiling_embedded = stalactite.embed(region, wind);
		let floor_embedded = stalagmite.embed(region, wind);
		if ceiling_embedded {
			stalactite.place(region, random, wind);
		}
		if floor_embedded {
			stalagmite.place(region, random, wind);
		}
		true
	}
}

#[derive(Clone, Copy)]
struct Wind {
	y: i32,
	x_speed: f64,
	z_speed: f64,
	max: i32,
}

fn wind_offset(pos: Pos, wind: Option<Wind>) -> Pos {
	if let Some(wind) = wind {
		let dy = f64::from(wind.y - pos.1);
		let x = ((wind.x_speed * dy).floor() as i32).clamp(-wind.max, wind.max);
		let z = ((wind.z_speed * dy).floor() as i32).clamp(-wind.max, wind.max);
		add(pos, (x, 0, z))
	} else {
		pos
	}
}

struct ColumnShape {
	root: Pos,
	direction: i32,
	radius: i32,
	bluntness: f64,
	scale: f64,
}

impl ColumnShape {
	fn height_at(&self, distance: f32) -> i32 {
		let r = f64::from(distance).max(self.bluntness) / f64::from(self.radius) * 0.384;
		let height = self.scale * (0.75 * r.powf(4.0 / 3.0) - r.powf(2.0 / 3.0) - (1.0 / 3.0) * r.ln());
		(height.max(0.0) / 0.384 * f64::from(self.radius)) as i32
	}

	fn embed(&mut self, region: &Region, wind: Option<Wind>) -> bool {
		while self.radius > 1 {
			let mut root = self.root;
			for _ in 0..self.height_at(0.0).min(10) {
				if lava(block(region, root)) {
					return false;
				}
				if circle_embedded(region, wind_offset(root, wind), self.radius) {
					self.root = root;
					return true;
				}
				root.1 -= self.direction;
			}
			self.radius /= 2;
		}
		false
	}

	fn place(&self, region: &mut Region, random: &mut impl RandomSource, wind: Option<Wind>) {
		for dx in -self.radius..=self.radius {
			for dz in -self.radius..=self.radius {
				let distance = ((dx * dx + dz * dz) as f32).sqrt();
				if distance > self.radius as f32 {
					continue;
				}
				let mut height = self.height_at(distance);
				if height <= 0 {
					continue;
				}
				if f64::from(random.next_float()) < 0.2 {
					height = (height as f32 * (0.8 + random.next_float() * (1.0 - 0.8))) as i32;
				}
				let mut pos = add(self.root, (dx, 0, dz));
				let max_y = if self.direction > 0 {
					region.height_at(HeightmapType::WorldSurfaceWg, pos.0, pos.2)
				} else {
					i32::MAX
				};
				let mut emerged = false;
				for _ in 0..height {
					if pos.1 >= max_y {
						break;
					}
					let target = wind_offset(pos, wind);
					let state = block(region, target);
					if air_or_water(state) || lava(state) {
						emerged = true;
						set(region, target, DRIPSTONE_BLOCK);
					} else if emerged && base_stone(state) {
						break;
					}
					pos.1 += self.direction;
				}
			}
		}
	}
}

fn circle_embedded(region: &Region, center: Pos, radius: i32) -> bool {
	let embedded = |pos| {
		let state = block(region, pos);
		!air_or_water(state) && !lava(state)
	};
	if !embedded(center) {
		return false;
	}
	let mut angle = 0.0f32;
	while angle < std::f32::consts::TAU {
		let dx = (mth_cos(f64::from(angle)) * radius as f32) as i32;
		let dz = (mth_sin(f64::from(angle)) * radius as f32) as i32;
		if !embedded(add(center, (dx, 0, dz))) {
			return false;
		}
		angle += 6.0 / radius as f32;
	}
	true
}
