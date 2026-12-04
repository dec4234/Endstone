//! The vanilla 26.3 overworld generator (milestone 16.2): the noise settings
//! `minecraft:overworld` and the biome source preset `minecraft:overworld`.
//!
//! Status:
//!
//! - The biomes are the vanilla biomes (`OverworldBiomeSource`, milestone O3 of `OVERWORLD.md`).
//! - The terrain is the noise fill of `NoiseBasedChunkGenerator.doFill` (milestone O4): the
//!   volume path of `final_density` over the chunk, in one caching context, as one `NoiseChunk`
//!   does. A block with a density above 0 is stone. The other blocks get the global fluid picker:
//!   lava below Y -54, water below the sea level (Y 63), and air above. The aquifers come in O5,
//!   the surface rules in O6, and the carvers in O7.
//! - `vanilla_generator` does not use this generator yet (O8).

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

/// The vanilla overworld as a `ChunkGenerator`: the vanilla biomes and the noise fill.
pub struct OverworldGenerator {
	biomes: OverworldBiomeSource,
	final_density: Arc<Sampler>,
	dimension: DimensionType,
}

impl OverworldGenerator {
	/// A generator for the overworld of the world with this seed. `dimension` is the overworld
	/// dimension type (or another type with sections from a multiple of 16).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		let mut noise = OverworldNoise::new(seed, OverworldPreset::Default);
		let final_density = noise.sampler(&noise.router.final_density.clone());
		Self {
			biomes: OverworldBiomeSource::new(&mut noise),
			final_density,
			dimension,
		}
	}

	pub fn biomes(&self) -> &OverworldBiomeSource {
		&self.biomes
	}

	/// The noise Y range in the dimension (`NoiseSettings.clampToHeightAccessor`), or `None` if
	/// they do not overlap.
	fn noise_range(&self) -> Option<(i32, i32)> {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(max_y > min_y).then_some((min_y, max_y - min_y))
	}

	/// The `final_density` of each block of a chunk in the noise range (`NoiseBasedChunkGenerator
	/// .chunkVolume`), with the volume path in a new caching context. The index of a block is
	/// `volume.index(x, y, z)`.
	pub fn chunk_densities(&self, pos: ChunkPos) -> Option<(DensityVolume, Vec<f32>)> {
		let (min_y, height) = self.noise_range()?;
		let volume = DensityVolume::new(16, height, 16, pos.x * 16, min_y, pos.z * 16);
		let mut densities = vec![0.0f32; volume.size()];
		self.final_density.sample_volume(&mut SamplerContext::cached(), &mut densities, &volume);
		Some((volume, densities))
	}

	/// `NoiseBasedChunkGenerator.doFill` with the disabled aquifer (`Aquifer.createDisabled`): set
	/// the block of each density in the chunk. Air is not set.
	pub fn fill_noise(&self, pos: ChunkPos, chunk: &mut Chunk) {
		let Some((volume, densities)) = self.chunk_densities(pos) else { return };
		for z in 0..volume.size_z {
			for x in 0..volume.size_x {
				for y in (0..volume.size_y).rev() {
					let block_y = volume.block_y(y);
					let state = substance(block_y, densities[volume.index(x, y, z)]);
					if state != AIR {
						chunk.set_block(x as u8, block_y, z as u8, state);
					}
				}
			}
		}
	}
}

/// `Aquifer.createDisabled(...).computeSubstance` with the global fluid picker of the overworld
/// noise settings, then the default block for `null`.
pub fn substance(y: i32, density: f32) -> i32 {
	if (density as f64) > 0.0 {
		STONE
	} else if y < LAVA_LEVEL {
		LAVA
	} else if y < SEA_LEVEL {
		WATER
	} else {
		AIR
	}
}

impl ChunkGenerator for OverworldGenerator {
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.biomes.fill_chunk(pos, chunk, self.dimension.min_y, self.dimension.height);
		self.fill_noise(pos, chunk);
	}

	/// The Y above the highest block that is not air in the noise fill of the column (the
	/// `WORLD_SURFACE_WG` heightmap), or the bottom of the noise range.
	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let Some((volume, densities)) = self.chunk_densities(ChunkPos::of_block(x, z)) else {
			return self.dimension.min_y;
		};
		let (bx, bz) = (x.rem_euclid(16), z.rem_euclid(16));
		(0..volume.size_y)
			.rev()
			.map(|y| volume.block_y(y))
			.find(|&y| substance(y, densities[volume.index(bx, y - volume.min_y, bz)]) != AIR)
			.map_or(volume.min_y, |y| y + 1)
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

	/// Without aquifers (O5), only the blocks that go to the aquifer can differ: each block that
	/// the candidate fills must be the same, and each block below the lava level too.
	#[test]
	fn the_noise_fill_matches_vanilla_outside_the_aquifers() {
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
		for name in ["noise stage: solid blocks of the candidate", "noise stage: below the lava level"] {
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
