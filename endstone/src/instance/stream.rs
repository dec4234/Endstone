//! The chunk packets of the chunk sends.
//!
//! An instance keeps the encoded packet (a `Frame`) of each chunk that it sent, so that more
//! players get the same bytes, and the server serializes and compresses a chunk packet only once.
//! A frame has a revision: the block stamp of the chunk, its light revision and its edit number.
//! A frame with an older revision than the chunk is out of date and is not sent. A frame does not
//! have to include the changes that the sync pass did not send yet: the clients that get the frame
//! also get these changes, because they have the chunk at the sync pass.
//!
//! With calculated light, the chunk packet waits until the chunk and its 8 neighbors are loaded
//! and lit. Light goes at most 15 blocks, so the light of the chunk does not change when chunks
//! farther away are lit, and the frame stays up to date.
//!
//! The instance also records the jobs that run off the game thread: the chunk reads of the loader
//! and the encodes of the chunk packets. There is at most one job for each chunk.

use crate::instance::Instance;
use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::light::{Lighting, full_bright};
use crate::instance::loader::ChunkLoader;
use crate::network::Frame;
use log::error;
use sandstone::protocol::packets::{ChunkDataUpdateLightPacket, Packet};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The state of a chunk that a chunk packet shows: the block stamp, the light revision and the
/// edit number of the chunk.
pub(crate) type Revision = (u64, u64, u64);

/// The frames of one chunk, one for each compression threshold, at one revision.
struct Cached {
	revision: Revision,
	frames: Vec<Frame>,
}

/// The encoded chunk packets of an instance, and its chunk jobs.
#[derive(Default)]
pub(crate) struct ChunkFrames {
	cached: HashMap<ChunkPos, Cached>,
	/// The chunks with a read in progress, and the save number of the instance when the read
	/// started.
	reads: HashMap<ChunkPos, u64>,
	/// The chunks with an encode in progress.
	encodes: HashSet<ChunkPos>,
	/// The chunks with an encode that was out of date when it finished. The next encode of the
	/// chunk runs on the game thread, so that it cannot be out of date again.
	inline: HashSet<ChunkPos>,
	/// The edit number of each chunk that `Instance::load_chunk` gave to a caller.
	edits: HashMap<ChunkPos, u64>,
	last_edit: u64,
}

impl ChunkFrames {
	/// A caller can change the chunk in ways that the chunk does not record, so its frames are
	/// out of date.
	pub(crate) fn edit(&mut self, pos: ChunkPos) {
		self.last_edit += 1;
		self.edits.insert(pos, self.last_edit);
		self.cached.remove(&pos);
	}

	/// The chunk unloaded. A frame of a chunk that loads again has another block stamp, so this
	/// only frees the memory.
	pub(crate) fn forget(&mut self, pos: ChunkPos) {
		self.cached.remove(&pos);
		self.edits.remove(&pos);
		self.inline.remove(&pos);
	}

	pub(crate) fn clear(&mut self) {
		self.cached.clear();
	}

	pub(crate) fn is_reading(&self, pos: ChunkPos) -> bool {
		self.reads.contains_key(&pos)
	}

	pub(crate) fn is_encoding(&self, pos: ChunkPos) -> bool {
		self.encodes.contains(&pos)
	}

	/// True if the next encode of the chunk must run on the game thread. This clears the flag.
	pub(crate) fn take_inline(&mut self, pos: ChunkPos) -> bool {
		self.inline.remove(&pos)
	}

	pub(crate) fn start_encode(&mut self, pos: ChunkPos) {
		self.encodes.insert(pos);
	}

	#[cfg(test)]
	pub(crate) fn cached_count(&self) -> usize {
		self.cached.len()
	}
}

/// A chunk read for a worker thread: the loader, the dimension and the save number.
pub(crate) struct ReadJob {
	pub loader: Arc<dyn ChunkLoader>,
	pub dimension: crate::instance::dimension::DimensionType,
	pub save_number: u64,
}

impl Instance {
	/// The revision of a loaded chunk. `None` if the chunk is not loaded, or if it has no light
	/// yet (calculated light).
	pub(crate) fn chunk_revision(&self, pos: ChunkPos) -> Option<Revision> {
		let chunk = self.chunks.get(&pos)?;
		let light = match self.lighting {
			Lighting::FullBright => 0,
			Lighting::Calculated => self.light.revision(pos)?,
		};
		Some((chunk.stamp, light, self.frames.edits.get(&pos).copied().unwrap_or(0)))
	}

	/// The encoded packet of a chunk for a compression threshold, if it is up to date.
	pub(crate) fn ready_frame(&self, pos: ChunkPos, compression: Option<u32>) -> Option<Frame> {
		let cached = self.frames.cached.get(&pos)?;
		if Some(cached.revision) != self.chunk_revision(pos) {
			return None;
		}
		cached.frames.iter().find(|f| f.compression() == compression).cloned()
	}

	/// Keep frames of a chunk if they are still up to date.
	fn store_frames(&mut self, pos: ChunkPos, revision: Revision, frames: Vec<Frame>) -> bool {
		if Some(revision) != self.chunk_revision(pos) {
			return false;
		}
		let cached = self.frames.cached.entry(pos).or_insert_with(|| Cached {
			revision,
			frames: Vec::new(),
		});
		if cached.revision != revision {
			cached.revision = revision;
			cached.frames.clear();
		}
		for frame in frames {
			if !cached.frames.iter().any(|f| f.compression() == frame.compression()) {
				cached.frames.push(frame);
			}
		}
		true
	}

	/// The chunks that must be loaded before the packet of a chunk: the chunk, and with
	/// calculated light, its 8 neighbors.
	pub(crate) fn packet_chunks(&self, pos: ChunkPos) -> Vec<ChunkPos> {
		match self.lighting {
			Lighting::FullBright => vec![pos],
			Lighting::Calculated => (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| ChunkPos::new(pos.x + dx, pos.z + dz))).collect(),
		}
	}

	/// The chunks that `packet_chunks` needs and that are not loaded.
	pub(crate) fn missing_packet_chunks(&self, pos: ChunkPos) -> Vec<ChunkPos> {
		self.packet_chunks(pos).into_iter().filter(|p| !self.chunks.contains_key(p)).collect()
	}

	/// Light the chunks of `packet_chunks` and make the packet of a chunk. `None` if one of the
	/// chunks is not loaded. Returns the number of chunks that this lit, for the budget.
	pub(crate) fn build_chunk_packet(&mut self, pos: ChunkPos) -> Option<(Packet, Revision, usize)> {
		let needed = self.packet_chunks(pos);
		if needed.iter().any(|p| !self.chunks.contains_key(p)) {
			return None;
		}
		let mut lit = 0;
		let light = match self.lighting {
			Lighting::FullBright => full_bright(&self.dimension_type),
			Lighting::Calculated => {
				// The light of the other chunks must be up to date before their light goes into
				// this chunk.
				self.update_light();
				for p in needed {
					if !self.light.is_lit(p) {
						self.light_chunk(p);
						lit += 1;
					}
				}
				self.light.chunk_data(pos, &self.dimension_type).expect("the chunk is lit")
			}
		};
		let packet = Packet::from(ChunkDataUpdateLightPacket::new(pos.x, pos.z, self.chunks[&pos].to_packet_data(), light));
		let revision = self.chunk_revision(pos).expect("the chunk is loaded and lit");
		Some((packet, revision, lit))
	}

	/// The encoded packet of a chunk, now. This loads, lights and encodes on the game thread if
	/// the frame is not ready. `None` if the packet does not serialize.
	pub(crate) fn frame_now(&mut self, pos: ChunkPos, compression: Option<u32>) -> Option<Frame> {
		if let Some(frame) = self.ready_frame(pos, compression) {
			return Some(frame);
		}
		for needed in self.packet_chunks(pos) {
			self.ensure_loaded(needed);
		}
		let (packet, revision, _) = self.build_chunk_packet(pos)?;
		let frame = encode(&packet, pos, compression)?;
		self.store_frames(pos, revision, vec![frame.clone()]);
		Some(frame)
	}

	/// Encode a packet that `build_chunk_packet` made, on the game thread, and keep the frames.
	pub(crate) fn encode_inline(&mut self, pos: ChunkPos, packet: &Packet, revision: Revision, formats: &[Option<u32>]) {
		let frames = encode_all(packet, pos, formats);
		self.store_frames(pos, revision, frames);
	}

	/// An encode job finished. If the chunk changed while it ran, its next encode runs on the
	/// game thread.
	pub(crate) fn finish_encode(&mut self, pos: ChunkPos, revision: Revision, frames: Vec<Frame>) {
		self.frames.encodes.remove(&pos);
		if !self.store_frames(pos, revision, frames) && self.chunks.contains_key(&pos) {
			self.frames.inline.insert(pos);
		}
	}

	/// A read job for a chunk, if the chunk is read with the loader and no read is in progress.
	/// A chunk in a save that is in progress loads from its copy on the game thread.
	pub(crate) fn read_job(&self, pos: ChunkPos) -> Option<ReadJob> {
		if self.chunks.contains_key(&pos) || self.pending_saves.contains_key(&pos) || self.frames.reads.contains_key(&pos) {
			return None;
		}
		Some(ReadJob {
			loader: self.loader.clone()?,
			dimension: self.dimension_type,
			save_number: self.next_save,
		})
	}

	pub(crate) fn start_read(&mut self, pos: ChunkPos, save_number: u64) {
		self.frames.reads.insert(pos, save_number);
	}

	/// A read job finished. If a save started after the read started, the read can be older
	/// than the save, so the result is not used: the chunk loads again when it is necessary.
	pub(crate) fn finish_read(&mut self, pos: ChunkPos, save_number: u64, result: anyhow::Result<Option<Chunk>>) {
		self.frames.reads.remove(&pos);
		if save_number == self.next_save {
			self.insert_loaded(pos, result);
		}
	}
}

fn encode(packet: &Packet, pos: ChunkPos, compression: Option<u32>) -> Option<Frame> {
	match Frame::encode(packet, compression) {
		Ok(frame) => Some(frame),
		Err(e) => {
			error!("Cannot encode the packet of chunk {}, {}: {e}", pos.x, pos.z);
			None
		}
	}
}

/// Encode a chunk packet for each compression threshold, on a worker thread.
pub(crate) fn encode_all(packet: &Packet, pos: ChunkPos, formats: &[Option<u32>]) -> Vec<Frame> {
	formats.iter().filter_map(|c| encode(packet, pos, *c)).collect()
}
