//! The vanilla 26.3 surface stage (`NoiseBasedChunkGenerator.buildSurface`): a port of
//! `MaterialSystem` and `MaterialRuleContext`, the compiled forms of the material rules
//! (`material`), the biome zoom (`BiomeManager.getBiome`), and the biome temperature that the
//! frozen ocean icebergs use (`Biome.getTemperature`).
//!
//! The surface stage runs after the noise fill, in the same caching context (the `NoiseChunk`).
//! The ore vein rules sample their density functions in this context, so their float values
//! are the values of vanilla. For each column, from the top down, the stage counts the stone
//! depth above and below each block and the water above it, and applies the material rule to
//! each block that is not air or fluid. Before the column, the eroded badlands can add stone
//! pillars. After it, the frozen oceans can add icebergs. These two extensions are part of the
//! overworld configuration only (`SurfaceSettings::overworld_extensions`).
//!
//! `MaterialSystem::overworld` and `MaterialSystem::nether` give the configurations of the two
//! noise settings. The Nether uses `minecraft:nether`, netherrack, sea level 32, and the 128-block
//! generation range from Y 0.

use super::density::DensityFunction;
use super::material::{self, CaveSurface, MaterialCondition, MaterialRule, OreVein};
use super::noise::{DensityVolume, NoiseStack, SimplexNoise};
use super::noises;
use super::random::{LegacyRandom, PositionalRandom, Random, RandomSource, WorldgenRandom};
use super::router::{NoiseRouter, OverworldNoise};
use super::sampler::{Compiler, Sampler, SamplerContext};
use super::seed::GenerationSeeds;
use scaffolding_core::instance::block::{block_name, default_state, is_air};
use scaffolding_core::{Chunk, ChunkPos};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// `DimensionType.WAY_BELOW_MIN_Y`.
const WAY_BELOW_MIN_Y: i32 = -32512;
/// `MaterialRuleContext.HOW_FAR_BELOW_PRELIMINARY_SURFACE_LEVEL_TO_BUILD_SURFACE`.
const HOW_FAR_BELOW_PRELIMINARY_SURFACE_LEVEL_TO_BUILD_SURFACE: i32 = 8;

/// `LinearCongruentialGenerator.next`.
fn lcg_next(value: i64, add: i64) -> i64 {
	value.wrapping_mul(value.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)).wrapping_add(add)
}

/// `BiomeManager.getFiddle`.
fn fiddle(seed: i64) -> f64 {
	let value = (seed >> 24).rem_euclid(1024) as f64 / 1024.0;
	(value - 0.5) * 0.9
}

/// `BiomeManager.getFiddledDistance`.
fn fiddled_distance(seed: i64, x: i32, y: i32, z: i32, x_fraction: f64, y_fraction: f64, z_fraction: f64) -> f64 {
	let mut value = lcg_next(seed, x as i64);
	value = lcg_next(value, y as i64);
	value = lcg_next(value, z as i64);
	value = lcg_next(value, x as i64);
	value = lcg_next(value, y as i64);
	value = lcg_next(value, z as i64);
	let fiddle_x = fiddle(value);
	value = lcg_next(value, seed);
	let fiddle_y = fiddle(value);
	value = lcg_next(value, seed);
	let fiddle_z = fiddle(value);
	let square = |v: f64| v * v;
	square(z_fraction + fiddle_z) + square(y_fraction + fiddle_y) + square(x_fraction + fiddle_x)
}

/// `BiomeManager` for the chunk that the surface stage builds: the biome zoom over the noise
/// biomes of the chunk and of its eight neighbors (as the `WorldGenRegion` gives them).
pub struct BiomeZoom {
	zoom_seed: i64,
	center: ChunkPos,
	min_quart_y: i32,
	max_quart_y: i32,
	/// The noise biomes of the 3 x 3 chunks, in the order Z, then X, in the format of
	/// `OverworldBiomeSource::chunk_biomes`.
	chunks: Vec<Arc<[&'static str]>>,
}

impl BiomeZoom {
	/// `biomes(pos)` gives the noise biomes of a chunk (`chunk_biomes`). The dimension starts at
	/// `min_y` and is `height` blocks high.
	pub fn new(zoom_seed: i64, center: ChunkPos, min_y: i32, height: i32, mut biomes: impl FnMut(ChunkPos) -> Arc<[&'static str]>) -> Self {
		let mut chunks = Vec::with_capacity(9);
		for dz in -1..=1 {
			for dx in -1..=1 {
				chunks.push(biomes(ChunkPos::new(center.x + dx, center.z + dz)));
			}
		}
		let min_quart_y = min_y >> 2;
		Self {
			zoom_seed,
			center,
			min_quart_y,
			max_quart_y: min_quart_y + (height >> 2) - 1,
			chunks,
		}
	}

	/// `ChunkAccess.getNoiseBiome` of the chunk that holds the quart (the quart Y is clamped to
	/// the chunk).
	pub fn noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> &'static str {
		let dx = ((quart_x >> 2) - self.center.x + 1).clamp(0, 2);
		let dz = ((quart_z >> 2) - self.center.z + 1).clamp(0, 2);
		let qy = quart_y.clamp(self.min_quart_y, self.max_quart_y) - self.min_quart_y;
		let chunk = &self.chunks[(dz * 3 + dx) as usize];
		let index = ((qy * 4 + (quart_z & 3)) * 4 + (quart_x & 3)) as usize;
		chunk.get(index).copied().unwrap_or("minecraft:plains")
	}

	/// `BiomeManager.getBiome`: the biome at a block, with the fiddled zoom.
	pub fn biome(&self, x: i32, y: i32, z: i32) -> &'static str {
		zoom_biome(self.zoom_seed, x, y, z, |qx, qy, qz| self.noise_biome(qx, qy, qz))
	}
}

/// `BiomeManager.getBiome`: the noise biome (from `noise_biome` at a quart position) that the
/// fiddled zoom with `zoom_seed` (`BiomeManager.obfuscateSeed`) gives at a block.
pub fn zoom_biome<T: Copy + PartialEq>(zoom_seed: i64, x: i32, y: i32, z: i32, noise_biome: impl Fn(i32, i32, i32) -> T) -> T {
	let (x, y, z) = (x - 2, y - 2, z - 2);
	let (quart_x, quart_y, quart_z) = (x >> 2, y >> 2, z >> 2);
	let x_fraction = (x & 3) as f64 / 4.0;
	let y_fraction = (y & 3) as f64 / 4.0;
	let z_fraction = (z & 3) as f64 / 4.0;
	// The result is the biome of one of the 8 quarts. If they have the same biome (most
	// blocks), the distances do not change the result.
	let first = noise_biome(quart_x, quart_y, quart_z);
	let same = (1..8).all(|index| noise_biome(quart_x + (index >> 2 & 1), quart_y + (index >> 1 & 1), quart_z + (index & 1)) == first);
	if same {
		return first;
	}
	let mut min_index = 0;
	let mut min_distance = f64::INFINITY;
	for index in 0..8 {
		let (low_x, low_y, low_z) = (index & 4 == 0, index & 2 == 0, index & 1 == 0);
		let cx = if low_x {
			quart_x
		} else {
			quart_x + 1
		};
		let cy = if low_y {
			quart_y
		} else {
			quart_y + 1
		};
		let cz = if low_z {
			quart_z
		} else {
			quart_z + 1
		};
		let fx = if low_x {
			x_fraction
		} else {
			x_fraction - 1.0
		};
		let fy = if low_y {
			y_fraction
		} else {
			y_fraction - 1.0
		};
		let fz = if low_z {
			z_fraction
		} else {
			z_fraction - 1.0
		};
		let distance = fiddled_distance(zoom_seed, cx, cy, cz, fx, fy, fz);
		if min_distance > distance {
			min_index = index;
			min_distance = distance;
		}
	}
	let cx = if min_index & 4 == 0 {
		quart_x
	} else {
		quart_x + 1
	};
	let cy = if min_index & 2 == 0 {
		quart_y
	} else {
		quart_y + 1
	};
	let cz = if min_index & 1 == 0 {
		quart_z
	} else {
		quart_z + 1
	};
	noise_biome(cx, cy, cz)
}

/// The base temperature of each vanilla biome (`temperature` of `worldgen/biome`).
const BIOME_TEMPERATURES: &[(&str, f32)] = &[
	("minecraft:badlands", 2.0),
	("minecraft:bamboo_jungle", 0.95),
	("minecraft:basalt_deltas", 2.0),
	("minecraft:beach", 0.8),
	("minecraft:birch_forest", 0.6),
	("minecraft:cherry_grove", 0.5),
	("minecraft:cold_ocean", 0.5),
	("minecraft:crimson_forest", 2.0),
	("minecraft:dappled_forest", 0.6),
	("minecraft:dark_forest", 0.7),
	("minecraft:deep_cold_ocean", 0.5),
	("minecraft:deep_dark", 0.8),
	("minecraft:deep_frozen_ocean", 0.5),
	("minecraft:deep_lukewarm_ocean", 0.5),
	("minecraft:deep_ocean", 0.5),
	("minecraft:desert", 2.0),
	("minecraft:dripstone_caves", 0.8),
	("minecraft:end_barrens", 0.5),
	("minecraft:end_highlands", 0.5),
	("minecraft:end_midlands", 0.5),
	("minecraft:eroded_badlands", 2.0),
	("minecraft:flower_forest", 0.7),
	("minecraft:forest", 0.7),
	("minecraft:frozen_ocean", 0.0),
	("minecraft:frozen_peaks", -0.7),
	("minecraft:frozen_river", 0.0),
	("minecraft:grove", -0.2),
	("minecraft:ice_spikes", 0.0),
	("minecraft:jagged_peaks", -0.7),
	("minecraft:jungle", 0.95),
	("minecraft:lukewarm_ocean", 0.5),
	("minecraft:lush_caves", 0.5),
	("minecraft:mangrove_swamp", 0.8),
	("minecraft:meadow", 0.5),
	("minecraft:mushroom_fields", 0.9),
	("minecraft:nether_wastes", 2.0),
	("minecraft:ocean", 0.5),
	("minecraft:old_growth_birch_forest", 0.6),
	("minecraft:old_growth_pine_taiga", 0.3),
	("minecraft:old_growth_spruce_taiga", 0.25),
	("minecraft:pale_garden", 0.7),
	("minecraft:plains", 0.8),
	("minecraft:river", 0.5),
	("minecraft:savanna", 2.0),
	("minecraft:savanna_plateau", 2.0),
	("minecraft:small_end_islands", 0.5),
	("minecraft:snowy_beach", 0.05),
	("minecraft:snowy_plains", 0.0),
	("minecraft:snowy_slopes", -0.3),
	("minecraft:snowy_taiga", -0.5),
	("minecraft:soul_sand_valley", 2.0),
	("minecraft:sparse_jungle", 0.95),
	("minecraft:stony_peaks", 1.0),
	("minecraft:stony_shore", 0.2),
	("minecraft:sulfur_caves", 0.8),
	("minecraft:sunflower_plains", 0.8),
	("minecraft:swamp", 0.8),
	("minecraft:taiga", 0.25),
	("minecraft:the_end", 0.5),
	("minecraft:the_void", 0.5),
	("minecraft:warm_ocean", 0.5),
	("minecraft:warped_forest", 2.0),
	("minecraft:windswept_forest", 0.2),
	("minecraft:windswept_gravelly_hills", 0.2),
	("minecraft:windswept_hills", 0.2),
	("minecraft:windswept_savanna", 2.0),
	("minecraft:wooded_badlands", 2.0),
];

/// The static noises of `Biome`: `TEMPERATURE_NOISE`, `FROZEN_TEMPERATURE_NOISE`, and
/// `BIOME_INFO_NOISE`.
struct BiomeNoises {
	temperature: SimplexNoise,
	/// The layers of the `NoiseStack`: the noise, its frequency, and its amplitude.
	frozen_temperature: Vec<(SimplexNoise, f64, f32)>,
	biome_info: SimplexNoise,
}

/// `Biome.BIOME_INFO_NOISE.getValue(x, z, false)`.
pub fn biome_info_noise(x: f64, z: f64) -> f64 {
	biome_noises().biome_info.get(x, z) as f64
}

fn biome_noises() -> &'static BiomeNoises {
	static NOISES: OnceLock<BiomeNoises> = OnceLock::new();
	NOISES.get_or_init(|| {
		let legacy = |seed: i64| WorldgenRandom::new(Random::Legacy(LegacyRandom::new(seed)));
		let mut frozen = legacy(3456);
		let frozen_temperature = [(1.0, 0.14285715f32), (0.5, 0.2857143), (0.25, 0.5714286)]
			.into_iter()
			.map(|(frequency, amplitude)| (SimplexNoise::new(&mut frozen, true), frequency, amplitude))
			.collect();
		BiomeNoises {
			temperature: SimplexNoise::new(&mut legacy(1234), true),
			frozen_temperature,
			biome_info: SimplexNoise::new(&mut legacy(2345), true),
		}
	})
}

/// `Biome.TemperatureModifier.FROZEN.modifyTemperature`.
fn frozen_temperature(x: i32, z: i32, temperature: f32) -> f32 {
	let noises = biome_noises();
	let mut frozen = 0.0f32;
	for (noise, frequency, amplitude) in &noises.frozen_temperature {
		frozen += amplitude * noise.get(x as f64 * 0.05 * frequency, z as f64 * 0.05 * frequency);
	}
	let frozen = (frozen * 7.0) as f64;
	let info = noises.biome_info.get(x as f64 * 0.2, z as f64 * 0.2) as f64;
	if frozen + info < 0.3 {
		let info = noises.biome_info.get(x as f64 * 0.09, z as f64 * 0.09) as f64;
		if info < 0.8 {
			return 0.2;
		}
	}
	temperature
}

/// `Biome.getTemperature` (`getHeightAdjustedTemperature`) of a vanilla biome at a block, or
/// `None` for an unknown biome.
pub fn biome_temperature(biome: &str, x: i32, y: i32, z: i32, sea_level: i32) -> Option<f32> {
	let (_, base) = BIOME_TEMPERATURES.iter().find(|(name, _)| *name == biome)?;
	let frozen = biome == "minecraft:frozen_ocean" || biome == "minecraft:deep_frozen_ocean";
	let temperature = if frozen {
		frozen_temperature(x, z, *base)
	} else {
		*base
	};
	let snow_line = sea_level + 17;
	if y > snow_line {
		let noise = biome_noises().temperature.get((x as f32 / 8.0) as f64, (z as f32 / 8.0) as f64) * 8.0;
		return Some(temperature - (noise + y as f32 - snow_line as f32) * 0.05 / 40.0);
	}
	Some(temperature)
}

/// `Biome.coldEnoughToSnow`.
pub(crate) fn cold_enough_to_snow(biome: &str, x: i32, y: i32, z: i32, sea_level: i32) -> bool {
	!biome_temperature(biome, x, y, z, sea_level).is_some_and(|t| t >= 0.15)
}

/// `Mth.map` in `double`.
fn map(value: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
	let alpha = (value - from_min) / (from_max - from_min);
	to_min + alpha * (to_max - to_min)
}

/// `Math.round(float)`.
fn round_float(value: f32) -> i32 {
	(value as f64 + 0.5).floor() as i32
}

/// The state of a block name, or air if the name is not a block.
fn block_state(name: &str) -> i32 {
	default_state(name).unwrap_or(sandstone::protocol::game::world::block_states::AIR)
}

/// The noise settings that a `MaterialSystem` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceSettings {
	/// The key of the material rule (`material_rule` of the noise settings).
	pub rule: &'static str,
	pub default_block: i32,
	pub sea_level: i32,
	/// The `WorldGenerationContext` of the vertical anchors: the generation starts at `min_y` and
	/// is `height` blocks high.
	pub min_y: i32,
	pub height: i32,
	/// The eroded badlands pillars and the frozen ocean icebergs. Only the overworld biomes use them.
	pub overworld_extensions: bool,
}

impl SurfaceSettings {
	/// The noise settings `minecraft:overworld`.
	pub const OVERWORLD: Self = Self {
		rule: material::OVERWORLD,
		default_block: sandstone::protocol::game::world::block_states::STONE,
		sea_level: 63,
		min_y: -64,
		height: 384,
		overworld_extensions: true,
	};

	/// The noise settings `minecraft:nether` in a generation context of `min_y` and `height`.
	pub const fn nether(min_y: i32, height: i32) -> Self {
		Self {
			rule: material::NETHER,
			default_block: sandstone::protocol::game::world::block_states::NETHERRACK,
			sea_level: super::nether::SEA_LEVEL,
			min_y,
			height,
			overworld_extensions: false,
		}
	}
}

/// `MaterialSystem`: the surface stage of one world seed.
pub struct MaterialSystem {
	default_block: i32,
	overworld_extensions: bool,
	sea_level: i32,
	/// The `WorldGenerationContext`: the generation starts at `min_y` and is `height` high.
	min_y: i32,
	height: i32,
	/// `preliminarySurfaceFunction` (the `chunk_surface_level` of the router).
	chunk_surface_level: Arc<Sampler>,
	/// `noiseRandom`: `RandomState.random`.
	random: PositionalRandom,
	seeds: GenerationSeeds,
	clay_bands: [i32; 192],
	clay_bands_offset: NoiseStack,
	surface: NoiseStack,
	surface_secondary: NoiseStack,
	badlands_pillar: NoiseStack,
	badlands_pillar_roof: NoiseStack,
	badlands_surface: NoiseStack,
	iceberg_pillar: NoiseStack,
	iceberg_pillar_roof: NoiseStack,
	iceberg_surface: NoiseStack,
	/// The noises of the noise threshold conditions (`getOrCreateNoise`).
	rule_noises: HashMap<&'static str, NoiseStack>,
	/// The density functions of the ore vein rules, compiled with the router.
	densities: HashMap<&'static str, Arc<Sampler>>,
	/// The material rule of the noise settings.
	rule: MaterialRule,
	/// The block states of the rules and of the system.
	states: HashMap<&'static str, i32>,
}

/// The states of `MaterialSystem`.
struct SystemStates {
	white_terracotta: i32,
	orange_terracotta: i32,
	terracotta: i32,
	yellow_terracotta: i32,
	brown_terracotta: i32,
	red_terracotta: i32,
	light_gray_terracotta: i32,
}

impl SystemStates {
	fn get() -> Self {
		Self {
			white_terracotta: block_state("minecraft:white_terracotta"),
			orange_terracotta: block_state("minecraft:orange_terracotta"),
			terracotta: block_state("minecraft:terracotta"),
			yellow_terracotta: block_state("minecraft:yellow_terracotta"),
			brown_terracotta: block_state("minecraft:brown_terracotta"),
			red_terracotta: block_state("minecraft:red_terracotta"),
			light_gray_terracotta: block_state("minecraft:light_gray_terracotta"),
		}
	}
}

/// `MaterialSystem.generateBands`.
fn generate_bands(random: &mut impl RandomSource) -> [i32; 192] {
	let s = SystemStates::get();
	let mut bands = [s.terracotta; 192];
	let len = bands.len() as i32;
	let mut i = 0;
	while i < len {
		i += random.next_int_bounded(5) + 1;
		if i < len {
			bands[i as usize] = s.orange_terracotta;
		}
		i += 1;
	}
	make_bands(random, &mut bands, 1, s.yellow_terracotta);
	make_bands(random, &mut bands, 2, s.brown_terracotta);
	make_bands(random, &mut bands, 1, s.red_terracotta);
	let white_count = random.next_int_between_inclusive(9, 15);
	let mut count = 0;
	let mut start = 0;
	while count < white_count && start < len {
		bands[start as usize] = s.white_terracotta;
		if start - 1 > 0 && random.next_bool() {
			bands[(start - 1) as usize] = s.light_gray_terracotta;
		}
		if start + 1 < len && random.next_bool() {
			bands[(start + 1) as usize] = s.light_gray_terracotta;
		}
		count += 1;
		start += random.next_int_bounded(16) + 4;
	}
	bands
}

/// `MaterialSystem.makeBands`.
fn make_bands(random: &mut impl RandomSource, bands: &mut [i32; 192], base_width: i32, state: i32) {
	let len = bands.len() as i32;
	let count = random.next_int_between_inclusive(6, 15);
	for _ in 0..count {
		let width = base_width + random.next_int_bounded(3);
		let start = random.next_int_bounded(len);
		let mut j = 0;
		while start + j < len && j < width {
			bands[(start + j) as usize] = state;
			j += 1;
		}
	}
}

/// Each noise key and density function key that a rule uses (through its references).
fn collect_inputs(rule: &MaterialRule, noises: &mut Vec<&'static str>, densities: &mut Vec<&'static str>) {
	fn condition(c: &MaterialCondition, noises: &mut Vec<&'static str>) {
		match c {
			MaterialCondition::Reference(key) => {
				if let Some(c) = material::registry().condition(key) {
					condition(c, noises);
				}
			}
			MaterialCondition::NoiseThreshold {
				noise,
				..
			} => noises.push(noise),
			MaterialCondition::Not(inner) => condition(inner, noises),
			_ => {}
		}
	}
	match rule {
		MaterialRule::Reference(key) => {
			if let Some(r) = material::registry().rule(key) {
				collect_inputs(r, noises, densities);
			}
		}
		MaterialRule::Sequence(rules) => rules.iter().for_each(|r| collect_inputs(r, noises, densities)),
		MaterialRule::Condition(c, r) => {
			condition(c, noises);
			collect_inputs(r, noises, densities);
		}
		MaterialRule::OreVein(vein) => densities.extend([vein.density, vein.richness, vein.filler_gap]),
		MaterialRule::Block(_) | MaterialRule::Bandlands => {}
	}
}

/// Each block name that a rule uses (through its references).
fn collect_blocks(rule: &MaterialRule, out: &mut Vec<&'static str>) {
	match rule {
		MaterialRule::Reference(key) => {
			if let Some(r) = material::registry().rule(key) {
				collect_blocks(r, out);
			}
		}
		MaterialRule::Sequence(rules) => rules.iter().for_each(|r| collect_blocks(r, out)),
		MaterialRule::Condition(_, r) => collect_blocks(r, out),
		MaterialRule::Block(name) => out.push(name),
		MaterialRule::OreVein(vein) => out.extend([vein.ore_block, vein.raw_ore_block, vein.filler_block]),
		MaterialRule::Bandlands => {}
	}
}

/// A density function of an ore vein rule in one chunk (`MaterialRules.DensityGetter`): the
/// values of the expected volume, or the point path.
enum DensityGetter<'a> {
	Volume(&'a Sampler, Vec<f32>),
	Point(&'a Sampler),
}

/// A compiled condition (`ConditionEvaluator`).
enum Condition<'a> {
	Constant(bool),
	Biome(&'a [&'static str]),
	Noise {
		noise: &'a NoiseStack,
		min: f64,
		max: f64,
		is_3d: bool,
	},
	VerticalGradient {
		true_at_and_below: i32,
		false_at_and_above: i32,
		random: PositionalRandom,
	},
	YAbove {
		y: i32,
		surface_depth_multiplier: i32,
		add_stone_depth: bool,
	},
	Water {
		offset: i32,
		surface_depth_multiplier: i32,
		add_stone_depth: bool,
	},
	Temperature,
	Steep,
	Not(Box<Condition<'a>>),
	Hole,
	AbovePreliminarySurface,
	StoneDepth {
		offset: i32,
		add_surface_depth: bool,
		secondary_depth_range: i32,
		ceiling: bool,
	},
}

/// A compiled rule (`RuleEvaluator`).
enum Rule<'a> {
	Nothing,
	Block(i32),
	Sequence(Vec<Rule<'a>>),
	Condition(Condition<'a>, Box<Rule<'a>>),
	Bandlands,
	OreVein {
		density: DensityGetter<'a>,
		richness: DensityGetter<'a>,
		filler_gap: DensityGetter<'a>,
		random: PositionalRandom,
		ore: i32,
		raw_ore: i32,
		filler: i32,
		raw_ore_chance: f32,
	},
}

/// The `WORLD_SURFACE_WG` heightmap of a chunk while the stages change it: the first Y above the
/// highest block that is not air, for each column. Each change updates it as `Heightmap.update`
/// does in a `ProtoChunk`.
pub(crate) struct SurfaceHeights {
	min_y: i32,
	/// For each column (X * 16 + Z).
	heights: [i32; 256],
}

impl SurfaceHeights {
	/// The heightmap of the blocks of the chunk now.
	pub(crate) fn scan(chunk: &Chunk) -> Self {
		let (min_y, max_y) = (chunk.min_y(), chunk.max_y());
		let mut heights = [min_y; 256];
		for x in 0..16u8 {
			for z in 0..16u8 {
				if let Some(y) = (min_y..=max_y).rev().find(|&y| chunk.block(x, y, z).is_some_and(|b| !is_air(b))) {
					heights[x as usize * 16 + z as usize] = y + 1;
				}
			}
		}
		Self {
			min_y,
			heights,
		}
	}

	/// `ChunkAccess.getHeight(WORLD_SURFACE_WG, x, z)`: the Y of the highest block that is not
	/// air. `x` and `z` are local to the chunk.
	pub(crate) fn height(&self, x: i32, z: i32) -> i32 {
		self.heights[(x * 16 + z) as usize] - 1
	}

	/// `getSurfaceGradientX` and `getSurfaceGradientZ` of `MaterialSystem`.
	pub(crate) fn gradients(&self, x: i32, z: i32) -> (i32, i32) {
		let gradient_x = self.height((x + 1).min(15), z) - self.height((x - 1).max(0), z);
		let gradient_z = self.height(x, (z + 1).min(15)) - self.height(x, (z - 1).max(0));
		(gradient_x, gradient_z)
	}

	/// `Heightmap.update` after the block at `x, y, z` (local to the chunk) became `state`.
	pub(crate) fn update(&mut self, chunk: &Chunk, x: u8, y: i32, z: u8, state: i32) {
		let index = x as usize * 16 + z as usize;
		let first = self.heights[index];
		if y <= first - 2 {
			return;
		}
		if !is_air(state) {
			if y >= first {
				self.heights[index] = y + 1;
			}
		} else if first - 1 == y {
			let found = (self.min_y..y).rev().find(|&below| chunk.block(x, below, z).is_some_and(|b| !is_air(b)));
			self.heights[index] = found.map_or(self.min_y, |b| b + 1);
		}
	}
}

/// The column that the stage builds, from `MaterialSystem.buildSurface`: the blocks of the
/// chunk and its `WORLD_SURFACE_WG` heightmap.
struct Columns<'c> {
	chunk: &'c mut Chunk,
	min_y: i32,
	/// The highest Y of the chunk (`getMaxY`).
	max_y: i32,
	heights: SurfaceHeights,
	post_processing: &'c mut Vec<(u8, i32, u8)>,
}

impl Columns<'_> {
	fn get(&self, x: u8, y: i32, z: u8) -> i32 {
		self.chunk.block(x, y, z).unwrap_or(sandstone::protocol::game::world::block_states::VOID_AIR)
	}

	/// `ChunkAccess.getHeight(WORLD_SURFACE_WG, x, z)`.
	fn height(&self, x: i32, z: i32) -> i32 {
		self.heights.height(x, z)
	}

	/// `BlockColumn.setBlock` of `buildSurface`: set the block if it is in the chunk, update the
	/// heightmap, and mark a fluid for postprocessing.
	fn set(&mut self, x: u8, y: i32, z: u8, state: i32) {
		if y < self.min_y || y > self.max_y {
			return;
		}
		self.chunk.set_block(x, y, z, state);
		self.heights.update(self.chunk, x, y, z, state);
		if has_fluid(state) {
			self.post_processing.push((x, y, z));
		}
	}
}

/// `MaterialRuleContext`: the state of the column and of the block that the rules see.
struct RuleContext<'a, 's> {
	system: &'a MaterialSystem,
	ctx: &'s mut SamplerContext,
	biomes: &'a BiomeZoom,
	expected_volume: DensityVolume,
	preliminary_surface_volume: DensityVolume,
	preliminary_surface_buffer: Option<Vec<f32>>,
	block_x: i32,
	block_z: i32,
	surface_gradient_x: i32,
	surface_gradient_z: i32,
	surface_depth: i32,
	surface_secondary: Option<f64>,
	min_surface_level: Option<i32>,
	block_y: i32,
	water_height: i32,
	stone_depth_below: i32,
	stone_depth_above: i32,
	biome: Option<&'static str>,
}

impl<'a, 's> RuleContext<'a, 's> {
	/// The `MaterialRuleContext` constructor, with `expected` as the expected volume.
	fn new(system: &'a MaterialSystem, ctx: &'s mut SamplerContext, biomes: &'a BiomeZoom, expected: DensityVolume) -> Self {
		Self {
			system,
			ctx,
			biomes,
			expected_volume: expected,
			preliminary_surface_volume: DensityVolume::new(expected.size_x, 1, expected.size_z, expected.min_x, 0, expected.min_z),
			preliminary_surface_buffer: None,
			block_x: 0,
			block_z: 0,
			surface_gradient_x: 0,
			surface_gradient_z: 0,
			surface_depth: 0,
			surface_secondary: None,
			min_surface_level: None,
			block_y: 0,
			water_height: 0,
			stone_depth_below: 0,
			stone_depth_above: 0,
			biome: None,
		}
	}

	/// `updateXZ`.
	fn update_xz(&mut self, x: i32, z: i32, gradient_x: i32, gradient_z: i32) {
		self.block_x = x;
		self.block_z = z;
		self.surface_gradient_x = gradient_x;
		self.surface_gradient_z = gradient_z;
		self.surface_depth = self.system.surface_depth(x, z);
		self.surface_secondary = None;
		self.min_surface_level = None;
	}

	/// `updateY`.
	fn update_y(&mut self, stone_depth_above: i32, stone_depth_below: i32, water_height: i32, y: i32) {
		self.biome = None;
		self.block_y = y;
		self.water_height = water_height;
		self.stone_depth_below = stone_depth_below;
		self.stone_depth_above = stone_depth_above;
	}

	/// `getSurfaceSecondary`.
	fn surface_secondary(&mut self) -> f64 {
		*self
			.surface_secondary
			.get_or_insert_with(|| self.system.surface_secondary.get(self.block_x as f64, 0.0, self.block_z as f64) as f64)
	}

	/// `getBiome`.
	fn biome(&mut self) -> &'static str {
		self.biome.get_or_insert_with(|| self.biomes.biome(self.block_x, self.block_y, self.block_z))
	}

	/// `getMinSurfaceLevel`: the preliminary surface of the column (the volume path in the
	/// chunk), with the surface depth, minus 8.
	fn min_surface_level(&mut self) -> i32 {
		if let Some(level) = self.min_surface_level {
			return level;
		}
		let system = self.system;
		let sampler = &system.chunk_surface_level;
		let value = match self.preliminary_surface_volume.index_of_block(self.block_x, 0, self.block_z) {
			Some(index) => {
				if self.preliminary_surface_buffer.is_none() {
					let mut buffer = vec![0.0f32; self.preliminary_surface_volume.size()];
					sampler.sample_volume(self.ctx, &mut buffer, &self.preliminary_surface_volume);
					self.preliminary_surface_buffer = Some(buffer);
				}
				self.preliminary_surface_buffer.as_ref().map_or(0.0, |b| b[index])
			}
			None => sampler.sample(self.ctx, self.block_x, 0, self.block_z),
		};
		let level = value.floor() as i32 + self.surface_depth - HOW_FAR_BELOW_PRELIMINARY_SURFACE_LEVEL_TO_BUILD_SURFACE;
		self.min_surface_level = Some(level);
		level
	}

	/// `DensityGetter.get` at the block.
	fn density(&mut self, getter: &DensityGetter) -> f32 {
		let (x, y, z) = (self.block_x, self.block_y, self.block_z);
		match getter {
			DensityGetter::Volume(sampler, buffer) => match self.expected_volume.index_of_block(x, y, z) {
				Some(index) => buffer[index],
				None => sampler.sample(self.ctx, x, y, z),
			},
			DensityGetter::Point(sampler) => sampler.sample(self.ctx, x, y, z),
		}
	}

	/// `ConditionEvaluator.test`.
	fn test(&mut self, condition: &Condition) -> bool {
		match condition {
			Condition::Constant(value) => *value,
			Condition::Biome(biomes) => {
				let biome = self.biome();
				biomes.contains(&biome)
			}
			Condition::Noise {
				noise,
				min,
				max,
				is_3d,
			} => {
				let y = if *is_3d {
					self.block_y as f64
				} else {
					0.0
				};
				let value = noise.get(self.block_x as f64, y, self.block_z as f64) as f64;
				value >= *min && value <= *max
			}
			Condition::VerticalGradient {
				true_at_and_below,
				false_at_and_above,
				random,
			} => {
				let y = self.block_y;
				if y <= *true_at_and_below {
					return true;
				}
				if y >= *false_at_and_above {
					return false;
				}
				let chance = map(y as f64, *true_at_and_below as f64, *false_at_and_above as f64, 1.0, 0.0);
				(random.at(self.block_x, y, self.block_z).next_float() as f64) < chance
			}
			Condition::YAbove {
				y,
				surface_depth_multiplier,
				add_stone_depth,
			} => {
				let stone = if *add_stone_depth {
					self.stone_depth_above
				} else {
					0
				};
				self.block_y + stone >= y + self.surface_depth * surface_depth_multiplier
			}
			Condition::Water {
				offset,
				surface_depth_multiplier,
				add_stone_depth,
			} => {
				if self.water_height == i32::MIN {
					return true;
				}
				let stone = if *add_stone_depth {
					self.stone_depth_above
				} else {
					0
				};
				self.block_y + stone >= self.water_height + offset + self.surface_depth * surface_depth_multiplier
			}
			Condition::Temperature => {
				let biome = self.biome();
				cold_enough_to_snow(biome, self.block_x, self.block_y, self.block_z, self.system.sea_level)
			}
			Condition::Steep => self.surface_gradient_x <= -4 || self.surface_gradient_z >= 4,
			Condition::Not(inner) => !self.test(inner),
			Condition::Hole => self.surface_depth <= 0,
			Condition::AbovePreliminarySurface => self.block_y >= self.min_surface_level(),
			Condition::StoneDepth {
				offset,
				add_surface_depth,
				secondary_depth_range,
				ceiling,
			} => {
				let depth = if *ceiling {
					self.stone_depth_below
				} else {
					self.stone_depth_above
				};
				let surface_depth = if *add_surface_depth {
					self.surface_depth
				} else {
					0
				};
				let secondary = if *secondary_depth_range == 0 {
					0
				} else {
					map(self.surface_secondary(), -1.0, 1.0, 0.0, *secondary_depth_range as f64) as i32
				};
				depth <= 1 + offset + surface_depth + secondary
			}
		}
	}

	/// `RuleEvaluator.tryApply`.
	fn try_apply(&mut self, rule: &Rule) -> Option<i32> {
		match rule {
			Rule::Nothing => None,
			Rule::Block(state) => Some(*state),
			Rule::Sequence(rules) => rules.iter().find_map(|r| self.try_apply(r)),
			Rule::Condition(condition, then) => {
				if self.test(condition) {
					self.try_apply(then)
				} else {
					None
				}
			}
			Rule::Bandlands => Some(self.system.band(self.block_x, self.block_y, self.block_z)),
			Rule::OreVein {
				density,
				richness,
				filler_gap,
				random,
				ore,
				raw_ore,
				filler,
				raw_ore_chance,
			} => {
				let value = self.density(density);
				if value <= 0.0 {
					return None;
				}
				let mut random = random.at(self.block_x, self.block_y, self.block_z);
				if random.next_float() > value {
					return None;
				}
				let richness = self.density(richness);
				if random.next_float() < richness && self.density(filler_gap) < 0.0 {
					return Some(if random.next_float() < *raw_ore_chance {
						*raw_ore
					} else {
						*ore
					});
				}
				Some(*filler)
			}
		}
	}
}

impl MaterialSystem {
	/// The surface stage of the overworld noise settings (`material_rule` `minecraft:overworld`,
	/// default block stone, sea level 63, the generation from Y -64 and 384 high), with the
	/// samplers of `noise`.
	pub fn overworld(noise: &mut OverworldNoise) -> Self {
		let router = noise.router.clone();
		let seeds = noise.seeds();
		Self::new(SurfaceSettings::OVERWORLD, seeds, &router, |function| noise.sampler(function))
	}

	/// The surface stage of the Nether noise settings with the samplers of `compiler`. `settings`
	/// is `SurfaceSettings::nether` with the generation context of the dimension.
	pub fn nether(settings: SurfaceSettings, compiler: &mut Compiler, router: &NoiseRouter) -> Self {
		let seeds = compiler.seeds();
		Self::new(settings, seeds, router, |function| compiler.sampler(function))
	}

	/// The `MaterialSystem` of `settings`. `sampler` compiles the router functions and the
	/// density functions of the ore vein rules.
	fn new(settings: SurfaceSettings, seeds: GenerationSeeds, router: &NoiseRouter, mut sampler: impl FnMut(&DensityFunction) -> Arc<Sampler>) -> Self {
		let chunk_surface_level = sampler(&router.chunk_surface_level);
		let rule = MaterialRule::Reference(settings.rule);
		let (mut noise_keys, mut density_keys) = (Vec::new(), Vec::new());
		collect_inputs(&rule, &mut noise_keys, &mut density_keys);
		let mut densities = HashMap::new();
		for key in density_keys {
			if !densities.contains_key(key) {
				densities.insert(key, sampler(&super::density::reference(key)));
			}
		}
		let instantiate = |key: &str| noises::by_key(key).map(|n| n.instantiate(&seeds)).unwrap_or_default();
		let rule_noises = noise_keys.into_iter().map(|key| (key, instantiate(key))).collect();
		let mut block_names = Vec::new();
		collect_blocks(&rule, &mut block_names);
		let states = block_names.into_iter().map(|name| (name, block_state(name))).collect();
		let random = seeds.root();
		Self {
			default_block: settings.default_block,
			overworld_extensions: settings.overworld_extensions,
			sea_level: settings.sea_level,
			min_y: settings.min_y,
			height: settings.height,
			chunk_surface_level,
			random,
			clay_bands: generate_bands(&mut random.from_hash_of("minecraft:clay_bands")),
			clay_bands_offset: instantiate(noises::CLAY_BANDS_OFFSET.key),
			surface: instantiate(noises::SURFACE.key),
			surface_secondary: instantiate(noises::SURFACE_SECONDARY.key),
			badlands_pillar: instantiate(noises::BADLANDS_PILLAR.key),
			badlands_pillar_roof: instantiate(noises::BADLANDS_PILLAR_ROOF.key),
			badlands_surface: instantiate(noises::BADLANDS_SURFACE.key),
			iceberg_pillar: instantiate(noises::ICEBERG_PILLAR.key),
			iceberg_pillar_roof: instantiate(noises::ICEBERG_PILLAR_ROOF.key),
			iceberg_surface: instantiate(noises::ICEBERG_SURFACE.key),
			rule_noises,
			densities,
			rule,
			states,
			seeds,
		}
	}

	/// `getSurfaceDepth`.
	fn surface_depth(&self, x: i32, z: i32) -> i32 {
		let noise = self.surface.get(x as f64, 0.0, z as f64) as f64;
		(noise * 2.75 + 3.0 + self.random.at(x, 0, z).next_double() * 0.25) as i32
	}

	/// `getBand`: the clay band at a block.
	fn band(&self, x: i32, y: i32, z: i32) -> i32 {
		let offset = round_float(self.clay_bands_offset.get(x as f64, 0.0, z as f64) * 4.0);
		let len = self.clay_bands.len() as i32;
		self.clay_bands[(y + offset + len).rem_euclid(len) as usize]
	}

	/// `isStone`: not air and no fluid.
	fn is_stone(state: i32) -> bool {
		!is_air(state) && !has_fluid(state)
	}

	/// `MaterialCondition.compile`.
	fn compile_condition<'a>(&'a self, condition: &'a MaterialCondition) -> Condition<'a> {
		match condition {
			MaterialCondition::Reference(key) => match material::registry().condition(key) {
				Some(c) => self.compile_condition(c),
				None => Condition::Constant(false),
			},
			MaterialCondition::Biome(biomes) => Condition::Biome(biomes),
			MaterialCondition::NoiseThreshold {
				noise,
				min,
				max,
				is_3d,
			} => match self.rule_noises.get(noise) {
				Some(noise) => Condition::Noise {
					noise,
					min: *min,
					max: *max,
					is_3d: *is_3d,
				},
				None => Condition::Constant(false),
			},
			MaterialCondition::VerticalGradient {
				random_name,
				true_at_and_below,
				false_at_and_above,
			} => Condition::VerticalGradient {
				true_at_and_below: true_at_and_below.resolve(self.min_y, self.height),
				false_at_and_above: false_at_and_above.resolve(self.min_y, self.height),
				random: self.seeds.positional(random_name),
			},
			MaterialCondition::YAbove {
				anchor,
				surface_depth_multiplier,
				add_stone_depth,
			} => Condition::YAbove {
				y: anchor.resolve(self.min_y, self.height),
				surface_depth_multiplier: *surface_depth_multiplier,
				add_stone_depth: *add_stone_depth,
			},
			MaterialCondition::Water {
				offset,
				surface_depth_multiplier,
				add_stone_depth,
			} => Condition::Water {
				offset: *offset,
				surface_depth_multiplier: *surface_depth_multiplier,
				add_stone_depth: *add_stone_depth,
			},
			MaterialCondition::Temperature => Condition::Temperature,
			MaterialCondition::Steep => Condition::Steep,
			MaterialCondition::Not(inner) => Condition::Not(Box::new(self.compile_condition(inner))),
			MaterialCondition::Hole => Condition::Hole,
			MaterialCondition::AbovePreliminarySurface => Condition::AbovePreliminarySurface,
			MaterialCondition::StoneDepth {
				offset,
				add_surface_depth,
				secondary_depth_range,
				surface_type,
			} => Condition::StoneDepth {
				offset: *offset,
				add_surface_depth: *add_surface_depth,
				secondary_depth_range: *secondary_depth_range,
				ceiling: *surface_type == CaveSurface::Ceiling,
			},
		}
	}

	/// `MaterialRule.compile`, in the vanilla order (a condition before its rule, and the
	/// rules of a sequence in order), because the ore veins sample their volumes here.
	fn compile_rule<'a>(&'a self, rule: &'a MaterialRule, ctx: &mut SamplerContext, expected: &DensityVolume) -> Rule<'a> {
		match rule {
			MaterialRule::Reference(key) => match material::registry().rule(key) {
				Some(r) => self.compile_rule(r, ctx, expected),
				None => Rule::Nothing,
			},
			MaterialRule::Block(name) => Rule::Block(self.states.get(name).copied().unwrap_or_else(|| block_state(name))),
			MaterialRule::Sequence(rules) => {
				if let [only] = rules.as_slice() {
					return self.compile_rule(only, ctx, expected);
				}
				Rule::Sequence(rules.iter().map(|r| self.compile_rule(r, ctx, expected)).collect())
			}
			MaterialRule::Condition(condition, then) => {
				let condition = self.compile_condition(condition);
				Rule::Condition(condition, Box::new(self.compile_rule(then, ctx, expected)))
			}
			MaterialRule::Bandlands => Rule::Bandlands,
			MaterialRule::OreVein(vein) => self.compile_ore_vein(vein, ctx, expected).unwrap_or(Rule::Nothing),
		}
	}

	/// `OreVeinRule.compile`: the density and the richness in the expected volume, and the gap
	/// with the point path.
	fn compile_ore_vein<'a>(&'a self, vein: &OreVein, ctx: &mut SamplerContext, expected: &DensityVolume) -> Option<Rule<'a>> {
		let volume = |sampler: &'a Sampler, ctx: &mut SamplerContext| {
			let mut buffer = vec![0.0f32; expected.size()];
			sampler.sample_volume(ctx, &mut buffer, expected);
			DensityGetter::Volume(sampler, buffer)
		};
		let density = volume(self.densities.get(vein.density)?, ctx);
		let richness = volume(self.densities.get(vein.richness)?, ctx);
		let filler_gap = DensityGetter::Point(self.densities.get(vein.filler_gap)?);
		let state = |name: &str| self.states.get(name).copied().unwrap_or_else(|| block_state(name));
		Some(Rule::OreVein {
			density,
			richness,
			filler_gap,
			random: self.seeds.positional("minecraft:ore"),
			ore: state(vein.ore_block),
			raw_ore: state(vein.raw_ore_block),
			filler: state(vein.filler_block),
			raw_ore_chance: vein.raw_ore_chance,
		})
	}

	/// `MaterialSystem.buildSurface` for a chunk after its noise fill. `ctx` is the caching
	/// context of the fill, and `noise_volume` its volume (`NoiseChunk.volume`). The fluids that
	/// the rules place are added to `post_processing` (local X, world Y, local Z).
	///
	/// The result is the `WORLD_SURFACE_WG` heightmap after the stage.
	pub(crate) fn build_surface(&self, chunk: &mut Chunk, ctx: &mut SamplerContext, noise_volume: &DensityVolume, biomes: &BiomeZoom, post_processing: &mut Vec<(u8, i32, u8)>) -> SurfaceHeights {
		let pos = chunk.pos();
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		let (min_y, max_y) = (chunk.min_y(), chunk.max_y());

		// The highest section that is not only air (`getHighestFilledSectionIndex`).
		let sections = chunk.sections();
		let top = match sections.iter().rposition(|s| !s.is_empty()) {
			Some(index) => (min_y >> 4) + index as i32,
			None => (min_y >> 4) - 1,
		} * 16
			+ 15;
		let expected = DensityVolume::new(
			noise_volume.size_x,
			(top - noise_volume.min_y + 1).max(1),
			noise_volume.size_z,
			noise_volume.min_x,
			noise_volume.min_y,
			noise_volume.min_z,
		);
		let heights = SurfaceHeights::scan(chunk);

		let rule = self.compile_rule(&self.rule, ctx, &expected);
		let mut context = RuleContext::new(self, ctx, biomes, expected);
		let mut columns = Columns {
			chunk,
			min_y,
			max_y,
			heights,
			post_processing,
		};

		for x in 0..16 {
			for z in 0..16 {
				let (block_x, block_z) = (min_x + x, min_z + z);
				let start_height = columns.height(x, z) + 1;
				let biome = biomes.biome(block_x, start_height, block_z);
				if self.overworld_extensions && biome == "minecraft:eroded_badlands" {
					self.eroded_badlands_extension(&mut columns, x as u8, z as u8, block_x, block_z, start_height);
				}
				let height = columns.height(x, z) + 1;
				let (gradient_x, gradient_z) = columns.heights.gradients(x, z);
				context.update_xz(block_x, block_z, gradient_x, gradient_z);

				let mut stone_above = 0;
				let mut water_height = i32::MIN;
				let mut next_ceiling_stone_y = i32::MAX;
				for y in (min_y..=height).rev() {
					let state = columns.get(x as u8, y, z as u8);
					if is_air(state) {
						stone_above = 0;
						water_height = i32::MIN;
						continue;
					}
					if has_fluid(state) {
						if water_height == i32::MIN {
							water_height = y + 1;
						}
						continue;
					}
					if next_ceiling_stone_y >= y {
						next_ceiling_stone_y = WAY_BELOW_MIN_Y;
						for below in (min_y - 1..y).rev() {
							if !Self::is_stone(columns.get(x as u8, below, z as u8)) {
								next_ceiling_stone_y = below + 1;
								break;
							}
						}
					}
					stone_above += 1;
					let stone_below = y - next_ceiling_stone_y + 1;
					context.update_y(stone_above, stone_below, water_height, y);
					if y < min_y || y > max_y {
						continue;
					}
					if let Some(state) = context.try_apply(&rule) {
						columns.set(x as u8, y, z as u8, state);
					}
				}

				if self.overworld_extensions && (biome == "minecraft:frozen_ocean" || biome == "minecraft:deep_frozen_ocean") {
					let min_surface_level = context.min_surface_level();
					self.frozen_ocean_extension(min_surface_level, biome, &mut columns, x as u8, z as u8, block_x, block_z, start_height);
				}
			}
		}
		columns.heights
	}

	/// `MaterialSystem.topMaterial`: the material rule at one block, in a context of one block.
	/// The carvers use it for the dirt under carved grass.
	///
	/// The rule compiles again for each call, with a 1 x 1 x 1 expected volume at the block, as
	/// in vanilla (the ore veins sample their volumes in `ctx`). The stone depths are 1, and the
	/// water height is the Y above the block if `under_fluid` is true. The surface gradients come
	/// from `heights`. `x`, `y`, and `z` are world coordinates.
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn top_material(&self, ctx: &mut SamplerContext, biomes: &BiomeZoom, heights: &SurfaceHeights, x: i32, y: i32, z: i32, under_fluid: bool) -> Option<i32> {
		let expected = DensityVolume::new(1, 1, 1, x, y, z);
		let rule = self.compile_rule(&self.rule, ctx, &expected);
		let (gradient_x, gradient_z) = heights.gradients(x & 15, z & 15);
		let mut context = RuleContext::new(self, ctx, biomes, expected);
		context.update_xz(x, z, gradient_x, gradient_z);
		let water_height = if under_fluid {
			y + 1
		} else {
			i32::MIN
		};
		context.update_y(1, 1, water_height, y);
		context.try_apply(&rule)
	}

	/// `erodedBadlandsExtension`: a stone pillar of the eroded badlands.
	fn eroded_badlands_extension(&self, columns: &mut Columns, x: u8, z: u8, block_x: i32, block_z: i32, start_height: i32) {
		let (bx, bz) = (block_x as f64, block_z as f64);
		let surface = (self.badlands_surface.get(bx, 0.0, bz) as f64 * 8.25).abs();
		let pillar = (self.badlands_pillar.get(bx * 0.2, 0.0, bz * 0.2) * 15.0) as f64;
		let pillar_height = surface.min(pillar);
		if pillar_height <= 0.0 {
			return;
		}
		let roof = (self.badlands_pillar_roof.get(bx * 0.75, 0.0, bz * 0.75) as f64 * 1.5).abs();
		let top = 64.0 + (pillar_height * pillar_height * 2.5).min((roof * 50.0).ceil() + 24.0);
		let top_y = top.floor() as i32;
		if start_height > top_y {
			return;
		}
		for y in (columns.min_y..=top_y).rev() {
			let state = columns.get(x, y, z);
			if state == self.default_block {
				break;
			}
			if is_water(state) {
				return;
			}
		}
		let mut y = top_y;
		while y >= columns.min_y && is_air(columns.get(x, y, z)) {
			columns.set(x, y, z, self.default_block);
			y -= 1;
		}
	}

	/// `frozenOceanExtension`: an iceberg of the frozen oceans.
	#[allow(clippy::too_many_arguments)]
	fn frozen_ocean_extension(&self, min_surface_level: i32, biome: &str, columns: &mut Columns, x: u8, z: u8, block_x: i32, block_z: i32, start_height: i32) {
		let (bx, bz) = (block_x as f64, block_z as f64);
		let surface = (self.iceberg_surface.get(bx, 0.0, bz) as f64 * 8.25).abs();
		let pillar = (self.iceberg_pillar.get(bx * 1.28, 0.0, bz * 1.28) * 15.0) as f64;
		let pillar_height = surface.min(pillar);
		if pillar_height <= 1.8 {
			return;
		}
		let roof = (self.iceberg_pillar_roof.get(bx * 1.17, 0.0, bz * 1.17) as f64 * 1.5).abs();
		let mut top = (pillar_height * pillar_height * 1.2).min((roof * 40.0).ceil() + 14.0);
		let sea_level = self.sea_level;
		if biome_temperature(biome, block_x, sea_level, block_z, sea_level).is_some_and(|t| t > 0.1) {
			top -= 2.0;
		}
		if top <= 2.0 {
			return;
		}
		let bottom = sea_level as f64 - top - 7.0;
		top += sea_level as f64;
		let mut random = self.random.at(block_x, 0, block_z);
		let max_snow_blocks = 2 + random.next_int_bounded(4);
		let min_snow_y = sea_level + 18 + random.next_int_bounded(10);
		let mut snow_blocks = 0;
		let mut y = start_height.max(top as i32 + 1);
		while y >= min_surface_level {
			let state = columns.get(x, y, z);
			let place = (is_air(state) && y < top as i32 && random.next_double() > 0.01) || (is_water(state) && y > bottom as i32 && y < sea_level && random.next_double() > 0.15);
			if place {
				if snow_blocks <= max_snow_blocks && y > min_snow_y {
					columns.set(x, y, z, self.states_or("minecraft:snow_block"));
					snow_blocks += 1;
				} else {
					columns.set(x, y, z, self.states_or("minecraft:packed_ice"));
				}
			}
			y -= 1;
		}
	}

	fn states_or(&self, name: &'static str) -> i32 {
		self.states.get(name).copied().unwrap_or_else(|| block_state(name))
	}
}

/// True for each state of the water block (`is(Blocks.WATER)`).
/// `scaffolding::instance::block::is_fluid` (water, lava, or a waterlogged block) from a table of
/// all states, made once. The surface stage asks it for each block.
fn has_fluid(state: i32) -> bool {
	static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
	let table = TABLE.get_or_init(|| {
		let count = sandstone::protocol::game::world::block_state_table::BLOCKS.last().map_or(0, |b| b.first_id as usize + 1);
		let mut table: Vec<bool> = (0..count as i32).map(scaffolding_core::instance::block::is_fluid).collect();
		// The states of the last block.
		let mut next = count as i32;
		while scaffolding_core::instance::block::is_valid_state(next) {
			table.push(scaffolding_core::instance::block::is_fluid(next));
			next += 1;
		}
		table
	});
	match usize::try_from(state).ok().and_then(|i| table.get(i)) {
		Some(fluid) => *fluid,
		None => scaffolding_core::instance::block::is_fluid(state),
	}
}

fn is_water(state: i32) -> bool {
	block_name(state) == Some("minecraft:water")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn each_rule_block_is_a_block() {
		let mut names = Vec::new();
		collect_blocks(&MaterialRule::Reference(material::OVERWORLD), &mut names);
		assert!(names.len() > 20);
		for name in names {
			assert!(default_state(name).is_some(), "{name}");
		}
		for name in [
			"minecraft:yellow_terracotta",
			"minecraft:brown_terracotta",
			"minecraft:red_terracotta",
			"minecraft:light_gray_terracotta",
		] {
			assert!(default_state(name).is_some(), "{name}");
		}
	}

	#[test]
	fn each_nether_rule_block_is_a_block() {
		let mut names = Vec::new();
		collect_blocks(&MaterialRule::Reference(material::NETHER), &mut names);
		for name in ["minecraft:bedrock", "minecraft:lava", "minecraft:warped_nylium", "minecraft:soul_soil", "minecraft:blackstone"] {
			assert!(names.contains(&name), "{name}");
		}
		for name in names {
			assert!(default_state(name).is_some(), "{name}");
		}
	}

	#[test]
	fn the_biome_zoom_uses_the_nearest_fiddled_quart() {
		// One biome in each chunk, in the order Z, then X: "e" is the center chunk.
		let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
		let mut next = 0;
		let zoom = BiomeZoom::new(1234, ChunkPos::new(0, 0), -64, 384, |_| {
			next += 1;
			vec![names[next - 1]; 16 * 96].into()
		});
		// A block far from the edges is in the center chunk. A block at the low corner can only
		// get the center chunk or the chunks at its low sides.
		assert_eq!(zoom.biome(8, 64, 8), "e");
		assert!(["a", "b", "d", "e"].contains(&zoom.biome(0, 64, 0)));
		assert!(["e", "f", "h", "i"].contains(&zoom.biome(15, 64, 15)));
		// The quart Y is clamped to the chunk.
		assert_eq!(zoom.biome(8, 1000, 8), "e");
	}
}
