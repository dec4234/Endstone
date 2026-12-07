//! The End features of vanilla 26.3: `end_spike`, `end_gateway_return`, `chorus_plant`,
//! `end_island_decorated`, and `end_platform`, and the features of the five End biomes.
//!
//! The end crystals of the spikes are generated entities, and the return gateways have their
//! exit in their block entity.

use super::placement::{HeightProvider, IntProvider, PlacedFeature, Placement};
use super::sorter::{BiomeFeatureList, FeatureSteps};
use super::{Feature, HeightmapType, Region};
use crate::worldgen::carver::UniformHeight;
use crate::worldgen::material::VerticalAnchor;
use crate::worldgen::random::{LegacyRandom, RandomSource, WorldgenRandom};
use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, END_STONE};
use scaffolding_core::instance::block::{block_name, default_state, with_property};
use std::sync::OnceLock;

/// The placed features of the End biomes, from the 26.3 data pack (made once).
pub fn end_placed_features() -> &'static [PlacedFeature] {
	static FEATURES: OnceLock<Vec<PlacedFeature>> = OnceLock::new();
	FEATURES.get_or_init(placed_features)
}

fn placed_features() -> Vec<PlacedFeature> {
	vec![
		PlacedFeature {
			key: "minecraft:end_spike",
			feature: Feature::EndSpike,
			placement: vec![Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:end_gateway_return",
			feature: Feature::EndGateway {
				exit: Some((100, 50, 0)),
				exact: true,
			},
			placement: vec![
				Placement::Rarity(700),
				Placement::InSquare,
				Placement::Heightmap(HeightmapType::MotionBlocking),
				Placement::Offset {
					x: IntProvider::Constant(0),
					y: IntProvider::Uniform {
						min: 3,
						max: 9,
					},
					z: IntProvider::Constant(0),
				},
				Placement::Biome,
			],
		},
		PlacedFeature {
			key: "minecraft:chorus_plant",
			feature: Feature::ChorusPlant,
			placement: vec![
				Placement::Count(IntProvider::Uniform {
					min: 0,
					max: 4,
				}),
				Placement::InSquare,
				Placement::Heightmap(HeightmapType::MotionBlocking),
				Placement::Biome,
			],
		},
		PlacedFeature {
			key: "minecraft:end_island_decorated",
			feature: Feature::EndIsland,
			placement: vec![
				Placement::Rarity(14),
				Placement::Count(IntProvider::WeightedList(vec![(IntProvider::Constant(1), 3), (IntProvider::Constant(2), 1)])),
				Placement::InSquare,
				Placement::HeightRange(HeightProvider::Uniform(UniformHeight {
					min: VerticalAnchor::Absolute(55),
					max: VerticalAnchor::Absolute(70),
				})),
				Placement::Biome,
			],
		},
		PlacedFeature {
			key: "minecraft:end_platform",
			feature: Feature::EndPlatform,
			placement: vec![Placement::Fixed(vec![(100, 49, 0)]), Placement::Biome],
		},
	]
}

/// The features of each End biome, in the order of `TheEndBiomeSource.collectPossibleBiomes`.
pub const END_BIOME_FEATURES: [BiomeFeatureList; 5] = [
	(
		"minecraft:the_end",
		&[&[], &[], &[], &[], &["minecraft:end_spike"], &[], &[], &[], &[], &[], &["minecraft:end_platform"]],
	),
	(
		"minecraft:end_highlands",
		&[&[], &[], &[], &[], &["minecraft:end_gateway_return"], &[], &[], &[], &[], &["minecraft:chorus_plant"]],
	),
	("minecraft:end_midlands", &[]),
	("minecraft:small_end_islands", &[&["minecraft:end_island_decorated"]]),
	("minecraft:end_barrens", &[]),
];

/// The sorted features of the End biome source, made once.
pub fn end_feature_steps() -> &'static FeatureSteps {
	static STEPS: OnceLock<FeatureSteps> = OnceLock::new();
	STEPS.get_or_init(|| FeatureSteps::build(&END_BIOME_FEATURES, |key| end_placed_features().iter().find(|f| f.key == key)))
}

/// One obsidian spike of the End (`EndSpikeFeature.EndSpike`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndSpike {
	pub center_x: i32,
	pub center_z: i32,
	pub radius: i32,
	pub height: i32,
	pub guarded: bool,
}

/// `EndSpikeFeature.getSpikesForLevel`: the 10 spikes of a world seed. The key of the spike cache
/// is `nextLong() & 65535` of a legacy random with the world seed, and the sizes are a shuffle of
/// 0 to 9 with a legacy random of that key.
pub fn end_spikes(seed: i64) -> [EndSpike; 10] {
	let key = LegacyRandom::new(seed).next_long() & 65535;
	let mut sizes: [i32; 10] = std::array::from_fn(|i| i as i32);
	let mut random = LegacyRandom::new(key);
	for i in (2..=10usize).rev() {
		let swap_to = random.next_int_bounded(i as i32) as usize;
		sizes.swap(i - 1, swap_to);
	}
	std::array::from_fn(|i| {
		let angle = 2.0 * (-std::f64::consts::PI + (std::f64::consts::PI / 10.0) * i as f64);
		let size = sizes[i];
		EndSpike {
			center_x: (42.0 * angle.cos()).floor() as i32,
			center_z: (42.0 * angle.sin()).floor() as i32,
			radius: 2 + size / 3,
			height: 76 + size * 3,
			guarded: size == 1 || size == 2,
		}
	})
}

fn state(name: &str) -> i32 {
	default_state(name).unwrap_or(AIR)
}

/// `EndSpikeFeature.place`: each spike with its center in the chunk of the origin.
pub fn place_end_spikes(region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
	for spike in end_spikes(region.seed()) {
		if spike.center_x >> 4 == origin.0 >> 4 && spike.center_z >> 4 == origin.2 >> 4 {
			place_spike(region, random, &spike);
		}
	}
	true
}

/// `EndSpikeFeature.placeSpike`.
fn place_spike(region: &mut Region, random: &mut WorldgenRandom, spike: &EndSpike) {
	let radius = spike.radius;
	let obsidian = state("minecraft:obsidian");
	// `BlockPos.betweenClosed`: X first, then Y, then Z.
	for z in spike.center_z - radius..=spike.center_z + radius {
		for y in region.min_y()..=spike.height + 10 {
			for x in spike.center_x - radius..=spike.center_x + radius {
				let (dx, dz) = ((x - spike.center_x) as f64, (z - spike.center_z) as f64);
				if dx * dx + dz * dz <= (radius * radius + 1) as f64 && y < spike.height {
					region.set_block(x, y, z, obsidian);
				} else if y > 65 {
					region.set_block(x, y, z, AIR);
				}
			}
		}
	}
	if spike.guarded {
		let bars = state("minecraft:iron_bars");
		let flag = |value: bool| {
			if value {
				"true"
			} else {
				"false"
			}
		};
		for dx in -2i32..=2 {
			for dz in -2i32..=2 {
				for dy in 0..=3 {
					let x_side = dx.abs() == 2;
					let z_side = dz.abs() == 2;
					let top = dy == 3;
					if x_side || z_side || top {
						let x_edge = dx == -2 || dx == 2 || top;
						let z_edge = dz == -2 || dz == 2 || top;
						let mut bar = bars;
						for (name, value) in [("north", x_edge && dz != -2), ("south", x_edge && dz != 2), ("west", z_edge && dx != -2), ("east", z_edge && dx != 2)] {
							bar = with_property(bar, name, flag(value)).unwrap_or(bar);
						}
						region.set_block(spike.center_x + dx, spike.height + dy, spike.center_z + dz, bar);
					}
				}
			}
		}
	}
	// The end crystal is at the block above the spike, with bedrock below it and fire in it. The
	// crystals of the generation have no beam target and are not invulnerable.
	let yaw = random.next_float() * 360.0;
	let (x, y, z) = (spike.center_x, spike.height + 1, spike.center_z);
	if let Some(kind) = scaffolding_core::EntityType::from_name("minecraft:end_crystal") {
		let mut crystal = scaffolding_core::instance::chunk::GeneratedEntity::new(kind, scaffolding_core::Vec3::new(f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5));
		crystal.yaw = yaw;
		region.add_entity(crystal);
	}
	region.set_block(x, y - 1, z, BEDROCK);
	region.set_block(x, y, z, state("minecraft:fire"));
}

/// `EndGatewayFeature.place`: the gateway block with bedrock above, below, and around it, and
/// the exit of the configuration in the block entity.
pub fn place_end_gateway(region: &mut Region, origin: (i32, i32, i32), exit: Option<(i32, i32, i32)>, exact: bool) -> bool {
	let (ox, oy, oz) = origin;
	let gateway = state("minecraft:end_gateway");
	for z in oz - 1..=oz + 1 {
		for y in oy - 2..=oy + 2 {
			for x in ox - 1..=ox + 1 {
				let same_x = x == ox;
				let same_y = y == oy;
				let same_z = z == oz;
				let end = (y - oy).abs() == 2;
				let block = if same_x && same_y && same_z {
					gateway
				} else if same_y {
					AIR
				} else if (end && same_x && same_z) || ((same_x || same_z) && !end) {
					BEDROCK
				} else {
					AIR
				};
				region.set_block(x, y, z, block);
			}
		}
	}
	// `TheEndGatewayBlockEntity.setExitPosition` and its saved data.
	if let Some((x, y, z)) = exit
		&& let Some(entity) = region.block_entity_mut(ox, oy, oz)
	{
		use sandstone::protocol_types::datatypes::nbt::{NbtIntArray, NbtTag};
		entity.data.add("Age", NbtTag::Long(0));
		entity.data.add("exit_portal", NbtTag::IntArray(NbtIntArray::new(vec![x, y, z])));
		if exact {
			entity.data.add("ExactTeleport", NbtTag::Byte(1));
		}
	}
	true
}

/// `ChorusPlantFeature.place`: a chorus plant on end stone, at an empty block.
pub fn place_chorus_plant(region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
	let (x, y, z) = origin;
	if region.is_empty(x, y, z) && region.block(x, y - 1, z) == END_STONE {
		generate_chorus_plant(region, origin, random, 8);
		true
	} else {
		false
	}
}

/// The horizontal directions in the order of `Direction.Plane.HORIZONTAL`: north, east, south,
/// and west.
const HORIZONTAL: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn is_chorus(state: i32) -> bool {
	matches!(block_name(state), Some("minecraft:chorus_plant" | "minecraft:chorus_flower"))
}

/// `ChorusPlantBlock.getStateWithConnections` for a chorus plant at a position.
fn chorus_plant_state(region: &Region, x: i32, y: i32, z: i32) -> i32 {
	let flag = |value: bool| {
		if value {
			"true"
		} else {
			"false"
		}
	};
	let down = region.block(x, y - 1, z);
	let connections = [
		("down", is_chorus(down) || down == END_STONE),
		("up", is_chorus(region.block(x, y + 1, z))),
		("north", is_chorus(region.block(x, y, z - 1))),
		("east", is_chorus(region.block(x + 1, y, z))),
		("south", is_chorus(region.block(x, y, z + 1))),
		("west", is_chorus(region.block(x - 1, y, z))),
	];
	let mut plant = state("minecraft:chorus_plant");
	for (name, value) in connections {
		plant = with_property(plant, name, flag(value)).unwrap_or(plant);
	}
	plant
}

fn set_chorus_plant(region: &mut Region, x: i32, y: i32, z: i32) {
	let plant = chorus_plant_state(region, x, y, z);
	region.set_block(x, y, z, plant);
}

/// `ChorusFlowerBlock.allNeighborsEmpty`: the four horizontal neighbors (but `ignore`) are air.
fn all_neighbors_empty(region: &Region, x: i32, y: i32, z: i32, ignore: Option<usize>) -> bool {
	HORIZONTAL.iter().enumerate().all(|(i, (dx, dz))| Some(i) == ignore || region.is_empty(x + dx, y, z + dz))
}

/// `ChorusFlowerBlock.generatePlant`.
pub fn generate_chorus_plant(region: &mut Region, target: (i32, i32, i32), random: &mut WorldgenRandom, max_spread: i32) {
	set_chorus_plant(region, target.0, target.1, target.2);
	grow_chorus(region, target, random, target, max_spread, 0);
}

/// `ChorusFlowerBlock.growTreeRecursive`.
fn grow_chorus(region: &mut Region, current: (i32, i32, i32), random: &mut WorldgenRandom, start: (i32, i32, i32), max_spread: i32, depth: i32) {
	let (cx, cy, cz) = current;
	let mut height = random.next_int_bounded(4) + 1;
	if depth == 0 {
		height += 1;
	}
	for i in 0..height {
		let ty = cy + i + 1;
		if !all_neighbors_empty(region, cx, ty, cz, None) {
			return;
		}
		set_chorus_plant(region, cx, ty, cz);
		set_chorus_plant(region, cx, ty - 1, cz);
	}
	let mut placed_stem = false;
	if depth < 4 {
		let mut stems = random.next_int_bounded(4);
		if depth == 0 {
			stems += 1;
		}
		for _ in 0..stems {
			let direction = random.next_int_bounded(4) as usize;
			let (dx, dz) = HORIZONTAL[direction];
			let (tx, ty, tz) = (cx + dx, cy + height, cz + dz);
			let opposite = (direction + 2) % 4;
			if (tx - start.0).abs() < max_spread
				&& (tz - start.2).abs() < max_spread
				&& region.is_empty(tx, ty, tz)
				&& region.is_empty(tx, ty - 1, tz)
				&& all_neighbors_empty(region, tx, ty, tz, Some(opposite))
			{
				placed_stem = true;
				set_chorus_plant(region, tx, ty, tz);
				set_chorus_plant(region, tx - dx, ty, tz - dz);
				grow_chorus(region, (tx, ty, tz), random, start, max_spread, depth + 1);
			}
		}
	}
	if !placed_stem {
		let flower = with_property(state("minecraft:chorus_flower"), "age", "5").unwrap_or(AIR);
		region.set_block(cx, cy + height, cz, flower);
	}
}

/// `EndIslandFeature.place`: a small island of end stone, from the origin down.
pub fn place_end_island(region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
	let mut size = random.next_int_bounded(3) as f32 + 4.0;
	let mut y = 0;
	while size > 0.5 {
		for x in size.neg_floor()..=size.ceil() as i32 {
			for z in size.neg_floor()..=size.ceil() as i32 {
				if ((x * x + z * z) as f32) <= (size + 1.0) * (size + 1.0) {
					region.set_block(origin.0 + x, origin.1 + y, origin.2 + z, END_STONE);
				}
			}
		}
		size -= random.next_int_bounded(2) as f32 + 0.5;
		y -= 1;
	}
	true
}

/// `Mth.floor(-size)` for a float.
trait NegFloor {
	fn neg_floor(self) -> i32;
}

impl NegFloor for f32 {
	fn neg_floor(self) -> i32 {
		(-self).floor() as i32
	}
}

/// `EndPlatformFeature.createEndPlatform`: 5 x 5 obsidian below the origin and air above it.
pub fn place_end_platform(region: &mut Region, origin: (i32, i32, i32)) -> bool {
	let obsidian = state("minecraft:obsidian");
	for dz in -2..=2 {
		for dx in -2..=2 {
			for dy in -1..3 {
				let (x, y, z) = (origin.0 + dx, origin.1 + dy, origin.2 + dz);
				let block = if dy == -1 {
					obsidian
				} else {
					AIR
				};
				let current = region.block(x, y, z);
				let same = if dy == -1 {
					current == obsidian
				} else {
					current == AIR
				};
				if !same {
					region.set_block(x, y, z, block);
				}
			}
		}
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The well known spike positions of vanilla. They do not depend on the seed.
	#[test]
	fn spike_centers_match_vanilla() {
		let centers: Vec<(i32, i32)> = end_spikes(12345).iter().map(|s| (s.center_x, s.center_z)).collect();
		assert_eq!(
			centers,
			vec![(42, 0), (33, 24), (12, 39), (-13, 39), (-34, 24), (-42, -1), (-34, -25), (-13, -40), (12, -40), (33, -25)]
		);
		let mut heights: Vec<i32> = end_spikes(12345).iter().map(|s| s.height).collect();
		heights.sort();
		assert_eq!(heights, (0..10).map(|s| 76 + s * 3).collect::<Vec<_>>());
	}

	/// The order of the End features in each step (`FeatureSorter`): the return gateway is before
	/// the spikes in step 4.
	#[test]
	fn the_end_feature_order() {
		let steps = end_feature_steps();
		assert_eq!(steps.step_count(), 11);
		assert_eq!(steps.step_keys(0), vec!["minecraft:end_island_decorated"]);
		assert_eq!(steps.step_keys(4), vec!["minecraft:end_gateway_return", "minecraft:end_spike"]);
		assert_eq!(steps.step_keys(9), vec!["minecraft:chorus_plant"]);
		assert_eq!(steps.step_keys(10), vec!["minecraft:end_platform"]);
	}
}
