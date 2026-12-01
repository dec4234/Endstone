//! Inventories: the player inventory, menus (custom inventory windows) and the click logic.
//!
//! The server owns the state of each inventory. The client predicts the result of each click
//! and the server does the same click on its own state (the vanilla rules, in `click`). The
//! server then compares its result with the prediction of the client and sends the slots that
//! are different (see `sync`). A cancelled click sends all slots again, so the client never
//! keeps an item that the server does not have.
//!
//! The slot numbers of the player inventory are the numbers of the player inventory window
//! (window 0), see `slot`. They are not the numbers of the vanilla `Inventory` NBT tag.

pub mod click;
mod menu;
pub(crate) mod sync;

pub use click::{ClickType, DragKind};
pub use menu::{Menu, MenuClick, MenuKind};

use crate::entity::EquipmentSlot;
use crate::item::{ItemStack, MAX_STACK_LIMIT};
use std::ops::Range;

/// The slots of the player inventory window (window 0).
pub mod slot {
	use std::ops::Range;

	/// The result of the 2x2 crafting grid. The core has no recipes, so it is always empty.
	pub const CRAFT_RESULT: usize = 0;
	/// The 2x2 crafting grid. The items go back into the inventory when the player closes the
	/// inventory.
	pub const CRAFT_GRID: Range<usize> = 1..5;
	pub const HEAD: usize = 5;
	pub const CHEST: usize = 6;
	pub const LEGS: usize = 7;
	pub const FEET: usize = 8;
	/// The 27 slots above the hotbar.
	pub const MAIN: Range<usize> = 9..36;
	pub const HOTBAR: Range<usize> = 36..45;
	pub const OFF_HAND: usize = 45;
	/// The number of slots in the player inventory window.
	pub const COUNT: usize = 46;

	/// The window slot of a hotbar slot (0 to 8).
	pub const fn hotbar(index: u8) -> usize {
		HOTBAR.start + index as usize
	}
}

/// The items of a player: the 46 slots of the player inventory window, the item on the mouse
/// cursor and the selected hotbar slot.
///
/// A change to the slots or the cursor goes to the client at the end of the tick.
#[derive(Debug, Clone)]
pub struct PlayerInventory {
	slots: Vec<Option<ItemStack>>,
	cursor: Option<ItemStack>,
	held_slot: u8,
	/// True if a slot, the cursor or the held slot changed since the last sync.
	pub(crate) changed: bool,
	/// True if the items that other players see (hands and armor) may have changed.
	pub(crate) equipment_changed: bool,
}

impl Default for PlayerInventory {
	fn default() -> Self {
		Self {
			slots: vec![None; slot::COUNT],
			cursor: None,
			held_slot: 0,
			changed: false,
			equipment_changed: false,
		}
	}
}

impl PlayerInventory {
	pub fn new() -> Self {
		Self::default()
	}

	fn mark(&mut self) {
		self.changed = true;
		self.equipment_changed = true;
	}

	/// The item in a slot. A slot that is out of range is empty.
	pub fn get(&self, slot: usize) -> Option<&ItemStack> {
		self.slots.get(slot).and_then(Option::as_ref)
	}

	/// Change the item in a slot in place.
	pub fn get_mut(&mut self, slot: usize) -> Option<&mut ItemStack> {
		self.mark();
		self.slots.get_mut(slot).and_then(Option::as_mut)
	}

	/// Put an item in a slot and return the old item. A slot that is out of range does nothing.
	pub fn set(&mut self, slot: usize, item: impl Into<Option<ItemStack>>) -> Option<ItemStack> {
		if slot >= self.slots.len() {
			return None;
		}
		self.mark();
		std::mem::replace(&mut self.slots[slot], item.into())
	}

	/// Remove the item from a slot.
	pub fn take(&mut self, slot: usize) -> Option<ItemStack> {
		self.set(slot, None)
	}

	/// The item on the mouse cursor while a window is open.
	pub fn cursor(&self) -> Option<&ItemStack> {
		self.cursor.as_ref()
	}

	pub fn set_cursor(&mut self, item: impl Into<Option<ItemStack>>) -> Option<ItemStack> {
		self.mark();
		std::mem::replace(&mut self.cursor, item.into())
	}

	/// The selected hotbar slot (0 to 8).
	pub fn held_slot(&self) -> u8 {
		self.held_slot
	}

	/// Select a hotbar slot (0 to 8). Other values do nothing. This does not tell the client;
	/// use `Player::set_held_slot` for that.
	pub fn set_held_slot(&mut self, slot: u8) {
		if slot < 9 && slot != self.held_slot {
			self.held_slot = slot;
			self.mark();
		}
	}

	/// The item in the selected hotbar slot.
	pub fn main_hand(&self) -> Option<&ItemStack> {
		self.get(slot::hotbar(self.held_slot))
	}

	pub fn off_hand(&self) -> Option<&ItemStack> {
		self.get(slot::OFF_HAND)
	}

	/// The window slot of an equipment slot. Body and saddle are not in the player inventory.
	pub fn equipment_slot(slot: EquipmentSlot, held_slot: u8) -> Option<usize> {
		match slot {
			EquipmentSlot::MainHand => Some(self::slot::hotbar(held_slot)),
			EquipmentSlot::OffHand => Some(self::slot::OFF_HAND),
			EquipmentSlot::Head => Some(self::slot::HEAD),
			EquipmentSlot::Chest => Some(self::slot::CHEST),
			EquipmentSlot::Legs => Some(self::slot::LEGS),
			EquipmentSlot::Feet => Some(self::slot::FEET),
			EquipmentSlot::Body | EquipmentSlot::Saddle => None,
		}
	}

	/// The item in an equipment slot (the hands and the armor).
	pub fn equipment(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
		Self::equipment_slot(slot, self.held_slot).and_then(|s| self.get(s))
	}

	/// All items with their slots.
	pub fn iter(&self) -> impl Iterator<Item = (usize, &ItemStack)> {
		self.slots.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, s)))
	}

	/// Remove all items, also the item on the cursor.
	pub fn clear(&mut self) {
		self.slots.iter_mut().for_each(|s| *s = None);
		self.cursor = None;
		self.mark();
	}

	/// The slots that `add_item` fills, in the vanilla order: the hotbar, then the main slots.
	fn storage_order() -> impl Iterator<Item = usize> {
		slot::HOTBAR.chain(slot::MAIN)
	}

	/// Add items like vanilla: first onto similar stacks (the held slot, the off hand, the hotbar,
	/// then the main slots), then into the first empty hotbar or main slot. Returns the items
	/// that did not fit.
	pub fn add_item(&mut self, mut stack: ItemStack) -> Option<ItemStack> {
		let held = slot::hotbar(self.held_slot);
		let max = stack.max_stack_size();
		let order: Vec<usize> = [held, slot::OFF_HAND].into_iter().chain(Self::storage_order()).collect();
		for i in order {
			let Some(existing) = self.slots[i].as_mut() else { continue };
			if existing.is_similar(&stack) && existing.count() < max {
				let n = (max - existing.count()).min(stack.count());
				existing.set_count(existing.count() + n);
				self.mark();
				stack = shrink(stack, n)?;
			}
		}
		for i in Self::storage_order() {
			if self.slots[i].is_none() {
				let n = stack.count().min(max);
				self.slots[i] = Some(stack.copy_with_count(n));
				self.mark();
				stack = shrink(stack, n)?;
			}
		}
		Some(stack)
	}

	/// The number of items of `stack` that `add_item` can put into the inventory now (at most
	/// the count of `stack`).
	pub fn room_for(&self, stack: &ItemStack) -> i32 {
		let max = stack.max_stack_size();
		let room_in = |i: usize, empty: i32| match &self.slots[i] {
			None => empty,
			Some(existing) if existing.is_similar(stack) => (max - existing.count()).max(0),
			Some(_) => 0,
		};
		let room = room_in(slot::OFF_HAND, 0) + Self::storage_order().map(|i| room_in(i, max)).sum::<i32>();
		room.min(stack.count())
	}

	/// The number of items that match `filter`.
	pub fn count_items(&self, filter: impl Fn(&ItemStack) -> bool) -> i32 {
		self.iter().filter(|(_, s)| filter(s)).map(|(_, s)| s.count()).sum()
	}

	/// Remove up to `count` items that match `filter`. Returns the number removed.
	pub fn remove_items(&mut self, filter: impl Fn(&ItemStack) -> bool, count: i32) -> i32 {
		let mut left = count;
		for slot in self.slots.iter_mut() {
			if left <= 0 {
				break;
			}
			let Some(stack) = slot.take() else { continue };
			if !filter(&stack) {
				*slot = Some(stack);
				continue;
			}
			let n = stack.count().min(left);
			left -= n;
			*slot = shrink(stack, n);
		}
		if left != count {
			self.mark();
		}
		count - left
	}

	pub(crate) fn slots(&self) -> &[Option<ItemStack>] {
		&self.slots
	}

	pub(crate) fn cursor_mut(&mut self) -> &mut Option<ItemStack> {
		self.mark();
		&mut self.cursor
	}

	/// Move the items of a range back into the storage slots, as vanilla does with the crafting
	/// grid when the inventory closes. Returns the items that did not fit.
	pub(crate) fn return_items(&mut self, range: Range<usize>) -> Vec<ItemStack> {
		let items: Vec<ItemStack> = range.filter_map(|i| self.take(i)).collect();
		items.into_iter().filter_map(|s| self.add_item(s)).collect()
	}
}

/// Remove `n` items from a stack. `None` if none are left.
pub(crate) fn shrink(stack: ItemStack, n: i32) -> Option<ItemStack> {
	let left = stack.count() - n;
	(left > 0).then(|| stack.with_count(left))
}

/// A stack with `n` more items, clamped to the protocol limit.
pub(crate) fn grow(stack: &mut ItemStack, n: i32) {
	stack.set_count((stack.count() + n).min(MAX_STACK_LIMIT));
}

#[cfg(test)]
mod tests {
	use super::*;

	fn stone(n: i32) -> ItemStack {
		ItemStack::of("stone").unwrap().with_count(n)
	}

	#[test]
	fn add_item_fills_similar_stacks_then_empty_slots() {
		let mut inv = PlayerInventory::new();
		inv.set(slot::MAIN.start, stone(60));
		assert_eq!(inv.add_item(stone(10)), None);
		assert_eq!(inv.get(slot::MAIN.start).unwrap().count(), 64);
		// The rest goes into the first hotbar slot, not into the main slots.
		assert_eq!(inv.get(slot::hotbar(0)).unwrap().count(), 6);

		let sword = ItemStack::of("diamond_sword").unwrap().with_count(2);
		assert_eq!(inv.add_item(sword), None);
		assert_eq!(inv.get(slot::hotbar(1)).unwrap().count(), 1, "a sword does not stack");
		assert_eq!(inv.get(slot::hotbar(2)).unwrap().count(), 1);
	}

	#[test]
	fn add_item_returns_what_does_not_fit() {
		let mut inv = PlayerInventory::new();
		for i in slot::HOTBAR.chain(slot::MAIN) {
			inv.set(i, ItemStack::of("dirt").unwrap());
		}
		assert_eq!(inv.add_item(stone(5)), Some(stone(5)));
	}

	#[test]
	fn count_and_remove_items() {
		let mut inv = PlayerInventory::new();
		inv.set(slot::hotbar(0), stone(10));
		inv.set(slot::MAIN.start, stone(10));
		assert_eq!(inv.count_items(|s| s.name() == "minecraft:stone"), 20);
		assert_eq!(inv.remove_items(|s| s.name() == "minecraft:stone", 15), 15);
		assert_eq!(inv.count_items(|_| true), 5);
	}
}
