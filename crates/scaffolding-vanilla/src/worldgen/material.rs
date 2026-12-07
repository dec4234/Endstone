//! The vanilla 26.3 material rules as code: the rule and condition types of
//! `levelgen.material` (`MaterialRule` and `MaterialCondition`), and the registry entries of
//! `worldgen/material_rule` and `worldgen/material_condition` that the overworld and the Nether
//! use (a port of `VanillaMaterialConditions`, `VanillaMaterialRules`, `OverworldMaterialRules`,
//! and the Nether rule of `VanillaMaterialRules`).
//!
//! In 26.3 the surface rules are registry entries. A rule or a condition can refer to another
//! entry by its key, as a density function can. The data pack JSON is the output of the vanilla
//! builders. `worldgen_reference check-data` compares the JSON of these entries with the data pack.
//!
//! The End rule (`minecraft:end`) is not ported.
//! `surface::MaterialSystem` evaluates the rules.

use super::noises;
use super::router::{ORE_VEIN_COPPER_DENSITY, ORE_VEIN_GAP, ORE_VEIN_IRON_DENSITY, ORE_VEIN_RICHNESS};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// `VerticalAnchor`: a Y that the generation context resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAnchor {
	Absolute(i32),
	AboveBottom(i32),
	BelowTop(i32),
}

impl VerticalAnchor {
	/// `VerticalAnchor.bottom()`.
	pub const BOTTOM: Self = Self::AboveBottom(0);
	/// `VerticalAnchor.top()`.
	pub const TOP: Self = Self::BelowTop(0);

	/// `resolveY` with a `WorldGenerationContext` of `min_y` and `height` (the generation depth).
	pub fn resolve(self, min_y: i32, height: i32) -> i32 {
		match self {
			Self::Absolute(y) => y,
			Self::AboveBottom(offset) => min_y + offset,
			Self::BelowTop(offset) => min_y + height - 1 - offset,
		}
	}

	pub fn to_json(self) -> Value {
		match self {
			Self::Absolute(y) => json!({ "absolute": y }),
			Self::AboveBottom(offset) => json!({ "above_bottom": offset }),
			Self::BelowTop(offset) => json!({ "below_top": offset }),
		}
	}
}

/// `CaveSurface`: the side of the stone that a stone depth condition counts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaveSurface {
	Ceiling,
	Floor,
}

impl CaveSurface {
	fn name(self) -> &'static str {
		match self {
			Self::Ceiling => "ceiling",
			Self::Floor => "floor",
		}
	}
}

/// `MaterialCondition`: a test of the block that the rules are evaluating.
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialCondition {
	/// A reference to a `worldgen/material_condition` entry (`MaterialCondition.HolderHolder`).
	Reference(&'static str),
	/// `BiomeCondition`: the biome at the block is one of these.
	Biome(Vec<&'static str>),
	/// `NoiseThresholdCondition`: the noise at the block (at Y 0 if not `is_3d`) is in
	/// `min..=max`.
	NoiseThreshold { noise: &'static str, min: f64, max: f64, is_3d: bool },
	/// `VerticalGradientCondition`: true at and below one Y, false at and above another Y, and
	/// random between them.
	VerticalGradient {
		random_name: &'static str,
		true_at_and_below: VerticalAnchor,
		false_at_and_above: VerticalAnchor,
	},
	/// `YCondition` (`y_above`).
	YAbove {
		anchor: VerticalAnchor,
		surface_depth_multiplier: i32,
		add_stone_depth: bool,
	},
	/// `WaterCondition`.
	Water { offset: i32, surface_depth_multiplier: i32, add_stone_depth: bool },
	/// `TemperatureCondition`: the biome is cold enough to snow at the block.
	Temperature,
	/// `SteepCondition`.
	Steep,
	/// `NotCondition`.
	Not(Box<MaterialCondition>),
	/// `HoleCondition`: the surface depth of the column is 0 or less.
	Hole,
	/// `AbovePreliminarySurfaceCondition`.
	AbovePreliminarySurface,
	/// `StoneDepthCondition`.
	StoneDepth {
		offset: i32,
		add_surface_depth: bool,
		secondary_depth_range: i32,
		surface_type: CaveSurface,
	},
}

/// The fields of `OreVeinRule`.
#[derive(Debug, Clone, PartialEq)]
pub struct OreVein {
	pub ore_block: &'static str,
	pub raw_ore_block: &'static str,
	pub filler_block: &'static str,
	pub raw_ore_chance: f32,
	/// The density function keys.
	pub density: &'static str,
	pub richness: &'static str,
	pub filler_gap: &'static str,
}

/// `MaterialRule`: the block for a position, or no block.
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialRule {
	/// A reference to a `worldgen/material_rule` entry (`MaterialRule.HolderHolder`).
	Reference(&'static str),
	/// `BlockRule`: the default state of this block.
	Block(&'static str),
	/// `SequenceRule`: the result of the first rule that gives a block.
	Sequence(Vec<MaterialRule>),
	/// `ConditionRule`.
	Condition(MaterialCondition, Box<MaterialRule>),
	/// `BandlandsRule`: the clay band at the block.
	Bandlands,
	/// `OreVeinRule`.
	OreVein(OreVein),
}

impl MaterialCondition {
	pub fn to_json(&self) -> Value {
		match self {
			Self::Reference(key) => json!(key),
			Self::Biome(biomes) => {
				let list = if biomes.len() == 1 {
					json!(biomes[0])
				} else {
					json!(biomes)
				};
				json!({ "type": "minecraft:biome", "biome_is": list })
			}
			Self::NoiseThreshold {
				noise,
				min,
				max,
				is_3d,
			} => {
				let mut value = json!({ "type": "minecraft:noise_threshold", "noise": noise, "min_threshold": min, "max_threshold": max });
				if *is_3d {
					value["is_3d"] = json!(true);
				}
				value
			}
			Self::VerticalGradient {
				random_name,
				true_at_and_below,
				false_at_and_above,
			} => json!({
				"type": "minecraft:vertical_gradient",
				"random_name": random_name,
				"true_at_and_below": true_at_and_below.to_json(),
				"false_at_and_above": false_at_and_above.to_json(),
			}),
			Self::YAbove {
				anchor,
				surface_depth_multiplier,
				add_stone_depth,
			} => json!({
				"type": "minecraft:y_above",
				"anchor": anchor.to_json(),
				"surface_depth_multiplier": surface_depth_multiplier,
				"add_stone_depth": add_stone_depth,
			}),
			Self::Water {
				offset,
				surface_depth_multiplier,
				add_stone_depth,
			} => json!({
				"type": "minecraft:water",
				"offset": offset,
				"surface_depth_multiplier": surface_depth_multiplier,
				"add_stone_depth": add_stone_depth,
			}),
			Self::Temperature => json!({ "type": "minecraft:temperature" }),
			Self::Steep => json!({ "type": "minecraft:steep" }),
			Self::Not(inner) => json!({ "type": "minecraft:not", "invert": inner.to_json() }),
			Self::Hole => json!({ "type": "minecraft:hole" }),
			Self::AbovePreliminarySurface => json!({ "type": "minecraft:above_preliminary_surface" }),
			Self::StoneDepth {
				offset,
				add_surface_depth,
				secondary_depth_range,
				surface_type,
			} => json!({
				"type": "minecraft:stone_depth",
				"offset": offset,
				"add_surface_depth": add_surface_depth,
				"secondary_depth_range": secondary_depth_range,
				"surface_type": surface_type.name(),
			}),
		}
	}
}

/// A `float` as the data pack writes it: the shortest decimal form of the float, not of the
/// double with the same value.
fn float_json(value: f32) -> Value {
	value.to_string().parse::<f64>().map_or(Value::Null, |v| json!(v))
}

impl MaterialRule {
	pub fn to_json(&self) -> Value {
		match self {
			Self::Reference(key) => json!(key),
			Self::Block(name) => json!({ "type": "minecraft:block", "result_state": name }),
			Self::Sequence(rules) => json!({ "type": "minecraft:sequence", "sequence": rules.iter().map(MaterialRule::to_json).collect::<Vec<_>>() }),
			Self::Condition(condition, rule) => json!({ "type": "minecraft:condition", "if_true": condition.to_json(), "then_run": rule.to_json() }),
			Self::Bandlands => json!({ "type": "minecraft:bandlands" }),
			Self::OreVein(vein) => json!({
				"type": "minecraft:ore_vein",
				"ore_block": vein.ore_block,
				"raw_ore_block": vein.raw_ore_block,
				"filler_block": vein.filler_block,
				"raw_ore_chance": float_json(vein.raw_ore_chance),
				"density": vein.density,
				"richness": vein.richness,
				"filler_gap": vein.filler_gap,
			}),
		}
	}
}

/// The registry entries of `worldgen/material_rule` and `worldgen/material_condition`, by key.
#[derive(Debug, Default)]
pub struct MaterialRegistry {
	pub rules: BTreeMap<&'static str, MaterialRule>,
	pub conditions: BTreeMap<&'static str, MaterialCondition>,
}

impl MaterialRegistry {
	/// `BootstrapContext.register`.
	fn register(&mut self, key: &'static str, rule: MaterialRule) {
		self.rules.insert(key, rule);
	}

	/// `MaterialRules.registerAndWrap`: register the rule and give a reference to it.
	fn register_and_wrap(&mut self, key: &'static str, rule: MaterialRule) -> MaterialRule {
		self.register(key, rule);
		MaterialRule::Reference(key)
	}

	fn register_condition(&mut self, key: &'static str, condition: MaterialCondition) {
		self.conditions.insert(key, condition);
	}

	pub fn rule(&self, key: &str) -> Option<&MaterialRule> {
		self.rules.get(key)
	}

	pub fn condition(&self, key: &str) -> Option<&MaterialCondition> {
		self.conditions.get(key)
	}
}

/// The material rules and conditions that this module ports (made once).
pub fn registry() -> &'static MaterialRegistry {
	static REGISTRY: OnceLock<MaterialRegistry> = OnceLock::new();
	REGISTRY.get_or_init(|| {
		let mut r = MaterialRegistry::default();
		vanilla_conditions(&mut r);
		vanilla_rules(&mut r);
		r
	})
}

/// The keys of the material rules that the overworld noise settings use.
pub const OVERWORLD: &str = "minecraft:overworld";
pub const OVERWORLD_CAVES: &str = "minecraft:overworld_caves";
pub const OVERWORLD_FLOATING_ISLANDS: &str = "minecraft:overworld_floating_islands";
pub const BEDROCK_FLOOR: &str = "minecraft:bedrock_floor";
pub const BEDROCK_ROOF: &str = "minecraft:bedrock_roof";
/// The key of the material rule of the Nether noise settings.
pub const NETHER: &str = "minecraft:nether";

// `VanillaMaterialConditions`.
const ON_FLOOR: &str = "minecraft:on_floor";
const UNDER_FLOOR: &str = "minecraft:under_floor";
const DEEP_UNDER_FLOOR: &str = "minecraft:deep_under_floor";
const VERY_DEEP_UNDER_FLOOR: &str = "minecraft:very_deep_under_floor";
const ON_CEILING: &str = "minecraft:on_ceiling";
const UNDER_CEILING: &str = "minecraft:under_ceiling";
const NOT_UNDERWATER: &str = "minecraft:not_underwater";
const NOT_UNDER_DEEP_WATER: &str = "minecraft:not_under_deep_water";

/// `MaterialRules.stoneDepthCheck`.
fn stone_depth_check(offset: i32, add_surface_depth: bool, secondary_depth_range: i32, surface_type: CaveSurface) -> MaterialCondition {
	MaterialCondition::StoneDepth {
		offset,
		add_surface_depth,
		secondary_depth_range,
		surface_type,
	}
}

/// `VanillaMaterialConditions.bootstrap`.
fn vanilla_conditions(r: &mut MaterialRegistry) {
	r.register_condition(ON_FLOOR, stone_depth_check(0, false, 0, CaveSurface::Floor));
	r.register_condition(UNDER_FLOOR, stone_depth_check(0, true, 0, CaveSurface::Floor));
	r.register_condition(DEEP_UNDER_FLOOR, stone_depth_check(0, true, 6, CaveSurface::Floor));
	r.register_condition(VERY_DEEP_UNDER_FLOOR, stone_depth_check(0, true, 30, CaveSurface::Floor));
	r.register_condition(ON_CEILING, stone_depth_check(0, false, 0, CaveSurface::Ceiling));
	r.register_condition(UNDER_CEILING, stone_depth_check(0, true, 0, CaveSurface::Ceiling));
	// `waterBlockCheck(-1, 0)` and `waterStartCheck(-6, -1)`.
	r.register_condition(
		NOT_UNDERWATER,
		MaterialCondition::Water {
			offset: -1,
			surface_depth_multiplier: 0,
			add_stone_depth: false,
		},
	);
	r.register_condition(
		NOT_UNDER_DEEP_WATER,
		MaterialCondition::Water {
			offset: -6,
			surface_depth_multiplier: -1,
			add_stone_depth: true,
		},
	);
}

/// `VanillaMaterialRules.bootstrap` without the End rule.
fn vanilla_rules(r: &mut MaterialRegistry) {
	let bedrock = state("minecraft:bedrock");
	r.register(
		BEDROCK_FLOOR,
		if_true(vertical_gradient("minecraft:bedrock_floor", VerticalAnchor::BOTTOM, VerticalAnchor::AboveBottom(5)), bedrock.clone()),
	);
	r.register(
		BEDROCK_ROOF,
		if_true(not(vertical_gradient("minecraft:bedrock_roof", VerticalAnchor::BelowTop(5), VerticalAnchor::TOP)), bedrock),
	);
	overworld_rules(r);
	r.register(NETHER, nether_rule());
}

/// The Nether rule of `VanillaMaterialRules`, in the order of the data pack entry. The rule reads
/// the 128 blocks of the Nether generation range: the roof anchors are below Y 127.
fn nether_rule() -> MaterialRule {
	let netherrack = || state("minecraft:netherrack");
	let soul_sand = || state("minecraft:soul_sand");
	let gravel = || state("minecraft:gravel");
	let absolute = VerticalAnchor::Absolute;
	// The Y range 30 to 34 at the top of the stone (with the stone depth above).
	let from_30_below_35 = |rule: MaterialRule| if_true(y_start_check(absolute(30), 0), if_true(not(y_start_check(absolute(35), 0)), rule));
	let gravel_patch = || if_true(noise_2d(noises::PATCH.key, -0.012, f64::MAX), from_30_below_35(gravel()));
	let state_selector = || noise_2d(noises::NETHER_STATE_SELECTOR.key, 0.0, f64::MAX);
	let soul_sand_or_soil = || sequence(vec![if_true(state_selector(), soul_sand()), state("minecraft:soul_soil")]);
	let forest_floor = |biome: &'static str, wart: &'static str, nylium: &'static str| {
		if_true(
			is_biome(&[biome]),
			if_true(
				not(noise_2d(noises::NETHERRACK.key, 0.54, f64::MAX)),
				if_true(
					y_block_check(absolute(31), 0),
					sequence(vec![if_true(noise_2d(noises::NETHER_WART.key, 1.17, f64::MAX), state(wart)), state(nylium)]),
				),
			),
		)
	};
	sequence(vec![
		rule(BEDROCK_FLOOR),
		rule(BEDROCK_ROOF),
		if_true(y_block_check(VerticalAnchor::BelowTop(5), 0), netherrack()),
		if_true(
			is_biome(&["minecraft:basalt_deltas"]),
			sequence(vec![
				if_true(condition(UNDER_CEILING), state("minecraft:basalt")),
				if_true(
					condition(UNDER_FLOOR),
					sequence(vec![gravel_patch(), if_true(state_selector(), state("minecraft:basalt")), state("minecraft:blackstone")]),
				),
			]),
		),
		if_true(
			is_biome(&["minecraft:soul_sand_valley"]),
			sequence(vec![
				if_true(condition(UNDER_CEILING), soul_sand_or_soil()),
				if_true(
					condition(UNDER_FLOOR),
					sequence(vec![gravel_patch(), if_true(state_selector(), soul_sand()), state("minecraft:soul_soil")]),
				),
			]),
		),
		if_true(
			condition(ON_FLOOR),
			sequence(vec![
				if_true(not(y_block_check(absolute(32), 0)), if_true(MaterialCondition::Hole, state("minecraft:lava"))),
				forest_floor("minecraft:warped_forest", "minecraft:warped_wart_block", "minecraft:warped_nylium"),
				forest_floor("minecraft:crimson_forest", "minecraft:nether_wart_block", "minecraft:crimson_nylium"),
			]),
		),
		if_true(
			is_biome(&["minecraft:nether_wastes"]),
			sequence(vec![
				if_true(
					condition(UNDER_FLOOR),
					if_true(
						noise_2d(noises::SOUL_SAND_LAYER.key, -0.012, f64::MAX),
						sequence(vec![if_true(not(MaterialCondition::Hole), from_30_below_35(soul_sand())), netherrack()]),
					),
				),
				if_true(
					condition(ON_FLOOR),
					if_true(
						y_block_check(absolute(31), 0),
						if_true(
							not(y_start_check(absolute(35), 0)),
							if_true(
								noise_2d(noises::GRAVEL_LAYER.key, -0.012, f64::MAX),
								sequence(vec![if_true(y_block_check(absolute(32), 0), gravel()), if_true(not(MaterialCondition::Hole), gravel())]),
							),
						),
					),
				),
			]),
		),
		netherrack(),
	])
}

// The builders of `MaterialRules`.

fn state(name: &'static str) -> MaterialRule {
	MaterialRule::Block(name)
}

fn if_true(condition: MaterialCondition, rule: MaterialRule) -> MaterialRule {
	MaterialRule::Condition(condition, Box::new(rule))
}

fn sequence(rules: Vec<MaterialRule>) -> MaterialRule {
	MaterialRule::Sequence(rules)
}

fn not(condition: MaterialCondition) -> MaterialCondition {
	MaterialCondition::Not(Box::new(condition))
}

fn condition(key: &'static str) -> MaterialCondition {
	MaterialCondition::Reference(key)
}

fn rule(key: &'static str) -> MaterialRule {
	MaterialRule::Reference(key)
}

fn is_biome(biomes: &[&'static str]) -> MaterialCondition {
	MaterialCondition::Biome(biomes.to_vec())
}

/// `MaterialRules.verticalGradient`. The random name is a full key (`Identifier.parse`).
fn vertical_gradient(random_name: &'static str, true_at_and_below: VerticalAnchor, false_at_and_above: VerticalAnchor) -> MaterialCondition {
	MaterialCondition::VerticalGradient {
		random_name,
		true_at_and_below,
		false_at_and_above,
	}
}

/// `MaterialRules.yBlockCheck`.
fn y_block_check(anchor: VerticalAnchor, surface_depth_multiplier: i32) -> MaterialCondition {
	MaterialCondition::YAbove {
		anchor,
		surface_depth_multiplier,
		add_stone_depth: false,
	}
}

/// `MaterialRules.yStartCheck`.
fn y_start_check(anchor: VerticalAnchor, surface_depth_multiplier: i32) -> MaterialCondition {
	MaterialCondition::YAbove {
		anchor,
		surface_depth_multiplier,
		add_stone_depth: true,
	}
}

/// `MaterialRules.noiseCondition2d`.
fn noise_2d(noise: &'static str, min: f64, max: f64) -> MaterialCondition {
	MaterialCondition::NoiseThreshold {
		noise,
		min,
		max,
		is_3d: false,
	}
}

/// `MaterialRules.noiseCondition3d`.
fn noise_3d(noise: &'static str, min: f64, max: f64) -> MaterialCondition {
	MaterialCondition::NoiseThreshold {
		noise,
		min,
		max,
		is_3d: true,
	}
}

/// `OverworldMaterialRules.surfaceNoiseAbove`.
fn surface_noise_above(value: f64) -> MaterialCondition {
	noise_2d(noises::SURFACE.key, value / 8.25, f64::MAX)
}

// The keys of `OverworldMaterialRules`.
const SURFACE: &str = "minecraft:overworld/surface";
const UNDERGROUND: &str = "minecraft:overworld/underground";
const SULFUR_CAVE_BANDS: &str = "minecraft:overworld/sulfur_cave_bands";
const COPPER_ORE_VEIN: &str = "minecraft:overworld/copper_ore_vein";
const IRON_ORE_VEIN: &str = "minecraft:overworld/iron_ore_vein";
const BIOME_SURFACE: &str = "minecraft:overworld/biome_surface";
const DAPPLED_FOREST_SURFACE: &str = "minecraft:overworld/biome_surface/dappled_forest";
const DEFAULT_BIOME_SURFACE: &str = "minecraft:overworld/biome_surface/default";
const DRIPSTONE_CAVES_SURFACE: &str = "minecraft:overworld/biome_surface/dripstone_caves";
const FROZEN_PEAKS_SURFACE: &str = "minecraft:overworld/biome_surface/frozen_peaks";
const GROVE_SURFACE: &str = "minecraft:overworld/biome_surface/grove";
const ICE_SPIKES_SURFACE: &str = "minecraft:overworld/biome_surface/ice_spikes";
const JAGGED_PEAKS_SURFACE: &str = "minecraft:overworld/biome_surface/jagged_peaks";
const MANGROVE_SWAMP_SURFACE: &str = "minecraft:overworld/biome_surface/mangrove_swamp";
const MUSHROOM_FIELDS_SURFACE: &str = "minecraft:overworld/biome_surface/mushroom_fields";
const OLD_GROWTH_PINE_TAIGA_SURFACE: &str = "minecraft:overworld/biome_surface/old_growth_pine_taiga";
const SNOWY_SLOPES_SURFACE: &str = "minecraft:overworld/biome_surface/snowy_slopes";
const STONY_PEAKS_SURFACE: &str = "minecraft:overworld/biome_surface/stony_peaks";
const STONY_SHORE_SURFACE: &str = "minecraft:overworld/biome_surface/stony_shore";
const SULFUR_CAVES_SURFACE: &str = "minecraft:overworld/biome_surface/sulfur_caves";
const WINDSWEPT_GRAVELLY_HILLS_SURFACE: &str = "minecraft:overworld/biome_surface/windswept_gravelly_hills";
const WINDSWEPT_HILLS_SURFACE: &str = "minecraft:overworld/biome_surface/windswept_hills";
const WINDSWEPT_SAVANNA_SURFACE: &str = "minecraft:overworld/biome_surface/windswept_savanna";
const UNDER_BIOME_SURFACE: &str = "minecraft:overworld/under_biome_surface";
const DEFAULT_UNDER_BIOME_SURFACE: &str = "minecraft:overworld/under_biome_surface/default";
const FROZEN_PEAKS_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/frozen_peaks";
const GROVE_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/grove";
const JAGGED_PEAKS_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/jagged_peaks";
const SNOWY_SLOPES_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/snowy_slopes";
const WINDSWEPT_GRAVELLY_HILLS_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/windswept_gravelly_hills";
const WINDSWEPT_SAVANNA_UNDER_SURFACE: &str = "minecraft:overworld/under_biome_surface/windswept_savanna";
const SAND_OR_SANDSTONE_IF_CEILING: &str = "minecraft:overworld/sand_or_sandstone_if_ceiling";
const GRAVEL_OR_STONE_IF_CEILING: &str = "minecraft:overworld/gravel_or_stone_if_ceiling";
const POWDER_SNOW_SURFACE: &str = "minecraft:overworld/powder_snow_surface";
const POWDER_SNOW_UNDER_SURFACE: &str = "minecraft:overworld/powder_snow_under_surface";

mod biomes {
	pub const BADLANDS: &str = "minecraft:badlands";
	pub const BEACH: &str = "minecraft:beach";
	pub const DAPPLED_FOREST: &str = "minecraft:dappled_forest";
	pub const DEEP_FROZEN_OCEAN: &str = "minecraft:deep_frozen_ocean";
	pub const DEEP_LUKEWARM_OCEAN: &str = "minecraft:deep_lukewarm_ocean";
	pub const DESERT: &str = "minecraft:desert";
	pub const DRIPSTONE_CAVES: &str = "minecraft:dripstone_caves";
	pub const ERODED_BADLANDS: &str = "minecraft:eroded_badlands";
	pub const FROZEN_OCEAN: &str = "minecraft:frozen_ocean";
	pub const FROZEN_PEAKS: &str = "minecraft:frozen_peaks";
	pub const GROVE: &str = "minecraft:grove";
	pub const ICE_SPIKES: &str = "minecraft:ice_spikes";
	pub const JAGGED_PEAKS: &str = "minecraft:jagged_peaks";
	pub const LUKEWARM_OCEAN: &str = "minecraft:lukewarm_ocean";
	pub const MANGROVE_SWAMP: &str = "minecraft:mangrove_swamp";
	pub const MUSHROOM_FIELDS: &str = "minecraft:mushroom_fields";
	pub const OLD_GROWTH_PINE_TAIGA: &str = "minecraft:old_growth_pine_taiga";
	pub const OLD_GROWTH_SPRUCE_TAIGA: &str = "minecraft:old_growth_spruce_taiga";
	pub const SNOWY_BEACH: &str = "minecraft:snowy_beach";
	pub const SNOWY_SLOPES: &str = "minecraft:snowy_slopes";
	pub const STONY_PEAKS: &str = "minecraft:stony_peaks";
	pub const STONY_SHORE: &str = "minecraft:stony_shore";
	pub const SULFUR_CAVES: &str = "minecraft:sulfur_caves";
	pub const SWAMP: &str = "minecraft:swamp";
	pub const WARM_OCEAN: &str = "minecraft:warm_ocean";
	pub const WINDSWEPT_GRAVELLY_HILLS: &str = "minecraft:windswept_gravelly_hills";
	pub const WINDSWEPT_HILLS: &str = "minecraft:windswept_hills";
	pub const WINDSWEPT_SAVANNA: &str = "minecraft:windswept_savanna";
	pub const WOODED_BADLANDS: &str = "minecraft:wooded_badlands";
}

/// `OverworldMaterialRules.bootstrap`.
fn overworld_rules(r: &mut MaterialRegistry) {
	use biomes::*;
	let cinnabar = state("minecraft:cinnabar");
	let sulfur_gradient = noises::SULFUR_CAVE_GRADIENT.key;
	r.register_and_wrap(
		SULFUR_CAVE_BANDS,
		sequence(vec![
			if_true(noise_3d(sulfur_gradient, -0.4f32 as f64, -0.1f32 as f64), cinnabar.clone()),
			if_true(noise_3d(sulfur_gradient, 0.0, 0.4f32 as f64), state("minecraft:sulfur")),
			if_true(noise_3d(sulfur_gradient, 0.4f32 as f64, f64::MAX), cinnabar),
		]),
	);
	let underground = r.register_and_wrap(
		UNDERGROUND,
		sequence(vec![
			if_true(is_biome(&[SULFUR_CAVES]), rule(SULFUR_CAVE_BANDS)),
			if_true(
				vertical_gradient("minecraft:deepslate", VerticalAnchor::Absolute(0), VerticalAnchor::Absolute(8)),
				state("minecraft:deepslate"),
			),
		]),
	);
	let ore_veins = register_ore_veins(r);
	let surface = register_surface(r);
	let overworld = create_overworld_like(true, false, true, &surface, &underground, &ore_veins);
	r.register(OVERWORLD, overworld);
	let caves = create_overworld_like(false, true, true, &surface, &underground, &ore_veins);
	r.register(OVERWORLD_CAVES, caves);
	let floating_islands = create_overworld_like(false, false, false, &surface, &underground, &ore_veins);
	r.register(OVERWORLD_FLOATING_ISLANDS, floating_islands);
}

/// `OverworldMaterialRules.createOverworldLike`.
fn create_overworld_like(above_preliminary_surface: bool, bedrock_roof: bool, bedrock_floor: bool, surface: &MaterialRule, underground: &MaterialRule, ore_veins: &[MaterialRule]) -> MaterialRule {
	let mut rules = Vec::new();
	if bedrock_roof {
		rules.push(rule(BEDROCK_ROOF));
	}
	if bedrock_floor {
		rules.push(rule(BEDROCK_FLOOR));
	}
	rules.extend(ore_veins.iter().cloned());
	rules.push(if above_preliminary_surface {
		if_true(MaterialCondition::AbovePreliminarySurface, surface.clone())
	} else {
		surface.clone()
	});
	rules.push(underground.clone());
	sequence(rules)
}

/// `OreVeinRule.VeinType.COPPER` and `IRON`: the blocks of each vein type (`create`).
fn ore_vein(copper: bool, richness: &'static str, gap: &'static str, density: &'static str) -> MaterialRule {
	let (ore_block, raw_ore_block, filler_block) = if copper {
		("minecraft:copper_ore", "minecraft:raw_copper_block", "minecraft:granite")
	} else {
		("minecraft:deepslate_iron_ore", "minecraft:raw_iron_block", "minecraft:tuff")
	};
	MaterialRule::OreVein(OreVein {
		ore_block,
		raw_ore_block,
		filler_block,
		raw_ore_chance: 0.02,
		density,
		richness,
		filler_gap: gap,
	})
}

/// `OverworldMaterialRules.registerOreVeins`.
fn register_ore_veins(r: &mut MaterialRegistry) -> Vec<MaterialRule> {
	let copper = r.register_and_wrap(COPPER_ORE_VEIN, ore_vein(true, ORE_VEIN_RICHNESS, ORE_VEIN_GAP, ORE_VEIN_COPPER_DENSITY));
	let iron = r.register_and_wrap(IRON_ORE_VEIN, ore_vein(false, ORE_VEIN_RICHNESS, ORE_VEIN_GAP, ORE_VEIN_IRON_DENSITY));
	vec![copper, iron]
}

/// `OverworldMaterialRules.registerSurface`: the biome surfaces and `overworld/surface`.
fn register_surface(r: &mut MaterialRegistry) -> MaterialRule {
	use biomes::*;
	let on_floor = || condition(ON_FLOOR);
	let under_floor = || condition(UNDER_FLOOR);
	let on_ceiling = || condition(ON_CEILING);
	let not_underwater = || condition(NOT_UNDERWATER);
	let not_under_deep_water = || condition(NOT_UNDER_DEEP_WATER);
	let surface = noises::SURFACE.key;

	let sand_or_sandstone = r.register_and_wrap(
		SAND_OR_SANDSTONE_IF_CEILING,
		sequence(vec![if_true(on_ceiling(), state("minecraft:sandstone")), state("minecraft:sand")]),
	);
	let gravel_or_stone = r.register_and_wrap(GRAVEL_OR_STONE_IF_CEILING, sequence(vec![if_true(on_ceiling(), state("minecraft:stone")), state("minecraft:gravel")]));
	let powder_snow_surface = r.register_and_wrap(
		POWDER_SNOW_SURFACE,
		if_true(noise_2d(noises::POWDER_SNOW.key, 0.35, 0.6), if_true(not_underwater(), state("minecraft:powder_snow"))),
	);
	let powder_snow_under_surface = r.register_and_wrap(
		POWDER_SNOW_UNDER_SURFACE,
		if_true(noise_2d(noises::POWDER_SNOW.key, 0.45, 0.58), if_true(not_underwater(), state("minecraft:powder_snow"))),
	);
	let grass_or_dirt = r.register_and_wrap(
		DEFAULT_BIOME_SURFACE,
		sequence(vec![if_true(not_underwater(), state("minecraft:grass_block")), state("minecraft:dirt")]),
	);
	let stony_peaks = r.register_and_wrap(
		STONY_PEAKS_SURFACE,
		sequence(vec![if_true(noise_2d(noises::CALCITE.key, -0.0125, 0.0125), state("minecraft:calcite")), state("minecraft:stone")]),
	);
	let stony_shore = r.register_and_wrap(
		STONY_SHORE_SURFACE,
		sequence(vec![if_true(noise_2d(noises::GRAVEL.key, -0.05, 0.05), gravel_or_stone.clone()), state("minecraft:stone")]),
	);
	let windswept_hills = r.register_and_wrap(WINDSWEPT_HILLS_SURFACE, if_true(surface_noise_above(1.0), state("minecraft:stone")));
	let dripstone_caves = r.register_and_wrap(DRIPSTONE_CAVES_SURFACE, state("minecraft:stone"));
	let sulfur_caves = r.register_and_wrap(SULFUR_CAVES_SURFACE, sequence(vec![rule(SULFUR_CAVE_BANDS), state("minecraft:stone")]));
	let mangrove_swamp = r.register_and_wrap(MANGROVE_SWAMP_SURFACE, state("minecraft:mud"));
	// The biomes with the same rule on and under the floor.
	let shared = sequence(vec![
		if_true(is_biome(&[STONY_PEAKS]), stony_peaks),
		if_true(is_biome(&[STONY_SHORE]), stony_shore),
		if_true(is_biome(&[WINDSWEPT_HILLS]), windswept_hills),
		if_true(is_biome(&[WARM_OCEAN, BEACH, SNOWY_BEACH]), sand_or_sandstone.clone()),
		if_true(is_biome(&[DESERT]), sand_or_sandstone.clone()),
		if_true(is_biome(&[DRIPSTONE_CAVES]), dripstone_caves),
		if_true(is_biome(&[SULFUR_CAVES]), sulfur_caves),
		if_true(is_biome(&[MANGROVE_SWAMP]), mangrove_swamp),
	]);

	let frozen_peaks = r.register_and_wrap(
		FROZEN_PEAKS_SURFACE,
		sequence(vec![
			if_true(MaterialCondition::Steep, state("minecraft:packed_ice")),
			if_true(noise_2d(noises::PACKED_ICE.key, 0.0, 0.2), state("minecraft:packed_ice")),
			if_true(noise_2d(noises::ICE.key, 0.0, 0.025), state("minecraft:ice")),
			if_true(not_underwater(), state("minecraft:snow_block")),
		]),
	);
	let snowy_slopes = r.register_and_wrap(
		SNOWY_SLOPES_SURFACE,
		sequence(vec![
			if_true(MaterialCondition::Steep, state("minecraft:stone")),
			powder_snow_surface.clone(),
			if_true(not_underwater(), state("minecraft:snow_block")),
		]),
	);
	let jagged_peaks = r.register_and_wrap(
		JAGGED_PEAKS_SURFACE,
		sequence(vec![
			if_true(MaterialCondition::Steep, state("minecraft:stone")),
			if_true(not_underwater(), state("minecraft:snow_block")),
		]),
	);
	let grove = r.register_and_wrap(GROVE_SURFACE, sequence(vec![powder_snow_surface, if_true(not_underwater(), state("minecraft:snow_block"))]));
	let windswept_savanna = r.register_and_wrap(
		WINDSWEPT_SAVANNA_SURFACE,
		sequence(vec![
			if_true(surface_noise_above(1.75), state("minecraft:stone")),
			if_true(surface_noise_above(-0.5), state("minecraft:coarse_dirt")),
		]),
	);
	let windswept_gravelly_hills = r.register_and_wrap(
		WINDSWEPT_GRAVELLY_HILLS_SURFACE,
		sequence(vec![
			if_true(surface_noise_above(2.0), gravel_or_stone.clone()),
			if_true(surface_noise_above(1.0), state("minecraft:stone")),
			if_true(surface_noise_above(-1.0), grass_or_dirt.clone()),
			gravel_or_stone.clone(),
		]),
	);
	let old_growth_pine_taiga = r.register_and_wrap(
		OLD_GROWTH_PINE_TAIGA_SURFACE,
		sequence(vec![
			if_true(surface_noise_above(1.75), state("minecraft:coarse_dirt")),
			if_true(surface_noise_above(-0.95), state("minecraft:podzol")),
		]),
	);
	let ice_spikes = r.register_and_wrap(ICE_SPIKES_SURFACE, if_true(not_underwater(), state("minecraft:snow_block")));
	let mushroom_fields = r.register_and_wrap(MUSHROOM_FIELDS_SURFACE, state("minecraft:mycelium"));
	let dappled_forest = r.register_and_wrap(
		DAPPLED_FOREST_SURFACE,
		if_true(noise_2d(noises::SMALL_PATCH.key, 1.2f32 as f64, f64::MAX), state("minecraft:coarse_dirt")),
	);
	let biome_surface = r.register_and_wrap(
		BIOME_SURFACE,
		sequence(vec![
			if_true(is_biome(&[FROZEN_PEAKS]), frozen_peaks),
			if_true(is_biome(&[SNOWY_SLOPES]), snowy_slopes),
			if_true(is_biome(&[JAGGED_PEAKS]), jagged_peaks),
			if_true(is_biome(&[GROVE]), grove),
			shared.clone(),
			if_true(is_biome(&[WINDSWEPT_SAVANNA]), windswept_savanna),
			if_true(is_biome(&[WINDSWEPT_GRAVELLY_HILLS]), windswept_gravelly_hills),
			if_true(is_biome(&[OLD_GROWTH_PINE_TAIGA, OLD_GROWTH_SPRUCE_TAIGA]), old_growth_pine_taiga),
			if_true(is_biome(&[ICE_SPIKES]), ice_spikes),
			if_true(is_biome(&[MUSHROOM_FIELDS]), mushroom_fields),
			if_true(is_biome(&[DAPPLED_FOREST]), dappled_forest),
			grass_or_dirt.clone(),
		]),
	);

	let frozen_peaks_under = r.register_and_wrap(
		FROZEN_PEAKS_UNDER_SURFACE,
		sequence(vec![
			if_true(MaterialCondition::Steep, state("minecraft:packed_ice")),
			if_true(noise_2d(noises::PACKED_ICE.key, -0.5, 0.2), state("minecraft:packed_ice")),
			if_true(noise_2d(noises::ICE.key, -0.0625, 0.025), state("minecraft:ice")),
			if_true(not_underwater(), state("minecraft:snow_block")),
		]),
	);
	let snowy_slopes_under = r.register_and_wrap(
		SNOWY_SLOPES_UNDER_SURFACE,
		sequence(vec![
			if_true(MaterialCondition::Steep, state("minecraft:stone")),
			powder_snow_under_surface.clone(),
			if_true(not_underwater(), state("minecraft:snow_block")),
		]),
	);
	let jagged_peaks_under = r.register_and_wrap(JAGGED_PEAKS_UNDER_SURFACE, state("minecraft:stone"));
	let grove_under = r.register_and_wrap(GROVE_UNDER_SURFACE, sequence(vec![powder_snow_under_surface, state("minecraft:dirt")]));
	let windswept_savanna_under = r.register_and_wrap(WINDSWEPT_SAVANNA_UNDER_SURFACE, if_true(surface_noise_above(1.75), state("minecraft:stone")));
	let windswept_gravelly_hills_under = r.register_and_wrap(
		WINDSWEPT_GRAVELLY_HILLS_UNDER_SURFACE,
		sequence(vec![
			if_true(surface_noise_above(2.0), gravel_or_stone.clone()),
			if_true(surface_noise_above(1.0), state("minecraft:stone")),
			if_true(surface_noise_above(-1.0), state("minecraft:dirt")),
			gravel_or_stone.clone(),
		]),
	);
	let default_under = r.register_and_wrap(DEFAULT_UNDER_BIOME_SURFACE, state("minecraft:dirt"));
	let under_biome_surface = r.register_and_wrap(
		UNDER_BIOME_SURFACE,
		sequence(vec![
			if_true(is_biome(&[FROZEN_PEAKS]), frozen_peaks_under),
			if_true(is_biome(&[SNOWY_SLOPES]), snowy_slopes_under),
			if_true(is_biome(&[JAGGED_PEAKS]), jagged_peaks_under),
			if_true(is_biome(&[GROVE]), grove_under),
			shared,
			if_true(is_biome(&[WINDSWEPT_SAVANNA]), windswept_savanna_under),
			if_true(is_biome(&[WINDSWEPT_GRAVELLY_HILLS]), windswept_gravelly_hills_under),
			default_under,
		]),
	);

	// The coarse dirt and terracotta bands of the badlands.
	let surface_bands = |inside: MaterialRule| {
		sequence(vec![
			if_true(noise_2d(surface, -0.909, -0.5454), inside.clone()),
			if_true(noise_2d(surface, -0.1818, 0.1818), inside.clone()),
			if_true(noise_2d(surface, 0.5454, 0.909), inside),
		])
	};
	let with_tail = |bands: MaterialRule, tail: MaterialRule| {
		let MaterialRule::Sequence(mut rules) = bands else { return bands };
		rules.push(tail);
		sequence(rules)
	};
	let sea_level_y = |offset: i32| VerticalAnchor::Absolute(63 + offset);
	let frozen_oceans = [FROZEN_OCEAN, DEEP_FROZEN_OCEAN];

	let rule = sequence(vec![
		if_true(
			on_floor(),
			sequence(vec![
				if_true(
					is_biome(&[WOODED_BADLANDS]),
					if_true(
						y_block_check(VerticalAnchor::Absolute(97), 2),
						with_tail(surface_bands(state("minecraft:coarse_dirt")), grass_or_dirt.clone()),
					),
				),
				if_true(
					is_biome(&[SWAMP]),
					if_true(
						y_block_check(sea_level_y(-1), 0),
						if_true(not(y_block_check(sea_level_y(0), 0)), if_true(noise_2d(noises::SWAMP.key, 0.0, f64::MAX), state("minecraft:water"))),
					),
				),
				if_true(
					is_biome(&[MANGROVE_SWAMP]),
					if_true(
						y_block_check(sea_level_y(-3), 0),
						if_true(not(y_block_check(sea_level_y(0), 0)), if_true(noise_2d(noises::SWAMP.key, 0.0, f64::MAX), state("minecraft:water"))),
					),
				),
			]),
		),
		if_true(
			is_biome(&[BADLANDS, ERODED_BADLANDS, WOODED_BADLANDS]),
			sequence(vec![
				if_true(
					on_floor(),
					sequence(vec![
						if_true(y_block_check(VerticalAnchor::Absolute(256), 0), state("minecraft:orange_terracotta")),
						if_true(
							y_start_check(VerticalAnchor::Absolute(74), 1),
							with_tail(surface_bands(state("minecraft:terracotta")), MaterialRule::Bandlands),
						),
						if_true(not_underwater(), sequence(vec![if_true(on_ceiling(), state("minecraft:red_sandstone")), state("minecraft:red_sand")])),
						if_true(not(MaterialCondition::Hole), state("minecraft:orange_terracotta")),
						if_true(not_under_deep_water(), state("minecraft:white_terracotta")),
						gravel_or_stone.clone(),
					]),
				),
				if_true(
					y_start_check(sea_level_y(0), -1),
					sequence(vec![
						if_true(
							y_block_check(sea_level_y(0), 0),
							if_true(not(y_start_check(VerticalAnchor::Absolute(74), 1)), state("minecraft:orange_terracotta")),
						),
						MaterialRule::Bandlands,
					]),
				),
				if_true(under_floor(), if_true(not_under_deep_water(), state("minecraft:white_terracotta"))),
			]),
		),
		if_true(
			on_floor(),
			if_true(
				not_underwater(),
				sequence(vec![if_true(is_biome(&frozen_oceans), if_true(MaterialCondition::Hole, state("minecraft:air"))), biome_surface]),
			),
		),
		if_true(
			not_under_deep_water(),
			sequence(vec![
				if_true(on_floor(), if_true(is_biome(&frozen_oceans), if_true(MaterialCondition::Hole, state("minecraft:water")))),
				if_true(under_floor(), under_biome_surface),
				if_true(is_biome(&[WARM_OCEAN, BEACH, SNOWY_BEACH]), if_true(condition(DEEP_UNDER_FLOOR), state("minecraft:sandstone"))),
				if_true(is_biome(&[DESERT]), if_true(condition(VERY_DEEP_UNDER_FLOOR), state("minecraft:sandstone"))),
			]),
		),
		if_true(
			on_floor(),
			sequence(vec![
				if_true(is_biome(&[FROZEN_PEAKS, JAGGED_PEAKS]), state("minecraft:stone")),
				if_true(is_biome(&[WARM_OCEAN, LUKEWARM_OCEAN, DEEP_LUKEWARM_OCEAN]), sand_or_sandstone),
				gravel_or_stone,
			]),
		),
	]);
	r.register_and_wrap(SURFACE, rule)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn each_reference_has_an_entry() {
		fn check_condition(r: &MaterialRegistry, c: &MaterialCondition) {
			match c {
				MaterialCondition::Reference(key) => assert!(r.condition(key).is_some(), "{key}"),
				MaterialCondition::Not(inner) => check_condition(r, inner),
				_ => {}
			}
		}
		fn check_rule(r: &MaterialRegistry, rule: &MaterialRule) {
			match rule {
				MaterialRule::Reference(key) => assert!(r.rule(key).is_some(), "{key}"),
				MaterialRule::Sequence(rules) => rules.iter().for_each(|x| check_rule(r, x)),
				MaterialRule::Condition(c, x) => {
					check_condition(r, c);
					check_rule(r, x);
				}
				_ => {}
			}
		}
		let r = registry();
		for rule in r.rules.values() {
			check_rule(r, rule);
		}
		assert_eq!(r.conditions.len(), 8);
		assert_eq!(r.rules.len(), 41);
	}

	#[test]
	fn the_json_has_the_data_pack_form() {
		let r = registry();
		assert_eq!(
			r.rule(BEDROCK_FLOOR).unwrap().to_json(),
			json!({"type":"minecraft:condition","if_true":{"type":"minecraft:vertical_gradient","false_at_and_above":{"above_bottom":5},"random_name":"minecraft:bedrock_floor","true_at_and_below":{"above_bottom":0}},"then_run":{"type":"minecraft:block","result_state":"minecraft:bedrock"}})
		);
		assert_eq!(r.rule(IRON_ORE_VEIN).unwrap().to_json()["raw_ore_chance"], json!(0.02));
	}
}
