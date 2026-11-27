//! Server-side player state.

pub mod gamemode;
pub mod store;

use crate::attachment::{Attachments, impl_attachments};
use crate::instance::view::ChunkTracker;
use crate::instance::{ChunkView, InstanceId};
use crate::network::login::{GameProfile, ProfileProperty};
use crate::network::{ConnectionHandle, ConnectionId};
use crate::player::gamemode::GameMode;
use crate::text::Text;
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use sandstone::protocol::packets::packet_parts::player::TeleportFlags;
use sandstone::protocol::packets::{DisconnectPlayPacket, EntityEventPacket, GameEventPacket, Packet, SyncPlayerPositionPacket, SystemChatMessagePacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

new_key_type! {
	/// The ID of an online player. It is a generational key: after the player leaves, the ID
	/// gives `None`, also if a new player joins on the same slot.
	pub struct PlayerId;
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

impl Vec3 {
	pub const fn new(x: f64, y: f64, z: f64) -> Self {
		Self {
			x,
			y,
			z,
		}
	}

	pub fn is_finite(&self) -> bool {
		self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
	}
}

/// One of the two hands of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hand {
	Main,
	Off,
}

/// A position and a look direction.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Location {
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
}

impl Location {
	pub const fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
		Self {
			position,
			yaw,
			pitch,
		}
	}
}

pub struct Player {
	pub id: PlayerId,
	pub connection: ConnectionHandle,
	pub entity_id: i32,
	pub name: String,
	/// The Mojang UUID in online mode, or the offline UUID in offline mode.
	pub uuid: Uuid,
	/// Profile properties from login. The `textures` property holds the skin.
	#[allow(dead_code)] // TODO(plan milestone 5): send in Player Info Update.
	pub properties: Vec<ProfileProperty>,

	/// The instance that the player is in. Use `GameContext::transfer` to change it.
	pub(crate) instance: InstanceId,
	/// The position of the feet.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	/// The permission level for commands (0 to 4). Use `GameContext::set_permission_level` to
	/// change it.
	permission_level: u8,

	/// The chunks that the client has and the chunks that wait to be sent.
	pub(crate) chunks: ChunkTracker,
	/// The selected hotbar slot (0 to 8).
	held_slot: u8,
	/// The item IDs in the hotbar slots and in the off hand. Only creative mode changes them now.
	/// TODO(plan milestone 6): the full inventory.
	hotbar: [Option<i32>; 9],
	off_hand: Option<i32>,
	/// The highest block change sequence that the server must acknowledge at the end of the tick.
	pub(crate) block_ack: Option<i32>,
	/// The ID of the last Synchronize Player Position that the client did not confirm. Vanilla
	/// ignores movement packets until the client confirms the teleport.
	pub pending_teleport: Option<i32>,
	next_teleport_id: i32,
	pub keep_alive: KeepAliveState,
	attachments: Attachments,
}

impl_attachments!(Player);

impl Player {
	pub(crate) fn new(id: PlayerId, connection: ConnectionHandle, entity_id: i32, profile: GameProfile, spawn: &PlayerSpawn) -> Self {
		Self {
			id,
			connection,
			entity_id,
			name: profile.name,
			uuid: profile.uuid,
			properties: profile.properties,
			instance: spawn.instance,
			position: spawn.position,
			yaw: spawn.yaw,
			pitch: spawn.pitch,
			on_ground: false,
			game_mode: spawn.game_mode,
			previous_game_mode: spawn.previous_game_mode,
			permission_level: spawn.permission_level.min(4),
			chunks: ChunkTracker::new(),
			held_slot: 0,
			hotbar: [None; 9],
			off_hand: None,
			block_ack: None,
			pending_teleport: None,
			next_teleport_id: 1,
			keep_alive: KeepAliveState::new(),
			attachments: Attachments::new(),
		}
	}

	pub fn instance(&self) -> InstanceId {
		self.instance
	}

	/// The position and the look direction.
	pub fn location(&self) -> Location {
		Location::new(self.position, self.yaw, self.pitch)
	}

	/// Move the player in the current instance. The client must confirm it.
	///
	/// This does not send chunks. To move far, or to another instance, use
	/// `GameContext::transfer`.
	pub fn teleport(&mut self, position: Vec3, yaw: f32, pitch: f32) {
		let id = self.next_teleport_id;
		self.next_teleport_id = self.next_teleport_id.wrapping_add(1);
		self.position = position;
		self.yaw = yaw;
		self.pitch = pitch;
		self.pending_teleport = Some(id);
		self.connection.send(Packet::SyncPlayerPosition(SyncPlayerPositionPacket::new(
			VarInt(id),
			position.x,
			position.y,
			position.z,
			0.0,
			0.0,
			0.0,
			yaw,
			pitch,
			TeleportFlags::default(),
		)));
	}

	/// The chunks around the player that the client has or will get. `None` before join and
	/// while the client makes a new level.
	pub fn chunk_view(&self) -> Option<ChunkView> {
		self.chunks.view()
	}

	/// The position of the eyes.
	pub fn eye_position(&self) -> Vec3 {
		Vec3::new(self.position.x, self.position.y + 1.62, self.position.z)
	}

	/// The selected hotbar slot (0 to 8).
	pub fn held_slot(&self) -> u8 {
		self.held_slot
	}

	/// The item ID in a hand, if the server knows it. In this version the server knows only the
	/// items that a creative mode client puts in the hotbar and the off hand.
	pub fn item_in_hand(&self, hand: Hand) -> Option<i32> {
		match hand {
			Hand::Main => self.hotbar[self.held_slot as usize],
			Hand::Off => self.off_hand,
		}
	}

	pub(crate) fn set_held_slot(&mut self, slot: u8) {
		if slot < 9 {
			self.held_slot = slot;
		}
	}

	/// Set an item in a slot of the player inventory window (36 to 44 is the hotbar, 45 is the
	/// off hand). Other slots are ignored for now.
	pub(crate) fn set_inventory_slot(&mut self, slot: i16, item: Option<i32>) {
		match slot {
			36..=44 => self.hotbar[(slot - 36) as usize] = item,
			45 => self.off_hand = item,
			_ => {}
		}
	}

	/// Acknowledge a block change sequence at the end of the tick.
	pub(crate) fn ack_block_change(&mut self, sequence: i32) {
		self.block_ack = Some(self.block_ack.map_or(sequence, |s| s.max(sequence)));
	}

	/// Change the game mode and tell the client.
	pub fn set_game_mode(&mut self, mode: GameMode) {
		if mode == self.game_mode {
			return;
		}
		self.previous_game_mode = Some(self.game_mode);
		self.game_mode = mode;
		self.connection.send(Packet::GameEvent(GameEventPacket::new(GameEventType::ChangeGameMode, mode.id() as f32)));
	}

	/// Show a system message in the chat.
	pub fn send_message(&self, text: impl Into<Text>) {
		self.connection.send(Packet::SystemChatMessage(SystemChatMessagePacket::new(text.into().to_component(), false)));
	}

	/// Show a message above the hotbar (the action bar).
	pub fn send_action_bar(&self, text: impl Into<Text>) {
		self.connection.send(Packet::SystemChatMessage(SystemChatMessagePacket::new(text.into().to_component(), true)));
	}

	/// Show `reason` to the player and close the connection.
	pub fn kick(&self, reason: impl Into<Text>) {
		self.connection.send(Packet::DisconnectPlay(DisconnectPlayPacket::new(reason.into().to_component())));
		self.connection.disconnect();
	}

	/// The permission level for commands (0 to 4).
	pub fn permission_level(&self) -> u8 {
		self.permission_level
	}

	/// Set the level and tell the client (the client uses it for the game mode switcher and for
	/// some command checks). `GameContext::set_permission_level` also sends the new commands.
	pub(crate) fn set_permission_level(&mut self, level: u8) {
		self.permission_level = level.min(4);
		self.send_permission_level();
	}

	pub(crate) fn send_permission_level(&self) {
		let status = match self.permission_level {
			0 => EntityStatusEnum::Player24,
			1 => EntityStatusEnum::Player25,
			2 => EntityStatusEnum::Player26,
			3 => EntityStatusEnum::Player27,
			_ => EntityStatusEnum::Player28,
		};
		self.connection.send(Packet::EntityEvent(EntityEventPacket::new(self.entity_id, status)));
	}
}

/// Where a new player appears. Listeners set it in the `PlayerPreJoin` event.
#[derive(Debug, Clone)]
pub struct PlayerSpawn {
	pub instance: InstanceId,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	pub permission_level: u8,
}

/// All online players.
#[derive(Default)]
pub struct Players {
	map: SlotMap<PlayerId, Player>,
	by_connection: HashMap<ConnectionId, PlayerId>,
}

impl Players {
	pub fn get(&self, id: PlayerId) -> Option<&Player> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
		self.map.get_mut(id)
	}

	/// Mutable references to two or more different players at the same time. Returns `None` if
	/// a player is not online or if an ID is in the list two times.
	pub fn get_disjoint_mut<const N: usize>(&mut self, ids: [PlayerId; N]) -> Option<[&mut Player; N]> {
		self.map.get_disjoint_mut(ids)
	}

	pub fn by_connection(&self, connection: ConnectionId) -> Option<PlayerId> {
		self.by_connection.get(&connection).copied()
	}

	/// Find an online player by name. Case is ignored.
	pub fn by_name(&self, name: &str) -> Option<&Player> {
		self.map.values().find(|p| p.name.eq_ignore_ascii_case(name))
	}

	pub fn contains(&self, id: PlayerId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (PlayerId, &mut Player)> {
		self.map.iter_mut()
	}

	pub fn values(&self) -> impl Iterator<Item = &Player> {
		self.map.values()
	}

	/// Send a system message to all online players.
	pub fn broadcast(&self, text: impl Into<Text>) {
		let text = text.into();
		for player in self.map.values() {
			player.send_message(text.clone());
		}
	}

	/// Send a system message to all players in one instance.
	pub fn broadcast_in(&self, instance: InstanceId, text: impl Into<Text>) {
		let text = text.into();
		for player in self.in_instance(instance) {
			player.send_message(text.clone());
		}
	}

	/// The players in one instance.
	pub fn in_instance(&self, instance: InstanceId) -> impl Iterator<Item = &Player> {
		self.map.values().filter(move |p| p.instance == instance)
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	pub(crate) fn insert_with(&mut self, connection: ConnectionId, f: impl FnOnce(PlayerId) -> Player) -> PlayerId {
		let id = self.map.insert_with_key(f);
		self.by_connection.insert(connection, id);
		id
	}

	pub(crate) fn remove(&mut self, id: PlayerId) -> Option<Player> {
		let player = self.map.remove(id)?;
		self.by_connection.remove(&player.connection.id);
		Some(player)
	}

	pub(crate) fn clear(&mut self) {
		self.map.clear();
		self.by_connection.clear();
	}
}

pub struct KeepAliveState {
	/// The ID that we sent and that the client has not answered yet, and when we sent it.
	pub pending: Option<(i64, Instant)>,
	pub last_sent: Instant,
	pub next_id: i64,
}

impl KeepAliveState {
	fn new() -> Self {
		Self {
			pending: None,
			last_sent: Instant::now(),
			next_id: 1,
		}
	}
}
