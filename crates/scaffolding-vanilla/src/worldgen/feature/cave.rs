//! Ice spikes, amethyst geodes, and monster rooms.

use super::Region;
use super::placement::{IntProvider, Pos};
use super::predicate::{BlockPredicate, BlockSet, Fluid, is_solid};
use super::provider::PlantStateProvider;
use super::vegetation::{HORIZONTAL, block, relative, set, with_waterlogged};
use crate::worldgen::noise::{NoiseParameters, NormalNoise};
use crate::worldgen::random::{LegacyRandom, Random, RandomSource, WorldgenRandom};
use sandstone::protocol::game::world::block_states::{AIR, CAVE_AIR, CHEST, COBBLESTONE, MOSSY_COBBLESTONE, SPAWNER};
use sandstone::protocol::packets::packet_parts::block::BlockFace::{self, Bottom, North};
use scaffolding_core::instance::block::{ALL_FACES, block_name, face_name, is_air, opposite, with_property};
use scaffolding_core::instance::placement::is_face_sturdy;
use std::sync::OnceLock;

pub(super) fn add((x, y, z): Pos, (dx, dy, dz): Pos) -> Pos {
	(x + dx, y + dy, z + dz)
}

pub(super) fn distance_squared(a: Pos, b: Pos) -> f64 {
	let dx = f64::from(a.0) - f64::from(b.0);
	let dy = f64::from(a.1) - f64::from(b.1);
	let dz = f64::from(a.2) - f64::from(b.2);
	dx * dx + dy * dy + dz * dz
}

#[derive(Debug, Clone, PartialEq)]
pub struct IceSpike {
	pub state: i32,
	pub ground: BlockPredicate,
	pub replaceable: BlockPredicate,
}

impl IceSpike {
	fn can_replace(&self, region: &Region, pos: Pos) -> bool {
		is_air(block(region, pos)) || self.replaceable.test(region, pos)
	}

	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, mut origin: Pos) -> bool {
		while origin.1 > region.min_y() + 2 && is_air(block(region, origin)) {
			origin.1 -= 1;
		}
		if !self.ground.test(region, origin) {
			return false;
		}
		origin.1 += random.next_int_bounded(4);
		let height = random.next_int_bounded(4) + 7;
		let width = height / 4 + random.next_int_bounded(2);
		if width > 1 && random.next_int_bounded(60) == 0 {
			origin.1 += 10 + random.next_int_bounded(30);
		}
		for dy in 0..height {
			let scale = (1.0 - dy as f32 / height as f32) * width as f32;
			let radius = scale.ceil() as i32;
			for dx in -radius..=radius {
				for dz in -radius..=radius {
					let x = dx.abs() as f32 - 0.25;
					let z = dz.abs() as f32 - 0.25;
					if (dx != 0 || dz != 0) && x * x + z * z > scale * scale {
						continue;
					}
					if (dx.abs() == radius || dz.abs() == radius) && random.next_float() > 0.75 {
						continue;
					}
					let upper = add(origin, (dx, dy, dz));
					if self.can_replace(region, upper) {
						set(region, upper, self.state);
					}
					let lower = add(origin, (dx, -dy, dz));
					if dy != 0 && radius > 1 && self.can_replace(region, lower) {
						set(region, lower, self.state);
					}
				}
			}
		}
		let radius = (width - 1).clamp(0, 1);
		for dx in -radius..=radius {
			for dz in -radius..=radius {
				let mut pos = add(origin, (dx, -1, dz));
				let mut run = if dx.abs() == 1 && dz.abs() == 1 {
					random.next_int_bounded(5)
				} else {
					50
				};
				while pos.1 > 50 && (self.can_replace(region, pos) || block(region, pos) == self.state) {
					set(region, pos, self.state);
					pos.1 -= 1;
					run -= 1;
					if run <= 0 {
						pos.1 -= random.next_int_bounded(5) + 1;
						run = random.next_int_bounded(5);
					}
				}
			}
		}
		true
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Geode {
	pub filling: PlantStateProvider,
	pub inner: PlantStateProvider,
	pub alternate: PlantStateProvider,
	pub middle: PlantStateProvider,
	pub outer: PlantStateProvider,
	pub buds: Vec<i32>,
	pub protected: BlockSet,
	pub invalid: BlockSet,
	pub invalid_threshold: i32,
	pub layers: [f64; 4],
	pub crack_chance: f64,
	pub crack_size: f64,
	pub crack_point_offset: i32,
	pub bud_chance: f64,
	pub alternate_chance: f64,
	pub buds_require_alternate: bool,
	pub wall_distance: IntProvider,
	pub max_wall_distance: i32,
	pub distribution_points: IntProvider,
	pub point_offset: IntProvider,
	pub min_offset: i32,
	pub max_offset: i32,
	pub noise_multiplier: f64,
}

impl Geode {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		let count = self.distribution_points.sample(random);
		let mut noise_random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(region.seed())));
		let noise = NormalNoise::new(NoiseParameters::parity(-4, &[1.0])).create(&mut noise_random);
		let adjustment = f64::from(count) / f64::from(self.max_wall_distance);
		let [filling, inner, middle, outer] = self.layers;
		let filling = 1.0 / filling.sqrt();
		let [inner, middle, outer] = [inner, middle, outer].map(|value| 1.0 / (value + adjustment).sqrt());
		let crack_adjustment = if count > 3 {
			adjustment
		} else {
			0.0
		};
		let crack = 1.0 / (self.crack_size + random.next_double() / 2.0 + crack_adjustment).sqrt();
		let generate_crack = f64::from(random.next_float()) < self.crack_chance;
		let mut points = Vec::new();
		let mut invalid = 0;
		for _ in 0..count {
			let pos = add(origin, (self.wall_distance.sample(random), self.wall_distance.sample(random), self.wall_distance.sample(random)));
			let state = block(region, pos);
			if is_air(state) || self.invalid.contains(state) {
				invalid += 1;
				if invalid > self.invalid_threshold {
					return false;
				}
			}
			points.push((pos, self.point_offset.sample(random)));
		}
		let crack_points = generate_crack.then(|| {
			let index = random.next_int_bounded(4);
			let offset = count * 2 + 1;
			let x = if index == 0 || index == 2 {
				offset
			} else {
				0
			};
			let z = if index == 1 || index == 2 {
				offset
			} else {
				0
			};
			[7, 5, 1].map(|y| add(origin, (x, y, z)))
		});
		let mut buds = Vec::new();
		for dz in self.min_offset..=self.max_offset {
			for dy in self.min_offset..=self.max_offset {
				for dx in self.min_offset..=self.max_offset {
					let pos = add(origin, (dx, dy, dz));
					let perturbation = f64::from(noise.get(pos.0.into(), pos.1.into(), pos.2.into())) * self.noise_multiplier;
					let contribution = |source, offset| 1.0 / (distance_squared(pos, source) + f64::from(offset)).sqrt() + perturbation;
					let shell: f64 = points.iter().map(|&(source, offset)| contribution(source, offset)).sum();
					if shell < outer {
						continue;
					}
					let provider = if shell >= filling {
						&self.filling
					} else if crack_points.is_some_and(|points| points.into_iter().map(|p| contribution(p, self.crack_point_offset)).sum::<f64>() >= crack) {
						set_unless_protected(region, pos, AIR, &self.protected);
						for face in ALL_FACES {
							let (x, y, z) = relative(pos, face);
							if Fluid::of(region.block(x, y, z)) != Fluid::Empty {
								region.schedule_fluid_tick(x, y, z);
							}
						}
						continue;
					} else if shell >= inner {
						let use_alternate = f64::from(random.next_float()) < self.alternate_chance;
						let provider = if use_alternate {
							&self.alternate
						} else {
							&self.inner
						};
						let state = provider.sample(region, random, pos);
						if let Some(state) = state {
							set_unless_protected(region, pos, state, &self.protected);
						}
						if (!self.buds_require_alternate || use_alternate) && f64::from(random.next_float()) < self.bud_chance {
							buds.push(pos);
						}
						continue;
					} else if shell >= middle {
						&self.middle
					} else {
						&self.outer
					};
					if let Some(state) = provider.sample(region, random, pos) {
						set_unless_protected(region, pos, state, &self.protected);
					}
				}
			}
		}
		if !self.buds.is_empty() {
			for bud in buds {
				let state = self.buds[random.next_int_bounded(self.buds.len() as i32) as usize];
				for direction in ALL_FACES {
					let pos = relative(bud, direction);
					let old = block(region, pos);
					let source_water = block_name(old) == Some("minecraft:water") && Fluid::of(old) == Fluid::Water;
					if is_air(old) || source_water {
						let state = with_property(state, "facing", face_name(direction)).unwrap_or(state);
						set_unless_protected(region, pos, with_waterlogged(state, source_water), &self.protected);
						break;
					}
				}
			}
		}
		true
	}
}

fn set_unless_protected(region: &mut Region, pos: Pos, state: i32, protected: &BlockSet) -> bool {
	!protected.contains(block(region, pos)) && set(region, pos, state)
}

pub(super) fn place_monster_room(region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
	static PROTECTED: OnceLock<BlockSet> = OnceLock::new();
	let protected = PROTECTED.get_or_init(|| BlockSet::tag("minecraft:features_cannot_replace"));
	let xr = random.next_int_bounded(2) + 2;
	let zr = random.next_int_bounded(2) + 2;
	let (wall_x, wall_z) = (xr + 1, zr + 1);
	let mut holes = 0;
	for dx in -wall_x..=wall_x {
		for dy in -1..=4 {
			for dz in -wall_z..=wall_z {
				let pos = add(origin, (dx, dy, dz));
				let state = block(region, pos);
				if (dy == -1 || dy == 4) && !is_solid(state) {
					return false;
				}
				if dy == 0 && (dx.abs() == wall_x || dz.abs() == wall_z) && is_air(state) && is_air(block(region, add(pos, (0, 1, 0)))) {
					holes += 1;
				}
			}
		}
	}
	if !(1..=5).contains(&holes) {
		return false;
	}
	for dx in -wall_x..=wall_x {
		for dy in (-1..=3).rev() {
			for dz in -wall_z..=wall_z {
				let pos = add(origin, (dx, dy, dz));
				let state = block(region, pos);
				let chest = block_name(state) == Some("minecraft:chest");
				if dy != -1 && dx.abs() != wall_x && dz.abs() != wall_z {
					if !chest && state != SPAWNER {
						set_unless_protected(region, pos, CAVE_AIR, protected);
					}
				} else if pos.1 >= region.min_y() && !is_solid(block(region, relative(pos, Bottom))) {
					set(region, pos, CAVE_AIR);
				} else if is_solid(state) && !chest {
					let wall = if dy == -1 && random.next_int_bounded(4) != 0 {
						MOSSY_COBBLESTONE
					} else {
						COBBLESTONE
					};
					set_unless_protected(region, pos, wall, protected);
				}
			}
		}
	}
	for _ in 0..2 {
		for _ in 0..3 {
			let pos = add(origin, (random.next_int_between_inclusive(-xr, xr), 0, random.next_int_between_inclusive(-zr, zr)));
			if !is_air(block(region, pos)) || HORIZONTAL.into_iter().filter(|&face| is_solid(block(region, relative(pos, face)))).count() != 1 {
				continue;
			}
			let facing = chest_facing(region, pos);
			let chest = with_property(CHEST, "facing", face_name(facing)).unwrap_or(CHEST);
			if set_unless_protected(region, pos, chest, protected) {
				region.set_loot_table(pos.0, pos.1, pos.2, random, "minecraft:chests/simple_dungeon");
			}
			break;
		}
	}
	if set_unless_protected(region, origin, SPAWNER, protected) {
		const MOBS: [&str; 4] = ["minecraft:skeleton", "minecraft:zombie", "minecraft:zombie", "minecraft:spider"];
		let mob = MOBS[random.next_int_bounded(4) as usize];
		region.set_spawner_entity(origin.0, origin.1, origin.2, mob);
	}
	true
}

pub(crate) fn chest_facing(region: &Region, pos: Pos) -> BlockFace {
	let solid_render = |face| {
		let state = block(region, relative(pos, face));
		ALL_FACES.into_iter().all(|side| is_face_sturdy(state, side))
	};
	if HORIZONTAL.into_iter().any(|face| block_name(block(region, relative(pos, face))) == Some("minecraft:chest")) {
		return North;
	}
	let mut walls = HORIZONTAL.into_iter().filter(|&face| solid_render(face));
	if let Some(wall) = walls.next()
		&& walls.next().is_none()
	{
		return opposite(wall);
	}
	let mut facing = North;
	if solid_render(facing) {
		facing = opposite(facing);
	}
	if solid_render(facing) {
		facing = match facing {
			BlockFace::South => BlockFace::West,
			_ => BlockFace::East,
		};
	}
	if solid_render(facing) {
		facing = opposite(facing);
	}
	facing
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::carver::GenerationContext;
	use crate::worldgen::feature::{ProtoChunk, overworld::overworld_placed_features};
	use crate::worldgen::random::XoroshiroRandom;
	use scaffolding_core::instance::block::default_state;
	use scaffolding_core::instance::dimension::DimensionType;
	use scaffolding_core::{Chunk, ChunkPos};

	#[test]
	fn cave_features_match_vanilla() {
		let stone = default_state("minecraft:stone").unwrap();
		let snow = default_state("minecraft:snow_block").unwrap();
		let deepslate = default_state("minecraft:deepslate").unwrap();
		let sulfur = default_state("minecraft:sulfur").unwrap();
		// Return value, changed block count, block-state hash, and next random draw
		// from the 26.3 server for seeds 12345, 1001, and -42.
		let cases = [
			(
				"ice_spike",
				[
					(true, 252, 0x05deb43fe1915eb6u64, 491527983),
					(true, 160, 0x92e259bb2858900bu64, -1278544104),
					(true, 175, 0x82b656b476540a00u64, 1123539075),
				],
			),
			(
				"amethyst_geode",
				[
					(true, 4012, 0x089e719d2839d8f7u64, -1676071546),
					(true, 4003, 0xc2a2488d741fb7b4u64, -1711727204),
					(true, 3970, 0xa4d38c7f73988d34u64, 138755210),
				],
			),
			(
				"monster_room",
				[
					(true, 311, 0x967a90d9e79828e0u64, 1596821344),
					(true, 311, 0xaddd981eb84e0de8u64, -552093365),
					(true, 401, 0x316ac4cbda2b0db0u64, 1514966680),
				],
			),
			(
				"large_dripstone",
				[
					(true, 32, 0x9179193a0021e481u64, 62812820),
					(true, 748, 0x34829eabf935d874u64, 1269676308),
					(true, 1412, 0x5f24b35a78861698u64, -1305183178),
				],
			),
			(
				"dripstone_cluster",
				[
					(true, 766, 0x75885abe8f2d1969u64, -459978047),
					(true, 935, 0x1e318ad2b191040du64, -975515139),
					(true, 1102, 0xe1de5f87273d3657u64, 2144799079),
				],
			),
			(
				"sulfur_spike_cluster",
				[
					(true, 87, 0x4078f117018394afu64, 1080866220),
					(true, 41, 0xf1988bfda4991a47u64, -1643298111),
					(true, 131, 0xd29312766a68d785u64, 1345543350),
				],
			),
			(
				"pointed_dripstone",
				[
					(true, 7, 0xdbd989003e0ab16cu64, -870005927),
					(true, 12, 0xdd6ea8483dd21798u64, -954771182),
					(true, 4, 0x6a2456ab70664236u64, 1289690075),
				],
			),
			(
				"sulfur_spike",
				[
					(true, 1, 0x5ea05cc136debc9du64, -870005927),
					(true, 2, 0x1b0dce96ff0a1cfeu64, -954771182),
					(true, 1, 0x5ea05cc136debc9du64, 1289690075),
				],
			),
			(
				"sculk_patch_deep_dark",
				[
					(true, 503, 0x5b11db0ff50dec17u64, 1827627515),
					(false, 413, 0x8e1f3b3b0f7a993fu64, 1635521806),
					(true, 451, 0x594b78120b513a55u64, 1757685661),
				],
			),
			(
				"moss_patch",
				[
					(true, 311, 0xe13de6a87227e904u64, 609670414),
					(true, 350, 0xc4808e55dbf6a9f6u64, -1707951816),
					(true, 385, 0x2ca8c9abdcf039cau64, 893816341),
				],
			),
			(
				"moss_patch_ceiling",
				[
					(true, 260, 0xacf25e5da2f739bdu64, -1432547771),
					(true, 323, 0x9e82b9b2e8cd7ac2u64, -1332433469),
					(true, 364, 0x6a2f8e1999ebf4dcu64, 101215747),
				],
			),
			(
				"lush_caves_clay",
				[
					(true, 489, 0x4254cb09475e5125u64, -1132274406),
					(true, 512, 0xe77dd1f4959c1d40u64, -350191505),
					(true, 684, 0x22b4c3eb4a03ccf4u64, -1278686151),
				],
			),
		];
		for (name, expected) in cases {
			let placed = match name {
				"moss_patch" => "lush_caves_vegetation",
				"moss_patch_ceiling" => "lush_caves_ceiling_vegetation",
				_ => name,
			};
			let key = format!("minecraft:{placed}");
			let feature = overworld_placed_features().iter().find(|feature| feature.key == key).unwrap();
			let base = |x, y, z| match name {
				"ice_spike" => {
					if y < 64 {
						snow
					} else {
						AIR
					}
				}
				"amethyst_geode" => stone,
				"monster_room" => {
					if (y == 64 || y == 65) && x >= 11 && z == 8 {
						CAVE_AIR
					} else {
						deepslate
					}
				}
				"sculk_patch_deep_dark" => {
					if y < 64 {
						deepslate
					} else {
						CAVE_AIR
					}
				}
				_ => {
					let ceiling = if name == "large_dripstone" {
						91
					} else {
						74
					};
					if (62..ceiling).contains(&y) {
						CAVE_AIR
					} else if name.starts_with("sulfur") {
						sulfur
					} else {
						stone
					}
				}
			};
			let mut chunks = Vec::new();
			for cz in -1..=1 {
				for cx in -1..=1 {
					let mut chunk = Chunk::new(
						ChunkPos {
							x: cx,
							z: cz,
						},
						&DimensionType::OVERWORLD,
					);
					for z in 0..16 {
						for x in 0..16 {
							for y in -64..320 {
								let state = base(cx * 16 + i32::from(x), y, cz * 16 + i32::from(z));
								if state != AIR {
									chunk.set_block(x, y, z, state);
								}
							}
						}
					}
					chunks.push(chunk);
				}
			}
			let y = match name {
				"dripstone_cluster" | "sulfur_spike_cluster" | "pointed_dripstone" | "sulfur_spike" => 67,
				"large_dripstone" => 76,
				"moss_patch" | "lush_caves_clay" => 62,
				"moss_patch_ceiling" => 73,
				"ice_spike" => 70,
				_ => 64,
			};
			for (seed, expected) in [12345, 1001, -42].into_iter().zip(expected) {
				let mut random = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(seed)));
				let mut region = Region {
					center: ChunkPos {
						x: 0,
						z: 0,
					},
					chunks: chunks.iter().cloned().map(ProtoChunk::new).collect(),
					seed: 0,
					zoom_seed: 0,
					min_y: -64,
					height: 384,
					context: GenerationContext {
						min_y: -64,
						height: 384,
					},
					sea_level: 63,
					has_skylight: true,
					uncached_biome: &|_, _, _| 0,
					random: None,
					templates: None,
				};
				let result = feature.feature.place(&mut region, &mut random, (8, y, 8));
				let mut hash = 0xcbf29ce484222325u64;
				let mut count = 0;
				for x in -16..32 {
					for y in 30..110 {
						for z in -16..32 {
							let state = region.block(x, y, z);
							if state != base(x, y, z) {
								count += 1;
								for value in [x, y, z, state] {
									hash = (hash ^ value as u64).wrapping_mul(0x100000001b3);
								}
							}
						}
					}
				}
				assert_eq!((result, count, hash, random.next_int()), expected, "{name}, seed {seed}");
			}
		}
	}
}
