//! The network layer. Each client connection runs in its own task and talks to the game loop
//! only through channels. The game loop never touches a socket.

pub mod auth;
pub mod connection;
pub mod guard;
pub mod login;
pub mod proxy;
pub mod stats;

use crate::network::login::GameProfile;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use sandstone::network::network_error::NetworkError;
use sandstone::network::{ConnectionRole, decode_frame};
use sandstone::protocol::packets::Packet;
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::serialization::{McDeserialize, McDeserializer, McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::fmt::{Debug, Display, Formatter};
use std::io::Write;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::sync::mpsc;

/// The zlib level of the frames that `Frame::encode` makes. The server sets it from
/// `NetworkConfig::compression_level` when it starts. It is for the whole process, because the
/// chunk workers encode frames with no access to the config.
static COMPRESSION_LEVEL: AtomicU32 = AtomicU32::new(6);

/// The highest zlib level.
pub const MAX_COMPRESSION_LEVEL: u32 = 9;

/// Set the zlib level of all frames that are encoded after this call. Values above 9 use 9.
pub fn set_compression_level(level: u32) {
	COMPRESSION_LEVEL.store(level.min(MAX_COMPRESSION_LEVEL), Ordering::Relaxed);
}

/// The zlib level of new frames.
pub fn compression_level() -> u32 {
	COMPRESSION_LEVEL.load(Ordering::Relaxed)
}

/// Serialize `packet` into one frame (not encrypted): the length prefix, and the compression
/// header if `threshold` is set. The same format as `sandstone::network::encode_frame`, with a
/// zlib level.
fn encode_frame(packet: &Packet, threshold: Option<u32>, level: u32) -> Result<Vec<u8>, NetworkError> {
	let mut serializer = McSerializer::new();
	packet.mc_serialize(&mut serializer)?;
	let output = serializer.output;
	let Some(threshold) = threshold else {
		return Ok(output);
	};

	// Remove the length prefix: the frame gets a new one.
	let mut prefix = McDeserializer::new(&output);
	VarInt::mc_deserialize(&mut prefix)?;
	let body = &output[prefix.index..];
	let body_len = i32::try_from(body.len()).map_err(|_| NetworkError::PacketTooLarge)?;

	let mut inner = McSerializer::new();
	if body.len() >= threshold as usize {
		VarInt(body_len).mc_serialize(&mut inner)?;
		let mut encoder = ZlibEncoder::new(inner.output, Compression::new(level));
		encoder.write_all(body)?;
		inner.output = encoder.finish()?;
	} else {
		VarInt(0).mc_serialize(&mut inner)?;
		inner.output.extend_from_slice(body);
	}

	let inner_len = i32::try_from(inner.output.len()).map_err(|_| NetworkError::PacketTooLarge)?;
	let mut frame = McSerializer::new();
	VarInt(inner_len).mc_serialize(&mut frame)?;
	frame.output.extend_from_slice(&inner.output);
	Ok(frame.output)
}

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
	packet_id: i32,
}

impl Frame {
	/// Serialize and compress a packet for connections with this compression threshold, at the
	/// zlib level of `set_compression_level`.
	pub fn encode(packet: &Packet, compression: Option<u32>) -> Result<Self, NetworkError> {
		Ok(Self {
			bytes: encode_frame(packet, compression, compression_level())?.into(),
			compression,
			packet_id: stats::note_outbound_type(packet),
		})
	}

	/// The packet ID of the packet in the frame.
	pub fn packet_id(&self) -> i32 {
		self.packet_id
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
		f.debug_struct("Frame")
			.field("packet_id", &self.packet_id)
			.field("len", &self.bytes.len())
			.field("compression", &self.compression)
			.finish()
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
	/// A function to run on the game loop, from a task that is not on the game loop (for
	/// example, the timings web server).
	Call(GameCall),
}

/// A function that runs once on the game loop. See `Inbound::Call`.
pub struct GameCall(pub(crate) Box<dyn FnOnce(&mut crate::GameContext) + Send>);

impl GameCall {
	pub fn new(f: impl FnOnce(&mut crate::GameContext) + Send + 'static) -> Self {
		Self(Box::new(f))
	}
}

impl Debug for GameCall {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str("GameCall")
	}
}

/// The game loop uses this to send packets to one client.
#[derive(Debug, Clone)]
pub struct ConnectionHandle {
	pub id: ConnectionId,
	tx: mpsc::UnboundedSender<Outbound>,
	address: Option<SocketAddr>,
	transferred: bool,
	compression: Option<u32>,
	stats: Arc<stats::ConnectionStats>,
}

impl ConnectionHandle {
	pub fn new(id: ConnectionId, tx: mpsc::UnboundedSender<Outbound>) -> Self {
		Self {
			id,
			tx,
			address: None,
			transferred: false,
			compression: None,
			stats: Arc::default(),
		}
	}

	/// The packet and byte counters of the connection. The connection task writes them.
	pub fn stats(&self) -> &stats::ConnectionStats {
		&self.stats
	}

	/// The counters, for the connection task.
	pub(crate) fn shared_stats(&self) -> Arc<stats::ConnectionStats> {
		self.stats.clone()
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

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::packets::SystemChatMessagePacket;
	use sandstone::protocol_types::datatypes::chat::TextComponent;

	fn chat(len: usize) -> Packet {
		SystemChatMessagePacket::new(TextComponent::new("a".repeat(len)), false).into()
	}

	#[test]
	fn frames_decode_at_each_level_and_match_sandstone() {
		for packet in [chat(10), chat(5000)] {
			for threshold in [None, Some(256)] {
				let sandstone = sandstone::network::encode_frame(&packet, threshold).unwrap();
				assert_eq!(encode_frame(&packet, threshold, 6).unwrap(), sandstone, "level 6 is the zlib default");
				for level in 0..=MAX_COMPRESSION_LEVEL {
					let bytes = encode_frame(&packet, threshold, level).unwrap();
					let decoded = decode_frame(&bytes, threshold, usize::MAX, PacketState::PLAY, ConnectionRole::CLIENT).unwrap();
					assert_eq!(format!("{decoded:?}"), format!("{packet:?}"));
				}
			}
		}
		let fast = encode_frame(&chat(5000), Some(256), 0).unwrap();
		let small = encode_frame(&chat(5000), Some(256), 9).unwrap();
		assert!(fast.len() > small.len(), "level 0 stores the data");
	}
}
