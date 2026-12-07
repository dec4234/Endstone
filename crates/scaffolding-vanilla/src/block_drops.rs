//! The items that a block drops when it breaks with no tool rules (an explosion): the vanilla
//! loot of the common blocks, without fortune, silk touch or tool checks.
//!
//! Most blocks drop their own item. Stone drops cobblestone, ores drop their raw item, grass
//! drops dirt, a door drops from its lower half and a bed from its foot. Glass, ice, leaves,
//! grass plants, fluids, fire and blocks with no item drop nothing.

use scaffolding_core::ItemStack;
use scaffolding_core::instance::block::{block_name, property};

/// The item that a block state drops, or `None` for no drop.
pub fn block_drop(state: i32) -> Option<ItemStack> {
	let name = block_name(state)?.trim_start_matches("minecraft:");
	// The second half of a block with two halves drops nothing (the other half drops the item).
	if property(state, "half") == Some("upper") && (name.ends_with("_door") || is_tall_plant(name)) {
		return None;
	}
	if name.ends_with("_bed") && property(state, "part") == Some("head") {
		return None;
	}
	let (item, count) = match name {
		"air"
		| "cave_air"
		| "void_air"
		| "water"
		| "lava"
		| "fire"
		| "soul_fire"
		| "bubble_column"
		| "piston_head"
		| "moving_piston"
		| "frosted_ice"
		| "spawner"
		| "budding_amethyst"
		| "end_portal"
		| "nether_portal"
		| "end_gateway"
		| "end_portal_frame"
		| "bedrock"
		| "barrier"
		| "light"
		| "structure_void"
		| "reinforced_deepslate" => return None,
		_ if name.contains("glass") || name.ends_with("leaves") || name.starts_with("infested_") => return None,
		"ice" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "seagrass" | "tall_seagrass" | "cobweb" | "turtle_egg" | "sniffer_egg" | "cave_vines" | "cave_vines_plant" => return None,
		"stone" => ("cobblestone", 1),
		"deepslate" => ("cobbled_deepslate", 1),
		"grass_block" | "dirt_path" | "farmland" | "mycelium" | "podzol" => ("dirt", 1),
		"coal_ore" | "deepslate_coal_ore" => ("coal", 1),
		"iron_ore" | "deepslate_iron_ore" => ("raw_iron", 1),
		"gold_ore" | "deepslate_gold_ore" => ("raw_gold", 1),
		"copper_ore" | "deepslate_copper_ore" => ("raw_copper", 3),
		"diamond_ore" | "deepslate_diamond_ore" => ("diamond", 1),
		"emerald_ore" | "deepslate_emerald_ore" => ("emerald", 1),
		"lapis_ore" | "deepslate_lapis_ore" => ("lapis_lazuli", 5),
		"redstone_ore" | "deepslate_redstone_ore" => ("redstone", 4),
		"nether_quartz_ore" => ("quartz", 1),
		"nether_gold_ore" => ("gold_nugget", 4),
		"bookshelf" => ("book", 3),
		"clay" => ("clay_ball", 4),
		"glowstone" => ("glowstone_dust", 3),
		"melon" => ("melon_slice", 5),
		"snow_block" => ("snowball", 4),
		"snow" => ("snowball", property(state, "layers").and_then(|l| l.parse().ok()).unwrap_or(1)),
		"redstone_wire" => ("redstone", 1),
		"tripwire" => ("string", 1),
		"wheat" => ("wheat_seeds", 1),
		"carrots" => ("carrot", 1),
		"potatoes" => ("potato", 1),
		"beetroots" => ("beetroot_seeds", 1),
		"cocoa" => ("cocoa_beans", 1),
		"sweet_berry_bush" => ("sweet_berries", 1),
		"dead_bush" => ("stick", 1),
		"wall_torch" => ("torch", 1),
		"soul_wall_torch" => ("soul_torch", 1),
		"redstone_wall_torch" => ("redstone_torch", 1),
		"attached_melon_stem" | "melon_stem" => ("melon_seeds", 1),
		"attached_pumpkin_stem" | "pumpkin_stem" => ("pumpkin_seeds", 1),
		_ => {
			let count = if name.ends_with("_slab") && property(state, "type") == Some("double") {
				2
			} else {
				1
			};
			let item = wall_variant(name).unwrap_or_else(|| name.to_string());
			return ItemStack::of(&item).map(|s| s.with_count(count));
		}
	};
	ItemStack::of(item).map(|s| s.with_count(count))
}

fn is_tall_plant(name: &str) -> bool {
	matches!(name, "sunflower" | "lilac" | "rose_bush" | "peony" | "tall_grass" | "large_fern" | "tall_seagrass" | "pitcher_plant")
}

/// The item of a block on a wall: `oak_wall_sign` gives `oak_sign`, `white_wall_banner` gives
/// `white_banner`, `skeleton_wall_skull` gives `skeleton_skull`.
fn wall_variant(name: &str) -> Option<String> {
	let (before, after) = name.split_once("_wall_")?;
	Some(format!("{before}_{after}"))
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::{default_state, with_property};

	fn drop(name: &str) -> Option<(String, i32)> {
		block_drop(default_state(name).unwrap()).map(|s| (s.name().to_string(), s.count()))
	}

	#[test]
	fn common_blocks_drop_the_vanilla_item() {
		assert_eq!(drop("stone"), Some(("minecraft:cobblestone".into(), 1)));
		assert_eq!(drop("grass_block"), Some(("minecraft:dirt".into(), 1)));
		assert_eq!(drop("oak_planks"), Some(("minecraft:oak_planks".into(), 1)));
		assert_eq!(drop("iron_ore"), Some(("minecraft:raw_iron".into(), 1)));
		assert_eq!(drop("oak_wall_sign"), Some(("minecraft:oak_sign".into(), 1)));
		assert_eq!(drop("glass"), None);
		assert_eq!(drop("water"), None);
		assert_eq!(drop("oak_leaves"), None);
		let door = default_state("oak_door").unwrap();
		assert!(block_drop(door).is_some());
		assert!(block_drop(with_property(door, "half", "upper").unwrap()).is_none());
		let slab = with_property(default_state("oak_slab").unwrap(), "type", "double").unwrap();
		assert_eq!(block_drop(slab).map(|s| s.count()), Some(2));
	}
}
