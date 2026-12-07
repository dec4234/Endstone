//! The vanilla 26.3 template pools, processor lists, and pool aliases. `testdata/pools.py` writes
//! this file from the data pack.

use super::jigsaw::{Alias, Element, Pool, Projection};
use super::processor::{PosTest, Processor, Rule, RuleTest};

static RULES_1: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_tiles", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_tiles",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:soul_lantern", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
];
static RULES_2: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_tiles", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_tiles",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:soul_lantern", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
];
static RULES_3: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_tiles", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_deepslate_tiles",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:deepslate_tile_slab", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:soul_lantern", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
];
static RULES_4: [Rule; 5] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gold_block", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_5: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:magma_block", 0.75),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:cracked_polished_blackstone_bricks", 0.15),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_6: [Rule; 2] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
];
static RULES_7: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:chiseled_polished_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gold_block", 0.6),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_8: [Rule; 2] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:beetroots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:melon_stem",
		append_loot: None,
	},
];
static RULES_9: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:carrots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:beetroots",
		append_loot: None,
	},
];
static RULES_10: [Rule; 1] = [Rule {
	input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:melon_stem",
	append_loot: None,
}];
static RULES_11: [Rule; 2] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:carrots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.8),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
];
static RULES_12: [Rule; 2] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:pumpkin_stem",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
];
static RULES_13: [Rule; 1] = [Rule {
	input: RuleTest::Block("minecraft:coal_ore"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:deepslate_diamond_ore",
	append_loot: None,
}];
static RULES_14: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:gold_block", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::AlwaysTrue,
		location: RuleTest::AlwaysTrue,
		position: PosTest::AxisAligned {
			min_chance: 0.0,
			max_chance: 0.05,
			min_dist: 0,
			max_dist: 100,
			axis: 'y',
		},
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
];
static RULES_15: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
];
static RULES_16: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_17: [Rule; 1] = [Rule {
	input: RuleTest::RandomBlock("minecraft:cobblestone", 0.1),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:mossy_cobblestone",
	append_loot: None,
}];
static RULES_18: [Rule; 1] = [Rule {
	input: RuleTest::RandomBlock("minecraft:cobblestone", 0.2),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:mossy_cobblestone",
	append_loot: None,
}];
static RULES_19: [Rule; 1] = [Rule {
	input: RuleTest::RandomBlock("minecraft:cobblestone", 0.7),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:mossy_cobblestone",
	append_loot: None,
}];
static RULES_20: [Rule; 7] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.4),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gold_block", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_21: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.15),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
];
static RULES_22: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:chiseled_polished_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gold_block", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_23: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.0001),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_24: [Rule; 4] = [
	Rule {
		input: RuleTest::Block("minecraft:dirt_path"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:oak_planks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:dirt_path", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:grass_block",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:grass_block"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:dirt"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
];
static RULES_25: [Rule; 4] = [
	Rule {
		input: RuleTest::Block("minecraft:dirt_path"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:acacia_planks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:dirt_path", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:grass_block",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:grass_block"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:dirt"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
];
static RULES_26: [Rule; 5] = [
	Rule {
		input: RuleTest::Block("minecraft:dirt_path"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:spruce_planks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:dirt_path"),
		location: RuleTest::Block("minecraft:ice"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:spruce_planks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:dirt_path", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:grass_block",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:grass_block"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:dirt"),
		location: RuleTest::Block("minecraft:water"),
		position: PosTest::AlwaysTrue,
		output: "minecraft:water",
		append_loot: None,
	},
];
static RULES_27: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:gravel", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:dirt",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gravel", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:coarse_dirt",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:mud_bricks", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:packed_mud",
		append_loot: None,
	},
];
static RULES_29: [Rule; 1] = [Rule {
	input: RuleTest::Tag("minecraft:trail_ruins_replaceable"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_gravel",
	append_loot: Some("minecraft:archaeology/trail_ruins_common"),
}];
static DELEGATE_28: Processor = Processor::Rule(&RULES_29);
static RULES_31: [Rule; 1] = [Rule {
	input: RuleTest::Tag("minecraft:trail_ruins_replaceable"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_gravel",
	append_loot: Some("minecraft:archaeology/trail_ruins_rare"),
}];
static DELEGATE_30: Processor = Processor::Rule(&RULES_31);
static RULES_32: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:gravel", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:dirt",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gravel", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:coarse_dirt",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:mud_bricks", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:packed_mud",
		append_loot: None,
	},
];
static RULES_34: [Rule; 1] = [Rule {
	input: RuleTest::Tag("minecraft:trail_ruins_replaceable"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_gravel",
	append_loot: Some("minecraft:archaeology/trail_ruins_common"),
}];
static DELEGATE_33: Processor = Processor::Rule(&RULES_34);
static RULES_36: [Rule; 1] = [Rule {
	input: RuleTest::Tag("minecraft:trail_ruins_replaceable"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_gravel",
	append_loot: Some("minecraft:archaeology/trail_ruins_common"),
}];
static DELEGATE_35: Processor = Processor::Rule(&RULES_36);
static RULES_37: [Rule; 4] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:polished_blackstone_bricks", 0.35),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:chiseled_polished_blackstone", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cracked_polished_blackstone_bricks",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:gilded_blackstone", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:blackstone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:blackstone", 0.01),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:gilded_blackstone",
		append_loot: None,
	},
];
static RULES_38: [Rule; 3] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:waxed_copper_bulb", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:waxed_oxidized_copper_bulb[lit=true,powered=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:waxed_copper_bulb", 0.33333334),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:waxed_weathered_copper_bulb[lit=true,powered=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:waxed_copper_bulb", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:waxed_exposed_copper_bulb[lit=true,powered=false]",
		append_loot: None,
	},
];
static RULES_39: [Rule; 10] = [
	Rule {
		input: RuleTest::Tag("minecraft:doors"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:wall_torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:smooth_sandstone", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:cut_sandstone", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:terracotta", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:smooth_sandstone_stairs", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:smooth_sandstone_slab", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:beetroots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:melon_stem",
		append_loot: None,
	},
];
static RULES_40: [Rule; 17] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:cobblestone", 0.8),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:mossy_cobblestone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Tag("minecraft:doors"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:wall_torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:cobblestone", 0.07),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:mossy_cobblestone", 0.07),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:white_terracotta", 0.07),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:oak_log", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:oak_planks", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:oak_stairs", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:stripped_oak_log", 0.02),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:glass_pane", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:carrots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:beetroots",
		append_loot: None,
	},
];
static RULES_41: [Rule; 14] = [
	Rule {
		input: RuleTest::Tag("minecraft:doors"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:wall_torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:acacia_planks", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:acacia_stairs", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:acacia_log", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:acacia_wood", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:orange_terracotta", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:yellow_terracotta", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:red_terracotta", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:glass_pane", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:melon_stem",
		append_loot: None,
	},
];
static RULES_42: [Rule; 13] = [
	Rule {
		input: RuleTest::Tag("minecraft:doors"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:wall_torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:lantern"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:spruce_planks", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:spruce_slab", 0.4),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:stripped_spruce_log", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:stripped_spruce_wood", 0.05),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:glass_pane", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.1),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:carrots",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.8),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
];
static RULES_43: [Rule; 12] = [
	Rule {
		input: RuleTest::RandomBlock("minecraft:cobblestone", 0.8),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:mossy_cobblestone",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Tag("minecraft:doors"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:wall_torch"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:air",
		append_loot: None,
	},
	Rule {
		input: RuleTest::Block("minecraft:campfire"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:campfire[facing=north,lit=false,signal_fire=false,waterlogged=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:cobblestone", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:spruce_log", 0.08),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:glass_pane", 0.5),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:cobweb",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::State("minecraft:glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]"),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:brown_stained_glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.3),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:pumpkin_stem",
		append_loot: None,
	},
	Rule {
		input: RuleTest::RandomBlock("minecraft:wheat", 0.2),
		location: RuleTest::AlwaysTrue,
		position: PosTest::AlwaysTrue,
		output: "minecraft:potatoes",
		append_loot: None,
	},
];
static INLINE_1: [Processor; 0] = [];
static INLINE_2: [Processor; 0] = [];
static INLINE_3: [Processor; 0] = [];
static INLINE_4: [Processor; 0] = [];
static INLINE_5: [Processor; 0] = [];
static INLINE_6: [Processor; 0] = [];
static INLINE_7: [Processor; 0] = [];
static INLINE_8: [Processor; 0] = [];
static INLINE_9: [Processor; 0] = [];
static INLINE_10: [Processor; 0] = [];
static INLINE_11: [Processor; 0] = [];
static INLINE_12: [Processor; 0] = [];
static INLINE_13: [Processor; 0] = [];
static INLINE_14: [Processor; 0] = [];
static INLINE_15: [Processor; 0] = [];
static INLINE_16: [Processor; 0] = [];
static INLINE_17: [Processor; 0] = [];
static INLINE_18: [Processor; 0] = [];
static INLINE_19: [Processor; 0] = [];
static INLINE_20: [Processor; 0] = [];
static INLINE_21: [Processor; 0] = [];
static INLINE_22: [Processor; 0] = [];
static INLINE_23: [Processor; 0] = [];
static INLINE_24: [Processor; 0] = [];
static INLINE_25: [Processor; 0] = [];
static INLINE_26: [Processor; 0] = [];
static INLINE_27: [Processor; 0] = [];
static INLINE_28: [Processor; 0] = [];
static INLINE_29: [Processor; 0] = [];
static INLINE_30: [Processor; 0] = [];
static INLINE_31: [Processor; 0] = [];
static INLINE_32: [Processor; 0] = [];
static INLINE_33: [Processor; 0] = [];
static INLINE_34: [Processor; 0] = [];
static INLINE_35: [Processor; 0] = [];
static INLINE_36: [Processor; 0] = [];
static INLINE_37: [Processor; 0] = [];
static INLINE_38: [Processor; 0] = [];
static INLINE_39: [Processor; 0] = [];
static INLINE_40: [Processor; 0] = [];
static INLINE_41: [Processor; 0] = [];
static INLINE_42: [Processor; 0] = [];
static INLINE_43: [Processor; 0] = [];
static INLINE_44: [Processor; 0] = [];
static INLINE_45: [Processor; 0] = [];
static INLINE_46: [Processor; 0] = [];
static INLINE_47: [Processor; 0] = [];
static INLINE_48: [Processor; 0] = [];
static INLINE_49: [Processor; 0] = [];
static INLINE_50: [Processor; 0] = [];
static INLINE_51: [Processor; 0] = [];
static INLINE_52: [Processor; 0] = [];
static INLINE_53: [Processor; 0] = [];
static INLINE_54: [Processor; 0] = [];
static INLINE_55: [Processor; 0] = [];
static INLINE_56: [Processor; 0] = [];
static INLINE_57: [Processor; 0] = [];
static INLINE_58: [Processor; 0] = [];
static INLINE_59: [Processor; 0] = [];
static INLINE_60: [Processor; 0] = [];
static INLINE_61: [Processor; 0] = [];
static INLINE_62: [Processor; 0] = [];
static INLINE_63: [Processor; 0] = [];
static INLINE_64: [Processor; 0] = [];
static INLINE_65: [Processor; 0] = [];
static INLINE_66: [Processor; 0] = [];
static INLINE_67: [Processor; 0] = [];
static INLINE_68: [Processor; 0] = [];
static INLINE_69: [Processor; 0] = [];
static INLINE_70: [Processor; 0] = [];
static INLINE_71: [Processor; 0] = [];
static INLINE_72: [Processor; 0] = [];
static INLINE_73: [Processor; 0] = [];
static INLINE_74: [Processor; 0] = [];
static INLINE_75: [Processor; 0] = [];
static INLINE_76: [Processor; 0] = [];
static INLINE_77: [Processor; 0] = [];
static INLINE_78: [Processor; 0] = [];
static INLINE_79: [Processor; 0] = [];
static INLINE_80: [Processor; 0] = [];
static INLINE_81: [Processor; 0] = [];
static INLINE_82: [Processor; 0] = [];
static INLINE_83: [Processor; 0] = [];
static INLINE_84: [Processor; 0] = [];
static INLINE_85: [Processor; 0] = [];
static INLINE_86: [Processor; 0] = [];
static INLINE_87: [Processor; 0] = [];
static INLINE_88: [Processor; 0] = [];
static INLINE_89: [Processor; 0] = [];
static INLINE_90: [Processor; 0] = [];
static INLINE_91: [Processor; 0] = [];
static INLINE_92: [Processor; 0] = [];
static INLINE_93: [Processor; 0] = [];
static INLINE_94: [Processor; 0] = [];
static INLINE_95: [Processor; 0] = [];
static INLINE_96: [Processor; 0] = [];
static INLINE_97: [Processor; 0] = [];
static INLINE_98: [Processor; 0] = [];
static INLINE_99: [Processor; 0] = [];
static INLINE_100: [Processor; 0] = [];
static INLINE_101: [Processor; 0] = [];
static INLINE_102: [Processor; 0] = [];
static INLINE_103: [Processor; 0] = [];
static INLINE_104: [Processor; 0] = [];
static INLINE_105: [Processor; 0] = [];
static INLINE_106: [Processor; 0] = [];
static INLINE_107: [Processor; 0] = [];
static INLINE_108: [Processor; 0] = [];
static INLINE_109: [Processor; 0] = [];
static INLINE_110: [Processor; 0] = [];
static INLINE_111: [Processor; 0] = [];
static INLINE_112: [Processor; 0] = [];
static INLINE_113: [Processor; 0] = [];
static INLINE_114: [Processor; 0] = [];
static INLINE_115: [Processor; 0] = [];
static INLINE_116: [Processor; 0] = [];
static INLINE_117: [Processor; 0] = [];
static INLINE_118: [Processor; 0] = [];
static INLINE_119: [Processor; 0] = [];
static INLINE_120: [Processor; 0] = [];
static INLINE_121: [Processor; 0] = [];
static INLINE_122: [Processor; 0] = [];
static INLINE_123: [Processor; 0] = [];
static INLINE_124: [Processor; 0] = [];
static INLINE_125: [Processor; 0] = [];
static INLINE_126: [Processor; 0] = [];
static INLINE_127: [Processor; 0] = [];
static INLINE_128: [Processor; 0] = [];
static INLINE_129: [Processor; 0] = [];
static INLINE_130: [Processor; 0] = [];
static INLINE_131: [Processor; 0] = [];
static INLINE_132: [Processor; 0] = [];
static INLINE_133: [Processor; 0] = [];
static INLINE_134: [Processor; 0] = [];
static INLINE_135: [Processor; 0] = [];
static INLINE_136: [Processor; 0] = [];
static INLINE_137: [Processor; 0] = [];
static INLINE_138: [Processor; 0] = [];
static INLINE_139: [Processor; 0] = [];
static INLINE_140: [Processor; 0] = [];
static INLINE_141: [Processor; 0] = [];
static INLINE_142: [Processor; 0] = [];
static INLINE_143: [Processor; 0] = [];
static INLINE_144: [Processor; 0] = [];
static INLINE_145: [Processor; 0] = [];
static INLINE_146: [Processor; 0] = [];
static INLINE_147: [Processor; 0] = [];
static INLINE_148: [Processor; 0] = [];
static INLINE_149: [Processor; 0] = [];
static INLINE_150: [Processor; 0] = [];
static INLINE_151: [Processor; 0] = [];
static INLINE_152: [Processor; 0] = [];
static INLINE_153: [Processor; 0] = [];
static INLINE_154: [Processor; 0] = [];
static INLINE_155: [Processor; 0] = [];
static INLINE_156: [Processor; 0] = [];
static INLINE_157: [Processor; 0] = [];
static INLINE_158: [Processor; 0] = [];
static INLINE_159: [Processor; 0] = [];
static INLINE_160: [Processor; 0] = [];
static INLINE_161: [Processor; 0] = [];
static INLINE_162: [Processor; 0] = [];
static INLINE_163: [Processor; 0] = [];
static INLINE_164: [Processor; 0] = [];
static INLINE_165: [Processor; 0] = [];
static INLINE_166: [Processor; 0] = [];
static INLINE_167: [Processor; 0] = [];
static INLINE_168: [Processor; 0] = [];
static INLINE_169: [Processor; 0] = [];
static INLINE_170: [Processor; 0] = [];
static INLINE_171: [Processor; 0] = [];
static INLINE_172: [Processor; 0] = [];
static INLINE_173: [Processor; 0] = [];
static INLINE_174: [Processor; 0] = [];
static INLINE_175: [Processor; 0] = [];
static INLINE_176: [Processor; 0] = [];
static INLINE_177: [Processor; 0] = [];
static INLINE_178: [Processor; 0] = [];
static INLINE_179: [Processor; 0] = [];
static INLINE_180: [Processor; 0] = [];
static INLINE_181: [Processor; 0] = [];
static INLINE_182: [Processor; 0] = [];
static INLINE_183: [Processor; 0] = [];
static INLINE_184: [Processor; 0] = [];
static INLINE_185: [Processor; 0] = [];
static INLINE_186: [Processor; 0] = [];
static INLINE_187: [Processor; 0] = [];
static INLINE_188: [Processor; 0] = [];
static INLINE_189: [Processor; 0] = [];
static INLINE_190: [Processor; 0] = [];
static INLINE_191: [Processor; 0] = [];
static INLINE_192: [Processor; 0] = [];
static INLINE_193: [Processor; 0] = [];
static INLINE_194: [Processor; 0] = [];
static INLINE_195: [Processor; 0] = [];
static INLINE_196: [Processor; 0] = [];
static INLINE_197: [Processor; 0] = [];
static INLINE_198: [Processor; 0] = [];
static INLINE_199: [Processor; 0] = [];
static INLINE_200: [Processor; 0] = [];
static INLINE_201: [Processor; 0] = [];
static INLINE_202: [Processor; 0] = [];
static INLINE_203: [Processor; 0] = [];
static INLINE_204: [Processor; 0] = [];
static INLINE_205: [Processor; 0] = [];
static INLINE_206: [Processor; 0] = [];
static INLINE_207: [Processor; 0] = [];
static INLINE_208: [Processor; 0] = [];
static INLINE_209: [Processor; 0] = [];
static INLINE_210: [Processor; 0] = [];
static INLINE_211: [Processor; 0] = [];
static INLINE_212: [Processor; 0] = [];
static INLINE_213: [Processor; 0] = [];
static INLINE_214: [Processor; 0] = [];
static INLINE_215: [Processor; 0] = [];
static INLINE_216: [Processor; 0] = [];
static INLINE_217: [Processor; 0] = [];
static INLINE_218: [Processor; 0] = [];
static INLINE_219: [Processor; 0] = [];
static INLINE_220: [Processor; 0] = [];
static INLINE_221: [Processor; 0] = [];
static INLINE_222: [Processor; 0] = [];
static INLINE_223: [Processor; 0] = [];
static INLINE_224: [Processor; 0] = [];
static INLINE_225: [Processor; 0] = [];
static INLINE_226: [Processor; 0] = [];
static INLINE_227: [Processor; 0] = [];
static INLINE_228: [Processor; 0] = [];
static INLINE_229: [Processor; 0] = [];
static INLINE_230: [Processor; 0] = [];
static INLINE_231: [Processor; 0] = [];
static INLINE_232: [Processor; 0] = [];
static INLINE_233: [Processor; 0] = [];
static INLINE_234: [Processor; 0] = [];
static INLINE_235: [Processor; 0] = [];
static INLINE_236: [Processor; 0] = [];
static INLINE_237: [Processor; 0] = [];
static INLINE_238: [Processor; 0] = [];
static INLINE_239: [Processor; 0] = [];
static INLINE_240: [Processor; 0] = [];
static INLINE_241: [Processor; 0] = [];
static INLINE_242: [Processor; 0] = [];
static INLINE_243: [Processor; 0] = [];
static INLINE_244: [Processor; 0] = [];
static INLINE_245: [Processor; 0] = [];
static INLINE_246: [Processor; 0] = [];
static INLINE_247: [Processor; 0] = [];
static INLINE_248: [Processor; 0] = [];
static INLINE_249: [Processor; 0] = [];
static INLINE_250: [Processor; 0] = [];
static INLINE_251: [Processor; 0] = [];
static INLINE_252: [Processor; 0] = [];
static INLINE_253: [Processor; 0] = [];
static INLINE_254: [Processor; 0] = [];
static INLINE_255: [Processor; 0] = [];
static INLINE_256: [Processor; 0] = [];
static INLINE_257: [Processor; 0] = [];
static INLINE_258: [Processor; 0] = [];
static INLINE_259: [Processor; 0] = [];
static INLINE_260: [Processor; 0] = [];
static INLINE_261: [Processor; 0] = [];
static INLINE_262: [Processor; 0] = [];
static INLINE_263: [Processor; 0] = [];
static INLINE_264: [Processor; 0] = [];
static INLINE_265: [Processor; 0] = [];
static INLINE_266: [Processor; 0] = [];
static INLINE_267: [Processor; 0] = [];
static INLINE_268: [Processor; 0] = [];
static INLINE_269: [Processor; 0] = [];
static INLINE_270: [Processor; 0] = [];
static INLINE_271: [Processor; 0] = [];
static INLINE_272: [Processor; 0] = [];
static INLINE_273: [Processor; 0] = [];
static INLINE_274: [Processor; 0] = [];
static INLINE_275: [Processor; 0] = [];
static INLINE_276: [Processor; 0] = [];
static INLINE_277: [Processor; 0] = [];
static INLINE_278: [Processor; 0] = [];
static INLINE_279: [Processor; 0] = [];
static INLINE_280: [Processor; 0] = [];
static INLINE_281: [Processor; 0] = [];
static INLINE_282: [Processor; 0] = [];
static INLINE_283: [Processor; 0] = [];
static INLINE_284: [Processor; 0] = [];
static INLINE_285: [Processor; 0] = [];
static INLINE_286: [Processor; 0] = [];
static INLINE_287: [Processor; 0] = [];
static INLINE_288: [Processor; 0] = [];
static INLINE_289: [Processor; 0] = [];
static INLINE_290: [Processor; 0] = [];
static INLINE_291: [Processor; 0] = [];
static INLINE_292: [Processor; 0] = [];
static INLINE_293: [Processor; 0] = [];
static INLINE_294: [Processor; 0] = [];
static INLINE_295: [Processor; 0] = [];
static INLINE_296: [Processor; 0] = [];
static INLINE_297: [Processor; 0] = [];
static INLINE_298: [Processor; 0] = [];
static INLINE_299: [Processor; 0] = [];
static INLINE_300: [Processor; 0] = [];
static INLINE_301: [Processor; 0] = [];
static INLINE_302: [Processor; 0] = [];
static INLINE_303: [Processor; 0] = [];
static INLINE_304: [Processor; 0] = [];
static INLINE_305: [Processor; 0] = [];
static INLINE_306: [Processor; 0] = [];
static INLINE_307: [Processor; 0] = [];
static INLINE_308: [Processor; 0] = [];
static INLINE_309: [Processor; 0] = [];
static INLINE_310: [Processor; 0] = [];
static INLINE_311: [Processor; 0] = [];
static INLINE_312: [Processor; 0] = [];
static INLINE_313: [Processor; 0] = [];
static INLINE_314: [Processor; 0] = [];
static INLINE_315: [Processor; 0] = [];
static INLINE_316: [Processor; 0] = [];
static INLINE_317: [Processor; 0] = [];
static INLINE_318: [Processor; 0] = [];
static INLINE_319: [Processor; 0] = [];
static INLINE_320: [Processor; 0] = [];
static INLINE_321: [Processor; 0] = [];
static INLINE_322: [Processor; 0] = [];
static INLINE_323: [Processor; 0] = [];
static INLINE_324: [Processor; 0] = [];
static INLINE_325: [Processor; 0] = [];
static INLINE_326: [Processor; 0] = [];
static INLINE_327: [Processor; 0] = [];
static INLINE_328: [Processor; 0] = [];
static INLINE_329: [Processor; 0] = [];
static INLINE_330: [Processor; 0] = [];
static INLINE_331: [Processor; 0] = [];
static INLINE_332: [Processor; 0] = [];
static INLINE_333: [Processor; 0] = [];
static INLINE_334: [Processor; 0] = [];
static INLINE_335: [Processor; 0] = [];
static INLINE_336: [Processor; 0] = [];
static INLINE_337: [Processor; 0] = [];
static INLINE_338: [Processor; 0] = [];
static INLINE_339: [Processor; 0] = [];
static INLINE_340: [Processor; 0] = [];
static INLINE_341: [Processor; 0] = [];
static INLINE_342: [Processor; 0] = [];
static INLINE_343: [Processor; 0] = [];
static INLINE_344: [Processor; 0] = [];
static INLINE_345: [Processor; 0] = [];
static INLINE_346: [Processor; 0] = [];
static INLINE_347: [Processor; 0] = [];
static INLINE_348: [Processor; 0] = [];
static INLINE_349: [Processor; 0] = [];
static INLINE_350: [Processor; 0] = [];
static INLINE_351: [Processor; 0] = [];
static INLINE_352: [Processor; 0] = [];
static INLINE_353: [Processor; 0] = [];
static INLINE_354: [Processor; 0] = [];
static INLINE_355: [Processor; 0] = [];
static INLINE_356: [Processor; 0] = [];
static INLINE_357: [Processor; 0] = [];
static INLINE_358: [Processor; 0] = [];
static INLINE_359: [Processor; 0] = [];
static INLINE_360: [Processor; 0] = [];
static INLINE_361: [Processor; 0] = [];
static INLINE_362: [Processor; 0] = [];
static INLINE_363: [Processor; 0] = [];
static INLINE_364: [Processor; 0] = [];
static INLINE_365: [Processor; 0] = [];
static INLINE_366: [Processor; 0] = [];
static INLINE_367: [Processor; 0] = [];
static INLINE_368: [Processor; 0] = [];
static INLINE_369: [Processor; 0] = [];
static INLINE_370: [Processor; 0] = [];
static INLINE_371: [Processor; 0] = [];
static INLINE_372: [Processor; 0] = [];
static INLINE_373: [Processor; 0] = [];
static INLINE_374: [Processor; 0] = [];
static INLINE_375: [Processor; 0] = [];
static INLINE_376: [Processor; 0] = [];
static INLINE_377: [Processor; 0] = [];
static INLINE_378: [Processor; 0] = [];
static INLINE_379: [Processor; 0] = [];
static INLINE_380: [Processor; 0] = [];
static INLINE_381: [Processor; 0] = [];
static INLINE_382: [Processor; 0] = [];
static INLINE_383: [Processor; 0] = [];
static INLINE_384: [Processor; 0] = [];
static INLINE_385: [Processor; 0] = [];
static INLINE_386: [Processor; 0] = [];
static INLINE_387: [Processor; 0] = [];
static INLINE_388: [Processor; 0] = [];
static INLINE_389: [Processor; 0] = [];
static INLINE_390: [Processor; 0] = [];
static INLINE_391: [Processor; 0] = [];
static INLINE_392: [Processor; 0] = [];
static INLINE_393: [Processor; 0] = [];
static INLINE_394: [Processor; 0] = [];
static INLINE_395: [Processor; 0] = [];
static INLINE_396: [Processor; 0] = [];
static INLINE_397: [Processor; 0] = [];
static INLINE_398: [Processor; 0] = [];
static INLINE_399: [Processor; 0] = [];
static INLINE_400: [Processor; 0] = [];
static INLINE_401: [Processor; 0] = [];
static INLINE_402: [Processor; 0] = [];
static INLINE_403: [Processor; 0] = [];
static INLINE_404: [Processor; 0] = [];
static INLINE_405: [Processor; 0] = [];
static INLINE_406: [Processor; 0] = [];
static INLINE_407: [Processor; 0] = [];
static INLINE_408: [Processor; 0] = [];
static INLINE_409: [Processor; 0] = [];
static INLINE_410: [Processor; 0] = [];
static INLINE_411: [Processor; 0] = [];
static INLINE_412: [Processor; 0] = [];
static INLINE_413: [Processor; 0] = [];
static INLINE_414: [Processor; 0] = [];
static INLINE_415: [Processor; 0] = [];
static INLINE_416: [Processor; 0] = [];
static INLINE_417: [Processor; 0] = [];
static INLINE_418: [Processor; 0] = [];
static INLINE_419: [Processor; 0] = [];
static INLINE_420: [Processor; 0] = [];
static INLINE_421: [Processor; 0] = [];
static INLINE_422: [Processor; 0] = [];
static INLINE_423: [Processor; 0] = [];
static INLINE_424: [Processor; 0] = [];
static INLINE_425: [Processor; 0] = [];
static INLINE_426: [Processor; 0] = [];
static INLINE_427: [Processor; 0] = [];
static INLINE_428: [Processor; 0] = [];
static INLINE_429: [Processor; 0] = [];
static INLINE_430: [Processor; 0] = [];
static INLINE_431: [Processor; 0] = [];
static INLINE_432: [Processor; 0] = [];
static INLINE_433: [Processor; 0] = [];
static INLINE_434: [Processor; 0] = [];
static INLINE_435: [Processor; 0] = [];
static INLINE_436: [Processor; 0] = [];
static INLINE_437: [Processor; 0] = [];
static INLINE_438: [Processor; 0] = [];
static INLINE_439: [Processor; 0] = [];
static INLINE_440: [Processor; 0] = [];
static INLINE_441: [Processor; 0] = [];
static INLINE_442: [Processor; 0] = [];
static INLINE_443: [Processor; 0] = [];
static INLINE_444: [Processor; 0] = [];
static INLINE_445: [Processor; 0] = [];
static INLINE_446: [Processor; 0] = [];
static INLINE_447: [Processor; 0] = [];
static INLINE_448: [Processor; 0] = [];
static INLINE_449: [Processor; 0] = [];
static INLINE_450: [Processor; 0] = [];
static INLINE_451: [Processor; 0] = [];
static INLINE_452: [Processor; 0] = [];
static INLINE_453: [Processor; 0] = [];
static INLINE_454: [Processor; 0] = [];
static INLINE_455: [Processor; 0] = [];
static INLINE_456: [Processor; 0] = [];
static INLINE_457: [Processor; 0] = [];
static INLINE_458: [Processor; 0] = [];
static INLINE_459: [Processor; 0] = [];
static INLINE_460: [Processor; 0] = [];
static INLINE_461: [Processor; 0] = [];
static INLINE_462: [Processor; 0] = [];
static INLINE_463: [Processor; 0] = [];
static INLINE_464: [Processor; 0] = [];
static INLINE_465: [Processor; 0] = [];
static INLINE_466: [Processor; 0] = [];
static INLINE_467: [Processor; 0] = [];
static INLINE_468: [Processor; 0] = [];
static INLINE_469: [Processor; 0] = [];
static INLINE_470: [Processor; 0] = [];
static INLINE_471: [Processor; 0] = [];
static INLINE_472: [Processor; 0] = [];
static INLINE_473: [Processor; 0] = [];
static INLINE_474: [Processor; 0] = [];
static INLINE_475: [Processor; 0] = [];
static INLINE_476: [Processor; 0] = [];
static INLINE_477: [Processor; 0] = [];
static INLINE_478: [Processor; 0] = [];
static INLINE_479: [Processor; 0] = [];
static INLINE_480: [Processor; 0] = [];
static INLINE_481: [Processor; 0] = [];
static INLINE_482: [Processor; 0] = [];
static INLINE_483: [Processor; 0] = [];
static INLINE_484: [Processor; 0] = [];
static INLINE_485: [Processor; 0] = [];
static INLINE_486: [Processor; 0] = [];
static INLINE_487: [Processor; 0] = [];
static INLINE_488: [Processor; 0] = [];
static INLINE_489: [Processor; 0] = [];
static INLINE_490: [Processor; 0] = [];
static INLINE_491: [Processor; 0] = [];
static INLINE_492: [Processor; 0] = [];
static INLINE_493: [Processor; 0] = [];
static INLINE_494: [Processor; 0] = [];
static INLINE_495: [Processor; 0] = [];
static INLINE_496: [Processor; 0] = [];
static INLINE_497: [Processor; 0] = [];
static INLINE_498: [Processor; 0] = [];
static INLINE_499: [Processor; 0] = [];
static INLINE_500: [Processor; 0] = [];
static INLINE_501: [Processor; 0] = [];
static INLINE_502: [Processor; 0] = [];
static INLINE_503: [Processor; 0] = [];
static INLINE_504: [Processor; 0] = [];
static INLINE_505: [Processor; 0] = [];
static INLINE_506: [Processor; 0] = [];
static INLINE_507: [Processor; 0] = [];
static INLINE_508: [Processor; 0] = [];
static INLINE_509: [Processor; 0] = [];
static INLINE_510: [Processor; 0] = [];
static INLINE_511: [Processor; 0] = [];
static INLINE_512: [Processor; 0] = [];
static INLINE_513: [Processor; 0] = [];
static INLINE_514: [Processor; 0] = [];
static INLINE_515: [Processor; 0] = [];
static INLINE_516: [Processor; 0] = [];
static INLINE_517: [Processor; 0] = [];
static INLINE_518: [Processor; 0] = [];
static INLINE_519: [Processor; 0] = [];
static INLINE_520: [Processor; 0] = [];
static INLINE_521: [Processor; 0] = [];
static INLINE_522: [Processor; 0] = [];
static INLINE_523: [Processor; 0] = [];
static INLINE_524: [Processor; 0] = [];
static INLINE_525: [Processor; 0] = [];
static INLINE_526: [Processor; 0] = [];
static INLINE_527: [Processor; 0] = [];
static INLINE_528: [Processor; 0] = [];
static INLINE_529: [Processor; 0] = [];
static INLINE_530: [Processor; 0] = [];
static INLINE_531: [Processor; 0] = [];
static INLINE_532: [Processor; 0] = [];
static INLINE_533: [Processor; 0] = [];
static INLINE_534: [Processor; 0] = [];
static INLINE_535: [Processor; 0] = [];
static INLINE_536: [Processor; 0] = [];
static INLINE_537: [Processor; 0] = [];
static INLINE_538: [Processor; 0] = [];
static INLINE_539: [Processor; 0] = [];
static INLINE_540: [Processor; 0] = [];
static INLINE_541: [Processor; 0] = [];
static INLINE_542: [Processor; 0] = [];
static INLINE_543: [Processor; 0] = [];
static INLINE_544: [Processor; 0] = [];
static INLINE_545: [Processor; 0] = [];
static INLINE_546: [Processor; 0] = [];
static INLINE_547: [Processor; 0] = [];
static INLINE_548: [Processor; 0] = [];
static INLINE_549: [Processor; 0] = [];
static INLINE_550: [Processor; 0] = [];
static INLINE_551: [Processor; 0] = [];
static INLINE_552: [Processor; 0] = [];
static INLINE_553: [Processor; 0] = [];
static INLINE_554: [Processor; 0] = [];
static INLINE_555: [Processor; 0] = [];
static INLINE_556: [Processor; 0] = [];
static INLINE_557: [Processor; 0] = [];
static INLINE_558: [Processor; 0] = [];
static INLINE_559: [Processor; 0] = [];
static INLINE_560: [Processor; 0] = [];
static INLINE_561: [Processor; 0] = [];
static INLINE_562: [Processor; 0] = [];
static INLINE_563: [Processor; 0] = [];
static INLINE_564: [Processor; 0] = [];
static INLINE_565: [Processor; 0] = [];
static INLINE_566: [Processor; 0] = [];
static INLINE_567: [Processor; 0] = [];
static INLINE_568: [Processor; 0] = [];
static INLINE_569: [Processor; 0] = [];
static INLINE_570: [Processor; 0] = [];
static INLINE_571: [Processor; 0] = [];
static INLINE_572: [Processor; 0] = [];
static INLINE_573: [Processor; 0] = [];
static INLINE_574: [Processor; 0] = [];
static INLINE_575: [Processor; 0] = [];
static INLINE_576: [Processor; 0] = [];
static INLINE_577: [Processor; 0] = [];
static INLINE_578: [Processor; 0] = [];
static INLINE_579: [Processor; 0] = [];
static INLINE_580: [Processor; 0] = [];
static INLINE_581: [Processor; 0] = [];
static INLINE_582: [Processor; 0] = [];
static INLINE_583: [Processor; 0] = [];
static INLINE_584: [Processor; 0] = [];
static INLINE_585: [Processor; 0] = [];
static INLINE_586: [Processor; 0] = [];
static INLINE_587: [Processor; 0] = [];
static INLINE_588: [Processor; 0] = [];
static INLINE_589: [Processor; 0] = [];
static INLINE_590: [Processor; 0] = [];
static INLINE_591: [Processor; 0] = [];
static INLINE_592: [Processor; 0] = [];
static INLINE_593: [Processor; 0] = [];
static INLINE_594: [Processor; 0] = [];
static INLINE_595: [Processor; 0] = [];
static INLINE_596: [Processor; 0] = [];
static INLINE_597: [Processor; 0] = [];
static INLINE_598: [Processor; 0] = [];
static INLINE_599: [Processor; 0] = [];
static INLINE_600: [Processor; 0] = [];
static INLINE_601: [Processor; 0] = [];
static INLINE_602: [Processor; 0] = [];
static INLINE_603: [Processor; 0] = [];
static INLINE_604: [Processor; 0] = [];
static INLINE_605: [Processor; 0] = [];
static INLINE_606: [Processor; 0] = [];
static INLINE_607: [Processor; 0] = [];
static INLINE_608: [Processor; 0] = [];
static INLINE_609: [Processor; 0] = [];
static INLINE_610: [Processor; 0] = [];
static INLINE_611: [Processor; 0] = [];
static INLINE_612: [Processor; 0] = [];
static INLINE_613: [Processor; 0] = [];
static INLINE_614: [Processor; 0] = [];
static INLINE_615: [Processor; 0] = [];
static INLINE_616: [Processor; 0] = [];
static INLINE_617: [Processor; 0] = [];
static INLINE_618: [Processor; 0] = [];
static INLINE_619: [Processor; 0] = [];
static INLINE_620: [Processor; 0] = [];
static INLINE_621: [Processor; 0] = [];
static INLINE_622: [Processor; 0] = [];
static INLINE_623: [Processor; 0] = [];
static INLINE_624: [Processor; 0] = [];
static INLINE_625: [Processor; 0] = [];
static INLINE_626: [Processor; 0] = [];
static INLINE_627: [Processor; 0] = [];
static INLINE_628: [Processor; 0] = [];
static INLINE_629: [Processor; 0] = [];
static INLINE_630: [Processor; 0] = [];
static INLINE_631: [Processor; 0] = [];
static INLINE_632: [Processor; 0] = [];
static INLINE_633: [Processor; 0] = [];
static INLINE_634: [Processor; 0] = [];
static INLINE_635: [Processor; 0] = [];
static INLINE_636: [Processor; 0] = [];
static INLINE_637: [Processor; 0] = [];
static INLINE_638: [Processor; 0] = [];
static INLINE_639: [Processor; 0] = [];
static INLINE_640: [Processor; 0] = [];
static INLINE_641: [Processor; 0] = [];
static INLINE_642: [Processor; 0] = [];
static INLINE_643: [Processor; 0] = [];
static INLINE_644: [Processor; 0] = [];
static INLINE_645: [Processor; 0] = [];
static INLINE_646: [Processor; 0] = [];
static INLINE_647: [Processor; 0] = [];
static INLINE_648: [Processor; 0] = [];
static INLINE_649: [Processor; 0] = [];
static INLINE_650: [Processor; 0] = [];
static INLINE_651: [Processor; 0] = [];
static INLINE_652: [Processor; 0] = [];
static INLINE_653: [Processor; 0] = [];
static INLINE_654: [Processor; 0] = [];
static INLINE_655: [Processor; 0] = [];
static INLINE_656: [Processor; 0] = [];
static INLINE_657: [Processor; 0] = [];
static INLINE_658: [Processor; 0] = [];
static INLINE_659: [Processor; 0] = [];
static INLINE_660: [Processor; 0] = [];
static INLINE_661: [Processor; 0] = [];
static INLINE_662: [Processor; 0] = [];
static INLINE_663: [Processor; 0] = [];
static INLINE_664: [Processor; 0] = [];
static INLINE_665: [Processor; 0] = [];
static INLINE_666: [Processor; 0] = [];
static INLINE_667: [Processor; 0] = [];
static INLINE_668: [Processor; 0] = [];
static INLINE_669: [Processor; 0] = [];
static INLINE_670: [Processor; 0] = [];
static INLINE_671: [Processor; 0] = [];
static INLINE_672: [Processor; 0] = [];
static INLINE_673: [Processor; 0] = [];
static INLINE_674: [Processor; 0] = [];
static INLINE_675: [Processor; 0] = [];
static INLINE_676: [Processor; 0] = [];
static INLINE_677: [Processor; 0] = [];
static INLINE_678: [Processor; 0] = [];
static INLINE_679: [Processor; 0] = [];
static INLINE_680: [Processor; 0] = [];
static INLINE_681: [Processor; 0] = [];
static INLINE_682: [Processor; 0] = [];
static INLINE_683: [Processor; 0] = [];
static INLINE_684: [Processor; 0] = [];
static INLINE_685: [Processor; 0] = [];
static INLINE_686: [Processor; 0] = [];
static INLINE_687: [Processor; 0] = [];
static INLINE_688: [Processor; 0] = [];
static INLINE_689: [Processor; 0] = [];
static INLINE_690: [Processor; 0] = [];
static INLINE_691: [Processor; 0] = [];
static INLINE_692: [Processor; 0] = [];
static INLINE_693: [Processor; 0] = [];
static INLINE_694: [Processor; 0] = [];
static INLINE_695: [Processor; 0] = [];
static INLINE_696: [Processor; 0] = [];
static INLINE_697: [Processor; 0] = [];
static INLINE_698: [Processor; 0] = [];
static INLINE_699: [Processor; 0] = [];
static INLINE_700: [Processor; 0] = [];
static INLINE_701: [Processor; 0] = [];
static INLINE_702: [Processor; 0] = [];
static INLINE_703: [Processor; 0] = [];
static INLINE_704: [Processor; 0] = [];
static INLINE_705: [Processor; 0] = [];
static INLINE_706: [Processor; 0] = [];
static INLINE_707: [Processor; 0] = [];
static INLINE_708: [Processor; 0] = [];
static INLINE_709: [Processor; 0] = [];
static INLINE_710: [Processor; 0] = [];
static INLINE_711: [Processor; 0] = [];
static INLINE_712: [Processor; 0] = [];
static INLINE_713: [Processor; 0] = [];
static INLINE_714: [Processor; 0] = [];
static INLINE_715: [Processor; 0] = [];
static INLINE_716: [Processor; 0] = [];
static INLINE_717: [Processor; 0] = [];
static INLINE_718: [Processor; 0] = [];
static INLINE_719: [Processor; 0] = [];
static INLINE_720: [Processor; 0] = [];
static INLINE_721: [Processor; 0] = [];
static INLINE_722: [Processor; 0] = [];
static INLINE_723: [Processor; 0] = [];
static INLINE_724: [Processor; 0] = [];
static INLINE_725: [Processor; 0] = [];
static INLINE_726: [Processor; 0] = [];
static INLINE_727: [Processor; 0] = [];
static INLINE_728: [Processor; 0] = [];
static INLINE_729: [Processor; 0] = [];
static INLINE_730: [Processor; 0] = [];
static INLINE_731: [Processor; 0] = [];
static INLINE_732: [Processor; 0] = [];
static INLINE_733: [Processor; 0] = [];
static INLINE_734: [Processor; 0] = [];
static INLINE_735: [Processor; 0] = [];
static INLINE_736: [Processor; 0] = [];
static INLINE_737: [Processor; 0] = [];
static INLINE_738: [Processor; 0] = [];
static INLINE_739: [Processor; 0] = [];
static INLINE_740: [Processor; 0] = [];
static INLINE_741: [Processor; 0] = [];
static INLINE_742: [Processor; 0] = [];
static INLINE_743: [Processor; 0] = [];
static INLINE_744: [Processor; 0] = [];
static INLINE_745: [Processor; 0] = [];
static INLINE_746: [Processor; 0] = [];
static INLINE_747: [Processor; 0] = [];
static INLINE_748: [Processor; 0] = [];
static INLINE_749: [Processor; 0] = [];
static INLINE_750: [Processor; 0] = [];
static INLINE_751: [Processor; 0] = [];
static INLINE_752: [Processor; 0] = [];
static INLINE_753: [Processor; 0] = [];
static INLINE_754: [Processor; 0] = [];
static INLINE_755: [Processor; 0] = [];
static INLINE_756: [Processor; 0] = [];
static INLINE_757: [Processor; 0] = [];
static INLINE_758: [Processor; 0] = [];
static INLINE_759: [Processor; 0] = [];
static INLINE_760: [Processor; 0] = [];
static INLINE_761: [Processor; 0] = [];
static INLINE_762: [Processor; 0] = [];
static INLINE_763: [Processor; 0] = [];
static INLINE_764: [Processor; 0] = [];
static INLINE_765: [Processor; 0] = [];
static INLINE_766: [Processor; 0] = [];
static INLINE_767: [Processor; 0] = [];
static INLINE_768: [Processor; 0] = [];
static INLINE_769: [Processor; 0] = [];
static INLINE_770: [Processor; 0] = [];
static INLINE_771: [Processor; 0] = [];
static INLINE_772: [Processor; 0] = [];
static INLINE_773: [Processor; 0] = [];
static INLINE_774: [Processor; 0] = [];
static INLINE_775: [Processor; 0] = [];
static INLINE_776: [Processor; 0] = [];
static INLINE_777: [Processor; 0] = [];
static INLINE_778: [Processor; 0] = [];
static INLINE_779: [Processor; 0] = [];
static INLINE_780: [Processor; 0] = [];
static INLINE_781: [Processor; 0] = [];
static INLINE_782: [Processor; 0] = [];
static INLINE_783: [Processor; 0] = [];
static INLINE_784: [Processor; 0] = [];
static INLINE_785: [Processor; 0] = [];
static INLINE_786: [Processor; 0] = [];
static INLINE_787: [Processor; 0] = [];
static INLINE_788: [Processor; 0] = [];
static INLINE_789: [Processor; 0] = [];
static INLINE_790: [Processor; 0] = [];
static INLINE_791: [Processor; 0] = [];
static INLINE_792: [Processor; 0] = [];
static INLINE_793: [Processor; 0] = [];
static INLINE_794: [Processor; 0] = [];
static INLINE_795: [Processor; 0] = [];
static INLINE_796: [Processor; 0] = [];
static INLINE_797: [Processor; 0] = [];
static INLINE_798: [Processor; 0] = [];
static INLINE_799: [Processor; 0] = [];
static INLINE_800: [Processor; 0] = [];
static INLINE_801: [Processor; 0] = [];
static INLINE_802: [Processor; 0] = [];
static INLINE_803: [Processor; 0] = [];
static INLINE_804: [Processor; 0] = [];
static INLINE_805: [Processor; 0] = [];
static INLINE_806: [Processor; 0] = [];
static INLINE_807: [Processor; 0] = [];
static INLINE_808: [Processor; 0] = [];
static INLINE_809: [Processor; 0] = [];
static INLINE_810: [Processor; 0] = [];
static INLINE_811: [Processor; 0] = [];
static INLINE_812: [Processor; 0] = [];
static INLINE_813: [Processor; 0] = [];
static INLINE_814: [Processor; 0] = [];
static INLINE_815: [Processor; 0] = [];
static INLINE_816: [Processor; 0] = [];
static INLINE_817: [Processor; 0] = [];
static INLINE_818: [Processor; 0] = [];
static INLINE_819: [Processor; 0] = [];
static INLINE_820: [Processor; 0] = [];
static INLINE_821: [Processor; 0] = [];
static INLINE_822: [Processor; 0] = [];
static INLINE_823: [Processor; 0] = [];
static INLINE_824: [Processor; 0] = [];
static INLINE_825: [Processor; 0] = [];
static INLINE_826: [Processor; 0] = [];
static INLINE_827: [Processor; 0] = [];
static INLINE_828: [Processor; 0] = [];
static INLINE_829: [Processor; 0] = [];
static INLINE_830: [Processor; 0] = [];
static INLINE_831: [Processor; 0] = [];
static INLINE_832: [Processor; 0] = [];
static INLINE_833: [Processor; 0] = [];
static INLINE_834: [Processor; 0] = [];
static INLINE_835: [Processor; 0] = [];
static INLINE_836: [Processor; 0] = [];
static INLINE_837: [Processor; 0] = [];
static INLINE_838: [Processor; 0] = [];
static INLINE_839: [Processor; 0] = [];
static INLINE_840: [Processor; 0] = [];
static INLINE_841: [Processor; 0] = [];
static INLINE_842: [Processor; 0] = [];
static INLINE_843: [Processor; 0] = [];
static INLINE_844: [Processor; 0] = [];
static INLINE_845: [Processor; 0] = [];
static INLINE_846: [Processor; 0] = [];
static INLINE_847: [Processor; 0] = [];
static INLINE_848: [Processor; 0] = [];
static INLINE_849: [Processor; 0] = [];
static INLINE_850: [Processor; 0] = [];
static INLINE_851: [Processor; 0] = [];
static INLINE_852: [Processor; 0] = [];
static INLINE_853: [Processor; 0] = [];
static INLINE_854: [Processor; 0] = [];
static INLINE_855: [Processor; 0] = [];
static INLINE_856: [Processor; 0] = [];
static INLINE_857: [Processor; 0] = [];
static INLINE_858: [Processor; 0] = [];
static INLINE_859: [Processor; 0] = [];
static INLINE_860: [Processor; 0] = [];
static INLINE_861: [Processor; 0] = [];
static INLINE_862: [Processor; 0] = [];
static INLINE_863: [Processor; 0] = [];
static INLINE_864: [Processor; 0] = [];
static INLINE_865: [Processor; 0] = [];
static INLINE_866: [Processor; 0] = [];
static INLINE_867: [Processor; 0] = [];
static INLINE_868: [Processor; 0] = [];
static INLINE_869: [Processor; 0] = [];
static INLINE_870: [Processor; 0] = [];
static INLINE_871: [Processor; 0] = [];
static INLINE_872: [Processor; 0] = [];
static INLINE_873: [Processor; 0] = [];
static INLINE_874: [Processor; 0] = [];
static INLINE_875: [Processor; 0] = [];
static INLINE_876: [Processor; 0] = [];
static INLINE_877: [Processor; 0] = [];
static INLINE_878: [Processor; 0] = [];
static INLINE_879: [Processor; 0] = [];
static INLINE_880: [Processor; 0] = [];
static INLINE_881: [Processor; 0] = [];
static INLINE_882: [Processor; 0] = [];
static INLINE_883: [Processor; 0] = [];
static INLINE_884: [Processor; 0] = [];
static INLINE_885: [Processor; 0] = [];
static INLINE_886: [Processor; 0] = [];
static INLINE_887: [Processor; 0] = [];
static INLINE_888: [Processor; 0] = [];
static INLINE_889: [Processor; 0] = [];
static INLINE_890: [Processor; 0] = [];
static INLINE_891: [Processor; 0] = [];
static INLINE_892: [Processor; 0] = [];
static INLINE_893: [Processor; 0] = [];
static INLINE_894: [Processor; 0] = [];
static INLINE_895: [Processor; 0] = [];
static INLINE_896: [Processor; 0] = [];
static INLINE_897: [Processor; 0] = [];
static INLINE_898: [Processor; 0] = [];
static INLINE_899: [Processor; 0] = [];
static INLINE_900: [Processor; 0] = [];
static INLINE_901: [Processor; 0] = [];
static INLINE_902: [Processor; 0] = [];
static INLINE_903: [Processor; 0] = [];
static INLINE_904: [Processor; 0] = [];
static INLINE_905: [Processor; 0] = [];
static INLINE_906: [Processor; 0] = [];
static INLINE_907: [Processor; 0] = [];
static INLINE_908: [Processor; 0] = [];
static INLINE_909: [Processor; 0] = [];
static INLINE_910: [Processor; 0] = [];
static INLINE_911: [Processor; 0] = [];
static INLINE_912: [Processor; 0] = [];
static INLINE_913: [Processor; 0] = [];
static INLINE_914: [Processor; 0] = [];
static INLINE_915: [Processor; 0] = [];
static INLINE_916: [Processor; 0] = [];
static INLINE_917: [Processor; 0] = [];
static INLINE_918: [Processor; 0] = [];
static INLINE_919: [Processor; 0] = [];
static INLINE_920: [Processor; 0] = [];
static INLINE_921: [Processor; 0] = [];
static INLINE_922: [Processor; 0] = [];
static INLINE_923: [Processor; 0] = [];
static INLINE_924: [Processor; 0] = [];
static INLINE_925: [Processor; 0] = [];
static INLINE_926: [Processor; 0] = [];
static INLINE_927: [Processor; 0] = [];
static INLINE_928: [Processor; 0] = [];
static INLINE_929: [Processor; 0] = [];
static INLINE_930: [Processor; 0] = [];
static INLINE_931: [Processor; 0] = [];
static INLINE_932: [Processor; 0] = [];
static INLINE_933: [Processor; 0] = [];
static INLINE_934: [Processor; 0] = [];
static INLINE_935: [Processor; 0] = [];
static INLINE_936: [Processor; 0] = [];
static INLINE_937: [Processor; 0] = [];
static INLINE_938: [Processor; 0] = [];
static INLINE_939: [Processor; 0] = [];
static INLINE_940: [Processor; 0] = [];
static INLINE_941: [Processor; 0] = [];
static INLINE_942: [Processor; 0] = [];
static INLINE_943: [Processor; 0] = [];
static INLINE_944: [Processor; 0] = [];
static INLINE_945: [Processor; 0] = [];
static INLINE_946: [Processor; 0] = [];
static INLINE_947: [Processor; 0] = [];
static INLINE_948: [Processor; 0] = [];
static INLINE_949: [Processor; 0] = [];
static INLINE_950: [Processor; 0] = [];
static INLINE_951: [Processor; 0] = [];
static INLINE_952: [Processor; 0] = [];
static INLINE_953: [Processor; 0] = [];
static INLINE_954: [Processor; 0] = [];
static INLINE_955: [Processor; 0] = [];
static INLINE_956: [Processor; 0] = [];
static INLINE_957: [Processor; 0] = [];
static INLINE_958: [Processor; 0] = [];
static INLINE_959: [Processor; 0] = [];
static INLINE_960: [Processor; 0] = [];
static INLINE_961: [Processor; 0] = [];
static INLINE_962: [Processor; 0] = [];
static INLINE_963: [Processor; 0] = [];
static INLINE_964: [Processor; 0] = [];
static INLINE_965: [Processor; 0] = [];
static INLINE_966: [Processor; 0] = [];
static INLINE_967: [Processor; 0] = [];
static INLINE_968: [Processor; 0] = [];
static INLINE_969: [Processor; 0] = [];
static INLINE_970: [Processor; 0] = [];
static INLINE_971: [Processor; 0] = [];
static INLINE_972: [Processor; 0] = [];
static INLINE_973: [Processor; 0] = [];
static INLINE_974: [Processor; 0] = [];
static INLINE_975: [Processor; 0] = [];
static INLINE_976: [Processor; 0] = [];
static INLINE_977: [Processor; 0] = [];
static INLINE_978: [Processor; 0] = [];
static INLINE_979: [Processor; 0] = [];
static INLINE_980: [Processor; 0] = [];
static INLINE_981: [Processor; 0] = [];
static INLINE_982: [Processor; 0] = [];
static INLINE_983: [Processor; 0] = [];
static INLINE_984: [Processor; 0] = [];
static INLINE_985: [Processor; 0] = [];
static INLINE_986: [Processor; 0] = [];
static INLINE_987: [Processor; 0] = [];
static INLINE_988: [Processor; 0] = [];
static INLINE_989: [Processor; 0] = [];
static INLINE_990: [Processor; 0] = [];
static INLINE_991: [Processor; 0] = [];
static INLINE_992: [Processor; 0] = [];
static INLINE_993: [Processor; 0] = [];
static INLINE_994: [Processor; 0] = [];
static INLINE_995: [Processor; 0] = [];
static INLINE_996: [Processor; 0] = [];
static INLINE_997: [Processor; 0] = [];
static INLINE_998: [Processor; 0] = [];
static INLINE_999: [Processor; 0] = [];
static INLINE_1000: [Processor; 0] = [];
static INLINE_1001: [Processor; 0] = [];
static INLINE_1002: [Processor; 0] = [];
static INLINE_1003: [Processor; 0] = [];
static INLINE_1004: [Processor; 0] = [];
static INLINE_1005: [Processor; 0] = [];
static INLINE_1006: [Processor; 0] = [];
static INLINE_1007: [Processor; 0] = [];
static INLINE_1008: [Processor; 0] = [];
static INLINE_1009: [Processor; 0] = [];
static INLINE_1010: [Processor; 0] = [];
static INLINE_1011: [Processor; 0] = [];
static INLINE_1012: [Processor; 0] = [];
static INLINE_1013: [Processor; 0] = [];
static INLINE_1014: [Processor; 0] = [];
static INLINE_1015: [Processor; 0] = [];
static INLINE_1016: [Processor; 0] = [];
static INLINE_1017: [Processor; 0] = [];
static INLINE_1018: [Processor; 0] = [];
static INLINE_1019: [Processor; 0] = [];
static INLINE_1020: [Processor; 0] = [];
static INLINE_1021: [Processor; 0] = [];
static INLINE_1022: [Processor; 0] = [];
static INLINE_1023: [Processor; 0] = [];
static INLINE_1024: [Processor; 0] = [];
static INLINE_1025: [Processor; 0] = [];
static INLINE_1026: [Processor; 0] = [];
static INLINE_1027: [Processor; 0] = [];
static INLINE_1028: [Processor; 0] = [];
static INLINE_1029: [Processor; 0] = [];
static INLINE_1030: [Processor; 0] = [];
static INLINE_1031: [Processor; 0] = [];
static INLINE_1032: [Processor; 0] = [];
static INLINE_1033: [Processor; 0] = [];
static INLINE_1034: [Processor; 0] = [];
static INLINE_1035: [Processor; 0] = [];
static INLINE_1036: [Processor; 0] = [];
static INLINE_1037: [Processor; 0] = [];
static INLINE_1038: [Processor; 0] = [];
static INLINE_1039: [Processor; 0] = [];
static INLINE_1040: [Processor; 0] = [];
static INLINE_1041: [Processor; 0] = [];
static INLINE_1042: [Processor; 0] = [];
static INLINE_1043: [Processor; 0] = [];
static INLINE_1044: [Processor; 0] = [];
static INLINE_1045: [Processor; 0] = [];
static INLINE_1046: [Processor; 0] = [];
static INLINE_1047: [Processor; 0] = [];
static INLINE_1048: [Processor; 0] = [];
static INLINE_1049: [Processor; 0] = [];
static INLINE_1050: [Processor; 0] = [];
static INLINE_1051: [Processor; 0] = [];
static INLINE_1052: [Processor; 0] = [];
static INLINE_1053: [Processor; 0] = [];
static INLINE_1054: [Processor; 0] = [];
static INLINE_1055: [Processor; 0] = [];
static INLINE_1056: [Processor; 0] = [];
static INLINE_1057: [Processor; 0] = [];
static INLINE_1058: [Processor; 0] = [];
static INLINE_1059: [Processor; 0] = [];
static INLINE_1060: [Processor; 0] = [];
static INLINE_1061: [Processor; 0] = [];
static INLINE_1062: [Processor; 0] = [];
static ELEMENTS_1: [Element; 3] = [
	Element::Single {
		location: "minecraft:ancient_city/structures/camp_1",
		processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
		projection: Projection::Rigid,
		legacy: false,
		waterlogging: None,
	},
	Element::Single {
		location: "minecraft:ancient_city/structures/camp_2",
		processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
		projection: Projection::Rigid,
		legacy: false,
		waterlogging: None,
	},
	Element::Single {
		location: "minecraft:ancient_city/structures/camp_3",
		processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
		projection: Projection::Rigid,
		legacy: false,
		waterlogging: None,
	},
];
static INLINE_1063: [Processor; 0] = [];
static ELEMENTS_2: [Element; 1] = [Element::Single {
	location: "minecraft:ancient_city/structures/ice_box_1",
	processors: &INLINE_1063,
	projection: Projection::Rigid,
	legacy: false,
	waterlogging: None,
}];
static INLINE_1064: [Processor; 0] = [];
static INLINE_1065: [Processor; 0] = [];
static INLINE_1066: [Processor; 0] = [];
static INLINE_1067: [Processor; 0] = [];
static INLINE_1068: [Processor; 0] = [];
static INLINE_1069: [Processor; 0] = [];
static INLINE_1070: [Processor; 0] = [];
static INLINE_1071: [Processor; 0] = [];
static INLINE_1072: [Processor; 0] = [];
static INLINE_1073: [Processor; 0] = [];
static INLINE_1074: [Processor; 0] = [];
static INLINE_1075: [Processor; 0] = [];
static INLINE_1076: [Processor; 0] = [];
static INLINE_1077: [Processor; 0] = [];
static INLINE_1078: [Processor; 0] = [];
static INLINE_1079: [Processor; 0] = [];
static INLINE_1080: [Processor; 0] = [];
static INLINE_1081: [Processor; 0] = [];
static INLINE_1082: [Processor; 0] = [];
static INLINE_1083: [Processor; 0] = [];
static INLINE_1084: [Processor; 0] = [];
static ELEMENTS_3: [Element; 2] = [
	Element::Single {
		location: "minecraft:pillager_outpost/watchtower",
		processors: &INLINE_1084,
		projection: Projection::Rigid,
		legacy: true,
		waterlogging: None,
	},
	Element::Single {
		location: "minecraft:pillager_outpost/watchtower_overgrown",
		processors: &LIST_OUTPOST_ROT,
		projection: Projection::Rigid,
		legacy: true,
		waterlogging: None,
	},
];
static INLINE_1085: [Processor; 0] = [];
static INLINE_1086: [Processor; 0] = [];
static INLINE_1087: [Processor; 0] = [];
static INLINE_1088: [Processor; 0] = [];
static INLINE_1089: [Processor; 0] = [];
static INLINE_1090: [Processor; 0] = [];
static INLINE_1091: [Processor; 0] = [];
static INLINE_1092: [Processor; 0] = [];
static INLINE_1093: [Processor; 0] = [];
static INLINE_1094: [Processor; 0] = [];
static INLINE_1095: [Processor; 0] = [];
static INLINE_1096: [Processor; 0] = [];
static INLINE_1097: [Processor; 0] = [];
static INLINE_1098: [Processor; 0] = [];
static INLINE_1099: [Processor; 0] = [];
static INLINE_1100: [Processor; 0] = [];
static INLINE_1101: [Processor; 0] = [];
static INLINE_1102: [Processor; 0] = [];
static INLINE_1103: [Processor; 0] = [];
static INLINE_1104: [Processor; 0] = [];
static INLINE_1105: [Processor; 0] = [];
static INLINE_1106: [Processor; 0] = [];
static INLINE_1107: [Processor; 0] = [];
static INLINE_1108: [Processor; 0] = [];
static INLINE_1109: [Processor; 0] = [];
static INLINE_1110: [Processor; 0] = [];
static INLINE_1111: [Processor; 0] = [];
static INLINE_1112: [Processor; 0] = [];
static INLINE_1113: [Processor; 0] = [];
static INLINE_1114: [Processor; 0] = [];
static INLINE_1115: [Processor; 0] = [];
static INLINE_1116: [Processor; 0] = [];
static INLINE_1117: [Processor; 0] = [];
static INLINE_1118: [Processor; 0] = [];
static INLINE_1119: [Processor; 0] = [];
static INLINE_1120: [Processor; 0] = [];
static INLINE_1121: [Processor; 0] = [];
static INLINE_1122: [Processor; 0] = [];
static INLINE_1123: [Processor; 0] = [];
static INLINE_1124: [Processor; 0] = [];
static INLINE_1125: [Processor; 0] = [];
static INLINE_1126: [Processor; 0] = [];
static INLINE_1127: [Processor; 0] = [];
static INLINE_1128: [Processor; 0] = [];
static INLINE_1129: [Processor; 0] = [];
static INLINE_1130: [Processor; 0] = [];
static INLINE_1131: [Processor; 0] = [];
static INLINE_1132: [Processor; 0] = [];
static INLINE_1133: [Processor; 0] = [];
static INLINE_1134: [Processor; 0] = [];
static INLINE_1135: [Processor; 0] = [];
static INLINE_1136: [Processor; 0] = [];
static INLINE_1137: [Processor; 0] = [];
static INLINE_1138: [Processor; 0] = [];
static INLINE_1139: [Processor; 0] = [];
static INLINE_1140: [Processor; 0] = [];
static INLINE_1141: [Processor; 0] = [];
static INLINE_1142: [Processor; 0] = [];
static INLINE_1143: [Processor; 0] = [];
static INLINE_1144: [Processor; 0] = [];
static INLINE_1145: [Processor; 0] = [];
static INLINE_1146: [Processor; 0] = [];
static INLINE_1147: [Processor; 0] = [];
static INLINE_1148: [Processor; 0] = [];
static INLINE_1149: [Processor; 0] = [];
static INLINE_1150: [Processor; 0] = [];
static INLINE_1151: [Processor; 0] = [];
static INLINE_1152: [Processor; 0] = [];
static INLINE_1153: [Processor; 0] = [];
static INLINE_1154: [Processor; 0] = [];
static INLINE_1155: [Processor; 0] = [];
static INLINE_1156: [Processor; 0] = [];
static INLINE_1157: [Processor; 0] = [];
static INLINE_1158: [Processor; 0] = [];
static INLINE_1159: [Processor; 0] = [];
static INLINE_1160: [Processor; 0] = [];
static INLINE_1161: [Processor; 0] = [];
static INLINE_1162: [Processor; 0] = [];
static INLINE_1163: [Processor; 0] = [];
static INLINE_1164: [Processor; 0] = [];
static INLINE_1165: [Processor; 0] = [];
static INLINE_1166: [Processor; 0] = [];
static INLINE_1167: [Processor; 0] = [];
static INLINE_1168: [Processor; 0] = [];
static INLINE_1169: [Processor; 0] = [];
static INLINE_1170: [Processor; 0] = [];
static INLINE_1171: [Processor; 0] = [];
static INLINE_1172: [Processor; 0] = [];
static INLINE_1173: [Processor; 0] = [];
static INLINE_1174: [Processor; 0] = [];
static INLINE_1175: [Processor; 0] = [];
static INLINE_1176: [Processor; 0] = [];
static INLINE_1177: [Processor; 0] = [];
static INLINE_1178: [Processor; 0] = [];
static INLINE_1179: [Processor; 0] = [];
static INLINE_1180: [Processor; 0] = [];
static INLINE_1181: [Processor; 0] = [];
static INLINE_1182: [Processor; 0] = [];
static INLINE_1183: [Processor; 0] = [];
static INLINE_1184: [Processor; 0] = [];
static INLINE_1185: [Processor; 0] = [];
static INLINE_1186: [Processor; 0] = [];
static INLINE_1187: [Processor; 0] = [];
static INLINE_1188: [Processor; 0] = [];
static INLINE_1189: [Processor; 0] = [];
static INLINE_1190: [Processor; 0] = [];
static INLINE_1191: [Processor; 0] = [];
static INLINE_1192: [Processor; 0] = [];
static INLINE_1193: [Processor; 0] = [];
static INLINE_1194: [Processor; 0] = [];
static INLINE_1195: [Processor; 0] = [];
static INLINE_1196: [Processor; 0] = [];
static INLINE_1197: [Processor; 0] = [];
static INLINE_1198: [Processor; 0] = [];
static INLINE_1199: [Processor; 0] = [];
static INLINE_1200: [Processor; 0] = [];
static INLINE_1201: [Processor; 0] = [];
static INLINE_1202: [Processor; 0] = [];
static INLINE_1203: [Processor; 0] = [];
static INLINE_1204: [Processor; 0] = [];
static INLINE_1205: [Processor; 0] = [];
static INLINE_1206: [Processor; 0] = [];
static INLINE_1207: [Processor; 0] = [];
static INLINE_1208: [Processor; 0] = [];
static INLINE_1209: [Processor; 0] = [];
static INLINE_1210: [Processor; 0] = [];
static INLINE_1211: [Processor; 0] = [];
static INLINE_1212: [Processor; 0] = [];
static INLINE_1213: [Processor; 0] = [];
static INLINE_1214: [Processor; 0] = [];
static INLINE_1215: [Processor; 0] = [];
static INLINE_1216: [Processor; 0] = [];
static INLINE_1217: [Processor; 0] = [];
static INLINE_1218: [Processor; 0] = [];
static INLINE_1219: [Processor; 0] = [];
static INLINE_1220: [Processor; 0] = [];
static INLINE_1221: [Processor; 0] = [];
static INLINE_1222: [Processor; 0] = [];
static INLINE_1223: [Processor; 0] = [];
static INLINE_1224: [Processor; 0] = [];
static INLINE_1225: [Processor; 0] = [];
static INLINE_1226: [Processor; 0] = [];
static INLINE_1227: [Processor; 0] = [];
static INLINE_1228: [Processor; 0] = [];
static INLINE_1229: [Processor; 0] = [];
static INLINE_1230: [Processor; 0] = [];
static INLINE_1231: [Processor; 0] = [];
static INLINE_1232: [Processor; 0] = [];
static INLINE_1233: [Processor; 0] = [];
static INLINE_1234: [Processor; 0] = [];
static INLINE_1235: [Processor; 0] = [];
static INLINE_1236: [Processor; 0] = [];
static INLINE_1237: [Processor; 0] = [];
static INLINE_1238: [Processor; 0] = [];
static INLINE_1239: [Processor; 0] = [];
static INLINE_1240: [Processor; 0] = [];
static INLINE_1241: [Processor; 0] = [];
static INLINE_1242: [Processor; 0] = [];
static INLINE_1243: [Processor; 0] = [];
static INLINE_1244: [Processor; 0] = [];
static INLINE_1245: [Processor; 0] = [];
static INLINE_1246: [Processor; 0] = [];
static INLINE_1247: [Processor; 0] = [];
static INLINE_1248: [Processor; 0] = [];
static INLINE_1249: [Processor; 0] = [];
static INLINE_1250: [Processor; 0] = [];
static INLINE_1251: [Processor; 0] = [];
static INLINE_1252: [Processor; 0] = [];
static INLINE_1253: [Processor; 0] = [];
static INLINE_1254: [Processor; 0] = [];
static INLINE_1255: [Processor; 0] = [];
static INLINE_1256: [Processor; 0] = [];
static INLINE_1257: [Processor; 0] = [];
static INLINE_1258: [Processor; 0] = [];
static INLINE_1259: [Processor; 0] = [];
static INLINE_1260: [Processor; 0] = [];
static INLINE_1261: [Processor; 0] = [];
static INLINE_1262: [Processor; 0] = [];
static INLINE_1263: [Processor; 0] = [];
static INLINE_1264: [Processor; 0] = [];
static INLINE_1265: [Processor; 0] = [];
static INLINE_1266: [Processor; 0] = [];
static INLINE_1267: [Processor; 0] = [];
static INLINE_1268: [Processor; 0] = [];
static INLINE_1269: [Processor; 0] = [];
static INLINE_1270: [Processor; 0] = [];
static INLINE_1271: [Processor; 0] = [];
static INLINE_1272: [Processor; 0] = [];
static INLINE_1273: [Processor; 0] = [];
static INLINE_1274: [Processor; 0] = [];
static INLINE_1275: [Processor; 0] = [];
static INLINE_1276: [Processor; 0] = [];
static INLINE_1277: [Processor; 0] = [];
static INLINE_1278: [Processor; 0] = [];
static INLINE_1279: [Processor; 0] = [];
static INLINE_1280: [Processor; 0] = [];
static INLINE_1281: [Processor; 0] = [];
static INLINE_1282: [Processor; 0] = [];
static INLINE_1283: [Processor; 0] = [];
static INLINE_1284: [Processor; 0] = [];
static INLINE_1285: [Processor; 0] = [];
static INLINE_1286: [Processor; 0] = [];
static INLINE_1287: [Processor; 0] = [];
static INLINE_1288: [Processor; 0] = [];
static INLINE_1289: [Processor; 0] = [];
static INLINE_1290: [Processor; 0] = [];
static INLINE_1291: [Processor; 0] = [];
static INLINE_1292: [Processor; 0] = [];
static INLINE_1293: [Processor; 0] = [];
static INLINE_1294: [Processor; 0] = [];
static INLINE_1295: [Processor; 0] = [];
static INLINE_1296: [Processor; 0] = [];
static INLINE_1297: [Processor; 0] = [];
static INLINE_1298: [Processor; 0] = [];
static INLINE_1299: [Processor; 0] = [];
static INLINE_1300: [Processor; 0] = [];
static INLINE_1301: [Processor; 0] = [];
static INLINE_1302: [Processor; 0] = [];
static INLINE_1303: [Processor; 0] = [];
static INLINE_1304: [Processor; 0] = [];
static INLINE_1305: [Processor; 0] = [];
static INLINE_1306: [Processor; 0] = [];
static INLINE_1307: [Processor; 0] = [];
static INLINE_1308: [Processor; 0] = [];
static INLINE_1309: [Processor; 0] = [];
static INLINE_1310: [Processor; 0] = [];
static INLINE_1311: [Processor; 0] = [];
static INLINE_1312: [Processor; 0] = [];
static INLINE_1313: [Processor; 0] = [];
static INLINE_1314: [Processor; 0] = [];
static INLINE_1315: [Processor; 0] = [];
static INLINE_1316: [Processor; 0] = [];
static INLINE_1317: [Processor; 0] = [];
static INLINE_1318: [Processor; 0] = [];
static INLINE_1319: [Processor; 0] = [];
static INLINE_1320: [Processor; 0] = [];
static INLINE_1321: [Processor; 0] = [];
static INLINE_1322: [Processor; 0] = [];
static INLINE_1323: [Processor; 0] = [];
static INLINE_1324: [Processor; 0] = [];
static INLINE_1325: [Processor; 0] = [];
static INLINE_1326: [Processor; 0] = [];
static INLINE_1327: [Processor; 0] = [];
static INLINE_1328: [Processor; 0] = [];
static INLINE_1329: [Processor; 0] = [];
static INLINE_1330: [Processor; 0] = [];
static INLINE_1331: [Processor; 0] = [];
static INLINE_1332: [Processor; 0] = [];
static INLINE_1333: [Processor; 0] = [];
static INLINE_1334: [Processor; 0] = [];
static INLINE_1335: [Processor; 0] = [];
static INLINE_1336: [Processor; 0] = [];
static INLINE_1337: [Processor; 0] = [];
static INLINE_1338: [Processor; 0] = [];
static INLINE_1339: [Processor; 0] = [];
static INLINE_1340: [Processor; 0] = [];
static INLINE_1341: [Processor; 0] = [];
static INLINE_1342: [Processor; 0] = [];
static INLINE_1343: [Processor; 0] = [];
static INLINE_1344: [Processor; 0] = [];
static INLINE_1345: [Processor; 0] = [];
static INLINE_1346: [Processor; 0] = [];
static INLINE_1347: [Processor; 0] = [];
static INLINE_1348: [Processor; 0] = [];
static INLINE_1349: [Processor; 0] = [];
static INLINE_1350: [Processor; 0] = [];
static INLINE_1351: [Processor; 0] = [];
static INLINE_1352: [Processor; 0] = [];
static INLINE_1353: [Processor; 0] = [];
static INLINE_1354: [Processor; 0] = [];
static INLINE_1355: [Processor; 0] = [];
static INLINE_1356: [Processor; 0] = [];
static INLINE_1357: [Processor; 0] = [];
static INLINE_1358: [Processor; 0] = [];
static INLINE_1359: [Processor; 0] = [];
static INLINE_1360: [Processor; 0] = [];
static INLINE_1361: [Processor; 0] = [];
static INLINE_1362: [Processor; 0] = [];
static INLINE_1363: [Processor; 0] = [];
static INLINE_1364: [Processor; 0] = [];
static INLINE_1365: [Processor; 0] = [];
static INLINE_1366: [Processor; 0] = [];
static INLINE_1367: [Processor; 0] = [];
static INLINE_1368: [Processor; 0] = [];
static INLINE_1369: [Processor; 0] = [];
static INLINE_1370: [Processor; 0] = [];
static INLINE_1371: [Processor; 0] = [];
static INLINE_1372: [Processor; 0] = [];
static INLINE_1373: [Processor; 0] = [];
static INLINE_1374: [Processor; 0] = [];
static INLINE_1375: [Processor; 0] = [];
static INLINE_1376: [Processor; 0] = [];
static INLINE_1377: [Processor; 0] = [];
static INLINE_1378: [Processor; 0] = [];
static INLINE_1379: [Processor; 0] = [];
static INLINE_1380: [Processor; 0] = [];
static INLINE_1381: [Processor; 0] = [];
static INLINE_1382: [Processor; 0] = [];
static INLINE_1383: [Processor; 0] = [];
static INLINE_1384: [Processor; 0] = [];
static INLINE_1385: [Processor; 0] = [];
static INLINE_1386: [Processor; 0] = [];
static INLINE_1387: [Processor; 0] = [];
static INLINE_1388: [Processor; 0] = [];
static INLINE_1389: [Processor; 0] = [];
static INLINE_1390: [Processor; 0] = [];
static INLINE_1391: [Processor; 0] = [];
static INLINE_1392: [Processor; 0] = [];
static INLINE_1393: [Processor; 0] = [];
static INLINE_1394: [Processor; 0] = [];
static INLINE_1395: [Processor; 0] = [];
static INLINE_1396: [Processor; 0] = [];
static INLINE_1397: [Processor; 0] = [];
static INLINE_1398: [Processor; 0] = [];
static INLINE_1399: [Processor; 0] = [];
static INLINE_1400: [Processor; 0] = [];
static INLINE_1401: [Processor; 0] = [];
static INLINE_1402: [Processor; 0] = [];
static INLINE_1403: [Processor; 0] = [];
static INLINE_1404: [Processor; 0] = [];
static INLINE_1405: [Processor; 0] = [];
static INLINE_1406: [Processor; 0] = [];
static INLINE_1407: [Processor; 0] = [];
static INLINE_1408: [Processor; 0] = [];
static INLINE_1409: [Processor; 0] = [];
static INLINE_1410: [Processor; 0] = [];
static INLINE_1411: [Processor; 0] = [];
static INLINE_1412: [Processor; 0] = [];
static INLINE_1413: [Processor; 0] = [];
static INLINE_1414: [Processor; 0] = [];
static INLINE_1415: [Processor; 0] = [];
static INLINE_1416: [Processor; 0] = [];
static INLINE_1417: [Processor; 0] = [];
static INLINE_1418: [Processor; 0] = [];
static INLINE_1419: [Processor; 0] = [];
static INLINE_1420: [Processor; 0] = [];
static INLINE_1421: [Processor; 0] = [];
static INLINE_1422: [Processor; 0] = [];
static INLINE_1423: [Processor; 0] = [];
static INLINE_1424: [Processor; 0] = [];
static INLINE_1425: [Processor; 0] = [];
static INLINE_1426: [Processor; 0] = [];
static INLINE_1427: [Processor; 0] = [];
static INLINE_1428: [Processor; 0] = [];
static INLINE_1429: [Processor; 0] = [];
static INLINE_1430: [Processor; 0] = [];
static INLINE_1431: [Processor; 0] = [];
static INLINE_1432: [Processor; 0] = [];
static INLINE_1433: [Processor; 0] = [];
static INLINE_1434: [Processor; 0] = [];
static INLINE_1435: [Processor; 0] = [];
static INLINE_1436: [Processor; 0] = [];
static INLINE_1437: [Processor; 0] = [];
static INLINE_1438: [Processor; 0] = [];
static INLINE_1439: [Processor; 0] = [];
static LIST_ANCIENT_CITY_GENERIC_DEGRADATION: [Processor; 3] = [
	Processor::Rot {
		tag: Some("minecraft:ancient_city_replaceable"),
		integrity: 0.95,
	},
	Processor::Rule(&RULES_1),
	Processor::Protected("minecraft:features_cannot_replace"),
];
static LIST_ANCIENT_CITY_START_DEGRADATION: [Processor; 2] = [Processor::Rule(&RULES_2), Processor::Protected("minecraft:features_cannot_replace")];
static LIST_ANCIENT_CITY_WALLS_DEGRADATION: [Processor; 3] = [
	Processor::Rot {
		tag: Some("minecraft:ancient_city_replaceable"),
		integrity: 0.95,
	},
	Processor::Rule(&RULES_3),
	Processor::Protected("minecraft:features_cannot_replace"),
];
static LIST_BASTION_GENERIC_DEGRADATION: [Processor; 1] = [Processor::Rule(&RULES_4)];
static LIST_BOTTOM_RAMPART: [Processor; 1] = [Processor::Rule(&RULES_5)];
static LIST_BRIDGE: [Processor; 1] = [Processor::Rule(&RULES_6)];
static LIST_EMPTY: [Processor; 0] = [];
static LIST_ENTRANCE_REPLACEMENT: [Processor; 1] = [Processor::Rule(&RULES_7)];
static LIST_FARM_DESERT: [Processor; 1] = [Processor::Rule(&RULES_8)];
static LIST_FARM_PLAINS: [Processor; 1] = [Processor::Rule(&RULES_9)];
static LIST_FARM_SAVANNA: [Processor; 1] = [Processor::Rule(&RULES_10)];
static LIST_FARM_SNOWY: [Processor; 1] = [Processor::Rule(&RULES_11)];
static LIST_FARM_TAIGA: [Processor; 1] = [Processor::Rule(&RULES_12)];
static LIST_FOSSIL_COAL: [Processor; 2] = [
	Processor::Rot {
		tag: None,
		integrity: 0.1,
	},
	Processor::Protected("minecraft:features_cannot_replace"),
];
static LIST_FOSSIL_DIAMONDS: [Processor; 3] = [
	Processor::Rot {
		tag: None,
		integrity: 0.1,
	},
	Processor::Rule(&RULES_13),
	Processor::Protected("minecraft:features_cannot_replace"),
];
static LIST_FOSSIL_ROT: [Processor; 2] = [
	Processor::Rot {
		tag: None,
		integrity: 0.9,
	},
	Processor::Protected("minecraft:features_cannot_replace"),
];
static LIST_HIGH_RAMPART: [Processor; 1] = [Processor::Rule(&RULES_14)];
static LIST_HIGH_WALL: [Processor; 1] = [Processor::Rule(&RULES_15)];
static LIST_HOUSING: [Processor; 1] = [Processor::Rule(&RULES_16)];
static LIST_MOSSIFY_10_PERCENT: [Processor; 1] = [Processor::Rule(&RULES_17)];
static LIST_MOSSIFY_20_PERCENT: [Processor; 1] = [Processor::Rule(&RULES_18)];
static LIST_MOSSIFY_70_PERCENT: [Processor; 1] = [Processor::Rule(&RULES_19)];
static LIST_OUTPOST_ROT: [Processor; 1] = [Processor::Rot {
	tag: None,
	integrity: 0.05,
}];
static LIST_RAMPART_DEGRADATION: [Processor; 1] = [Processor::Rule(&RULES_20)];
static LIST_ROOF: [Processor; 1] = [Processor::Rule(&RULES_21)];
static LIST_SIDE_WALL_DEGRADATION: [Processor; 1] = [Processor::Rule(&RULES_22)];
static LIST_STABLE_DEGRADATION: [Processor; 1] = [Processor::Rule(&RULES_23)];
static LIST_STREET_PLAINS: [Processor; 1] = [Processor::Rule(&RULES_24)];
static LIST_STREET_SAVANNA: [Processor; 1] = [Processor::Rule(&RULES_25)];
static LIST_STREET_SNOWY_OR_TAIGA: [Processor; 1] = [Processor::Rule(&RULES_26)];
static LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY: [Processor; 3] = [
	Processor::Rule(&RULES_27),
	Processor::Capped {
		delegate: &DELEGATE_28,
		min: 6,
		max: 6,
	},
	Processor::Capped {
		delegate: &DELEGATE_30,
		min: 3,
		max: 3,
	},
];
static LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY: [Processor; 2] = [
	Processor::Rule(&RULES_32),
	Processor::Capped {
		delegate: &DELEGATE_33,
		min: 2,
		max: 2,
	},
];
static LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY: [Processor; 1] = [Processor::Capped {
	delegate: &DELEGATE_35,
	min: 2,
	max: 2,
}];
static LIST_TREASURE_ROOMS: [Processor; 1] = [Processor::Rule(&RULES_37)];
static LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION: [Processor; 2] = [Processor::Rule(&RULES_38), Processor::Protected("minecraft:features_cannot_replace")];
static LIST_ZOMBIE_DESERT: [Processor; 1] = [Processor::Rule(&RULES_39)];
static LIST_ZOMBIE_PLAINS: [Processor; 1] = [Processor::Rule(&RULES_40)];
static LIST_ZOMBIE_SAVANNA: [Processor; 1] = [Processor::Rule(&RULES_41)];
static LIST_ZOMBIE_SNOWY: [Processor; 1] = [Processor::Rule(&RULES_42)];
static LIST_ZOMBIE_TAIGA: [Processor; 1] = [Processor::Rule(&RULES_43)];

/// The processor lists by name.
pub static PROCESSOR_LISTS: &[(&str, &[Processor])] = &[
	("minecraft:ancient_city_generic_degradation", &LIST_ANCIENT_CITY_GENERIC_DEGRADATION),
	("minecraft:ancient_city_start_degradation", &LIST_ANCIENT_CITY_START_DEGRADATION),
	("minecraft:ancient_city_walls_degradation", &LIST_ANCIENT_CITY_WALLS_DEGRADATION),
	("minecraft:bastion_generic_degradation", &LIST_BASTION_GENERIC_DEGRADATION),
	("minecraft:bottom_rampart", &LIST_BOTTOM_RAMPART),
	("minecraft:bridge", &LIST_BRIDGE),
	("minecraft:empty", &LIST_EMPTY),
	("minecraft:entrance_replacement", &LIST_ENTRANCE_REPLACEMENT),
	("minecraft:farm_desert", &LIST_FARM_DESERT),
	("minecraft:farm_plains", &LIST_FARM_PLAINS),
	("minecraft:farm_savanna", &LIST_FARM_SAVANNA),
	("minecraft:farm_snowy", &LIST_FARM_SNOWY),
	("minecraft:farm_taiga", &LIST_FARM_TAIGA),
	("minecraft:fossil_coal", &LIST_FOSSIL_COAL),
	("minecraft:fossil_diamonds", &LIST_FOSSIL_DIAMONDS),
	("minecraft:fossil_rot", &LIST_FOSSIL_ROT),
	("minecraft:high_rampart", &LIST_HIGH_RAMPART),
	("minecraft:high_wall", &LIST_HIGH_WALL),
	("minecraft:housing", &LIST_HOUSING),
	("minecraft:mossify_10_percent", &LIST_MOSSIFY_10_PERCENT),
	("minecraft:mossify_20_percent", &LIST_MOSSIFY_20_PERCENT),
	("minecraft:mossify_70_percent", &LIST_MOSSIFY_70_PERCENT),
	("minecraft:outpost_rot", &LIST_OUTPOST_ROT),
	("minecraft:rampart_degradation", &LIST_RAMPART_DEGRADATION),
	("minecraft:roof", &LIST_ROOF),
	("minecraft:side_wall_degradation", &LIST_SIDE_WALL_DEGRADATION),
	("minecraft:stable_degradation", &LIST_STABLE_DEGRADATION),
	("minecraft:street_plains", &LIST_STREET_PLAINS),
	("minecraft:street_savanna", &LIST_STREET_SAVANNA),
	("minecraft:street_snowy_or_taiga", &LIST_STREET_SNOWY_OR_TAIGA),
	("minecraft:trail_ruins_houses_archaeology", &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY),
	("minecraft:trail_ruins_roads_archaeology", &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY),
	("minecraft:trail_ruins_tower_top_archaeology", &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY),
	("minecraft:treasure_rooms", &LIST_TREASURE_ROOMS),
	("minecraft:trial_chambers_copper_bulb_degradation", &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION),
	("minecraft:zombie_desert", &LIST_ZOMBIE_DESERT),
	("minecraft:zombie_plains", &LIST_ZOMBIE_PLAINS),
	("minecraft:zombie_savanna", &LIST_ZOMBIE_SAVANNA),
	("minecraft:zombie_snowy", &LIST_ZOMBIE_SNOWY),
	("minecraft:zombie_taiga", &LIST_ZOMBIE_TAIGA),
];

/// The template pools, in the order of the names.
pub static POOLS: &[Pool] = &[
	Pool {
		name: "minecraft:abandoned_camp/camp/bamboo_jungle",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_1,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_2,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_3,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_4,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_5,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_6,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_7,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_8,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_9,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_10,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_11,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_12,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_13,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_14,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_15,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_16,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_17,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_18,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_19,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_20,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_21,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_22,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_23,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_24,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_25,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_26,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_27,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_28,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_29,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_30,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_31,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_32,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_33,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_34,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_35,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_36,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_37,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_38,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_39,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_40,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_41,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_42,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_43,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_44,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_45,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/bamboo_jungle/campsite_bamboo_jungle_1",
					processors: &INLINE_46,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/bamboo_jungle/campsite_bamboo_jungle_2",
					processors: &INLINE_47,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/bamboo_jungle/campsite_bamboo_jungle_3",
					processors: &INLINE_48,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/bamboo_jungle/campsite_bamboo_jungle_4",
					processors: &INLINE_49,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/birch_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_50,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_51,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_52,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_53,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_54,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_55,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_56,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_57,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_58,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_59,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_60,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_61,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_62,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_63,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_64,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_65,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_66,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_67,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_68,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_69,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_70,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_71,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_72,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_73,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_74,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_75,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_76,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_77,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_78,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_79,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_80,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_81,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_82,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_83,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_84,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_85,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_86,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_87,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_88,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_89,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_90,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_91,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_92,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_93,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_94,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/birch_forest/campsite_birch_forest_1",
					processors: &INLINE_95,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/birch_forest/campsite_birch_forest_2",
					processors: &INLINE_96,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/birch_forest/campsite_birch_forest_3",
					processors: &INLINE_97,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/birch_forest/campsite_birch_forest_4",
					processors: &INLINE_98,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/cherry_grove",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_99,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_100,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_101,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_102,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_103,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_104,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_105,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_106,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_107,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_108,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_109,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_110,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_111,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_112,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_113,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_114,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_115,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_116,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_117,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_118,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_119,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_120,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_121,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_122,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_123,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_124,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_125,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_126,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_127,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_128,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_129,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_130,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_131,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_132,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_133,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_134,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_135,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_136,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_137,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_138,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_139,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_140,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_141,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_142,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_143,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/cherry_grove/campsite_cherry_grove_1",
					processors: &INLINE_144,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/cherry_grove/campsite_cherry_grove_2",
					processors: &INLINE_145,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/cherry_grove/campsite_cherry_grove_3",
					processors: &INLINE_146,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/cherry_grove/campsite_cherry_grove_4",
					processors: &INLINE_147,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/dappled_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_148,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_149,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_150,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_151,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_152,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_153,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_154,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_155,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_156,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_157,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_158,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_159,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_160,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_161,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_162,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_163,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_164,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_165,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_166,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_167,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_168,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_169,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_170,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_171,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_172,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_173,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_174,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_175,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_176,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_177,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_178,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_179,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_180,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_181,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_182,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_183,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_184,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_185,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_186,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_187,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_188,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_189,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_190,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_191,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_192,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/dappled_forest/campsite_dappled_forest_1",
					processors: &INLINE_193,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/dappled_forest/campsite_dappled_forest_2",
					processors: &INLINE_194,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/dappled_forest/campsite_dappled_forest_3",
					processors: &INLINE_195,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/dappled_forest/campsite_dappled_forest_4",
					processors: &INLINE_196,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/flower_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_197,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_198,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_199,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_200,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_201,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_202,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_203,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_204,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_205,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_206,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_207,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_208,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_209,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_210,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_211,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_212,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_213,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_214,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_215,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_216,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_217,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_218,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_219,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_220,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_221,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_222,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_223,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_224,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_225,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_226,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_227,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_228,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_229,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_230,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_231,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_232,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_233,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_234,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_235,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_236,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_237,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_238,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_239,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_240,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_241,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/flower_forest/campsite_flower_forest_1",
					processors: &INLINE_242,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/flower_forest/campsite_flower_forest_2",
					processors: &INLINE_243,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/flower_forest/campsite_flower_forest_3",
					processors: &INLINE_244,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/flower_forest/campsite_flower_forest_4",
					processors: &INLINE_245,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_246,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_247,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_248,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_249,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_250,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_251,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_252,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_253,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_254,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_255,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_256,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_257,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_258,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_259,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_260,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_261,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_262,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_263,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_264,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_265,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_266,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_267,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_268,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_269,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_270,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_271,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_272,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_273,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_274,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_275,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_276,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_277,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_278,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_279,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_280,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_281,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_282,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_283,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_284,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_285,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_286,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_287,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_288,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_289,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_290,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/forest/campsite_forest_1",
					processors: &INLINE_291,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/forest/campsite_forest_2",
					processors: &INLINE_292,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/forest/campsite_forest_3",
					processors: &INLINE_293,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/forest/campsite_forest_4",
					processors: &INLINE_294,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/meadow",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_295,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_296,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_297,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_298,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_299,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_300,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_301,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_302,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_303,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_304,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_305,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_306,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_307,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_308,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_309,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_310,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_311,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_312,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_313,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_314,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_315,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_316,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_317,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_318,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_319,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_320,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_321,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_322,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_323,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_324,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_325,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_326,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_327,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_328,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_329,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_330,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_331,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_332,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_333,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_334,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_335,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_336,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_337,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_338,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_339,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/meadow/campsite_meadow_1",
					processors: &INLINE_340,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/meadow/campsite_meadow_2",
					processors: &INLINE_341,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/meadow/campsite_meadow_3",
					processors: &INLINE_342,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/meadow/campsite_meadow_4",
					processors: &INLINE_343,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/old_growth_birch_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_344,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_345,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_346,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_347,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_348,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_349,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_350,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_351,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_352,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_353,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_354,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_355,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_356,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_357,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_358,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_359,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_360,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_361,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_362,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_363,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_364,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_365,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_366,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_367,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_368,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_369,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_370,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_371,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_372,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_373,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_374,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_375,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_376,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_377,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_378,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_379,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_380,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_381,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_382,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_383,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_384,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_385,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_386,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_387,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_388,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_birch_forest/campsite_old_growth_birch_forest_1",
					processors: &INLINE_389,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_birch_forest/campsite_old_growth_birch_forest_2",
					processors: &INLINE_390,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_birch_forest/campsite_old_growth_birch_forest_3",
					processors: &INLINE_391,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_birch_forest/campsite_old_growth_birch_forest_4",
					processors: &INLINE_392,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/old_growth_pine_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_393,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_394,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_395,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_396,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_397,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_398,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_399,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_400,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_401,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_402,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_403,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_404,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_405,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_406,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_407,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_408,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_409,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_410,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_411,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_412,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_413,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_414,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_415,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_416,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_417,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_418,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_419,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_420,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_421,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_422,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_423,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_424,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_425,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_426,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_427,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_428,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_429,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_430,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_431,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_432,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_433,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_434,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_435,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_436,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_437,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_pine_taiga/campsite_old_growth_pine_taiga_1",
					processors: &INLINE_438,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_pine_taiga/campsite_old_growth_pine_taiga_2",
					processors: &INLINE_439,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_pine_taiga/campsite_old_growth_pine_taiga_3",
					processors: &INLINE_440,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_pine_taiga/campsite_old_growth_pine_taiga_4",
					processors: &INLINE_441,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/old_growth_spruce_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_442,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_443,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_444,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_445,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_446,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_447,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_448,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_449,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_450,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_451,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_452,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_453,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_454,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_455,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_456,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_457,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_458,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_459,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_460,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_461,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_462,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_463,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_464,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_465,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_466,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_467,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_468,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_469,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_470,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_471,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_472,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_473,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_474,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_475,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_476,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_477,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_478,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_479,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_480,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_481,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_482,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_483,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_484,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_485,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_486,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_spruce_taiga/campsite_old_growth_spruce_taiga_1",
					processors: &INLINE_487,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_spruce_taiga/campsite_old_growth_spruce_taiga_2",
					processors: &INLINE_488,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_spruce_taiga/campsite_old_growth_spruce_taiga_3",
					processors: &INLINE_489,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/old_growth_spruce_taiga/campsite_old_growth_spruce_taiga_4",
					processors: &INLINE_490,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/pale_garden",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_491,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_492,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_493,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_494,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_495,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_496,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_497,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_498,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_499,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_500,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_501,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_502,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_503,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_504,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_505,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_506,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_507,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_508,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_509,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_510,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_511,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_512,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_513,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_514,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_515,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_516,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_517,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_518,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_519,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_520,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_521,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_522,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_523,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_524,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_525,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_526,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_527,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_528,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_529,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_530,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_531,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_532,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_533,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_534,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_535,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/pale_garden/campsite_pale_garden_1",
					processors: &INLINE_536,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/pale_garden/campsite_pale_garden_2",
					processors: &INLINE_537,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/pale_garden/campsite_pale_garden_3",
					processors: &INLINE_538,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/pale_garden/campsite_pale_garden_4",
					processors: &INLINE_539,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/savanna",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_540,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_541,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_542,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_543,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_544,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_545,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_546,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_547,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_548,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_549,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_550,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_551,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_552,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_553,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_554,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_555,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_556,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_557,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_558,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_559,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_560,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_561,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_562,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_563,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_564,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_565,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_566,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_567,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_568,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_569,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_570,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_571,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_572,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_573,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_574,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_575,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_576,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_577,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_578,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_579,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_580,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_581,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_582,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_583,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_584,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/savanna/campsite_savanna_1",
					processors: &INLINE_585,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/savanna/campsite_savanna_2",
					processors: &INLINE_586,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/savanna/campsite_savanna_3",
					processors: &INLINE_587,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/savanna/campsite_savanna_4",
					processors: &INLINE_588,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/snowy_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_589,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_590,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_591,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_592,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_593,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_594,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_595,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_596,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_597,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_598,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_599,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_600,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_601,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_602,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_603,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_604,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_605,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_606,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_607,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_608,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_609,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_610,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_611,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_612,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_613,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_614,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_615,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_616,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_617,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_618,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_619,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_620,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_621,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_622,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_623,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_624,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_625,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_626,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_627,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_628,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_629,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_630,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_631,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_632,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_633,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/snowy_taiga/campsite_snowy_taiga_1",
					processors: &INLINE_634,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/snowy_taiga/campsite_snowy_taiga_2",
					processors: &INLINE_635,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/snowy_taiga/campsite_snowy_taiga_3",
					processors: &INLINE_636,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/snowy_taiga/campsite_snowy_taiga_4",
					processors: &INLINE_637,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/sparse_jungle",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_638,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_639,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_640,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_641,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_642,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_643,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_644,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_645,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_646,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_647,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_648,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_649,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_650,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_651,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_652,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_653,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_654,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_655,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_656,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_657,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_658,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_659,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_660,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_661,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_662,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_663,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_664,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_665,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_666,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_667,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_668,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_669,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_670,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_671,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_672,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_673,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_674,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_675,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_676,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_677,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_678,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_679,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_680,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_681,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_682,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/sparse_jungle/campsite_sparse_jungle_1",
					processors: &INLINE_683,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/sparse_jungle/campsite_sparse_jungle_2",
					processors: &INLINE_684,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/sparse_jungle/campsite_sparse_jungle_3",
					processors: &INLINE_685,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/sparse_jungle/campsite_sparse_jungle_4",
					processors: &INLINE_686,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/swamp",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_687,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_688,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_689,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_690,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_691,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_692,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_693,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_694,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_695,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_696,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_697,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_698,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_699,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_700,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_701,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_702,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_703,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_704,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_705,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_706,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_707,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_708,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_709,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_710,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_711,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_712,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_713,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_714,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_715,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_716,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_717,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_718,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_719,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_720,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_721,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_722,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_723,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_724,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_725,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_726,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_727,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_728,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_729,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_730,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_731,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/swamp/campsite_swamp_1",
					processors: &INLINE_732,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/swamp/campsite_swamp_2",
					processors: &INLINE_733,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/swamp/campsite_swamp_3",
					processors: &INLINE_734,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/swamp/campsite_swamp_4",
					processors: &INLINE_735,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_736,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_737,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_738,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_739,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_740,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_741,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_742,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_743,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_744,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_745,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_746,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_747,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_748,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_749,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_750,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_751,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_752,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_753,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_754,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_755,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_756,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_757,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_758,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_759,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_760,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_761,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_762,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_763,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_764,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_765,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_766,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_767,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_768,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_769,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_770,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_771,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_772,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_773,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_774,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_775,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_776,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_777,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_778,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_779,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_780,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/taiga/campsite_taiga_1",
					processors: &INLINE_781,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/taiga/campsite_taiga_2",
					processors: &INLINE_782,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/taiga/campsite_taiga_3",
					processors: &INLINE_783,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/taiga/campsite_taiga_4",
					processors: &INLINE_784,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/windswept_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_785,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_786,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_787,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_788,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_789,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_790,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_791,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_792,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_793,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_794,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_795,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_796,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_797,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_798,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_799,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_800,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_801,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_802,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_803,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_804,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_805,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_806,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_807,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_808,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_809,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_810,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_811,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_812,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_813,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_814,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_815,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_816,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_817,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_818,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_819,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_820,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_821,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_822,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_823,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_824,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_825,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_826,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_827,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_828,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_829,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/windswept_forest/campsite_windswept_forest_1",
					processors: &INLINE_830,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/windswept_forest/campsite_windswept_forest_2",
					processors: &INLINE_831,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/windswept_forest/campsite_windswept_forest_3",
					processors: &INLINE_832,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/windswept_forest/campsite_windswept_forest_4",
					processors: &INLINE_833,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/camp/wooded_badlands",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_1",
					processors: &INLINE_834,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_2",
					processors: &INLINE_835,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_3",
					processors: &INLINE_836,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_4",
					processors: &INLINE_837,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_5",
					processors: &INLINE_838,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_6",
					processors: &INLINE_839,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_7",
					processors: &INLINE_840,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_8",
					processors: &INLINE_841,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_9",
					processors: &INLINE_842,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_10",
					processors: &INLINE_843,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_11",
					processors: &INLINE_844,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_12",
					processors: &INLINE_845,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_13",
					processors: &INLINE_846,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_14",
					processors: &INLINE_847,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_chest_15",
					processors: &INLINE_848,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_1",
					processors: &INLINE_849,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_2",
					processors: &INLINE_850,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_3",
					processors: &INLINE_851,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_4",
					processors: &INLINE_852,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_5",
					processors: &INLINE_853,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_6",
					processors: &INLINE_854,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_7",
					processors: &INLINE_855,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_8",
					processors: &INLINE_856,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_9",
					processors: &INLINE_857,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_10",
					processors: &INLINE_858,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_11",
					processors: &INLINE_859,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_12",
					processors: &INLINE_860,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_13",
					processors: &INLINE_861,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_14",
					processors: &INLINE_862,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_barrel_15",
					processors: &INLINE_863,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_1",
					processors: &INLINE_864,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_2",
					processors: &INLINE_865,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_3",
					processors: &INLINE_866,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_4",
					processors: &INLINE_867,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_5",
					processors: &INLINE_868,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_6",
					processors: &INLINE_869,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_7",
					processors: &INLINE_870,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_8",
					processors: &INLINE_871,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_9",
					processors: &INLINE_872,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_10",
					processors: &INLINE_873,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_11",
					processors: &INLINE_874,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_12",
					processors: &INLINE_875,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_13",
					processors: &INLINE_876,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_14",
					processors: &INLINE_877,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/default/campsite_default_special_15",
					processors: &INLINE_878,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/wooded_badlands/campsite_wooded_badlands_1",
					processors: &INLINE_879,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/wooded_badlands/campsite_wooded_badlands_2",
					processors: &INLINE_880,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/wooded_badlands/campsite_wooded_badlands_3",
					processors: &INLINE_881,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/camp/wooded_badlands/campsite_wooded_badlands_4",
					processors: &INLINE_882,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/bamboo_jungle",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_1",
					processors: &INLINE_883,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_2",
					processors: &INLINE_884,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_3",
					processors: &INLINE_885,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_4",
					processors: &INLINE_886,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_5",
					processors: &INLINE_887,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_6",
					processors: &INLINE_888,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_7",
					processors: &INLINE_889,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_8",
					processors: &INLINE_890,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_9",
					processors: &INLINE_891,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_10",
					processors: &INLINE_892,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/birch_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_1",
					processors: &INLINE_893,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_2",
					processors: &INLINE_894,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_3",
					processors: &INLINE_895,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_4",
					processors: &INLINE_896,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_5",
					processors: &INLINE_897,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_6",
					processors: &INLINE_898,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_7",
					processors: &INLINE_899,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_8",
					processors: &INLINE_900,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_9",
					processors: &INLINE_901,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_10",
					processors: &INLINE_902,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/cherry_grove",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_1",
					processors: &INLINE_903,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_2",
					processors: &INLINE_904,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_3",
					processors: &INLINE_905,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_4",
					processors: &INLINE_906,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_5",
					processors: &INLINE_907,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_6",
					processors: &INLINE_908,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_7",
					processors: &INLINE_909,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_8",
					processors: &INLINE_910,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_9",
					processors: &INLINE_911,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_10",
					processors: &INLINE_912,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/dappled_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_1",
					processors: &INLINE_913,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_2",
					processors: &INLINE_914,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_3",
					processors: &INLINE_915,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_4",
					processors: &INLINE_916,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_5",
					processors: &INLINE_917,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_6",
					processors: &INLINE_918,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_7",
					processors: &INLINE_919,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_8",
					processors: &INLINE_920,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_9",
					processors: &INLINE_921,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_10",
					processors: &INLINE_922,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/flower_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_1",
					processors: &INLINE_923,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_2",
					processors: &INLINE_924,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_3",
					processors: &INLINE_925,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_4",
					processors: &INLINE_926,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_5",
					processors: &INLINE_927,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_6",
					processors: &INLINE_928,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_7",
					processors: &INLINE_929,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_8",
					processors: &INLINE_930,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_9",
					processors: &INLINE_931,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_10",
					processors: &INLINE_932,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_1",
					processors: &INLINE_933,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_2",
					processors: &INLINE_934,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_3",
					processors: &INLINE_935,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_4",
					processors: &INLINE_936,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_5",
					processors: &INLINE_937,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_6",
					processors: &INLINE_938,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_7",
					processors: &INLINE_939,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_8",
					processors: &INLINE_940,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_9",
					processors: &INLINE_941,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_10",
					processors: &INLINE_942,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/meadow",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_1",
					processors: &INLINE_943,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_2",
					processors: &INLINE_944,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_3",
					processors: &INLINE_945,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_4",
					processors: &INLINE_946,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_5",
					processors: &INLINE_947,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_6",
					processors: &INLINE_948,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_7",
					processors: &INLINE_949,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_8",
					processors: &INLINE_950,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_9",
					processors: &INLINE_951,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_10",
					processors: &INLINE_952,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/old_growth_birch_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_1",
					processors: &INLINE_953,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_2",
					processors: &INLINE_954,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_3",
					processors: &INLINE_955,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_4",
					processors: &INLINE_956,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_5",
					processors: &INLINE_957,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_6",
					processors: &INLINE_958,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_7",
					processors: &INLINE_959,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_8",
					processors: &INLINE_960,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_9",
					processors: &INLINE_961,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_10",
					processors: &INLINE_962,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/old_growth_pine_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_1",
					processors: &INLINE_963,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_2",
					processors: &INLINE_964,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_3",
					processors: &INLINE_965,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_4",
					processors: &INLINE_966,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_5",
					processors: &INLINE_967,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_6",
					processors: &INLINE_968,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_7",
					processors: &INLINE_969,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_8",
					processors: &INLINE_970,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_9",
					processors: &INLINE_971,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_10",
					processors: &INLINE_972,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_1",
					processors: &INLINE_973,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_2",
					processors: &INLINE_974,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_3",
					processors: &INLINE_975,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_4",
					processors: &INLINE_976,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_5",
					processors: &INLINE_977,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_6",
					processors: &INLINE_978,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_7",
					processors: &INLINE_979,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_8",
					processors: &INLINE_980,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_9",
					processors: &INLINE_981,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_10",
					processors: &INLINE_982,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/pale_garden",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_1",
					processors: &INLINE_983,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_2",
					processors: &INLINE_984,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_3",
					processors: &INLINE_985,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_4",
					processors: &INLINE_986,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_5",
					processors: &INLINE_987,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_6",
					processors: &INLINE_988,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_7",
					processors: &INLINE_989,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_8",
					processors: &INLINE_990,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_9",
					processors: &INLINE_991,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_10",
					processors: &INLINE_992,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/savanna",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_1",
					processors: &INLINE_993,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_2",
					processors: &INLINE_994,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_3",
					processors: &INLINE_995,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_4",
					processors: &INLINE_996,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_5",
					processors: &INLINE_997,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_6",
					processors: &INLINE_998,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_7",
					processors: &INLINE_999,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_8",
					processors: &INLINE_1000,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_9",
					processors: &INLINE_1001,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_10",
					processors: &INLINE_1002,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/snowy_taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_1",
					processors: &INLINE_1003,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_2",
					processors: &INLINE_1004,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_3",
					processors: &INLINE_1005,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_4",
					processors: &INLINE_1006,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_5",
					processors: &INLINE_1007,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_6",
					processors: &INLINE_1008,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_7",
					processors: &INLINE_1009,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_8",
					processors: &INLINE_1010,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_9",
					processors: &INLINE_1011,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_10",
					processors: &INLINE_1012,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/sparse_jungle",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_1",
					processors: &INLINE_1013,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_2",
					processors: &INLINE_1014,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_3",
					processors: &INLINE_1015,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_4",
					processors: &INLINE_1016,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_5",
					processors: &INLINE_1017,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_6",
					processors: &INLINE_1018,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_7",
					processors: &INLINE_1019,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_8",
					processors: &INLINE_1020,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_9",
					processors: &INLINE_1021,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_10",
					processors: &INLINE_1022,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/swamp",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_1",
					processors: &INLINE_1023,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_2",
					processors: &INLINE_1024,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_3",
					processors: &INLINE_1025,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_4",
					processors: &INLINE_1026,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_5",
					processors: &INLINE_1027,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_6",
					processors: &INLINE_1028,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_7",
					processors: &INLINE_1029,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_8",
					processors: &INLINE_1030,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_9",
					processors: &INLINE_1031,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_10",
					processors: &INLINE_1032,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/taiga",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_1",
					processors: &INLINE_1033,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_2",
					processors: &INLINE_1034,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_3",
					processors: &INLINE_1035,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_4",
					processors: &INLINE_1036,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_5",
					processors: &INLINE_1037,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_6",
					processors: &INLINE_1038,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_7",
					processors: &INLINE_1039,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_8",
					processors: &INLINE_1040,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_9",
					processors: &INLINE_1041,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_10",
					processors: &INLINE_1042,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/windswept_forest",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_1",
					processors: &INLINE_1043,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_2",
					processors: &INLINE_1044,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_3",
					processors: &INLINE_1045,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_4",
					processors: &INLINE_1046,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_5",
					processors: &INLINE_1047,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_6",
					processors: &INLINE_1048,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_7",
					processors: &INLINE_1049,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_8",
					processors: &INLINE_1050,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_9",
					processors: &INLINE_1051,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_10",
					processors: &INLINE_1052,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/tent/wooded_badlands",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_1",
					processors: &INLINE_1053,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_2",
					processors: &INLINE_1054,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_3",
					processors: &INLINE_1055,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_4",
					processors: &INLINE_1056,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_5",
					processors: &INLINE_1057,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_6",
					processors: &INLINE_1058,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_7",
					processors: &INLINE_1059,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_8",
					processors: &INLINE_1060,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_9",
					processors: &INLINE_1061,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_10",
					processors: &INLINE_1062,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/acacia",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:acacia_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/bamboo",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:bamboo_in_structure",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/birch",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:birch_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/birch_bees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:birch_bees_002",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/cherry",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:cherry_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/cherry_bees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:cherry_bees_005",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/fancy_oak",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:fancy_oak_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/fancy_oak_bees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:fancy_oak_bees_002",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/jungle",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:jungle_tree",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/mega_jungle",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:mega_jungle_tree_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/mega_pine",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:mega_pine_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/oak",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:oak_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/orange_poplar",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:orange_poplar",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/pale_oak",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:pale_oak_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/pine",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:pine_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/red_poplar",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:red_poplar",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/spruce",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:spruce_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/spruce_on_snow",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:spruce_on_snow",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/super_birch_bees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:super_birch_bees_0002",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/thick_spruce",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:mega_spruce_checked",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:abandoned_camp/trees/yellow_poplar",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:yellow_poplar",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:ancient_city/city/entrance",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_connector",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_path_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_path_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_path_3",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_path_4",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city/entrance/entrance_path_5",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:ancient_city/city_center",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/city_center_1",
					processors: &LIST_ANCIENT_CITY_START_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/city_center_2",
					processors: &LIST_ANCIENT_CITY_START_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/city_center_3",
					processors: &LIST_ANCIENT_CITY_START_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:ancient_city/city_center/walls",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/bottom_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/bottom_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/bottom_left_corner",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/bottom_right_corner_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/bottom_right_corner_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/left",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/right",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/top",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/top_right_corner",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/city_center/walls/top_left_corner",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:ancient_city/sculk",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Feature {
					feature: "minecraft:sculk_patch_ancient_city",
					projection: Projection::Rigid,
				},
				6,
			),
			(Element::Empty, 1),
		],
	},
	Pool {
		name: "minecraft:ancient_city/structures",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 7),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/barracks",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/chamber_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/chamber_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/chamber_3",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/sauna_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/small_statue",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/large_ruin_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/tall_ruin_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/tall_ruin_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/tall_ruin_3",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/tall_ruin_4",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::List {
					elements: &ELEMENTS_1,
					projection: Projection::Rigid,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/medium_ruin_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/medium_ruin_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/small_ruin_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/small_ruin_2",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/large_pillar_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/structures/medium_pillar_1",
					processors: &LIST_ANCIENT_CITY_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::List {
					elements: &ELEMENTS_2,
					projection: Projection::Rigid,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:ancient_city/walls",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_corner_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_intersection_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_lshape_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_3",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_4",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_passage_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_corner_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_corner_wall_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_horizontal_wall_stairs_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_horizontal_wall_stairs_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_horizontal_wall_stairs_3",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/ruined_horizontal_wall_stairs_4",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:ancient_city/walls/no_corners",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_1",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_2",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_3",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_4",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_stairs_5",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:ancient_city/walls/intact_horizontal_wall_bridge",
					processors: &LIST_ANCIENT_CITY_WALLS_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/blocks/gold",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/blocks/air",
					processors: &INLINE_1064,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:bastion/blocks/gold",
					processors: &INLINE_1065,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/bridge/bridge_pieces",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/bridge/bridge_pieces/bridge",
				processors: &LIST_BRIDGE,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/bridge/connectors",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/bridge/connectors/back_bridge_top",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/connectors/back_bridge_bottom",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/bridge/legs",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/bridge/legs/leg_0",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/legs/leg_1",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/bridge/rampart_plates",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/bridge/rampart_plates/plate_0",
				processors: &LIST_RAMPART_DEGRADATION,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/bridge/ramparts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/bridge/ramparts/rampart_0",
					processors: &LIST_RAMPART_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/ramparts/rampart_1",
					processors: &LIST_RAMPART_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/bridge/starting_pieces",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/bridge/starting_pieces/entrance",
					processors: &LIST_ENTRANCE_REPLACEMENT,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/starting_pieces/entrance_face",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/bridge/walls",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/bridge/walls/wall_base_0",
					processors: &LIST_RAMPART_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/walls/wall_base_1",
					processors: &LIST_RAMPART_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/connectors",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/hoglin_stable/connectors/end_post_connector",
				processors: &LIST_STABLE_DEGRADATION,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/large_stables/inner",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/inner_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/inner_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/inner_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/inner_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/inner_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/large_stables/outer",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/outer_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/outer_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/outer_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/outer_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/large_stables/outer_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/mirrored_starting_pieces",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/stairs_0_mirrored",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/stairs_1_mirrored",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/stairs_2_mirrored",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/stairs_3_mirrored",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/stairs_4_mirrored",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/posts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/posts/stair_post",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/posts/end_post",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/rampart_plates",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/hoglin_stable/rampart_plates/rampart_plate_1",
				processors: &LIST_STABLE_DEGRADATION,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/ramparts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/ramparts/ramparts_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/ramparts/ramparts_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/ramparts/ramparts_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/small_stables/inner",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/inner_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/inner_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/inner_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/inner_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/small_stables/outer",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/outer_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/outer_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/outer_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/small_stables/outer_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/stairs",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_1_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_1_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_1_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_1_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_1_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_2_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_2_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_2_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_2_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_2_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_3_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_3_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_3_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_3_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/stairs/stairs_3_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/starting_pieces",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/starting_stairs_0",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/starting_stairs_1",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/starting_stairs_2",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/starting_stairs_3",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/starting_pieces/starting_stairs_4",
					processors: &LIST_STABLE_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/wall_bases",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/hoglin_stable/walls/wall_base",
				processors: &LIST_STABLE_DEGRADATION,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/hoglin_stable/walls",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/walls/side_wall_0",
					processors: &LIST_SIDE_WALL_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/walls/side_wall_1",
					processors: &LIST_SIDE_WALL_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/mobs/hoglin",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/mobs/hoglin",
					processors: &INLINE_1066,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/empty",
					processors: &INLINE_1067,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/mobs/piglin",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/mobs/melee_piglin",
					processors: &INLINE_1068,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/sword_piglin",
					processors: &INLINE_1069,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/crossbow_piglin",
					processors: &INLINE_1070,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/empty",
					processors: &INLINE_1071,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/mobs/piglin_melee",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/mobs/melee_piglin_always",
					processors: &INLINE_1072,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/melee_piglin",
					processors: &INLINE_1073,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				5,
			),
			(
				Element::Single {
					location: "minecraft:bastion/mobs/sword_piglin",
					processors: &INLINE_1074,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/starts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/air_base",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/hoglin_stable/air_base",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/big_air_full",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/bridge/starting_pieces/entrance_base",
					processors: &LIST_BASTION_GENERIC_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/bases",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/treasure/bases/lava_basin",
				processors: &LIST_TREASURE_ROOMS,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/treasure/bases/centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/bases/centers/center_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/bases/centers/center_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/bases/centers/center_2",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/bases/centers/center_3",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/brains",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/treasure/brains/center_brain",
				processors: &LIST_TREASURE_ROOMS,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/treasure/connectors",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/connectors/center_to_wall_middle",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/connectors/center_to_wall_top",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/connectors/center_to_wall_top_entrance",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/corners/bottom",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/bottom/corner_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/bottom/corner_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/corners/edges",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/edges/bottom",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/edges/middle",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/edges/top",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/corners/middle",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/middle/corner_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/middle/corner_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/corners/top",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/top/corner_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/corners/top/corner_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/entrances",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/treasure/entrances/entrance_0",
				processors: &LIST_TREASURE_ROOMS,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/treasure/extensions/houses",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/house_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/house_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/extensions/large_pool",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/empty",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/empty",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/fire_room",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/large_bridge_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/large_bridge_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/large_bridge_2",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/large_bridge_3",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/roofed_bridge",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/empty",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/extensions/small_pool",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/empty",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/fire_room",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/empty",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/small_bridge_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/small_bridge_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/small_bridge_2",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/extensions/small_bridge_3",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/ramparts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/mid_wall_main",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/mid_wall_side",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/bottom_wall_0",
					processors: &LIST_BOTTOM_RAMPART,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/top_wall",
					processors: &LIST_HIGH_RAMPART,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/lava_basin_side",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/ramparts/lava_basin_main",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/roofs",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/roofs/wall_roof",
					processors: &LIST_ROOF,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/roofs/corner_roof",
					processors: &LIST_ROOF,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/roofs/center_roof",
					processors: &LIST_ROOF,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/stairs",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/treasure/stairs/lower_stairs",
				processors: &LIST_TREASURE_ROOMS,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/treasure/walls",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/lava_wall",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/entrance_wall",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/walls/bottom",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/bottom/wall_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/bottom/wall_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/bottom/wall_2",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/bottom/wall_3",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/walls/mid",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/mid/wall_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/mid/wall_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/mid/wall_2",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/walls/outer",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/top_corner",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/mid_corner",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/bottom_corner",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/outer_wall",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/medium_outer_wall",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/outer/tall_outer_wall",
					processors: &LIST_HIGH_WALL,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/treasure/walls/top",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/top/main_entrance",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/top/wall_0",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/treasure/walls/top/wall_1",
					processors: &LIST_TREASURE_ROOMS,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/center_pieces",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/center_pieces/center_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/center_pieces/center_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/center_pieces/center_2",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/edge_wall_units",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/wall_units/edge_0_large",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/edges",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/edges/edge_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/fillers/stage_0",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/fillers/stage_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/large_ramparts",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/ramparts/ramparts_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/pathways",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/pathways/pathway_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/pathways/pathway_wall_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/rampart_plates",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/rampart_plates/plate_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/ramparts",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/ramparts/ramparts_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/ramparts/ramparts_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/ramparts/ramparts_2",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/stages/rot/stage_1",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/stages/rot/stage_1_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/stages/stage_0",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_0_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_0_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_0_2",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_0_3",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/stages/stage_1",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_1_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_1_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_1_2",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_1_3",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/stages/stage_2",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_2_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_2_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/stages/stage_3",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_3_0",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_3_1",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_3_2",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/stages/stage_3_3",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:bastion/units/wall_units",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:bastion/units/wall_units/unit_0",
				processors: &LIST_HOUSING,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:bastion/units/walls/wall_bases",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:bastion/units/walls/wall_base",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:bastion/units/walls/connected_wall",
					processors: &LIST_HOUSING,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:empty",
		fallback: "minecraft:empty",
		elements: &[],
	},
	Pool {
		name: "minecraft:pillager_outpost/base_plates",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:pillager_outpost/base_plate",
				processors: &INLINE_1075,
				projection: Projection::Rigid,
				legacy: true,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:pillager_outpost/feature_plates",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:pillager_outpost/feature_plate",
				processors: &INLINE_1076,
				projection: Projection::TerrainMatching,
				legacy: true,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:pillager_outpost/features",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_cage1",
					processors: &INLINE_1077,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_cage2",
					processors: &INLINE_1078,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_cage_with_allays",
					processors: &INLINE_1079,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_logs",
					processors: &INLINE_1080,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_tent1",
					processors: &INLINE_1081,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_tent2",
					processors: &INLINE_1082,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:pillager_outpost/feature_targets",
					processors: &INLINE_1083,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(Element::Empty, 6),
		],
	},
	Pool {
		name: "minecraft:pillager_outpost/towers",
		fallback: "minecraft:empty",
		elements: &[(
			Element::List {
				elements: &ELEMENTS_3,
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trail_ruins/buildings",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_hall_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_hall_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_hall_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_hall_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_hall_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/large_room_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/large_room_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/large_room_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/large_room_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/large_room_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/one_room_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/one_room_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/one_room_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/one_room_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/one_room_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/buildings/grouped",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_full_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_full_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_full_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_full_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_full_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_lower_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_lower_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_lower_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_lower_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_lower_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_upper_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_upper_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_upper_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_upper_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_upper_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_room_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_room_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_room_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_room_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/buildings/group_room_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_6",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/decor/decor_7",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/roads",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/long_road_end",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_end_1",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_section_1",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_section_2",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_section_3",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_section_4",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/roads/road_spacer_1",
					processors: &LIST_TRAIL_RUINS_ROADS_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/tower",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/tower/additions",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/hall_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/hall_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/hall_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/hall_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/hall_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/large_hall_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/large_hall_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/large_hall_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/large_hall_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/large_hall_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/one_room_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/one_room_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/one_room_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/one_room_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/one_room_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/platform_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/platform_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/platform_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/platform_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/platform_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/stable_1",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/stable_2",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/stable_3",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/stable_4",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/stable_5",
					processors: &LIST_TRAIL_RUINS_HOUSES_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trail_ruins/tower/tower_top",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_top_1",
					processors: &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_top_2",
					processors: &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_top_3",
					processors: &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_top_4",
					processors: &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trail_ruins/tower/tower_top_5",
					processors: &LIST_TRAIL_RUINS_TOWER_TOP_ARCHAEOLOGY,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/atrium",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/bogged_relief",
					processors: &INLINE_1085,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/breeze_relief",
					processors: &INLINE_1086,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/spiral_relief",
					processors: &INLINE_1087,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/spider_relief",
					processors: &INLINE_1088,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/grand_staircase_1",
					processors: &INLINE_1089,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/grand_staircase_2",
					processors: &INLINE_1090,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium/grand_staircase_3",
					processors: &INLINE_1091,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/addon",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/full_stacked_walkway",
					processors: &INLINE_1092,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/full_stacked_walkway_2",
					processors: &INLINE_1093,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/full_corner_column",
					processors: &INLINE_1094,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/grate_bridge",
					processors: &INLINE_1095,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/hanging_platform",
					processors: &INLINE_1096,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/short_grate_platform",
					processors: &INLINE_1097,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/short_platform",
					processors: &INLINE_1098,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/lower_staircase_down",
					processors: &INLINE_1099,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/walkway_with_bridge_1",
					processors: &INLINE_1100,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/addon/c1_breeze",
					processors: &INLINE_1101,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/assembly",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/full_column",
					processors: &INLINE_1102,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_1",
					processors: &INLINE_1103,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_2",
					processors: &INLINE_1104,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_3",
					processors: &INLINE_1105,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_4",
					processors: &INLINE_1106,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_5",
					processors: &INLINE_1107,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_6",
					processors: &INLINE_1108,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/cover_7",
					processors: &INLINE_1109,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				5,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/platform_1",
					processors: &INLINE_1110,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/spawner_1",
					processors: &INLINE_1111,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/hanging_1",
					processors: &INLINE_1112,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/hanging_2",
					processors: &INLINE_1113,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/hanging_3",
					processors: &INLINE_1114,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/hanging_4",
					processors: &INLINE_1115,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/hanging_5",
					processors: &INLINE_1116,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/left_staircase_1",
					processors: &INLINE_1117,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/left_staircase_2",
					processors: &INLINE_1118,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/left_staircase_3",
					processors: &INLINE_1119,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/right_staircase_1",
					processors: &INLINE_1120,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/right_staircase_2",
					processors: &INLINE_1121,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly/right_staircase_3",
					processors: &INLINE_1122,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/end",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/end_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/end_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/entrance_cap",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/chamber/entrance_cap",
				processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/eruption",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/center_1",
					processors: &INLINE_1123,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/breeze_slice_1",
					processors: &INLINE_1124,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/slice_1",
					processors: &INLINE_1125,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/slice_2",
					processors: &INLINE_1126,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/slice_3",
					processors: &INLINE_1127,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/quadrant_1",
					processors: &INLINE_1128,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/quadrant_2",
					processors: &INLINE_1129,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/quadrant_3",
					processors: &INLINE_1130,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/quadrant_4",
					processors: &INLINE_1131,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption/quadrant_5",
					processors: &INLINE_1132,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/pedestal",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/center_1",
					processors: &INLINE_1133,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/slice_1",
					processors: &INLINE_1134,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/slice_2",
					processors: &INLINE_1135,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/slice_3",
					processors: &INLINE_1136,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/slice_4",
					processors: &INLINE_1137,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/slice_5",
					processors: &INLINE_1138,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/ominous_slice_1",
					processors: &INLINE_1139,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/quadrant_1",
					processors: &INLINE_1140,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/quadrant_2",
					processors: &INLINE_1141,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal/quadrant_3",
					processors: &INLINE_1142,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_1",
					processors: &INLINE_1143,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_2",
					processors: &INLINE_1144,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_3",
					processors: &INLINE_1145,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_4",
					processors: &INLINE_1146,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chamber/slanted",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/center",
					processors: &INLINE_1147,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/hallway_1",
					processors: &INLINE_1148,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/hallway_2",
					processors: &INLINE_1149,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/hallway_3",
					processors: &INLINE_1150,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_1",
					processors: &INLINE_1151,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_2",
					processors: &INLINE_1152,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_3",
					processors: &INLINE_1153,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/quadrant_4",
					processors: &INLINE_1154,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/ramp_1",
					processors: &INLINE_1155,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/ramp_2",
					processors: &INLINE_1156,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/ramp_3",
					processors: &INLINE_1157,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/ramp_4",
					processors: &INLINE_1158,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted/ominous_upper_arm_1",
					processors: &INLINE_1159,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chambers/end",
		fallback: "minecraft:trial_chambers/hallway/fallback",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/chamber_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/chests/contents/supply",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/chests/supply",
				processors: &INLINE_1160,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/chests/supply",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/chests/connectors/supply",
				processors: &INLINE_1161,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/corridor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/second_plate",
					processors: &INLINE_1162,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/intersection/intersection_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/intersection/intersection_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/intersection/intersection_3",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/first_plate",
					processors: &INLINE_1163,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/atrium_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/entrance_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/entrance_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/entrance_3",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/corridor/slices",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_3",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_4",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_5",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_6",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_7",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/straight_8",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/corridors/addon/lower",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 8),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/staircase",
					processors: &INLINE_1164,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/wall",
					processors: &INLINE_1165,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/ladder_to_middle",
					processors: &INLINE_1166,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/arrow_dispenser",
					processors: &INLINE_1167,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/bridge_lower",
					processors: &INLINE_1168,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/corridors/addon/middle",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 8),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/open_walkway",
					processors: &INLINE_1169,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/walled_walkway",
					processors: &INLINE_1170,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/corridors/addon/middle_upper",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 6),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/open_walkway_upper",
					processors: &INLINE_1171,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/chandelier_upper",
					processors: &INLINE_1172,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/decoration_upper",
					processors: &INLINE_1173,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/head_upper",
					processors: &INLINE_1174,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/reward_upper",
					processors: &INLINE_1175,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/decor",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 22),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/empty_pot",
					processors: &INLINE_1176,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/dead_bush_pot",
					processors: &INLINE_1177,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/undecorated_pot",
					processors: &INLINE_1178,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				10,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/flow_pot",
					processors: &INLINE_1179,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/guster_pot",
					processors: &INLINE_1180,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/scrape_pot",
					processors: &INLINE_1181,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/candle_1",
					processors: &INLINE_1182,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/candle_2",
					processors: &INLINE_1183,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/candle_3",
					processors: &INLINE_1184,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/candle_4",
					processors: &INLINE_1185,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/barrel",
					processors: &INLINE_1186,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				2,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/decor/bed",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/white_bed",
					processors: &INLINE_1187,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/light_gray_bed",
					processors: &INLINE_1188,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/gray_bed",
					processors: &INLINE_1189,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/black_bed",
					processors: &INLINE_1190,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/brown_bed",
					processors: &INLINE_1191,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/red_bed",
					processors: &INLINE_1192,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/orange_bed",
					processors: &INLINE_1193,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/yellow_bed",
					processors: &INLINE_1194,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/lime_bed",
					processors: &INLINE_1195,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/green_bed",
					processors: &INLINE_1196,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/cyan_bed",
					processors: &INLINE_1197,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/light_blue_bed",
					processors: &INLINE_1198,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/blue_bed",
					processors: &INLINE_1199,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/purple_bed",
					processors: &INLINE_1200,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/magenta_bed",
					processors: &INLINE_1201,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/pink_bed",
					processors: &INLINE_1202,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/decor/chamber",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 4),
			(
				Element::Single {
					location: "minecraft:trial_chambers/decor/undecorated_pot",
					processors: &INLINE_1203,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/decor/disposal",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/decor/disposal",
				processors: &INLINE_1204,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/dispensers/chamber",
		fallback: "minecraft:empty",
		elements: &[
			(Element::Empty, 1),
			(
				Element::Single {
					location: "minecraft:trial_chambers/dispensers/chamber",
					processors: &INLINE_1205,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/dispensers/wall_dispenser",
					processors: &INLINE_1206,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/dispensers/floor_dispenser",
					processors: &INLINE_1207,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/entrance",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/display_1",
					processors: &INLINE_1208,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/display_2",
					processors: &INLINE_1209,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/corridor/addon/display_3",
					processors: &INLINE_1210,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/hallway",
		fallback: "minecraft:trial_chambers/hallway/fallback",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/corridor_connector_1",
					processors: &INLINE_1211,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/upper_hallway_connector",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/lower_hallway_connector",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble",
					processors: &INLINE_1212,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/chamber_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/chamber_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/chamber_4",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/chamber_8",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/assembly",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/eruption",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/slanted",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/chamber/pedestal",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble_chamber",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				10,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble_chamber_thin",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/cache_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/left_corner",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/right_corner",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/corner_staircase",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/corner_staircase_down",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/long_straight_staircase",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/long_straight_staircase_down",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/straight",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/straight_staircase",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/straight_staircase_down",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/trapped_staircase",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/encounter_1",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/encounter_2",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/encounter_3",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/encounter_4",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/encounter_5",
					processors: &LIST_TRIAL_CHAMBERS_COPPER_BULB_DEGRADATION,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/hallway/fallback",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble",
					processors: &INLINE_1213,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble_chamber",
					processors: &INLINE_1214,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble_thin",
					processors: &INLINE_1215,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/hallway/rubble_chamber_thin",
					processors: &INLINE_1216,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/reward/all",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/reward/vault",
				processors: &INLINE_1217,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/reward/contents/default",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/reward/vault",
				processors: &INLINE_1218,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/reward/ominous_vault",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/reward/ominous_vault",
				processors: &INLINE_1219,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/all",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:trial_chambers/spawner/connectors/ranged",
					processors: &INLINE_1220,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/spawner/connectors/melee",
					processors: &INLINE_1221,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:trial_chambers/spawner/connectors/small_melee",
					processors: &INLINE_1222,
					projection: Projection::Rigid,
					legacy: false,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/breeze",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/connectors/breeze",
				processors: &INLINE_1223,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/contents/breeze",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/breeze/breeze",
				processors: &INLINE_1224,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/melee",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/connectors/melee",
				processors: &INLINE_1225,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/melee/husk",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/melee/husk",
				processors: &INLINE_1226,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/melee/spider",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/melee/spider",
				processors: &INLINE_1227,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/melee/zombie",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/melee/zombie",
				processors: &INLINE_1228,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/ranged",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/connectors/ranged",
				processors: &INLINE_1229,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/ranged/poison_skeleton",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/ranged/poison_skeleton",
				processors: &INLINE_1230,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/ranged/skeleton",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/ranged/skeleton",
				processors: &INLINE_1231,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/ranged/stray",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/ranged/stray",
				processors: &INLINE_1232,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/slow_ranged",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/connectors/slow_ranged",
				processors: &INLINE_1233,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/slow_ranged/poison_skeleton",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/slow_ranged/poison_skeleton",
				processors: &INLINE_1234,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/slow_ranged/skeleton",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/slow_ranged/skeleton",
				processors: &INLINE_1235,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/slow_ranged/stray",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/slow_ranged/stray",
				processors: &INLINE_1236,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/small_melee",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/connectors/small_melee",
				processors: &INLINE_1237,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/small_melee/baby_zombie",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/small_melee/baby_zombie",
				processors: &INLINE_1238,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/small_melee/cave_spider",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/small_melee/cave_spider",
				processors: &INLINE_1239,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/small_melee/silverfish",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/small_melee/silverfish",
				processors: &INLINE_1240,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:trial_chambers/spawner/small_melee/slime",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:trial_chambers/spawner/small_melee/slime",
				processors: &INLINE_1241,
				projection: Projection::Rigid,
				legacy: false,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/common/animals",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/common/animals/cows_1",
					processors: &INLINE_1242,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/pigs_1",
					processors: &INLINE_1243,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/horses_1",
					processors: &INLINE_1244,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/horses_2",
					processors: &INLINE_1245,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/horses_3",
					processors: &INLINE_1246,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/horses_4",
					processors: &INLINE_1247,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/horses_5",
					processors: &INLINE_1248,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_1",
					processors: &INLINE_1249,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_2",
					processors: &INLINE_1250,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(Element::Empty, 5),
		],
	},
	Pool {
		name: "minecraft:village/common/butcher_animals",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/common/animals/cows_1",
					processors: &INLINE_1251,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/pigs_1",
					processors: &INLINE_1252,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_1",
					processors: &INLINE_1253,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_2",
					processors: &INLINE_1254,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/common/cats",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_black",
					processors: &INLINE_1255,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_british",
					processors: &INLINE_1256,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_calico",
					processors: &INLINE_1257,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_persian",
					processors: &INLINE_1258,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_ragdoll",
					processors: &INLINE_1259,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_red",
					processors: &INLINE_1260,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_siamese",
					processors: &INLINE_1261,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_tabby",
					processors: &INLINE_1262,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_white",
					processors: &INLINE_1263,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/cat_jellie",
					processors: &INLINE_1264,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(Element::Empty, 3),
		],
	},
	Pool {
		name: "minecraft:village/common/iron_golem",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:village/common/iron_golem",
				processors: &INLINE_1265,
				projection: Projection::Rigid,
				legacy: true,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/common/sheep",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_1",
					processors: &INLINE_1266,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/common/animals/sheep_2",
					processors: &INLINE_1267,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/common/well_bottoms",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:village/common/well_bottom",
				processors: &INLINE_1268,
				projection: Projection::Rigid,
				legacy: true,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/desert/camel",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Single {
				location: "minecraft:village/desert/camel_spawn",
				processors: &INLINE_1269,
				projection: Projection::Rigid,
				legacy: true,
				waterlogging: None,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/desert/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/desert_lamp_1",
					processors: &INLINE_1270,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_cactus",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				4,
			),
			(Element::Empty, 10),
		],
	},
	Pool {
		name: "minecraft:village/desert/houses",
		fallback: "minecraft:village/desert/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_1",
					processors: &INLINE_1271,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_2",
					processors: &INLINE_1272,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_3",
					processors: &INLINE_1273,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_4",
					processors: &INLINE_1274,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_5",
					processors: &INLINE_1275,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_6",
					processors: &INLINE_1276,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_7",
					processors: &INLINE_1277,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_small_house_8",
					processors: &INLINE_1278,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_medium_house_1",
					processors: &INLINE_1279,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_medium_house_2",
					processors: &INLINE_1280,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_butcher_shop_1",
					processors: &INLINE_1281,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_tool_smith_1",
					processors: &INLINE_1282,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_fletcher_house_1",
					processors: &INLINE_1283,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_shepherd_house_1",
					processors: &INLINE_1284,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_armorer_1",
					processors: &INLINE_1285,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_fisher_1",
					processors: &INLINE_1286,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_tannery_1",
					processors: &INLINE_1287,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_cartographer_house_1",
					processors: &INLINE_1288,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_library_1",
					processors: &INLINE_1289,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_mason_1",
					processors: &INLINE_1290,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_weaponsmith_1",
					processors: &INLINE_1291,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_temple_1",
					processors: &INLINE_1292,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_temple_2",
					processors: &INLINE_1293,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_large_farm_1",
					processors: &LIST_FARM_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				11,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_farm_1",
					processors: &LIST_FARM_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_farm_2",
					processors: &LIST_FARM_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_animal_pen_1",
					processors: &INLINE_1294,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_animal_pen_2",
					processors: &INLINE_1295,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 5),
		],
	},
	Pool {
		name: "minecraft:village/desert/streets",
		fallback: "minecraft:village/desert/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/streets/corner_01",
					processors: &INLINE_1296,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/corner_02",
					processors: &INLINE_1297,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/straight_01",
					processors: &INLINE_1298,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/straight_02",
					processors: &INLINE_1299,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/straight_03",
					processors: &INLINE_1300,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/crossroad_01",
					processors: &INLINE_1301,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/crossroad_02",
					processors: &INLINE_1302,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/crossroad_03",
					processors: &INLINE_1303,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/square_01",
					processors: &INLINE_1304,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/square_02",
					processors: &INLINE_1305,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/streets/turn_01",
					processors: &INLINE_1306,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/terminators/terminator_01",
					processors: &INLINE_1307,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/terminators/terminator_02",
					processors: &INLINE_1308,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/town_centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_1",
					processors: &INLINE_1309,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				98,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_2",
					processors: &INLINE_1310,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				98,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_3",
					processors: &INLINE_1311,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				49,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_3",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/villagers/nitwit",
					processors: &INLINE_1312,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/villagers/baby",
					processors: &INLINE_1313,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/villagers/unemployed",
					processors: &INLINE_1314,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/zombie/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/desert_lamp_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_cactus",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				4,
			),
			(Element::Empty, 10),
		],
	},
	Pool {
		name: "minecraft:village/desert/zombie/houses",
		fallback: "minecraft:village/desert/zombie/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_3",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_4",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_5",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_6",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_7",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_small_house_8",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_medium_house_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/houses/desert_medium_house_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_butcher_shop_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_tool_smith_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_fletcher_house_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_shepherd_house_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_armorer_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_fisher_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_tannery_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_cartographer_house_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_library_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_mason_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_weaponsmith_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_temple_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_temple_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_large_farm_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_farm_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_farm_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_animal_pen_1",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/houses/desert_animal_pen_2",
					processors: &LIST_ZOMBIE_DESERT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 5),
		],
	},
	Pool {
		name: "minecraft:village/desert/zombie/streets",
		fallback: "minecraft:village/desert/zombie/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/corner_01",
					processors: &INLINE_1315,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/corner_02",
					processors: &INLINE_1316,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/straight_01",
					processors: &INLINE_1317,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/straight_02",
					processors: &INLINE_1318,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/straight_03",
					processors: &INLINE_1319,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/crossroad_01",
					processors: &INLINE_1320,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/crossroad_02",
					processors: &INLINE_1321,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/crossroad_03",
					processors: &INLINE_1322,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/square_01",
					processors: &INLINE_1323,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/square_02",
					processors: &INLINE_1324,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/streets/turn_01",
					processors: &INLINE_1325,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/zombie/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/terminators/terminator_01",
					processors: &INLINE_1326,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/terminators/terminator_02",
					processors: &INLINE_1327,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/desert/zombie/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/villagers/nitwit",
					processors: &INLINE_1328,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/desert/zombie/villagers/unemployed",
					processors: &INLINE_1329,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/plains_lamp_1",
					processors: &INLINE_1330,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Feature {
					feature: "minecraft:oak",
					projection: Projection::Rigid,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:flower_plain",
					projection: Projection::Rigid,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 2),
		],
	},
	Pool {
		name: "minecraft:village/plains/houses",
		fallback: "minecraft:village/plains/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_3",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_4",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_5",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_6",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_7",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_house_8",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_medium_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_medium_house_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_big_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_butcher_shop_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_butcher_shop_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_tool_smith_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_fletcher_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_shepherds_house_1",
					processors: &INLINE_1331,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_armorer_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_fisher_cottage_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_tannery_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_cartographer_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_library_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				5,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_library_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_masons_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_weaponsmith_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_temple_3",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_temple_4",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_stable_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_stable_2",
					processors: &INLINE_1332,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_large_farm_1",
					processors: &LIST_FARM_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_farm_1",
					processors: &LIST_FARM_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_animal_pen_1",
					processors: &INLINE_1333,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_animal_pen_2",
					processors: &INLINE_1334,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_animal_pen_3",
					processors: &INLINE_1335,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				5,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_accessory_1",
					processors: &INLINE_1336,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_meeting_point_4",
					processors: &LIST_MOSSIFY_70_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_meeting_point_5",
					processors: &INLINE_1337,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(Element::Empty, 10),
		],
	},
	Pool {
		name: "minecraft:village/plains/streets",
		fallback: "minecraft:village/plains/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/streets/corner_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/corner_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/corner_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_04",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_05",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/straight_06",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_04",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_05",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/crossroad_06",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/streets/turn_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_04",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/town_centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/town_centers/plains_fountain_01",
					processors: &LIST_MOSSIFY_20_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_1",
					processors: &LIST_MOSSIFY_20_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_2",
					processors: &INLINE_1338,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_3",
					processors: &LIST_MOSSIFY_70_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_fountain_01",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_3",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/trees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:oak",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/plains/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/villagers/nitwit",
					processors: &INLINE_1339,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/villagers/baby",
					processors: &INLINE_1340,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/villagers/unemployed",
					processors: &INLINE_1341,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/zombie/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/plains_lamp_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:oak",
					projection: Projection::Rigid,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:flower_plain",
					projection: Projection::Rigid,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 2),
		],
	},
	Pool {
		name: "minecraft:village/plains/zombie/houses",
		fallback: "minecraft:village/plains/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_3",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_4",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_5",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_6",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_7",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_small_house_8",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_medium_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_medium_house_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_big_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_butcher_shop_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_butcher_shop_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_tool_smith_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_fletcher_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_shepherds_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_armorer_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_fisher_cottage_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_tannery_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_cartographer_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_library_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_library_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_masons_house_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_weaponsmith_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_temple_3",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_temple_4",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_stable_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_stable_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_large_farm_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_small_farm_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_animal_pen_1",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/houses/plains_animal_pen_2",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_animal_pen_3",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				5,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_meeting_point_4",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/houses/plains_meeting_point_5",
					processors: &LIST_ZOMBIE_PLAINS,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(Element::Empty, 10),
		],
	},
	Pool {
		name: "minecraft:village/plains/zombie/streets",
		fallback: "minecraft:village/plains/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/corner_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/corner_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/corner_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_04",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_05",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/straight_06",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_02",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_03",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_04",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_05",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/crossroad_06",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/streets/turn_01",
					processors: &LIST_STREET_PLAINS,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/plains/zombie/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/villagers/nitwit",
					processors: &INLINE_1342,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/zombie/villagers/unemployed",
					processors: &INLINE_1343,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/savanna_lamp_post_01",
					processors: &INLINE_1344,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:acacia",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_melon",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 4),
		],
	},
	Pool {
		name: "minecraft:village/savanna/houses",
		fallback: "minecraft:village/savanna/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_1",
					processors: &INLINE_1345,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_2",
					processors: &INLINE_1346,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_3",
					processors: &INLINE_1347,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_4",
					processors: &INLINE_1348,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_5",
					processors: &INLINE_1349,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_6",
					processors: &INLINE_1350,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_7",
					processors: &INLINE_1351,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_house_8",
					processors: &INLINE_1352,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_medium_house_1",
					processors: &INLINE_1353,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_medium_house_2",
					processors: &INLINE_1354,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_butchers_shop_1",
					processors: &INLINE_1355,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_butchers_shop_2",
					processors: &INLINE_1356,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_tool_smith_1",
					processors: &INLINE_1357,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_fletcher_house_1",
					processors: &INLINE_1358,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_shepherd_1",
					processors: &INLINE_1359,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_armorer_1",
					processors: &INLINE_1360,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_fisher_cottage_1",
					processors: &INLINE_1361,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_tannery_1",
					processors: &INLINE_1362,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_cartographer_1",
					processors: &INLINE_1363,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_library_1",
					processors: &INLINE_1364,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_mason_1",
					processors: &INLINE_1365,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_weaponsmith_1",
					processors: &INLINE_1366,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_weaponsmith_2",
					processors: &INLINE_1367,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_temple_1",
					processors: &INLINE_1368,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_temple_2",
					processors: &INLINE_1369,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_large_farm_1",
					processors: &LIST_FARM_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_large_farm_2",
					processors: &LIST_FARM_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				6,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_farm",
					processors: &LIST_FARM_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_animal_pen_1",
					processors: &INLINE_1370,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_animal_pen_2",
					processors: &INLINE_1371,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_animal_pen_3",
					processors: &INLINE_1372,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 5),
		],
	},
	Pool {
		name: "minecraft:village/savanna/streets",
		fallback: "minecraft:village/savanna/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/corner_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/corner_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_06",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_08",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_09",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_10",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/straight_11",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_06",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/crossroad_07",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/split_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/split_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/streets/turn_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/terminators/terminator_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/town_centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_1",
					processors: &INLINE_1373,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				100,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_2",
					processors: &INLINE_1374,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_3",
					processors: &INLINE_1375,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_4",
					processors: &INLINE_1376,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_3",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_4",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/trees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:acacia",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/savanna/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/villagers/nitwit",
					processors: &INLINE_1377,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/villagers/baby",
					processors: &INLINE_1378,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/villagers/unemployed",
					processors: &INLINE_1379,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/zombie/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/savanna_lamp_post_01",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:acacia",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_hay",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_melon",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 4),
		],
	},
	Pool {
		name: "minecraft:village/savanna/zombie/houses",
		fallback: "minecraft:village/savanna/zombie/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_3",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_4",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_5",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_6",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_7",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_small_house_8",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_medium_house_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_medium_house_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_butchers_shop_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_butchers_shop_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_tool_smith_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_fletcher_house_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_shepherd_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_armorer_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_fisher_cottage_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_tannery_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_cartographer_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_library_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_mason_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_weaponsmith_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_weaponsmith_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_temple_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_temple_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_large_farm_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_large_farm_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_small_farm",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/houses/savanna_animal_pen_1",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_animal_pen_2",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/houses/savanna_animal_pen_3",
					processors: &LIST_ZOMBIE_SAVANNA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 5),
		],
	},
	Pool {
		name: "minecraft:village/savanna/zombie/streets",
		fallback: "minecraft:village/savanna/zombie/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/corner_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/corner_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_06",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_08",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_09",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_10",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/straight_11",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_06",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/crossroad_07",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/split_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/split_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/streets/turn_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/zombie/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_01",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_02",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_03",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_04",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/terminators/terminator_05",
					processors: &LIST_STREET_SAVANNA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/savanna/zombie/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/villagers/nitwit",
					processors: &INLINE_1380,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/savanna/zombie/villagers/unemployed",
					processors: &INLINE_1381,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_01",
					processors: &INLINE_1382,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_02",
					processors: &INLINE_1383,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_03",
					processors: &INLINE_1384,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:spruce",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_snow",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_ice",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 9),
		],
	},
	Pool {
		name: "minecraft:village/snowy/houses",
		fallback: "minecraft:village/snowy/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_1",
					processors: &INLINE_1385,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_2",
					processors: &INLINE_1386,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_3",
					processors: &INLINE_1387,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_4",
					processors: &INLINE_1388,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_5",
					processors: &INLINE_1389,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_6",
					processors: &INLINE_1390,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_7",
					processors: &INLINE_1391,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_small_house_8",
					processors: &INLINE_1392,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_medium_house_1",
					processors: &INLINE_1393,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_medium_house_2",
					processors: &INLINE_1394,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_medium_house_3",
					processors: &INLINE_1395,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_butchers_shop_1",
					processors: &INLINE_1396,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_butchers_shop_2",
					processors: &INLINE_1397,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_tool_smith_1",
					processors: &INLINE_1398,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_fletcher_house_1",
					processors: &INLINE_1399,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_shepherds_house_1",
					processors: &INLINE_1400,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_armorer_house_1",
					processors: &INLINE_1401,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_armorer_house_2",
					processors: &INLINE_1402,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_fisher_cottage",
					processors: &INLINE_1403,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_tannery_1",
					processors: &INLINE_1404,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_cartographer_house_1",
					processors: &INLINE_1405,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_library_1",
					processors: &INLINE_1406,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_masons_house_1",
					processors: &INLINE_1407,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_masons_house_2",
					processors: &INLINE_1408,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_weapon_smith_1",
					processors: &INLINE_1409,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_temple_1",
					processors: &INLINE_1410,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_farm_1",
					processors: &LIST_FARM_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_farm_2",
					processors: &LIST_FARM_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_animal_pen_1",
					processors: &INLINE_1411,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_animal_pen_2",
					processors: &INLINE_1412,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 6),
		],
	},
	Pool {
		name: "minecraft:village/snowy/streets",
		fallback: "minecraft:village/snowy/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/corner_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/corner_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/corner_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/square_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/straight_08",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/crossroad_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/crossroad_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/crossroad_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/crossroad_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/crossroad_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/streets/turn_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/town_centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_1",
					processors: &INLINE_1413,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				100,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_2",
					processors: &INLINE_1414,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				50,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_3",
					processors: &INLINE_1415,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				150,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_1",
					processors: &INLINE_1416,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_2",
					processors: &INLINE_1417,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_3",
					processors: &INLINE_1418,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/trees",
		fallback: "minecraft:empty",
		elements: &[(
			Element::Feature {
				feature: "minecraft:spruce",
				projection: Projection::Rigid,
			},
			1,
		)],
	},
	Pool {
		name: "minecraft:village/snowy/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/villagers/nitwit",
					processors: &INLINE_1419,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/villagers/baby",
					processors: &INLINE_1420,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/villagers/unemployed",
					processors: &INLINE_1421,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/zombie/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_01",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_02",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/snowy_lamp_post_03",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:spruce",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_snow",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_ice",
					projection: Projection::Rigid,
				},
				4,
			),
			(Element::Empty, 7),
		],
	},
	Pool {
		name: "minecraft:village/snowy/zombie/houses",
		fallback: "minecraft:village/snowy/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_3",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_4",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_5",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_6",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_7",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_small_house_8",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_medium_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_medium_house_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/houses/snowy_medium_house_3",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_butchers_shop_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_butchers_shop_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_tool_smith_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_fletcher_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_shepherds_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_armorer_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_armorer_house_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_fisher_cottage",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_tannery_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_cartographer_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_library_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_masons_house_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_masons_house_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_weapon_smith_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_temple_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_farm_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_farm_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_animal_pen_1",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/houses/snowy_animal_pen_2",
					processors: &LIST_ZOMBIE_SNOWY,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 6),
		],
	},
	Pool {
		name: "minecraft:village/snowy/zombie/streets",
		fallback: "minecraft:village/snowy/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/corner_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/corner_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/corner_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/square_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/straight_08",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/crossroad_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/crossroad_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/crossroad_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/crossroad_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/crossroad_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/streets/turn_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/snowy/zombie/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/villagers/nitwit",
					processors: &INLINE_1422,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/snowy/zombie/villagers/unemployed",
					processors: &INLINE_1423,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_lamp_post_1",
					processors: &INLINE_1424,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_1",
					processors: &INLINE_1425,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_2",
					processors: &INLINE_1426,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_3",
					processors: &INLINE_1427,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_4",
					processors: &INLINE_1428,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_5",
					processors: &INLINE_1429,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_6",
					processors: &INLINE_1430,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:spruce",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pine",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_pumpkin",
					projection: Projection::Rigid,
				},
				2,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_taiga_grass",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_berry_bush",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 4),
		],
	},
	Pool {
		name: "minecraft:village/taiga/houses",
		fallback: "minecraft:village/taiga/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_house_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_house_3",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_house_4",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_house_5",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_medium_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_medium_house_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_medium_house_3",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_medium_house_4",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_butcher_shop_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_tool_smith_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_fletcher_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_shepherds_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_armorer_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_armorer_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_fisher_cottage_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_tannery_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_cartographer_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_library_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_masons_house_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_weaponsmith_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_weaponsmith_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_temple_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_large_farm_1",
					processors: &LIST_FARM_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				6,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_large_farm_2",
					processors: &LIST_FARM_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				6,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_farm_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_animal_pen_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 6),
		],
	},
	Pool {
		name: "minecraft:village/taiga/streets",
		fallback: "minecraft:village/taiga/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/corner_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/corner_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/corner_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/straight_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/crossroad_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/streets/turn_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/terminators",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/plains/terminators/terminator_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/town_centers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/town_centers/taiga_meeting_point_1",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				49,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/town_centers/taiga_meeting_point_2",
					processors: &LIST_MOSSIFY_10_PERCENT,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				49,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/town_centers/taiga_meeting_point_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/town_centers/taiga_meeting_point_2",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/villagers/nitwit",
					processors: &INLINE_1431,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/villagers/baby",
					processors: &INLINE_1432,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/villagers/unemployed",
					processors: &INLINE_1433,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/zombie/decor",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_1",
					processors: &INLINE_1434,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_2",
					processors: &INLINE_1435,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_3",
					processors: &INLINE_1436,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/taiga_decoration_4",
					processors: &INLINE_1437,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Feature {
					feature: "minecraft:spruce",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pine",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:pile_pumpkin",
					projection: Projection::Rigid,
				},
				2,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_taiga_grass",
					projection: Projection::Rigid,
				},
				4,
			),
			(
				Element::Feature {
					feature: "minecraft:patch_berry_bush",
					projection: Projection::Rigid,
				},
				1,
			),
			(Element::Empty, 4),
		],
	},
	Pool {
		name: "minecraft:village/taiga/zombie/houses",
		fallback: "minecraft:village/taiga/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_small_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_small_house_2",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_small_house_3",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_small_house_4",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_small_house_5",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_medium_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_medium_house_2",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_medium_house_3",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_medium_house_4",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_butcher_shop_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_tool_smith_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_fletcher_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_shepherds_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_armorer_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_fisher_cottage_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_tannery_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_cartographer_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_library_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_masons_house_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_weaponsmith_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_weaponsmith_2",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_temple_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_large_farm_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				6,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/houses/taiga_large_farm_2",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				6,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_small_farm_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/houses/taiga_animal_pen_1",
					processors: &LIST_ZOMBIE_TAIGA,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(Element::Empty, 6),
		],
	},
	Pool {
		name: "minecraft:village/taiga/zombie/streets",
		fallback: "minecraft:village/taiga/terminators",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/corner_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/corner_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/corner_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				7,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/straight_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				4,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_02",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_03",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_04",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_05",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/crossroad_06",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				2,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/streets/turn_01",
					processors: &LIST_STREET_SNOWY_OR_TAIGA,
					projection: Projection::TerrainMatching,
					legacy: true,
					waterlogging: None,
				},
				3,
			),
		],
	},
	Pool {
		name: "minecraft:village/taiga/zombie/villagers",
		fallback: "minecraft:empty",
		elements: &[
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/villagers/nitwit",
					processors: &INLINE_1438,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				1,
			),
			(
				Element::Single {
					location: "minecraft:village/taiga/zombie/villagers/unemployed",
					processors: &INLINE_1439,
					projection: Projection::Rigid,
					legacy: true,
					waterlogging: None,
				},
				10,
			),
		],
	},
];

/// The pool aliases of the jigsaw structures.
pub static POOL_ALIASES: &[(&str, &[Alias])] = &[(
	"minecraft:trial_chambers",
	&[
		Alias::RandomGroup(&[
			(
				&[
					Alias::Direct("minecraft:trial_chambers/spawner/contents/ranged", "minecraft:trial_chambers/spawner/ranged/skeleton"),
					Alias::Direct("minecraft:trial_chambers/spawner/contents/slow_ranged", "minecraft:trial_chambers/spawner/slow_ranged/skeleton"),
				],
				1,
			),
			(
				&[
					Alias::Direct("minecraft:trial_chambers/spawner/contents/ranged", "minecraft:trial_chambers/spawner/ranged/stray"),
					Alias::Direct("minecraft:trial_chambers/spawner/contents/slow_ranged", "minecraft:trial_chambers/spawner/slow_ranged/stray"),
				],
				1,
			),
			(
				&[
					Alias::Direct("minecraft:trial_chambers/spawner/contents/ranged", "minecraft:trial_chambers/spawner/ranged/poison_skeleton"),
					Alias::Direct("minecraft:trial_chambers/spawner/contents/slow_ranged", "minecraft:trial_chambers/spawner/slow_ranged/poison_skeleton"),
				],
				1,
			),
		]),
		Alias::Random(
			"minecraft:trial_chambers/spawner/contents/melee",
			&[
				("minecraft:trial_chambers/spawner/melee/zombie", 1),
				("minecraft:trial_chambers/spawner/melee/husk", 1),
				("minecraft:trial_chambers/spawner/melee/spider", 1),
			],
		),
		Alias::Random(
			"minecraft:trial_chambers/spawner/contents/small_melee",
			&[
				("minecraft:trial_chambers/spawner/small_melee/slime", 1),
				("minecraft:trial_chambers/spawner/small_melee/cave_spider", 1),
				("minecraft:trial_chambers/spawner/small_melee/silverfish", 1),
				("minecraft:trial_chambers/spawner/small_melee/baby_zombie", 1),
			],
		),
	],
)];
