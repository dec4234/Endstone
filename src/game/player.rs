//! Server-side player state.

use crate::game::gamemode::GameMode;
use crate::network::ConnectionHandle;
use crate::network::login::{GameProfile, ProfileProperty};
use crate::storage::player_data::PlayerData;
use crate::world::dimension::DimensionKey;
use sandstone::protocol::packets::packet_parts::player::TeleportFlags;
use sandstone::protocol::packets::{DisconnectPlayPacket, Packet, SyncPlayerPositionPacket};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

impl Vec3 {
	pub fn is_finite(&self) -> bool {
		self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
	}
}

pub struct Player {
	pub connection: ConnectionHandle,
	pub entity_id: i32,
	pub name: String,
	/// The Mojang UUID in online mode, or the offline UUID in offline mode.
	pub uuid: Uuid,
	/// Profile properties from login. The `textures` property holds the skin.
	#[allow(dead_code)] // TODO(plan step 6): send in Player Info Update.
	pub properties: Vec<ProfileProperty>,

	pub dimension: DimensionKey,
	/// The position of the feet.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,

	/// The ID of the last Synchronize Player Position that the client did not confirm. Vanilla
	/// ignores movement packets until the client confirms the teleport.
	pub pending_teleport: Option<i32>,
	next_teleport_id: i32,
	pub keep_alive: KeepAliveState,
}

impl Player {
	pub fn new(connection: ConnectionHandle, entity_id: i32, profile: GameProfile, data: PlayerData) -> Self {
		Self {
			connection,
			entity_id,
			name: profile.name,
			uuid: profile.uuid,
			properties: profile.properties,
			dimension: data.dimension,
			position: data.position,
			yaw: data.yaw,
			pitch: data.pitch,
			on_ground: data.on_ground,
			game_mode: data.game_mode,
			previous_game_mode: data.previous_game_mode,
			pending_teleport: None,
			next_teleport_id: 1,
			keep_alive: KeepAliveState::new(),
		}
	}

	/// The state to save in the player data file.
	pub fn data(&self) -> PlayerData {
		PlayerData {
			dimension: self.dimension.clone(),
			position: self.position,
			yaw: self.yaw,
			pitch: self.pitch,
			on_ground: self.on_ground,
			game_mode: self.game_mode,
			previous_game_mode: self.previous_game_mode,
		}
	}

	/// Move the player in the current dimension. The client must confirm it.
	///
	/// TODO(plan step 4): send new chunks if the player moves to a different chunk. A move to a
	/// different dimension needs the Respawn packet.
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

	/// Show `reason` to the player and close the connection.
	pub fn kick(&self, reason: impl Into<String>) {
		self.connection.send(Packet::DisconnectPlay(DisconnectPlayPacket::new(TextComponent::new(reason.into()))));
		self.connection.disconnect();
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
