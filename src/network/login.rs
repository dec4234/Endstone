//! The Endstone login sequence: LOGIN and CONFIGURATION states, then the first PLAY packets.
//!
//! This is a copy of sandstone's `DefaultServerLoginHandler` with these changes:
//! - It returns the player's `GameProfile` (name, UUID, skin properties).
//! - It uses the Mojang UUID in online mode and the offline UUID in offline mode.
//! - It refuses banned players, players not on the whitelist, duplicate logins and logins when
//!   the server is full, with a Login Disconnect packet.

use crate::config::ServerConfig;
use crate::network::ConnectionId;
use crate::network::connection::SharedState;
use log::{debug, info};
use md5::{Digest, Md5};
use sandstone::game::player::{PlayerGamemode, PreviousGamemode};
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::network::server::server_handler_impl::DefaultServerEncryptionHandler;
use sandstone::network::server::server_handler_trait::ServerEncryptionHandler;
use sandstone::protocol::game::info::registry::registry_generator;
use sandstone::protocol::game::info::registry::vanilla_registries::{VANILLA_TAGS, VANILLA_VERSION};
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::packets::packet_parts::player::TeleportFlags;
use sandstone::protocol::packets::packet_parts::{ProtocolPropertyElement, ResourcePackEntry, Tag};
use sandstone::protocol::packets::{
	ClientboundKnownPacksPacket, ClientboundPluginMessagePacket, FinishConfigurationPacket, LoginDisconnectPacket, LoginInfoPacket, LoginSuccessPacket, Packet,
	SetCompressionPacket, SyncPlayerPositionPacket, UpdateTagsPacket,
};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use sandstone::protocol::serialization::{McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use sandstone::protocol_types::datatypes::internal_types::Mapping;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::sync::Arc;
use uuid::Uuid;

/// Every damage type tag in the vanilla 26.3 data pack. The client fails Finish Configuration if
/// one is missing.
const VANILLA_DAMAGE_TYPE_TAGS: [&str; 36] = [
	"always_hurts_ender_dragons",
	"always_kills_armor_stands",
	"always_most_significant_fall",
	"always_triggers_silverfish",
	"avoids_guardian_thorns",
	"burn_from_stepping",
	"burns_armor_stands",
	"bypasses_armor",
	"bypasses_cooldown",
	"bypasses_effects",
	"bypasses_enchantments",
	"bypasses_invulnerability",
	"bypasses_resistance",
	"bypasses_shield",
	"bypasses_wolf_armor",
	"can_break_armor_stand",
	"damages_helmet",
	"ignites_armor_stands",
	"is_drowning",
	"is_explosion",
	"is_fall",
	"is_fire",
	"is_freezing",
	"is_lightning",
	"is_player_attack",
	"is_projectile",
	"mace_smash",
	"no_anger",
	"no_impact",
	"no_knockback",
	"no_wolf_retaliation",
	"panic_causes",
	"panic_environmental_causes",
	"sulfur_cube_with_block_immune_to",
	"witch_resistant_to",
	"wither_immune_to",
];

/// One property of a player profile. The `textures` property holds the skin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileProperty {
	pub name: String,
	pub value: String,
	/// Mojang's signature. Only online mode gives a signature.
	pub signature: Option<String>,
}

/// The identity of a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfile {
	pub name: String,
	pub uuid: Uuid,
	pub properties: Vec<ProfileProperty>,
}

/// The UUID that vanilla gives a player in offline mode: a v3 UUID of `OfflinePlayer:<name>`.
pub fn offline_uuid(name: &str) -> Uuid {
	let hash: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
	uuid::Builder::from_md5_bytes(hash).into_uuid()
}

/// Holds a player's UUID in `SharedState::sessions` while the connection is open. Drop removes it.
pub struct SessionGuard {
	shared: Arc<SharedState>,
	uuid: Uuid,
}

impl std::fmt::Debug for SessionGuard {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("SessionGuard").field("uuid", &self.uuid).finish()
	}
}

impl Drop for SessionGuard {
	fn drop(&mut self) {
		self.shared.sessions.lock().unwrap().remove(&self.uuid);
	}
}

/// The result of a login.
pub enum LoginResult {
	/// The player is in the PLAY state. Keep the guard until the connection closes.
	Accepted { profile: GameProfile, guard: SessionGuard },
	/// The server sent a Login Disconnect packet. The log has the reason.
	Refused,
}

/// Check the profile against the bans, the whitelist, the open sessions and `max_players`.
/// If the player can join, reserve a session for the UUID.
fn admit(shared: &Arc<SharedState>, profile: &GameProfile) -> Result<SessionGuard, String> {
	let config = &shared.config;
	if ServerConfig::list_contains(&config.banned_players, &profile.name, &profile.uuid) {
		return Err("You are banned from this server.".to_string());
	}
	if config.whitelist_enabled && !ServerConfig::list_contains(&config.whitelist, &profile.name, &profile.uuid) {
		return Err("You are not whitelisted on this server.".to_string());
	}

	// One lock for the duplicate check and the full check, so two logins at the same time
	// cannot both get the last slot or the same UUID.
	let mut sessions = shared.sessions.lock().unwrap();
	if sessions.contains(&profile.uuid) {
		return Err("You are already connected to this server.".to_string());
	}
	if sessions.len() >= config.max_players.max(0) as usize {
		return Err("The server is full.".to_string());
	}
	sessions.insert(profile.uuid);
	Ok(SessionGuard { shared: shared.clone(), uuid: profile.uuid })
}

/// Do the full login sequence. On `Accepted`, the connection is in the PLAY state and the client
/// has the Login (play) and Synchronize Player Position packets.
pub async fn login(conn: &mut CraftConnection, id: ConnectionId, shared: &Arc<SharedState>) -> Result<LoginResult, NetworkError> {
	let config = &shared.config;
	debug!("Beginning login sequence for {conn}");

	let username = match conn.receive_packet().await? {
		Packet::LoginStart(packet) => packet.username,
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected login start packet, got {other:?}"))),
	};

	let joined = DefaultServerEncryptionHandler::handle_encryption(conn, config.online_mode, username.clone(), None).await?;
	let profile = match joined {
		Some(response) => GameProfile {
			uuid: Uuid::parse_str(&response.id)
				.map_err(|e| NetworkError::ExpectedDifferentPacket(format!("Mojang sent an invalid UUID {:?}: {e}", response.id)))?,
			name: response.name,
			properties: response
				.properties
				.into_iter()
				.map(|p| ProfileProperty { name: p.name, value: p.value, signature: p.signature })
				.collect(),
		},
		None => GameProfile { uuid: offline_uuid(&username), name: username, properties: Vec::new() },
	};

	let guard = match admit(shared, &profile) {
		Ok(guard) => guard,
		Err(reason) => {
			info!("Refused login of {} ({}) on connection {id}: {reason}", profile.name, profile.uuid);
			conn.send_packet(Packet::LoginDisconnect(LoginDisconnectPacket::new(TextComponent::new(reason).into()))).await?;
			return Ok(LoginResult::Refused);
		}
	};

	if let Some(threshold) = config.compression_threshold {
		conn.send_packet(Packet::SetCompression(SetCompressionPacket::new(VarInt(threshold)))).await?;
		conn.enable_compression(Some(threshold as u32));
	}

	let properties = profile
		.properties
		.iter()
		.map(|p| ProtocolPropertyElement {
			name: p.name.clone(),
			value: p.value.clone(),
			signature: PrefixedOptional::new(p.signature.clone()),
		})
		.collect();
	// TODO(sandstone): LoginSuccessPacket has an extra `session_id` field that is not in the protocol.
	conn.send_packet(Packet::LoginSuccess(LoginSuccessPacket::new(profile.uuid, profile.name.clone(), PrefixedArray::new(properties), profile.uuid)))
		.await?;

	match conn.receive_packet().await? {
		Packet::LoginAcknowledged(..) => conn.change_state(PacketState::CONFIGURATION),
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected login acknowledged packet, got {other:?}"))),
	}

	configure(conn).await?;
	enter_play(conn, id, config).await?;

	Ok(LoginResult::Accepted { profile, guard })
}

/// The CONFIGURATION state: brand, known packs, registries, tags.
async fn configure(conn: &mut CraftConnection) -> Result<(), NetworkError> {
	let mut serializer = McSerializer::new();
	"endstone".to_string().mc_serialize(&mut serializer)?;
	conn.send_packet(Packet::ClientboundPluginMessage(ClientboundPluginMessagePacket {
		channel: "minecraft:brand".to_string(),
		data: serializer.output,
	}))
	.await?;

	let core_pack = ResourcePackEntry {
		namespace: "minecraft".to_string(),
		id: "core".to_string(),
		version: VANILLA_VERSION.to_string(),
	};
	conn.send_packet(Packet::ClientboundKnownPacks(ClientboundKnownPacksPacket::new(PrefixedArray::new(vec![core_pack.clone()]))))
		.await?;

	let client_has_core_pack = loop {
		match conn.receive_packet().await? {
			// Optional packets that can come before the known packs.
			Packet::ServerboundPluginMessage(..) | Packet::ClientInformation(..) => {}
			Packet::ServerboundKnownPacks(packet) => break packet.entries.slice().contains(&core_pack),
			other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected serverbound known packs packet, got {other:?}"))),
		}
	};

	// With the core pack, send only the vanilla entry IDs and the client uses its own data.
	// Without it, send the minimal registries with full data.
	let registries = if client_has_core_pack { registry_generator::vanilla_known_pack() } else { registry_generator::default() };
	for packet in registries {
		conn.send_packet(packet).await?;
	}

	// Tags never come from a known pack, so the client always needs them in full.
	let tags = if client_has_core_pack {
		VANILLA_TAGS
			.iter()
			.map(|(registry, tags)| Mapping {
				key: registry.to_string(),
				value: PrefixedArray::new(
					tags.iter()
						.map(|(tag, ids)| Tag {
							identifier: tag.to_string(),
							entries: PrefixedArray::new(ids.iter().map(|id| VarInt(*id)).collect()),
						})
						.collect(),
				),
			})
			.collect()
	} else {
		// The minimum tags that registry_generator::default() needs.
		let tag = |identifier: &str, entries: Vec<VarInt>| Tag { identifier: identifier.to_string(), entries: PrefixedArray::new(entries) };
		vec![
			Mapping {
				key: "minecraft:timeline".to_string(),
				value: PrefixedArray::new(vec![tag("minecraft:in_overworld", vec![VarInt(0), VarInt(2)])]),
			},
			Mapping {
				key: "minecraft:block".to_string(),
				value: PrefixedArray::new(vec![tag("minecraft:infiniburn_overworld", vec![])]),
			},
			Mapping {
				key: "minecraft:damage_type".to_string(),
				value: PrefixedArray::new(VANILLA_DAMAGE_TYPE_TAGS.iter().map(|name| tag(&format!("minecraft:{name}"), vec![])).collect()),
			},
		]
	};
	conn.send_packet(Packet::UpdateTags(UpdateTagsPacket::new(PrefixedArray::new(tags)))).await?;

	conn.send_packet(Packet::FinishConfiguration(FinishConfigurationPacket::new())).await?;
	match conn.receive_packet().await? {
		Packet::AcknowledgeFinishConfiguration(..) => {}
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected acknowledge finish configuration packet, got {other:?}"))),
	}
	conn.change_state(PacketState::PLAY);
	Ok(())
}

/// Send Login (play) and the first Synchronize Player Position.
///
/// This does not wait for Confirm Teleportation. The client can send other PLAY packets first, and
/// the play loop reads all of them.
async fn enter_play(conn: &mut CraftConnection, id: ConnectionId, config: &ServerConfig) -> Result<(), NetworkError> {
	conn.send_packet(Packet::LoginInfo(LoginInfoPacket::new(
		// The client treats entity ID 0 as "not assigned" and crashes, so start at 1.
		// TODO(plan step 6): use an entity ID allocator.
		id.0 as i32 + 1,
		false,
		PrefixedArray::new(vec!["minecraft:overworld".to_string(), "minecraft:the_nether".to_string(), "minecraft:the_end".to_string()]),
		config.max_players.into(),
		config.view_distance.into(),
		config.simulation_distance.into(),
		false,
		true,
		false,
		VarInt(0),
		"minecraft:overworld".to_string(),
		0,
		PlayerGamemode::SURVIVAL,
		PreviousGamemode(PlayerGamemode::UNDEFINED),
		false,
		true,
		false,
		None,
		None,
		VarInt(0),
		VarInt(63),
		config.online_mode,
		false,
	)))
	.await?;

	conn.send_packet(Packet::SyncPlayerPosition(SyncPlayerPositionPacket::new(VarInt(2), 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, TeleportFlags::default())))
		.await?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn offline_uuid_matches_vanilla() {
		// Java: UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))
		assert_eq!(offline_uuid("Notch").to_string(), "b50ad385-829d-3141-a216-7e7d7539ba7f");
	}

	fn profile(name: &str) -> GameProfile {
		GameProfile { name: name.to_string(), uuid: offline_uuid(name), properties: Vec::new() }
	}

	fn shared(config: ServerConfig) -> Arc<SharedState> {
		Arc::new(SharedState::new(config))
	}

	#[test]
	fn refuses_banned_by_name_or_uuid() {
		let shared = shared(ServerConfig { banned_players: vec!["alice".into(), offline_uuid("Bob").to_string()], ..Default::default() });
		assert!(admit(&shared, &profile("Alice")).unwrap_err().contains("banned"));
		assert!(admit(&shared, &profile("Bob")).unwrap_err().contains("banned"));
		assert!(admit(&shared, &profile("Carol")).is_ok());
	}

	#[test]
	fn whitelist() {
		let shared = shared(ServerConfig { whitelist_enabled: true, whitelist: vec!["Alice".into()], ..Default::default() });
		assert!(admit(&shared, &profile("Alice")).is_ok());
		assert!(admit(&shared, &profile("Bob")).unwrap_err().contains("whitelisted"));
	}

	#[test]
	fn duplicate_and_full() {
		let shared = shared(ServerConfig { max_players: 1, ..Default::default() });
		let guard = admit(&shared, &profile("Alice")).unwrap();
		assert!(admit(&shared, &profile("Alice")).unwrap_err().contains("already connected"));
		assert!(admit(&shared, &profile("Bob")).unwrap_err().contains("full"));
		// Drop frees the session.
		drop(guard);
		assert!(admit(&shared, &profile("Bob")).is_ok());
	}
}
