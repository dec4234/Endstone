//! The world spawn of a new world (milestone O8 of `OVERWORLD.md`).
//!
//! Vanilla 26.3 finds the world spawn in `MinecraftServer.setInitialSpawn`:
//!
//! 1. `NoiseBasedChunkGenerator.getOrigin` (`NoiseSpawnFinder.findSpawnPosition`): a search for
//!    the point that is nearest to the `spawn_target` parameters of the noise settings. The
//!    overworld targets land (continentalness from -0.11) that is not a river or a valley
//!    (weirdness not near 0).
//! 2. The spawn is first the center of the chunk of this point, at the spawn height
//!    (`ChunkGenerator.getSpawnHeight`, 64).
//! 3. A spiral over the 11 x 11 chunks around this chunk. The first chunk that has a column for
//!    a spawn (`PlayerSpawnFinder.getSpawnPosInChunk`) gives the spawn: the block above the
//!    highest block with a full top face, in a column with no water on top.
//!
//! Vanilla runs step 3 on finished chunks, with features. Scaffolding has no features yet (milestone
//! 16.3), so a tree or another feature at the spawn column can give a different Y.

use super::climate::{Parameter, quantize};
use super::reference::{HeightmapRules, has_fluid};
use super::sampler::{Sampler, SamplerContext};
use sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::{Chunk, ChunkPos};
use std::sync::Arc;

/// One `SpawnTargetPoint` of the noise settings: the range of each climate function, as the
/// data pack has it (`[min, max]`). The keys are `continents`, `erosion`, `ridges`,
/// `temperature`, and `vegetation` of the noise router.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnTarget {
	pub continents: (f32, f32),
	pub erosion: (f32, f32),
	pub ridges: (f32, f32),
	pub temperature: (f32, f32),
	pub vegetation: (f32, f32),
}

impl SpawnTarget {
	/// The ranges with the names of the data pack (`minecraft:<preset>/<name>`), in the order of
	/// the data pack.
	pub fn ranges(&self) -> [(&'static str, (f32, f32)); 5] {
		[
			("continents", self.continents),
			("erosion", self.erosion),
			("ridges", self.ridges),
			("temperature", self.temperature),
			("vegetation", self.vegetation),
		]
	}
}

/// `spawn_target` of the noise settings `minecraft:overworld` (also of the large biomes and
/// amplified presets, with their own functions).
pub const OVERWORLD_SPAWN_TARGET: [SpawnTarget; 2] = [
	SpawnTarget {
		continents: (-0.11, 1.0),
		erosion: (-1.0, 1.0),
		ridges: (-1.0, -0.16),
		temperature: (-1.0, 1.0),
		vegetation: (-1.0, 1.0),
	},
	SpawnTarget {
		continents: (-0.11, 1.0),
		erosion: (-1.0, 1.0),
		ridges: (0.16, 1.0),
		temperature: (-1.0, 1.0),
		vegetation: (-1.0, 1.0),
	},
];

/// `ChunkGenerator.getSpawnHeight`. `NoiseBasedChunkGenerator` does not change it.
pub const SPAWN_HEIGHT: i32 = 64;

/// The samplers of the five functions of a spawn target, in the order of `SpawnTarget::ranges`.
pub struct SpawnSamplers {
	pub functions: [Arc<Sampler>; 5],
}

/// The quantized ranges of one target, in the order of `SpawnTarget::ranges`.
fn parameters(target: &SpawnTarget) -> [Parameter; 5] {
	target.ranges().map(|(_, (min, max))| Parameter::span(min, max))
}

/// `NoiseSpawnFinder`: the result of the search, the fitness of each point is
/// `min(target fitness) * 2048² + x² + z²`.
struct NoiseSpawnFinder<'a> {
	samplers: &'a SpawnSamplers,
	targets: Vec<[Parameter; 5]>,
	ctx: SamplerContext,
	location: (i32, i32),
	fitness: i64,
}

impl NoiseSpawnFinder<'_> {
	/// `getSpawnPositionAndFitness`. The functions are sampled at the quart corner of the block,
	/// at Y 0, with the point path.
	fn fitness(&mut self, x: i32, z: i32) -> i64 {
		let (sample_x, sample_z) = ((x >> 2) << 2, (z >> 2) << 2);
		let mut best = i64::MAX;
		for target in &self.targets {
			// `SpawnTargetPoint.sampleFitness`.
			let mut fitness = 0i64;
			for (sampler, parameter) in self.samplers.functions.iter().zip(target) {
				let value = quantize(sampler.sample(&mut self.ctx, sample_x, 0, sample_z));
				let distance = parameter.distance(value);
				fitness = fitness.wrapping_add(distance.wrapping_mul(distance));
			}
			best = best.min(fitness);
		}
		let distance = (x as i64 * x as i64).wrapping_add(z as i64 * z as i64);
		best.wrapping_mul(2048 * 2048).wrapping_add(distance)
	}

	/// `radialSearch`: rings around the best point of the last search, with the angle step
	/// `step / radius`.
	fn radial_search(&mut self, max_radius: f32, step: f32) {
		let mut angle = 0.0f32;
		let mut radius = step;
		let (center_x, center_z) = self.location;
		while radius <= max_radius {
			let x = center_x.wrapping_add(((angle as f64).sin() * radius as f64) as i32);
			let z = center_z.wrapping_add(((angle as f64).cos() * radius as f64) as i32);
			let fitness = self.fitness(x, z);
			if fitness < self.fitness {
				self.location = (x, z);
				self.fitness = fitness;
			}
			angle += step / radius;
			if angle as f64 > std::f64::consts::TAU {
				angle = 0.0;
				radius += step;
			}
		}
	}
}

/// `NoiseSpawnFinder.findSpawnPosition`: the block X and Z of the spawn search (Y is 0). The
/// result is `(0, 0)` with no targets, as `ChunkGenerator.getOrigin` gives `ChunkPos.ZERO`.
pub fn find_spawn_position(samplers: &SpawnSamplers, targets: &[SpawnTarget]) -> (i32, i32) {
	if targets.is_empty() {
		return (0, 0);
	}
	// `getOrigin` makes one context with caches for the whole search.
	let mut finder = NoiseSpawnFinder {
		samplers,
		targets: targets.iter().map(parameters).collect(),
		ctx: SamplerContext::cached(),
		location: (0, 0),
		fitness: 0,
	};
	finder.fitness = finder.fitness(0, 0);
	finder.radial_search(2048.0, 512.0);
	finder.radial_search(512.0, 32.0);
	finder.location
}

/// `Block.isFaceFull(state.getCollisionShape(level, pos), Direction.UP)`: the collision boxes
/// that touch the top of the block cover the whole top face. A state with no shape data counts as
/// a full block.
pub fn is_top_face_full(state: i32) -> bool {
	const EPSILON: f64 = 1.0e-7;
	let Some(shape) = collision_shape(state) else { return true };
	let top: Vec<[f64; 4]> = shape.iter().filter(|b| b[4] >= 1.0 - EPSILON).map(|b| [b[0], b[2], b[3], b[5]]).collect();
	if top.is_empty() {
		return false;
	}
	// The face is full if each cell of the grid of the box edges is in a box.
	let mut xs: Vec<f64> = top.iter().flat_map(|b| [b[0], b[2]]).chain([0.0, 1.0]).filter(|v| (0.0..=1.0).contains(v)).collect();
	let mut zs: Vec<f64> = top.iter().flat_map(|b| [b[1], b[3]]).chain([0.0, 1.0]).filter(|v| (0.0..=1.0).contains(v)).collect();
	for v in [&mut xs, &mut zs] {
		v.sort_by(f64::total_cmp);
		v.dedup();
	}
	xs.windows(2).all(|x| {
		let cx = (x[0] + x[1]) / 2.0;
		zs.windows(2).all(|z| {
			let cz = (z[0] + z[1]) / 2.0;
			top.iter().any(|b| b[0] <= cx && cx <= b[2] && b[1] <= cz && cz <= b[3])
		})
	})
}

/// `PlayerSpawnFinder.getSpawnPosInChunk` for a dimension without a ceiling: the first column (X
/// first, then Z) that gives a spawn (`getLevelRespawnPos`), as a block position.
///
/// A column gives no spawn if the water or another fluid is on top (the `WORLD_SURFACE` height is
/// at or below the `MOTION_BLOCKING` height, and above the `OCEAN_FLOOR` height), or if the search
/// down from the top finds a fluid before a block with a full top face.
pub fn spawn_pos_in_chunk(chunk: &Chunk, rules: &HeightmapRules) -> Option<(i32, i32, i32)> {
	let pos = chunk.pos();
	let [world_surface, ocean_floor, motion_blocking, _] = rules.heightmaps(chunk);
	for x in 0..16u8 {
		for z in 0..16u8 {
			let column = z as usize * 16 + x as usize;
			let motion = motion_blocking[column];
			if motion < chunk.min_y() {
				continue;
			}
			let surface = world_surface[column];
			if surface <= motion && surface > ocean_floor[column] {
				continue;
			}
			for y in (chunk.min_y()..=motion + 1).rev() {
				let state = chunk.block(x, y, z).unwrap_or(0);
				if has_fluid(state) {
					break;
				}
				if is_top_face_full(state) {
					return Some((pos.x * 16 + x as i32, y + 1, pos.z * 16 + z as i32));
				}
			}
		}
	}
	None
}

/// The rest of `MinecraftServer.setInitialSpawn` after `getOrigin`: the center of the origin
/// chunk at `SPAWN_HEIGHT`, then the spiral over the 11 x 11 chunks around it. `chunk_at` gives the
/// finished chunk at a position.
pub fn initial_spawn(origin: (i32, i32), rules: &HeightmapRules, mut chunk_at: impl FnMut(ChunkPos) -> Chunk) -> (i32, i32, i32) {
	let center = ChunkPos::of_block(origin.0, origin.1);
	for (x, z) in horizontal_spiral(5) {
		let chunk = chunk_at(ChunkPos::new(center.x + x, center.z + z));
		if let Some(found) = spawn_pos_in_chunk(&chunk, rules) {
			return found;
		}
	}
	(center.x * 16 + 8, SPAWN_HEIGHT, center.z * 16 + 8)
}

/// Visit a square from its center, starting east and turning south.
pub(crate) fn horizontal_spiral(radius: i32) -> impl Iterator<Item = (i32, i32)> {
	let (mut x, mut z, mut dx, mut dz) = (0i32, 0i32, 0i32, -1i32);
	let diameter = 2 * radius + 1;
	(0..diameter * diameter).map(move |_| {
		let position = (x, z);
		if x == z || (x < 0 && x == -z) || (x > 0 && x == 1 - z) {
			(dx, dz) = (-dz, dx);
		}
		x += dx;
		z += dz;
		position
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{AIR, GRASS_BLOCK, STONE, WATER};
	use scaffolding_core::instance::block::default_state;
	use scaffolding_core::instance::dimension::DimensionType;

	#[test]
	fn full_and_partial_top_faces() {
		assert!(is_top_face_full(STONE));
		assert!(is_top_face_full(GRASS_BLOCK));
		assert!(!is_top_face_full(AIR));
		assert!(!is_top_face_full(WATER));
		let state = |name: &str| default_state(name).unwrap();
		// A bottom slab does not reach the top. A snow layer of 1 has no collision.
		assert!(!is_top_face_full(state("minecraft:stone_slab")));
		assert!(!is_top_face_full(state("minecraft:snow")));
		assert!(!is_top_face_full(state("minecraft:oak_fence")));
		assert!(is_top_face_full(state("minecraft:oak_leaves")));
		assert!(is_top_face_full(state("minecraft:snow_block")));
	}

	/// The vanilla spiral of `setInitialSpawn` visits each of the 11 x 11 chunks once, from the
	/// center.
	#[test]
	fn the_spiral_visits_each_chunk_once() {
		let rules = HeightmapRules::vanilla();
		let mut visited = Vec::new();
		let spawn = initial_spawn((100, -100), rules, |pos| {
			visited.push(pos);
			Chunk::new(pos, &DimensionType::OVERWORLD)
		});
		assert_eq!(spawn, (6 * 16 + 8, SPAWN_HEIGHT, -7 * 16 + 8));
		assert_eq!(visited.len(), 121);
		assert_eq!(visited[0], ChunkPos::new(6, -7));
		assert_eq!(visited[1], ChunkPos::new(7, -7));
		let unique: std::collections::HashSet<_> = visited.iter().copied().collect();
		assert_eq!(unique.len(), 121);
	}

	#[test]
	fn a_column_with_water_on_top_gives_no_spawn() {
		let rules = HeightmapRules::vanilla();
		let pos = ChunkPos::new(0, 0);
		let mut chunk = Chunk::new(pos, &DimensionType::OVERWORLD);
		for x in 0..16 {
			for z in 0..16 {
				chunk.set_block(x, 60, z, STONE);
				chunk.set_block(
					x,
					61,
					z,
					if x == 0 {
						WATER
					} else {
						GRASS_BLOCK
					},
				);
			}
		}
		assert_eq!(spawn_pos_in_chunk(&chunk, rules), Some((1, 62, 0)));
	}
}
