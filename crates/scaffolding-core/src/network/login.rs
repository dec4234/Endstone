//! The Scaffolding login sequence: LOGIN and CONFIGURATION states.
//!
//! The LOGIN state uses the steps of sandstone's `DefaultServerLoginHandler`. With no
//! `Authenticator` in `ctx.login`, the server is in offline mode (`begin_login` with no Mojang
//! check). With an authenticator, Scaffolding does the encryption handshake and gives the server ID
//! hash to the authenticator (see `network::auth`).
//!
//! With proxy forwarding (`ProxyConfig`), the proxy gives the profile and the address of the
//! player (see `network::proxy`), and the authenticator is not used.
//!
//! Before `finish_login`, Scaffolding refuses transfers (if `accepts_transfers` is false), names that
//! are not valid, banned players, players not on the whitelist, duplicate logins, logins when the
//! server is full and logins that a `LoginCheck` refuses, with a Login Disconnect packet.
//!
//! Sandstone handles the CONFIGURATION state. Scaffolding passes the initial Client Information
//! to the game loop as a PLAY packet.

use crate::config::{ForwardingMode, ServerConfig};
use crate::network::ConnectionId;
use crate::network::auth::{Authenticator, LoginAttempt};
use crate::network::connection::SharedState;
use crate::network::proxy;
use log::{debug, info};
use sandstone::mojang_api::generate_server_id;
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::network::server::server_login_impl::{DefaultServerLoginHandler, LoginProfile};
#[cfg(feature = "velocity")]
use sandstone::protocol::packets::LoginPluginRequestPacket;
use sandstone::protocol::packets::packet_parts::ProtocolPropertyElement;
use sandstone::protocol::packets::{ClientInformationPlayPacket, EncryptionRequestPacket, LoginDisconnectPacket, Packet};
use sandstone::protocol_types::datatypes::chat::TextComponent;
#[cfg(feature = "velocity")]
use sandstone::protocol_types::datatypes::var_types::VarInt;
use sandstone::util::encryption::EncryptionError;
use sandstone::util::encryption::rsa::{decrypt_with_private_key, encode_public_key, generate_key_pair, generate_verify_token};
use std::net::SocketAddr;
use std::sync::Arc;
use uuid::Uuid;

pub use sandstone::network::server::server_login_impl::offline_uuid;

/// One property of a player profile. The `textures` property holds the skin.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

impl GameProfile {
	/// The profile that a vanilla offline-mode server gives: the offline UUID and no properties.
	pub fn offline(name: impl Into<String>) -> Self {
		let name = name.into();
		Self {
			uuid: offline_uuid(&name),
			name,
			properties: Vec::new(),
		}
	}

	/// The property with this name, for example `textures`.
	pub fn property(&self, name: &str) -> Option<&ProfileProperty> {
		self.properties.iter().find(|p| p.name == name)
	}
}

fn to_login_profile(profile: &GameProfile) -> LoginProfile {
	LoginProfile {
		uuid: profile.uuid,
		username: profile.name.clone(),
		properties: profile
			.properties
			.iter()
			.map(|p| ProtocolPropertyElement {
				name: p.name.clone(),
				value: p.value.clone(),
				signature: p.signature.clone().into(),
			})
			.collect(),
	}
}

impl From<LoginProfile> for GameProfile {
	fn from(profile: LoginProfile) -> Self {
		Self {
			name: profile.username,
			uuid: profile.uuid,
			properties: profile
				.properties
				.into_iter()
				.map(|p| ProfileProperty {
					name: p.name,
					value: p.value,
					signature: p.signature.into(),
				})
				.collect(),
		}
	}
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

/// The data of the handshake that the login uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handshake {
	/// The server address field. With legacy forwarding, it has the forwarded data.
	pub server_address: String,
	/// True if a Transfer packet of another server sent the client (handshake intent 3).
	pub transfer: bool,
}

/// The result of a login.
pub enum LoginResult {
	/// The player is in the PLAY state. Keep the guard until the connection closes.
	/// `client_information` is the Client Information of the CONFIGURATION state, as a PLAY packet.
	/// `address` is the address of the player: the forwarded address behind a proxy.
	Accepted {
		profile: GameProfile,
		guard: SessionGuard,
		client_information: Option<Box<Packet>>,
		address: SocketAddr,
	},
	/// The server sent a Login Disconnect packet. The log has the reason.
	Refused,
}

/// Check the profile against the bans, the whitelist, the login checks of the plugins, the open
/// sessions and `max_players`. If the player can join, reserve a session for the UUID.
fn admit(shared: &Arc<SharedState>, profile: &GameProfile, address: SocketAddr) -> Result<SessionGuard, String> {
	let config = &shared.config;
	if ServerConfig::list_contains(&config.banned_players, &profile.name, &profile.uuid) {
		return Err("You are banned from this server.".to_string());
	}
	if config.whitelist_enabled && !ServerConfig::list_contains(&config.whitelist, &profile.name, &profile.uuid) {
		return Err("You are not whitelisted on this server.".to_string());
	}
	shared.login.run_checks(profile, address)?;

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
	Ok(SessionGuard {
		shared: shared.clone(),
		uuid: profile.uuid,
	})
}

/// The vanilla check of a player name (`StringUtil.isValidPlayerName`): 1 to 16 characters, and no
/// spaces or control characters.
pub fn is_valid_name(name: &str) -> bool {
	let length = name.chars().count();
	(1..=16).contains(&length) && name.chars().all(|c| c > ' ' && c < '\u{7f}')
}

/// Send a Login Disconnect packet and log the reason.
async fn refuse(conn: &mut CraftConnection, id: ConnectionId, reason: impl Into<String>) -> Result<LoginResult, NetworkError> {
	let reason = reason.into();
	info!("Refused login on connection {id} ({}): {reason}", conn.socket_addr);
	conn.send_packet(LoginDisconnectPacket::new(TextComponent::new(reason).into())).await?;
	Ok(LoginResult::Refused)
}

/// Do the LOGIN and CONFIGURATION states. On `Accepted`, the connection is in the PLAY state. The
/// game loop sends Login (play) and the rest of the join packets (see `game::join`).
pub async fn login(conn: &mut CraftConnection, id: ConnectionId, shared: &Arc<SharedState>, handshake: &Handshake) -> Result<LoginResult, NetworkError> {
	let config = &shared.config;
	let handler = DefaultServerLoginHandler {
		should_authenticate_with_mojang: false,
		compression_threshold: config.compression_threshold,
		server_brand: "scaffolding".into(),
		extra_registry_entries: shared.damage_types.registry_entries(),
		..Default::default()
	};

	if handshake.transfer && !config.accepts_transfers {
		return refuse(conn, id, "Transfers are disabled").await;
	}

	// Login Start, encryption or forwarding, and the account check. Nothing lets the player in yet.
	let (profile, address) = match config.proxy.forwarding {
		ForwardingMode::Legacy => {
			let username = receive_login_start(conn).await?;
			match proxy::parse_legacy(&handshake.server_address, &username) {
				Ok(forwarded) => (forwarded.profile, SocketAddr::new(forwarded.address, conn.socket_addr.port())),
				Err(e) => {
					info!("No legacy forwarding data on connection {id}: {e}");
					return refuse(conn, id, "If you wish to use IP forwarding, please enable it in your BungeeCord config as well!").await;
				}
			}
		}
		ForwardingMode::Velocity => {
			receive_login_start(conn).await?;
			match velocity_forwarding(conn, config.proxy.velocity_secret.as_bytes()).await? {
				Ok(forwarded) => (forwarded.profile, SocketAddr::new(forwarded.address, conn.socket_addr.port())),
				Err(e) => {
					info!("Velocity forwarding failed on connection {id}: {e}");
					return refuse(conn, id, "This server requires you to connect with Velocity.").await;
				}
			}
		}
		ForwardingMode::None => match shared.login.authenticator() {
			None => (GameProfile::from(handler.begin_login(conn).await?), conn.socket_addr),
			Some(authenticator) => match authenticate(conn, authenticator.as_ref(), conn.socket_addr).await? {
				Ok(profile) => (profile, conn.socket_addr),
				Err(reason) => return refuse(conn, id, reason).await,
			},
		},
	};
	if !is_valid_name(&profile.name) {
		return refuse(conn, id, "Invalid characters in username").await;
	}

	let guard = match admit(shared, &profile, address) {
		Ok(guard) => guard,
		Err(reason) => {
			info!("Refused login of {} ({}) on connection {id}: {reason}", profile.name, profile.uuid);
			conn.send_packet(LoginDisconnectPacket::new(TextComponent::new(reason).into())).await?;
			return Ok(LoginResult::Refused);
		}
	};

	let profile = shared.login.run_filters(profile).await;

	handler.finish_login(conn, &to_login_profile(&profile)).await?;
	debug!("Connection {id} is in the configuration state");

	let client_information = handler.handle_configuration(conn).await?.map(|packet| {
		Box::new(Packet::ClientInformationPlay(ClientInformationPlayPacket::new(
			packet.locale,
			packet.view_distance,
			packet.chat_mode,
			packet.chat_colors,
			packet.displayed_skin_parts,
			packet.main_hand,
			packet.enable_text_filtering,
			packet.allow_server_listing,
			packet.particle_status,
		)))
	});

	Ok(LoginResult::Accepted {
		profile,
		guard,
		client_information,
		address,
	})
}

/// Receive Login Start and give the name in it.
async fn receive_login_start(conn: &mut CraftConnection) -> Result<String, NetworkError> {
	match conn.receive_packet().await? {
		Packet::LoginStart(packet) => Ok(packet.username),
		other => Err(NetworkError::ExpectedDifferentPacket(format!("Expected login start packet, got {other:?}"))),
	}
}

/// Ask the proxy for the Velocity forwarding data and check it. The outer error is a network
/// error; the inner error is a refusal.
#[cfg(feature = "velocity")]
async fn velocity_forwarding(conn: &mut CraftConnection, secret: &[u8]) -> Result<Result<proxy::Forwarded, String>, NetworkError> {
	if secret.is_empty() {
		return Ok(Err("proxy.velocity_secret is empty in the server config".to_string()));
	}
	// Any ID works. The client sends it back.
	let message_id = VarInt(rand_id());
	conn.send_packet(Packet::LoginPluginRequest(LoginPluginRequestPacket {
		message_id,
		channel: proxy::VELOCITY_CHANNEL.parse()?,
		data: proxy::velocity_request_data(),
	}))
	.await?;
	let response = match conn.receive_packet().await? {
		Packet::LoginPluginResponse(packet) => packet.response,
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected login plugin response packet, got {other:?}"))),
	};
	if response.message_id != message_id {
		return Ok(Err(format!("the response has message ID {}, not {}", response.message_id.0, message_id.0)));
	}
	match (response.success, response.data) {
		(true, Some(data)) => Ok(proxy::parse_velocity(secret, &data)),
		// A vanilla client does not know the channel, so it connected directly.
		_ => Ok(Err("the client did not answer the forwarding request (no proxy)".to_string())),
	}
}

/// Without the `velocity` feature, the server cannot check the Velocity data, so it refuses the
/// login.
#[cfg(not(feature = "velocity"))]
async fn velocity_forwarding(_: &mut CraftConnection, _: &[u8]) -> Result<Result<proxy::Forwarded, String>, NetworkError> {
	Ok(Err("Scaffolding was built without the `velocity` feature, so Velocity forwarding is not available".to_string()))
}

/// A message ID for a login plugin request. It does not need to be secret.
#[cfg(feature = "velocity")]
fn rand_id() -> i32 {
	(Uuid::new_v4().as_u128() as i32) & i32::MAX
}

/// Login Start and the encryption handshake that tells the client to post a join to the Mojang
/// session server, then the authenticator. The outer error is a network error; the inner error
/// is a refusal.
async fn authenticate(conn: &mut CraftConnection, authenticator: &dyn Authenticator, address: SocketAddr) -> Result<Result<GameProfile, String>, NetworkError> {
	let username = match conn.receive_packet().await? {
		Packet::LoginStart(packet) => packet.username,
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected login start packet, got {other:?}"))),
	};

	let pair = generate_key_pair()?;
	let public_key = encode_public_key(pair.as_public_key())?;
	let verify_token = generate_verify_token();
	conn.send_packet(Packet::EncryptionRequest(EncryptionRequestPacket {
		server_id: String::new(),
		public_key: public_key.clone().into(),
		verify_token: verify_token.to_vec().into(),
		should_authenticate_with_mojang: true,
	}))
	.await?;

	let response = match conn.receive_packet().await? {
		Packet::EncryptionResponse(packet) => packet,
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected encryption response packet, got {other:?}"))),
	};
	let shared_secret = decrypt_with_private_key(&pair, response.shared_secret.slice())?;
	let token = decrypt_with_private_key(&pair, response.verify_token.slice())?;
	if token != verify_token {
		return Err(NetworkError::EncryptionError(EncryptionError::MismatchedVerifyToken {
			expected: verify_token.to_vec(),
			actual: token,
		}));
	}
	conn.set_shared_secret(&shared_secret)?;

	let server_id = generate_server_id("", &public_key, &shared_secret);
	debug!("Authenticating {username} ({address})");
	Ok(authenticator
		.authenticate(LoginAttempt {
			username,
			address,
			server_id,
		})
		.await)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn offline_uuid_matches_vanilla() {
		// Java: UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))
		assert_eq!(offline_uuid("Notch").to_string(), "b50ad385-829d-3141-a216-7e7d7539ba7f");
	}

	const ADDRESS: SocketAddr = SocketAddr::V4(std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 1));

	fn profile(name: &str) -> GameProfile {
		GameProfile {
			name: name.to_string(),
			uuid: offline_uuid(name),
			properties: Vec::new(),
		}
	}

	fn shared(config: ServerConfig) -> Arc<SharedState> {
		Arc::new(SharedState::new(config))
	}

	#[test]
	fn refuses_banned_by_name_or_uuid() {
		let shared = shared(ServerConfig {
			banned_players: vec!["alice".into(), offline_uuid("Bob").to_string()],
			..Default::default()
		});
		assert!(admit(&shared, &profile("Alice"), ADDRESS).unwrap_err().contains("banned"));
		assert!(admit(&shared, &profile("Bob"), ADDRESS).unwrap_err().contains("banned"));
		assert!(admit(&shared, &profile("Carol"), ADDRESS).is_ok());
	}

	#[test]
	fn whitelist() {
		let shared = shared(ServerConfig {
			whitelist_enabled: true,
			whitelist: vec!["Alice".into()],
			..Default::default()
		});
		assert!(admit(&shared, &profile("Alice"), ADDRESS).is_ok());
		assert!(admit(&shared, &profile("Bob"), ADDRESS).unwrap_err().contains("whitelisted"));
	}

	#[test]
	fn valid_names() {
		assert!(is_valid_name("Notch"));
		assert!(is_valid_name("a_b-c.d"));
		assert!(is_valid_name("ABCDEFGHIJKLMNOP"));
		assert!(!is_valid_name(""));
		assert!(!is_valid_name("ABCDEFGHIJKLMNOPQ"));
		assert!(!is_valid_name("has space"));
		assert!(!is_valid_name("bad\u{0}name"));
		assert!(!is_valid_name("é"));
	}

	#[test]
	fn duplicate_and_full() {
		let shared = shared(ServerConfig {
			max_players: 1,
			..Default::default()
		});
		let guard = admit(&shared, &profile("Alice"), ADDRESS).unwrap();
		assert!(admit(&shared, &profile("Alice"), ADDRESS).unwrap_err().contains("already connected"));
		assert!(admit(&shared, &profile("Bob"), ADDRESS).unwrap_err().contains("full"));
		drop(guard);
		assert!(admit(&shared, &profile("Bob"), ADDRESS).is_ok());
	}
}
