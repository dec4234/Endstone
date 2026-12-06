//! The network layer. Each client connection runs in its own task and talks to the game loop
//! only through channels. The game loop never touches a socket.

pub mod auth;
pub mod connection;
pub mod guard;
pub mod login;
pub mod proxy;

use crate::network::login::GameProfile;
use sandstone::network::network_error::NetworkError;
use sandstone::network::{ConnectionRole, decode_frame, encode_frame};
use sandstone::protocol::packets::Packet;
use sandstone::protocol::packets::packet_definer::PacketState;
use std::fmt::{Debug, Display, Formatter};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::mpsc;

/// A unique ID for each connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectionId(pub u64);

impl Display for ConnectionId {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		write!(f, "#{}", self.0)
	}
}

/// A packet that is serialized and compressed already (not encrypted). Many connections can
/// send the same frame, so the server encodes a packet for many players only once. A frame is for
/// one compression threshold.
#[derive(Clone)]
pub struct Frame {
	bytes: Arc<[u8]>,
	compression: Option<u32>,
}

impl Frame {
	/// Serialize and compress a packet for connections with this compression threshold.
	pub fn encode(packet: &Packet, compression: Option<u32>) -> Result<Self, NetworkError> {
		Ok(Self {
			bytes: encode_frame(packet, compression)?.into(),
			compression,
		})
	}

	/// The compression threshold of the connections that can send this frame.
	pub fn compression(&self) -> Option<u32> {
		self.compression
	}

	/// The size of the frame in bytes.
	pub fn len(&self) -> usize {
		self.bytes.len()
	}

	pub fn is_empty(&self) -> bool {
		self.bytes.is_empty()
	}

	pub fn bytes(&self) -> &[u8] {
		&self.bytes
	}

	/// Read the packet again (a clientbound PLAY packet). For tests.
	pub fn decode(&self) -> Result<Packet, NetworkError> {
		decode_frame(&self.bytes, self.compression, usize::MAX, PacketState::PLAY, ConnectionRole::CLIENT)
	}
}

impl Debug for Frame {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Frame").field("len", &self.bytes.len()).field("compression", &self.compression).finish()
	}
}

/// A message from the game loop to a connection task.
#[derive(Debug)]
pub enum Outbound {
	Packet(Packet),
	/// A packet that is encoded already. Its compression threshold is the threshold of the
	/// connection (see `ConnectionHandle::compression`).
	Frame(Frame),
	/// Close the connection.
	Disconnect,
}

impl Outbound {
	/// The packet of a `Packet` or a `Frame` message. For tests.
	pub fn into_packet(self) -> Option<Packet> {
		match self {
			Outbound::Packet(p) => Some(p),
			Outbound::Frame(f) => Some(f.decode().expect("a frame that the server encoded decodes")),
			Outbound::Disconnect => None,
		}
	}
}

/// A message from a connection task to the game loop.
#[derive(Debug)]
pub enum Inbound {
	/// A client finished login and is now in the PLAY state.
	Joined { handle: ConnectionHandle, profile: GameProfile },
	/// A client sent a packet in the PLAY state.
	Packet { id: ConnectionId, packet: Packet },
	/// The connection closed.
	Left { id: ConnectionId },
	/// A line from the console (stdin). The game loop runs it as a command.
	Console(String),
	/// A command from an RCON client. The game loop runs it as `CommandSender::Remote` and
	/// sends back the messages to that sender.
	#[cfg(feature = "rcon")]
	Remote { command: String, reply: tokio::sync::oneshot::Sender<Vec<String>> },
}

/// The game loop uses this to send packets to one client.
#[derive(Debug, Clone)]
pub struct ConnectionHandle {
	pub id: ConnectionId,
	tx: mpsc::UnboundedSender<Outbound>,
	address: Option<SocketAddr>,
	transferred: bool,
	compression: Option<u32>,
}

impl ConnectionHandle {
	pub fn new(id: ConnectionId, tx: mpsc::UnboundedSender<Outbound>) -> Self {
		Self {
			id,
			tx,
			address: None,
			transferred: false,
			compression: None,
		}
	}

	/// Set the compression threshold of the connection. Frames for this connection use it. A test
	/// connection has no compression.
	pub fn with_compression(mut self, compression: Option<u32>) -> Self {
		self.compression = compression;
		self
	}

	/// The compression threshold of the connection.
	pub fn compression(&self) -> Option<u32> {
		self.compression
	}

	pub fn with_address(mut self, address: SocketAddr) -> Self {
		self.address = Some(address);
		self
	}

	/// Mark the connection as one that a Transfer packet of another server made.
	pub fn with_transferred(mut self, transferred: bool) -> Self {
		self.transferred = transferred;
		self
	}

	/// The address of the client. Behind a proxy with forwarding, this is the forwarded address of
	/// the player. `None` for a test connection.
	pub fn address(&self) -> Option<SocketAddr> {
		self.address
	}

	/// True if a Transfer packet of another server sent the client here (see
	/// `ServerConfig::accepts_transfers`).
	pub fn transferred(&self) -> bool {
		self.transferred
	}

	/// Queue a packet or a packet body. Returns false if the connection is closed.
	pub fn send(&self, packet: impl Into<Packet>) -> bool {
		self.tx.send(Outbound::Packet(packet.into())).is_ok()
	}

	/// Queue a frame. The frame must use the compression threshold of this connection. Returns
	/// false if the connection is closed.
	pub fn send_frame(&self, frame: Frame) -> bool {
		debug_assert_eq!(frame.compression, self.compression, "the frame is for another compression threshold");
		self.tx.send(Outbound::Frame(frame)).is_ok()
	}

	pub fn disconnect(&self) {
		let _ = self.tx.send(Outbound::Disconnect);
	}
}
