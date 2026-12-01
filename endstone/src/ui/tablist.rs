//! Custom entries in the tab list: lines that are not online players, for example a list of
//! teams or the players of a lobby on another server.
//!
//! ```ignore
//! let entry = ctx.tab_list.add(TabEntry::new("lobby_1").display("Lobby 1: 12 players").order(10));
//! ctx.tab_list.get_mut(entry).unwrap().set_latency(50);
//! ```
//!
//! For the entries of online players, see `Player::set_list_name`, `Player::set_list_order`,
//! `Player::set_listed` and `Player::set_list_latency`. For the header and the footer, see
//! `Player::set_tab_list`.
//!
//! The client sorts the tab list by the order (highest first), then puts spectators last, then
//! sorts by team name, then by name.

use crate::network::login::ProfileProperty;
use crate::player::gamemode::GameMode;
use crate::skin::{Skin, set_skin_property};
use crate::text::TextComponent;
use sandstone::protocol::game::player::player_action::{AddPlayerData, EnumSet, PlayerAction, PlayerInfoEntry, PlayerInfoUpdateData};
use sandstone::protocol::packets::packet_parts::ProtocolPropertyElement;
use sandstone::protocol::packets::{Packet, PlayerInfoRemovePacket, PlayerInfoUpdatePacket};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};
use uuid::Uuid;

/// Player Info Update action bits.
pub(crate) const INFO_ADD: u8 = 0x01;
pub(crate) const INFO_GAME_MODE: u8 = 0x04;
pub(crate) const INFO_LISTED: u8 = 0x08;
pub(crate) const INFO_LATENCY: u8 = 0x10;
pub(crate) const INFO_DISPLAY_NAME: u8 = 0x20;
pub(crate) const INFO_ORDER: u8 = 0x40;

/// The latency (in milliseconds) that shows each number of bars of the latency icon, from 5
/// bars to 1 bar. A negative latency shows a red cross.
pub mod latency {
	pub const FIVE_BARS: i32 = 0;
	pub const FOUR_BARS: i32 = 150;
	pub const THREE_BARS: i32 = 300;
	pub const TWO_BARS: i32 = 600;
	pub const ONE_BAR: i32 = 1000;
	pub const NO_CONNECTION: i32 = -1;
}

new_key_type! {
	/// The ID of a custom tab list entry in `ctx.tab_list`.
	pub struct TabEntryId;
}

/// A custom tab list entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TabEntry {
	/// The profile name, at most 16 characters. The client shows it if `display` is `None`, and
	/// sorts by it.
	name: String,
	display: Option<TextComponent>,
	latency: i32,
	game_mode: GameMode,
	order: i32,
	skin: Option<Skin>,
}

impl TabEntry {
	/// An entry with a profile name (cut to 16 characters).
	pub fn new(name: impl Into<String>) -> Self {
		let mut name: String = name.into();
		if let Some((cut, _)) = name.char_indices().nth(16) {
			name.truncate(cut);
		}
		Self {
			name,
			display: None,
			latency: latency::FIVE_BARS,
			game_mode: GameMode::Survival,
			order: 0,
			skin: None,
		}
	}

	/// The text that the client shows in place of the name.
	pub fn display(mut self, display: impl Into<TextComponent>) -> Self {
		self.display = Some(display.into());
		self
	}

	/// The latency in milliseconds, for the latency icon. See `latency`.
	pub fn latency(mut self, ms: i32) -> Self {
		self.latency = ms;
		self
	}

	/// The order in the list. A higher order is higher in the list.
	pub fn order(mut self, order: i32) -> Self {
		self.order = order;
		self
	}

	/// The skin of the head icon. `None` shows a default skin.
	pub fn skin(mut self, skin: Option<Skin>) -> Self {
		self.skin = skin;
		self
	}

	/// Spectators are at the end of the list, in gray.
	pub fn game_mode(mut self, game_mode: GameMode) -> Self {
		self.game_mode = game_mode;
		self
	}

	pub fn name(&self) -> &str {
		&self.name
	}

	pub fn set_display(&mut self, display: Option<TextComponent>) {
		self.display = display;
	}

	pub fn set_latency(&mut self, ms: i32) {
		self.latency = ms;
	}

	pub fn set_order(&mut self, order: i32) {
		self.order = order;
	}

	pub fn set_skin(&mut self, skin: Option<Skin>) {
		self.skin = skin;
	}

	pub fn set_game_mode(&mut self, game_mode: GameMode) {
		self.game_mode = game_mode;
	}

	fn info_entry(&self, uuid: Uuid) -> PlayerInfoEntry {
		let mut properties: Vec<ProfileProperty> = Vec::new();
		set_skin_property(&mut properties, self.skin.as_ref());
		PlayerInfoEntry {
			uuid,
			actions: PlayerAction {
				add_player: Some(AddPlayerData {
					name: self.name.clone(),
					properties: PrefixedArray::new(
						properties
							.into_iter()
							.map(|p| ProtocolPropertyElement {
								name: p.name,
								value: p.value,
								signature: PrefixedOptional::new(p.signature),
							})
							.collect(),
					),
				}),
				initialize_chat: None,
				update_game_mode: Some(VarInt(self.game_mode.id())),
				update_listed: Some(true),
				update_latency: Some(VarInt(self.latency)),
				update_display_name: Some(PrefixedOptional::new(self.display.clone())),
				update_list_priority: Some(VarInt(self.order)),
				update_hat: None,
			},
		}
	}

	/// The actions that change `old` into `self`. `INFO_ADD` if the entry must be made again.
	fn changes(&self, old: &TabEntry) -> u8 {
		if self.name != old.name || self.skin != old.skin {
			return INFO_ADD;
		}
		let mut mask = 0;
		if self.game_mode != old.game_mode {
			mask |= INFO_GAME_MODE;
		}
		if self.latency != old.latency {
			mask |= INFO_LATENCY;
		}
		if self.display != old.display {
			mask |= INFO_DISPLAY_NAME;
		}
		if self.order != old.order {
			mask |= INFO_ORDER;
		}
		mask
	}
}

pub(crate) fn info_packet(mask: u8, entries: Vec<PlayerInfoEntry>) -> Packet {
	PlayerInfoUpdatePacket::new(PlayerInfoUpdateData {
		actions: EnumSet::from_raw(mask),
		entries,
	})
	.into()
}

const INFO_FULL: u8 = INFO_ADD | INFO_GAME_MODE | INFO_LISTED | INFO_LATENCY | INFO_DISPLAY_NAME | INFO_ORDER;

#[derive(Debug)]
struct Entry {
	entry: TabEntry,
	uuid: Uuid,
	sent: Option<TabEntry>,
}

/// The custom tab list entries. All players see them. Use `ctx.tab_list`.
#[derive(Debug, Default)]
pub struct TabList {
	entries: SlotMap<TabEntryId, Entry>,
	/// The entries that the clients have and must remove.
	removed: Vec<Uuid>,
}

impl TabList {
	pub fn add(&mut self, entry: TabEntry) -> TabEntryId {
		// Version 2 UUIDs are not used by Mojang or by offline mode, so an entry never has the
		// UUID of a player.
		let mut bytes = *Uuid::new_v4().as_bytes();
		bytes[6] = (bytes[6] & 0x0F) | 0x20;
		self.entries.insert(Entry {
			entry,
			uuid: Uuid::from_bytes(bytes),
			sent: None,
		})
	}

	pub fn get(&self, id: TabEntryId) -> Option<&TabEntry> {
		self.entries.get(id).map(|e| &e.entry)
	}

	/// Change an entry. The clients get the changes at the end of the tick.
	pub fn get_mut(&mut self, id: TabEntryId) -> Option<&mut TabEntry> {
		self.entries.get_mut(id).map(|e| &mut e.entry)
	}

	pub fn remove(&mut self, id: TabEntryId) -> Option<TabEntry> {
		let entry = self.entries.remove(id)?;
		if entry.sent.is_some() {
			self.removed.push(entry.uuid);
		}
		Some(entry.entry)
	}

	pub fn iter(&self) -> impl Iterator<Item = (TabEntryId, &TabEntry)> {
		self.entries.iter().map(|(id, e)| (id, &e.entry))
	}

	pub fn len(&self) -> usize {
		self.entries.len()
	}

	pub fn is_empty(&self) -> bool {
		self.entries.is_empty()
	}

	/// The packets for all clients: the changes since the last sync.
	pub(crate) fn sync(&mut self) -> Vec<Packet> {
		let mut out = Vec::new();
		let mut removed = std::mem::take(&mut self.removed);
		let mut added = Vec::new();
		for entry in self.entries.values_mut() {
			let mask = match &entry.sent {
				None => INFO_FULL,
				Some(sent) => entry.entry.changes(sent),
			};
			if mask == 0 {
				continue;
			}
			if mask & INFO_ADD != 0 {
				// The client keeps the first entry for a UUID, so remove the old entry first.
				if entry.sent.is_some() {
					removed.push(entry.uuid);
				}
				added.push(entry.entry.info_entry(entry.uuid));
			} else {
				out.push(info_packet(mask, vec![entry.entry.info_entry(entry.uuid)]));
			}
			entry.sent = Some(entry.entry.clone());
		}
		if !removed.is_empty() {
			out.insert(0, PlayerInfoRemovePacket::new(PrefixedArray::new(removed)).into());
		}
		if !added.is_empty() {
			out.push(info_packet(INFO_FULL, added));
		}
		out
	}

	/// The packets for a new player: what the other clients have.
	pub(crate) fn full(&self) -> Vec<Packet> {
		let entries: Vec<PlayerInfoEntry> = self.entries.values().filter_map(|e| e.sent.as_ref().map(|s| s.info_entry(e.uuid))).collect();
		if entries.is_empty() {
			Vec::new()
		} else {
			vec![info_packet(INFO_FULL, entries)]
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn entries_are_added_changed_and_removed() {
		let mut list = TabList::default();
		let id = list.add(TabEntry::new("a_very_long_name_here"));
		assert_eq!(list.get(id).unwrap().name(), "a_very_long_name");
		let out = list.sync();
		assert!(matches!(&out[..], [Packet::PlayerInfoUpdate(p)] if p.data.actions.raw() == INFO_FULL));
		assert!(list.sync().is_empty());
		assert_eq!(list.full().len(), 1);

		list.get_mut(id).unwrap().set_latency(500);
		let out = list.sync();
		assert!(matches!(&out[..], [Packet::PlayerInfoUpdate(p)] if p.data.actions.raw() == INFO_LATENCY));

		list.remove(id);
		assert!(matches!(&list.sync()[..], [Packet::PlayerInfoRemove(_)]));
		assert!(list.full().is_empty());
	}

	#[test]
	fn entry_uuids_are_version_2() {
		let mut list = TabList::default();
		let id = list.add(TabEntry::new("x"));
		assert_eq!(list.entries[id].uuid.get_version_num(), 2);
	}
}
