//! The network layer. Each client connection runs in its own task and talks to the game loop
//! only through channels. The game loop never touches a socket.

pub mod auth;
pub mod connection;
pub mod guard;
pub mod login;
pub mod proxy;

use crate::network::login::GameProfile;
use sandstone::protocol::packets::Packet;
use std::fmt::{Display, Formatter};
use std::net::SocketAddr;
use tokio::sync::mpsc;

/// A unique ID for each connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectionId(pub u64);

impl Display for ConnectionId {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		write!(f, "#{}", self.0)
	}
}

/// A message from the game loop to a connection task.
#[derive(Debug)]
pub enum Outbound {
	Packet(Packet),
	/// Close the connection.
	Disconnect,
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
}

/// The game loop uses this to send packets to one client.
#[derive(Debug, Clone)]
pub struct ConnectionHandle {
	pub id: ConnectionId,
	tx: mpsc::UnboundedSender<Outbound>,
	address: Option<SocketAddr>,
	transferred: bool,
}

impl ConnectionHandle {
	pub fn new(id: ConnectionId, tx: mpsc::UnboundedSender<Outbound>) -> Self {
		Self {
			id,
			tx,
			address: None,
			transferred: false,
		}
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

	pub fn disconnect(&self) {
		let _ = self.tx.send(Outbound::Disconnect);
	}
}
