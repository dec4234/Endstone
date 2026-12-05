//! The vanilla 26.3 overworld generator (milestone 16.2): the noise settings
//! `minecraft:overworld` and the biome source preset `minecraft:overworld`.
//!
//! Status:
//!
//! - The biomes are the vanilla biomes (`OverworldBiomeSource`, milestone O3 of `OVERWORLD.md`).
//! - The terrain is the noise fill of `NoiseBasedChunkGenerator.doFill` (milestones O4 and O5):
//!   the volume path of `final_density` over the chunk, in one caching context, as one
//!   `NoiseChunk` does, and the vanilla aquifers (`aquifer::NoiseBasedAquifer`) for each block.
//! - The surface is `buildSurface` (milestone O6): the material rule `minecraft:overworld`
//!   (`surface::MaterialSystem`) in the caching context of the fill, with the biome zoom over the
//!   noise biomes of the chunk and its neighbors.
//! - The carvers are `generateCarvers` (milestone O7): the carvers of the chunks in a radius of 8
//!   chunks mark a carving mask (`carver`), and `applyCarvingMask` sets the marked blocks with the
//!   aquifer of the fill and replaces the dirt under carved grass with the top material.
//! - The world spawn is `MinecraftServer.setInitialSpawn` (milestone O8, `spawn`): the noise
//!   search near the `spawn_target` of the noise settings, then the first column for a spawn in
//!   the chunks around it.
//! - `vanilla_generator` gives this generator for the overworld (O8).
//! - The features (milestone 16.3, `feature`): `generate` gives finished chunks through a
//!   `FeatureStage`. The ores and `freeze_top_layer` are ported. The other features are in the
//!   feature lists with no placement.
//! - The structure starts (milestone F6, `structure`): `structure_starts` and
//!   `structure_references`. The structure pieces are not placed yet (see `FEATURES.md`).

use super::aquifer::{AquiferSamplers, FluidPicker, NoiseBasedAquifer};
use super::carver::{self, CarvingMask, GenerationContext};
use super::feature::overworld::overworld_feature_steps;
use super::feature::{FeatureStage, TerrainSource};
use super::noise::DensityVolume;
use super::overworld_biomes::OverworldBiomeSource;
use super::reference::{HeightmapRules, Stage};
use super::router::{OverworldNoise, OverworldPreset};
use super::sampler::{Sampler, SamplerContext};
use super::seed::{GenerationSeeds, obfuscate_seed};
use super::spawn::{self, OVERWORLD_SPAWN_TARGET, SpawnSamplers};
use super::structure::beardifier::Beardifier;
use super::structure::template::StructureTemplates;
use super::structure::{NoiseColumn, StructureSource, StructureStart, StructureState, StructureTry};
use super::surface::{BiomeZoom, MaterialSystem};
use endstone::instance::SpawnPoint;
use endstone::instance::block::block_name;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::ChunkGenerator;
use endstone::instance::generator::biome_id;
use endstone::{Chunk, ChunkPos};
use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, DIRT, LAVA, STONE, WATER};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// The noise settings `minecraft:overworld`: the noise starts at Y -64 and is 384 blocks high.
pub const NOISE_MIN_Y: i32 = -64;
pub const NOISE_HEIGHT: i32 = 384;
/// `sea_level` of the noise settings.
pub const SEA_LEVEL: i32 = 63;
/// The global fluid picker gives lava below this Y (`min(-54, sea_level)`).
pub const LAVA_LEVEL: i32 = -54;
/// `default_block` of the noise settings.
pub const DEFAULT_BLOCK: i32 = STONE;
/// The global fluid picker of the noise settings (`default_fluid` is water).
pub const FLUID_PICKER: FluidPicker = FluidPicker::new(SEA_LEVEL, WATER);
/// The `WorldGenerationContext` of the overworld noise settings.
pub const GENERATION_CONTEXT: GenerationContext = GenerationContext {
	min_y: NOISE_MIN_Y,
	height: NOISE_HEIGHT,
};

/// The vanilla overworld as a `ChunkGenerator`: the vanilla biomes, the noise fill with the
/// aquifers, the surface, the carvers, and the world spawn.
pub struct OverworldGenerator {
	biomes: OverworldBiomeSource,
	/// The noise biomes of the last chunks (`chunk_biomes`).
	biome_cache: Mutex<BiomeCache>,
	final_density: Arc<Sampler>,
	aquifer: AquiferSamplers,
	surface: MaterialSystem,
	seeds: GenerationSeeds,
	/// `BiomeManager.obfuscateSeed` of the world seed.
	zoom_seed: i64,
	/// The functions of the spawn search (`spawn_target`).
	spawn: SpawnSamplers,
	dimension: DimensionType,
	/// The feature stage (`applyBiomeDecoration`) and the chunks that are not finished.
	features: FeatureStage,
	/// The structure sets, the ring positions of the strongholds, and the starts of the last
	/// chunks.
	structures: StructureState,
}

/// A block of the noise fill that vanilla marks for postprocessing
/// (`ChunkAccess.markPosForPostProcessing`): a fluid that the aquifer gives a fluid update. `x`
/// and `z` are local to the chunk, and `y` is the world Y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostProcessPos {
	pub x: u8,
	pub y: i32,
	pub z: u8,
}

/// The result of `OverworldGenerator::build_terrain`.
#[derive(Debug, Clone, Default)]
pub struct Terrain {
	/// The fluids that vanilla marks for postprocessing. Endstone does not run these fluid
	/// updates yet.
	pub post_processing: Vec<PostProcessPos>,
	/// The carving mask of the carvers stage, or `None` if the stage did not run. Vanilla 26.3
	/// does not keep the mask in the chunk after the stage.
	pub carving_mask: Option<CarvingMask>,
}

impl OverworldGenerator {
	/// A generator for the overworld of the world with this seed. `dimension` is the overworld
	/// dimension type (or another type with sections from a multiple of 16).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		let mut noise = OverworldNoise::new(seed, OverworldPreset::Default);
		let final_density = noise.sampler(&noise.router.final_density.clone());
		let aquifer = AquiferSamplers::new(&mut noise);
		let surface = MaterialSystem::overworld(&mut noise);
		let seeds = noise.seeds();
		let router = noise.router.clone();
		let spawn = SpawnSamplers {
			functions: [&router.continents, &router.erosion, &router.ridges, &router.temperature, &router.vegetation].map(|f| noise.sampler(f)),
		};
		let biomes = OverworldBiomeSource::new(&mut noise);
		let structures = StructureState::new(seed, biomes.possible_biomes(), StructureTemplates::vanilla());
		Self {
			biomes,
			biome_cache: Mutex::new(BiomeCache::default()),
			final_density,
			aquifer,
			surface,
			seeds,
			zoom_seed: obfuscate_seed(seed),
			spawn,
			dimension,
			features: FeatureStage::new(
				seed,
				dimension,
				GenerationContext {
					min_y: NOISE_MIN_Y.max(dimension.min_y),
					height: NOISE_HEIGHT.min(dimension.height),
				},
				overworld_feature_steps(),
			),
			structures,
		}
	}

	/// Use other structure templates for the structure starts and pieces. The generator uses the
	/// built-in vanilla templates (`StructureTemplates::vanilla`) by default. With `None`, the
	/// structures that need templates (villages, mansions, and others) do not start.
	pub fn set_structure_templates(&mut self, templates: Option<Arc<StructureTemplates>>) {
		self.structures = StructureState::new(self.structures.seed(), self.biomes.possible_biomes(), templates);
	}

	/// The structure state of the overworld (`ChunkGeneratorStructureState`).
	pub fn structures(&self) -> &StructureState {
		&self.structures
	}

	/// The structure starts of a chunk (`createStructures`).
	pub fn structure_starts(&self, pos: ChunkPos) -> Arc<[StructureStart]> {
		self.structures.starts(self, pos)
	}

	/// Each structure try of `createStructures` in a chunk, also the tries that give no start.
	pub fn structure_tries(&self, pos: ChunkPos) -> Vec<StructureTry> {
		self.structures.tries(self, pos)
	}

	/// The structure references of a chunk (`createReferences`): the chunks with a start whose box
	/// covers this chunk, for each structure.
	pub fn structure_references(&self, pos: ChunkPos) -> BTreeMap<&'static str, Vec<ChunkPos>> {
		self.structures.references(self, pos)
	}

	/// The noise range of the dimension: the lowest Y and the number of blocks.
	fn noise_range(&self) -> (i32, i32) {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(min_y, max_y - min_y)
	}

	/// `NoiseBasedChunkGenerator.iterateNoiseColumn`: the blocks of the noise fill with the
	/// aquifers in one column, from the top down, in a volume of this column only. `stop` ends the
	/// walk at a block (the block is in the result).
	fn iterate_noise_column(&self, x: i32, z: i32, mut stop: impl FnMut(i32) -> bool) -> NoiseColumn {
		let (min_y, height) = self.noise_range();
		let mut column = NoiseColumn {
			min_y,
			states: vec![AIR; height.max(0) as usize],
		};
		if height <= 0 {
			return column;
		}
		let volume = DensityVolume::new(1, height, 1, x, min_y, z);
		let mut ctx = SamplerContext::cached();
		let mut aquifer = NoiseBasedAquifer::new(&self.aquifer, FLUID_PICKER, &mut ctx, &volume);
		let mut densities = vec![0.0f32; volume.size()];
		self.final_density.sample_volume(&mut ctx, &mut densities, &volume);
		for y in (0..height).rev() {
			let density = densities[volume.index(0, y, 0)];
			let state = aquifer.compute_substance(&mut ctx, x, min_y + y, z, density as f64).unwrap_or(DEFAULT_BLOCK);
			column.states[y as usize] = state;
			if stop(state) {
				break;
			}
		}
		column
	}

	/// `NoiseBasedChunkGenerator.getOrigin`: the block X and Z of the noise spawn search, near the
	/// `spawn_target` of the noise settings.
	pub fn spawn_origin(&self) -> (i32, i32) {
		spawn::find_spawn_position(&self.spawn, &OVERWORLD_SPAWN_TARGET)
	}

	/// The world spawn of a new world (`MinecraftServer.setInitialSpawn`): the spawn origin, then
	/// the first column with a spawn in the 11 x 11 chunks around it. This generates these chunks
	/// (usually only the first) with their features. Endstone does not have all features yet (for
	/// example trees), so the Y can differ from vanilla where such a feature is at the spawn column.
	pub fn initial_spawn(&self) -> (i32, i32, i32) {
		spawn::initial_spawn(self.spawn_origin(), HeightmapRules::vanilla(), |pos| {
			let mut chunk = Chunk::new(pos, &self.dimension);
			self.generate(pos, &mut chunk);
			chunk
		})
	}

	pub fn biomes(&self) -> &OverworldBiomeSource {
		&self.biomes
	}

	/// The noise biomes of a chunk (the biomes stage, `OverworldBiomeSource::chunk_biomes`). The
	/// generator keeps the biomes of the last `BIOME_CACHE_CHUNKS` chunks, because the surface of
	/// each chunk reads the biomes of its 8 neighbors.
	pub fn chunk_biomes(&self, pos: ChunkPos) -> Arc<[&'static str]> {
		if let Some(biomes) = self.biome_cache.lock().unwrap_or_else(|e| e.into_inner()).chunks.get(&pos).cloned() {
			return biomes;
		}
		let biomes: Arc<[&'static str]> = self.biomes.chunk_biomes(pos, self.dimension.min_y, self.dimension.height).into();
		let mut cache = self.biome_cache.lock().unwrap_or_else(|e| e.into_inner());
		if let Some(cached) = cache.chunks.get(&pos) {
			return cached.clone();
		}
		if cache.order.len() >= BIOME_CACHE_CHUNKS
			&& let Some(old) = cache.order.pop_front()
		{
			cache.chunks.remove(&old);
		}
		cache.order.push_back(pos);
		cache.chunks.insert(pos, biomes.clone());
		biomes
	}

	/// The noise volume of a chunk (`NoiseBasedChunkGenerator.chunkVolume`, clamped to the
	/// dimension), or `None` if the noise range and the dimension do not overlap.
	pub fn chunk_volume(&self, pos: ChunkPos) -> Option<DensityVolume> {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(max_y > min_y).then(|| DensityVolume::new(16, max_y - min_y, 16, pos.x * 16, min_y, pos.z * 16))
	}

	/// The `final_density` of each block of a chunk in the noise range, with the volume path in
	/// a new caching context. The index of a block is `volume.index(x, y, z)`.
	pub fn chunk_densities(&self, pos: ChunkPos) -> Option<(DensityVolume, Vec<f32>)> {
		let volume = self.chunk_volume(pos)?;
		let mut densities = vec![0.0f32; volume.size()];
		self.final_density.sample_volume(&mut SamplerContext::cached(), &mut densities, &volume);
		Some((volume, densities))
	}

	/// `NoiseBasedChunkGenerator.doFill`: set the block of each position in the chunk from its
	/// density and the aquifer. Air is not set.
	///
	/// The result is the list of the fluids that vanilla marks for postprocessing. Endstone does
	/// not run these fluid updates yet.
	pub fn fill_noise(&self, pos: ChunkPos, chunk: &mut Chunk) -> Vec<PostProcessPos> {
		self.build_terrain(pos, chunk, Stage::Noise).post_processing
	}

	/// `NoiseBasedChunkGenerator.buildTerrain` up to and with `last`: the noise fill, the
	/// surface, and the carvers. `Stage::Biomes` does nothing here.
	///
	/// As in vanilla, one caching context (the `NoiseChunk`) holds the whole task: the aquifer is
	/// made first (it samples the surface level volume), then the fill samples the
	/// `final_density` volume, then the aquifer samples its functions for each block. The surface
	/// and the carvers then sample their functions in the same context, and the carvers use the
	/// same aquifer.
	pub fn build_terrain(&self, pos: ChunkPos, chunk: &mut Chunk, last: Stage) -> Terrain {
		self.build_terrain_with(pos, chunk, last, &Beardifier::default())
	}

	/// `buildTerrain` with the beardifier of the structures near the chunk (the noise fill adds it
	/// to `final_density`).
	pub fn build_terrain_with(&self, pos: ChunkPos, chunk: &mut Chunk, last: Stage, beardifier: &Beardifier) -> Terrain {
		let mut terrain = Terrain::default();
		if last == Stage::Biomes {
			return terrain;
		}
		let Some(volume) = self.chunk_volume(pos) else { return terrain };
		let post_processing = &mut terrain.post_processing;
		let mut ctx = SamplerContext::cached();
		let mut aquifer = NoiseBasedAquifer::new(&self.aquifer, FLUID_PICKER, &mut ctx, &volume);
		let mut densities = vec![0.0f32; volume.size()];
		self.final_density.sample_volume(&mut ctx, &mut densities, &volume);
		let chunk_box = super::structure::BoundingBox::new(pos.x * 16, volume.block_y(0), pos.z * 16, pos.x * 16 + 15, volume.block_y(volume.size_y - 1), pos.z * 16 + 15);
		let beard = !beardifier.is_empty_in(&chunk_box);
		for z in 0..volume.size_z {
			let block_z = volume.block_z(z);
			for x in 0..volume.size_x {
				let block_x = volume.block_x(x);
				for y in (0..volume.size_y).rev() {
					let block_y = volume.block_y(y);
					let mut density = densities[volume.index(x, y, z)];
					if beard {
						density += beardifier.value(block_x, block_y, block_z);
					}
					let state = aquifer.compute_substance(&mut ctx, block_x, block_y, block_z, density as f64).unwrap_or(DEFAULT_BLOCK);
					if state == AIR {
						continue;
					}
					chunk.set_block(x as u8, block_y, z as u8, state);
					if aquifer.should_schedule_fluid_update() && is_fluid(state) {
						post_processing.push(PostProcessPos {
							x: x as u8,
							y: block_y,
							z: z as u8,
						});
					}
				}
			}
		}
		if last == Stage::Noise {
			return terrain;
		}

		let (min_y, height) = (self.dimension.min_y, self.dimension.height);
		let zoom = BiomeZoom::new(self.zoom_seed, pos, min_y, height, |p| self.chunk_biomes(p));
		let mut fluids = Vec::new();
		let mut heights = self.surface.build_surface(chunk, &mut ctx, &volume, &zoom, &mut fluids);
		post_processing.extend(fluids.into_iter().map(|(x, y, z)| PostProcessPos {
			x,
			y,
			z,
		}));
		if last == Stage::Surface {
			return terrain;
		}

		// `generateCarvers`. Each overworld biome has the same carvers, so the biome of each
		// start chunk is not searched.
		let mask = carver::carving_mask(&self.seeds, &GENERATION_CONTEXT, pos, false, |_| &carver::OVERWORLD_CARVERS);
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		// `applyCarvingMask`: each run of the mask from the top down. The grass flag stays set
		// for the rest of the run.
		mask.visit(|x, z, min, max| {
			let (block_x, block_z) = (min_x + x as i32, min_z + z as i32);
			let mut grass_above = false;
			for y in (min..=max).rev() {
				let Some(state) = chunk.block(x, y, z) else { continue };
				if state == BEDROCK {
					continue;
				}
				if matches!(block_name(state), Some("minecraft:grass_block" | "minecraft:mycelium")) {
					grass_above = true;
				}
				let Some(carved) = aquifer.compute_substance(&mut ctx, block_x, y, block_z, 0.0) else { continue };
				chunk.set_block(x, y, z, carved);
				heights.update(chunk, x, y, z, carved);
				if aquifer.should_schedule_fluid_update() && is_fluid(carved) {
					post_processing.push(PostProcessPos {
						x,
						y,
						z,
					});
				}
				if grass_above && chunk.block(x, y - 1, z) == Some(DIRT) {
					let top = self.surface.top_material(&mut ctx, &zoom, &heights, block_x, y - 1, block_z, is_fluid(carved));
					if let Some(top) = top {
						chunk.set_block(x, y - 1, z, top);
						heights.update(chunk, x, y - 1, z, top);
						if endstone::instance::block::is_fluid(top) {
							post_processing.push(PostProcessPos {
								x,
								y: y - 1,
								z,
							});
						}
					}
				}
			}
		});
		terrain.carving_mask = Some(mask);
		terrain
	}

	/// Generate a chunk up to and with one stage: the biomes, the noise fill, the surface, or the
	/// carvers. The stages have no structures (as the stage references of `StageDump.java`).
	pub fn generate_stage(&self, pos: ChunkPos, stage: Stage, chunk: &mut Chunk) {
		fill_biomes(chunk, &self.chunk_biomes(pos), self.dimension.min_y);
		self.build_terrain(pos, chunk, stage);
	}
}

/// The number of chunks in the biome cache of a generator. The biomes of one chunk take 24 KB.
pub const BIOME_CACHE_CHUNKS: usize = 256;

/// The noise biomes of the last chunks, and the order to remove them.
#[derive(Default)]
struct BiomeCache {
	chunks: HashMap<ChunkPos, Arc<[&'static str]>>,
	order: VecDeque<ChunkPos>,
}

/// Set the biomes of a chunk from its noise biomes (the format of
/// `OverworldBiomeSource::chunk_biomes`). The chunk must start at a multiple of 16 on Y.
fn fill_biomes(chunk: &mut Chunk, biomes: &[&'static str], min_y: i32) {
	let mut ids = HashMap::new();
	for (i, name) in biomes.iter().enumerate() {
		let i = i as i32;
		let (qx, qz, qy) = (i & 3, (i >> 2) & 3, i >> 4);
		let id = *ids.entry(*name).or_insert_with(|| biome_id(name));
		chunk.set_biome((qx * 4) as u8, min_y + qy * 4, (qz * 4) as u8, id);
	}
}

/// True if the block state has a fluid (`!getFluidState().isEmpty()`). The noise fill places only
/// the default block, water, and lava.
fn is_fluid(state: i32) -> bool {
	state == WATER || state == LAVA
}

/// `Aquifer.createDisabled(...).computeSubstance` with the global fluid picker of the overworld
/// noise settings, then the default block for `None`: the noise fill without aquifers.
pub fn substance(y: i32, density: f32) -> i32 {
	super::aquifer::disabled_substance(&FLUID_PICKER, 0, y, 0, density as f64).unwrap_or(DEFAULT_BLOCK)
}

impl StructureSource for OverworldGenerator {
	fn noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> &'static str {
		self.biomes.biome_at(quart_x, quart_y, quart_z)
	}

	fn noise_biomes_area(&self, min_quart_x: i32, quart_y: i32, min_quart_z: i32, size_x: i32, size_z: i32) -> Vec<&'static str> {
		self.biomes.biomes_area(min_quart_x, quart_y, min_quart_z, size_x, size_z)
	}

	fn possible_biomes(&self) -> &[&'static str] {
		self.biomes.possible_biomes()
	}

	fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
		self.iterate_noise_column(x, z, |_| false)
	}

	fn base_height(&self, x: i32, z: i32, kind: super::feature::HeightmapType) -> i32 {
		let rules = HeightmapRules::vanilla();
		let index = super::structure::heightmap_index(kind);
		let column = self.iterate_noise_column(x, z, |state| rules.flags(state)[index]);
		column.height(kind).unwrap_or(self.dimension.min_y)
	}

	fn sea_level(&self) -> i32 {
		SEA_LEVEL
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

impl TerrainSource for OverworldGenerator {
	/// The biomes, the noise fill with the beardifier of the structures, the surface, and the
	/// carvers.
	fn terrain(&self, pos: ChunkPos) -> Chunk {
		let mut chunk = Chunk::new(pos, &self.dimension);
		fill_biomes(&mut chunk, &self.chunk_biomes(pos), self.dimension.min_y);
		let starts = self.structures.starts_for_chunk(self, pos);
		let beardifier = Beardifier::for_chunk(&starts, pos.x, pos.z);
		self.build_terrain_with(pos, &mut chunk, Stage::Carvers, &beardifier);
		chunk
	}

	fn uncached_noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> i32 {
		biome_id(self.biomes.biome_at(quart_x, quart_y, quart_z))
	}

	fn structure_starts(&self, pos: ChunkPos) -> Vec<StructureStart> {
		self.structures.starts_for_chunk(self, pos)
	}

	fn structure_templates(&self) -> Option<&StructureTemplates> {
		self.structures.templates()
	}
}

impl ChunkGenerator for OverworldGenerator {
	fn locate_biome(&self, names: &[&str], origin: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		super::biome_search::locate(names, self.possible_biomes(), origin, self.level_min_y(), self.level_max_y() + 1, self.biomes.locate_sampler())
	}

	fn locate_structure(&self, names: &[&str], origin: [i32; 3], loader: Option<&dyn endstone::ChunkLoader>) -> anyhow::Result<Option<endstone::instance::generator::LocatedStructure>> {
		self.structures.locate(self, names, origin, loader)
	}

	/// The terrain (`TerrainSource::terrain`), then the features of the chunk and of its 8
	/// neighbors (`FeatureStage`). The postprocessing list is not kept yet.
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.features.generate(self, pos, chunk);
	}

	/// The Y above the highest block that is not air in the column after the carvers (the
	/// `WORLD_SURFACE_WG` heightmap), or the bottom of the dimension. This builds the whole
	/// chunk, because the aquifer of a block depends on the caching context of the chunk.
	/// The vanilla world spawn (`initial_spawn`), with yaw 0.
	fn spawn_point(&self) -> SpawnPoint {
		let (x, y, z) = self.initial_spawn();
		SpawnPoint {
			x,
			y,
			z,
			yaw: 0.0,
		}
	}

	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let pos = ChunkPos::of_block(x, z);
		let mut chunk = Chunk::new(pos, &self.dimension);
		self.build_terrain(pos, &mut chunk, Stage::Carvers);
		let (bx, bz) = (x.rem_euclid(16) as u8, z.rem_euclid(16) as u8);
		let (min_y, max_y) = (self.dimension.min_y, self.dimension.min_y + self.dimension.height);
		(min_y..max_y).rev().find(|&y| chunk.block(bx, y, bz).is_some_and(|b| b != AIR)).map_or(min_y, |y| y + 1)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::reference::{DimensionReport, HeightmapRules, Stage, StageReference};
	use endstone::instance::dimension::DimensionKey;

	/// The noise stage of `StageDump.java` for the seed 12345, at the center chunk of each
	/// overworld reference area (the format of `stages.txt`).
	const NOISE: &str = include_str!("testdata/noise_26.3_12345.txt");

	/// The noise fill with the aquifers matches the vanilla noise stage in each block.
	#[test]
	fn the_noise_fill_matches_vanilla() {
		let dimension = DimensionType::OVERWORLD;
		let reference = StageReference::parse(NOISE, &dimension).unwrap();
		let generator = OverworldGenerator::new(12345, dimension);
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		let rules = HeightmapRules::new(&Default::default());
		let positions: Vec<ChunkPos> = NOISE
			.lines()
			.filter_map(|l| l.strip_prefix("chunk "))
			.map(|l| {
				let w: Vec<&str> = l.split(' ').collect();
				ChunkPos::new(w[0].parse().unwrap(), w[1].parse().unwrap())
			})
			.collect();
		assert_eq!(positions.len(), 13);
		for pos in positions {
			let want = reference.chunk(pos, Stage::Noise).unwrap().unwrap();
			let mut chunk = Chunk::new(pos, &dimension);
			generator.fill_noise(pos, &mut chunk);
			report.compare_stage(Stage::Noise, &want, &chunk, &rules);
		}
		let row = |name: &str| report.stages.iter().find(|s| s.name == name).unwrap().clone();
		for name in [
			"noise stage: solid blocks of the candidate",
			"noise stage: below the lava level",
			"noise stage: aquifer blocks",
			"noise stage: block states",
		] {
			let row = row(name);
			assert!(row.is_exact(), "{name}: {} of {}, {:?}", row.matched, row.total, row.examples);
		}
		assert!(row("noise stage: aquifer blocks").total > 0);
	}

	/// The surface stage of `StageDump.java` for the seed 12345, at the same chunks as `NOISE`.
	const SURFACE: &str = include_str!("testdata/surface_26.3_12345.txt");

	/// The noise fill and the surface match the vanilla surface stage in each block and in each
	/// heightmap. These chunks have the bedrock, the deepslate, iron veins, sulfur caves, the
	/// badlands bands, snow, powder snow, and icebergs.
	#[test]
	fn the_surface_matches_vanilla() {
		let dimension = DimensionType::OVERWORLD;
		let reference = StageReference::parse(SURFACE, &dimension).unwrap();
		let generator = OverworldGenerator::new(12345, dimension);
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		let rules = HeightmapRules::new(&Default::default());
		let mut chunks = 0;
		for line in SURFACE.lines().filter_map(|l| l.strip_prefix("chunk ")) {
			let w: Vec<&str> = line.split(' ').collect();
			let pos = ChunkPos::new(w[0].parse().unwrap(), w[1].parse().unwrap());
			let want = reference.chunk(pos, Stage::Surface).unwrap().unwrap();
			let mut chunk = Chunk::new(pos, &dimension);
			generator.build_terrain(pos, &mut chunk, Stage::Surface);
			report.compare_stage(Stage::Surface, &want, &chunk, &rules);
			chunks += 1;
		}
		assert_eq!(chunks, 13);
		assert!(!report.stages.is_empty());
		for row in &report.stages {
			assert!(row.is_exact(), "{}: {} of {}, {:?}", row.name, row.matched, row.total, row.examples);
		}
	}

	/// The carvers stage of `StageDump.java` for the seed 12345, at the same chunks as `NOISE`.
	const CARVERS: &str = include_str!("testdata/carvers_26.3_12345.txt");

	/// The noise fill, the surface, and the carvers match the vanilla carvers stage in each block
	/// and in each heightmap. The carvers change 11 of these 13 chunks.
	#[test]
	fn the_carvers_match_vanilla() {
		let dimension = DimensionType::OVERWORLD;
		let reference = StageReference::parse(CARVERS, &dimension).unwrap();
		let generator = OverworldGenerator::new(12345, dimension);
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		let rules = HeightmapRules::new(&Default::default());
		let mut chunks = 0;
		let mut carved = 0;
		for line in CARVERS.lines().filter_map(|l| l.strip_prefix("chunk ")) {
			let w: Vec<&str> = line.split(' ').collect();
			let pos = ChunkPos::new(w[0].parse().unwrap(), w[1].parse().unwrap());
			let want = reference.chunk(pos, Stage::Carvers).unwrap().unwrap();
			let mut chunk = Chunk::new(pos, &dimension);
			let terrain = generator.build_terrain(pos, &mut chunk, Stage::Carvers);
			carved += terrain.carving_mask.unwrap().count();
			report.compare_stage(Stage::Carvers, &want, &chunk, &rules);
			chunks += 1;
		}
		assert_eq!(chunks, 13);
		assert!(carved > 0);
		assert!(!report.stages.is_empty());
		for row in &report.stages {
			assert!(row.is_exact(), "{}: {} of {}, {:?}", row.name, row.matched, row.total, row.examples);
		}
	}

	/// The world spawn of the three reference worlds (from their `level.dat`). For the seed 12345,
	/// vanilla spawns on the leaves of a dark oak at Y 145, a feature that Endstone does not
	/// have yet, so only the column is the same.
	#[test]
	fn the_spawn_matches_vanilla() {
		let dimension = DimensionType::OVERWORLD;
		let endstone = OverworldGenerator::new(1808671882, dimension);
		assert_eq!(endstone.spawn_origin(), (4, -7));
		assert_eq!(endstone.initial_spawn(), (0, 69, -16));
		let other = OverworldGenerator::new(-8712331004995642117, dimension);
		assert_eq!(other.spawn_origin(), (0, 0));
		assert_eq!(other.initial_spawn(), (0, 63, 0));
		let generator = OverworldGenerator::new(12345, dimension);
		assert_eq!(generator.spawn_origin(), (103, -28));
		let (x, _, z) = generator.initial_spawn();
		assert_eq!((x, z), (96, -32));
	}

	#[test]
	fn the_fluid_picker_matches_vanilla() {
		assert_eq!(substance(100, 0.1), STONE);
		assert_eq!(substance(100, 0.0), AIR);
		assert_eq!(substance(63, -1.0), AIR);
		assert_eq!(substance(62, -1.0), WATER);
		assert_eq!(substance(-54, 0.0), WATER);
		assert_eq!(substance(-55, 0.0), LAVA);
		assert_eq!(substance(-55, 1.0), STONE);
	}
}
