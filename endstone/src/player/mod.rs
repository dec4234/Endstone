//! Server-side player state.

pub mod gamemode;

use crate::attachment::{Attachments, impl_attachments};
use crate::instance::{ChunkView, InstanceId};
use crate::network::login::{GameProfile, ProfileProperty};
use crate::network::{ConnectionHandle, ConnectionId};
use crate::player::gamemode::GameMode;
use sandstone::protocol::packets::packet_parts::player::TeleportFlags;
use sandstone::protocol::packets::{DisconnectPlayPacket, Packet, SyncPlayerPositionPacket, SystemChatMessagePacket};
use sandstone::protocol_types::datatypes::chat::TextComponent;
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

	/// The chunks that the client has. `None` if the client has no chunks (before join, and after
	/// a Respawn packet).
	pub(crate) chunk_view: Option<ChunkView>,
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
			chunk_view: None,
			pending_teleport: None,
			next_teleport_id: 1,
			keep_alive: KeepAliveState::new(),
			attachments: Attachments::new(),
		}
	}

	pub fn instance(&self) -> InstanceId {
		self.instance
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

	/// Show a system message in the chat.
	/// TODO(plan milestone 3): use the text API.
	pub fn send_message(&self, text: impl Into<String>) {
		self.connection.send(Packet::SystemChatMessage(SystemChatMessagePacket::new(TextComponent::new(text.into()), false)));
	}

	/// Show `reason` to the player and close the connection.
	pub fn kick(&self, reason: impl Into<String>) {
		self.connection.send(Packet::DisconnectPlay(DisconnectPlayPacket::new(TextComponent::new(reason.into()))));
		self.connection.disconnect();
	}
}

/// Where a new player appears. Plugins set it in `Plugin::on_player_pre_join`.
#[derive(Debug, Clone)]
pub struct PlayerSpawn {
	pub instance: InstanceId,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
}

/// A player that finished login and is not in an instance yet. A plugin must select the
/// instance, or the server kicks the player. This is the same as the Minestom
/// `AsyncPlayerConfigurationEvent`.
///
/// TODO(plan milestone 2): change this into the `PlayerPreJoin` event.
#[derive(Debug)]
pub struct PlayerPreJoin {
	pub profile: GameProfile,
	/// The instance for the player. There is no default.
	pub instance: Option<InstanceId>,
	/// The position of the feet. `None` gives the spawn point of the instance.
	pub position: Option<Vec3>,
	/// The look direction (yaw, pitch). `None` gives the yaw of the spawn point and pitch 0.
	pub rotation: Option<(f32, f32)>,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
}

impl PlayerPreJoin {
	pub(crate) fn new(profile: GameProfile, game_mode: GameMode) -> Self {
		Self {
			profile,
			instance: None,
			position: None,
			rotation: None,
			game_mode,
			previous_game_mode: None,
		}
	}

	/// Put the player in `instance`, at its spawn point.
	pub fn set_instance(&mut self, instance: InstanceId) {
		self.instance = Some(instance);
	}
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
