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
//! The instance also records the jobs that run off the game thread: chunk loading or generation,
//! lighting, and making and encoding chunk packets.
//!
//! - Lighting: the worker gets a copy of the sections of the chunk (copy on write, so it is
//!   cheap) and lights the chunk alone (`light::light_alone`). The game thread then adds the light
//!   across the borders with the lit neighbors (`finish_lights`). If the blocks of the chunk
//!   changed while the worker ran, the result is dropped, and the next light of the chunk runs on
//!   the game thread.
//! - Packets: the game thread takes a `ChunkSnapshot` and a `LightSnapshot` (both copy on write).
//!   The worker makes the block and biome palettes and the light arrays, and serializes and
//!   compresses the packet. When the worker finishes, the revision check drops the frames if the
//!   chunk changed after the snapshot.

use crate::instance::chunk::{Chunk, ChunkPos, ChunkSnapshot, Section};
use crate::instance::dimension::DimensionType;
use crate::instance::generator::ChunkGenerator;
use crate::instance::light::{ChunkLight, Engine, LightSnapshot, Lighting, full_bright};
use crate::instance::loader::ChunkLoader;
use crate::instance::{Instance, InstanceTemplate, PreparedChunk};
use crate::network::Frame;
use log::error;
use sandstone::protocol::game::world::chunk::LightData;
use sandstone::protocol::packets::{ChunkDataUpdateLightPacket, Packet};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

/// The state of a chunk that a chunk packet shows: the block stamp, the light revision and the
/// edit number of the chunk.
pub(crate) type Revision = (u64, u64, u64);

/// The light of a chunk packet, before the worker makes its light arrays.
enum PacketLight {
	FullBright(DimensionType),
	Calculated(LightSnapshot),
}

impl PacketLight {
	fn into_light_data(self) -> LightData {
		match self {
			PacketLight::FullBright(dimension) => full_bright(&dimension),
			PacketLight::Calculated(snapshot) => snapshot.into_light_data(),
		}
	}
}

/// The parts of a chunk packet that the game thread copies. A worker thread makes the packet
/// from them (`into_packet`), because the palettes and the light arrays of each section take time.
pub(crate) struct ChunkPacketParts {
	pos: ChunkPos,
	snapshot: ChunkSnapshot,
	light: PacketLight,
}

impl ChunkPacketParts {
	/// The Chunk Data and Update Light packet.
	pub(crate) fn into_packet(self) -> Packet {
		let light = self.light.into_light_data();
		Packet::from(ChunkDataUpdateLightPacket::new(self.pos.x, self.pos.z, self.snapshot.into_packet_data(), light))
	}
}

/// A chunk to light alone on a worker thread (see `light::light_alone`).
pub(crate) struct LightJob {
	pub(crate) pos: ChunkPos,
	pub(crate) sections: Vec<Section>,
	pub(crate) dimension: DimensionType,
}

impl LightJob {
	/// The light of the chunk alone.
	pub(crate) fn run(&self) -> ChunkLight {
		crate::instance::light::light_alone(self.pos, &self.sections, &self.dimension)
	}
}

/// The result of a `LightJob`. `light` is `None` if the worker failed.
pub(crate) struct LitChunk {
	pub(crate) pos: ChunkPos,
	pub(crate) sections: Vec<Section>,
	pub(crate) light: Option<ChunkLight>,
}

/// The frames of one chunk, one for each compression threshold, at one revision.
struct Cached {
	revision: Revision,
	frames: Vec<Frame>,
}

/// The encoded chunk packets of an instance, and its chunk jobs.
#[derive(Default)]
pub(crate) struct ChunkFrames {
	cached: HashMap<ChunkPos, Cached>,
	/// The chunks with a load in progress. A save of that chunk invalidates the result.
	loads: HashMap<ChunkPos, bool>,
	/// The chunks with an encode in progress.
	encodes: HashSet<ChunkPos>,
	/// The chunks with a light job in progress.
	lights: HashSet<ChunkPos>,
	/// The chunks with a light job that was out of date when it finished. The next light of the
	/// chunk runs on the game thread, so that it cannot be out of date again.
	inline_lights: HashSet<ChunkPos>,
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
		self.inline_lights.remove(&pos);
	}

	pub(crate) fn clear(&mut self) {
		self.cached.clear();
	}

	pub(crate) fn is_loading(&self, pos: ChunkPos) -> bool {
		self.loads.contains_key(&pos)
	}

	pub(crate) fn invalidate_load(&mut self, pos: ChunkPos) {
		if let Some(valid) = self.loads.get_mut(&pos) {
			*valid = false;
		}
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

	pub(crate) fn is_lighting(&self, pos: ChunkPos) -> bool {
		self.lights.contains(&pos)
	}

	/// The chunk was lit on the game thread.
	pub(crate) fn lit_inline(&mut self, pos: ChunkPos) {
		self.inline_lights.remove(&pos);
	}

	/// True if the next light of the chunk must run on the game thread.
	pub(crate) fn needs_inline_light(&self, pos: ChunkPos) -> bool {
		self.inline_lights.contains(&pos)
	}

	#[cfg(test)]
	pub(crate) fn cached_count(&self) -> usize {
		self.cached.len()
	}
}

/// Everything required to load or make a chunk without accessing the live instance.
pub(crate) struct ChunkJob {
	loader: Option<Arc<dyn ChunkLoader>>,
	template: Option<Arc<InstanceTemplate>>,
	generator: Arc<dyn ChunkGenerator>,
	dimension: DimensionType,
}

impl ChunkJob {
	pub(crate) fn load(self, pos: ChunkPos) -> PreparedChunk {
		let mut blocked = false;
		let mut allow_template = true;
		if let Some(loader) = &self.loader {
			match loader.load(pos, &self.dimension) {
				Ok(Some(mut chunk)) if chunk.pos() == pos && chunk.min_y() == self.dimension.min_y && chunk.sections().len() == self.dimension.section_count() => {
					chunk.unstored = false;
					return PreparedChunk {
						chunk,
						generation_time: None,
					};
				}
				Ok(None) => {}
				Ok(Some(_)) => {
					error!("The loader gave a wrong chunk for {}, {}. The generator makes it, and it is not saved.", pos.x, pos.z);
					blocked = true;
					allow_template = false;
				}
				Err(e) => {
					error!("Cannot load chunk {}, {}: {e:#}. The generator makes it, and it is not saved.", pos.x, pos.z);
					blocked = true;
				}
			}
		}
		let (mut chunk, generation_time) = if let Some(base) = self.template.as_ref().and_then(|t| t.chunk(pos)).filter(|_| allow_template) {
			(base.copy_at(pos), None)
		} else {
			let mut chunk = Chunk::new(pos, &self.dimension);
			let start = Instant::now();
			self.generator.generate(pos, &mut chunk);
			(chunk, Some(start.elapsed()))
		};
		chunk.unstored = true;
		if blocked {
			chunk.block_save();
		}
		PreparedChunk {
			chunk,
			generation_time,
		}
	}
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

	/// Light the chunks of `packet_chunks` and copy the parts of the packet of a chunk. `None` if
	/// one of the chunks is not loaded or not lit. Returns the number of chunks that this lit,
	/// for the budget.
	pub(crate) fn chunk_packet_parts(&mut self, pos: ChunkPos) -> Option<(ChunkPacketParts, Revision, usize)> {
		let needed = self.packet_chunks(pos);
		if needed.iter().any(|p| !self.chunks.contains_key(p)) {
			return None;
		}
		let mut lit = 0;
		let light = match self.lighting {
			Lighting::FullBright => PacketLight::FullBright(self.dimension_type),
			Lighting::Calculated => {
				let unlit: Vec<ChunkPos> = needed.into_iter().filter(|p| !self.light.is_lit(*p)).collect();
				if !unlit.is_empty() {
					// The light of the other chunks must be up to date before their light goes
					// into these chunks.
					self.update_light();
					for p in unlit {
						self.light_chunk(p);
						lit += 1;
					}
				}
				let Some(light) = self.light.snapshot(pos, &self.dimension_type) else {
					error!("Chunk {}, {} has no light after it was lit", pos.x, pos.z);
					return None;
				};
				PacketLight::Calculated(light)
			}
		};
		let snapshot = self.chunks.get(&pos)?.snapshot();
		let revision = self.chunk_revision(pos)?;
		let parts = ChunkPacketParts {
			pos,
			snapshot,
			light,
		};
		Some((parts, revision, lit))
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
		let (parts, revision, _) = self.chunk_packet_parts(pos)?;
		let frame = encode(&parts.into_packet(), pos, compression)?;
		self.store_frames(pos, revision, vec![frame.clone()]);
		Some(frame)
	}

	/// Make and encode a packet from the parts that `chunk_packet_parts` copied, on the game
	/// thread, and keep the frames.
	pub(crate) fn encode_inline(&mut self, pos: ChunkPos, parts: ChunkPacketParts, revision: Revision, formats: &[Option<u32>]) {
		let frames = encode_all(&parts.into_packet(), pos, formats);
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

	/// The chunks that `packet_chunks` needs and that are loaded but not lit, with calculated
	/// light.
	pub(crate) fn unlit_packet_chunks(&self, pos: ChunkPos) -> Vec<ChunkPos> {
		if self.lighting != Lighting::Calculated {
			return Vec::new();
		}
		self.packet_chunks(pos)
			.into_iter()
			.filter(|p| self.chunks.contains_key(p) && !self.light.is_lit(*p))
			.collect()
	}

	/// A job to light a loaded chunk on a worker thread. `None` if the chunk is not loaded, is
	/// lit, has a light job, or must be lit on the game thread.
	pub(crate) fn start_light(&mut self, pos: ChunkPos) -> Option<LightJob> {
		if self.lighting != Lighting::Calculated || self.light.is_lit(pos) || self.frames.is_lighting(pos) || self.frames.needs_inline_light(pos) {
			return None;
		}
		let sections = self.chunks.get(&pos)?.sections().to_vec();
		self.frames.lights.insert(pos);
		Some(LightJob {
			pos,
			sections,
			dimension: self.dimension_type,
		})
	}

	/// Light jobs finished. Each chunk with the same blocks as its job becomes lit with the light
	/// of the job, and its light goes across the borders. A chunk with other blocks is lit on the
	/// game thread next time.
	pub(crate) fn finish_lights(&mut self, results: Vec<LitChunk>) {
		let mut updated = false;
		for LitChunk {
			pos,
			sections,
			light,
		} in results
		{
			self.frames.lights.remove(&pos);
			if self.lighting != Lighting::Calculated || self.light.is_lit(pos) {
				continue;
			}
			let Some(chunk) = self.chunks.get_mut(&pos) else { continue };
			let same = chunk.sections().len() == sections.len() && chunk.sections().iter().zip(&sections).all(|(a, b)| a.same_blocks(b));
			let Some(light) = light.filter(|_| same) else {
				self.frames.inline_lights.insert(pos);
				continue;
			};
			// The changes before the job are in its light, and a change after it would make
			// other sections.
			chunk.take_light_changes();
			if !updated {
				// The light of the other chunks must be up to date before their light goes into
				// this chunk.
				self.update_light();
				updated = true;
			}
			Engine::new(&self.chunks, &mut self.light, &self.dimension_type).add_lit(pos, light);
		}
	}

	pub(crate) fn chunk_job(&self) -> ChunkJob {
		ChunkJob {
			loader: self.loader.clone(),
			template: self.template.clone(),
			generator: self.generator.clone(),
			dimension: self.dimension_type,
		}
	}

	/// A chunk in a save loads from its pending copy on the game thread.
	pub(crate) fn worker_load(&mut self, pos: ChunkPos) -> Option<ChunkJob> {
		if self.chunks.contains_key(&pos) || self.pending_saves.contains_key(&pos) || self.frames.is_loading(pos) {
			return None;
		}
		self.frames.loads.insert(pos, true);
		Some(self.chunk_job())
	}

	/// Ignore results that could predate a save or replace a live chunk.
	pub(crate) fn finish_load(&mut self, pos: ChunkPos, result: Option<PreparedChunk>) {
		let valid = self.frames.loads.remove(&pos) == Some(true);
		if valid
			&& let Some(prepared) = result
			&& !self.chunks.contains_key(&pos)
			&& prepared.chunk.min_y() == self.dimension_type.min_y
			&& prepared.chunk.sections().len() == self.dimension_type.section_count()
		{
			self.insert_chunk(prepared);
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

/// Encode a chunk packet for each compression threshold.
pub(crate) fn encode_all(packet: &Packet, pos: ChunkPos, formats: &[Option<u32>]) -> Vec<Frame> {
	formats.iter().filter_map(|c| encode(packet, pos, *c)).collect()
}
