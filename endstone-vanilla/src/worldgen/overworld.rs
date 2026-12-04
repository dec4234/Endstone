//! The vanilla 26.3 overworld generator (milestone 16.2): the noise settings
//! `minecraft:overworld` and the biome source preset `minecraft:overworld`.
//!
//! Status: the biomes are the vanilla biomes (`OverworldBiomeSource`, milestone O3 of
//! `OVERWORLD.md`). The terrain is still the flat layers of `flat_vanilla_generator` (the noise
//! fill comes in O4). `vanilla_generator` does not use this generator yet (O8).

use super::overworld_biomes::OverworldBiomeSource;
use crate::flat_vanilla_generator;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{ChunkGenerator, FlatGenerator};
use endstone::{Chunk, ChunkPos};

/// The vanilla overworld as a `ChunkGenerator`: the vanilla biomes on flat layers.
pub struct OverworldGenerator {
	biomes: OverworldBiomeSource,
	terrain: FlatGenerator,
	dimension: DimensionType,
}

impl OverworldGenerator {
	/// A generator for the overworld of the world with this seed. `dimension` is the overworld
	/// dimension type (or another type with sections from a multiple of 16).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		Self {
			biomes: OverworldBiomeSource::for_seed(seed),
			terrain: flat_vanilla_generator(&DimensionType::OVERWORLD),
			dimension,
		}
	}

	pub fn biomes(&self) -> &OverworldBiomeSource {
		&self.biomes
	}
}

impl ChunkGenerator for OverworldGenerator {
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		self.terrain.generate(pos, chunk);
		self.biomes.fill_chunk(pos, chunk, self.dimension.min_y, self.dimension.height);
	}

	fn surface_y(&self, x: i32, z: i32) -> i32 {
		self.terrain.surface_y(x, z)
	}
}
