//! `StructurePlacement` (26.3): `RandomSpreadStructurePlacement`,
//! `ConcentricRingsStructurePlacement`, the frequency reducers of
//! `AbstractSpreadingStructurePlacement`, and the exclusion zone.

use super::{FrequencyReduction, PlacementKind, SpreadType, StructureSetDef, StructureSource, StructureState, structure_set};
use crate::worldgen::random::{LegacyRandom, Random, RandomSource, WorldgenRandom};
use scaffolding_core::ChunkPos;
use std::collections::HashSet;

/// The salt of `legacyArbitrarySaltProbabilityReducer` (`HIGHLY_ARBITRARY_RANDOM_SALT`).
const ARBITRARY_SALT: i32 = 10387320;

/// The biome search radius of a ring position, in blocks.
const RING_SEARCH_RADIUS: i32 = 112;

fn legacy_worldgen_random() -> WorldgenRandom {
	WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)))
}

/// `RandomSpreadStructurePlacement.getPotentialStructureChunk`: the placement chunk of the
/// spacing cell of a chunk.
pub fn potential_structure_chunk(seed: i64, salt: i32, spacing: i32, separation: i32, spread_type: SpreadType, chunk_x: i32, chunk_z: i32) -> Option<ChunkPos> {
	if spacing <= 0 || spacing <= separation {
		return None;
	}
	let grid_x = chunk_x.div_euclid(spacing);
	let grid_z = chunk_z.div_euclid(spacing);
	let mut random = legacy_worldgen_random();
	random.set_large_feature_with_salt(seed, grid_x, grid_z, salt);
	let limit = spacing - separation;
	let mut spread = || match spread_type {
		SpreadType::Linear => random.next_int_bounded(limit),
		SpreadType::Triangular => (random.next_int_bounded(limit) + random.next_int_bounded(limit)) / 2,
	};
	let spread_x = spread();
	let spread_z = spread();
	Some(ChunkPos::new(grid_x * spacing + spread_x, grid_z * spacing + spread_z))
}

/// `FrequencyReductionMethod.shouldGenerate`.
pub fn should_generate(method: FrequencyReduction, seed: i64, salt: i32, chunk_x: i32, chunk_z: i32, probability: f32) -> bool {
	let mut random = legacy_worldgen_random();
	match method {
		// `probabilityReducer` passes the salt and the chunk in the wrong order; this keeps it.
		FrequencyReduction::Default => {
			random.set_large_feature_with_salt(seed, salt, chunk_x, chunk_z);
			random.next_float() < probability
		}
		FrequencyReduction::LegacyType1 => {
			let (cx, cz) = (chunk_x >> 4, chunk_z >> 4);
			random.set_seed(((cx ^ (cz << 4)) as i64) ^ seed);
			random.next_int();
			let bound = (1.0f32 / probability) as i32;
			bound > 0 && random.next_int_bounded(bound) == 0
		}
		FrequencyReduction::LegacyType2 => {
			random.set_large_feature_with_salt(seed, chunk_x, chunk_z, ARBITRARY_SALT);
			random.next_float() < probability
		}
		FrequencyReduction::LegacyType3 => {
			random.set_large_feature_seed(seed, chunk_x, chunk_z);
			random.next_double() < probability as f64
		}
	}
}

/// `StructurePlacement.isStructureChunk`: the placement chunk test, then the frequency reducer,
/// then the exclusion zone.
pub fn is_structure_chunk(state: &StructureState, source: &dyn StructureSource, set: &StructureSetDef, chunk_x: i32, chunk_z: i32) -> bool {
	let placement = &set.placement;
	let placed = match placement.kind {
		PlacementKind::RandomSpread {
			spacing,
			separation,
			spread_type,
		} => potential_structure_chunk(state.seed(), placement.salt, spacing, separation, spread_type, chunk_x, chunk_z) == Some(ChunkPos::new(chunk_x, chunk_z)),
		PlacementKind::ConcentricRings {
			..
		} => state.ring_positions(source).get(set.name).is_some_and(|r| r.set.contains(&ChunkPos::new(chunk_x, chunk_z))),
	};
	if !placed {
		return false;
	}
	if placement.frequency < 1.0 && !should_generate(placement.reduction, state.seed(), placement.salt, chunk_x, chunk_z, placement.frequency) {
		return false;
	}
	if let Some(zone) = placement.exclusion
		&& let Some(other) = structure_set(zone.other_set)
	{
		// `ChunkGeneratorStructureState.hasStructureChunkInRange`.
		for x in chunk_x - zone.chunk_count..=chunk_x + zone.chunk_count {
			for z in chunk_z - zone.chunk_count..=chunk_z + zone.chunk_count {
				if is_structure_chunk(state, source, other, x, z) {
					return false;
				}
			}
		}
	}
	true
}

/// `ChunkGeneratorStructureState.generateRingPositions`: the chunks of a concentric rings
/// placement with `concentricRingsSeed` = `seed`. Each position moves to a random preferred biome
/// within 112 blocks (`BiomeSource.findBiomeHorizontal`), if there is one.
pub fn ring_positions(source: &dyn StructureSource, seed: i64, distance: i32, spread: i32, count: i32, preferred_biomes: &[&str]) -> Vec<ChunkPos> {
	if count <= 0 {
		return Vec::new();
	}
	let preferred: HashSet<&str> = preferred_biomes.iter().copied().collect();
	// `RandomSource.create()` then `setSeed`: a legacy random.
	let mut random = LegacyRandom::new(seed);
	let mut angle = random.next_double() * std::f64::consts::PI * 2.0;
	let mut position_in_circle = 0;
	let mut circle = 0;
	let mut spread = spread;
	let mut searches = Vec::with_capacity(count as usize);
	for i in 0..count {
		let dist = (4 * distance + distance * circle * 6) as f64 + (random.next_double() - 0.5) * distance as f64 * 2.5;
		let initial_x = java_round(angle.cos() * dist);
		let initial_z = java_round(angle.sin() * dist);
		searches.push((initial_x, initial_z, random.fork()));
		angle += std::f64::consts::PI * 2.0 / spread as f64;
		position_in_circle += 1;
		if position_in_circle == spread {
			circle += 1;
			position_in_circle = 0;
			spread += 2 * spread / (circle + 1);
			spread = spread.min(count - i);
			angle += random.next_double() * std::f64::consts::PI * 2.0;
		}
	}

	// The searches are independent, as the vanilla tasks are.
	let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
	let chunk_size = searches.len().div_ceil(threads).max(1);
	let mut results = vec![ChunkPos::new(0, 0); searches.len()];
	std::thread::scope(|scope| {
		for (slots, jobs) in results.chunks_mut(chunk_size).zip(searches.chunks_mut(chunk_size)) {
			let preferred = &preferred;
			scope.spawn(move || {
				for (slot, (x, z, random)) in slots.iter_mut().zip(jobs.iter_mut()) {
					let found = find_biome_horizontal(source, *x * 16 + 8, 0, *z * 16 + 8, RING_SEARCH_RADIUS, |b| preferred.contains(b), random);
					*slot = match found {
						Some((bx, bz)) => ChunkPos::new(bx >> 4, bz >> 4),
						None => ChunkPos::new(*x, *z),
					};
				}
			});
		}
	});
	results
}

/// `Math.round(double)`: the closest long, with ties up (to positive infinity), then the int
/// cast of vanilla.
fn java_round(value: f64) -> i32 {
	if value.is_nan() {
		return 0;
	}
	let floor = value.floor();
	let rounded = if value - floor >= 0.5 {
		floor + 1.0
	} else {
		floor
	};
	rounded as i64 as i32
}

/// `BiomeSource.findBiomeHorizontal` with a skip of one quart and `findClosest` false: each
/// allowed quart of the square ring at the full radius and inside it, and a random one of them.
/// The result is the block X and Z of the quart.
pub fn find_biome_horizontal(source: &dyn StructureSource, x: i32, y: i32, z: i32, radius: i32, allowed: impl Fn(&str) -> bool, random: &mut impl RandomSource) -> Option<(i32, i32)> {
	let (center_x, center_z) = (x >> 2, z >> 2);
	let quart_radius = radius >> 2;
	let quart_y = y >> 2;
	let size = quart_radius * 2 + 1;
	let biomes = source.noise_biomes_area(center_x - quart_radius, quart_y, center_z - quart_radius, size, size);
	let mut result = None;
	let mut found = 0;
	for dz in -quart_radius..=quart_radius {
		for dx in -quart_radius..=quart_radius {
			let index = ((dz + quart_radius) * size + dx + quart_radius) as usize;
			let Some(biome) = biomes.get(index) else { continue };
			if allowed(biome) {
				if result.is_none() || random.next_int_bounded(found + 1) == 0 {
					result = Some(((center_x + dx) << 2, (center_z + dz) << 2));
				}
				found += 1;
			}
		}
	}
	result
}
