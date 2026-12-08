//! The vanilla enchantments that this crate uses, by their ID in the `minecraft:enchantment`
//! registry that Scaffolding sends (the vanilla names in alphabetical order).

use scaffolding_core::ItemStack;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::StructuredComponent;

/// The `minecraft:data_component_type` ID of the `enchantments` component.
const ENCHANTMENTS_COMPONENT: i32 = 13;

pub const BLAST_PROTECTION: i32 = 3;
pub const FEATHER_FALLING: i32 = 9;
pub const FIRE_PROTECTION: i32 = 11;
pub const FROST_WALKER: i32 = 14;
pub const INFINITY: i32 = 16;
pub const MULTISHOT: i32 = 24;
pub const POWER: i32 = 26;
pub const PROJECTILE_PROTECTION: i32 = 27;
pub const PROTECTION: i32 = 28;
pub const QUICK_CHARGE: i32 = 30;
pub const RESPIRATION: i32 = 31;
pub const SWEEPING_EDGE: i32 = 37;

/// True if the item has one or more enchantments.
pub fn is_enchanted(item: &ItemStack) -> bool {
	matches!(item.component(ENCHANTMENTS_COMPONENT), Some(StructuredComponent::Enchantments(list)) if !list.entries.slice().is_empty())
}

/// The level of an enchantment on an item (0 if the item does not have it).
pub fn level(item: &ItemStack, enchantment: i32) -> i32 {
	match item.component(ENCHANTMENTS_COMPONENT) {
		Some(StructuredComponent::Enchantments(list)) => list.entries.slice().iter().find(|e| e.type_id.0 == enchantment).map_or(0, |e| e.level.0.clamp(0, 255)),
		_ => 0,
	}
}
