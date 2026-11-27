//! Server-side player state.

use crate::network::ConnectionHandle;
use crate::network::login::{GameProfile, ProfileProperty};
use sandstone::protocol::packets::{DisconnectPlayPacket, Packet};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use std::time::Instant;
use uuid::Uuid;

pub struct Player {
	pub connection: ConnectionHandle,
	pub name: String,
	/// The Mojang UUID in online mode, or the offline UUID in offline mode.
	pub uuid: Uuid,
	/// Profile properties from login. The `textures` property holds the skin.
	#[allow(dead_code)] // TODO(plan step 6): send in Player Info Update.
	pub properties: Vec<ProfileProperty>,
	// TODO(plan step 4): position, rotation, gamemode, inventory, loaded chunks.
	pub keep_alive: KeepAliveState,
}

impl Player {
	pub fn new(connection: ConnectionHandle, profile: GameProfile) -> Self {
		Self { connection, name: profile.name, uuid: profile.uuid, properties: profile.properties, keep_alive: KeepAliveState::new() }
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
		Self { pending: None, last_sent: Instant::now(), next_id: 1 }
	}
}
