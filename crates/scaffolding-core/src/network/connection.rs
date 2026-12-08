//! The task for one client connection: handshake, status or login, then the PLAY packet loop.

use crate::config::ServerConfig;
use crate::entity::damage::DamageTypes;
use crate::network::auth::LoginHooks;
use crate::network::guard::{PacketGuard, Verdict};
use crate::network::login::{Handshake, LoginResult, login};
use crate::network::stats::{BatchTypes, ConnectionStats};
use crate::network::{ConnectionHandle, ConnectionId, Frame, Inbound, Outbound};
use log::{debug, error, info};
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::network::server::server_handler_impl::{DefaultServerPingHandler, DefaultServerStatusHandler};
use sandstone::network::server::server_handler_trait::ServerStatusHandler;
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::packets::packet_parts::status::StatusResponseSpec;
use sandstone::protocol::packets::{DisconnectPlayPacket, Packet, StatusResponsePacket};
use sandstone::protocol::serialization::serializer_error::SerializingErr;
use sandstone::protocol_types::datatypes::chat::TextComponent;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use uuid::Uuid;

/// Data that all connection tasks share.
pub struct SharedState {
	pub config: ServerConfig,
	/// The number of players in the PLAY state. The server list shows this number.
	pub online_players: AtomicUsize,
	/// The UUIDs of all players that passed the login checks and are still connected. The login
	/// uses it to refuse duplicate logins and to enforce `max_players`.
	pub sessions: Mutex<HashSet<Uuid>>,
	/// The login hooks of the plugins. The game loop has the same hooks in `ctx.login`.
	pub login: LoginHooks,
	/// The damage types. The configuration phase sends the custom types. The game loop has the
	/// same registry in `ctx.damage_types`.
	pub damage_types: DamageTypes,
	/// The network counters and the numbers of the last tick. The game loop and the timings have
	/// the same counters.
	pub stats: Arc<crate::game::metrics::ServerStats>,
	/// The player and plugin names for the query server.
	#[cfg(feature = "rcon")]
	pub(crate) query: crate::rcon::QueryInfo,
}

impl SharedState {
	pub fn new(config: ServerConfig) -> Self {
		Self {
			config,
			online_players: AtomicUsize::new(0),
			sessions: Mutex::new(HashSet::new()),
			login: LoginHooks::default(),
			damage_types: DamageTypes::default(),
			stats: Default::default(),
			#[cfg(feature = "rcon")]
			query: Default::default(),
		}
	}
}

/// A logged-in client, ready for the PLAY state.
struct Accepted {
	profile: crate::network::login::GameProfile,
	guard: crate::network::login::SessionGuard,
	client_information: Option<Box<Packet>>,
	address: SocketAddr,
	transferred: bool,
}

pub async fn handle_connection(mut conn: CraftConnection, id: ConnectionId, shared: Arc<SharedState>, game_tx: mpsc::UnboundedSender<Inbound>) -> Result<(), NetworkError> {
	conn.set_max_packet_size(shared.config.limits.max_packet_size);

	// A client that does not finish the login in time uses no more resources.
	let timeout = Duration::from_secs(shared.config.limits.login_timeout_secs.max(1));
	let accepted = match tokio::time::timeout(timeout, before_play(&mut conn, id, &shared)).await {
		Ok(result) => result?,
		Err(_) => {
			debug!("Connection {id} ({}) did not finish the login in {timeout:?}", conn.socket_addr);
			conn.close().await;
			return Ok(());
		}
	};
	let Some(Accepted {
		profile,
		guard: _guard,
		client_information,
		address,
		transferred,
	}) = accepted
	else {
		return Ok(());
	};
	info!("Connection {id} ({address}) logged in as {} ({})", profile.name, profile.uuid);

	let (out_tx, out_rx) = mpsc::unbounded_channel();
	let handle = ConnectionHandle::new(id, out_tx)
		.with_address(address)
		.with_transferred(transferred)
		// The same conversion as the login handler of sandstone.
		.with_compression(shared.config.compression_threshold.map(|t| t as u32));
	let stats = handle.shared_stats();
	shared.stats.count_connection();
	if game_tx
		.send(Inbound::Joined {
			handle,
			profile,
		})
		.is_err()
	{
		conn.close().await;
		return Ok(());
	}
	if let Some(packet) = client_information {
		stats.count_in();
		let _ = game_tx.send(Inbound::Packet {
			id,
			packet: *packet,
		});
	}

	// The guard keeps the player's session until this function returns.
	let result = play_loop(conn, id, &shared, &stats, &game_tx, out_rx).await;
	let _ = game_tx.send(Inbound::Left {
		id,
	});
	result
}

/// The handshake, then the status or the login. `None` if the connection is done (a status
/// request, or a refused login).
async fn before_play(conn: &mut CraftConnection, id: ConnectionId, shared: &Arc<SharedState>) -> Result<Option<Accepted>, NetworkError> {
	let handshake = handshake(conn).await?;

	if conn.packet_state == PacketState::STATUS {
		let mut spec = StatusResponseSpec::new(ProtocolVerison::latest(), shared.config.motd.clone());
		spec.set_player_info(shared.config.max_players, shared.online_players.load(Ordering::Relaxed) as i32, vec![]);
		return match DefaultServerStatusHandler::handle_status(conn, StatusResponsePacket::new(spec), DefaultServerPingHandler).await {
			// A client can close the connection after the status response and not send a ping.
			Err(NetworkError::NoDataReceived) => Ok(None),
			Err(NetworkError::IOError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
			result => result.map(|()| None),
		};
	}

	match login(conn, id, shared, &handshake).await? {
		LoginResult::Accepted {
			profile,
			guard,
			client_information,
			address,
		} => Ok(Some(Accepted {
			profile,
			guard,
			client_information,
			address,
			transferred: handshake.transfer,
		})),
		LoginResult::Refused => {
			conn.close().await;
			Ok(None)
		}
	}
}

/// Receive the handshake and change to the STATUS or the LOGIN state. A transfer (intent 3) uses
/// the LOGIN state.
async fn handshake(conn: &mut CraftConnection) -> Result<Handshake, NetworkError> {
	let packet = match conn.receive_packet().await? {
		Packet::Handshaking(packet) => packet,
		other => return Err(NetworkError::ExpectedDifferentPacket(format!("Expected handshake packet, got {other:?}"))),
	};
	let (state, transfer) = match packet.next_state.0 {
		1 => (PacketState::STATUS, false),
		2 => (PacketState::LOGIN, false),
		3 => (PacketState::LOGIN, true),
		n => return Err(NetworkError::InvalidNextState(format!("Invalid next state {n} in the handshake"))),
	};
	conn.change_state(state);
	conn.protocol_version = Some(packet.protocol_version);
	Ok(Handshake {
		server_address: packet.server_address,
		transfer,
	})
}

/// How the read side of the play loop ended.
enum End {
	/// The client or the game loop closed the connection.
	Closed,
	/// The client broke a limit. Send this reason, then close.
	Kick(String),
}

/// Move packets between the socket and the game loop until either side closes.
///
/// The connection is split, so a slow send does not stop the reads and a large receive does not
/// stop the sends. The read half is cancel safe, so the read loop can stop at any point.
///
/// Each received packet goes through the `PacketGuard` first. A packet that sandstone cannot read
/// is dropped (its frame was read in full, so the next packet is good). A client that sends too
/// many packets, too many bad packets or a packet that is too large is kicked.
async fn play_loop(
	conn: CraftConnection,
	id: ConnectionId,
	shared: &SharedState,
	stats: &ConnectionStats,
	game_tx: &mpsc::UnboundedSender<Inbound>,
	mut out_rx: mpsc::UnboundedReceiver<Outbound>,
) -> Result<(), NetworkError> {
	let (mut reader, mut writer) = conn.into_split();
	let mut guard = PacketGuard::new(shared.config.limits.clone(), Instant::now());

	let read = async {
		loop {
			let received = reader.receive_packet().await;
			let now = Instant::now();
			match received {
				Ok(packet) => match guard.check(now, &packet) {
					Verdict::Accept => {
						shared.stats.count_received();
						stats.count_in();
						if game_tx
							.send(Inbound::Packet {
								id,
								packet,
							})
							.is_err()
						{
							return Ok(End::Closed);
						}
					}
					Verdict::Drop(reason) => debug!("Dropped a packet from connection {id}: {reason}"),
					Verdict::Kick(reason) => return Ok(End::Kick(reason)),
				},
				// The length prefix was bad, so the next frame cannot be found.
				Err(NetworkError::SerializingErr(SerializingErr::VarTypeTooLong(_))) => return Ok(End::Kick("Bad packet length".to_string())),
				// The frame was read in full, so only this packet is lost.
				Err(NetworkError::SerializingErr(e)) => {
					debug!("Connection {id} sent a packet that the server cannot read: {e}");
					if let Err(reason) = guard.count_invalid(now) {
						return Ok(End::Kick(reason));
					}
				}
				Err(NetworkError::PacketTooLarge) => return Ok(End::Kick("Packet too large".to_string())),
				Err(NetworkError::BadCompression(e)) => {
					debug!("Connection {id} sent a bad compressed packet: {e}");
					return Ok(End::Kick("Badly compressed packet".to_string()));
				}
				Err(NetworkError::NoDataReceived) => {
					debug!("Connection {id} closed by client");
					return Ok(End::Closed);
				}
				Err(e) => return Err(e),
			}
		}
	};
	let network = &shared.config.network;
	let max_batch = if network.batch_packets {
		network.max_batch_bytes
	} else {
		0
	};
	let write = async {
		let mut batch = Vec::new();
		let mut types = BatchTypes::default();
		let mut closing = false;
		while !closing {
			// Wait for one message, then take the messages that are ready, up to the batch limit.
			let Some(mut message) = out_rx.recv().await else { break };
			let mut packets = 0;
			let mut encode = Duration::ZERO;
			loop {
				match message {
					Outbound::Packet(packet) => {
						let started = Instant::now();
						let frame = Frame::encode(&packet, writer.compression_threshold)?;
						encode += started.elapsed();
						batch.extend_from_slice(frame.bytes());
						types.add(frame.packet_id(), frame.len() as u64);
						packets += 1;
					}
					Outbound::Frame(frame) => {
						if frame.compression() != writer.compression_threshold {
							// The stream would be broken after this frame.
							error!("Connection {id} got a frame for another compression threshold");
							closing = true;
							break;
						}
						batch.extend_from_slice(frame.bytes());
						types.add(frame.packet_id(), frame.len() as u64);
						packets += 1;
					}
					Outbound::Disconnect => {
						closing = true;
						break;
					}
				}
				if batch.len() >= max_batch {
					break;
				}
				match out_rx.try_recv() {
					Ok(next) => message = next,
					Err(_) => break,
				}
			}
			if !batch.is_empty() {
				// The writer encrypts the batch as one stream, the same as separate frames.
				let started = Instant::now();
				writer.send_frame(&batch).await?;
				shared.stats.count_times(encode, started.elapsed());
				shared.stats.count_write(packets, batch.len() as u64);
				stats.count_write(packets, batch.len() as u64);
				types.flush(shared.stats.sent_type_counters());
				batch.clear();
				// A large chunk frame does not keep its memory on each connection.
				if batch.capacity() > 4 * max_batch.max(16 * 1024) {
					batch = Vec::new();
				}
			}
		}
		// Outbound::Disconnect, or the game loop dropped the handle.
		Ok(End::Closed)
	};

	let result = tokio::select! {
		result = read => result,
		result = write => result,
	};
	if let Ok(End::Kick(reason)) = &result {
		info!("Kicked connection {id} ({}): {reason}", reader.socket_addr);
		let _ = writer.send_packet(DisconnectPlayPacket::new(TextComponent::new(reason.clone()))).await;
	}
	writer.close().await;
	result.map(|_| ())
}
