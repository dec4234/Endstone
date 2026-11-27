//! The chunks that each client has, and the chunk send speed.
//!
//! The send speed is the same as the vanilla `PlayerChunkSender`: the server sends chunks in
//! batches, and the client answers each batch with Chunk Batch Received and the number of chunks
//! per tick that it can take. The server keeps at most 10 batches without an answer.

use crate::instance::Instance;
use crate::instance::chunk::ChunkPos;
use crate::network::ConnectionHandle;
use crate::player::Vec3;
use sandstone::protocol::packets::{ChunkBatchFinishedPacket, ChunkBatchStartPacket, Packet, SetCenterChunkPacket, UnloadChunkPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::HashSet;

/// The chunk that holds a block coordinate.
pub fn chunk_coord(block: f64) -> i32 {
	(block.floor() as i32) >> 4
}

/// A square of chunks around a center chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkView {
	pub center_x: i32,
	pub center_z: i32,
	pub radius: i32,
}

impl ChunkView {
	/// A view of `radius` chunks around the chunk that holds `position`.
	pub fn around(position: Vec3, radius: i32) -> Self {
		Self {
			center_x: chunk_coord(position.x),
			center_z: chunk_coord(position.z),
			radius,
		}
	}

	pub fn center(&self) -> ChunkPos {
		ChunkPos::new(self.center_x, self.center_z)
	}

	/// All chunks of the view, nearest to the center first. The client shows the world when the
	/// chunk at the player arrives, so that chunk must not wait for the others.
	pub fn chunks(&self) -> Vec<(i32, i32)> {
		let ChunkView {
			center_x,
			center_z,
			radius,
		} = *self;
		let mut chunks: Vec<(i32, i32)> = (-radius..=radius).flat_map(|dx| (-radius..=radius).map(move |dz| (dx, dz))).collect();
		chunks.sort_by_key(|(dx, dz)| dx * dx + dz * dz);
		chunks.into_iter().map(|(dx, dz)| (center_x + dx, center_z + dz)).collect()
	}

	pub fn contains(&self, chunk_x: i32, chunk_z: i32) -> bool {
		(chunk_x - self.center_x).abs() <= self.radius && (chunk_z - self.center_z).abs() <= self.radius
	}
}

const MIN_CHUNKS_PER_TICK: f32 = 0.01;
const MAX_CHUNKS_PER_TICK: f32 = 64.0;
const START_CHUNKS_PER_TICK: f32 = 9.0;
const MAX_UNACKNOWLEDGED_BATCHES: u32 = 10;

/// The chunks of one client: the view, the chunks that the client has, and the chunks that wait
/// to be sent.
#[derive(Debug)]
pub(crate) struct ChunkTracker {
	view: Option<ChunkView>,
	sent: HashSet<ChunkPos>,
	pending: Vec<ChunkPos>,
	desired_per_tick: f32,
	quota: f32,
	unacknowledged: u32,
	max_unacknowledged: u32,
}

impl ChunkTracker {
	pub(crate) fn new() -> Self {
		Self {
			view: None,
			sent: HashSet::new(),
			pending: Vec::new(),
			desired_per_tick: START_CHUNKS_PER_TICK,
			quota: 0.0,
			unacknowledged: 0,
			max_unacknowledged: 1,
		}
	}

	pub(crate) fn view(&self) -> Option<ChunkView> {
		self.view
	}

	/// True if the client has the chunk.
	pub(crate) fn has(&self, pos: ChunkPos) -> bool {
		self.sent.contains(&pos)
	}

	/// The chunks that the client has or will get.
	pub(crate) fn wanted(&self) -> impl Iterator<Item = ChunkPos> + '_ {
		self.sent.iter().copied().chain(self.pending.iter().copied())
	}

	/// Forget all chunks (the client removed them, or they are from another instance) and the
	/// view. Returns the chunks that the client had.
	pub(crate) fn reset(&mut self) -> HashSet<ChunkPos> {
		self.view = None;
		self.pending.clear();
		std::mem::take(&mut self.sent)
	}

	/// Change the view. Send Set Center Chunk if the center changed, unload the chunks that are
	/// not in the new view, and queue the new chunks.
	pub(crate) fn set_view(&mut self, conn: &ConnectionHandle, view: ChunkView) {
		if self.view.is_none_or(|old| old.center() != view.center()) {
			conn.send(Packet::SetCenterChunk(SetCenterChunkPacket::new(VarInt(view.center_x), VarInt(view.center_z))));
		}
		self.sent.retain(|pos| {
			let keep = view.contains(pos.x, pos.z);
			if !keep {
				conn.send(Packet::UnloadChunk(UnloadChunkPacket::new(pos.z, pos.x)));
			}
			keep
		});
		self.pending.retain(|pos| view.contains(pos.x, pos.z));
		for (x, z) in view.chunks() {
			let pos = ChunkPos::new(x, z);
			if !self.sent.contains(&pos) && !self.pending.contains(&pos) {
				self.pending.push(pos);
			}
		}
		self.view = Some(view);
	}

	/// Send all queued chunks now, in one batch. Join and transfer use this, so the client has
	/// the chunks before it gets its position.
	pub(crate) fn send_all(&mut self, conn: &ConnectionHandle, instance: &mut Instance) {
		let count = self.pending.len();
		self.send_batch(conn, instance, count);
	}

	/// Send the next batch if the client is ready for it (the vanilla speed control).
	pub(crate) fn send_next(&mut self, conn: &ConnectionHandle, instance: &mut Instance) {
		if self.pending.is_empty() || self.unacknowledged >= self.max_unacknowledged {
			return;
		}
		let max = self.desired_per_tick.max(1.0);
		self.quota = (self.quota + self.desired_per_tick).min(max);
		if self.quota >= 1.0 {
			let sent = self.send_batch(conn, instance, self.quota as usize);
			self.quota -= sent as f32;
		}
	}

	fn send_batch(&mut self, conn: &ConnectionHandle, instance: &mut Instance, count: usize) -> usize {
		let count = count.min(self.pending.len());
		if count == 0 {
			return 0;
		}
		let center = self.view.map_or_else(ChunkPos::default, |v| v.center());
		// The nearest chunks first, so the end of the list goes out first.
		self.pending.sort_unstable_by_key(|pos| std::cmp::Reverse(pos.distance_squared(center)));
		let batch = self.pending.split_off(self.pending.len() - count);

		conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));
		for pos in batch.into_iter().rev() {
			conn.send(instance.chunk_packet(pos));
			self.sent.insert(pos);
		}
		conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(count as i32))));
		self.unacknowledged += 1;
		count
	}

	/// The client got a batch and can take `rate` chunks each tick.
	pub(crate) fn batch_received(&mut self, rate: f32) {
		self.unacknowledged = self.unacknowledged.saturating_sub(1);
		self.desired_per_tick = if rate.is_nan() {
			MIN_CHUNKS_PER_TICK
		} else {
			rate.clamp(MIN_CHUNKS_PER_TICK, MAX_CHUNKS_PER_TICK)
		};
		if self.unacknowledged == 0 {
			self.quota = 1.0;
		}
		self.max_unacknowledged = MAX_UNACKNOWLEDGED_BATCHES;
	}

	#[cfg(test)]
	pub(crate) fn pending_count(&self) -> usize {
		self.pending.len()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn chunk_view_covers_the_square() {
		let view = ChunkView {
			center_x: -1,
			center_z: 2,
			radius: 1,
		};
		let chunks = view.chunks();
		assert_eq!(chunks.len(), 9);
		assert_eq!(chunks[0], (-1, 2), "the center comes first");
		assert!(view.contains(0, 3) && !view.contains(1, 2));
		assert!(chunks.contains(&(-2, 1)) && chunks.contains(&(0, 3)));
	}

	#[test]
	fn chunk_coords() {
		assert_eq!(chunk_coord(15.9), 0);
		assert_eq!(chunk_coord(16.0), 1);
		assert_eq!(chunk_coord(-0.1), -1);
		assert_eq!(chunk_coord(-16.0), -1);
		assert_eq!(chunk_coord(-16.1), -2);
	}
}
