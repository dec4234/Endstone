//! The slots that the client has, and the packets that make them the same as the server slots.
//!
//! This is the vanilla model (`AbstractContainerMenu.remoteSlots`). For each slot of the open
//! window, the server keeps what the client has: an item that the server sent, or the hashed
//! item that the client predicted in a click. At the end of the tick (and after each click) the
//! server sends each slot that is different. The state ID goes up with each packet; a click with
//! an old state ID gets all slots again.

use crate::inventory::click::{DragState, menu_window_slot};
use crate::inventory::{Menu, PlayerInventory, slot};
use crate::item::ItemStack;
use crate::network::ConnectionHandle;
use sandstone::protocol::game::player::inventory::slots::HashedSlot;
use sandstone::protocol::packets::{Packet, SetContainerContentPacket, SetContainerSlotPacket, SetCursorItemPacket, SetHeldItemPacket};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// What the client has in one slot.
#[derive(Debug, Clone)]
pub(crate) enum Remote {
	/// The server does not know. The next sync sends the slot.
	Unknown,
	/// The server sent this item.
	Known(Option<ItemStack>),
	/// The client predicted this item in a click.
	Hashed(HashedSlot),
}

impl Remote {
	fn matches(&self, item: Option<&ItemStack>) -> bool {
		match self {
			Remote::Unknown => false,
			Remote::Known(known) => known.as_ref() == item,
			Remote::Hashed(hashed) => ItemStack::matches_hashed(item, hashed),
		}
	}
}

/// The open window of a player, as the client has it.
#[derive(Debug)]
pub(crate) struct WindowSync {
	/// 0 for the player inventory, else the ID of the open menu.
	pub window_id: u8,
	/// The last state ID that the server sent.
	pub state_id: i32,
	pub remote: Vec<Remote>,
	pub remote_cursor: Remote,
	/// The drag that the client started in this window.
	pub drag: Option<DragState>,
	/// Send all slots in one packet at the next sync (after a new window, or a Respawn).
	pub needs_full: bool,
	/// The last menu window ID (1 to 100, like vanilla).
	last_menu_id: u8,
}

impl Default for WindowSync {
	fn default() -> Self {
		Self {
			window_id: 0,
			state_id: 0,
			remote: vec![Remote::Unknown; slot::COUNT],
			remote_cursor: Remote::Unknown,
			drag: None,
			needs_full: true,
			last_menu_id: 0,
		}
	}
}

/// The items of the window slots: the menu slots and the player main and hotbar slots, or the
/// 46 player inventory slots.
pub(crate) fn window_items<'a>(inventory: &'a PlayerInventory, menu: Option<&'a Menu>) -> Vec<Option<&'a ItemStack>> {
	match menu {
		Some(menu) => menu
			.items()
			.iter()
			.map(Option::as_ref)
			.chain(inventory.slots()[slot::MAIN.start..slot::HOTBAR.end].iter().map(Option::as_ref))
			.collect(),
		None => inventory.slots().iter().map(Option::as_ref).collect(),
	}
}

impl WindowSync {
	fn next_state_id(&mut self) -> i32 {
		self.state_id = (self.state_id + 1) & 0x7FFF;
		self.state_id
	}

	/// Start to track a new window. All slots are unknown, so the next sync sends all of them.
	pub fn switch(&mut self, window_id: u8, size: usize) {
		self.window_id = window_id;
		self.remote = vec![Remote::Unknown; size];
		self.remote_cursor = Remote::Unknown;
		self.drag = None;
		self.needs_full = true;
	}

	/// The ID for a new menu window.
	pub fn next_menu_id(&mut self) -> u8 {
		self.last_menu_id = self.last_menu_id % 100 + 1;
		self.last_menu_id
	}

	/// Forget what the client has in one player inventory slot, so the next sync sends it. Use
	/// it after an action that the client predicted and the server did not do.
	pub fn forget_player_slot(&mut self, player_slot: usize, menu_size: Option<usize>) {
		let window_slot = match menu_size {
			Some(size) => menu_window_slot(size, player_slot),
			None => Some(player_slot),
		};
		if let Some(remote) = window_slot.and_then(|s| self.remote.get_mut(s)) {
			*remote = Remote::Unknown;
		}
	}

	/// Send all slots and the cursor in one packet. In the player inventory window, also send
	/// the held slot.
	pub fn send_full(&mut self, connection: &ConnectionHandle, inventory: &PlayerInventory, menu: Option<&Menu>) {
		self.needs_full = false;
		let items = window_items(inventory, menu);
		let state_id = self.next_state_id();
		connection.send(Packet::SetContainerContent(SetContainerContentPacket::new(
			VarInt(self.window_id as i32),
			VarInt(state_id),
			PrefixedArray::new(items.iter().map(|i| ItemStack::slot_data(*i)).collect()),
			ItemStack::slot_data(inventory.cursor()),
		)));
		self.remote = items.into_iter().map(|i| Remote::Known(i.cloned())).collect();
		self.remote_cursor = Remote::Known(inventory.cursor().cloned());
		if self.window_id == 0 {
			connection.send(Packet::SetHeldItem(SetHeldItemPacket::new(VarInt(inventory.held_slot() as i32))));
		}
	}

	/// Send the slots that are different from what the client has.
	pub fn send_changes(&mut self, connection: &ConnectionHandle, inventory: &PlayerInventory, menu: Option<&Menu>) {
		let items = window_items(inventory, menu);
		if self.remote.len() != items.len() {
			self.remote = vec![Remote::Unknown; items.len()];
		}
		for (i, item) in items.into_iter().enumerate() {
			if self.remote[i].matches(item) {
				continue;
			}
			let state_id = self.next_state_id();
			connection.send(Packet::SetContainerSlot(SetContainerSlotPacket::new(
				VarInt(self.window_id as i32),
				VarInt(state_id),
				i as i16,
				ItemStack::slot_data(item),
			)));
			self.remote[i] = Remote::Known(item.cloned());
		}
		if !self.remote_cursor.matches(inventory.cursor()) {
			connection.send(Packet::SetCursorItem(SetCursorItemPacket::new(ItemStack::slot_data(inventory.cursor()))));
			self.remote_cursor = Remote::Known(inventory.cursor().cloned());
		}
	}
}
