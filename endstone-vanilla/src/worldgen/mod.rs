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
//! - `overworld`: the overworld generator (`OverworldGenerator`): the vanilla biomes and the noise
//!   fill with the aquifers (without the surface rules and the carvers for now).
//! - `end`: the End terrain and biomes (`EndGenerator`).
//!
//! The End has its terrain generator (milestone 16.2). The overworld has its biomes, its base
//! terrain, and its aquifers, but not its surface and carvers yet. `vanilla_generator` still uses flat generators for the overworld and the nether.

pub mod aquifer;
pub mod climate;
pub mod density;
pub mod end;
pub mod interval;
pub mod noise;
pub mod noises;
pub mod overworld;
pub mod overworld_biomes;
pub mod random;
pub mod reference;
pub mod router;
pub mod sampler;
pub mod seed;
pub mod spline;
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
