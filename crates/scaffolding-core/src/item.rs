//! Items: `ItemStack` and the item component API.
//!
//! An item stack is an item type (a protocol ID in the `minecraft:item` registry), a count and a
//! component patch: the components that the stack adds to the defaults of its item type, and the
//! default components that it removes. Two stacks stack together only if the item type and the
//! patch are the same.
//!
//! ```ignore
//! let sword = ItemStack::of("diamond_sword")
//!     .unwrap()
//!     .with_name(TextComponent::new("Kit: Warrior").color(TextColor::Gold))
//!     .with_lore([TextComponent::new("Click to select")])
//!     .with_glint(true);
//! ```

use log::debug;
use sandstone::protocol::game::player::inventory::components::{CustomModelDataComponent, StructuredComponent};
use sandstone::protocol::game::player::inventory::slotdata::SlotData;
use sandstone::protocol::game::player::inventory::slots::HashedSlot;
use sandstone::protocol::game::world::block_state_table::{ITEM_EQUIPMENT_SLOTS, ITEM_MAX_STACK_SIZES, ITEMS};

pub use crate::instance::block::{item_by_name as item_id, item_name};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::chat::TextComponent;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The `minecraft:data_component_type` IDs that this module uses by number.
pub mod component_id {
	pub const CUSTOM_DATA: i32 = 0;
	pub const MAX_STACK_SIZE: i32 = 1;
	pub const MAX_DAMAGE: i32 = 2;
	pub const DAMAGE: i32 = 3;
	pub const UNBREAKABLE: i32 = 4;
	pub const CUSTOM_NAME: i32 = 6;
	pub const ITEM_NAME: i32 = 9;
	pub const ITEM_MODEL: i32 = 10;
	pub const LORE: i32 = 11;
	pub const CUSTOM_MODEL_DATA: i32 = 17;
	pub const ENCHANTMENT_GLINT_OVERRIDE: i32 = 21;
}

/// The largest stack that the protocol and vanilla allow (the `max_stack_size` component).
pub const MAX_STACK_LIMIT: i32 = 99;

/// The equipment slot of an item type, from its default `equippable` component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemEquipmentSlot {
	Head,
	Chest,
	Legs,
	Feet,
	Body,
	Saddle,
	OffHand,
}

/// True if `item` is a valid item ID other than air.
pub fn is_item(item: i32) -> bool {
	item > 0 && (item as usize) < ITEMS.len()
}

/// The default stack size of an item type (1, 16 or 64 in vanilla).
pub fn default_max_stack_size(item: i32) -> i32 {
	usize::try_from(item).ok().and_then(|i| ITEM_MAX_STACK_SIZES.get(i)).map_or(64, |s| *s as i32)
}

/// The equipment slot of an item type, from its default `equippable` component.
pub fn equipment_slot(item: i32) -> Option<ItemEquipmentSlot> {
	let i = ITEM_EQUIPMENT_SLOTS.binary_search_by_key(&item, |(id, _)| *id).ok()?;
	match ITEM_EQUIPMENT_SLOTS[i].1 {
		"head" => Some(ItemEquipmentSlot::Head),
		"chest" => Some(ItemEquipmentSlot::Chest),
		"legs" => Some(ItemEquipmentSlot::Legs),
		"feet" => Some(ItemEquipmentSlot::Feet),
		"body" => Some(ItemEquipmentSlot::Body),
		"saddle" => Some(ItemEquipmentSlot::Saddle),
		"offhand" => Some(ItemEquipmentSlot::OffHand),
		_ => None,
	}
}

/// A filter for item stacks, for example the item argument of `/clear`. See
/// `ArgumentType::ItemPredicate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemPredicate {
	/// All items (`*`).
	Any,
	/// All stacks of one item type (a protocol ID), with all components.
	Item(i32),
}

impl ItemPredicate {
	/// True if `stack` matches the predicate.
	pub fn matches(&self, stack: &ItemStack) -> bool {
		match self {
			Self::Any => true,
			Self::Item(item) => stack.item() == *item,
		}
	}
}

/// A stack of items: an item type, a count (at least 1) and a component patch.
///
/// An empty slot is `None` (`Option<ItemStack>`), so an `ItemStack` is never empty.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemStack {
	item: i32,
	count: i32,
	/// The added components, one for each type, sorted by type ID.
	components: Vec<StructuredComponent>,
	/// The IDs of the default components that this stack removes, sorted.
	removed: Vec<i32>,
}

impl ItemStack {
	/// One item of type `item` (a protocol ID). Returns `None` for air and for IDs that are not
	/// items.
	pub fn new(item: i32) -> Option<Self> {
		is_item(item).then_some(Self {
			item,
			count: 1,
			components: Vec::new(),
			removed: Vec::new(),
		})
	}

	/// One item by name (`minecraft:diamond` or `diamond`).
	pub fn of(name: &str) -> Option<Self> {
		item_id(name).and_then(Self::new)
	}

	pub fn item(&self) -> i32 {
		self.item
	}

	/// The item name, for example `minecraft:diamond`.
	pub fn name(&self) -> &'static str {
		item_name(self.item).unwrap_or("minecraft:air")
	}

	pub fn count(&self) -> i32 {
		self.count
	}

	/// Set the count. The count is clamped to 1..=`MAX_STACK_LIMIT`. To remove a stack, set the
	/// slot to `None`.
	pub fn set_count(&mut self, count: i32) {
		self.count = count.clamp(1, MAX_STACK_LIMIT);
	}

	pub fn with_count(mut self, count: i32) -> Self {
		self.set_count(count);
		self
	}

	/// The largest count of this stack: the `max_stack_size` component, or the default of the
	/// item type.
	pub fn max_stack_size(&self) -> i32 {
		match self.component(component_id::MAX_STACK_SIZE) {
			Some(StructuredComponent::MaxStackSize(size)) => size.0.clamp(1, MAX_STACK_LIMIT),
			_ if self.removed.contains(&component_id::MAX_STACK_SIZE) => 1,
			_ => default_max_stack_size(self.item),
		}
	}

	/// True if `other` can go on this stack: the same item type and the same components.
	pub fn is_similar(&self, other: &ItemStack) -> bool {
		self.item == other.item && self.components == other.components && self.removed == other.removed
	}

	/// A copy with another count.
	pub fn copy_with_count(&self, count: i32) -> ItemStack {
		self.clone().with_count(count)
	}

	/// The components that this stack adds to the defaults of the item type, sorted by type ID.
	pub fn components(&self) -> &[StructuredComponent] {
		&self.components
	}

	/// The IDs of the default components that this stack removes.
	pub fn removed_components(&self) -> &[i32] {
		&self.removed
	}

	/// The added component with this type ID.
	pub fn component(&self, type_id: i32) -> Option<&StructuredComponent> {
		self.components.iter().find(|c| c.variant_id() == type_id)
	}

	/// Add a component, or replace the component of the same type. This is the raw API; the
	/// `with_*` methods are easier for the common components.
	pub fn set_component(&mut self, component: StructuredComponent) {
		let id = component.variant_id();
		self.removed.retain(|r| *r != id);
		match self.components.binary_search_by_key(&id, StructuredComponent::variant_id) {
			Ok(i) => self.components[i] = component,
			Err(i) => self.components.insert(i, component),
		}
	}

	pub fn with_component(mut self, component: StructuredComponent) -> Self {
		self.set_component(component);
		self
	}

	/// Remove an added component. The default of the item type is used again.
	pub fn reset_component(&mut self, type_id: i32) {
		self.components.retain(|c| c.variant_id() != type_id);
		self.removed.retain(|r| *r != type_id);
	}

	/// Remove a component, also a default of the item type (for example the default food of an
	/// apple).
	pub fn remove_component(&mut self, type_id: i32) {
		self.components.retain(|c| c.variant_id() != type_id);
		if let Err(i) = self.removed.binary_search(&type_id) {
			self.removed.insert(i, type_id);
		}
	}

	/// The custom name (an anvil name). The client shows it in italics, unless the text sets
	/// `italic` to false.
	pub fn custom_name(&self) -> Option<&TextComponent> {
		match self.component(component_id::CUSTOM_NAME) {
			Some(StructuredComponent::CustomName(name)) => Some(name),
			_ => None,
		}
	}

	/// Set the custom name. To show it with no italics, use `italic(false)` on the
	/// text, or use `with_item_name`.
	pub fn with_name(self, name: impl Into<TextComponent>) -> Self {
		self.with_component(StructuredComponent::CustomName(name.into()))
	}

	/// Set the item name. Unlike the custom name, the client does not show it in italics.
	pub fn with_item_name(self, name: impl Into<TextComponent>) -> Self {
		self.with_component(StructuredComponent::ItemName(name.into()))
	}

	/// The lines under the name.
	pub fn lore(&self) -> &[TextComponent] {
		match self.component(component_id::LORE) {
			Some(StructuredComponent::Lore(lines)) => lines.slice(),
			_ => &[],
		}
	}

	pub fn with_lore<T: Into<TextComponent>>(self, lines: impl IntoIterator<Item = T>) -> Self {
		let lines = lines.into_iter().map(|l| l.into()).collect();
		self.with_component(StructuredComponent::Lore(PrefixedArray::new(lines)))
	}

	/// The enchantment glint: `Some(true)` always shows it, `Some(false)` never shows it, `None`
	/// shows it only for enchanted items.
	pub fn glint(&self) -> Option<bool> {
		match self.component(component_id::ENCHANTMENT_GLINT_OVERRIDE) {
			Some(StructuredComponent::EnchantmentGlintOverride(glint)) => Some(*glint),
			_ => None,
		}
	}

	pub fn with_glint(self, glint: bool) -> Self {
		self.with_component(StructuredComponent::EnchantmentGlintOverride(glint))
	}

	/// Custom model data: values that a resource pack uses to select a model.
	pub fn with_custom_model_data(self, floats: Vec<f32>, flags: Vec<bool>, strings: Vec<String>, colors: Vec<i32>) -> Self {
		self.with_component(StructuredComponent::CustomModelData(CustomModelDataComponent {
			floats: PrefixedArray::new(floats),
			flags: PrefixedArray::new(flags),
			strings: PrefixedArray::new(strings),
			colors: PrefixedArray::new(colors),
		}))
	}

	/// The model of the item (an item model ID, for example `minecraft:diamond` or a model of a
	/// resource pack).
	pub fn with_item_model(self, model: &str) -> Self {
		match model.parse() {
			Ok(id) => self.with_component(StructuredComponent::ItemModel(id)),
			Err(_) => self,
		}
	}

	/// The custom data: NBT that the client does not use. Plugins use it to mark their items.
	pub fn custom_data(&self) -> Option<&NbtCompound> {
		match self.component(component_id::CUSTOM_DATA) {
			Some(StructuredComponent::CustomData(data)) => Some(data),
			_ => None,
		}
	}

	pub fn with_custom_data(self, data: NbtCompound) -> Self {
		self.with_component(StructuredComponent::CustomData(data))
	}

	/// Read one tag of the custom data.
	pub fn custom_tag(&self, name: &str) -> Option<&NbtTag> {
		self.custom_data().and_then(|d| d.get(name))
	}

	/// Set one tag of the custom data and keep the other tags.
	pub fn with_custom_tag(self, name: &str, tag: impl Into<NbtTag>) -> Self {
		let mut data = self.custom_data().cloned().unwrap_or_else(NbtCompound::new_no_name);
		data.add(name, tag);
		self.with_custom_data(data)
	}

	pub fn with_max_stack_size(self, size: i32) -> Self {
		self.with_component(StructuredComponent::MaxStackSize(VarInt(size.clamp(1, MAX_STACK_LIMIT))))
	}

	pub fn with_unbreakable(self) -> Self {
		self.with_component(StructuredComponent::Unbreakable)
	}

	/// The protocol form.
	pub fn to_slot(&self) -> SlotData {
		SlotData {
			item_count: VarInt(self.count),
			item_id: Some(VarInt(self.item)),
			components_to_add: self.components.clone(),
			components_to_remove: self.removed.iter().map(|r| VarInt(*r)).collect(),
		}
	}

	/// The protocol form of a slot that can be empty.
	pub fn slot_data(stack: Option<&ItemStack>) -> SlotData {
		match stack {
			Some(stack) => stack.to_slot(),
			None => SlotData {
				item_count: VarInt(0),
				item_id: None,
				components_to_add: vec![],
				components_to_remove: vec![],
			},
		}
	}

	/// Read the protocol form. An empty slot or an ID that is not an item gives `None`. A count
	/// that is too large is clamped.
	pub fn from_slot(slot: &SlotData) -> Option<Self> {
		if slot.item_count.0 <= 0 {
			return None;
		}
		let mut stack = Self::new(slot.item_id?.0)?.with_count(slot.item_count.0);
		for component in &slot.components_to_add {
			stack.set_component(component.clone());
		}
		for id in &slot.components_to_remove {
			stack.remove_component(id.0);
		}
		Some(stack)
	}

	/// True if a slot that the client sent in a click (the hashed form) has this stack. The
	/// client sends a hash of each component, which the server cannot make, so only the item
	/// type, the count and the component types are compared.
	pub(crate) fn matches_hashed(stack: Option<&ItemStack>, hashed: &HashedSlot) -> bool {
		match (stack, hashed.has_item) {
			(None, false) => true,
			(Some(stack), true) => {
				let types = hashed.components.as_ref().map(|c| c.slice().iter().map(|h| h.component_type.0).collect::<Vec<_>>()).unwrap_or_default();
				let removed = hashed.components_to_remove.as_ref().map(|r| r.slice().iter().map(|v| v.0).collect::<Vec<_>>()).unwrap_or_default();
				hashed.item_id.map(|i| i.0) == Some(stack.item)
					&& hashed.item_count.map(|c| c.0) == Some(stack.count)
					&& types.len() == stack.components.len()
					&& stack.components.iter().all(|c| types.contains(&c.variant_id()))
					&& removed.len() == stack.removed.len()
					&& stack.removed.iter().all(|r| removed.contains(r))
			}
			_ => false,
		}
	}

	/// The vanilla NBT form (`{id: "minecraft:stone", count: 5, components: {...}}`), as in
	/// player data and chunk files.
	///
	/// Only these components are written: `custom_data`, `max_stack_size`, `max_damage`,
	/// `damage`, `unbreakable`, `custom_name`, `item_name`, `item_model`, `lore`,
	/// `custom_model_data`, `enchantment_glint_override` and `map_id`. Other components are not saved yet.
	pub fn to_nbt(&self) -> NbtCompound {
		let mut nbt = NbtCompound::new_no_name();
		nbt.add("id", self.name());
		nbt.add("count", self.count);
		let mut components = NbtCompound::new_no_name();
		for component in &self.components {
			let (name, tag) = match component {
				StructuredComponent::CustomData(data) => {
					let mut data = data.clone();
					data.root_name = None;
					("minecraft:custom_data", NbtTag::Compound(data))
				}
				StructuredComponent::MaxStackSize(v) => ("minecraft:max_stack_size", NbtTag::Int(v.0)),
				StructuredComponent::MaxDamage(v) => ("minecraft:max_damage", NbtTag::Int(v.0)),
				StructuredComponent::Damage(v) => ("minecraft:damage", NbtTag::Int(v.0)),
				StructuredComponent::Unbreakable => ("minecraft:unbreakable", NbtTag::Compound(NbtCompound::new_no_name())),
				StructuredComponent::CustomName(text) => ("minecraft:custom_name", NbtTag::from(text.clone())),
				StructuredComponent::ItemName(text) => ("minecraft:item_name", NbtTag::from(text.clone())),
				StructuredComponent::ItemModel(id) => ("minecraft:item_model", NbtTag::String(id.to_string())),
				StructuredComponent::Lore(lines) => ("minecraft:lore", NbtTag::from(lines.slice().iter().cloned().map(NbtTag::from).collect::<Vec<_>>())),
				StructuredComponent::CustomModelData(data) => {
					let mut c = NbtCompound::new_no_name();
					c.add("floats", data.floats.slice().to_vec());
					c.add("flags", data.flags.slice().iter().map(|b| *b as i8).collect::<Vec<i8>>());
					c.add("strings", data.strings.slice().to_vec());
					c.add("colors", data.colors.slice().to_vec());
					("minecraft:custom_model_data", NbtTag::Compound(c))
				}
				StructuredComponent::EnchantmentGlintOverride(glint) => ("minecraft:enchantment_glint_override", NbtTag::Byte(*glint as i8)),
				StructuredComponent::MapId(id) => ("minecraft:map_id", NbtTag::Int(id.0)),
				other => {
					debug!("The component {} of a {} is not saved", other.variant_id(), self.name());
					continue;
				}
			};
			components.add(name, tag);
		}
		for removed in &self.removed {
			if let Some(name) = removed_name(*removed) {
				components.add(format!("!{name}"), NbtCompound::new_no_name());
			}
		}
		if !components.is_empty() {
			nbt.add("components", components);
		}
		nbt
	}

	/// Read the vanilla NBT form. Unknown components are ignored. Returns `None` for an unknown
	/// item or a count below 1.
	pub fn from_nbt(nbt: &NbtCompound) -> Option<Self> {
		let id = nbt.get_string("id")?;
		let count = match nbt.get("count") {
			Some(NbtTag::Int(c)) => *c,
			Some(NbtTag::Byte(c)) => *c as i32,
			None => 1,
			_ => return None,
		};
		if count < 1 {
			return None;
		}
		let mut stack = Self::of(&id)?.with_count(count);
		let Some(NbtTag::Compound(components)) = nbt.get("components") else { return Some(stack) };
		for (name, tag) in components.iter() {
			if let Some(name) = name.strip_prefix('!') {
				if let Some(id) = removed_id(name) {
					stack.remove_component(id);
				}
				continue;
			}
			let component = match (name.as_str(), tag) {
				("minecraft:custom_data", NbtTag::Compound(c)) => StructuredComponent::CustomData(c.clone()),
				("minecraft:max_stack_size", NbtTag::Int(v)) => StructuredComponent::MaxStackSize(VarInt(*v)),
				("minecraft:max_damage", NbtTag::Int(v)) => StructuredComponent::MaxDamage(VarInt(*v)),
				("minecraft:map_id", NbtTag::Int(v)) => StructuredComponent::MapId(VarInt(*v)),
				("minecraft:damage", NbtTag::Int(v)) => StructuredComponent::Damage(VarInt(*v)),
				("minecraft:unbreakable", _) => StructuredComponent::Unbreakable,
				("minecraft:custom_name", tag) => match TextComponent::try_from(tag.clone()) {
					Ok(text) => StructuredComponent::CustomName(text),
					Err(_) => continue,
				},
				("minecraft:item_name", tag) => match TextComponent::try_from(tag.clone()) {
					Ok(text) => StructuredComponent::ItemName(text),
					Err(_) => continue,
				},
				("minecraft:item_model", NbtTag::String(id)) => match id.parse() {
					Ok(id) => StructuredComponent::ItemModel(id),
					Err(_) => continue,
				},
				("minecraft:lore", NbtTag::List(list)) => StructuredComponent::Lore(PrefixedArray::new(
					list.list.iter().filter_map(|t| TextComponent::try_from(t.clone().unwrap_list_item()).ok()).collect(),
				)),
				("minecraft:custom_model_data", NbtTag::Compound(c)) => StructuredComponent::CustomModelData(CustomModelDataComponent {
					floats: PrefixedArray::new(c.get("floats").cloned().and_then(|t| Vec::<f32>::try_from(t).ok()).unwrap_or_default()),
					flags: PrefixedArray::new(
						c.get("flags")
							.cloned()
							.and_then(|t| Vec::<i8>::try_from(t).ok())
							.unwrap_or_default()
							.into_iter()
							.map(|b| b != 0)
							.collect(),
					),
					strings: PrefixedArray::new(c.get("strings").cloned().and_then(|t| Vec::<String>::try_from(t).ok()).unwrap_or_default()),
					colors: PrefixedArray::new(c.get("colors").cloned().and_then(|t| Vec::<i32>::try_from(t).ok()).unwrap_or_default()),
				}),
				("minecraft:enchantment_glint_override", NbtTag::Byte(b)) => StructuredComponent::EnchantmentGlintOverride(*b != 0),
				_ => {
					debug!("The component {name} of a {id} is not loaded");
					continue;
				}
			};
			stack.set_component(component);
		}
		Some(stack)
	}
}

/// The names of the components that `to_nbt` can write as removed (`!name`).
const REMOVABLE: &[(i32, &str)] = &[
	(component_id::CUSTOM_DATA, "minecraft:custom_data"),
	(component_id::MAX_STACK_SIZE, "minecraft:max_stack_size"),
	(component_id::MAX_DAMAGE, "minecraft:max_damage"),
	(component_id::DAMAGE, "minecraft:damage"),
	(component_id::UNBREAKABLE, "minecraft:unbreakable"),
	(component_id::CUSTOM_NAME, "minecraft:custom_name"),
	(component_id::ITEM_NAME, "minecraft:item_name"),
	(component_id::ITEM_MODEL, "minecraft:item_model"),
	(component_id::LORE, "minecraft:lore"),
	(component_id::CUSTOM_MODEL_DATA, "minecraft:custom_model_data"),
	(component_id::ENCHANTMENT_GLINT_OVERRIDE, "minecraft:enchantment_glint_override"),
];

fn removed_name(id: i32) -> Option<&'static str> {
	REMOVABLE.iter().find(|(i, _)| *i == id).map(|(_, n)| *n)
}

fn removed_id(name: &str) -> Option<i32> {
	REMOVABLE.iter().find(|(_, n)| *n == name).map(|(i, _)| *i)
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::player::inventory::slots::ComponentHashed;

	#[test]
	fn lookup_by_name_and_stack_sizes() {
		let stone = ItemStack::of("stone").unwrap();
		assert_eq!(stone.name(), "minecraft:stone");
		assert_eq!(stone.max_stack_size(), 64);
		assert_eq!(ItemStack::of("minecraft:diamond_sword").unwrap().max_stack_size(), 1);
		assert_eq!(ItemStack::of("ender_pearl").unwrap().max_stack_size(), 16);
		assert!(ItemStack::of("air").is_none());
		assert!(ItemStack::of("nothing").is_none());
		assert_eq!(equipment_slot(item_id("diamond_helmet").unwrap()), Some(ItemEquipmentSlot::Head));
		assert_eq!(equipment_slot(item_id("elytra").unwrap()), Some(ItemEquipmentSlot::Chest));
		assert_eq!(equipment_slot(item_id("stone").unwrap()), None);
	}

	#[test]
	fn components_are_sorted_and_replaced() {
		let stack = ItemStack::of("stone").unwrap().with_glint(true).with_name("a").with_name("b").with_max_stack_size(8);
		let ids: Vec<i32> = stack.components().iter().map(|c| c.variant_id()).collect();
		assert_eq!(ids, vec![component_id::MAX_STACK_SIZE, component_id::CUSTOM_NAME, component_id::ENCHANTMENT_GLINT_OVERRIDE]);
		assert_eq!(stack.custom_name().unwrap(), &TextComponent::new("b"));
		assert_eq!(stack.max_stack_size(), 8);
		assert_eq!(stack.glint(), Some(true));
		// The order of the calls does not change the stack, so similar items stack.
		let other = ItemStack::of("stone").unwrap().with_max_stack_size(8).with_name("b").with_glint(true);
		assert!(stack.is_similar(&other));
		assert!(!stack.is_similar(&ItemStack::of("stone").unwrap()));
	}

	#[test]
	fn slot_round_trip() {
		let stack = ItemStack::of("diamond").unwrap().with_count(5).with_lore(["x"]).with_custom_tag("kit", "warrior");
		assert_eq!(ItemStack::from_slot(&stack.to_slot()), Some(stack.clone()));
		assert_eq!(stack.custom_tag("kit"), Some(&NbtTag::String("warrior".into())));
		assert_eq!(ItemStack::slot_data(None).item_count.0, 0);
		assert!(ItemStack::from_slot(&ItemStack::slot_data(None)).is_none());
	}

	#[test]
	fn hashed_match_uses_type_count_and_component_types() {
		let stack = ItemStack::of("diamond").unwrap().with_count(3).with_name("x");
		let mut hashed = HashedSlot {
			has_item: true,
			item_id: Some(VarInt(stack.item())),
			item_count: Some(VarInt(3)),
			components: Some(PrefixedArray::new(vec![ComponentHashed {
				component_type: VarInt(component_id::CUSTOM_NAME),
				data_hash: 1,
			}])),
			components_to_remove: Some(PrefixedArray::new(vec![])),
		};
		assert!(ItemStack::matches_hashed(Some(&stack), &hashed));
		hashed.item_count = Some(VarInt(2));
		assert!(!ItemStack::matches_hashed(Some(&stack), &hashed));
		assert!(!ItemStack::matches_hashed(None, &hashed));
		let empty = HashedSlot {
			has_item: false,
			item_id: None,
			item_count: None,
			components: None,
			components_to_remove: None,
		};
		assert!(ItemStack::matches_hashed(None, &empty));
	}

	#[test]
	fn nbt_round_trip() {
		let mut stack = ItemStack::of("apple")
			.unwrap()
			.with_count(7)
			.with_name(TextComponent::new("Gold").bold(true))
			.with_lore(["one", "two"])
			.with_glint(false)
			.with_custom_tag("shop", 3)
			.with_custom_model_data(vec![1.5], vec![true], vec!["s".into()], vec![7]);
		stack.remove_component(component_id::ITEM_MODEL);
		let nbt = stack.to_nbt();
		assert_eq!(nbt.get_string("id").as_deref(), Some("minecraft:apple"));
		assert_eq!(ItemStack::from_nbt(&nbt), Some(stack));
		assert_eq!(ItemStack::from_nbt(&ItemStack::of("stone").unwrap().to_nbt()), ItemStack::of("stone"));
	}
}
