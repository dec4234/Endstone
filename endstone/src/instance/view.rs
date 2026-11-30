//! The chunks that each client has, and the chunk send speed.
//!
//! The send speed is the same as the vanilla `PlayerChunkSender`: the server sends chunks in
//! batches, and the client answers each batch with Chunk Batch Received and the number of chunks
//! per tick that it can take. The server keeps at most 10 batches without an answer.
//!
//! A new player gets the spawn area at once (`send_spawn_area`). The game loop sends the other
//! chunks when their packets are ready (see `game::chunks`).

use crate::instance::Instance;
use crate::instance::chunk::ChunkPos;
use crate::network::{ConnectionHandle, Frame};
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

/// The smallest number of chunks that the send step looks at for each player in each tick: the
/// nearest chunks that wait, ready or not. The chunks in this window that are not ready get
/// prepared.
const MIN_PREFETCH: usize = 32;

/// The chunks of one client: the view, the chunks that the client has, and the chunks that wait
/// to be sent.
#[derive(Debug)]
pub(crate) struct ChunkTracker {
	view: Option<ChunkView>,
	sent: HashSet<ChunkPos>,
	/// The chunks that wait, the farthest first (the nearest chunk is at the end).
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
		let queued: HashSet<ChunkPos> = self.pending.iter().copied().collect();
		for (x, z) in view.chunks() {
			let pos = ChunkPos::new(x, z);
			if !self.sent.contains(&pos) && !queued.contains(&pos) {
				self.pending.push(pos);
			}
		}
		let center = view.center();
		self.pending.sort_unstable_by_key(|pos| std::cmp::Reverse(pos.distance_squared(center)));
		self.view = Some(view);
	}

	/// Send the queued chunks within `radius` chunks of the center now, in one batch, and encode
	/// them on the game thread if necessary. Join and respawn use this for the spawn area, so the
	/// client can show the world at once. The other chunks go out later with `send_frames`.
	pub(crate) fn send_spawn_area(&mut self, conn: &ConnectionHandle, instance: &mut Instance, radius: i32) {
		let Some(view) = self.view else { return };
		let near = |pos: &ChunkPos| (pos.x - view.center_x).abs() <= radius && (pos.z - view.center_z).abs() <= radius;
		let mut batch: Vec<ChunkPos> = self.pending.iter().copied().filter(near).collect();
		if batch.is_empty() {
			return;
		}
		self.pending.retain(|pos| !near(pos));
		batch.reverse();
		conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));
		for &pos in &batch {
			if let Some(frame) = instance.frame_now(pos, conn.compression()) {
				conn.send_frame(frame);
			}
			self.sent.insert(pos);
		}
		conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(batch.len() as i32))));
		self.unacknowledged += 1;
	}

	/// The chunks that wait, the nearest first.
	pub(crate) fn nearest(&self) -> impl Iterator<Item = ChunkPos> + '_ {
		self.pending.iter().rev().copied()
	}

	/// The number of chunks that the send step looks at in each tick (see `MIN_PREFETCH`).
	pub(crate) fn prefetch(&self) -> usize {
		MIN_PREFETCH.max(self.desired_per_tick as usize * 2)
	}

	/// The number of chunks that the client can take now (the vanilla speed control). Call this
	/// once in each tick, then `send_frames` with at most this many chunks.
	pub(crate) fn allowance(&mut self) -> usize {
		if self.pending.is_empty() || self.unacknowledged >= self.max_unacknowledged {
			return 0;
		}
		let max = self.desired_per_tick.max(1.0);
		self.quota = (self.quota + self.desired_per_tick).min(max);
		self.quota as usize
	}

	/// Send ready chunks in one batch. They are no longer queued.
	pub(crate) fn send_frames(&mut self, conn: &ConnectionHandle, frames: Vec<(ChunkPos, Frame)>) {
		if frames.is_empty() {
			return;
		}
		let sent: HashSet<ChunkPos> = frames.iter().map(|(pos, _)| *pos).collect();
		self.pending.retain(|pos| !sent.contains(pos));
		conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));
		for (_, frame) in frames {
			conn.send_frame(frame);
		}
		conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(sent.len() as i32))));
		self.quota -= sent.len() as f32;
		self.sent.extend(sent);
		self.unacknowledged += 1;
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
