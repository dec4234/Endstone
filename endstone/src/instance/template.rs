//! Instance templates. A template is a map in memory. A server loads a map one time, then makes
//! many instances from it (for example, 50 copies of one arena).
//!
//! The instances share the block data of the template (copy on write): an instance copies a
//! section only when one of its blocks changes. Thus a new instance costs almost no memory and no
//! time, and `Instance::reset` makes an instance the same as its template again.
//!
//! ```no_run
//! # use endstone::instance::template::InstanceTemplate;
//! # use endstone::instance::{Instance, dimension::DimensionType};
//! # use std::sync::Arc;
//! # fn f(ctx: &mut endstone::GameContext) -> anyhow::Result<()> {
//! let arena = Arc::new(InstanceTemplate::read_map("maps/arena.emap", DimensionType::OVERWORLD)?);
//! for _ in 0..50 {
//!     ctx.instances.add(Instance::from_template(arena.clone()));
//! }
//! # Ok(()) }
//! ```

use crate::instance::block::BlockPos;
use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::dimension::DimensionType;
use crate::instance::loader::ChunkLoader;
use crate::instance::map::{self, MapData, is_empty_chunk};
use crate::instance::{Instance, SpawnPoint};
use log::warn;
use std::collections::HashMap;
use std::path::Path;

/// A map in memory that instances are made from. Share it with an `Arc`.
#[derive(Debug, Clone)]
pub struct InstanceTemplate {
	dimension_type: DimensionType,
	chunks: HashMap<ChunkPos, Chunk>,
	/// The spawn point of the instances. With `None`, an instance uses the top block at 0, 0.
	pub spawn: Option<SpawnPoint>,
}

impl InstanceTemplate {
	/// An empty template (all air). Add blocks with `set_block` or `Schematic::paste`.
	pub fn new(dimension_type: DimensionType) -> Self {
		Self {
			dimension_type,
			chunks: HashMap::new(),
			spawn: None,
		}
	}

	/// A template from chunks. Each chunk must have the height of `dimension_type`.
	pub fn from_chunks(dimension_type: DimensionType, chunks: impl IntoIterator<Item = Chunk>) -> anyhow::Result<Self> {
		let mut template = Self::new(dimension_type);
		for chunk in chunks {
			if chunk.min_y() != dimension_type.min_y || chunk.sections().len() != dimension_type.section_count() {
				anyhow::bail!("chunk {}, {} does not have the height of {}", chunk.pos().x, chunk.pos().z, dimension_type.name);
			}
			template.chunks.insert(chunk.pos(), chunk.copy_at(chunk.pos()));
		}
		Ok(template)
	}

	/// A template with the loaded chunks and the spawn point of an instance. Use it to save a map
	/// that was built in the game.
	pub fn from_instance(instance: &Instance) -> Self {
		let mut template = Self::new(instance.dimension_type);
		template.chunks = instance.loaded_chunks().map(|c| (c.pos(), c.copy_at(c.pos()))).collect();
		template.spawn = Some(instance.spawn);
		template
	}

	/// A template with the saved chunks of a loader (for example, an Anvil world) in a square of
	/// chunks, from `min` to `max` (both included). Chunks that the loader does not have are not
	/// in the template.
	pub fn from_loader(loader: &dyn ChunkLoader, dimension_type: DimensionType, min: ChunkPos, max: ChunkPos) -> anyhow::Result<Self> {
		let mut chunks = Vec::new();
		for x in min.x..=max.x {
			for z in min.z..=max.z {
				if let Some(chunk) = loader.load(ChunkPos::new(x, z), &dimension_type)? {
					chunks.push(chunk);
				}
			}
		}
		Self::from_chunks(dimension_type, chunks)
	}

	/// Read an Endstone map file (see `instance::map`).
	pub fn read_map(path: impl AsRef<Path>, dimension_type: DimensionType) -> anyhow::Result<Self> {
		let path = path.as_ref();
		let bytes = std::fs::read(path).map_err(|e| anyhow::anyhow!("cannot read {}: {e}", path.display()))?;
		Self::from_map_bytes(&bytes, dimension_type).map_err(|e| anyhow::anyhow!("{}: {e:#}", path.display()))
	}

	/// Read the bytes of an Endstone map file (for example, from `include_bytes!`).
	pub fn from_map_bytes(bytes: &[u8], dimension_type: DimensionType) -> anyhow::Result<Self> {
		let MapData {
			chunks,
			spawn,
			unknown_blocks,
			..
		} = map::decode(bytes, &dimension_type)?;
		if !unknown_blocks.is_empty() {
			warn!(
				"The map has {} block states that this game version does not have, and they are air: {}",
				unknown_blocks.len(),
				unknown_blocks.join(", ")
			);
		}
		Ok(Self {
			dimension_type,
			chunks: chunks.into_iter().map(|c| (c.pos(), c)).collect(),
			spawn,
		})
	}

	/// Write an Endstone map file (zlib compressed). Chunks with only air are not written. The
	/// file is written to a temporary file first, then renamed, so a crash does not leave a broken
	/// file.
	pub fn write_map(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
		let path = path.as_ref();
		let bytes = self.to_map_bytes(true)?;
		if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
			std::fs::create_dir_all(dir)?;
		}
		let tmp = path.with_extension("emap.tmp");
		std::fs::write(&tmp, bytes)?;
		std::fs::rename(&tmp, path)?;
		Ok(())
	}

	/// The bytes of an Endstone map file. Chunks with only air are not written.
	pub fn to_map_bytes(&self, compress: bool) -> anyhow::Result<Vec<u8>> {
		let mut chunks: Vec<&Chunk> = self.chunks.values().filter(|c| !is_empty_chunk(c)).collect();
		// The same template gives the same file.
		chunks.sort_by_key(|c| c.pos());
		map::encode(chunks, self.spawn, compress)
	}

	pub fn with_spawn(mut self, spawn: SpawnPoint) -> Self {
		self.spawn = Some(spawn);
		self
	}

	pub fn dimension_type(&self) -> &DimensionType {
		&self.dimension_type
	}

	pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
		self.chunks.get(&pos)
	}

	pub fn chunks(&self) -> impl Iterator<Item = &Chunk> {
		self.chunks.values()
	}

	pub fn chunk_count(&self) -> usize {
		self.chunks.len()
	}

	/// The block state at `pos`. A position outside the chunks of the template gives `None`.
	pub fn get_block(&self, pos: BlockPos) -> Option<i32> {
		self.chunks.get(&ChunkPos::of_block(pos.x, pos.z))?.block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8)
	}

	/// Set a block. This adds an air chunk if necessary. Returns false if `y` is outside the
	/// dimension or `state` is not a valid state ID.
	///
	/// A change to a template does not change the instances that were made from it before.
	pub fn set_block(&mut self, pos: BlockPos, state: i32) -> bool {
		let dimension = self.dimension_type;
		if !crate::instance::block::is_valid_state(state) || pos.y < dimension.min_y || pos.y >= dimension.min_y + dimension.height {
			return false;
		}
		let chunk_pos = ChunkPos::of_block(pos.x, pos.z);
		self.chunks
			.entry(chunk_pos)
			.or_insert_with(|| Chunk::new(chunk_pos, &dimension))
			.set_block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8, state)
			.is_some()
	}

	/// The Y above the top block that is not air at a block column, or `None` if the column has
	/// only air (or is outside the template).
	pub fn surface_y(&self, x: i32, z: i32) -> Option<i32> {
		let chunk = self.chunks.get(&ChunkPos::of_block(x, z))?;
		(chunk.min_y()..chunk.max_y())
			.rev()
			.find(|y| chunk.block((x & 15) as u8, *y, (z & 15) as u8).is_some_and(|s| !crate::instance::block::is_air(s)))
			.map(|y| y + 1)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::Instances;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::instance::loader::MemoryChunkLoader;
	use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, DIRT, GLASS, STONE};
	use std::collections::HashSet;
	use std::sync::Arc;
	use std::time::Instant;

	/// An arena of 16 x 16 chunks with a floor and some walls.
	fn arena() -> InstanceTemplate {
		let mut template = InstanceTemplate::new(DimensionType::OVERWORLD);
		for x in -128..128 {
			for z in -128..128 {
				template.set_block(BlockPos::new(x, 0, z), STONE);
				if (x + z) % 7 == 0 {
					template.set_block(BlockPos::new(x, 1, z), DIRT);
					template.set_block(BlockPos::new(x, 2, z), GLASS);
				}
			}
		}
		template.with_spawn(SpawnPoint {
			x: 0,
			y: 1,
			z: 0,
			yaw: 0.0,
		})
	}

	#[test]
	fn fifty_instances_in_less_than_one_second() {
		let template = Arc::new(arena());
		assert_eq!(template.chunk_count(), 256);
		let mut instances = Instances::new();
		let start = Instant::now();
		for _ in 0..50 {
			let id = instances.add(Instance::from_template(template.clone()));
			// Load each chunk, the same as players that see the whole arena.
			let instance = instances.get_mut(id).unwrap();
			for chunk in template.chunks() {
				instance.load_chunk(chunk.pos());
			}
		}
		let time = start.elapsed();
		println!("50 instances of {} chunks: {time:?}", template.chunk_count());
		assert!(time.as_secs_f64() < 1.0, "{time:?}");
		assert_eq!(instances.len(), 50);
		let (_, first) = instances.iter().next().unwrap();
		assert_eq!(first.loaded_chunk_count(), 256);
		assert_eq!(first.get_block(BlockPos::new(-128, 0, 127)), Some(STONE));
		assert_eq!(first.spawn.y, 1);
	}

	#[test]
	fn instances_do_not_change_each_other_or_the_template() {
		let template = Arc::new(arena());
		let mut a = Instance::from_template(template.clone());
		let mut b = Instance::from_template(template.clone());
		let pos = BlockPos::new(5, 0, 5);
		assert!(a.set_block(pos, BEDROCK));
		assert_eq!(a.get_block(pos), Some(BEDROCK));
		assert_eq!(b.load_chunk(ChunkPos::new(0, 0)).block(5, 0, 5), Some(STONE));
		assert_eq!(template.get_block(pos), Some(STONE));
		// Outside the template, the generator (void) makes the chunks.
		assert_eq!(a.load_chunk(ChunkPos::new(100, 100)).block(0, 0, 0), Some(AIR));
	}

	#[test]
	fn reset_removes_all_block_changes() {
		let template = Arc::new(arena());
		let mut instance = Instance::from_template(template.clone());
		for chunk in template.chunks() {
			instance.load_chunk(chunk.pos());
		}
		let mut changed = HashSet::new();
		for i in 0..2000 {
			let pos = BlockPos::new((i * 37) % 256 - 128, (i % 5) - 1, (i * 13) % 256 - 128);
			instance.set_block(pos, BEDROCK);
			changed.insert(pos);
		}
		// A chunk outside the template, from the generator.
		instance.set_block(BlockPos::new(1000, 0, 1000), STONE);
		instance.take_block_changes();

		assert_eq!(instance.reset(), changed.len() + 1);
		for chunk in template.chunks() {
			let loaded = instance.chunk(chunk.pos()).unwrap();
			for y in -2..4 {
				for x in 0..16 {
					for z in 0..16 {
						assert_eq!(loaded.block(x, y, z), chunk.block(x, y, z));
					}
				}
			}
		}
		assert_eq!(instance.get_block(BlockPos::new(1000, 0, 1000)), Some(AIR));
		assert_eq!(instance.unsaved_chunk_count(), 0);

		// The players get each block that changed back.
		let sent: usize = instance
			.take_block_changes()
			.iter()
			.flat_map(|(_, packets)| packets)
			.map(|p| match p {
				sandstone::protocol::packets::Packet::BlockUpdate(_) => 1,
				sandstone::protocol::packets::Packet::SectionBlocksUpdate(p) => p.blocks.slice().len(),
				_ => 0,
			})
			.sum();
		assert_eq!(sent, changed.len() + 1);
		assert_eq!(instance.reset(), 0, "a second reset has nothing to do");
	}

	#[test]
	fn map_file_round_trip() {
		let template = arena();
		let bytes = template.to_map_bytes(true).unwrap();
		let start = Instant::now();
		let back = InstanceTemplate::from_map_bytes(&bytes, DimensionType::OVERWORLD).unwrap();
		println!("{} chunks, {} bytes, read in {:?}", back.chunk_count(), bytes.len(), start.elapsed());
		assert_eq!(back.chunk_count(), 256);
		assert_eq!(back.spawn, template.spawn);
		for x in -128..128 {
			for z in -128..128 {
				for y in 0..3 {
					let pos = BlockPos::new(x, y, z);
					assert_eq!(back.get_block(pos), template.get_block(pos));
				}
			}
		}
		assert_eq!(back.surface_y(0, 0), Some(3));
		assert_eq!(back.surface_y(1, 0), Some(1));

		let dir = std::env::temp_dir().join(format!("endstone-map-test-{}", std::process::id()));
		let path = dir.join("arena.emap");
		template.write_map(&path).unwrap();
		assert_eq!(InstanceTemplate::read_map(&path, DimensionType::OVERWORLD).unwrap().chunk_count(), 256);
		std::fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn template_from_an_instance_and_a_loader() {
		let mut instance = Instance::new(
			DimensionType::OVERWORLD,
			FlatGenerator::new(&DimensionType::OVERWORLD, &[FlatLayer::new(BEDROCK, 1)], "minecraft:plains"),
		);
		instance.set_block(BlockPos::new(3, 10, 3), STONE);
		let template = InstanceTemplate::from_instance(&instance);
		assert_eq!(template.get_block(BlockPos::new(3, 10, 3)), Some(STONE));
		assert_eq!(template.get_block(BlockPos::new(3, -64, 3)), Some(BEDROCK));

		let loader = MemoryChunkLoader::new();
		loader.save(instance.chunk(ChunkPos::new(0, 0)).unwrap()).unwrap();
		let template = InstanceTemplate::from_loader(&loader, DimensionType::OVERWORLD, ChunkPos::new(-2, -2), ChunkPos::new(2, 2)).unwrap();
		assert_eq!(template.chunk_count(), 1);
		assert_eq!(template.get_block(BlockPos::new(3, 10, 3)), Some(STONE));
		assert!(InstanceTemplate::from_loader(&loader, DimensionType::THE_END, ChunkPos::new(0, 0), ChunkPos::new(0, 0)).is_err());
	}
}
