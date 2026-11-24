//! The task for one client connection: handshake, status or login, then the PLAY packet loop.

use crate::config::ServerConfig;
use crate::network::{ConnectionHandle, ConnectionId, Inbound, Outbound};
use log::{debug, info};
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::network::server::server_handler_impl::{DefaultServerHandshakeHandler, DefaultServerPingHandler, DefaultServerStatusHandler};
use sandstone::network::server::server_handler_trait::{ServerHandshakeHandler, ServerLoginHandler, ServerStatusHandler};
use sandstone::network::server::server_login_impl::DefaultServerLoginHandler;
use sandstone::protocol::packets::StatusResponsePacket;
use sandstone::protocol::packets::packet_definer::{PacketDirection, PacketState};
use sandstone::protocol::packets::packet_parts::status::StatusResponseSpec;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

/// Data that all connection tasks share.
pub struct SharedState {
	pub config: ServerConfig,
	/// The number of players in the PLAY state. The server list shows this number.
	pub online_players: AtomicUsize,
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

	// TODO(plan step 2): replace with an Endstone login handler that returns the player's name,
	// UUID and skin, and that checks max_players, bans and the whitelist.
	let login = DefaultServerLoginHandler {
		should_authenticate_with_mojang: shared.config.online_mode,
		compression_threshold: shared.config.compression_threshold,
		server_brand: "endstone".to_string(),
		max_players: shared.config.max_players,
		view_distance: shared.config.view_distance,
		simulation_distance: shared.config.simulation_distance,
	};
	login.handle_login(&mut conn).await?;
	info!("Connection {id} ({}) joined", conn.socket_addr);

	let (out_tx, out_rx) = mpsc::unbounded_channel();
	if game_tx.send(Inbound::Joined { handle: ConnectionHandle::new(id, out_tx) }).is_err() {
		conn.close().await;
		return Ok(());
	}

	let result = play_loop(&mut conn, id, &game_tx, out_rx).await;
	let _ = game_tx.send(Inbound::Left { id });
	conn.close().await;
	result
}

/// Move packets between the socket and the game loop until either side closes.
///
/// `CraftConnection::receive_packet` is not cancel safe: if a `select!` drops it in the middle of
/// a frame, the bytes it read are lost. So this loop waits on `readable()` (which is cancel safe)
/// and then reads with `try_receive_packet`, which keeps partial frames between calls.
async fn play_loop(
	conn: &mut CraftConnection,
	id: ConnectionId,
	game_tx: &mpsc::UnboundedSender<Inbound>,
	mut out_rx: mpsc::UnboundedReceiver<Outbound>,
) -> Result<(), NetworkError> {
	loop {
		tokio::select! {
			ready = conn.tcp_stream.readable() => {
				ready?;
				loop {
					match conn.try_receive_packet() {
						Ok(packet) => {
							if game_tx.send(Inbound::Packet { id, packet }).is_err() {
								return Ok(());
							}
						}
						Err(NetworkError::IOError(e)) if e.kind() == std::io::ErrorKind::WouldBlock => break,
						Err(NetworkError::NoDataReceived) => {
							debug!("Connection {id} closed by client");
							return Ok(());
						}
						Err(e) => return Err(e),
					}
				}
			}
			msg = out_rx.recv() => match msg {
				Some(Outbound::Packet(packet)) => conn.send_packet(packet).await?,
				Some(Outbound::Disconnect) | None => return Ok(()),
			}
		}
	}
}
