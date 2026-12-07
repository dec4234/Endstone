//! The overworld density functions and noise router of vanilla 26.3, as code: a port of
//! `NoiseRouterData` (the registry entries of `worldgen/density_function`, the router, and the
//! aquifer functions) and `TerrainProvider` (the `offset`, `factor`, and `jaggedness` splines).
//!
//! The data pack JSON is the output of this vanilla code. `worldgen_reference check-data`
//! compares the JSON of these functions with the data pack, and `worldgen_reference compare`
//! compares their values with the router probes of `StageDump.java`.
//!
//! The registry has the default overworld, `overworld_large_biomes`, and `overworld_amplified`.
//! Only the default overworld is checked against vanilla values.

use super::density::{DensityFunction as Df, *};
use super::noise::{BlendedNoiseSettings, ShiftKind, lerp as mth_lerp};
use super::noises::{self, NoiseDefinition};
use super::sampler::{Compiler, Sampler};
use super::seed::GenerationSeeds;
use super::spline::{CubicSpline, SplineBuilder};
use std::sync::{Arc, OnceLock};

/// `NoiseRouterData.GLOBAL_OFFSET`.
pub const GLOBAL_OFFSET: f32 = -0.50375;

/// The overworld world presets of the noise settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverworldPreset {
	/// `minecraft:overworld`.
	Default,
	/// `minecraft:large_biomes`.
	LargeBiomes,
	/// `minecraft:amplified`.
	Amplified,
}

impl OverworldPreset {
	pub const ALL: [OverworldPreset; 3] = [OverworldPreset::Default, OverworldPreset::LargeBiomes, OverworldPreset::Amplified];

	/// The name of the noise settings (`worldgen/noise_settings/<name>.json`).
	pub fn settings_name(self) -> &'static str {
		match self {
			OverworldPreset::Default => "overworld",
			OverworldPreset::LargeBiomes => "large_biomes",
			OverworldPreset::Amplified => "amplified",
		}
	}

	/// `OverworldFunctionSet`: the registry key of each overworld function of the preset.
	pub fn functions(self) -> FunctionSet {
		let (climate, terrain) = match self {
			OverworldPreset::Default => ("overworld", "overworld"),
			OverworldPreset::LargeBiomes => ("overworld_large_biomes", "overworld_large_biomes"),
			OverworldPreset::Amplified => ("overworld", "overworld_amplified"),
		};
		let key = |folder: &str, name: &str| format!("minecraft:{folder}/{name}");
		FunctionSet {
			temperature: key(climate, "temperature"),
			vegetation: key(climate, "vegetation"),
			continents: key(climate, "continents"),
			erosion: key(climate, "erosion"),
			offset: key(terrain, "offset"),
			factor: key(terrain, "factor"),
			jaggedness: key(terrain, "jaggedness"),
			depth: key(terrain, "depth"),
			sloped_cheese: key(terrain, "sloped_cheese"),
			preliminary_surface_level: key(terrain, "preliminary_surface_level"),
			chunk_surface_level: key(terrain, "chunk_surface_level"),
			final_density: key(terrain, "final_density"),
		}
	}
}

/// `NoiseRouterData.OverworldFunctionSet` of registry keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSet {
	pub temperature: String,
	pub vegetation: String,
	pub continents: String,
	pub erosion: String,
	pub offset: String,
	pub factor: String,
	pub jaggedness: String,
	pub depth: String,
	pub sloped_cheese: String,
	pub preliminary_surface_level: String,
	pub chunk_surface_level: String,
	pub final_density: String,
}

pub const ZERO: &str = "minecraft:zero";
pub const Y: &str = "minecraft:y";
pub const SHIFT_X: &str = "minecraft:shift_x";
pub const SHIFT_Z: &str = "minecraft:shift_z";
pub const BASE_3D_NOISE_OVERWORLD: &str = "minecraft:overworld/base_3d_noise";
pub const BASE_3D_NOISE_NETHER: &str = "minecraft:nether/base_3d_noise";
pub const RIDGES: &str = "minecraft:overworld/ridges";
pub const RIDGES_FOLDED: &str = "minecraft:overworld/ridges_folded";
pub const SPAGHETTI_ROUGHNESS_FUNCTION: &str = "minecraft:overworld/caves/spaghetti_roughness_function";
pub const ENTRANCES: &str = "minecraft:overworld/caves/entrances";
pub const NOODLE: &str = "minecraft:overworld/caves/noodle";
pub const PILLARS: &str = "minecraft:overworld/caves/pillars";
pub const SPAGHETTI_2D_THICKNESS_MODULATOR: &str = "minecraft:overworld/caves/spaghetti_2d_thickness_modulator";
pub const SPAGHETTI_2D: &str = "minecraft:overworld/caves/spaghetti_2d";
pub const ORE_VEIN_TOGGLE: &str = "minecraft:overworld/ore_vein/toggle";
pub const ORE_VEIN_RICHNESS: &str = "minecraft:overworld/ore_vein/richness";
pub const ORE_VEIN_MASK: &str = "minecraft:overworld/ore_vein/mask";
pub const ORE_VEIN_COPPER_DENSITY: &str = "minecraft:overworld/ore_vein/copper_density";
pub const ORE_VEIN_IRON_DENSITY: &str = "minecraft:overworld/ore_vein/iron_density";
pub const ORE_VEIN_GAP: &str = "minecraft:overworld/ore_vein/gap";

/// `DimensionType.MIN_Y` and `MAX_Y`.
const DIMENSION_MIN_Y: i32 = -2032;
const DIMENSION_MAX_Y: i32 = 2031;

/// `OreVeinRule.VeinType`: the Y range of copper and iron veins.
const COPPER_VEIN: (i32, i32) = (0, 50);
const IRON_VEIN: (i32, i32) = (-60, -8);

/// The registry entries of the overworld presets and the functions that they use
/// (`NoiseRouterData.bootstrap` without the nether and End entries).
pub fn registry() -> &'static Arc<Registry> {
	static REGISTRY: OnceLock<Arc<Registry>> = OnceLock::new();
	REGISTRY.get_or_init(|| Arc::new(bootstrap()))
}

fn bootstrap() -> Registry {
	let mut r = Registry::default();
	r.register(ZERO, zero());
	let (below_bottom, above_top) = (DIMENSION_MIN_Y * 2, DIMENSION_MAX_Y * 2);
	r.register(Y, y_clamped_gradient(below_bottom, above_top, below_bottom as f32, above_top as f32));
	register_ore_veins(&mut r);
	let shift_x = r.register_and_wrap(SHIFT_X, cache(Df::Shift(ShiftKind::ShiftA, noises::SHIFT)));
	let shift_z = r.register_and_wrap(SHIFT_Z, cache(Df::Shift(ShiftKind::ShiftB, noises::SHIFT)));
	r.register(
		BASE_3D_NOISE_OVERWORLD,
		Df::BlendedNoise(BlendedNoiseSettings {
			xz_scale: 0.25,
			y_scale: 0.125,
			xz_factor: 80.0,
			y_factor: 160.0,
			smear_scale_multiplier: 8.0,
		}),
	);
	let default = OverworldPreset::Default.functions();
	let large = OverworldPreset::LargeBiomes.functions();
	let shifted = |n: NoiseDefinition| shifted_noise_2d(shift_x.clone(), shift_z.clone(), 0.25, n);
	r.register(&default.temperature, shifted(noises::TEMPERATURE));
	r.register(&large.temperature, shifted(noises::TEMPERATURE_LARGE));
	r.register(&default.vegetation, shifted(noises::VEGETATION));
	r.register(&large.vegetation, shifted(noises::VEGETATION_LARGE));
	let continents = r.register_and_wrap(&default.continents, cache(shifted(noises::CONTINENTALNESS)));
	let erosion = r.register_and_wrap(&default.erosion, cache(shifted(noises::EROSION)));
	let ridges = r.register_and_wrap(RIDGES, cache(shifted(noises::RIDGE)));
	r.register(RIDGES_FOLDED, peaks_and_valleys(ridges));
	let jagged_noise = noise(noises::JAGGED, 1500.0, 0.0);
	register_terrain_noises(&mut r, &jagged_noise, &continents, &erosion, &default, false);
	let continents_large = r.register_and_wrap(&large.continents, cache(shifted(noises::CONTINENTALNESS_LARGE)));
	let erosion_large = r.register_and_wrap(&large.erosion, cache(shifted(noises::EROSION_LARGE)));
	register_terrain_noises(&mut r, &jagged_noise, &continents_large, &erosion_large, &large, false);
	register_terrain_noises(&mut r, &jagged_noise, &continents, &erosion, &OverworldPreset::Amplified.functions(), true);
	r.register(SPAGHETTI_ROUGHNESS_FUNCTION, spaghetti_roughness_function());
	r.register(SPAGHETTI_2D_THICKNESS_MODULATOR, cache(mapped_noise(noises::SPAGHETTI_2D_THICKNESS, 2.0, 1.0, -0.6, -1.3)));
	r.register(SPAGHETTI_2D, spaghetti_2d());
	r.register(ENTRANCES, entrances());
	r.register(NOODLE, noodle());
	r.register(PILLARS, pillars());
	r
}

#[allow(clippy::too_many_arguments)]
fn register_terrain_noises(r: &mut Registry, jagged_noise: &Df, continents: &Df, erosion: &Df, names: &FunctionSet, amplified: bool) {
	let weirdness = reference(RIDGES);
	let ridges = reference(RIDGES_FOLDED);
	let offset_spline = overworld_offset(continents, erosion, &ridges, amplified);
	let offset = r.register_and_wrap(&names.offset, spline_with_blending(add(constant(GLOBAL_OFFSET), spline(offset_spline)), Df::BlendOffset));
	let factor_spline = overworld_factor(continents, erosion, &weirdness, &ridges, amplified);
	let factor = r.register_and_wrap(&names.factor, spline_with_blending(spline(factor_spline), constant(10.0)));
	let depth = r.register_and_wrap(&names.depth, offset_to_depth(offset.clone()));
	let jaggedness_spline = overworld_jaggedness(continents, erosion, &weirdness, &ridges, amplified);
	let unscaled_jaggedness = r.register_and_wrap(&names.jaggedness, spline_with_blending(spline(jaggedness_spline), zero()));
	let jaggedness = cache(mul(unscaled_jaggedness, jagged_noise.clone().half_negative()));
	let initial_density = noise_gradient_density(factor.clone(), add(depth, jaggedness));
	let sloped_cheese = r.register_and_wrap(&names.sloped_cheese, cache(add(initial_density, reference(BASE_3D_NOISE_OVERWORLD))));
	let surface_level = r.register_and_wrap(&names.preliminary_surface_level, preliminary_surface_level(offset, factor, amplified));
	r.register(&names.chunk_surface_level, interpolated(surface_level, 16, 1));
	let surface_with_entrances = min(sloped_cheese.clone(), reference(ENTRANCES).mul_const(5.0));
	let caves = range_choice(sloped_cheese.clone(), -1000000.0, 1.5625, surface_with_entrances, underground(sloped_cheese));
	r.register(&names.final_density, add(min(post_process(slide_overworld(amplified, caves), 4, 8), reference(NOODLE)), Df::Beardifier));
}

fn offset_to_depth(offset: Df) -> Df {
	add(y_clamped_gradient(-64, 320, 1.5, -1.5), offset)
}

/// `NoiseRouterData.peaksAndValleys(DensityFunction)`.
pub fn peaks_and_valleys(weirdness: Df) -> Df {
	mul(add(add(weirdness.abs(), constant(-0.6666667)).abs(), constant(-0.33333334)), constant(-3.0))
}

fn spaghetti_roughness_function() -> Df {
	let roughness = noise(noises::SPAGHETTI_ROUGHNESS, 1.0, 1.0);
	let modulator = mapped_noise(noises::SPAGHETTI_ROUGHNESS_MODULATOR, 1.0, 1.0, 0.0, -0.1);
	cache(mul(modulator, add(roughness.abs(), constant(-0.4))))
}

fn entrances() -> Df {
	let rarity_modulator = cache(noise(noises::SPAGHETTI_3D_RARITY, 2.0, 1.0));
	let thickness_modulator = mapped_noise(noises::SPAGHETTI_3D_THICKNESS, 1.0, 1.0, -0.065, -0.088);
	let cave_1 = wrap_rarity_3d(rarity_modulator.clone(), noises::SPAGHETTI_3D_1);
	let cave_2 = wrap_rarity_3d(rarity_modulator, noises::SPAGHETTI_3D_2);
	let spaghetti_3d = add(max(cave_1, cave_2), thickness_modulator).clamp(-1.0, 1.0);
	let roughness = reference(SPAGHETTI_ROUGHNESS_FUNCTION);
	let big_entrance_noise = noise(noises::CAVE_ENTRANCE, 0.75, 0.5);
	let big_entrances = add(big_entrance_noise.add_const(0.37), y_clamped_gradient(-10, 30, 0.3, 0.0));
	cache(min(big_entrances, add(roughness, spaghetti_3d)))
}

fn noodle() -> Df {
	let y = reference(Y);
	let toggle = y_limited_interpolatable(&y, noise(noises::NOODLE, 1.0, 1.0), -60, 320, -1, 4, 8);
	let thickness = y_limited_interpolatable(&y, mapped_noise(noises::NOODLE_THICKNESS, 1.0, 1.0, -0.05, -0.1), -60, 320, 0, 4, 8);
	let ridge_frequency = 2.6666666666666665;
	let ridge_a = y_limited_interpolatable(&y, noise(noises::NOODLE_RIDGE_A, ridge_frequency, ridge_frequency), -60, 320, 0, 4, 8);
	let ridge_b = y_limited_interpolatable(&y, noise(noises::NOODLE_RIDGE_B, ridge_frequency, ridge_frequency), -60, 320, 0, 4, 8);
	let ridged = max(ridge_a.abs(), ridge_b.abs()).mul_const(1.5);
	range_choice(toggle, -1000000.0, 0.0, constant(64.0), add(thickness, ridged))
}

fn pillars() -> Df {
	let pillar = noise(noises::PILLAR, 25.0, 0.3);
	let rareness = mapped_noise(noises::PILLAR_RARENESS, 1.0, 1.0, 0.0, -2.0);
	let thickness = mapped_noise(noises::PILLAR_THICKNESS, 1.0, 1.0, 0.0, 1.1);
	let with_rareness = add(pillar.mul_const(2.0), rareness);
	cache(mul(with_rareness, thickness.cube()))
}

fn spaghetti_2d() -> Df {
	let rarity_modulator = noise(noises::SPAGHETTI_2D_MODULATOR, 2.0, 1.0);
	let cave = wrap_rarity_2d(rarity_modulator, noises::SPAGHETTI_2D);
	let elevation = mapped_noise(noises::SPAGHETTI_2D_ELEVATION, 1.0, 0.0, (-64i32).div_euclid(8) as f32, 8.0);
	let thickness = reference(SPAGHETTI_2D_THICKNESS_MODULATOR);
	let sloped = add(cache(elevation), y_clamped_gradient(-64, 320, 8.0, -40.0)).abs();
	let layer_ridged = add(sloped, thickness.clone()).cube();
	let cave_noise = add(cave, thickness.mul_const(0.083));
	max(cave_noise, layer_ridged).clamp(-1.0, 1.0)
}

fn underground(sloped_cheese: Df) -> Df {
	let spaghetti_2d = reference(SPAGHETTI_2D);
	let roughness = reference(SPAGHETTI_ROUGHNESS_FUNCTION);
	let layer = noise(noises::CAVE_LAYER, 1.0, 8.0);
	let layerized_caverns = layer.square().mul_const(4.0);
	let cheese = noise(noises::CAVE_CHEESE, 1.0, 0.6666666666666666);
	let solidified_cheese = add(cheese.add_const(0.27).clamp(-1.0, 1.0), sloped_cheese.mul_const(-0.64).add_const(1.5).clamp(0.0, 0.5));
	let base_cave_density = add(layerized_caverns, solidified_cheese);
	let subtractions = min(min(base_cave_density, reference(ENTRANCES)), add(spaghetti_2d, roughness));
	let pillars_without_cutoff = reference(PILLARS);
	let pillars = range_choice(pillars_without_cutoff.clone(), -1000000.0, 0.03, constant(-1000000.0), pillars_without_cutoff);
	max(subtractions, pillars)
}

fn post_process(slide: Df, cell_size_xz: i32, cell_size_y: i32) -> Df {
	interpolated(mul(blend_density(slide), constant(0.64)), cell_size_xz, cell_size_y).squeeze()
}

pub(super) fn nether_registry() -> &'static Arc<Registry> {
	static REGISTRY: OnceLock<Arc<Registry>> = OnceLock::new();
	REGISTRY.get_or_init(|| {
		let mut registry = Registry::default();
		registry.register(
			BASE_3D_NOISE_NETHER,
			Df::BlendedNoise(BlendedNoiseSettings {
				xz_scale: 0.25,
				y_scale: 0.375,
				xz_factor: 80.0,
				y_factor: 60.0,
				smear_scale_multiplier: 8.0,
			}),
		);
		Arc::new(registry)
	})
}

pub(super) fn nether_compiler(seed: i64) -> Compiler {
	Compiler::new(nether_registry().clone(), GenerationSeeds::new(seed, super::nether::LEGACY_RANDOM_SOURCE))
}

/// The noise router of a preset (`NoiseRouterData`).
#[derive(Debug, Clone)]
pub struct NoiseRouter {
	pub temperature: Df,
	pub vegetation: Df,
	pub continents: Df,
	pub erosion: Df,
	pub depth: Df,
	pub ridges: Df,
	pub chunk_surface_level: Df,
	pub final_density: Df,
}

impl NoiseRouter {
	pub fn nether() -> Self {
		let slide = slide(reference(BASE_3D_NOISE_NETHER), super::nether::NOISE_MIN_Y, super::nether::NOISE_HEIGHT, 24, 0, 0.9375, -8, 24, 2.5);
		Self {
			temperature: noise(noises::TEMPERATURE_NETHER, 0.25, 0.0),
			vegetation: noise(noises::VEGETATION_NETHER, 0.25, 0.0),
			continents: zero(),
			erosion: zero(),
			depth: zero(),
			ridges: zero(),
			chunk_surface_level: zero(),
			final_density: add(post_process(slide, 4, 8), Df::Beardifier),
		}
	}

	pub fn overworld(preset: OverworldPreset) -> Self {
		let names = preset.functions();
		Self {
			temperature: reference(&names.temperature),
			vegetation: reference(&names.vegetation),
			continents: reference(&names.continents),
			erosion: reference(&names.erosion),
			depth: reference(&names.depth),
			ridges: reference(RIDGES),
			chunk_surface_level: reference(&names.chunk_surface_level),
			final_density: reference(&names.final_density),
		}
	}

	/// The fields with their data pack names.
	pub fn fields(&self) -> [(&'static str, &Df); 8] {
		[
			("temperature", &self.temperature),
			("vegetation", &self.vegetation),
			("continents", &self.continents),
			("erosion", &self.erosion),
			("depth", &self.depth),
			("ridges", &self.ridges),
			("chunk_surface_level", &self.chunk_surface_level),
			("final_density", &self.final_density),
		]
	}
}

/// The density functions of `Aquifer.Config` (`NoiseRouterData.overworldAquifers`).
#[derive(Debug, Clone)]
pub struct AquiferFunctions {
	pub barrier: Df,
	pub fluid_level_floodedness: Df,
	pub fluid_level_spread: Df,
	pub lava: Df,
	pub exclusion: Df,
	pub surface_level: Df,
}

impl AquiferFunctions {
	pub fn overworld(preset: OverworldPreset) -> Self {
		let names = preset.functions();
		Self {
			barrier: noise(noises::AQUIFER_BARRIER, 1.0, 0.5),
			fluid_level_floodedness: noise(noises::AQUIFER_FLUID_LEVEL_FLOODEDNESS, 1.0, 0.67),
			fluid_level_spread: noise(noises::AQUIFER_FLUID_LEVEL_SPREAD, 1.0, 0.7142857142857143),
			lava: noise(noises::AQUIFER_LAVA, 1.0, 1.0),
			exclusion: deep_dark_region(reference(&names.erosion), reference(&names.depth)),
			surface_level: reference(&names.preliminary_surface_level),
		}
	}

	/// The fields with their data pack names.
	pub fn fields(&self) -> [(&'static str, &Df); 6] {
		[
			("barrier", &self.barrier),
			("fluid_level_floodedness", &self.fluid_level_floodedness),
			("fluid_level_spread", &self.fluid_level_spread),
			("lava", &self.lava),
			("exclusion", &self.exclusion),
			("surface_level", &self.surface_level),
		]
	}
}

/// `OverworldBiomeBuilder.deepDarkRegion`.
pub fn deep_dark_region(erosion: Df, depth: Df) -> Df {
	min(sub(constant(-0.225), erosion), max(depth.sub_const(0.9), constant(0.0)))
}

fn register_ore_veins(r: &mut Registry) {
	let y = reference(Y);
	let vein_min_y = COPPER_VEIN.0.min(IRON_VEIN.0);
	let vein_max_y = COPPER_VEIN.1.max(IRON_VEIN.1);
	let min_y = vein_min_y.div_euclid(8) * 8;
	let max_y = (vein_max_y.div_euclid(8) + 1) * 8;
	let toggle = r.register_and_wrap(ORE_VEIN_TOGGLE, cache(y_limited_interpolatable(&y, noise(noises::ORE_VEININESS, 1.5, 1.5), min_y, max_y, 0, 4, 8)));
	r.register(ORE_VEIN_RICHNESS, clamped_map(toggle.clone().abs(), 0.4, 0.6, 0.1, 0.3));
	let mask = r.register_and_wrap(ORE_VEIN_MASK, cache(base_ore_vein_mask(&y, toggle.clone(), min_y, max_y)));
	r.register(ORE_VEIN_COPPER_DENSITY, ore_vein_density(COPPER_VEIN, &y, toggle.clone(), mask.clone(), true));
	r.register(ORE_VEIN_IRON_DENSITY, ore_vein_density(IRON_VEIN, &y, toggle, mask, false));
	r.register(ORE_VEIN_GAP, sub(constant(-0.3), noise(noises::ORE_GAP, 1.0, 1.0)));
}

fn base_ore_vein_mask(y: &Df, toggle: Df, min_y: i32, max_y: i32) -> Df {
	let vein_a = y_limited_interpolatable(y, noise(noises::ORE_VEIN_A, 4.0, 4.0), min_y, max_y, 1, 4, 8).abs();
	let vein_b = y_limited_interpolatable(y, noise(noises::ORE_VEIN_B, 4.0, 4.0), min_y, max_y, 1, 4, 8).abs();
	range_choice(toggle, -0.4, 0.4, constant(-1.0), sub(constant(0.08), max(vein_a, vein_b)))
}

fn ore_vein_density((type_min_y, type_max_y): (i32, i32), y: &Df, toggle: Df, mask: Df, when_toggle_positive: bool) -> Df {
	let no_vein = constant(-1.0);
	let distance_from_edge = min(sub(constant(type_max_y as f32), y.clone()), y.clone().sub_const(type_min_y as f32));
	let edge_roundoff = clamped_map(distance_from_edge, 0.0, 20.0, -0.2, 0.0);
	let veininess = if when_toggle_positive {
		toggle
	} else {
		toggle.negate()
	};
	range_choice(
		y.clone(),
		type_min_y as f32,
		type_max_y as f32,
		range_choice(
			mask,
			0.0,
			1000000.0,
			range_choice(add(veininess.sub_const(0.4), edge_roundoff), 0.0, 1000000.0, constant(0.7), no_vein.clone()),
			no_vein.clone(),
		),
		no_vein,
	)
}

fn slide_overworld(amplified: bool, caves: Df) -> Df {
	let (top_start, top_end, bottom_target) = if amplified {
		(16, 0, 0.4)
	} else {
		(80, 64, 0.1171875)
	};
	slide(caves, -64, 384, top_start, top_end, -0.078125, 0, 24, bottom_target)
}

#[allow(clippy::too_many_arguments)]
fn slide(caves: Df, min_y: i32, height: i32, top_start_y: i32, top_end_y: i32, top_target: f32, bottom_start_y: i32, bottom_end_y: i32, bottom_target: f32) -> Df {
	let top_factor = y_clamped_gradient(min_y + height - top_start_y, min_y + height - top_end_y, 1.0, 0.0);
	let value = lerp(top_factor, constant(top_target), caves);
	let bottom_factor = y_clamped_gradient(min_y + bottom_start_y, min_y + bottom_end_y, 0.0, 1.0);
	lerp(bottom_factor, constant(bottom_target), value)
}

fn spline_with_blending(spline: Df, blending_target: Df) -> Df {
	cache(lerp(Df::BlendAlpha, blending_target, spline))
}

fn noise_gradient_density(factor: Df, depth_with_jaggedness: Df) -> Df {
	mul(depth_with_jaggedness, factor).quarter_negative().mul_const(4.0)
}

fn preliminary_surface_level(offset: Df, factor: Df, amplified: bool) -> Df {
	let upper_bound = remap(sub(div(constant(0.2734375), factor.clone()), offset.clone()), 1.5, -1.5, -64.0, 320.0).clamp(-40.0, 320.0);
	let density = add(
		slide_overworld(amplified, add(noise_gradient_density(factor, offset_to_depth(offset)), constant(-0.703125)).clamp(-64.0, 64.0)),
		constant(-0.390625),
	);
	find_top_surface(density, upper_bound, -64, 8)
}

#[allow(clippy::too_many_arguments)]
fn y_limited_interpolatable(y: &Df, when_in_range: Df, min_y: i32, max_y: i32, when_out_of_range: i32, cell_size_xz: i32, cell_size_y: i32) -> Df {
	interpolated(
		range_choice(y.clone(), min_y as f32, (max_y + 1) as f32, when_in_range, constant(when_out_of_range as f32)),
		cell_size_xz,
		cell_size_y,
	)
}

/// `QuantizedSpaghettiRarity.wrapRarity2d`.
fn wrap_rarity_2d(input: Df, noise: NoiseDefinition) -> Df {
	let functions = [0.5, 0.75, 1.0, 2.0, 3.0].map(|r| noise_for_rarity(noise, r)).to_vec();
	interval_select(input, &[-0.75, -0.5, 0.5, 0.75], functions).abs()
}

/// `QuantizedSpaghettiRarity.wrapRarity3d`.
fn wrap_rarity_3d(input: Df, noise: NoiseDefinition) -> Df {
	let functions = [0.75, 1.0, 1.5, 2.0].map(|r| noise_for_rarity(noise, r)).to_vec();
	interval_select(input, &[-0.5, 0.0, 0.5], functions).abs()
}

fn noise_for_rarity(definition: NoiseDefinition, rarity: f32) -> Df {
	let scale = 1.0 / rarity as f64;
	noise(definition, scale, scale).mul_const(rarity)
}

// `TerrainProvider`: the splines of the terrain shape. The coordinates are density functions.

type Transform = fn(f32) -> f32;

fn no_transform(value: f32) -> f32 {
	value
}

fn amplified_offset(offset: f32) -> f32 {
	if offset < 0.0 {
		offset
	} else {
		offset * 2.0
	}
}

fn amplified_factor(factor: f32) -> f32 {
	1.25 - 6.25 / (factor + 5.0)
}

fn amplified_jaggedness(jaggedness: f32) -> f32 {
	jaggedness * 2.0
}

fn builder(coordinate: &Df, transform: Transform) -> SplineBuilder<Df> {
	SplineBuilder::with_transform(coordinate.clone(), transform)
}

/// `TerrainProvider.overworldOffset`.
pub fn overworld_offset(continents: &Df, erosion: &Df, ridges: &Df, amplified: bool) -> CubicSpline<Df> {
	let t: Transform = if amplified {
		amplified_offset
	} else {
		no_transform
	};
	let beach = erosion_offset_spline(erosion, ridges, -0.15, 0.0, 0.0, 0.1, 0.0, -0.03, false, false, t);
	let low = erosion_offset_spline(erosion, ridges, -0.1, 0.03, 0.1, 0.1, 0.01, -0.03, false, false, t);
	let mid = erosion_offset_spline(erosion, ridges, -0.1, 0.03, 0.1, 0.7, 0.01, -0.03, true, true, t);
	let high = erosion_offset_spline(erosion, ridges, -0.05, 0.03, 0.1, 1.0, 0.01, 0.01, true, true, t);
	builder(continents, t)
		.point(-1.1, 0.044)
		.point(-1.02, -0.2222)
		.point(-0.51, -0.2222)
		.point(-0.44, -0.12)
		.point(-0.18, -0.12)
		.spline(-0.16, beach.clone())
		.spline(-0.15, beach)
		.spline(-0.1, low)
		.spline(0.25, mid)
		.spline(1.0, high)
		.build()
}

/// `TerrainProvider.overworldFactor`.
pub fn overworld_factor(continents: &Df, erosion: &Df, weirdness: &Df, ridges: &Df, amplified: bool) -> CubicSpline<Df> {
	let t: Transform = if amplified {
		amplified_factor
	} else {
		no_transform
	};
	builder(continents, no_transform)
		.point(-0.19, 3.95)
		.spline(-0.15, erosion_factor(erosion, weirdness, ridges, 6.25, true, no_transform))
		.spline(-0.1, erosion_factor(erosion, weirdness, ridges, 5.47, true, t))
		.spline(0.03, erosion_factor(erosion, weirdness, ridges, 5.08, true, t))
		.spline(0.06, erosion_factor(erosion, weirdness, ridges, 4.69, false, t))
		.build()
}

/// `TerrainProvider.overworldJaggedness`.
pub fn overworld_jaggedness(continents: &Df, erosion: &Df, weirdness: &Df, ridges: &Df, amplified: bool) -> CubicSpline<Df> {
	let t: Transform = if amplified {
		amplified_jaggedness
	} else {
		no_transform
	};
	builder(continents, t)
		.point(-0.11, 0.0)
		.spline(0.03, erosion_jaggedness_spline(erosion, weirdness, ridges, 1.0, 0.5, 0.0, 0.0, t))
		.spline(0.65, erosion_jaggedness_spline(erosion, weirdness, ridges, 1.0, 1.0, 1.0, 0.0, t))
		.build()
}

#[allow(clippy::too_many_arguments)]
fn erosion_jaggedness_spline(erosion: &Df, weirdness: &Df, ridges: &Df, peak_0: f32, peak_1: f32, high_0: f32, high_1: f32, t: Transform) -> CubicSpline<Df> {
	let at_0 = ridge_jaggedness_spline(weirdness, ridges, peak_0, high_0, t);
	let at_1 = ridge_jaggedness_spline(weirdness, ridges, peak_1, high_1, t);
	builder(erosion, t).spline(-1.0, at_0).spline(-0.78, at_1.clone()).spline(-0.5775, at_1).point(-0.375, 0.0).build()
}

/// `TerrainProvider.peaksAndValleys(float)`.
pub fn peaks_and_valleys_value(weirdness: f32) -> f32 {
	-((weirdness.abs() - 0.6666667).abs() - 0.33333334) * 3.0
}

fn ridge_jaggedness_spline(weirdness: &Df, ridges: &Df, peak: f32, high: f32, t: Transform) -> CubicSpline<Df> {
	let high_start = peaks_and_valleys_value(0.4);
	let high_end = peaks_and_valleys_value(0.56666666);
	let high_middle = (high_start + high_end) / 2.0;
	let mut b = builder(ridges, t).point(high_start, 0.0);
	b = if high > 0.0 {
		b.spline(high_middle, weirdness_jaggedness_spline(weirdness, high, t))
	} else {
		b.point(high_middle, 0.0)
	};
	b = if peak > 0.0 {
		b.spline(1.0, weirdness_jaggedness_spline(weirdness, peak, t))
	} else {
		b.point(1.0, 0.0)
	};
	b.build()
}

fn weirdness_jaggedness_spline(weirdness: &Df, factor: f32, t: Transform) -> CubicSpline<Df> {
	let negative = 0.63 * factor;
	let positive = 0.3 * factor;
	builder(weirdness, t).point(-0.01, negative).point(0.01, positive).build()
}

fn erosion_factor(erosion: &Df, weirdness: &Df, ridges: &Df, base_value: f32, shattered: bool, t: Transform) -> CubicSpline<Df> {
	let base = builder(weirdness, t).point(-0.2, 6.3).point(0.2, base_value).build();
	let mut points = builder(erosion, t)
		.spline(-0.6, base.clone())
		.spline(-0.5, builder(weirdness, t).point(-0.05, 6.3).point(0.05, 2.67).build())
		.spline(-0.35, base.clone())
		.spline(-0.25, base.clone())
		.spline(-0.1, builder(weirdness, t).point(-0.05, 2.67).point(0.05, 6.3).build())
		.spline(0.03, base.clone());
	if shattered {
		let weirdness_shattered = builder(weirdness, t).point(0.0, base_value).point(0.1, 0.625).build();
		let ridges_shattered = builder(ridges, t).point(-0.9, base_value).spline(-0.69, weirdness_shattered).build();
		points = points
			.point(0.35, base_value)
			.spline(0.45, ridges_shattered.clone())
			.spline(0.55, ridges_shattered)
			.point(0.62, base_value);
	} else {
		let extreme_hills = builder(ridges, t).spline(-0.7, base.clone()).point(-0.15, 1.37).build();
		let peaks_only = builder(ridges, t).spline(0.45, base).point(0.7, 1.56).build();
		points = points
			.spline(0.05, peaks_only.clone())
			.spline(0.4, peaks_only)
			.spline(0.45, extreme_hills.clone())
			.spline(0.55, extreme_hills)
			.point(0.58, base_value);
	}
	points.build()
}

fn calculate_slope(y1: f32, y2: f32, x1: f32, x2: f32) -> f32 {
	(y2 - y1) / (x2 - x1)
}

fn mountain_ridge_spline(ridges: &Df, modulation: f32, saddle: bool, t: Transform) -> CubicSpline<Df> {
	let mut b = builder(ridges, t);
	let min_continentalness = mountain_continentalness(-1.0, modulation, -0.7);
	let max_continentalness = mountain_continentalness(1.0, modulation, -0.7);
	let ridge_zero = mountain_ridge_zero_continentalness_point(modulation);
	if -0.65 < ridge_zero && ridge_zero < 1.0 {
		let after_river = mountain_continentalness(-0.65, modulation, -0.7);
		let before_river = mountain_continentalness(-0.75, modulation, -0.7);
		let min_derivative = calculate_slope(min_continentalness, before_river, -1.0, -0.75);
		b = b.point_with_derivative(-1.0, min_continentalness, min_derivative).point(-0.75, before_river).point(-0.65, after_river);
		let zero_continentalness = mountain_continentalness(ridge_zero, modulation, -0.7);
		let max_derivative = calculate_slope(zero_continentalness, max_continentalness, ridge_zero, 1.0);
		b = b
			.point(ridge_zero - 0.01, zero_continentalness)
			.point_with_derivative(ridge_zero, zero_continentalness, max_derivative)
			.point_with_derivative(1.0, max_continentalness, max_derivative);
	} else {
		let simple_derivative = calculate_slope(min_continentalness, max_continentalness, -1.0, 1.0);
		if saddle {
			b = b
				.point(-1.0, super::noise::java_max(0.2, min_continentalness))
				.point_with_derivative(0.0, mth_lerp(0.5, min_continentalness, max_continentalness), simple_derivative);
		} else {
			b = b.point_with_derivative(-1.0, min_continentalness, simple_derivative);
		}
		b = b.point_with_derivative(1.0, max_continentalness, simple_derivative);
	}
	b.build()
}

fn mountain_continentalness(ridge: f32, modulation: f32, allow_rivers_below: f32) -> f32 {
	let ridge_slope = 1.0 - (1.0 - modulation) * 0.5;
	let ridge_intersect = 0.5 * (1.0 - modulation);
	let adjusted_ridge_height = (ridge + 1.17) * 0.46082947;
	let continentalness = adjusted_ridge_height * ridge_slope - ridge_intersect;
	if ridge < allow_rivers_below {
		super::noise::java_max(continentalness, -0.2222)
	} else {
		super::noise::java_max(continentalness, 0.0)
	}
}

fn mountain_ridge_zero_continentalness_point(modulation: f32) -> f32 {
	let ridge_slope = 1.0 - (1.0 - modulation) * 0.5;
	let ridge_intersect = 0.5 * (1.0 - modulation);
	ridge_intersect / (0.46082947 * ridge_slope) - 1.17
}

/// `TerrainProvider.buildErosionOffsetSpline`.
#[allow(clippy::too_many_arguments)]
pub fn erosion_offset_spline(
	erosion: &Df,
	ridges: &Df,
	low_valley: f32,
	hill: f32,
	tall_hill: f32,
	mountain_factor: f32,
	plain: f32,
	swamp: f32,
	include_extreme_hills: bool,
	saddle: bool,
	t: Transform,
) -> CubicSpline<Df> {
	let very_low_erosion_mountains = mountain_ridge_spline(ridges, mth_lerp(mountain_factor, 0.6, 1.5), saddle, t);
	let low_erosion_mountains = mountain_ridge_spline(ridges, mth_lerp(mountain_factor, 0.6, 1.0), saddle, t);
	let mountains = mountain_ridge_spline(ridges, mountain_factor, saddle, t);
	let wide_plateau = ridge_spline(
		ridges,
		low_valley - 0.15,
		0.5 * mountain_factor,
		mth_lerp(0.5, 0.5, 0.5) * mountain_factor,
		0.5 * mountain_factor,
		0.6 * mountain_factor,
		0.5,
		t,
	);
	let narrow_plateau = ridge_spline(
		ridges,
		low_valley,
		plain * mountain_factor,
		hill * mountain_factor,
		0.5 * mountain_factor,
		0.6 * mountain_factor,
		0.5,
		t,
	);
	let plains = ridge_spline(ridges, low_valley, plain, plain, hill, tall_hill, 0.5, t);
	let plains_far_inland = ridge_spline(ridges, low_valley, plain, plain, hill, tall_hill, 0.5, t);
	let extreme_hills = builder(ridges, t).point(-1.0, low_valley).spline(-0.4, plains.clone()).point(0.0, tall_hill + 0.07).build();
	let swamps = ridge_spline(ridges, -0.02, swamp, swamp, hill, tall_hill, 0.0, t);
	let mut b = builder(erosion, t)
		.spline(-0.85, very_low_erosion_mountains)
		.spline(-0.7, low_erosion_mountains)
		.spline(-0.4, mountains)
		.spline(-0.35, wide_plateau)
		.spline(-0.1, narrow_plateau)
		.spline(0.2, plains);
	if include_extreme_hills {
		b = b
			.spline(0.4, plains_far_inland.clone())
			.spline(0.45, extreme_hills.clone())
			.spline(0.55, extreme_hills)
			.spline(0.58, plains_far_inland);
	}
	b.spline(0.7, swamps).build()
}

#[allow(clippy::too_many_arguments)]
fn ridge_spline(ridges: &Df, valley: f32, low: f32, mid: f32, high: f32, peaks: f32, min_valley_steepness: f32, t: Transform) -> CubicSpline<Df> {
	let d1 = super::noise::java_max(0.5 * (low - valley), min_valley_steepness);
	let d2 = 5.0 * (mid - low);
	builder(ridges, t)
		.point_with_derivative(-1.0, valley, d1)
		.point_with_derivative(-0.4, low, super::noise::java_min(d1, d2))
		.point_with_derivative(0.0, mid, d2)
		.point_with_derivative(0.4, high, 2.0 * (high - mid))
		.point_with_derivative(1.0, peaks, 0.7 * (peaks - high))
		.build()
}

/// The overworld density functions of one world seed: a compiler with the samplers that it made.
pub struct OverworldNoise {
	compiler: Compiler,
	pub router: NoiseRouter,
	pub aquifers: AquiferFunctions,
}

impl OverworldNoise {
	pub fn new(seed: i64, preset: OverworldPreset) -> Self {
		// The overworld noise settings use `legacy_random_source: false`.
		let seeds = GenerationSeeds::new(seed, false);
		Self {
			compiler: Compiler::new(registry().clone(), seeds),
			router: NoiseRouter::overworld(preset),
			aquifers: AquiferFunctions::overworld(preset),
		}
	}

	/// The seeds of the world.
	pub fn seeds(&self) -> GenerationSeeds {
		self.compiler.seeds()
	}

	/// The sampler of a function (made once for each function).
	pub fn sampler(&mut self, function: &Df) -> Arc<Sampler> {
		self.compiler.sampler(function)
	}

	/// The function of a probe name of `StageDump.java`: a registry key (its value),
	/// `router/<field>`, or `aquifer/<field>`.
	pub fn probe_function(&self, name: &str) -> Option<Df> {
		if let Some(field) = name.strip_prefix("router/") {
			return self.router.fields().into_iter().find(|(n, _)| *n == field).map(|(_, f)| f.clone());
		}
		if let Some(field) = name.strip_prefix("aquifer/") {
			return self.aquifers.fields().into_iter().find(|(n, _)| *n == field).map(|(_, f)| f.clone());
		}
		self.compiler.registry().get(name).cloned()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::reference::{compare_probes, parse_probes};
	use crate::worldgen::sampler::SamplerContext;

	/// A copy of `probes.txt` that `StageDump.java` wrote for the seed 12345: each probe function
	/// at 12 points, as the float bits of the point path and of the volume path.
	const PROBES: &str = include_str!("testdata/probes_26.3_12345.txt");

	#[test]
	fn the_registry_has_each_overworld_preset() {
		let registry = registry();
		for preset in OverworldPreset::ALL {
			let names = preset.functions();
			for key in [
				&names.offset,
				&names.factor,
				&names.jaggedness,
				&names.depth,
				&names.sloped_cheese,
				&names.preliminary_surface_level,
				&names.chunk_surface_level,
				&names.final_density,
			] {
				assert!(registry.get(key).is_some(), "{key}");
			}
		}
		assert_eq!(registry.functions.len(), 51);
		assert_eq!(registry.get(ZERO), Some(&zero()));
	}

	#[test]
	fn point_probes_match_vanilla() {
		let probes = parse_probes(PROBES).unwrap();
		assert_eq!(probes.len(), 540);
		let mut noise = OverworldNoise::new(12345, OverworldPreset::Default);
		for p in &probes {
			let function = noise.probe_function(p.function).unwrap_or_else(|| panic!("{}", p.function));
			let value = noise.sampler(&function).sample(&mut SamplerContext::uncached(), p.x, p.y, p.z);
			assert_eq!(value.to_bits(), p.point.to_bits(), "{} at {} {} {}: vanilla {}, Rust {value}", p.function, p.x, p.y, p.z, p.point);
		}
	}

	/// The volume path of each function at two probe points: a chunk with negative coordinates
	/// and the chunk at the origin. Each point has its own caching context, as in StageDump.
	#[test]
	fn volume_probes_match_vanilla() {
		let probes = parse_probes(PROBES).unwrap();
		let selected: Vec<_> = probes.into_iter().filter(|p| (p.x, p.y, p.z) == (-1, 63, -1) || (p.x, p.y, p.z) == (4, 8, 4)).collect();
		assert_eq!(selected.len(), 90);
		let check = compare_probes(12345, &selected);
		assert_eq!(check.differences, Vec::<String>::new());
		assert_eq!(check.volume_same, 90);
	}

	#[test]
	fn peaks_and_valleys_matches_the_function() {
		let mut noise = OverworldNoise::new(1, OverworldPreset::Default);
		let folded = noise.sampler(&reference(RIDGES_FOLDED));
		let ridges = noise.sampler(&reference(RIDGES));
		let mut context = SamplerContext::uncached();
		for (x, z) in [(0, 0), (-123, 456), (5000, -70)] {
			let weirdness = ridges.sample(&mut context, x, 0, z);
			assert_eq!(folded.sample(&mut context, x, 0, z), peaks_and_valleys_value(weirdness));
		}
	}
}
