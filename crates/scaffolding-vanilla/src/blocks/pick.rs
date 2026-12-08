//! The vanilla pick block key (the middle mouse button on a block).
//!
//! The item of the block (`pick_item`) is the block item for most blocks. A crop gives its seed,
//! a block on a wall gives its item, a flower pot gives its plant, and fluids, fire and portals
//! give nothing.
//!
//! Like vanilla (`ServerGamePacketListenerImpl.tryPickItem`):
//! - If the item is in the hotbar, the player selects that slot.
//! - If the item is in the main inventory, it changes places with the item of a suitable
//!   hotbar slot (`suitable_hotbar_slot`), and the player selects that slot.
//! - Else, in creative mode, the player gets one item in a suitable hotbar slot. The old item of
//!   that slot moves to the first empty slot. If there is no empty slot, the old item goes away.
//!
//! The data of block entities (the control key) is not copied into the item.

use crate::enchantment::is_enchanted;
use scaffolding_core::event::{Event, PlayerPickBlock};
use scaffolding_core::instance::block::{block_name, is_air, item_by_name, property};
use scaffolding_core::inventory::{PlayerInventory, slot};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{GameContext, ItemStack};

pub(super) fn register_events(ctx: &mut GameContext) {
	ctx.events.on(pick_block);
}

fn pick_block(ctx: &mut GameContext, e: &mut PlayerPickBlock) {
	if e.is_cancelled() {
		return;
	}
	let Some(item) = pick_item(e.block) else { return };
	let Some(player) = ctx.players.get_mut(e.player) else { return };
	if player.is_dead() {
		return;
	}
	let creative = player.game_mode == GameMode::Creative;
	if let Some(held) = pick(player.inventory_mut(), item, creative) {
		// Like vanilla, tell the client the held slot also when it does not change.
		player.set_held_slot(held);
	}
}

/// The item that the pick block key gives for a block state (one item), or `None` if the block
/// has no item.
pub fn pick_item(state: i32) -> Option<ItemStack> {
	if is_air(state) {
		return None;
	}
	let name = block_name(state)?.trim_start_matches("minecraft:");
	let item = match name {
		"wheat" => "wheat_seeds",
		"carrots" => "carrot",
		"potatoes" => "potato",
		"beetroots" => "beetroot_seeds",
		"torchflower_crop" => "torchflower_seeds",
		"pitcher_crop" => "pitcher_pod",
		"cocoa" => "cocoa_beans",
		"sweet_berry_bush" => "sweet_berries",
		"cave_vines" | "cave_vines_plant" => "glow_berries",
		"melon_stem" | "attached_melon_stem" => "melon_seeds",
		"pumpkin_stem" | "attached_pumpkin_stem" => "pumpkin_seeds",
		"redstone_wire" => "redstone",
		"tripwire" => "string",
		"wall_torch" => "torch",
		"kelp_plant" => "kelp",
		"twisting_vines_plant" => "twisting_vines",
		"weeping_vines_plant" => "weeping_vines",
		"big_dripleaf_stem" => "big_dripleaf",
		"bamboo_sapling" => "bamboo",
		"tall_seagrass" => "seagrass",
		"powder_snow" => "powder_snow_bucket",
		"water_cauldron" | "lava_cauldron" | "powder_snow_cauldron" => "cauldron",
		"piston_head" if property(state, "type") == Some("sticky") => "sticky_piston",
		"piston_head" => "piston",
		"potted_azalea_bush" => "azalea",
		"potted_flowering_azalea_bush" => "flowering_azalea",
		_ if name.ends_with("candle_cake") => "cake",
		_ if item_by_name(name).is_some() => name,
		_ => {
			let other = name.strip_prefix("potted_").map(str::to_string).or_else(|| wall_variant(name))?;
			return ItemStack::of(&other);
		}
	};
	ItemStack::of(item)
}

/// The item of a block on a wall: `oak_wall_sign` gives `oak_sign`, `soul_wall_torch` gives
/// `soul_torch`, `tube_coral_wall_fan` gives `tube_coral_fan`.
fn wall_variant(name: &str) -> Option<String> {
	let (before, after) = name.split_once("_wall_")?;
	Some(format!("{before}_{after}"))
}

/// Select `item` in the inventory like vanilla (see the module documentation). Returns the
/// hotbar slot (0 to 8) to select, or `None` if the inventory does not change.
pub fn pick(inventory: &mut PlayerInventory, item: ItemStack, creative: bool) -> Option<u8> {
	let found = slot::HOTBAR.chain(slot::MAIN).find(|&s| inventory.get(s).is_some_and(|i| i.is_similar(&item)));
	match found {
		Some(found) if slot::HOTBAR.contains(&found) => u8::try_from(found - slot::HOTBAR.start).ok(),
		Some(found) => {
			let target = suitable_hotbar_slot(inventory);
			let window = slot::hotbar(target);
			let picked = inventory.take(found);
			let old = inventory.set(window, picked);
			inventory.set(found, old);
			Some(target)
		}
		None if creative => {
			let target = suitable_hotbar_slot(inventory);
			let window = slot::hotbar(target);
			if inventory.get(window).is_some() {
				// Find the empty slot before the hotbar slot becomes empty.
				let free = slot::HOTBAR.chain(slot::MAIN).find(|&s| inventory.get(s).is_none());
				let old = inventory.take(window);
				if let Some(free) = free {
					inventory.set(free, old);
				}
			}
			inventory.set(window, item.with_count(1));
			Some(target)
		}
		None => None,
	}
}

/// The vanilla `Inventory.getSuitableHotbarSlot`: from the held slot to the right (and around),
/// the first empty hotbar slot, else the first slot with an item that has no enchantments, else
/// the held slot.
pub fn suitable_hotbar_slot(inventory: &PlayerInventory) -> u8 {
	let held = inventory.held_slot();
	let order = || (0..9u8).map(move |i| (held + i) % 9);
	order()
		.find(|&s| inventory.get(slot::hotbar(s)).is_none())
		.or_else(|| order().find(|&s| inventory.get(slot::hotbar(s)).is_none_or(|i| !is_enchanted(i))))
		.unwrap_or(held)
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::{default_state, with_property};

	fn picked(name: &str) -> Option<&'static str> {
		pick_item(default_state(name).unwrap()).map(|s| s.name().trim_start_matches("minecraft:"))
	}

	fn stack(name: &str) -> ItemStack {
		ItemStack::of(name).unwrap()
	}

	#[test]
	fn blocks_give_their_pick_item() {
		assert_eq!(picked("stone"), Some("stone"));
		assert_eq!(picked("grass_block"), Some("grass_block"));
		assert_eq!(picked("oak_door"), Some("oak_door"));
		assert_eq!(picked("wheat"), Some("wheat_seeds"));
		assert_eq!(picked("carrots"), Some("carrot"));
		assert_eq!(picked("redstone_wire"), Some("redstone"));
		assert_eq!(picked("wall_torch"), Some("torch"));
		assert_eq!(picked("soul_wall_torch"), Some("soul_torch"));
		assert_eq!(picked("oak_wall_sign"), Some("oak_sign"));
		assert_eq!(picked("tube_coral_wall_fan"), Some("tube_coral_fan"));
		assert_eq!(picked("potted_dandelion"), Some("dandelion"));
		assert_eq!(picked("flower_pot"), Some("flower_pot"));
		assert_eq!(picked("water_cauldron"), Some("cauldron"));
		assert_eq!(picked("piston_head"), Some("piston"));
		let sticky = with_property(default_state("piston_head").unwrap(), "type", "sticky").unwrap();
		assert_eq!(pick_item(sticky).map(|s| s.name()), Some("minecraft:sticky_piston"));
		for none in ["air", "cave_air", "water", "lava", "fire", "nether_portal", "end_portal", "bubble_column", "moving_piston"] {
			assert_eq!(picked(none), None, "{none}");
		}
	}

	#[test]
	fn an_item_in_the_hotbar_is_selected() {
		let mut inventory = PlayerInventory::new();
		inventory.set(slot::hotbar(5), stack("stone").with_count(10));
		assert_eq!(pick(&mut inventory, stack("stone"), false), Some(5));
		assert_eq!(inventory.get(slot::hotbar(5)).map(ItemStack::count), Some(10));
	}

	#[test]
	fn an_item_in_the_main_inventory_moves_to_the_hotbar() {
		let mut inventory = PlayerInventory::new();
		inventory.set_held_slot(2);
		inventory.set(slot::hotbar(2), stack("dirt"));
		inventory.set(slot::MAIN.start + 4, stack("stone").with_count(7));
		// The held slot has an item, so the first empty slot to the right is used.
		assert_eq!(pick(&mut inventory, stack("stone"), false), Some(3));
		assert_eq!(inventory.get(slot::hotbar(3)).map(|s| (s.name(), s.count())), Some(("minecraft:stone", 7)));
		assert!(inventory.get(slot::MAIN.start + 4).is_none());
		assert_eq!(inventory.get(slot::hotbar(2)).map(ItemStack::name), Some("minecraft:dirt"));
	}

	#[test]
	fn survival_players_do_not_get_new_items() {
		let mut inventory = PlayerInventory::new();
		assert_eq!(pick(&mut inventory, stack("stone"), false), None);
		assert_eq!(inventory.iter().count(), 0);
	}

	#[test]
	fn creative_players_get_the_item_and_keep_the_old_one() {
		let mut inventory = PlayerInventory::new();
		for s in 0..9 {
			inventory.set(slot::hotbar(s), stack("dirt"));
		}
		assert_eq!(pick(&mut inventory, stack("stone"), true), Some(0));
		assert_eq!(inventory.get(slot::hotbar(0)).map(|s| (s.name(), s.count())), Some(("minecraft:stone", 1)));
		// The dirt moved to the first empty slot.
		assert_eq!(inventory.get(slot::MAIN.start).map(ItemStack::name), Some("minecraft:dirt"));
	}
}
