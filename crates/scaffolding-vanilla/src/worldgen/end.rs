//! The vanilla 26.3 End terrain and biomes (milestone 16.2): the noise settings `minecraft:end`
//! and the biome source `minecraft:the_end`.
//!
//! The density functions come from the 26.3 data pack. The noise router is small, so this file
//! has it as code, in the same operation order as the compiled vanilla samplers:
//!
//! ```text
//! islands       = max((clamp(100 - distance_xz(0, 0), -100, 80) - 8) / 128, end_outer_islands)
//! sloped_cheese = islands + old_blended_noise(0.25, 0.25, 80, 160, smear 4)
//! final_density = squeeze(interpolated(0.64 * lerp(y_gradient(4..32), -0.234375,
//!                     lerp(y_gradient(56..312, 1 to 0), -23.4375, sloped_cheese)))) + beardifier
//! ```
//!
//! The noise cells are 8 x 4 x 8 blocks, from Y 0 to 128. A block with a density above 0 is end
//! stone, and each other block is air (the End has no aquifers, no fluid, no carvers, and its
//! surface rule gives end stone). The beardifier is 0, because no End structure changes the
//! terrain.
//!
//! The features (the spikes, chorus plants, return gateways, the small islands of
//! `minecraft:end_island_decorated`, and the platform) are in `feature::end` (milestone 16.3).
//! The structure starts (end cities) are in `structure` (milestone F6). Their pieces are not done
//! yet (milestone F7).

use super::carver::GenerationContext;
use super::feature::end::end_feature_steps;
use super::feature::{FeatureStage, TerrainSource};
use super::noise::{BlendedNoise, BlendedNoiseSettings, SimplexNoise, clamp, java_max, lerp, lerp_density, sqrt};
use super::random::RandomSource;
use super::seed::{BLENDED_NOISE_SEED, GenerationSeeds};
use super::structure::template::StructureTemplates;
use super::structure::{NoiseColumn, StructureSource, StructureStart, StructureState, StructureTry};
use sandstone::protocol::game::world::block_states::{AIR, END_STONE};
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{ChunkGenerator, biome_id};
use scaffolding_core::{Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::Arc;

/// `minecraft:end/base_3d_noise`.
pub const END_BASE_3D_NOISE: BlendedNoiseSettings = BlendedNoiseSettings {
	xz_scale: 0.25,
	y_scale: 0.25,
	xz_factor: 80.0,
	y_factor: 160.0,
	smear_scale_multiplier: 4.0,
};

/// The noise settings `minecraft:end`: the noise starts at Y 0 and is 128 blocks high.
pub const NOISE_MIN_Y: i32 = 0;
pub const NOISE_HEIGHT: i32 = 128;
/// `cell_size_xz` and `cell_size_y` of the `interpolated` function.
const CELL_XZ: i32 = 8;
const CELL_Y: i32 = 4;

/// The End biomes, in the order of `TheEndBiomeSource`.
pub const THE_END: &str = "minecraft:the_end";
pub const END_HIGHLANDS: &str = "minecraft:end_highlands";
pub const END_MIDLANDS: &str = "minecraft:end_midlands";
pub const SMALL_END_ISLANDS: &str = "minecraft:small_end_islands";
pub const END_BARRENS: &str = "minecraft:end_barrens";

/// The End noise router for one world seed.
#[derive(Debug, Clone)]
pub struct EndNoise {
	island_noise: SimplexNoise,
	base_3d: BlendedNoise,
}

impl EndNoise {
	pub fn new(seed: i64) -> Self {
		// The End noise settings use `legacy_random_source: true`.
		let seeds = GenerationSeeds::new(seed, true);
		let mut island_random = seeds.end_islands();
		island_random.consume_count(17292);
		Self {
			island_noise: SimplexNoise::new(&mut island_random, true),
			base_3d: BlendedNoise::new(END_BASE_3D_NOISE, &mut seeds.named(BLENDED_NOISE_SEED)),
		}
	}

	/// `EndIslandFunction.getHeightValue`: the height of the outer islands near a point of the
	/// 8 block grid. Vanilla starts at -100 and takes the highest island around.
	fn outer_island_height(&self, x: i32, z: i32) -> f32 {
		let (cx, cz) = (x / 2, z / 2);
		let (rx, rz) = (x % 2, z % 2);
		let mut height = -100.0f32;
		for m in -12..=12 {
			for n in -12..=12 {
				let ix = cx.wrapping_add(m) as i64;
				let iz = cz.wrapping_add(n) as i64;
				if ix * ix + iz * iz > 4096 && self.island_noise.get(ix as f64, iz as f64) < -0.9f32 {
					let size = ((ix as f32).abs() * 3439.0 + (iz as f32).abs() * 147.0) % 13.0 + 9.0;
					let dx = (rx - m * 2) as f32;
					let dz = (rz - n * 2) as f32;
					let island = clamp(100.0 - sqrt(dx * dx + dz * dz) * size, -100.0, 80.0);
					height = java_max(height, island);
				}
			}
		}
		height
	}

	/// `minecraft:end_outer_islands` at a block column.
	fn outer_islands(&self, x: i32, z: i32) -> f32 {
		(self.outer_island_height(x / 8, z / 8) - 8.0) / 128.0
	}

	/// `minecraft:end/islands` at a block column (it is a slice at Y 0, so Y has no effect): the
	/// main island around 0, 0, or the outer islands.
	pub fn islands(&self, x: i32, z: i32) -> f32 {
		// distance_to_point (euclidean) to 0, 0, 0 at Y 0.
		let dx = 0i32.wrapping_sub(x) as f32;
		let dz = 0i32.wrapping_sub(z) as f32;
		let distance = sqrt(dx * dx + 0.0 * 0.0 + dz * dz);
		let main = (clamp(100.0 - distance, -100.0, 80.0) - 8.0) * 0.0078125;
		java_max(main, self.outer_islands(x, z))
	}

	/// The input of the `interpolated` function at a block: everything in `final_density` below
	/// the interpolation. `islands` is the value of `islands(x, z)`.
	fn cell_corner(&self, x: i32, y: i32, z: i32, islands: f32) -> f32 {
		let sloped_cheese = islands + self.base_3d.sample(x, y, z);
		// gradient Y 56 (1.0) to 312 (0.0).
		let top = 1.0f32 + (y.clamp(56, 312) - 56) as f32 * ((0.0f32 - 1.0) / (312 - 56) as f32);
		let upper = lerp_density(top, -23.4375, sloped_cheese);
		// gradient Y 4 (0.0) to 32 (1.0).
		let bottom = 0.0f32 + (y.clamp(4, 32) - 4) as f32 * ((1.0f32 - 0.0) / (32 - 4) as f32);
		let lower = lerp_density(bottom, -0.234375, upper);
		// blend_density gives its input when there is no blending, then mul 0.64.
		lower * 0.64
	}

	/// The `final_density` of each block of a chunk from `NOISE_MIN_Y` up, as `[x][y][z]` with Y
	/// relative to `NOISE_MIN_Y`.
	pub fn chunk_densities(&self, pos: ChunkPos) -> Vec<f32> {
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		let cells_xz = (16 / CELL_XZ) as usize;
		let cells_y = (NOISE_HEIGHT / CELL_Y) as usize;
		let (cx_count, cy_count, cz_count) = (cells_xz + 1, cells_y + 1, cells_xz + 1);

		// The interpolated function samples its input at each cell corner.
		let mut corners = vec![0.0f32; cx_count * cy_count * cz_count];
		let corner_index = |cx: usize, cy: usize, cz: usize| (cx * cz_count + cz) * cy_count + cy;
		for cx in 0..cx_count {
			for cz in 0..cz_count {
				let x = min_x + cx as i32 * CELL_XZ;
				let z = min_z + cz as i32 * CELL_XZ;
				let islands = self.islands(x, z);
				for cy in 0..cy_count {
					let y = NOISE_MIN_Y + cy as i32 * CELL_Y;
					corners[corner_index(cx, cy, cz)] = self.cell_corner(x, y, z, islands);
				}
			}
		}

		// `InterpolatedFunction.fillCell`: Z, then X, then Y, and Y adds one step for each block.
		let height = NOISE_HEIGHT as usize;
		let mut out = vec![0.0f32; 16 * height * 16];
		let cell_xz_inv = 1.0f32 / CELL_XZ as f32;
		let cell_y_inv = 1.0f32 / CELL_Y as f32;
		for cz in 0..cells_xz {
			for cx in 0..cells_xz {
				for cy in 0..cells_y {
					let v = |dx: usize, dy: usize, dz: usize| corners[corner_index(cx + dx, cy + dy, cz + dz)];
					for dz in 0..CELL_XZ as usize {
						let tz = dz as f32 * cell_xz_inv;
						let x0y0 = lerp(tz, v(0, 0, 0), v(0, 0, 1));
						let x0y1 = lerp(tz, v(0, 1, 0), v(0, 1, 1));
						let x1y0 = lerp(tz, v(1, 0, 0), v(1, 0, 1));
						let x1y1 = lerp(tz, v(1, 1, 0), v(1, 1, 1));
						for dx in 0..CELL_XZ as usize {
							let tx = dx as f32 * cell_xz_inv;
							let y0 = lerp(tx, x0y0, x1y0);
							let y1 = lerp(tx, x0y1, x1y1);
							let step = (y1 - y0) * cell_y_inv;
							let mut value = y0 + step * 0.0;
							let bx = cx * CELL_XZ as usize + dx;
							let bz = cz * CELL_XZ as usize + dz;
							for dy in 0..CELL_Y as usize {
								let by = cy * CELL_Y as usize + dy;
								// squeeze, then add the beardifier (0).
								out[(bx * height + by) * 16 + bz] = squeeze(value) + 0.0;
								value += step;
							}
						}
					}
				}
			}
		}
		out
	}

	/// The `final_density` of one block column from `NOISE_MIN_Y` up: the same values as
	/// `chunk_densities` for this column, from the four cell corner columns around it.
	pub fn column_densities(&self, x: i32, z: i32) -> Vec<f32> {
		let (x0, z0) = (x.div_euclid(CELL_XZ) * CELL_XZ, z.div_euclid(CELL_XZ) * CELL_XZ);
		let (dx, dz) = (x - x0, z - z0);
		let cells_y = (NOISE_HEIGHT / CELL_Y) as usize;
		let corner_column = |cx: i32, cz: i32| {
			let islands = self.islands(cx, cz);
			(0..=cells_y).map(|cy| self.cell_corner(cx, NOISE_MIN_Y + cy as i32 * CELL_Y, cz, islands)).collect::<Vec<f32>>()
		};
		let c00 = corner_column(x0, z0);
		let c01 = corner_column(x0, z0 + CELL_XZ);
		let c10 = corner_column(x0 + CELL_XZ, z0);
		let c11 = corner_column(x0 + CELL_XZ, z0 + CELL_XZ);
		let cell_xz_inv = 1.0f32 / CELL_XZ as f32;
		let cell_y_inv = 1.0f32 / CELL_Y as f32;
		let tz = dz as f32 * cell_xz_inv;
		let tx = dx as f32 * cell_xz_inv;
		let mut out = vec![0.0f32; NOISE_HEIGHT as usize];
		for cy in 0..cells_y {
			let x0y0 = lerp(tz, c00[cy], c01[cy]);
			let x0y1 = lerp(tz, c00[cy + 1], c01[cy + 1]);
			let x1y0 = lerp(tz, c10[cy], c11[cy]);
			let x1y1 = lerp(tz, c10[cy + 1], c11[cy + 1]);
			let y0 = lerp(tx, x0y0, x1y0);
			let y1 = lerp(tx, x0y1, x1y1);
			let step = (y1 - y0) * cell_y_inv;
			let mut value = y0 + step * 0.0;
			for dy in 0..CELL_Y as usize {
				out[cy * CELL_Y as usize + dy] = squeeze(value) + 0.0;
				value += step;
			}
		}
		out
	}

	/// `TheEndBiomeSource.getNoiseBiome`. The biome depends on the chunk only: the main island
	/// within 64 chunks of 0, 0, else the `islands` value at the center of the chunk.
	pub fn biome(&self, chunk_x: i32, chunk_z: i32) -> &'static str {
		let (sx, sz) = (chunk_x as i64, chunk_z as i64);
		if sx * sx + sz * sz <= 4096 {
			return THE_END;
		}
		let x = (chunk_x.wrapping_mul(2).wrapping_add(1)).wrapping_mul(8);
		let z = (chunk_z.wrapping_mul(2).wrapping_add(1)).wrapping_mul(8);
		let erosion = self.islands(x, z) as f64;
		if erosion > 0.25 {
			END_HIGHLANDS
		} else if erosion >= -0.0625 {
			END_MIDLANDS
		} else if erosion < -0.21875 {
			SMALL_END_ISLANDS
		} else {
			END_BARRENS
		}
	}
}

/// The `squeeze` density function: `c / 2 - c³ / 24`, with `c` the value clamped to -1..1.
fn squeeze(value: f32) -> f32 {
	let c = clamp(value, -1.0, 1.0);
	c / 2.0 - c * c * c / 24.0
}

/// The vanilla End as a `ChunkGenerator`: the main island, the outer islands, the five End
/// biomes, and the End features (`feature::end`). It finds the end city starts
/// (`structure_starts`), but it does not place their pieces yet (milestone F7).
pub struct EndGenerator {
	noise: EndNoise,
	dimension: DimensionType,
	features: FeatureStage,
	/// The structure sets of the End (the end cities) and the starts of the last chunks.
	structures: StructureState,
}

/// The End biomes (`TheEndBiomeSource.possibleBiomes`).
const END_BIOMES: [&str; 5] = [THE_END, END_HIGHLANDS, END_MIDLANDS, SMALL_END_ISLANDS, END_BARRENS];

impl EndGenerator {
	/// A generator for the End of the world with this seed. `dimension` is the End dimension type
	/// (or another type that has Y 0 to 128).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		// `WorldGenerationContext`: the generator starts at Y 0 and is 128 blocks deep.
		let context = GenerationContext {
			min_y: NOISE_MIN_Y.max(dimension.min_y),
			height: NOISE_HEIGHT.min(dimension.height),
		};
		Self {
			noise: EndNoise::new(seed),
			dimension,
			features: FeatureStage::new(seed, dimension, context, end_feature_steps()),
			structures: StructureState::new(seed, &END_BIOMES, StructureTemplates::vanilla()),
		}
	}

	/// Use other structure templates for the end cities. The generator uses the built-in vanilla
	/// templates (`StructureTemplates::vanilla`) by default.
	pub fn set_structure_templates(&mut self, templates: Option<Arc<StructureTemplates>>) {
		self.structures = StructureState::new(self.structures.seed(), &END_BIOMES, templates);
	}

	/// The structure state of the End.
	pub fn structures(&self) -> &StructureState {
		&self.structures
	}

	/// The structure starts of a chunk (`createStructures`).
	pub fn structure_starts(&self, pos: ChunkPos) -> Arc<[StructureStart]> {
		self.structures.starts(self, pos)
	}

	/// Each structure try of `createStructures` in a chunk.
	pub fn structure_tries(&self, pos: ChunkPos) -> Vec<StructureTry> {
		self.structures.tries(self, pos)
	}

	/// The structure references of a chunk (`createReferences`).
	pub fn structure_references(&self, pos: ChunkPos) -> BTreeMap<&'static str, Vec<ChunkPos>> {
		self.structures.references(self, pos)
	}

	/// The noise range of the dimension: the lowest Y and the number of blocks.
	fn noise_range(&self) -> (i32, i32) {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(min_y, max_y - min_y)
	}

	pub fn noise(&self) -> &EndNoise {
		&self.noise
	}

	/// The feature stage, for example to set its cache capacity.
	pub fn features_mut(&mut self) -> &mut FeatureStage {
		&mut self.features
	}

	/// The chunk after the terrain stage: the biomes and the end stone of the noise, with no
	/// features.
	pub fn terrain_chunk(&self, pos: ChunkPos, chunk: &mut Chunk) {
		chunk.fill_biome(biome_id(self.noise.biome(pos.x, pos.z)));
		let densities = self.noise.chunk_densities(pos);
		let height = NOISE_HEIGHT as usize;
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		for x in 0..16usize {
			for z in 0..16usize {
				for y in min_y..max_y {
					let by = (y - NOISE_MIN_Y) as usize;
					if densities[(x * height + by) * 16 + z] > 0.0 {
						chunk.set_block(x as u8, y, z as u8, END_STONE);
					}
				}
			}
		}
	}
}

impl StructureSource for EndGenerator {
	fn noise_biome(&self, quart_x: i32, _quart_y: i32, quart_z: i32) -> &'static str {
		self.noise.biome(quart_x >> 2, quart_z >> 2)
	}

	fn possible_biomes(&self) -> &[&'static str] {
		&END_BIOMES
	}

	/// The End has no aquifers: end stone where the density is above 0, else air.
	fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
		let (min_y, height) = self.noise_range();
		let densities = self.noise.column_densities(x, z);
		let states = (min_y..min_y + height.max(0))
			.map(|y| {
				let density = densities.get((y - NOISE_MIN_Y) as usize).copied().unwrap_or(0.0);
				if density > 0.0 {
					END_STONE
				} else {
					AIR
				}
			})
			.collect();
		NoiseColumn {
			min_y,
			states,
		}
	}

	/// The noise settings `minecraft:end` have the sea level 0.
	fn sea_level(&self) -> i32 {
		0
	}

	fn generation_context(&self) -> GenerationContext {
		let (min_y, height) = self.noise_range();
		GenerationContext {
			min_y,
			height,
		}
	}

	fn level_min_y(&self) -> i32 {
		self.dimension.min_y
	}

	fn level_height(&self) -> i32 {
		self.dimension.height
	}
}

impl TerrainSource for EndGenerator {
	fn terrain(&self, pos: ChunkPos) -> super::feature::TerrainChunk {
		let mut chunk = Chunk::new(pos, &self.dimension);
		self.terrain_chunk(pos, &mut chunk);
		chunk.into()
	}

	/// `TheEndBiomeSource.getNoiseBiome`: the biome of the chunk of the quart.
	fn uncached_noise_biome(&self, quart_x: i32, _quart_y: i32, quart_z: i32) -> i32 {
		biome_id(self.noise.biome(quart_x >> 2, quart_z >> 2))
	}

	fn structure_starts(&self, pos: ChunkPos) -> Vec<super::structure::StructureStart> {
		self.structures.starts_for_chunk(self, pos)
	}

	fn structure_templates(&self) -> Option<&StructureTemplates> {
		self.structures.templates()
	}
}

impl ChunkGenerator for EndGenerator {
	fn locate_biome(&self, names: &[&str], origin: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		super::biome_search::locate(names, self.possible_biomes(), origin, self.level_min_y(), self.level_max_y() + 1, |x, y, z| self.noise_biome(x, y, z))
	}

	fn locate_structure(
		&self,
		names: &[&str],
		origin: [i32; 3],
		loader: Option<&dyn scaffolding_core::ChunkLoader>,
	) -> anyhow::Result<Option<scaffolding_core::instance::generator::LocatedStructure>> {
		self.structures.locate(self, names, origin, loader)
	}

	/// The terrain and the features of the chunk and of its 8 neighbors.
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.features.generate(self, pos, chunk);
	}

	/// The Y above the highest end stone of the column, or Y 64 over the void. This is the
	/// terrain only, with no features.
	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let densities = self.noise.chunk_densities(ChunkPos::of_block(x, z));
		let (bx, bz) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
		let height = NOISE_HEIGHT as usize;
		(0..height).rev().find(|by| densities[(bx * height + by) * 16 + bz] > 0.0).map_or(64, |by| NOISE_MIN_Y + by as i32 + 1)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_main_island_is_at_the_origin() {
		let generator = EndGenerator::new(12345, DimensionType::THE_END);
		let top = generator.surface_y(0, 0);
		assert!((40..90).contains(&top), "the main island top at 0, 0 is {top}");
		// The void between the main island and the outer islands.
		assert_eq!(generator.surface_y(400, 400), 64);
		let mut chunk = Chunk::new(ChunkPos::new(0, 0), &DimensionType::THE_END);
		generator.generate(ChunkPos::new(0, 0), &mut chunk);
		assert_eq!(chunk.block(0, top - 1, 0), Some(END_STONE));
		assert_eq!(chunk.biome(0, 64, 0), Some(biome_id(THE_END)));
	}

	#[test]
	fn outer_biomes_follow_the_islands_value() {
		let noise = EndNoise::new(12345);
		assert_eq!(noise.biome(64, 0), THE_END);
		assert_eq!(noise.biome(-40, 45), THE_END, "40² + 45² <= 4096");
		let outer: Vec<_> = (100..140).map(|x| noise.biome(x, 7)).collect();
		assert!(outer.iter().all(|b| *b != THE_END));
		assert!(outer.contains(&SMALL_END_ISLANDS), "{outer:?}");
	}

	/// The spikes of the main island: obsidian up to the height, then bedrock and fire for the
	/// crystal, and iron bars on the guarded spikes.
	#[test]
	fn the_spikes_are_generated() {
		use crate::worldgen::feature::end::end_spikes;
		use scaffolding_core::instance::block::{block_name, property};
		let generator = EndGenerator::new(12345, DimensionType::THE_END);
		for spike in end_spikes(12345) {
			let pos = ChunkPos::of_block(spike.center_x, spike.center_z);
			let mut chunk = Chunk::new(pos, &DimensionType::THE_END);
			generator.generate(pos, &mut chunk);
			let (x, z) = (spike.center_x.rem_euclid(16) as u8, spike.center_z.rem_euclid(16) as u8);
			let name = |y: i32| chunk.block(x, y, z).and_then(block_name);
			assert_eq!(name(spike.height - 1), Some("minecraft:obsidian"), "{spike:?}");
			assert_eq!(name(spike.height), Some("minecraft:bedrock"), "{spike:?}");
			assert_eq!(name(spike.height + 1), Some("minecraft:fire"), "{spike:?}");
			let top = chunk.block(x, spike.height + 3, z).unwrap_or(0);
			if spike.guarded {
				assert_eq!(block_name(top), Some("minecraft:iron_bars"), "{spike:?}");
				assert_eq!(property(top, "north"), Some("true"));
			} else {
				assert_eq!(block_name(top), Some("minecraft:air"), "{spike:?}");
			}
		}
	}

	/// The same chunks in a different request order, and after the chunks left a small cache.
	#[test]
	fn the_request_order_and_the_cache_do_not_change_the_spikes() {
		let positions: Vec<ChunkPos> = (-3..=3).flat_map(|z| (-3..=3).map(move |x| ChunkPos::new(x, z))).collect();
		let first = EndGenerator::new(7, DimensionType::THE_END);
		let mut second = EndGenerator::new(7, DimensionType::THE_END);
		second.features_mut().set_cache_capacity(25);
		let generate = |generator: &EndGenerator, pos: ChunkPos| {
			let mut chunk = Chunk::new(pos, &DimensionType::THE_END);
			generator.generate(pos, &mut chunk);
			chunk
		};
		let forward: Vec<Chunk> = positions.iter().map(|p| generate(&first, *p)).collect();
		let backward: Vec<Chunk> = positions.iter().rev().map(|p| generate(&second, *p)).collect();
		assert!(second.features_mut().cached_chunks() <= 25 + 25);
		for (a, b) in forward.iter().zip(backward.iter().rev()) {
			assert_eq!(a.to_packet_data(), b.to_packet_data(), "chunk {:?}", a.pos());
		}
		// A chunk that left the cache is made again with the same blocks.
		let again = generate(&second, positions[0]);
		assert_eq!(again.to_packet_data(), forward[0].to_packet_data());
	}

	/// Four workers that generate overlapping chunks at the same time, with a small cache, give
	/// the same spikes as one worker.
	#[test]
	fn parallel_workers_give_the_same_spikes() {
		let positions: Vec<ChunkPos> = (-4..=4).flat_map(|z| (-4..=4).map(move |x| ChunkPos::new(x, z))).collect();
		let generate = |generator: &EndGenerator, pos: ChunkPos| {
			let mut chunk = Chunk::new(pos, &DimensionType::THE_END);
			generator.generate(pos, &mut chunk);
			chunk.to_packet_data()
		};
		let single = EndGenerator::new(7, DimensionType::THE_END);
		let want: Vec<_> = positions.iter().map(|p| generate(&single, *p)).collect();
		let mut parallel = EndGenerator::new(7, DimensionType::THE_END);
		parallel.features_mut().set_cache_capacity(40);
		let parallel = &parallel;
		let got: Vec<Vec<Option<_>>> = std::thread::scope(|scope| {
			let workers: Vec<_> = (0..4)
				.map(|worker| {
					let positions = &positions;
					let generate = &generate;
					scope.spawn(move || {
						// Each worker starts at a different chunk, so the areas overlap.
						let start = worker * positions.len() / 4;
						let mut out: Vec<_> = positions.iter().map(|_| None).collect();
						for i in (start..positions.len()).chain(0..start) {
							out[i] = Some(generate(parallel, positions[i]));
						}
						out
					})
				})
				.collect();
			workers.into_iter().map(|w| w.join().unwrap()).collect()
		});
		for out in got {
			for ((pos, want), got) in positions.iter().zip(&want).zip(out) {
				assert_eq!(got.as_ref(), Some(want), "chunk {pos:?}");
			}
		}
	}

	/// A flight away and back: the stage forgets the decorated chunks of areas that left the
	/// cache, so the area generates again as new chunks do (no restore of each chunk), with the
	/// same blocks.
	#[test]
	fn an_area_that_left_the_cache_generates_again_with_the_same_spikes() {
		let mut generator = EndGenerator::new(7, DimensionType::THE_END);
		generator.features_mut().set_cache_capacity(25);
		let generate = |generator: &EndGenerator, pos: ChunkPos| {
			let mut chunk = Chunk::new(pos, &DimensionType::THE_END);
			generator.generate(pos, &mut chunk);
			chunk
		};
		let home: Vec<ChunkPos> = (-2..=2).flat_map(|z| (-2..=2).map(move |x| ChunkPos::new(x, z))).collect();
		let before: Vec<Chunk> = home.iter().map(|p| generate(&generator, *p)).collect();
		for x in 3..40 {
			for z in -2..=2 {
				generate(&generator, ChunkPos::new(x, z));
			}
		}
		assert!(generator.features_mut().decorated_chunks() < 100, "the decorated chunks far behind are forgotten");
		for (pos, chunk) in home.iter().zip(&before) {
			assert_eq!(generate(&generator, *pos).to_packet_data(), chunk.to_packet_data(), "chunk {pos:?}");
		}
	}

	#[test]
	fn squeeze_matches_vanilla() {
		assert_eq!(squeeze(0.0), 0.0);
		assert_eq!(squeeze(5.0), 0.5 - 1.0 / 24.0);
		assert_eq!(squeeze(-1.0), -0.5 + 1.0 / 24.0);
	}
}
