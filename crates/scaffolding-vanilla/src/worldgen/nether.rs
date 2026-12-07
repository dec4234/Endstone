//! The vanilla Nether biome source and terrain stages: the noise fill, the surface
//! (`minecraft:nether` material rule), and the `nether_cave` carver.
//!
//! The Nether has no aquifers. The noise fill and the carving mask use the disabled aquifer with
//! the global fluid picker: lava below Y 32 and air above it. The disabled aquifer schedules no
//! fluid updates, so only the lava of the surface rule is marked for postprocessing.
//!
//! The structure starts come from the shared `StructureState` with the Nether biomes and the
//! structure-free noise columns (`StructureSource`). The fossils change the noise fill through
//! the beardifier. The `FeatureStage` places the pieces of the structures and the placed features
//! of the five biomes (`feature::nether`) in the decoration steps, and then applies the
//! generation postprocessing.

use super::aquifer::{FluidPicker, disabled_substance};
use super::carver::{self, GenerationContext};
use super::feature::nether::nether_feature_steps;
use super::feature::{FeatureStage, TerrainChunk, TerrainSource};
use super::nether_biomes::NetherBiomeSource;
use super::noise::DensityVolume;
use super::overworld::{PostProcessPos, Terrain};
use super::reference::Stage;
use super::router::{NoiseRouter, nether_compiler};
use super::sampler::{Sampler, SamplerContext};
use super::seed::{GenerationSeeds, obfuscate_seed};
use super::structure::beardifier::Beardifier;
use super::structure::template::StructureTemplates;
use super::structure::{BoundingBox, NoiseColumn, StructureSource, StructureStart, StructureState, StructureTry};
use super::surface::{BiomeZoom, MaterialSystem, SurfaceSettings};
use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, DIRT, LAVA, NETHERRACK};
use scaffolding_core::instance::SpawnPoint;
use scaffolding_core::instance::block::{block_name, is_air, is_fluid};
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{ChunkGenerator, biome_id};
use scaffolding_core::{Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const NOISE_MIN_Y: i32 = 0;
pub const NOISE_HEIGHT: i32 = 128;
pub const SEA_LEVEL: i32 = 32;
pub(super) const LEGACY_RANDOM_SOURCE: bool = true;
pub(super) const DEFAULT_BLOCK: i32 = NETHERRACK;
pub(super) const FLUID_PICKER: FluidPicker = FluidPicker::new(SEA_LEVEL, LAVA);

pub struct NetherGenerator {
	biomes: NetherBiomeSource,
	final_density: Arc<Sampler>,
	surface: MaterialSystem,
	seeds: GenerationSeeds,
	zoom_seed: i64,
	dimension: DimensionType,
	/// The structure sets of the Nether and the starts of the last chunks.
	structures: StructureState,
	features: FeatureStage,
}

impl NetherGenerator {
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		let router = NoiseRouter::nether();
		let mut compiler = nether_compiler(seed);
		let context = generation_context(&dimension);
		let biomes = NetherBiomeSource::new(&mut compiler, &router);
		let structures = StructureState::new(seed, biomes.possible_biomes(), StructureTemplates::vanilla());
		Self {
			biomes,
			final_density: compiler.sampler(&router.final_density),
			surface: MaterialSystem::nether(SurfaceSettings::nether(context.min_y, context.height), &mut compiler, &router),
			seeds: compiler.seeds(),
			zoom_seed: obfuscate_seed(seed),
			dimension,
			structures,
			features: FeatureStage::new(seed, dimension, context, nether_feature_steps()),
		}
	}

	/// Use other structure templates for the fossils, the bastions, and the ruined portals. The
	/// generator uses the built-in vanilla templates (`StructureTemplates::vanilla`) by default.
	pub fn set_structure_templates(&mut self, templates: Option<Arc<StructureTemplates>>) {
		self.structures = StructureState::new(self.structures.seed(), self.biomes.possible_biomes(), templates);
	}

	/// The structure state of the Nether (`ChunkGeneratorStructureState`).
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

	/// The structure references of a chunk (`createReferences`).
	pub fn structure_references(&self, pos: ChunkPos) -> BTreeMap<&'static str, Vec<ChunkPos>> {
		self.structures.references(self, pos)
	}

	/// The feature stage, for example to set its cache capacity.
	pub fn features_mut(&mut self) -> &mut FeatureStage {
		&mut self.features
	}

	/// Decorate one chunk with its structures and features if it is not decorated yet, with no
	/// request to finish it (`FeatureStage::decorate_chunk`). This sets the decoration order of
	/// an area before `generate` finishes its chunks.
	pub fn decorate_chunk(&self, pos: ChunkPos) {
		self.features.decorate_chunk(self, pos);
	}

	/// The beardifier of the structure starts that reference a chunk (the fossils).
	pub fn beardifier(&self, pos: ChunkPos) -> Beardifier {
		Beardifier::for_chunk(&self.structures.starts_for_chunk(self, pos), pos.x, pos.z)
	}

	/// The chunk after the carvers, with the structure terrain adjustment of the fossils.
	pub fn terrain_chunk(&self, pos: ChunkPos, chunk: &mut Chunk) -> Terrain {
		self.fill_biomes(pos, chunk);
		self.build_terrain(pos, chunk, Stage::Carvers, &self.beardifier(pos))
	}

	/// The `WorldGenerationContext` of the Nether noise settings in this dimension: the vertical
	/// anchors of the surface rule and the carvers resolve in it.
	pub fn generation_context(&self) -> GenerationContext {
		generation_context(&self.dimension)
	}

	pub fn biomes(&self) -> &NetherBiomeSource {
		&self.biomes
	}

	pub fn fill_biomes(&self, pos: ChunkPos, chunk: &mut Chunk) {
		super::fill_biomes(chunk, &self.biomes.chunk_biomes(pos, self.dimension.height), self.dimension.min_y);
	}

	/// Block-level biome lookup for a chunk using its neighbors' quart biomes.
	pub fn biome_zoom(&self, pos: ChunkPos) -> BiomeZoom {
		BiomeZoom::new(self.zoom_seed, pos, self.dimension.min_y, self.dimension.height, |p| {
			self.biomes.chunk_biomes(p, self.dimension.height).into()
		})
	}

	fn noise_range(&self) -> (i32, i32) {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(min_y, (max_y - min_y).max(0))
	}

	fn densities(&self, ctx: &mut SamplerContext, volume: &DensityVolume) -> Vec<f32> {
		let mut densities = vec![0.0; volume.size()];
		self.final_density.sample_volume(ctx, &mut densities, volume);
		densities
	}

	/// The structure-free noise column from `NoiseBasedChunkGenerator.getBaseColumn`.
	pub fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
		let (min_y, height) = self.noise_range();
		let states = if height == 0 {
			Vec::new()
		} else {
			let volume = DensityVolume::new(1, height, 1, x, min_y, z);
			self.densities(&mut SamplerContext::cached(), &volume)
				.into_iter()
				.enumerate()
				.map(|(y, density)| substance(x, min_y + y as i32, z, density))
				.collect()
		};
		NoiseColumn {
			min_y,
			states,
		}
	}

	/// Fill the noise range using the supplied structure terrain adjustment.
	pub fn fill_noise(&self, pos: ChunkPos, chunk: &mut Chunk, beardifier: &Beardifier) {
		self.build_terrain(pos, chunk, Stage::Noise, beardifier);
	}

	/// `NoiseBasedChunkGenerator.buildTerrain` up to and with `last`: the noise fill with the
	/// structure terrain adjustment, the surface, and the carvers. `Stage::Biomes` does nothing
	/// here. As in vanilla, one caching context (the `NoiseChunk`) holds the three stages.
	pub fn build_terrain(&self, pos: ChunkPos, chunk: &mut Chunk, last: Stage, beardifier: &Beardifier) -> Terrain {
		let mut terrain = Terrain::default();
		let (min_y, height) = self.noise_range();
		if last == Stage::Biomes || height == 0 {
			return terrain;
		}
		let mut ctx = SamplerContext::cached();
		let volume = DensityVolume::new(16, height, 16, pos.x * 16, min_y, pos.z * 16);
		let densities = self.densities(&mut ctx, &volume);
		let chunk_box = BoundingBox::new(volume.min_x, min_y, volume.min_z, volume.block_x(15), min_y + height - 1, volume.block_z(15));
		let adapted = !beardifier.is_empty_in(&chunk_box);
		for z in 0..16 {
			let block_z = volume.block_z(z);
			for x in 0..16 {
				let block_x = volume.block_x(x);
				for y in (0..height).rev() {
					let block_y = volume.block_y(y);
					let mut density = densities[volume.index(x, y, z)];
					if adapted {
						density += beardifier.value(block_x, block_y, block_z);
					}
					let state = substance(block_x, block_y, block_z, density);
					if state != AIR {
						chunk.set_block(x as u8, block_y, z as u8, state);
					}
				}
			}
		}
		if last == Stage::Noise {
			return terrain;
		}

		let zoom = self.biome_zoom(pos);
		let mut fluids = Vec::new();
		let mut heights = self.surface.build_surface(chunk, &mut ctx, &volume, &zoom, &mut fluids);
		terrain.post_processing.extend(fluids.into_iter().map(|(x, y, z)| PostProcessPos {
			x,
			y,
			z,
		}));
		if last == Stage::Surface {
			return terrain;
		}

		// `generateCarvers`. Each Nether biome has only `nether_cave`, so the biome of each start
		// chunk is not searched.
		let context = self.generation_context();
		let mask = carver::carving_mask(&self.seeds, &context, pos, false, |_| &carver::NETHER_CARVERS);
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		// `applyCarvingMask`: each run of the mask from the top down. The `uncarvable` tag has
		// only bedrock. The disabled aquifer gives lava below Y 32 and air above it, and it
		// schedules no fluid updates. The grass flag stays set for the rest of the run.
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
				let Some(carved) = disabled_substance(&FLUID_PICKER, block_x, y, block_z, 0.0) else { continue };
				chunk.set_block(x, y, z, carved);
				heights.update(chunk, x, y, z, carved);
				if grass_above && chunk.block(x, y - 1, z) == Some(DIRT) {
					let top = self.surface.top_material(&mut ctx, &zoom, &heights, block_x, y - 1, block_z, is_fluid(carved));
					if let Some(top) = top {
						chunk.set_block(x, y - 1, z, top);
						heights.update(chunk, x, y - 1, z, top);
						if is_fluid(top) {
							terrain.post_processing.push(PostProcessPos {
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
	pub fn generate_stage(&self, pos: ChunkPos, stage: Stage, chunk: &mut Chunk) -> Terrain {
		self.fill_biomes(pos, chunk);
		self.build_terrain(pos, chunk, stage, &Beardifier::default())
	}
}

/// `new WorldGenerationContext(generator, heightAccessor)`: the Nether noise range clamped to the
/// dimension.
fn generation_context(dimension: &DimensionType) -> GenerationContext {
	GenerationContext {
		min_y: NOISE_MIN_Y.max(dimension.min_y),
		height: NOISE_HEIGHT.min(dimension.height),
	}
}

fn substance(x: i32, y: i32, z: i32, density: f32) -> i32 {
	disabled_substance(&FLUID_PICKER, x, y, z, density as f64).unwrap_or(DEFAULT_BLOCK)
}

impl StructureSource for NetherGenerator {
	fn noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> &'static str {
		self.biomes.biome_at(quart_x, quart_y, quart_z)
	}

	fn possible_biomes(&self) -> &[&'static str] {
		self.biomes.possible_biomes()
	}

	fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
		NetherGenerator::base_column(self, x, z)
	}

	fn sea_level(&self) -> i32 {
		SEA_LEVEL
	}

	fn generation_context(&self) -> GenerationContext {
		generation_context(&self.dimension)
	}

	fn level_min_y(&self) -> i32 {
		self.dimension.min_y
	}

	fn level_height(&self) -> i32 {
		self.dimension.height
	}
}

impl TerrainSource for NetherGenerator {
	/// The biomes, the noise fill with the beardifier of the fossils, the surface, and the
	/// carvers.
	fn terrain(&self, pos: ChunkPos) -> TerrainChunk {
		let mut chunk = Chunk::new(pos, &self.dimension);
		let terrain = self.terrain_chunk(pos, &mut chunk);
		TerrainChunk {
			chunk,
			post_processing: terrain.post_processing,
		}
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

/// The lowest Y above the lava sea where a player can stand in a column of a generated chunk: a
/// solid block below and two air blocks.
fn standing_y(chunk: &Chunk, x: u8, z: u8) -> Option<i32> {
	let free = |y: i32| chunk.block(x, y, z).is_some_and(is_air);
	let solid = |y: i32| chunk.block(x, y, z).is_some_and(|b| !is_air(b) && !is_fluid(b));
	(SEA_LEVEL..NOISE_MIN_Y + NOISE_HEIGHT).find(|&y| solid(y - 1) && free(y) && free(y + 1))
}

/// The chunks that `spawn_point` searches around chunk 0, 0, in a spiral.
const SPAWN_SEARCH_CHUNKS: i32 = 4;

impl ChunkGenerator for NetherGenerator {
	fn locate_biome(&self, names: &[&str], origin: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		let (min_y, max_y) = (self.dimension.min_y, self.dimension.min_y + self.dimension.height);
		super::biome_search::locate(names, self.biomes.possible_biomes(), origin, min_y, max_y, self.biomes.locate_sampler())
	}

	fn locate_structure(
		&self,
		names: &[&str],
		origin: [i32; 3],
		loader: Option<&dyn scaffolding_core::ChunkLoader>,
	) -> anyhow::Result<Option<scaffolding_core::instance::generator::LocatedStructure>> {
		self.structures.locate(self, names, origin, loader)
	}

	/// The terrain (`TerrainSource::terrain`), then the structures and the features of the chunk
	/// and of its 8 neighbors (`FeatureStage`), then the postprocessing of the chunk.
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.features.generate(self, pos, chunk);
	}

	/// The lowest Y above the lava sea where a player can stand, or the top of the bedrock roof
	/// if the column has no such space. This builds the terrain of the whole chunk, with no
	/// structures.
	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let pos = ChunkPos::of_block(x, z);
		let mut chunk = Chunk::new(pos, &self.dimension);
		self.terrain_chunk(pos, &mut chunk);
		standing_y(&chunk, x.rem_euclid(16) as u8, z.rem_euclid(16) as u8).unwrap_or_else(|| (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height))
	}

	/// Vanilla has no Nether spawn point. This is the first place to stand in the chunks near 0, 0,
	/// so that a player who enters the Nether here is not in the netherrack or the lava.
	fn spawn_point(&self) -> SpawnPoint {
		for (dx, dz) in super::spawn::horizontal_spiral(SPAWN_SEARCH_CHUNKS) {
			let pos = ChunkPos::new(dx, dz);
			let mut chunk = Chunk::new(pos, &self.dimension);
			self.terrain_chunk(pos, &mut chunk);
			let columns = (0..16u8).flat_map(|z| (0..16u8).map(move |x| (x, z)));
			if let Some((x, y, z)) = columns.filter_map(|(x, z)| standing_y(&chunk, x, z).map(|y| (x, y, z))).next() {
				return SpawnPoint {
					x: pos.x * 16 + x as i32,
					y,
					z: pos.z * 16 + z as i32,
					yaw: 0.0,
				};
			}
		}
		SpawnPoint {
			x: 0,
			y: self.surface_y(0, 0),
			z: 0,
			yaw: 0.0,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::reference::{DimensionReport, HeightmapRules, StageReference};

	/// The surface and carvers stages of `StageDump.java` for the seed 12345 at six Nether chunks.
	const STAGES: &str = include_str!("testdata/nether_stages_26.3_12345.txt");

	/// The noise fill, the surface, and the carvers match vanilla in each block and heightmap.
	/// The chunks have the five biomes, bedrock, lava pockets, and tunnels that cross chunk edges.
	#[test]
	fn the_surface_and_carvers_match_vanilla() {
		let dimension = DimensionType::THE_NETHER;
		let reference = StageReference::parse(STAGES, &dimension).unwrap();
		let generator = NetherGenerator::new(12345, dimension);
		let rules = HeightmapRules::new(&Default::default());
		let mut report = DimensionReport::new(dimension.name);
		let (mut chunks, mut carved) = (0, 0);
		for line in STAGES.lines().filter_map(|l| l.strip_prefix("chunk ")).filter(|l| l.ends_with(" carvers")) {
			let w: Vec<&str> = line.split(' ').collect();
			let pos = ChunkPos::new(w[0].parse().unwrap(), w[1].parse().unwrap());
			for stage in [Stage::Surface, Stage::Carvers] {
				let want = reference.chunk(pos, stage).unwrap().unwrap();
				let mut chunk = Chunk::new(pos, &dimension);
				let terrain = generator.generate_stage(pos, stage, &mut chunk);
				report.compare_stage(stage, &want, &chunk, &rules);
				if let Some(mask) = terrain.carving_mask {
					carved += mask.count();
				}
			}
			chunks += 1;
		}
		assert_eq!(chunks, 6);
		assert!(carved > 0);
		assert!(!report.stages.is_empty());
		for row in &report.stages {
			assert!(row.is_exact(), "{}: {} of {}, {:?}", row.name, row.matched, row.total, row.examples);
		}
	}

	/// The carvers stage marks no fluid for postprocessing: the disabled aquifer schedules no
	/// fluid updates, and only the lava of the surface rule is marked.
	#[test]
	fn only_surface_lava_is_marked_for_postprocessing() {
		let dimension = DimensionType::THE_NETHER;
		let generator = NetherGenerator::new(12345, dimension);
		let pos = ChunkPos::new(-23, 5);
		let surface = generator.build_terrain(pos, &mut Chunk::new(pos, &dimension), Stage::Surface, &Beardifier::default());
		let carvers = generator.build_terrain(pos, &mut Chunk::new(pos, &dimension), Stage::Carvers, &Beardifier::default());
		assert_eq!(surface.post_processing.len(), carvers.post_processing.len());
		assert!(carvers.carving_mask.is_some_and(|mask| mask.min_y() == 1 && mask.max_y() == 120));
	}

	/// The spawn point has a solid block below and two air blocks for the player, above the
	/// lava sea and below the bedrock roof.
	#[test]
	fn the_spawn_point_is_a_place_to_stand() {
		let dimension = DimensionType::THE_NETHER;
		let generator = NetherGenerator::new(12345, dimension);
		let spawn = generator.spawn_point();
		let pos = ChunkPos::of_block(spawn.x, spawn.z);
		let mut chunk = Chunk::new(pos, &dimension);
		generator.generate(pos, &mut chunk);
		let (x, z) = (spawn.x.rem_euclid(16) as u8, spawn.z.rem_euclid(16) as u8);
		assert!((SEA_LEVEL..NOISE_HEIGHT).contains(&spawn.y), "{spawn:?}");
		assert!(chunk.block(x, spawn.y - 1, z).is_some_and(|b| !is_air(b) && !is_fluid(b)), "{spawn:?}");
		assert!(chunk.block(x, spawn.y, z).is_some_and(is_air) && chunk.block(x, spawn.y + 1, z).is_some_and(is_air), "{spawn:?}");
		assert_eq!(generator.surface_y(spawn.x, spawn.z), spawn.y);
	}

	/// `/locate biome` finds each Nether biome, and the biome at the result is the one it names.
	/// It finds no overworld biome.
	#[test]
	fn locate_biome_finds_the_nether_biomes() {
		let generator = NetherGenerator::new(12345, DimensionType::THE_NETHER);
		for &name in generator.biomes().possible_biomes() {
			let (found, [x, y, z]) = generator.locate_biome(&[name], [0, 64, 0]).unwrap_or_else(|| panic!("{name} not found"));
			assert_eq!(found, name);
			assert_eq!(generator.biomes().biome_at(x >> 2, y >> 2, z >> 2), name);
		}
		assert_eq!(generator.locate_biome(&["minecraft:plains"], [0, 64, 0]), None);
	}

	/// `/locate structure` finds the fortress of the vanilla structure dump at chunk 6, -32 of the
	/// seed 12345, and each Nether structure has a start in the chunk of its result. It finds no
	/// overworld structure.
	#[test]
	fn locate_structure_finds_the_nether_structures() {
		let generator = NetherGenerator::new(12345, DimensionType::THE_NETHER);
		let fortress = generator.locate_structure(&["minecraft:fortress"], [100, 64, -500], None).unwrap().unwrap();
		assert_eq!(ChunkPos::of_block(fortress.position[0], fortress.position[2]), ChunkPos::new(6, -32));
		for name in ["minecraft:fortress", "minecraft:bastion_remnant", "minecraft:ruined_portal_nether", "minecraft:nether_fossil"] {
			let hit = generator.locate_structure(&[name], [0, 64, 0], None).unwrap().unwrap_or_else(|| panic!("{name} not found"));
			assert_eq!(hit.name, name);
			let starts = generator.structure_starts(ChunkPos::of_block(hit.position[0], hit.position[2]));
			assert!(starts.iter().any(|s| s.structure.name == name), "{name} at {:?}", hit.position);
		}
		assert!(generator.locate_structure(&["minecraft:village_plains"], [0, 64, 0], None).unwrap().is_none());
	}
}
