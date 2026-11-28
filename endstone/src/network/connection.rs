//! The task for one client connection: handshake, status or login, then the PLAY packet loop.

use crate::config::ServerConfig;
use crate::network::auth::LoginHooks;
use crate::network::login::{LoginResult, login};
use crate::network::{ConnectionHandle, ConnectionId, Inbound, Outbound};
use log::{debug, info};
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::network::server::server_handler_impl::{DefaultServerHandshakeHandler, DefaultServerPingHandler, DefaultServerStatusHandler};
use sandstone::network::server::server_handler_trait::{ServerHandshakeHandler, ServerStatusHandler};
use sandstone::protocol::packets::StatusResponsePacket;
use sandstone::protocol::packets::packet_definer::{PacketDirection, PacketState};
use sandstone::protocol::packets::packet_parts::status::StatusResponseSpec;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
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
}

impl SharedState {
	pub fn new(config: ServerConfig) -> Self {
		Self {
			config,
			online_players: AtomicUsize::new(0),
			sessions: Mutex::new(HashSet::new()),
			login: LoginHooks::default(),
		}
	}
}

pub async fn handle_connection(socket: TcpStream, id: ConnectionId, shared: Arc<SharedState>, game_tx: mpsc::UnboundedSender<Inbound>) -> Result<(), NetworkError> {
	let mut conn = CraftConnection::from_connection(socket, PacketDirection::SERVER)?;
	DefaultServerHandshakeHandler::handle_handshake(&mut conn).await?;

	if conn.packet_state == PacketState::STATUS {
		let mut spec = StatusResponseSpec::new(ProtocolVerison::latest(), shared.config.motd.clone());
		spec.set_player_info(shared.config.max_players, shared.online_players.load(Ordering::Relaxed) as i32, vec![]);
		return match DefaultServerStatusHandler::handle_status(&mut conn, StatusResponsePacket::new(spec), DefaultServerPingHandler).await {
			// A client can close the connection after the status response and not send a ping.
			Err(NetworkError::NoDataReceived) => Ok(()),
			Err(NetworkError::IOError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(()),
			result => result,
		};
	}

	// The guard keeps the player's session until this function returns.
	let (profile, _guard, client_information) = match login(&mut conn, id, &shared).await? {
		LoginResult::Accepted {
			profile,
			guard,
			client_information,
		} => (profile, guard, client_information),
		LoginResult::Refused => {
			conn.close().await;
			return Ok(());
		}
	};
	info!("Connection {id} ({}) logged in as {} ({})", conn.socket_addr, profile.name, profile.uuid);

	let (out_tx, out_rx) = mpsc::unbounded_channel();
	if game_tx
		.send(Inbound::Joined {
			handle: ConnectionHandle::new(id, out_tx).with_address(conn.socket_addr),
			profile,
		})
		.is_err()
	{
		conn.close().await;
		return Ok(());
	}
	if let Some(packet) = client_information {
		let _ = game_tx.send(Inbound::Packet {
			id,
			packet: *packet,
		});
	}

	let result = play_loop(conn, id, &game_tx, out_rx).await;
	let _ = game_tx.send(Inbound::Left {
		id,
	});
	result
}

/// Move packets between the socket and the game loop until either side closes.
///
/// The connection is split, so a slow send does not stop the reads and a large receive does not
/// stop the sends. The read half is cancel safe, so the read loop can stop at any point.
async fn play_loop(conn: CraftConnection, id: ConnectionId, game_tx: &mpsc::UnboundedSender<Inbound>, mut out_rx: mpsc::UnboundedReceiver<Outbound>) -> Result<(), NetworkError> {
	let (mut reader, mut writer) = conn.into_split();

	let read = async {
		loop {
			match reader.receive_packet().await {
				Ok(packet) => {
					if game_tx
						.send(Inbound::Packet {
							id,
							packet,
						})
						.is_err()
					{
						return Ok(());
					}
				}
				Err(NetworkError::NoDataReceived) => {
					debug!("Connection {id} closed by client");
					return Ok(());
				}
				Err(e) => return Err(e),
			}
		}
	};
	let write = async {
		while let Some(Outbound::Packet(packet)) = out_rx.recv().await {
			writer.send_packet(packet).await?;
		}
		// Outbound::Disconnect, or the game loop dropped the handle.
		Ok(())
	};

	let result = tokio::select! {
		result = read => result,
		result = write => result,
	};
	writer.close().await;
	result
}
