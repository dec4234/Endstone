//! Instances. An instance is one world that players can be in: it has a dimension type, its
//! loaded chunks, a chunk loader and a chunk generator, a spawn point and plugin data. A server
//! can have many instances, and many instances can use the same dimension type (for example, 50
//! copies of one arena).
//!
//! The core has no default instance. A plugin adds instances (`ctx.instances.add`) and selects
//! the instance of each new player in a `PlayerPreJoin` listener.

pub mod block;
pub mod chunk;
pub mod dimension;
pub mod generator;
pub mod loader;
pub mod placement;
pub mod view;

use crate::attachment::{Attachments, impl_attachments};
use crate::instance::block::{BlockPos, is_valid_state};
use crate::instance::chunk::{Chunk, ChunkPos, full_light};
use crate::instance::dimension::{DimensionKey, DimensionType};
use crate::instance::generator::ChunkGenerator;
use crate::instance::loader::ChunkLoader;
use crate::player::Vec3;
use log::error;
use sandstone::protocol::game::world::chunk::LightData;
use sandstone::protocol::packets::{BlockUpdatePacket, ChunkDataUpdateLightPacket, Packet, SectionBlocksUpdatePacket};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::game_types::{ChunkSectionPosition, SectionBlockEntry};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};
use std::collections::{HashMap, HashSet};

pub use view::{ChunkView, chunk_coord};

new_key_type! {
	/// The ID of an instance. It is a generational key: after the instance is removed, the ID
	/// gives `None`, and a new instance never gets the same ID.
	pub struct InstanceId;
}

/// A block position and a look direction. Players without a selected position appear here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPoint {
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub yaw: f32,
}

impl SpawnPoint {
	/// The position of the feet of a player at this spawn point: the center of the block.
	pub fn position(&self) -> Vec3 {
		Vec3 {
			x: self.x as f64 + 0.5,
			y: self.y as f64,
			z: self.z as f64 + 0.5,
		}
	}
}

pub struct Instance {
	/// The dimension name that the client gets (Login and Respawn). It is not an ID: many
	/// instances can have the same key.
	pub dimension_key: DimensionKey,
	pub dimension_type: DimensionType,
	pub spawn: SpawnPoint,
	/// The client shows a flat world horizon (no fog below Y 0) if this is true.
	pub flat: bool,
	generator: Box<dyn ChunkGenerator>,
	loader: Option<Box<dyn ChunkLoader>>,
	chunks: HashMap<ChunkPos, Chunk>,
	/// The light of every chunk. TODO(plan milestone 9): light for each chunk.
	light: LightData,
	attachments: Attachments,
}

impl_attachments!(Instance);

impl Instance {
	/// Make an instance. The dimension key is the name of the dimension type, and the spawn point
	/// is on the surface at 0, 0.
	pub fn new(dimension_type: DimensionType, generator: impl ChunkGenerator + 'static) -> Self {
		let spawn = SpawnPoint {
			x: 0,
			y: generator.surface_y(0, 0),
			z: 0,
			yaw: 0.0,
		};
		Self {
			dimension_key: DimensionKey::new(dimension_type.name),
			dimension_type,
			spawn,
			flat: true,
			generator: Box::new(generator),
			loader: None,
			chunks: HashMap::new(),
			light: full_light(&dimension_type),
			attachments: Attachments::new(),
		}
	}

	/// Read saved chunks with `loader`. The generator makes the chunks that the loader does not
	/// have.
	pub fn with_loader(mut self, loader: impl ChunkLoader + 'static) -> Self {
		self.loader = Some(Box::new(loader));
		self
	}

	/// Set the dimension name that the client gets.
	pub fn with_key(mut self, key: DimensionKey) -> Self {
		self.dimension_key = key;
		self
	}

	pub fn with_spawn(mut self, spawn: SpawnPoint) -> Self {
		self.spawn = spawn;
		self
	}

	/// A loaded chunk.
	pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
		self.chunks.get(&pos)
	}

	pub fn is_chunk_loaded(&self, pos: ChunkPos) -> bool {
		self.chunks.contains_key(&pos)
	}

	/// All loaded chunks.
	pub fn loaded_chunks(&self) -> impl Iterator<Item = &Chunk> {
		self.chunks.values()
	}

	pub fn loaded_chunk_count(&self) -> usize {
		self.chunks.len()
	}

	/// The chunk at `pos`. If it is not loaded, read it with the loader, or make it with the
	/// generator.
	pub fn load_chunk(&mut self, pos: ChunkPos) -> &mut Chunk {
		let Self {
			chunks,
			loader,
			generator,
			dimension_type,
			..
		} = self;
		chunks.entry(pos).or_insert_with(|| {
			let loaded = loader.as_mut().and_then(|loader| match loader.load(pos, dimension_type) {
				Ok(chunk) => chunk,
				Err(e) => {
					// TODO(plan milestone 4.5): do not save over a chunk that did not load.
					error!("Cannot load chunk {}, {}: {e:#}. The generator makes it again.", pos.x, pos.z);
					None
				}
			});
			let mut chunk = loaded.unwrap_or_else(|| {
				let mut chunk = Chunk::new(pos, dimension_type);
				generator.generate(pos, &mut chunk);
				chunk
			});
			chunk.start_tracking();
			chunk
		})
	}

	/// Remove a chunk from memory, and return it. It is not saved. The clients that have the
	/// chunk keep it, so use this only for chunks that no player sees.
	pub fn unload_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
		self.chunks.remove(&pos)
	}

	/// The block state at `pos`, or `None` if its chunk is not loaded or `y` is outside the
	/// dimension.
	pub fn get_block(&self, pos: BlockPos) -> Option<i32> {
		self.chunks.get(&ChunkPos::of_block(pos.x, pos.z))?.block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8)
	}

	/// Set a block. This loads the chunk if necessary. At the end of the tick, the players that
	/// have the chunk get the change.
	///
	/// Returns false if `y` is outside the dimension or `state` is not a valid state ID.
	pub fn set_block(&mut self, pos: BlockPos, state: i32) -> bool {
		if !is_valid_state(state) || pos.y < self.dimension_type.min_y || pos.y >= self.dimension_type.min_y + self.dimension_type.height {
			return false;
		}
		self.load_chunk(ChunkPos::of_block(pos.x, pos.z))
			.set_block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8, state)
			.is_some()
	}

	/// The Chunk Data and Update Light packet of a chunk. This loads the chunk if necessary.
	pub(crate) fn chunk_packet(&mut self, pos: ChunkPos) -> Packet {
		let data = self.load_chunk(pos).to_packet_data();
		Packet::ChunkDataUpdateLight(ChunkDataUpdateLightPacket::new(pos.x, pos.z, data, self.light.clone()))
	}

	/// The block change packets since the last call, for each chunk with changes. One change in
	/// a section gives Block Update, more changes give Update Section Blocks.
	pub(crate) fn take_block_changes(&mut self) -> Vec<(ChunkPos, Vec<Packet>)> {
		let mut out = Vec::new();
		for (pos, chunk) in self.chunks.iter_mut().filter(|(_, c)| c.has_changes()) {
			let base_y = chunk.min_y();
			let mut packets = Vec::new();
			for (section, blocks) in chunk.take_changes() {
				if let [(x, y, z, state)] = blocks[..] {
					let block = BlockPos::new(pos.x * 16 + x as i32, base_y + section as i32 * 16 + y as i32, pos.z * 16 + z as i32);
					packets.push(Packet::BlockUpdate(BlockUpdatePacket::new(block.to_position(), VarInt(state))));
				} else {
					let entries = blocks.into_iter().map(|(x, y, z, state)| SectionBlockEntry::new(state, x, y, z)).collect();
					packets.push(Packet::SectionBlocksUpdate(SectionBlocksUpdatePacket::new(
						ChunkSectionPosition::new(pos.x, chunk.section_y(section), pos.z),
						PrefixedArray::new(entries),
					)));
				}
			}
			out.push((*pos, packets));
		}
		out
	}

	/// Unload the chunks that are not in `keep` and that have no unsaved changes.
	///
	/// TODO(plan milestone 4.5): save changed chunks with the loader, then unload them.
	pub(crate) fn unload_unused(&mut self, keep: &HashSet<ChunkPos>) {
		self.chunks.retain(|pos, chunk| keep.contains(pos) || chunk.needs_save);
	}
}

/// All instances of the server.
#[derive(Default)]
pub struct Instances {
	map: SlotMap<InstanceId, Instance>,
}

impl Instances {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn add(&mut self, instance: Instance) -> InstanceId {
		self.map.insert(instance)
	}

	pub fn get(&self, id: InstanceId) -> Option<&Instance> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: InstanceId) -> Option<&mut Instance> {
		self.map.get_mut(id)
	}

	pub fn contains(&self, id: InstanceId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (InstanceId, &Instance)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (InstanceId, &mut Instance)> {
		self.map.iter_mut()
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	/// The dimension keys of all instances, with no duplicates, in the order of the instances.
	pub fn dimension_keys(&self) -> Vec<&DimensionKey> {
		let mut keys: Vec<&DimensionKey> = Vec::new();
		for (_, instance) in self.map.iter() {
			if !keys.contains(&&instance.dimension_key) {
				keys.push(&instance.dimension_key);
			}
		}
		keys
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use sandstone::protocol::game::world::block_states::{BEDROCK, STONE};

	fn flat(dimension_type: DimensionType) -> Instance {
		Instance::new(
			dimension_type,
			FlatGenerator::new(&dimension_type, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3)], "minecraft:plains"),
		)
	}

	#[test]
	fn instances_can_share_a_dimension_type() {
		let mut instances = Instances::new();
		let a = instances.add(flat(DimensionType::OVERWORLD));
		let b = instances.add(flat(DimensionType::OVERWORLD));
		let c = instances.add(flat(DimensionType::THE_END).with_key(DimensionKey::new("test:arena")));
		assert_ne!(a, b);
		assert_eq!(instances.len(), 3);
		assert_eq!(instances.get(a).unwrap().spawn.y, -60);
		assert_eq!(instances.get(c).unwrap().spawn.y, 4);
		let keys: Vec<_> = instances.dimension_keys().iter().map(|k| k.as_str()).collect();
		assert_eq!(keys, [DimensionKey::OVERWORLD, "test:arena"]);
	}

	#[test]
	fn set_block_loads_the_chunk_and_tracks_the_change() {
		let mut instance = flat(DimensionType::OVERWORLD);
		let pos = BlockPos::new(-1, -60, 17);
		assert_eq!(instance.get_block(pos), None, "the chunk is not loaded");
		assert!(instance.set_block(pos, STONE));
		assert_eq!(instance.get_block(pos), Some(STONE));
		assert_eq!(instance.get_block(BlockPos::new(-1, -64, 17)), Some(BEDROCK));
		assert!(instance.is_chunk_loaded(ChunkPos::new(-1, 1)));
		assert!(!instance.set_block(BlockPos::new(0, 320, 0), STONE));
		assert!(!instance.set_block(pos, -5));

		let changes = instance.take_block_changes();
		assert_eq!(changes.len(), 1);
		assert_eq!(changes[0].0, ChunkPos::new(-1, 1));
		assert!(matches!(&changes[0].1[..], [Packet::BlockUpdate(p)] if p.block_id.0 == STONE && p.location.x() == -1 && p.location.z() == 17));
		assert!(instance.take_block_changes().is_empty());

		instance.set_block(BlockPos::new(0, -60, 0), STONE);
		instance.set_block(BlockPos::new(1, -60, 0), STONE);
		let changes = instance.take_block_changes();
		assert!(matches!(&changes[0].1[..], [Packet::SectionBlocksUpdate(p)] if p.blocks.slice().len() == 2 && p.chunk_section_position.section_y() == -4));
	}

	#[test]
	fn unused_unchanged_chunks_unload() {
		let mut instance = flat(DimensionType::OVERWORLD);
		instance.load_chunk(ChunkPos::new(0, 0));
		instance.load_chunk(ChunkPos::new(1, 0));
		instance.load_chunk(ChunkPos::new(2, 0));
		instance.set_block(BlockPos::new(32, -60, 0), STONE);
		instance.unload_unused(&HashSet::from([ChunkPos::new(0, 0)]));
		assert!(instance.is_chunk_loaded(ChunkPos::new(0, 0)));
		assert!(!instance.is_chunk_loaded(ChunkPos::new(1, 0)));
		assert!(instance.is_chunk_loaded(ChunkPos::new(2, 0)), "a changed chunk stays until a save");
	}

	struct OneChunk;

	impl ChunkLoader for OneChunk {
		fn load(&mut self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>> {
			if pos == ChunkPos::new(0, 0) {
				let mut chunk = Chunk::new(pos, dimension);
				chunk.set_block(0, 0, 0, STONE);
				Ok(Some(chunk))
			} else if pos == ChunkPos::new(1, 0) {
				anyhow::bail!("broken")
			} else {
				Ok(None)
			}
		}

		fn save(&mut self, _chunk: &Chunk) -> anyhow::Result<()> {
			Ok(())
		}
	}

	#[test]
	fn loader_comes_before_the_generator() {
		let mut instance = flat(DimensionType::OVERWORLD).with_loader(OneChunk);
		instance.load_chunk(ChunkPos::new(0, 0));
		assert_eq!(instance.get_block(BlockPos::new(0, 0, 0)), Some(STONE));
		assert_eq!(instance.get_block(BlockPos::new(0, -64, 0)), Some(sandstone::protocol::game::world::block_states::AIR));
		instance.load_chunk(ChunkPos::new(1, 0));
		assert_eq!(instance.get_block(BlockPos::new(16, -64, 0)), Some(BEDROCK), "a load error uses the generator");
		instance.load_chunk(ChunkPos::new(2, 0));
		assert_eq!(instance.get_block(BlockPos::new(32, -64, 0)), Some(BEDROCK));
	}
}
