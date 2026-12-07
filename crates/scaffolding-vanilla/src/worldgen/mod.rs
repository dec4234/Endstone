//! Vanilla world generation (milestone 16). This part has the base that each stage needs:
//!
//! - `random`: the vanilla random sources, ported so that each value and each call order matches.
//! - `seed`: the seed text, the hashed biome seed, and the seed of each generation stage.
//! - `reference`: compare chunks from a generator with chunks that a vanilla server made.
//! - `noise`: the vanilla noise samplers (simplex, Perlin, `NormalNoise`, smeared Perlin, and the
//!   legacy blended noise), and the noise and shift density functions.
//! - `noises`: the vanilla `worldgen/noise` entries (`NoiseData`).
//! - `spline`: `CubicSpline`, for the terrain shape splines.
//! - `interval`: `Interval`, the value ranges of the density functions.
//! - `density`: the density functions as a typed tree (the data pack form).
//! - `sampler`: the vanilla density function compiler and the compiled samplers (the point path
//!   and the volume path).
//! - `router`: the overworld density functions and noise router (`NoiseRouterData` and
//!   `TerrainProvider`).
//! - `climate`: the climate parameters and the biome search tree (`Climate`).
//! - `overworld_biomes`: the overworld biome parameter list (`OverworldBiomeBuilder`) and the
//!   overworld biome source.
//! - `aquifer`: the global fluid picker and the vanilla aquifers (`Aquifer.NoiseBasedAquifer`).
//! - `material`: the material rules and conditions (the surface rules) and their registry entries.
//! - `surface`: the surface stage (`MaterialSystem`), the top material of the carvers, the biome
//!   zoom, and the biome temperature.
//! - `carver`: the cave and canyon carvers and the carving mask (`WorldCarver`).
//! - `overworld`: the overworld generator (`OverworldGenerator`): the vanilla biomes, the noise
//!   fill with the aquifers, the surface, and the carvers.
//! - `nether_biomes`: the Nether biome parameter list and the Nether biome source.
//! - `nether`: the Nether generator (`NetherGenerator`): the Nether biomes, the noise fill, the
//!   base columns, the surface, the carvers, and the structures.
//! - `spawn`: the world spawn of a new world (`NoiseSpawnFinder` and `setInitialSpawn`).
//! - `end`: the End terrain and biomes (`EndGenerator`).
//! - `structure`: the structure sets, the structure placements, and the structure starts and
//!   references (milestone F6 of `FEATURES.md`).
//! - `block_entity`: the block entity type of each block, and the data of generated block
//!   entities (loot tables and spawners).
//! - `feature`: the feature stage (`applyBiomeDecoration`): the region of a chunk and its
//!   neighbors, the placed features and the placement modifiers, the feature order, and the End
//!   and overworld features (milestone 16.3).
//!
//! The overworld, the Nether, and the End have their terrain generators (milestone 16.2), and
//! `vanilla_generator` gives them. The overworld matches the vanilla stages up to the carvers at
//! each block, and it finds the vanilla world spawn. The feature stage (milestone 16.3) has all the
//! End features, and the ores and the snow and ice of the overworld. `structure` has the structure
//! placements and starts (F6). The structure pieces are not done yet (see `FEATURES.md`).
//! The Nether generator has the stages up to the carvers, the structures, and the features.

pub mod aquifer;
mod biome_search;
pub mod block_entity;
pub mod carver;
pub mod climate;
pub mod density;
pub mod end;
pub mod feature;
pub mod interval;
pub mod material;
pub mod nether;
pub mod nether_biomes;
pub mod noise;
pub mod noises;
pub mod overworld;
pub mod overworld_biomes;
pub mod random;
pub mod reference;
pub mod router;
pub mod sampler;
pub mod seed;
pub mod spawn;
pub mod spline;
pub mod structure;
pub mod surface;
#[cfg(test)]
mod vectors;

/// The Minecraft Java Edition version that the generation code ports. The reference worlds come
/// from the vanilla server of this version.
pub const TARGET_VERSION: &str = "26.3";

/// The SHA-1 of the vanilla server jar of `TARGET_VERSION`, from the Mojang version manifest.
pub const SERVER_JAR_SHA1: &str = "33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c";

/// The download URL of the vanilla server jar of `TARGET_VERSION`.
pub const SERVER_JAR_URL: &str = "https://piston-data.mojang.com/v1/objects/33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c/server.jar";

/// The folders of the vanilla data pack (`data/minecraft/...` in the server jar) that world
/// generation reads: noise settings, density functions, noises, biomes, features, structures, and
/// the dimension types. It also takes the tags, because the heightmap rules use block tags.
pub const WORLDGEN_DATA_FOLDERS: &[&str] = &["data/minecraft/worldgen/", "data/minecraft/dimension_type/", "data/minecraft/tags/"];

/// Set the quart biomes in Y, Z, X order, with X changing fastest.
fn fill_biomes(chunk: &mut scaffolding_core::Chunk, biomes: &[&'static str], min_y: i32) {
	let mut ids = std::collections::HashMap::new();
	for (i, name) in biomes.iter().enumerate() {
		let i = i as i32;
		let (qx, qz, qy) = (i & 3, (i >> 2) & 3, i >> 4);
		let id = *ids.entry(*name).or_insert_with(|| scaffolding_core::instance::generator::biome_id(name));
		chunk.set_biome((qx * 4) as u8, min_y + qy * 4, (qz * 4) as u8, id);
	}
}
