//! Vanilla world generation (milestone 16). This part has the base that each stage needs:
//!
//! - `random`: the vanilla random sources, ported so that each value and each call order matches.
//! - `seed`: the seed text, the hashed biome seed, and the seed of each generation stage.
//! - `reference`: compare chunks from a generator with chunks that a vanilla server made.
//!
//! The terrain generator itself is not here yet. `vanilla_instances` still uses flat generators.

pub mod random;
pub mod reference;
pub mod seed;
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
