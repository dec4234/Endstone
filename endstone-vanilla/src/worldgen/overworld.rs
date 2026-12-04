//! The vanilla 26.3 overworld generator (milestone 16.2): the noise settings
//! `minecraft:overworld` and the biome source preset `minecraft:overworld`.
//!
//! Status:
//!
//! - The biomes are the vanilla biomes (`OverworldBiomeSource`, milestone O3 of `OVERWORLD.md`).
//! - The terrain is the noise fill of `NoiseBasedChunkGenerator.doFill` (milestones O4 and O5):
//!   the volume path of `final_density` over the chunk, in one caching context, as one
//!   `NoiseChunk` does, and the vanilla aquifers (`aquifer::NoiseBasedAquifer`) for each block.
//!   The surface rules come in O6, and the carvers in O7.
//! - `vanilla_generator` does not use this generator yet (O8).

use super::aquifer::{AquiferSamplers, FluidPicker, NoiseBasedAquifer};
use super::noise::DensityVolume;
use super::overworld_biomes::OverworldBiomeSource;
use super::router::{OverworldNoise, OverworldPreset};
use super::sampler::{Sampler, SamplerContext};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::ChunkGenerator;
use endstone::{Chunk, ChunkPos};
use sandstone::protocol::game::world::block_states::{AIR, LAVA, STONE, WATER};
use std::sync::Arc;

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

/// The vanilla overworld as a `ChunkGenerator`: the vanilla biomes and the noise fill with the
/// aquifers.
pub struct OverworldGenerator {
	biomes: OverworldBiomeSource,
	final_density: Arc<Sampler>,
	aquifer: AquiferSamplers,
	dimension: DimensionType,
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

impl OverworldGenerator {
	/// A generator for the overworld of the world with this seed. `dimension` is the overworld
	/// dimension type (or another type with sections from a multiple of 16).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		let mut noise = OverworldNoise::new(seed, OverworldPreset::Default);
		let final_density = noise.sampler(&noise.router.final_density.clone());
		let aquifer = AquiferSamplers::new(&mut noise);
		Self {
			biomes: OverworldBiomeSource::new(&mut noise),
			final_density,
			aquifer,
			dimension,
		}
	}

	pub fn biomes(&self) -> &OverworldBiomeSource {
		&self.biomes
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
	/// As in vanilla, one caching context (the `NoiseChunk`) holds the whole fill: the aquifer is
	/// made first (it samples the surface level volume), then the fill samples the
	/// `final_density` volume, then the aquifer samples its functions for each block.
	///
	/// The result is the list of the fluids that vanilla marks for postprocessing. Endstone does
	/// not run these fluid updates yet.
	pub fn fill_noise(&self, pos: ChunkPos, chunk: &mut Chunk) -> Vec<PostProcessPos> {
		let mut post_processing = Vec::new();
		let Some(volume) = self.chunk_volume(pos) else { return post_processing };
		let mut ctx = SamplerContext::cached();
		let mut aquifer = NoiseBasedAquifer::new(&self.aquifer, FLUID_PICKER, &mut ctx, &volume);
		let mut densities = vec![0.0f32; volume.size()];
		self.final_density.sample_volume(&mut ctx, &mut densities, &volume);
		for z in 0..volume.size_z {
			let block_z = volume.block_z(z);
			for x in 0..volume.size_x {
				let block_x = volume.block_x(x);
				for y in (0..volume.size_y).rev() {
					let block_y = volume.block_y(y);
					let density = densities[volume.index(x, y, z)];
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
		post_processing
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

impl ChunkGenerator for OverworldGenerator {
	/// The biomes and the noise fill. The postprocessing list of the fill is not kept yet.
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.biomes.fill_chunk(pos, chunk, self.dimension.min_y, self.dimension.height);
		self.fill_noise(pos, chunk);
	}

	/// The Y above the highest block that is not air in the noise fill of the column (the
	/// `WORLD_SURFACE_WG` heightmap), or the bottom of the dimension. This fills the whole chunk,
	/// because the aquifer of a block depends on the caching context of the chunk.
	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let pos = ChunkPos::of_block(x, z);
		let mut chunk = Chunk::new(pos, &self.dimension);
		self.fill_noise(pos, &mut chunk);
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
