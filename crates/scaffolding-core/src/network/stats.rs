//! Network counters: the packets and the bytes of each connection, and the names and the counts
//! of the packet types that the server sends. The connection tasks write the counters, and the
//! game loop and the timings read them. All counters use atomics, so no task waits for another.

use sandstone::protocol::packets::Packet;
use std::fmt::Write as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The number of packet type slots. The PLAY packet IDs are below this number. A packet with a
/// higher ID goes in the last slot.
pub const PACKET_TYPE_SLOTS: usize = 256;

/// The names of the clientbound PLAY packet types, by packet ID. `Frame::encode` sets each name
/// the first time that it encodes a packet of the type.
static OUTBOUND_NAMES: [OnceLock<String>; PACKET_TYPE_SLOTS] = [const { OnceLock::new() }; PACKET_TYPE_SLOTS];

/// The slot of a packet ID.
fn slot(id: i32) -> usize {
	usize::try_from(id).map_or(PACKET_TYPE_SLOTS - 1, |id| id.min(PACKET_TYPE_SLOTS - 1))
}

/// The name of the packet type, for example `SystemChatMessage`. It is the start of the Debug
/// text, and the formatter stops at the end of the name, so a large packet costs no more than a
/// small one.
pub(crate) fn packet_type_name(packet: &Packet) -> String {
	struct Name(String);
	impl std::fmt::Write for Name {
		fn write_str(&mut self, s: &str) -> std::fmt::Result {
			match s.find(['(', ' ', '{']) {
				Some(end) => {
					self.0.push_str(&s[..end]);
					Err(std::fmt::Error)
				}
				None if self.0.len() + s.len() > 96 => Err(std::fmt::Error),
				None => {
					self.0.push_str(s);
					Ok(())
				}
			}
		}
	}
	let mut name = Name(String::new());
	// The error only stops the formatter at the end of the name.
	let _ = write!(name, "{packet:?}");
	name.0
}

/// Keep the name of a clientbound packet type, and return its packet ID.
pub(crate) fn note_outbound_type(packet: &Packet) -> i32 {
	let id = packet.packet_id().0;
	OUTBOUND_NAMES[slot(id)].get_or_init(|| packet_type_name(packet));
	id
}

/// The name of a clientbound packet type with this ID, for example `SystemChatMessage (0x72)`.
pub fn outbound_type_name(id: i32) -> String {
	match OUTBOUND_NAMES.get(slot(id)).and_then(OnceLock::get) {
		Some(name) => format!("{name} (0x{id:02X})"),
		None => format!("0x{id:02X}"),
	}
}

/// The packets and the bytes that the server sent, for each packet type.
#[derive(Debug)]
pub struct PacketTypeCounters {
	packets: [AtomicU64; PACKET_TYPE_SLOTS],
	bytes: [AtomicU64; PACKET_TYPE_SLOTS],
}

impl Default for PacketTypeCounters {
	fn default() -> Self {
		Self {
			packets: [const { AtomicU64::new(0) }; PACKET_TYPE_SLOTS],
			bytes: [const { AtomicU64::new(0) }; PACKET_TYPE_SLOTS],
		}
	}
}

impl PacketTypeCounters {
	pub(crate) fn add(&self, id: i32, packets: u64, bytes: u64) {
		let i = slot(id);
		self.packets[i].fetch_add(packets, Ordering::Relaxed);
		self.bytes[i].fetch_add(bytes, Ordering::Relaxed);
	}

	/// A copy of the counters.
	pub fn snapshot(&self) -> PacketTypeCounts {
		let mut counts = PacketTypeCounts(Box::new([(0, 0); PACKET_TYPE_SLOTS]));
		for (i, count) in counts.0.iter_mut().enumerate() {
			*count = (self.packets[i].load(Ordering::Relaxed), self.bytes[i].load(Ordering::Relaxed));
		}
		counts
	}
}

/// A copy of `PacketTypeCounters`: the packets and the bytes of each packet ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketTypeCounts(Box<[(u64, u64); PACKET_TYPE_SLOTS]>);

impl Default for PacketTypeCounts {
	fn default() -> Self {
		Self(Box::new([(0, 0); PACKET_TYPE_SLOTS]))
	}
}

impl PacketTypeCounts {
	/// The packet types with at least one packet: the packet ID, the packets and the bytes.
	pub fn iter(&self) -> impl Iterator<Item = (i32, u64, u64)> + '_ {
		self.0
			.iter()
			.enumerate()
			.filter(|(_, (packets, _))| *packets > 0)
			.map(|(id, &(packets, bytes))| (id as i32, packets, bytes))
	}

	/// The counts since `earlier`.
	pub fn since(&self, earlier: &Self) -> Self {
		let mut out = self.clone();
		for (now, before) in out.0.iter_mut().zip(earlier.0.iter()) {
			*now = (now.0.saturating_sub(before.0), now.1.saturating_sub(before.1));
		}
		out
	}
}

/// The packet types and their counts of one write, before they go to the shared counters.
#[derive(Debug, Default)]
pub(crate) struct BatchTypes(Vec<(i32, u64, u64)>);

impl BatchTypes {
	pub fn add(&mut self, id: i32, bytes: u64) {
		match self.0.iter_mut().find(|(i, _, _)| *i == id) {
			Some(entry) => {
				entry.1 += 1;
				entry.2 += bytes;
			}
			None => self.0.push((id, 1, bytes)),
		}
	}

	/// Add the counts to `counters`, and clear this batch.
	pub fn flush(&mut self, counters: &PacketTypeCounters) {
		for (id, packets, bytes) in self.0.drain(..) {
			counters.add(id, packets, bytes);
		}
	}
}

/// The counters of one connection in the PLAY state. `ConnectionHandle::stats` gives them.
#[derive(Debug)]
pub struct ConnectionStats {
	connected: Instant,
	packets_in: AtomicU64,
	packets_out: AtomicU64,
	bytes_out: AtomicU64,
	writes: AtomicU64,
}

impl Default for ConnectionStats {
	fn default() -> Self {
		Self {
			connected: Instant::now(),
			packets_in: AtomicU64::new(0),
			packets_out: AtomicU64::new(0),
			bytes_out: AtomicU64::new(0),
			writes: AtomicU64::new(0),
		}
	}
}

impl ConnectionStats {
	/// The time since the connection went to the PLAY state.
	pub fn connected_for(&self) -> Duration {
		self.connected.elapsed()
	}

	/// The PLAY packets from the client that passed the packet guard.
	pub fn packets_in(&self) -> u64 {
		self.packets_in.load(Ordering::Relaxed)
	}

	/// The PLAY packets to the client.
	pub fn packets_out(&self) -> u64 {
		self.packets_out.load(Ordering::Relaxed)
	}

	/// The bytes of the PLAY packets to the client, after compression.
	pub fn bytes_out(&self) -> u64 {
		self.bytes_out.load(Ordering::Relaxed)
	}

	/// The socket writes. With packet batching, one write has many packets.
	pub fn writes(&self) -> u64 {
		self.writes.load(Ordering::Relaxed)
	}

	pub(crate) fn count_in(&self) {
		self.packets_in.fetch_add(1, Ordering::Relaxed);
	}

	pub(crate) fn count_write(&self, packets: u64, bytes: u64) {
		self.packets_out.fetch_add(packets, Ordering::Relaxed);
		self.bytes_out.fetch_add(bytes, Ordering::Relaxed);
		self.writes.fetch_add(1, Ordering::Relaxed);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::packets::SystemChatMessagePacket;
	use sandstone::protocol_types::datatypes::chat::TextComponent;

	#[test]
	fn names_and_counts() {
		let packet: Packet = SystemChatMessagePacket::new(TextComponent::new("a".repeat(10_000)), false).into();
		let name = packet_type_name(&packet);
		assert!(!name.is_empty() && name.len() < 40 && !name.contains('('), "{name}");
		let id = note_outbound_type(&packet);
		assert_eq!(outbound_type_name(id), format!("{name} (0x{id:02X})"));

		let counters = PacketTypeCounters::default();
		let before = counters.snapshot();
		let mut batch = BatchTypes::default();
		batch.add(id, 10);
		batch.add(id, 5);
		batch.add(-1, 3);
		batch.flush(&counters);
		let counts = counters.snapshot().since(&before);
		let all: Vec<_> = counts.iter().collect();
		assert_eq!(all, [(id, 2, 15), (PACKET_TYPE_SLOTS as i32 - 1, 1, 3)]);
	}
}
