//! The features of the Nether biomes of vanilla 26.3: the feature list of each biome, and the
//! placed features. `tools/testbeds/worldgen_reference.rs check-data` compares the lists with the data
//! pack.
//!
//! A placed feature that is not ported yet is `Feature::Unsupported` with no placement. It stays in
//! the lists, because the index of each feature in its step is part of its seed.
//!
//! `testdata/features.py` writes this file from the 26.3 data pack. Change the script, not this
//! file.

use super::basalt::{Delta, PatchySquare, ReplaceBlobs, SingleBlockPillar, SteppedColumnCluster};
use super::fungus::HugeFungus;
use super::ore::Ore;
use super::placement::{HeightProvider, IntProvider, PlacedFeature, Placement};
use super::predicate::{BlockPredicate, BlockSet, HeightAnchor, RuleTest};
use super::provider::PlantStateProvider;
use super::simple::{NeighborSpread, Spring};
use super::sorter::{BiomeFeatureList, FeatureSteps};
use super::vegetation::{BlockColumn, Selector};
use super::{Feature, HeightmapType};
use crate::worldgen::carver::UniformHeight;
use crate::worldgen::material::VerticalAnchor;
use crate::worldgen::nether_biomes::nether_parameter_list;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use std::sync::OnceLock;

fn s(text: &str) -> i32 {
	scaffolding_core::instance::block::parse_state(text).unwrap_or(0)
}

/// The feature lists of the Nether biomes (`features` of `worldgen/biome`), in the order of the
/// biome keys.
pub const NETHER_BIOME_FEATURES: [BiomeFeatureList; 5] = [
	(
		"minecraft:basalt_deltas",
		&[
			&[],
			&[],
			&[],
			&[],
			&["minecraft:delta", "minecraft:small_basalt_columns", "minecraft:large_basalt_columns"],
			&[],
			&[],
			&[
				"minecraft:basalt_blobs",
				"minecraft:blackstone_blobs",
				"minecraft:spring_delta",
				"minecraft:patch_fire",
				"minecraft:patch_soul_fire",
				"minecraft:glowstone_extra",
				"minecraft:glowstone",
				"minecraft:brown_mushroom_nether",
				"minecraft:red_mushroom_nether",
				"minecraft:ore_magma",
				"minecraft:spring_closed_double",
				"minecraft:ore_gold_deltas",
				"minecraft:ore_quartz_deltas",
				"minecraft:ore_ancient_debris_large",
				"minecraft:ore_debris_small",
			],
		],
	),
	(
		"minecraft:crimson_forest",
		&[
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[
				"minecraft:spring_open",
				"minecraft:patch_fire",
				"minecraft:glowstone_extra",
				"minecraft:glowstone",
				"minecraft:ore_magma",
				"minecraft:spring_closed",
				"minecraft:ore_gravel_nether",
				"minecraft:ore_blackstone",
				"minecraft:ore_gold_nether",
				"minecraft:ore_quartz_nether",
				"minecraft:ore_ancient_debris_large",
				"minecraft:ore_debris_small",
			],
			&[],
			&[
				"minecraft:spring_lava",
				"minecraft:brown_mushroom_normal",
				"minecraft:red_mushroom_normal",
				"minecraft:weeping_vines",
				"minecraft:crimson_fungi",
				"minecraft:crimson_forest_vegetation",
			],
		],
	),
	(
		"minecraft:nether_wastes",
		&[
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[
				"minecraft:spring_open",
				"minecraft:patch_fire",
				"minecraft:patch_soul_fire",
				"minecraft:glowstone_extra",
				"minecraft:glowstone",
				"minecraft:brown_mushroom_nether",
				"minecraft:red_mushroom_nether",
				"minecraft:ore_magma",
				"minecraft:spring_closed",
				"minecraft:ore_gravel_nether",
				"minecraft:ore_blackstone",
				"minecraft:ore_gold_nether",
				"minecraft:ore_quartz_nether",
				"minecraft:ore_ancient_debris_large",
				"minecraft:ore_debris_small",
			],
			&[],
			&["minecraft:spring_lava", "minecraft:brown_mushroom_normal", "minecraft:red_mushroom_normal"],
		],
	),
	(
		"minecraft:soul_sand_valley",
		&[
			&[],
			&[],
			&["minecraft:basalt_pillar"],
			&[],
			&[],
			&[],
			&[],
			&[
				"minecraft:spring_open",
				"minecraft:patch_fire",
				"minecraft:patch_soul_fire",
				"minecraft:glowstone_extra",
				"minecraft:glowstone",
				"minecraft:patch_crimson_roots",
				"minecraft:ore_magma",
				"minecraft:spring_closed",
				"minecraft:ore_soul_sand",
				"minecraft:ore_gravel_nether",
				"minecraft:ore_blackstone",
				"minecraft:ore_gold_nether",
				"minecraft:ore_quartz_nether",
				"minecraft:ore_ancient_debris_large",
				"minecraft:ore_debris_small",
			],
			&[],
			&["minecraft:spring_lava"],
		],
	),
	(
		"minecraft:warped_forest",
		&[
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[],
			&[
				"minecraft:spring_open",
				"minecraft:patch_fire",
				"minecraft:patch_soul_fire",
				"minecraft:glowstone_extra",
				"minecraft:glowstone",
				"minecraft:ore_magma",
				"minecraft:spring_closed",
				"minecraft:ore_gravel_nether",
				"minecraft:ore_blackstone",
				"minecraft:ore_gold_nether",
				"minecraft:ore_quartz_nether",
				"minecraft:ore_ancient_debris_large",
				"minecraft:ore_debris_small",
			],
			&[],
			&[
				"minecraft:spring_lava",
				"minecraft:brown_mushroom_normal",
				"minecraft:red_mushroom_normal",
				"minecraft:warped_fungi",
				"minecraft:warped_forest_vegetation",
				"minecraft:nether_sprouts",
				"minecraft:twisting_vines",
			],
		],
	),
];

/// The placed features of the Nether biomes (made once).
pub fn nether_placed_features() -> &'static [PlacedFeature] {
	static FEATURES: OnceLock<Vec<PlacedFeature>> = OnceLock::new();
	FEATURES.get_or_init(placed_features)
}

/// The sorted features of the Nether biome source, made once. The order of the biomes is the
/// order of `possibleBiomes`: the first entry of each biome in the parameter list.
pub fn nether_feature_steps() -> &'static FeatureSteps {
	static STEPS: OnceLock<FeatureSteps> = OnceLock::new();
	STEPS.get_or_init(|| {
		let mut order: Vec<&'static str> = Vec::new();
		for (_, biome) in nether_parameter_list().values() {
			if !order.contains(biome) {
				order.push(biome);
			}
		}
		let lists: Vec<BiomeFeatureList> = order.iter().filter_map(|b| NETHER_BIOME_FEATURES.iter().find(|(name, _)| name == b).copied()).collect();
		FeatureSteps::build(&lists, |key| nether_placed_features().iter().find(|f| f.key == key))
	})
}

#[rustfmt::skip]
fn placed_features() -> Vec<PlacedFeature> {
	vec![
		PlacedFeature {
			key: "minecraft:basalt_blobs",
			feature: Feature::ReplaceBlobs(ReplaceBlobs { target: s("minecraft:netherrack"), state: s("minecraft:basalt"), radius: IntProvider::Uniform { min: 3, max: 7 } }),
			placement: vec![Placement::Count(IntProvider::Constant(75)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:basalt_pillar",
			feature: Feature::Overlay(vec![PlacedFeature { key: "", feature: Feature::SingleBlockPillar(Box::new(SingleBlockPillar { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, direction: BlockFace::Bottom, chance_to_continue: 1.0, cap: Some(Box::new(PlacedFeature { key: "", feature: Feature::Overlay(vec![PlacedFeature { key: "", feature: Feature::PatchySquare(PatchySquare { block: PlantStateProvider::RuleBased { fallback: None, rules: vec![(BlockPredicate::Not(Box::new(BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::tag("minecraft:air") })), s("minecraft:basalt[axis=y]"))] }, project_through: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, size: IntProvider::Constant(3), max_projection_height: 3 }), placement: vec![Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(-1), z: IntProvider::Constant(0) }] }, PlacedFeature { key: "", feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:basalt[axis=y]"))), placement: vec![Placement::Rarity(2), Placement::Offset { x: IntProvider::Constant(1), y: IntProvider::Constant(0), z: IntProvider::Constant(0) }] }, PlacedFeature { key: "", feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:basalt[axis=y]"))), placement: vec![Placement::Rarity(2), Placement::Offset { x: IntProvider::Constant(-1), y: IntProvider::Constant(0), z: IntProvider::Constant(0) }] }, PlacedFeature { key: "", feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:basalt[axis=y]"))), placement: vec![Placement::Rarity(2), Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(0), z: IntProvider::Constant(1) }] }, PlacedFeature { key: "", feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:basalt[axis=y]"))), placement: vec![Placement::Rarity(2), Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(0), z: IntProvider::Constant(-1) }] }]), placement: vec![] })) })), placement: vec![] }, PlacedFeature { key: "", feature: Feature::SingleBlockPillar(Box::new(SingleBlockPillar { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, direction: BlockFace::Bottom, chance_to_continue: 0.9, cap: None })), placement: vec![Placement::Offset { x: IntProvider::Constant(1), y: IntProvider::Constant(0), z: IntProvider::Constant(0) }] }, PlacedFeature { key: "", feature: Feature::SingleBlockPillar(Box::new(SingleBlockPillar { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, direction: BlockFace::Bottom, chance_to_continue: 0.9, cap: None })), placement: vec![Placement::Offset { x: IntProvider::Constant(-1), y: IntProvider::Constant(0), z: IntProvider::Constant(0) }] }, PlacedFeature { key: "", feature: Feature::SingleBlockPillar(Box::new(SingleBlockPillar { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, direction: BlockFace::Bottom, chance_to_continue: 0.9, cap: None })), placement: vec![Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(0), z: IntProvider::Constant(1) }] }, PlacedFeature { key: "", feature: Feature::SingleBlockPillar(Box::new(SingleBlockPillar { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, direction: BlockFace::Bottom, chance_to_continue: 0.9, cap: None })), placement: vec![Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(0), z: IntProvider::Constant(-1) }] }]),
			placement: vec![Placement::Count(IntProvider::Constant(10)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::Not(Box::new(BlockPredicate::MatchingBlocks { offset: (0, 1, 0), blocks: BlockSet::tag("minecraft:air") }))])), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:blackstone_blobs",
			feature: Feature::ReplaceBlobs(ReplaceBlobs { target: s("minecraft:netherrack"), state: s("minecraft:blackstone"), radius: IntProvider::Uniform { min: 3, max: 7 } }),
			placement: vec![Placement::Count(IntProvider::Constant(25)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:brown_mushroom_nether",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:brown_mushroom"))),
			placement: vec![Placement::Rarity(2), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:brown_mushroom_normal",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:brown_mushroom"))),
			placement: vec![Placement::Rarity(256), Placement::InSquare, Placement::Heightmap(HeightmapType::MotionBlocking), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:crimson_forest_vegetation",
			feature: Feature::SimpleBlock(PlantStateProvider::Weighted(vec![(s("minecraft:crimson_roots"), 87), (s("minecraft:crimson_fungus"), 11), (s("minecraft:warped_fungus"), 1)])),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(6)), Placement::Biome, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::tag("minecraft:nylium") }), Placement::Count(IntProvider::Constant(64)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:crimson_fungi",
			feature: Feature::HugeFungus(Box::new(HugeFungus { valid_base: s("minecraft:crimson_nylium"), stem: s("minecraft:crimson_stem"), hat: s("minecraft:nether_wart_block"), decor: s("minecraft:shroomlight"), replaceable_blocks: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:oak_sapling", "minecraft:spruce_sapling", "minecraft:birch_sapling", "minecraft:jungle_sapling", "minecraft:acacia_sapling", "minecraft:cherry_sapling", "minecraft:dark_oak_sapling", "minecraft:pale_oak_sapling", "minecraft:mangrove_propagule", "minecraft:dandelion", "minecraft:torchflower", "minecraft:poppy", "minecraft:blue_orchid", "minecraft:allium", "minecraft:azure_bluet", "minecraft:red_tulip", "minecraft:orange_tulip", "minecraft:white_tulip", "minecraft:pink_tulip", "minecraft:oxeye_daisy", "minecraft:cornflower", "minecraft:wither_rose", "minecraft:lily_of_the_valley", "minecraft:brown_mushroom", "minecraft:red_mushroom", "minecraft:wheat", "minecraft:sugar_cane", "minecraft:attached_pumpkin_stem", "minecraft:attached_melon_stem", "minecraft:pumpkin_stem", "minecraft:melon_stem", "minecraft:lily_pad", "minecraft:nether_wart", "minecraft:cocoa", "minecraft:carrots", "minecraft:potatoes", "minecraft:chorus_plant", "minecraft:chorus_flower", "minecraft:torchflower_crop", "minecraft:pitcher_crop", "minecraft:beetroots", "minecraft:sweet_berry_bush", "minecraft:warped_fungus", "minecraft:crimson_fungus", "minecraft:weeping_vines", "minecraft:weeping_vines_plant", "minecraft:twisting_vines", "minecraft:twisting_vines_plant", "minecraft:cave_vines", "minecraft:cave_vines_plant", "minecraft:spore_blossom", "minecraft:azalea", "minecraft:flowering_azalea", "minecraft:moss_carpet", "minecraft:pink_petals", "minecraft:wildflowers", "minecraft:big_dripleaf", "minecraft:big_dripleaf_stem", "minecraft:small_dripleaf"]) } })),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(8)), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:delta",
			feature: Feature::Delta(Delta { contents: s("minecraft:lava"), rim: s("minecraft:magma_block"), size: IntProvider::Uniform { min: 3, max: 7 }, rim_size: IntProvider::Uniform { min: 0, max: 2 } }),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(40)), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:glowstone",
			feature: Feature::NeighborSpread(Box::new(NeighborSpread { block: PlantStateProvider::Constant(s("minecraft:glowstone")), accepted_neighbors: BlockSet::blocks(["minecraft:glowstone"]), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, attempts: IntProvider::Constant(1500), xz_offset: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y_offset: IntProvider::Uniform { min: -11, max: 0 } })),
			placement: vec![Placement::Count(IntProvider::Constant(10)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, 1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:basalt", "minecraft:blackstone"]) }])), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:glowstone_extra",
			feature: Feature::NeighborSpread(Box::new(NeighborSpread { block: PlantStateProvider::Constant(s("minecraft:glowstone")), accepted_neighbors: BlockSet::blocks(["minecraft:glowstone"]), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, attempts: IntProvider::Constant(1500), xz_offset: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y_offset: IntProvider::Uniform { min: -11, max: 0 } })),
			placement: vec![Placement::Count(IntProvider::BiasedToBottom { min: 0, max: 9 }), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(4), max: VerticalAnchor::BelowTop(4) })), Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, 1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:basalt", "minecraft:blackstone"]) }])), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:large_basalt_columns",
			feature: Feature::Selector(Selector::Weighted(vec![(PlacedFeature { key: "", feature: Feature::SteppedColumnCluster(Box::new(SteppedColumnCluster { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), continue_through: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:basalt"]) }, can_replace: BlockPredicate::AnyOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:lava"]) }, BlockPredicate::HeightRange { min: HeightAnchor::Anchor(VerticalAnchor::AboveBottom(0)), max: HeightAnchor::RelativeToSeaLevel(0) }])]), cannot_place_on: BlockSet::tag("minecraft:cannot_place_basalt_pillar_on"), cluster_reach: IntProvider::Constant(5), column_count: IntProvider::Constant(50), column_reach: IntProvider::Uniform { min: 2, max: 3 }, height: IntProvider::Uniform { min: 5, max: 10 } })), placement: vec![] }, 9), (PlacedFeature { key: "", feature: Feature::SteppedColumnCluster(Box::new(SteppedColumnCluster { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), continue_through: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:basalt"]) }, can_replace: BlockPredicate::AnyOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:lava"]) }, BlockPredicate::HeightRange { min: HeightAnchor::Anchor(VerticalAnchor::AboveBottom(0)), max: HeightAnchor::RelativeToSeaLevel(0) }])]), cannot_place_on: BlockSet::tag("minecraft:cannot_place_basalt_pillar_on"), cluster_reach: IntProvider::Constant(8), column_count: IntProvider::Constant(15), column_reach: IntProvider::Uniform { min: 2, max: 3 }, height: IntProvider::Uniform { min: 5, max: 10 } })), placement: vec![] }, 1)])),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(2)), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:nether_sprouts",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:nether_sprouts"))),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(4)), Placement::Biome, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::tag("minecraft:nylium") }), Placement::Count(IntProvider::Constant(64)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:ore_ancient_debris_large",
			feature: Feature::ScatteredOre(Ore { targets: vec![(RuleTest::Blocks(BlockSet::tag("minecraft:base_stone_nether")), s("minecraft:ancient_debris"))], size: 3, discard_chance: 1.0 }),
			placement: vec![Placement::InSquare, Placement::HeightRange(HeightProvider::Trapezoid { min: VerticalAnchor::Absolute(8), max: VerticalAnchor::Absolute(24), plateau: 0 }), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_blackstone",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:blackstone"))], size: 33, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(2)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::Absolute(5), max: VerticalAnchor::Absolute(31) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_debris_small",
			feature: Feature::ScatteredOre(Ore { targets: vec![(RuleTest::Blocks(BlockSet::tag("minecraft:base_stone_nether")), s("minecraft:ancient_debris"))], size: 2, discard_chance: 1.0 }),
			placement: vec![Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(8), max: VerticalAnchor::BelowTop(8) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_gold_deltas",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:nether_gold_ore"))], size: 10, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(20)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_gold_nether",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:nether_gold_ore"))], size: 10, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(10)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_gravel_nether",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:gravel"))], size: 33, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(2)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::Absolute(5), max: VerticalAnchor::Absolute(41) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_magma",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:magma_block"))], size: 33, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(4)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::Absolute(27), max: VerticalAnchor::Absolute(36) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_quartz_deltas",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:nether_quartz_ore"))], size: 14, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(32)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_quartz_nether",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:nether_quartz_ore"))], size: 14, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(16)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:ore_soul_sand",
			feature: Feature::Ore(Ore { targets: vec![(RuleTest::Blocks(BlockSet::blocks(["minecraft:netherrack"])), s("minecraft:soul_sand"))], size: 12, discard_chance: 0.0 }),
			placement: vec![Placement::Count(IntProvider::Constant(12)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::Absolute(31) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:patch_crimson_roots",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:crimson_roots"))),
			placement: vec![Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:patch_fire",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:fire[age=0,east=false,north=false,south=false,up=false,west=false]"))),
			placement: vec![Placement::Count(IntProvider::Uniform { min: 0, max: 5 }), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(4), max: VerticalAnchor::BelowTop(4) })), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::blocks(["minecraft:netherrack"]) }]))],
		},
		PlacedFeature {
			key: "minecraft:patch_soul_fire",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:soul_fire"))),
			placement: vec![Placement::Count(IntProvider::Uniform { min: 0, max: 5 }), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(4), max: VerticalAnchor::BelowTop(4) })), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::blocks(["minecraft:soul_soil"]) }]))],
		},
		PlacedFeature {
			key: "minecraft:red_mushroom_nether",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:red_mushroom"))),
			placement: vec![Placement::Rarity(2), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:red_mushroom_normal",
			feature: Feature::SimpleBlock(PlantStateProvider::Constant(s("minecraft:red_mushroom"))),
			placement: vec![Placement::Rarity(512), Placement::InSquare, Placement::Heightmap(HeightmapType::MotionBlocking), Placement::Biome, Placement::Count(IntProvider::Constant(96)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:small_basalt_columns",
			feature: Feature::Selector(Selector::Weighted(vec![(PlacedFeature { key: "", feature: Feature::SteppedColumnCluster(Box::new(SteppedColumnCluster { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), continue_through: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:basalt"]) }, can_replace: BlockPredicate::AnyOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:lava"]) }, BlockPredicate::HeightRange { min: HeightAnchor::Anchor(VerticalAnchor::AboveBottom(0)), max: HeightAnchor::RelativeToSeaLevel(0) }])]), cannot_place_on: BlockSet::tag("minecraft:cannot_place_basalt_pillar_on"), cluster_reach: IntProvider::Constant(5), column_count: IntProvider::Constant(50), column_reach: IntProvider::Constant(1), height: IntProvider::Uniform { min: 1, max: 4 } })), placement: vec![] }, 9), (PlacedFeature { key: "", feature: Feature::SteppedColumnCluster(Box::new(SteppedColumnCluster { block: PlantStateProvider::Constant(s("minecraft:basalt[axis=y]")), continue_through: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:basalt"]) }, can_replace: BlockPredicate::AnyOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:lava"]) }, BlockPredicate::HeightRange { min: HeightAnchor::Anchor(VerticalAnchor::AboveBottom(0)), max: HeightAnchor::RelativeToSeaLevel(0) }])]), cannot_place_on: BlockSet::tag("minecraft:cannot_place_basalt_pillar_on"), cluster_reach: IntProvider::Constant(8), column_count: IntProvider::Constant(15), column_reach: IntProvider::Constant(1), height: IntProvider::Uniform { min: 1, max: 4 } })), placement: vec![] }, 1)])),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(4)), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:spring_closed",
			feature: Feature::Spring(Spring { state: s("minecraft:lava"), requires_block_below: false, rock_count: 5, hole_count: 0, valid_blocks: BlockSet::blocks(["minecraft:netherrack"]) }),
			placement: vec![Placement::Count(IntProvider::Constant(16)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:spring_closed_double",
			feature: Feature::Spring(Spring { state: s("minecraft:lava"), requires_block_below: false, rock_count: 5, hole_count: 0, valid_blocks: BlockSet::blocks(["minecraft:netherrack"]) }),
			placement: vec![Placement::Count(IntProvider::Constant(32)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(10), max: VerticalAnchor::BelowTop(10) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:spring_delta",
			feature: Feature::Spring(Spring { state: s("minecraft:lava"), requires_block_below: true, rock_count: 4, hole_count: 1, valid_blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:soul_sand", "minecraft:gravel", "minecraft:magma_block", "minecraft:blackstone"]) }),
			placement: vec![Placement::Count(IntProvider::Constant(16)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(4), max: VerticalAnchor::BelowTop(4) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:spring_lava",
			feature: Feature::Spring(Spring { state: s("minecraft:lava"), requires_block_below: true, rock_count: 4, hole_count: 1, valid_blocks: BlockSet::blocks(["minecraft:stone", "minecraft:granite", "minecraft:diorite", "minecraft:andesite", "minecraft:deepslate", "minecraft:tuff", "minecraft:calcite", "minecraft:dirt"]) }),
			placement: vec![Placement::Count(IntProvider::Constant(20)), Placement::InSquare, Placement::HeightRange(HeightProvider::VeryBiasedToBottom { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(8), inner: 8 }), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:spring_open",
			feature: Feature::Spring(Spring { state: s("minecraft:lava"), requires_block_below: false, rock_count: 4, hole_count: 1, valid_blocks: BlockSet::blocks(["minecraft:netherrack"]) }),
			placement: vec![Placement::Count(IntProvider::Constant(8)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(4), max: VerticalAnchor::BelowTop(4) })), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:twisting_vines",
			feature: Feature::BlockColumn(BlockColumn { layers: vec![(IntProvider::WeightedList(vec![(IntProvider::Uniform { min: 0, max: 7 }, 10), (IntProvider::Uniform { min: 1, max: 15 }, 2), (IntProvider::Constant(0), 3)]), PlantStateProvider::Constant(s("minecraft:twisting_vines_plant"))), (IntProvider::Constant(1), PlantStateProvider::RandomizedInt { source: Box::new(PlantStateProvider::Constant(s("minecraft:twisting_vines[age=0]"))), property: "age", values: IntProvider::Uniform { min: 17, max: 25 } })], direction: BlockFace::Top, allowed_placement: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, prioritize_tip: true }),
			placement: vec![Placement::Count(IntProvider::Constant(10)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:warped_nylium", "minecraft:warped_wart_block"]) }])), Placement::Count(IntProvider::Constant(64)), Placement::Offset { x: IntProvider::Uniform { min: -8, max: 8 }, y: IntProvider::Uniform { min: -4, max: 4 }, z: IntProvider::Uniform { min: -8, max: 8 } }, Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(-1), z: IntProvider::Constant(0) }, Placement::EnvironmentScan { step: -1, target: BlockPredicate::Not(Box::new(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })), allowed: BlockPredicate::True, max_steps: 32 }, Placement::Offset { x: IntProvider::Constant(0), y: IntProvider::Constant(1), z: IntProvider::Constant(0) }, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:warped_nylium", "minecraft:warped_wart_block"]) }]))],
		},
		PlacedFeature {
			key: "minecraft:warped_forest_vegetation",
			feature: Feature::SimpleBlock(PlantStateProvider::Weighted(vec![(s("minecraft:warped_roots"), 85), (s("minecraft:crimson_roots"), 1), (s("minecraft:warped_fungus"), 13), (s("minecraft:crimson_fungus"), 1)])),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(5)), Placement::Biome, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, -1, 0), blocks: BlockSet::tag("minecraft:nylium") }), Placement::Count(IntProvider::Constant(64)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -3, max: 3, plateau: 0 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") })],
		},
		PlacedFeature {
			key: "minecraft:warped_fungi",
			feature: Feature::HugeFungus(Box::new(HugeFungus { valid_base: s("minecraft:warped_nylium"), stem: s("minecraft:warped_stem"), hat: s("minecraft:warped_wart_block"), decor: s("minecraft:shroomlight"), replaceable_blocks: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::blocks(["minecraft:oak_sapling", "minecraft:spruce_sapling", "minecraft:birch_sapling", "minecraft:jungle_sapling", "minecraft:acacia_sapling", "minecraft:cherry_sapling", "minecraft:dark_oak_sapling", "minecraft:pale_oak_sapling", "minecraft:mangrove_propagule", "minecraft:dandelion", "minecraft:torchflower", "minecraft:poppy", "minecraft:blue_orchid", "minecraft:allium", "minecraft:azure_bluet", "minecraft:red_tulip", "minecraft:orange_tulip", "minecraft:white_tulip", "minecraft:pink_tulip", "minecraft:oxeye_daisy", "minecraft:cornflower", "minecraft:wither_rose", "minecraft:lily_of_the_valley", "minecraft:brown_mushroom", "minecraft:red_mushroom", "minecraft:wheat", "minecraft:sugar_cane", "minecraft:attached_pumpkin_stem", "minecraft:attached_melon_stem", "minecraft:pumpkin_stem", "minecraft:melon_stem", "minecraft:lily_pad", "minecraft:nether_wart", "minecraft:cocoa", "minecraft:carrots", "minecraft:potatoes", "minecraft:chorus_plant", "minecraft:chorus_flower", "minecraft:torchflower_crop", "minecraft:pitcher_crop", "minecraft:beetroots", "minecraft:sweet_berry_bush", "minecraft:warped_fungus", "minecraft:crimson_fungus", "minecraft:weeping_vines", "minecraft:weeping_vines_plant", "minecraft:twisting_vines", "minecraft:twisting_vines_plant", "minecraft:cave_vines", "minecraft:cave_vines_plant", "minecraft:spore_blossom", "minecraft:azalea", "minecraft:flowering_azalea", "minecraft:moss_carpet", "minecraft:pink_petals", "minecraft:wildflowers", "minecraft:big_dripleaf", "minecraft:big_dripleaf_stem", "minecraft:small_dripleaf"]) } })),
			placement: vec![Placement::CountOnEveryLayer(IntProvider::Constant(8)), Placement::Biome],
		},
		PlacedFeature {
			key: "minecraft:weeping_vines",
			feature: Feature::Overlay(vec![PlacedFeature { key: "", feature: Feature::NeighborSpread(Box::new(NeighborSpread { block: PlantStateProvider::Constant(s("minecraft:nether_wart_block")), accepted_neighbors: BlockSet::blocks(["minecraft:netherrack", "minecraft:nether_wart_block"]), can_replace: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, attempts: IntProvider::Constant(200), xz_offset: IntProvider::Trapezoid { min: -5, max: 5, plateau: 0 }, y_offset: IntProvider::Trapezoid { min: -4, max: 1, plateau: 3 } })), placement: vec![] }, PlacedFeature { key: "", feature: Feature::BlockColumn(BlockColumn { layers: vec![(IntProvider::WeightedList(vec![(IntProvider::Uniform { min: 1, max: 8 }, 10), (IntProvider::Uniform { min: 2, max: 17 }, 2), (IntProvider::Constant(1), 3)]), PlantStateProvider::Constant(s("minecraft:weeping_vines_plant"))), (IntProvider::Constant(1), PlantStateProvider::RandomizedInt { source: Box::new(PlantStateProvider::Constant(s("minecraft:weeping_vines[age=0]"))), property: "age", values: IntProvider::Uniform { min: 17, max: 25 } })], direction: BlockFace::Bottom, allowed_placement: BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, prioritize_tip: true }), placement: vec![Placement::Count(IntProvider::Constant(100)), Placement::Offset { x: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 }, y: IntProvider::Trapezoid { min: -4, max: 1, plateau: 3 }, z: IntProvider::Trapezoid { min: -7, max: 7, plateau: 0 } }, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, 1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:nether_wart_block"]) }]))] }]),
			placement: vec![Placement::Count(IntProvider::Constant(10)), Placement::InSquare, Placement::HeightRange(HeightProvider::Uniform(UniformHeight { min: VerticalAnchor::AboveBottom(0), max: VerticalAnchor::BelowTop(0) })), Placement::Biome, Placement::BlockPredicate(BlockPredicate::AllOf(vec![BlockPredicate::MatchingBlocks { offset: (0, 0, 0), blocks: BlockSet::tag("minecraft:air") }, BlockPredicate::MatchingBlocks { offset: (0, 1, 0), blocks: BlockSet::blocks(["minecraft:netherrack", "minecraft:nether_wart_block"]) }]))],
		},
	]
}
