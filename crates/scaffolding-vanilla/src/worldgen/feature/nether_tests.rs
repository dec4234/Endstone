//! The Nether features against vanilla 26.3 (`testdata/FeatureDump.java`): the order of the placed
//! features in each step, and the blocks and random draws of each new feature on a fixed test
//! terrain.

use super::nether::{nether_feature_steps, nether_placed_features};
use super::{ProtoChunk, Region};
use crate::worldgen::carver::GenerationContext;
use crate::worldgen::random::{Random, RandomSource, WorldgenRandom, XoroshiroRandom};
use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, LAVA, NETHERRACK};
use scaffolding_core::instance::block::default_state;
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::{Chunk, ChunkPos};

/// The output of `FeatureDump.java` for vanilla 26.3.
const DUMP: &str = include_str!("../testdata/nether_features_26.3.txt");

/// The terrain of the test level (`FeatureDump.base`).
fn base(feature: &str, x: i32, y: i32, _z: i32) -> i32 {
	if !(0..=127).contains(&y) {
		return AIR;
	}
	if y == 0 || y == 127 {
		return BEDROCK;
	}
	if y >= 80 {
		return NETHERRACK;
	}
	let floor = if x < 0 {
		28
	} else {
		40
	};
	if y == floor {
		let top = match feature {
			"crimson_fungi" => "minecraft:crimson_nylium",
			"warped_fungi" | "twisting_vines" => "minecraft:warped_nylium",
			_ => "minecraft:netherrack",
		};
		return default_state(top).unwrap_or(NETHERRACK);
	}
	if y < floor {
		NETHERRACK
	} else if y < 32 {
		LAVA
	} else {
		AIR
	}
}

/// The origin of each feature (`FeatureDump.origin`).
fn origin(feature: &str) -> (i32, i32, i32) {
	match feature {
		"delta" => (8, 40, 8),
		"basalt_blobs" => (8, 60, 8),
		"small_basalt_columns" | "large_basalt_columns" => (1, 41, 8),
		"basalt_pillar" | "glowstone" | "weeping_vines" => (8, 79, 8),
		_ => (8, 41, 8),
	}
}

/// The 9 chunks of the test level around chunk 0, 0, in the order of `Region::chunks`.
fn chunks(feature: &str) -> Vec<ProtoChunk> {
	let dimension = DimensionType::THE_NETHER;
	let mut out = Vec::new();
	for cz in -1..=1 {
		for cx in -1..=1 {
			let mut chunk = Chunk::new(ChunkPos::new(cx, cz), &dimension);
			for z in 0..16u8 {
				for x in 0..16u8 {
					for y in 0..128 {
						let state = base(feature, cx * 16 + i32::from(x), y, cz * 16 + i32::from(z));
						if state != AIR {
							chunk.set_block(x, y, z, state);
						}
					}
				}
			}
			out.push(ProtoChunk::new(chunk));
		}
	}
	out
}

/// Each feature of the dump gives the same result, the same changed blocks, and the same next
/// random int as vanilla, for each seed.
#[test]
fn nether_features_match_vanilla() {
	let dimension = DimensionType::THE_NETHER;
	let mut checked = 0;
	for line in DUMP.lines().filter_map(|l| l.strip_prefix("feature ")) {
		let w: Vec<&str> = line.split(' ').collect();
		let key = w[0];
		let name = key.trim_start_matches("minecraft:");
		let seed: i64 = w[1].parse().unwrap();
		let expected = (w[2] == "true", w[3].parse::<usize>().unwrap(), w[4].parse::<u64>().unwrap(), w[5].parse::<i32>().unwrap());
		let feature = nether_placed_features().iter().find(|f| f.key == key).expect("placed feature");
		let mut region = Region {
			center: ChunkPos::new(0, 0),
			chunks: chunks(name),
			seed: 0,
			zoom_seed: 0,
			min_y: dimension.min_y,
			height: dimension.height,
			context: GenerationContext {
				min_y: 0,
				height: 128,
			},
			sea_level: dimension.sea_level,
			has_skylight: dimension.has_skylight,
			uncached_biome: &|_, _, _| 0,
			random: None,
			templates: None,
		};
		let mut random = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(seed)));
		let result = feature.feature.place(&mut region, &mut random, origin(name));
		let mut hash = 0xcbf29ce484222325u64;
		let mut count = 0;
		for x in -16..32 {
			for y in 0..256 {
				for z in -16..32 {
					let state = region.block(x, y, z);
					if state != base(name, x, y, z) {
						count += 1;
						for value in [x, y, z, state] {
							hash = (hash ^ value as u64).wrapping_mul(0x100000001b3);
						}
					}
				}
			}
		}
		assert_eq!((result, count, hash, random.next_int()), expected, "{key}, seed {seed}");
		checked += 1;
	}
	assert_eq!(checked, 60);
}

/// The placed features of each decoration step are in the vanilla order (`FeatureSorter`), so
/// each feature has the vanilla index in its seed.
#[test]
fn nether_feature_order_matches_vanilla() {
	let steps = nether_feature_steps();
	let mut checked = 0;
	for line in DUMP.lines().filter_map(|l| l.strip_prefix("step ")) {
		let mut w = line.split(' ');
		let step: usize = w.next().unwrap().parse().unwrap();
		let want: Vec<&str> = w.collect();
		let got = if step < steps.step_count() {
			steps.step_keys(step)
		} else {
			Vec::new()
		};
		assert_eq!(got, want, "step {step}");
		checked += 1;
	}
	assert_eq!(checked, 10);
}
