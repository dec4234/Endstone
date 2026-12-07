//! The vanilla click rules (`AbstractContainerMenu.doClick`): the server does each click on its
//! own state, then compares the result with the prediction of the client.

use crate::inventory::{PlayerInventory, grow, shrink, slot};
use crate::item::{ItemEquipmentSlot, ItemStack, MAX_STACK_LIMIT, equipment_slot};
use sandstone::protocol::game::player::inventory::slots::InventoryOperationMode;
use std::ops::Range;

/// The button of a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
	/// Split the cursor stack evenly.
	Left,
	/// Put one item in each slot.
	Right,
	/// Creative mode only: put a full stack in each slot.
	Middle,
}

/// A click in an inventory window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickType {
	/// Take or put the whole stack, or swap it with the cursor.
	Left,
	/// Take half of the stack, or put one item.
	Right,
	/// A left click outside the window: drop the cursor stack.
	LeftOutside,
	/// A right click outside the window: drop one item of the cursor stack.
	RightOutside,
	/// Move the stack to the other part of the window.
	ShiftLeft,
	ShiftRight,
	/// A number key: swap the slot with a hotbar slot (0 to 8).
	HotbarSwap(u8),
	/// The swap-hands key: swap the slot with the off hand.
	OffHandSwap,
	/// Creative mode only: put a full copy of the stack on the cursor.
	Middle,
	/// The drop key: drop one item of the slot.
	Drop,
	/// The drop key with Ctrl: drop the whole stack.
	DropAll,
	/// The end of a drag of the cursor stack over `slots`.
	Drag(DragKind, Vec<usize>),
	/// A double click: collect the similar items onto the cursor.
	DoubleClick,
}

/// One step of the Click Container packet. A drag is many packets: the start, one packet for
/// each slot and the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClickStep {
	Click(ClickType, Option<usize>),
	DragStart(DragKind),
	DragAdd(DragKind, usize),
	DragEnd(DragKind),
}

impl ClickStep {
	/// Read the mode, the button and the slot of a click. `None` for a combination that the
	/// vanilla client does not send.
	pub(crate) fn parse(mode: InventoryOperationMode, button: i8, slot: i16, window_size: usize) -> Option<Self> {
		let in_window = usize::try_from(slot).ok().filter(|s| *s < window_size);
		let drag_kind = |b: i8| match b {
			0..=2 => Some(DragKind::Left),
			4..=6 => Some(DragKind::Right),
			8..=10 => Some(DragKind::Middle),
			_ => None,
		};
		use InventoryOperationMode as M;
		Some(match (mode, button) {
			(M::Pickup, 0 | 1) if slot == -999 => ClickStep::Click(
				if button == 0 {
					ClickType::LeftOutside
				} else {
					ClickType::RightOutside
				},
				None,
			),
			(M::Pickup, 0) => ClickStep::Click(ClickType::Left, Some(in_window?)),
			(M::Pickup, 1) => ClickStep::Click(ClickType::Right, Some(in_window?)),
			(M::ShiftClick, 0) => ClickStep::Click(ClickType::ShiftLeft, Some(in_window?)),
			(M::ShiftClick, 1) => ClickStep::Click(ClickType::ShiftRight, Some(in_window?)),
			(M::NumberKeySwap, 0..=8) => ClickStep::Click(ClickType::HotbarSwap(button as u8), Some(in_window?)),
			(M::NumberKeySwap, 40) => ClickStep::Click(ClickType::OffHandSwap, Some(in_window?)),
			(M::MiddleClick, 2) => ClickStep::Click(ClickType::Middle, Some(in_window?)),
			// The client sends a drop click outside the window when the cursor is empty. It does
			// nothing.
			(M::Drop, 0 | 1) if slot == -999 => return None,
			(M::Drop, 0) => ClickStep::Click(ClickType::Drop, Some(in_window?)),
			(M::Drop, 1) => ClickStep::Click(ClickType::DropAll, Some(in_window?)),
			(M::Drag, 0 | 4 | 8) if slot == -999 => ClickStep::DragStart(drag_kind(button)?),
			(M::Drag, 1 | 5 | 9) => ClickStep::DragAdd(drag_kind(button)?, in_window?),
			(M::Drag, 2 | 6 | 10) if slot == -999 => ClickStep::DragEnd(drag_kind(button)?),
			(M::PickupAll, 0) => ClickStep::Click(ClickType::DoubleClick, Some(in_window?)),
			_ => return None,
		})
	}
}

/// The drag that a player started and did not end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DragState {
	pub kind: DragKind,
	pub slots: Vec<usize>,
}

/// The slots of an open window: the window slot numbers, and what each slot accepts.
pub(crate) trait Window {
	fn size(&self) -> usize;
	fn get(&self, i: usize) -> Option<&ItemStack>;
	fn set(&mut self, i: usize, item: Option<ItemStack>);
	fn may_place(&self, i: usize, item: &ItemStack) -> bool;
	/// The slot limit (not the stack limit).
	fn slot_max(&self, _i: usize) -> i32 {
		MAX_STACK_LIMIT
	}
	/// A result slot: the player can take from it but not put into it, and double clicks and
	/// drags skip it.
	fn is_result(&self, _i: usize) -> bool {
		false
	}
	/// The vanilla shift-click: move the stack in slot `i` to the other part of the window.
	fn quick_move(&mut self, i: usize);
	fn inventory(&mut self) -> &mut PlayerInventory;
	fn inventory_ref(&self) -> &PlayerInventory;
}

/// The largest count of `item` in slot `i`.
fn limit(w: &dyn Window, i: usize, item: &ItemStack) -> i32 {
	item.max_stack_size().min(w.slot_max(i))
}

/// Move a stack into the slots of `range` like vanilla `moveItemStackTo`: first onto similar
/// stacks, then into one empty slot. Returns the items that did not move.
fn move_to(w: &mut dyn Window, mut stack: ItemStack, range: Range<usize>, reverse: bool) -> Option<ItemStack> {
	let order: Vec<usize> = if reverse {
		range.rev().collect()
	} else {
		range.collect()
	};
	if stack.max_stack_size() > 1 {
		for &i in &order {
			let Some(existing) = w.get(i) else { continue };
			if !existing.is_similar(&stack) {
				continue;
			}
			let room = limit(w, i, existing) - existing.count();
			if room <= 0 {
				continue;
			}
			let n = room.min(stack.count());
			let mut existing = existing.clone();
			grow(&mut existing, n);
			w.set(i, Some(existing));
			stack = shrink(stack, n)?;
		}
	}
	for &i in &order {
		if w.get(i).is_none() && w.may_place(i, &stack) {
			let n = stack.count().min(limit(w, i, &stack));
			w.set(i, Some(stack.copy_with_count(n)));
			return shrink(stack, n);
		}
	}
	Some(stack)
}

/// The player inventory window (window 0).
pub(crate) struct PlayerWindow<'a>(pub &'a mut PlayerInventory);

impl Window for PlayerWindow<'_> {
	fn size(&self) -> usize {
		slot::COUNT
	}

	fn get(&self, i: usize) -> Option<&ItemStack> {
		self.0.get(i)
	}

	fn set(&mut self, i: usize, item: Option<ItemStack>) {
		self.0.set(i, item);
	}

	fn may_place(&self, i: usize, item: &ItemStack) -> bool {
		let armor = match i {
			slot::CRAFT_RESULT => return false,
			slot::HEAD => ItemEquipmentSlot::Head,
			slot::CHEST => ItemEquipmentSlot::Chest,
			slot::LEGS => ItemEquipmentSlot::Legs,
			slot::FEET => ItemEquipmentSlot::Feet,
			_ => return true,
		};
		equipment_slot(item.item()) == Some(armor)
	}

	fn slot_max(&self, i: usize) -> i32 {
		match i {
			slot::HEAD..=slot::FEET => 1,
			_ => MAX_STACK_LIMIT,
		}
	}

	fn is_result(&self, i: usize) -> bool {
		i == slot::CRAFT_RESULT
	}

	fn quick_move(&mut self, i: usize) {
		let Some(stack) = self.0.take(i) else { return };
		let armor = match equipment_slot(stack.item()) {
			Some(ItemEquipmentSlot::Head) => Some(slot::HEAD),
			Some(ItemEquipmentSlot::Chest) => Some(slot::CHEST),
			Some(ItemEquipmentSlot::Legs) => Some(slot::LEGS),
			Some(ItemEquipmentSlot::Feet) => Some(slot::FEET),
			_ => None,
		};
		let rest = if i == slot::CRAFT_RESULT {
			move_to(self, stack, 9..45, true)
		} else if i < slot::MAIN.start {
			move_to(self, stack, 9..45, false)
		} else if let Some(armor) = armor.filter(|a| self.0.get(*a).is_none()) {
			move_to(self, stack, armor..armor + 1, false)
		} else if equipment_slot(stack.item()) == Some(ItemEquipmentSlot::OffHand) && self.0.get(slot::OFF_HAND).is_none() {
			move_to(self, stack, slot::OFF_HAND..slot::OFF_HAND + 1, false)
		} else if slot::MAIN.contains(&i) {
			move_to(self, stack, slot::HOTBAR, false)
		} else if slot::HOTBAR.contains(&i) {
			move_to(self, stack, slot::MAIN, false)
		} else {
			move_to(self, stack, 9..45, false)
		};
		self.0.set(i, rest);
	}

	fn inventory(&mut self) -> &mut PlayerInventory {
		self.0
	}

	fn inventory_ref(&self) -> &PlayerInventory {
		self.0
	}
}

/// A menu with the main and hotbar slots of the player under it.
pub(crate) struct MenuWindow<'a> {
	pub menu: &'a mut Vec<Option<ItemStack>>,
	pub inventory: &'a mut PlayerInventory,
}

impl MenuWindow<'_> {
	/// The player inventory slot of a window slot below the menu.
	fn player_slot(&self, i: usize) -> usize {
		i - self.menu.len() + slot::MAIN.start
	}
}

/// The window slot of a player inventory slot while a menu of `menu_size` slots is open.
/// `None` for the slots that the window does not show (armor, off hand, crafting).
pub(crate) fn menu_window_slot(menu_size: usize, player_slot: usize) -> Option<usize> {
	(slot::MAIN.start..slot::HOTBAR.end).contains(&player_slot).then(|| player_slot - slot::MAIN.start + menu_size)
}

impl Window for MenuWindow<'_> {
	fn size(&self) -> usize {
		self.menu.len() + 36
	}

	fn get(&self, i: usize) -> Option<&ItemStack> {
		if i < self.menu.len() {
			self.menu[i].as_ref()
		} else {
			self.inventory.get(self.player_slot(i))
		}
	}

	fn set(&mut self, i: usize, item: Option<ItemStack>) {
		if i < self.menu.len() {
			self.menu[i] = item;
		} else {
			let s = self.player_slot(i);
			self.inventory.set(s, item);
		}
	}

	fn may_place(&self, _i: usize, _item: &ItemStack) -> bool {
		true
	}

	fn quick_move(&mut self, i: usize) {
		let Some(stack) = self.get(i).cloned() else { return };
		self.set(i, None);
		let n = self.menu.len();
		let rest = if i < n {
			move_to(self, stack, n..n + 36, true)
		} else {
			move_to(self, stack, 0..n, false)
		};
		self.set(i, rest);
	}

	fn inventory(&mut self) -> &mut PlayerInventory {
		self.inventory
	}

	fn inventory_ref(&self) -> &PlayerInventory {
		self.inventory
	}
}

/// Do a click on the server state. Returns the items that the click drops.
pub(crate) fn apply(w: &mut dyn Window, click: &ClickType, slot: Option<usize>, creative: bool) -> Vec<ItemStack> {
	let mut dropped = Vec::new();
	match (click, slot) {
		(ClickType::LeftOutside, _) => dropped.extend(w.inventory().cursor_mut().take()),
		(ClickType::RightOutside, _) => {
			if let Some(cursor) = w.inventory().cursor_mut().take() {
				dropped.push(cursor.copy_with_count(1));
				*w.inventory().cursor_mut() = shrink(cursor, 1);
			}
		}
		(ClickType::Left | ClickType::Right, Some(i)) => pickup(w, i, *click == ClickType::Left),
		(ClickType::ShiftLeft | ClickType::ShiftRight, Some(i)) => w.quick_move(i),
		(ClickType::HotbarSwap(_) | ClickType::OffHandSwap, Some(i)) => {
			let target = match click {
				ClickType::HotbarSwap(b) => slot::hotbar(*b),
				_ => slot::OFF_HAND,
			};
			dropped.extend(swap(w, i, target));
		}
		(ClickType::Middle, Some(i)) => {
			if creative && w.inventory_ref().cursor().is_none() {
				let copy = w.get(i).map(|s| s.copy_with_count(s.max_stack_size()));
				*w.inventory().cursor_mut() = copy;
			}
		}
		(ClickType::Drop | ClickType::DropAll, Some(i)) => {
			if let Some(stack) = w.get(i).cloned() {
				let n = if *click == ClickType::Drop {
					1
				} else {
					stack.count()
				};
				dropped.push(stack.copy_with_count(n));
				w.set(i, shrink(stack, n));
			}
		}
		(ClickType::Drag(kind, slots), _) => drag(w, *kind, slots, creative),
		(ClickType::DoubleClick, Some(i)) => collect(w, i),
		_ => {}
	}
	dropped
}

fn pickup(w: &mut dyn Window, i: usize, left: bool) {
	let cursor = w.inventory().cursor_mut().take();
	let item = w.get(i).cloned();
	let cursor = match (item, cursor) {
		(None, None) => None,
		(None, Some(c)) => {
			if !w.may_place(i, &c) {
				Some(c)
			} else {
				let n = if left {
					c.count()
				} else {
					1
				}
				.min(limit(w, i, &c));
				w.set(i, Some(c.copy_with_count(n)));
				shrink(c, n)
			}
		}
		(Some(s), None) => {
			let n = if left {
				s.count()
			} else {
				(s.count() + 1) / 2
			};
			let taken = s.copy_with_count(n);
			w.set(i, shrink(s, n));
			Some(taken)
		}
		(Some(mut s), Some(c)) => {
			if s.is_similar(&c) {
				if w.may_place(i, &c) {
					let n = if left {
						c.count()
					} else {
						1
					}
					.min(limit(w, i, &s) - s.count())
					.max(0);
					if n > 0 {
						grow(&mut s, n);
						w.set(i, Some(s));
					}
					shrink(c, n)
				} else if c.count() + s.count() <= c.max_stack_size() {
					// A result slot: take the result onto the cursor.
					w.set(i, None);
					let mut c = c;
					grow(&mut c, s.count());
					Some(c)
				} else {
					Some(c)
				}
			} else if w.may_place(i, &c) && c.count() <= limit(w, i, &c) {
				w.set(i, Some(c));
				Some(s)
			} else {
				Some(c)
			}
		}
	};
	*w.inventory().cursor_mut() = cursor;
}

/// Swap window slot `i` with player inventory slot `target` (a hotbar slot or the off hand).
/// Returns the items that did not fit back into the inventory.
fn swap(w: &mut dyn Window, i: usize, target: usize) -> Option<ItemStack> {
	let hot = w.inventory_ref().get(target).cloned();
	let item = w.get(i).cloned();
	match (hot, item) {
		(None, None) => None,
		(None, Some(item)) => {
			w.set(i, None);
			w.inventory().set(target, item);
			None
		}
		(Some(hot), item) => {
			if !w.may_place(i, &hot) {
				return None;
			}
			let lim = limit(w, i, &hot);
			if hot.count() > lim {
				w.set(i, Some(hot.copy_with_count(lim)));
				w.inventory().set(target, shrink(hot, lim));
				item.and_then(|item| w.inventory().add_item(item))
			} else {
				w.set(i, Some(hot));
				w.inventory().set(target, item);
				None
			}
		}
	}
}

fn drag(w: &mut dyn Window, kind: DragKind, slots: &[usize], creative: bool) {
	let Some(cursor) = w.inventory_ref().cursor().cloned() else { return };
	if kind == DragKind::Middle && !creative {
		return;
	}
	let slots: Vec<usize> = slots
		.iter()
		.copied()
		.filter(|&i| i < w.size() && !w.is_result(i) && w.may_place(i, &cursor) && w.get(i).is_none_or(|s| s.is_similar(&cursor) && s.count() <= cursor.max_stack_size()))
		.collect();
	if slots.is_empty() || (kind != DragKind::Middle && slots.len() > cursor.count() as usize) {
		return;
	}
	if slots.len() == 1 && kind != DragKind::Middle {
		pickup(w, slots[0], kind == DragKind::Left);
		return;
	}
	let per = match kind {
		DragKind::Left => cursor.count() / slots.len() as i32,
		DragKind::Right => 1,
		DragKind::Middle => cursor.max_stack_size(),
	};
	let mut left = cursor.count();
	for i in slots {
		let existing = w.get(i).map_or(0, ItemStack::count);
		let n = (per + existing).min(limit(w, i, &cursor));
		left -= n - existing;
		w.set(i, Some(cursor.copy_with_count(n)));
	}
	if kind != DragKind::Middle {
		*w.inventory().cursor_mut() = (left > 0).then(|| cursor.copy_with_count(left));
	}
}

/// A double click: collect similar stacks onto the cursor, first from stacks that are not full.
fn collect(w: &mut dyn Window, i: usize) {
	let Some(mut cursor) = w.inventory_ref().cursor().cloned() else { return };
	if w.get(i).is_some() {
		return;
	}
	let max = cursor.max_stack_size();
	for pass in 0..2 {
		for j in 0..w.size() {
			if cursor.count() >= max {
				break;
			}
			let Some(s) = w.get(j) else { continue };
			if w.is_result(j) || !s.is_similar(&cursor) || (pass == 0 && s.count() == s.max_stack_size()) {
				continue;
			}
			let n = s.count().min(max - cursor.count());
			let s = s.clone();
			grow(&mut cursor, n);
			w.set(j, shrink(s, n));
		}
	}
	*w.inventory().cursor_mut() = Some(cursor);
}

#[cfg(test)]
mod tests {
	use super::*;

	fn stone(n: i32) -> ItemStack {
		ItemStack::of("stone").unwrap().with_count(n)
	}

	fn click(inv: &mut PlayerInventory, click: ClickType, slot: usize) -> Vec<ItemStack> {
		apply(&mut PlayerWindow(inv), &click, Some(slot), false)
	}

	#[test]
	fn parse_matches_the_vanilla_buttons() {
		use InventoryOperationMode as M;
		assert_eq!(ClickStep::parse(M::Pickup, 0, 10, 46), Some(ClickStep::Click(ClickType::Left, Some(10))));
		assert_eq!(ClickStep::parse(M::Pickup, 1, -999, 46), Some(ClickStep::Click(ClickType::RightOutside, None)));
		assert_eq!(ClickStep::parse(M::Pickup, 0, 46, 46), None, "a slot out of the window");
		assert_eq!(ClickStep::parse(M::NumberKeySwap, 40, 9, 46), Some(ClickStep::Click(ClickType::OffHandSwap, Some(9))));
		assert_eq!(ClickStep::parse(M::NumberKeySwap, 9, 9, 46), None);
		assert_eq!(ClickStep::parse(M::Drag, 4, -999, 46), Some(ClickStep::DragStart(DragKind::Right)));
		assert_eq!(ClickStep::parse(M::Drag, 5, 12, 46), Some(ClickStep::DragAdd(DragKind::Right, 12)));
		assert_eq!(ClickStep::parse(M::Drag, 2, -999, 46), Some(ClickStep::DragEnd(DragKind::Left)));
	}

	#[test]
	fn left_and_right_pickup() {
		let mut inv = PlayerInventory::new();
		inv.set(9, stone(10));
		click(&mut inv, ClickType::Right, 9);
		assert_eq!(inv.cursor(), Some(&stone(5)));
		assert_eq!(inv.get(9), Some(&stone(5)));
		click(&mut inv, ClickType::Right, 10);
		assert_eq!(inv.get(10), Some(&stone(1)));
		click(&mut inv, ClickType::Left, 9);
		assert_eq!(inv.get(9), Some(&stone(9)));
		assert_eq!(inv.cursor(), None);
	}

	#[test]
	fn different_items_swap_and_full_stacks_do_not_merge() {
		let mut inv = PlayerInventory::new();
		let dirt = ItemStack::of("dirt").unwrap();
		inv.set(9, stone(60));
		inv.set_cursor(dirt.clone());
		click(&mut inv, ClickType::Left, 9);
		assert_eq!(inv.get(9), Some(&dirt));
		assert_eq!(inv.cursor(), Some(&stone(60)));

		inv.set(10, stone(10));
		click(&mut inv, ClickType::Left, 10);
		assert_eq!(inv.get(10), Some(&stone(64)));
		assert_eq!(inv.cursor(), Some(&stone(6)));
	}

	#[test]
	fn armor_slots_take_only_matching_armor() {
		let mut inv = PlayerInventory::new();
		inv.set_cursor(stone(1));
		click(&mut inv, ClickType::Left, slot::HEAD);
		assert_eq!(inv.get(slot::HEAD), None);
		let helmet = ItemStack::of("iron_helmet").unwrap();
		inv.set_cursor(helmet.clone());
		click(&mut inv, ClickType::Left, slot::HEAD);
		assert_eq!(inv.get(slot::HEAD), Some(&helmet));
		// Shift-click from the hotbar puts boots in the feet slot.
		let boots = ItemStack::of("iron_boots").unwrap();
		inv.set(slot::hotbar(0), boots.clone());
		click(&mut inv, ClickType::ShiftLeft, slot::hotbar(0));
		assert_eq!(inv.get(slot::FEET), Some(&boots));
	}

	#[test]
	fn shift_click_moves_between_hotbar_and_main() {
		let mut inv = PlayerInventory::new();
		inv.set(slot::hotbar(4), stone(20));
		inv.set(20, stone(60));
		click(&mut inv, ClickType::ShiftLeft, slot::hotbar(4));
		assert_eq!(inv.get(20), Some(&stone(64)));
		assert_eq!(inv.get(9), Some(&stone(16)), "the rest goes into the first empty main slot");
		assert_eq!(inv.get(slot::hotbar(4)), None);
	}

	#[test]
	fn number_key_swaps_with_the_hotbar() {
		let mut inv = PlayerInventory::new();
		let dirt = ItemStack::of("dirt").unwrap();
		inv.set(9, stone(3));
		inv.set(slot::hotbar(2), dirt.clone());
		click(&mut inv, ClickType::HotbarSwap(2), 9);
		assert_eq!(inv.get(9), Some(&dirt));
		assert_eq!(inv.get(slot::hotbar(2)), Some(&stone(3)));
		click(&mut inv, ClickType::OffHandSwap, 9);
		assert_eq!(inv.get(slot::OFF_HAND), Some(&dirt));
		assert_eq!(inv.get(9), None);
	}

	#[test]
	fn drop_clicks_return_the_items() {
		let mut inv = PlayerInventory::new();
		inv.set(9, stone(5));
		assert_eq!(click(&mut inv, ClickType::Drop, 9), vec![stone(1)]);
		assert_eq!(click(&mut inv, ClickType::DropAll, 9), vec![stone(4)]);
		assert_eq!(inv.get(9), None);
		inv.set_cursor(stone(3));
		assert_eq!(apply(&mut PlayerWindow(&mut inv), &ClickType::RightOutside, None, false), vec![stone(1)]);
		assert_eq!(inv.cursor(), Some(&stone(2)));
	}

	#[test]
	fn drag_splits_evenly() {
		let mut inv = PlayerInventory::new();
		inv.set_cursor(stone(10));
		apply(&mut PlayerWindow(&mut inv), &ClickType::Drag(DragKind::Left, vec![9, 10, 11]), None, false);
		assert_eq!(inv.get(9), Some(&stone(3)));
		assert_eq!(inv.get(11), Some(&stone(3)));
		assert_eq!(inv.cursor(), Some(&stone(1)));

		apply(&mut PlayerWindow(&mut inv), &ClickType::Drag(DragKind::Right, vec![12]), None, false);
		assert_eq!(inv.get(12), Some(&stone(1)), "one slot is a normal right click");
		assert_eq!(inv.cursor(), None);
	}

	#[test]
	fn double_click_collects_small_stacks_first() {
		let mut inv = PlayerInventory::new();
		inv.set_cursor(stone(10));
		inv.set(9, stone(64));
		inv.set(10, stone(30));
		click(&mut inv, ClickType::DoubleClick, 11);
		assert_eq!(inv.cursor(), Some(&stone(64)));
		assert_eq!(inv.get(10), None);
		assert_eq!(inv.get(9), Some(&stone(40)));
	}

	#[test]
	fn menu_shift_click_moves_to_the_hotbar_end_first() {
		let mut inv = PlayerInventory::new();
		let mut menu = vec![Some(stone(5)), None, None];
		let mut w = MenuWindow {
			menu: &mut menu,
			inventory: &mut inv,
		};
		apply(&mut w, &ClickType::ShiftLeft, Some(0), false);
		assert_eq!(inv.get(slot::hotbar(8)), Some(&stone(5)));
		let mut w = MenuWindow {
			menu: &mut menu,
			inventory: &mut inv,
		};
		// Window slot 3 + 27 + 8 is the last hotbar slot.
		apply(&mut w, &ClickType::ShiftLeft, Some(3 + 27 + 8), false);
		assert_eq!(menu[0], Some(stone(5)));
		assert_eq!(menu_window_slot(3, slot::hotbar(8)), Some(38));
		assert_eq!(menu_window_slot(3, slot::HEAD), None);
	}
}
