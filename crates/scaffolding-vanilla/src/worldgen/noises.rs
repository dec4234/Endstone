//! The vanilla 26.3 noises (`Noises` and `NoiseData`): the key and the octave amplitudes of each
//! `worldgen/noise` entry. Vanilla makes each one with `NormalNoise.createParity(first_octave,
//! amplitudes)`, so the data pack values (for example `base_amplitude`) come from
//! `NoiseParameters::parity`. `worldgen_reference check-data` compares them with the data pack.
//!
//! This file is made from `NoiseData.bootstrap` of the 26.3 classes.

use super::noise::{NoiseParameters, NoiseStack, NormalNoise};
use super::seed::{GenerationSeeds, NETHER_TEMPERATURE_NOISE, NETHER_VEGETATION_NOISE};

/// One vanilla noise: its key and the arguments of `NormalNoise.createParity`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseDefinition {
	pub key: &'static str,
	pub first_octave: i32,
	pub amplitudes: &'static [f64],
}

impl NoiseDefinition {
	pub fn parameters(&self) -> NoiseParameters {
		NoiseParameters::parity(self.first_octave, self.amplitudes)
	}

	pub fn normal_noise(&self) -> NormalNoise {
		NormalNoise::new(self.parameters())
	}

	/// The sampler of this noise in a density function for one world (`createNoiseSampler` of
	/// `RandomState`). The two nether biome noises use the legacy octaves with a legacy source at
	/// the seed and the seed + 1. Each other noise uses the octaves of `NormalNoise.create` with the
	/// source from the hash of its key.
	pub fn instantiate(&self, seeds: &GenerationSeeds) -> NoiseStack {
		let mut random = seeds.noise(self.key);
		match self.key {
			NETHER_TEMPERATURE_NOISE | NETHER_VEGETATION_NOISE => self.normal_noise().create_for_legacy_nether_biome(&mut random),
			_ => self.normal_noise().create(&mut random),
		}
	}
}

pub const TEMPERATURE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:temperature",
	first_octave: -10,
	amplitudes: &[1.5, 0.0, 1.0, 0.0, 0.0, 0.0],
};
pub const VEGETATION: NoiseDefinition = NoiseDefinition {
	key: "minecraft:vegetation",
	first_octave: -8,
	amplitudes: &[1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
};
pub const CONTINENTALNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:continentalness",
	first_octave: -9,
	amplitudes: &[1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0],
};
pub const EROSION: NoiseDefinition = NoiseDefinition {
	key: "minecraft:erosion",
	first_octave: -9,
	amplitudes: &[1.0, 1.0, 0.0, 1.0, 1.0],
};
pub const TEMPERATURE_LARGE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:temperature_large",
	first_octave: -12,
	amplitudes: &[1.5, 0.0, 1.0, 0.0, 0.0, 0.0],
};
pub const VEGETATION_LARGE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:vegetation_large",
	first_octave: -10,
	amplitudes: &[1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
};
pub const CONTINENTALNESS_LARGE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:continentalness_large",
	first_octave: -11,
	amplitudes: &[1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0],
};
pub const EROSION_LARGE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:erosion_large",
	first_octave: -11,
	amplitudes: &[1.0, 1.0, 0.0, 1.0, 1.0],
};
pub const RIDGE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ridge",
	first_octave: -7,
	amplitudes: &[1.0, 2.0, 1.0, 0.0, 0.0, 0.0],
};
pub const SHIFT: NoiseDefinition = NoiseDefinition {
	key: "minecraft:offset",
	first_octave: -3,
	amplitudes: &[1.0, 1.0, 1.0, 0.0],
};
pub const TEMPERATURE_NETHER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:nether/temperature",
	first_octave: -7,
	amplitudes: &[1.0, 1.0],
};
pub const VEGETATION_NETHER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:nether/vegetation",
	first_octave: -7,
	amplitudes: &[1.0, 1.0],
};
pub const AQUIFER_BARRIER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:aquifer_barrier",
	first_octave: -3,
	amplitudes: &[1.0],
};
pub const AQUIFER_FLUID_LEVEL_FLOODEDNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:aquifer_fluid_level_floodedness",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const AQUIFER_LAVA: NoiseDefinition = NoiseDefinition {
	key: "minecraft:aquifer_lava",
	first_octave: -1,
	amplitudes: &[1.0],
};
pub const AQUIFER_FLUID_LEVEL_SPREAD: NoiseDefinition = NoiseDefinition {
	key: "minecraft:aquifer_fluid_level_spread",
	first_octave: -5,
	amplitudes: &[1.0],
};
pub const PILLAR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:pillar",
	first_octave: -7,
	amplitudes: &[1.0, 1.0],
};
pub const PILLAR_RARENESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:pillar_rareness",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const PILLAR_THICKNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:pillar_thickness",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_2D: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_2d",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_2D_ELEVATION: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_2d_elevation",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_2D_MODULATOR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_2d_modulator",
	first_octave: -11,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_2D_THICKNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_2d_thickness",
	first_octave: -11,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_3D_1: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_3d_1",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_3D_2: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_3d_2",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_3D_RARITY: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_3d_rarity",
	first_octave: -11,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_3D_THICKNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_3d_thickness",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_ROUGHNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_roughness",
	first_octave: -5,
	amplitudes: &[1.0],
};
pub const SPAGHETTI_ROUGHNESS_MODULATOR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:spaghetti_roughness_modulator",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const CAVE_ENTRANCE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:cave_entrance",
	first_octave: -7,
	amplitudes: &[0.4, 0.5, 1.0],
};
pub const CAVE_LAYER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:cave_layer",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const CAVE_CHEESE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:cave_cheese",
	first_octave: -8,
	amplitudes: &[0.5, 1.0, 2.0, 1.0, 2.0, 1.0, 0.0, 2.0, 0.0],
};
pub const ORE_VEININESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ore_veininess",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const ORE_VEIN_A: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ore_vein_a",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const ORE_VEIN_B: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ore_vein_b",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const ORE_GAP: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ore_gap",
	first_octave: -5,
	amplitudes: &[1.0],
};
pub const NOODLE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:noodle",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const NOODLE_THICKNESS: NoiseDefinition = NoiseDefinition {
	key: "minecraft:noodle_thickness",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const NOODLE_RIDGE_A: NoiseDefinition = NoiseDefinition {
	key: "minecraft:noodle_ridge_a",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const NOODLE_RIDGE_B: NoiseDefinition = NoiseDefinition {
	key: "minecraft:noodle_ridge_b",
	first_octave: -7,
	amplitudes: &[1.0],
};
pub const JAGGED: NoiseDefinition = NoiseDefinition {
	key: "minecraft:jagged",
	first_octave: -16,
	amplitudes: &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
};
pub const SURFACE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:surface",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 1.0],
};
pub const SURFACE_SECONDARY: NoiseDefinition = NoiseDefinition {
	key: "minecraft:surface_secondary",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 0.0, 1.0],
};
pub const CLAY_BANDS_OFFSET: NoiseDefinition = NoiseDefinition {
	key: "minecraft:clay_bands_offset",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const BADLANDS_PILLAR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:badlands_pillar",
	first_octave: -2,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const BADLANDS_PILLAR_ROOF: NoiseDefinition = NoiseDefinition {
	key: "minecraft:badlands_pillar_roof",
	first_octave: -8,
	amplitudes: &[1.0],
};
pub const BADLANDS_SURFACE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:badlands_surface",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 1.0],
};
pub const ICEBERG_PILLAR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:iceberg_pillar",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const ICEBERG_PILLAR_ROOF: NoiseDefinition = NoiseDefinition {
	key: "minecraft:iceberg_pillar_roof",
	first_octave: -3,
	amplitudes: &[1.0],
};
pub const ICEBERG_SURFACE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:iceberg_surface",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 1.0],
};
pub const SULFUR_CAVE_GRADIENT: NoiseDefinition = NoiseDefinition {
	key: "minecraft:sulfur_cave_gradient",
	first_octave: -5,
	amplitudes: &[1.0, 0.0, 1.0],
};
pub const SWAMP: NoiseDefinition = NoiseDefinition {
	key: "minecraft:surface_swamp",
	first_octave: -2,
	amplitudes: &[1.0],
};
pub const CALCITE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:calcite",
	first_octave: -9,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const GRAVEL: NoiseDefinition = NoiseDefinition {
	key: "minecraft:gravel",
	first_octave: -8,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const POWDER_SNOW: NoiseDefinition = NoiseDefinition {
	key: "minecraft:powder_snow",
	first_octave: -6,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const PACKED_ICE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:packed_ice",
	first_octave: -7,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const ICE: NoiseDefinition = NoiseDefinition {
	key: "minecraft:ice",
	first_octave: -4,
	amplitudes: &[1.0, 1.0, 1.0, 1.0],
};
pub const SOUL_SAND_LAYER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:soul_sand_layer",
	first_octave: -8,
	amplitudes: &[1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.013333333333333334],
};
pub const GRAVEL_LAYER: NoiseDefinition = NoiseDefinition {
	key: "minecraft:gravel_layer",
	first_octave: -8,
	amplitudes: &[1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.013333333333333334],
};
pub const PATCH: NoiseDefinition = NoiseDefinition {
	key: "minecraft:patch",
	first_octave: -5,
	amplitudes: &[1.0, 0.0, 0.0, 0.0, 0.0, 0.013333333333333334],
};
pub const SMALL_PATCH: NoiseDefinition = NoiseDefinition {
	key: "minecraft:small_patch",
	first_octave: -3,
	amplitudes: &[3.0],
};
pub const NETHERRACK: NoiseDefinition = NoiseDefinition {
	key: "minecraft:netherrack",
	first_octave: -3,
	amplitudes: &[1.0, 0.0, 0.0, 0.35],
};
pub const NETHER_WART: NoiseDefinition = NoiseDefinition {
	key: "minecraft:nether_wart",
	first_octave: -3,
	amplitudes: &[1.0, 0.0, 0.0, 0.9],
};
pub const NETHER_STATE_SELECTOR: NoiseDefinition = NoiseDefinition {
	key: "minecraft:nether_state_selector",
	first_octave: -4,
	amplitudes: &[1.0],
};

/// Each vanilla noise, in the order of `Noises`.
pub const ALL: [NoiseDefinition; 64] = [
	TEMPERATURE,
	VEGETATION,
	CONTINENTALNESS,
	EROSION,
	TEMPERATURE_LARGE,
	VEGETATION_LARGE,
	CONTINENTALNESS_LARGE,
	EROSION_LARGE,
	RIDGE,
	SHIFT,
	TEMPERATURE_NETHER,
	VEGETATION_NETHER,
	AQUIFER_BARRIER,
	AQUIFER_FLUID_LEVEL_FLOODEDNESS,
	AQUIFER_LAVA,
	AQUIFER_FLUID_LEVEL_SPREAD,
	PILLAR,
	PILLAR_RARENESS,
	PILLAR_THICKNESS,
	SPAGHETTI_2D,
	SPAGHETTI_2D_ELEVATION,
	SPAGHETTI_2D_MODULATOR,
	SPAGHETTI_2D_THICKNESS,
	SPAGHETTI_3D_1,
	SPAGHETTI_3D_2,
	SPAGHETTI_3D_RARITY,
	SPAGHETTI_3D_THICKNESS,
	SPAGHETTI_ROUGHNESS,
	SPAGHETTI_ROUGHNESS_MODULATOR,
	CAVE_ENTRANCE,
	CAVE_LAYER,
	CAVE_CHEESE,
	ORE_VEININESS,
	ORE_VEIN_A,
	ORE_VEIN_B,
	ORE_GAP,
	NOODLE,
	NOODLE_THICKNESS,
	NOODLE_RIDGE_A,
	NOODLE_RIDGE_B,
	JAGGED,
	SURFACE,
	SURFACE_SECONDARY,
	CLAY_BANDS_OFFSET,
	BADLANDS_PILLAR,
	BADLANDS_PILLAR_ROOF,
	BADLANDS_SURFACE,
	ICEBERG_PILLAR,
	ICEBERG_PILLAR_ROOF,
	ICEBERG_SURFACE,
	SULFUR_CAVE_GRADIENT,
	SWAMP,
	CALCITE,
	GRAVEL,
	POWDER_SNOW,
	PACKED_ICE,
	ICE,
	SOUL_SAND_LAYER,
	GRAVEL_LAYER,
	PATCH,
	SMALL_PATCH,
	NETHERRACK,
	NETHER_WART,
	NETHER_STATE_SELECTOR,
];

/// The noise with this key (for example `minecraft:temperature`).
pub fn by_key(key: &str) -> Option<NoiseDefinition> {
	ALL.iter().find(|n| n.key == key).copied()
}
