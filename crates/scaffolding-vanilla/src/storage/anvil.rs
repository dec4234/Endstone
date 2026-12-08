//! A `ChunkLoader` for vanilla region files (the Anvil format): `<dimension>/region/r.X.Z.mca`.
//!
//! The region file code and the Anvil chunk NBT are in sandstone
//! (`sandstone::protocol::game::world::anvil`). This loader changes an Anvil chunk to an
//! Scaffolding `Chunk` through the chunk packet form, and back.
//!
//! The Scaffolding block model has blocks, biomes and block entities. A save keeps the other data of
//! a vanilla chunk that is already in the file (the unknown tags, for example the entities of old
//! formats and the structure starts). A save writes no light and no heightmaps, and sets
//! `isLightOn` to false, so vanilla calculates them again when it loads the chunk.
//!
//! A region file is not written to a temporary file and renamed: that would write the full file
//! (up to 1024 chunks) for each save. The sandstone writer gives the same safety: it writes the new
//! chunk data into free sectors first, and then changes the location in the header. If the
//! process stops in the middle, the file has the complete old chunk.

use log::debug;
use sandstone::protocol::game::world::anvil::{self, Compression, Dimension, RegionFile, region_file_name, vanilla_biomes};
use sandstone::protocol::game::world::chunk::LightData;
use sandstone::protocol::packets::ChunkDataUpdateLightPacket;
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::nbt::NbtTag;
use sandstone::util::java::bitset::BitSet;
use scaffolding_core::Chunk;
use scaffolding_core::ChunkLoader;
use scaffolding_core::ChunkPos;
use scaffolding_core::instance::dimension::DimensionType;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The most region files that stay open. Vanilla keeps 256.
const MAX_OPEN_REGIONS: usize = 256;
/// Write entity snapshots with the blocks in the same region record.
const SAVED_ENTITIES: &str = "scaffolding:entities";

/// Reads and writes the region files of one dimension.
pub struct AnvilChunkLoader {
	region_dir: PathBuf,
	dimension: DimensionType,
	compression: Compression,
	regions: Mutex<Regions>,
}

/// The open region files, by region position.
#[derive(Default)]
struct Regions {
	open: HashMap<(i32, i32), RegionFile>,
	/// The regions that a save wrote since the last flush. `flush` syncs only these.
	unsynced: HashSet<(i32, i32)>,
}

impl Regions {
	/// Write the data of the unsynced regions to the disk.
	fn sync(&mut self) -> anyhow::Result<()> {
		for key in std::mem::take(&mut self.unsynced) {
			if let Some(region) = self.open.get_mut(&key)
				&& let Err(e) = region.sync()
			{
				// Try again at the next flush.
				self.unsynced.insert(key);
				return Err(anyhow::anyhow!("region {}, {}: {e}", key.0, key.1));
			}
		}
		Ok(())
	}
}

impl AnvilChunkLoader {
	/// A loader for the region files in `region_dir` (for example
	/// `world/dimensions/minecraft/overworld/region`). The folder is made at the first save.
	pub fn new(region_dir: impl Into<PathBuf>, dimension: DimensionType) -> Self {
		Self {
			region_dir: region_dir.into(),
			dimension,
			compression: Compression::Zlib,
			regions: Mutex::new(Regions::default()),
		}
	}

	/// Write new chunks with another compression. Vanilla uses zlib (the default).
	pub fn with_compression(mut self, compression: Compression) -> Self {
		self.compression = compression;
		self
	}

	pub fn region_dir(&self) -> &Path {
		&self.region_dir
	}

	fn anvil_dimension(&self) -> Dimension<'static> {
		Dimension {
			min_section_y: self.dimension.min_y >> 4,
			section_count: self.dimension.section_count(),
			biomes: vanilla_biomes(),
		}
	}

	/// Run `f` with the region file of a chunk. If the file does not exist and `create` is false,
	/// return `Ok(None)`: a load must not make files.
	fn with_region<R>(&self, pos: ChunkPos, create: bool, f: impl FnOnce(&mut RegionFile) -> anyhow::Result<R>) -> anyhow::Result<Option<R>> {
		let key = (pos.x >> 5, pos.z >> 5);
		let mut regions = self.regions.lock().map_err(|_| anyhow::anyhow!("a save thread panicked"))?;
		if !regions.open.contains_key(&key) {
			let path = self.region_dir.join(region_file_name(pos.x, pos.z));
			if !path.exists() {
				if !create {
					return Ok(None);
				}
				std::fs::create_dir_all(&self.region_dir)?;
			}
			if regions.open.len() >= MAX_OPEN_REGIONS {
				// A closed region cannot sync later, so sync the written regions first.
				regions.sync()?;
				regions.open.clear();
			}
			regions.open.insert(key, RegionFile::open(&path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?);
		}
		if create {
			regions.unsynced.insert(key);
		}
		f(regions.open.get_mut(&key).expect("just added")).map(Some)
	}
}

/// No light data: no bits in any mask.
fn no_light(dimension: &DimensionType) -> LightData {
	let count = dimension.section_count() + 2;
	LightData {
		sky_light_mask: BitSet::new(count),
		block_light_mask: BitSet::new(count),
		empty_light_mask: BitSet::new(count),
		empty_block_light_mask: BitSet::new(count),
		sky_light: PrefixedArray::new(vec![]),
		block_light: PrefixedArray::new(vec![]),
	}
}

/// Keep the data of the old chunk that the new chunk does not have: the unknown tags. The block
/// entities come from the new chunk.
fn keep_old_data(old: anvil::Chunk, new: &mut anvil::Chunk) {
	new.other = old.other;
}

impl ChunkLoader for AnvilChunkLoader {
	fn stores_entities(&self) -> bool {
		true
	}

	fn structure_starts(&self, pos: ChunkPos) -> anyhow::Result<Option<Vec<String>>> {
		let Some(Some(chunk)) = self.with_region(pos, false, |region| Ok(region.read_chunk(pos.x, pos.z)?))? else {
			return Ok(None);
		};
		let Some(NbtTag::Compound(structures)) = chunk.other.get("structures") else {
			return Ok(None);
		};
		let starts = match structures.get("starts") {
			Some(NbtTag::Compound(starts)) => starts
				.iter()
				.filter_map(|(name, value)| {
					let NbtTag::Compound(start) = value else { return None };
					let id = start.get_string("id")?;
					(id != "INVALID").then(|| name.clone())
				})
				.collect(),
			_ => Vec::new(),
		};
		Ok(Some(starts))
	}

	fn load(&self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>> {
		let Some(Some(anvil_chunk)) = self.with_region(pos, false, |region| Ok(region.read_chunk(pos.x, pos.z)?))? else {
			return Ok(None);
		};
		if anvil_chunk.status != "minecraft:full" {
			// Vanilla did not finish this chunk, so the generator makes it.
			debug!("Chunk {}, {} has status {}, so the generator makes it", pos.x, pos.z, anvil_chunk.status);
			return Ok(None);
		}
		let packet = anvil_chunk.to_packet(&self.anvil_dimension())?;
		let mut chunk = Chunk::from_packet_data(pos, dimension, &packet.data)?;
		if let Some(tag) = anvil_chunk.other.get(SAVED_ENTITIES) {
			let entities = Vec::try_from(tag.clone()).map_err(|e| anyhow::anyhow!("invalid saved entities in chunk {}, {}: {e:?}", pos.x, pos.z))?;
			chunk.set_saved_entities(entities);
		}
		Ok(Some(chunk))
	}

	fn save(&self, chunk: &Chunk) -> anyhow::Result<()> {
		let pos = chunk.pos();
		let packet = ChunkDataUpdateLightPacket::new(pos.x, pos.z, chunk.to_packet_data(), no_light(&self.dimension));
		let mut new = anvil::Chunk::from_packet(&packet, &self.anvil_dimension())?;
		new.is_light_on = Some(false);
		new.heightmaps.clear();
		let compression = self.compression;
		self.with_region(pos, true, |region| {
			// An old chunk that does not read is replaced.
			if let Ok(Some(old)) = region.read_chunk(pos.x, pos.z) {
				keep_old_data(old, &mut new);
			}
			if let Some(entities) = chunk.saved_entities() {
				new.other.add(SAVED_ENTITIES, entities.to_vec());
			}
			Ok(region.write_chunk(&new, compression)?)
		})?;
		Ok(())
	}

	/// Force the saved chunks to the disk, so that a power loss cannot lose them.
	fn flush(&self) -> anyhow::Result<()> {
		self.regions.lock().map_err(|_| anyhow::anyhow!("a save thread panicked"))?.sync()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, CHEST, STONE};
	use sandstone::protocol_types::datatypes::nbt::NbtCompound;
	use scaffolding_core::instance::generator::{ChunkGenerator, FlatGenerator, FlatLayer};

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("scaffolding-anvil-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		dir
	}

	fn flat_chunk(pos: ChunkPos) -> Chunk {
		let dimension = DimensionType::OVERWORLD;
		let generator = FlatGenerator::new(&dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3)], "minecraft:desert");
		let mut chunk = Chunk::new(pos, &dimension);
		generator.generate(pos, &mut chunk);
		chunk
	}

	#[test]
	fn entity_snapshots_round_trip_and_can_be_cleared() {
		let dir = temp_dir("entities");
		let pos = ChunkPos::new(-1, 2);
		let mut chunk = flat_chunk(pos);
		let mut entity = NbtCompound::new_no_name();
		entity.add("id", "minecraft:chest_minecart");
		chunk.set_saved_entities(vec![entity.clone()]);

		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		loader.save(&chunk).unwrap();
		loader.flush().unwrap();
		drop(loader);

		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		let mut loaded = loader.load(pos, &DimensionType::OVERWORLD).unwrap().unwrap();
		assert_eq!(loaded.saved_entities(), Some([entity].as_slice()));
		loaded.set_saved_entities(Vec::new());
		loader.save(&loaded).unwrap();
		let loaded = loader.load(pos, &DimensionType::OVERWORLD).unwrap().unwrap();
		assert_eq!(loaded.saved_entities(), Some([].as_slice()));
		drop(loader);
		std::fs::remove_dir_all(dir).unwrap();
	}

	/// The save task calls flush after each group of saves. It must sync each region that a save
	/// wrote, and no other region, because a sync of each open region is slow.
	#[test]
	fn flush_syncs_the_written_regions() {
		let dir = temp_dir("flush");
		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		let unsynced = || loader.regions.lock().unwrap().unsynced.len();
		loader.save(&flat_chunk(ChunkPos::new(0, 0))).unwrap();
		loader.save(&flat_chunk(ChunkPos::new(1, 0))).unwrap();
		loader.save(&flat_chunk(ChunkPos::new(40, 0))).unwrap();
		assert_eq!(unsynced(), 2, "two regions");

		loader.flush().unwrap();
		assert_eq!(unsynced(), 0);
		// A load writes nothing, so the next flush has nothing to sync.
		loader.load(ChunkPos::new(0, 0), &DimensionType::OVERWORLD).unwrap().unwrap();
		assert_eq!(unsynced(), 0);
	}

	#[test]
	fn save_then_load_keeps_blocks_and_biomes() {
		let dir = temp_dir("round-trip");
		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		let pos = ChunkPos::new(-33, 5);
		assert!(loader.load(pos, &DimensionType::OVERWORLD).unwrap().is_none());
		assert!(!dir.exists(), "a load makes no files");

		let mut chunk = flat_chunk(pos);
		chunk.set_block(3, 100, 4, STONE);
		chunk.set_block(0, -64, 0, AIR);
		loader.save(&chunk).unwrap();
		assert!(dir.join("r.-2.0.mca").exists());

		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		let back = loader.load(pos, &DimensionType::OVERWORLD).unwrap().unwrap();
		assert_eq!(back.pos(), pos);
		assert_eq!(back.block(3, 100, 4), Some(STONE));
		assert_eq!(back.block(0, -64, 0), Some(AIR));
		assert_eq!(back.block(1, -64, 0), Some(BEDROCK));
		assert_eq!(back.block(1, -61, 0), Some(STONE));
		assert_eq!(back.to_packet_data().data.data[0].biomes, chunk.to_packet_data().data.data[0].biomes);
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn save_keeps_old_tags_and_the_block_entities() {
		let dir = temp_dir("keep");
		std::fs::create_dir_all(&dir).unwrap();
		let pos = ChunkPos::new(0, 0);
		let dimension = Dimension {
			min_section_y: -4,
			section_count: 24,
			biomes: vanilla_biomes(),
		};

		// A "vanilla" chunk with two chests and a tag that Scaffolding does not know.
		let mut chunk = flat_chunk(pos);
		chunk.set_block(1, -60, 1, CHEST);
		chunk.set_block(2, -60, 1, CHEST);
		let packet = ChunkDataUpdateLightPacket::new(0, 0, chunk.to_packet_data(), no_light(&DimensionType::OVERWORLD));
		let mut vanilla = anvil::Chunk::from_packet(&packet, &dimension).unwrap();
		vanilla.other.add("InhabitedTime", 77i64);
		let mut starts = NbtCompound::new_no_name();
		for (name, id) in [("minecraft:village_plains", "minecraft:village_plains"), ("minecraft:mineshaft", "INVALID")] {
			let mut start = NbtCompound::new_no_name();
			start.add("id", id);
			starts.add(name, start);
		}
		let mut structures = NbtCompound::new_no_name();
		structures.add("starts", starts);
		vanilla.other.add("structures", structures);
		for x in [1, 2] {
			let mut chest = NbtCompound::new_no_name();
			chest.add("id", "minecraft:chest");
			chest.add("x", x);
			chest.add("y", -60);
			chest.add("z", 1);
			vanilla.block_entities.push(chest);
		}
		RegionFile::open(dir.join("r.0.0.mca")).unwrap().write_chunk(&vanilla, Compression::Zlib).unwrap();

		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		let mut loaded = loader.load(pos, &DimensionType::OVERWORLD).unwrap().unwrap();
		assert_eq!(loaded.block_entities().count(), 2, "the load keeps the block entities");
		loaded.set_block(2, -60, 1, AIR);
		loader.save(&loaded).unwrap();
		assert_eq!(loader.structure_starts(pos).unwrap(), Some(vec!["minecraft:village_plains".to_owned()]));

		let saved = RegionFile::open(dir.join("r.0.0.mca")).unwrap().read_chunk(0, 0).unwrap().unwrap();
		assert_eq!(saved.other.get("InhabitedTime"), Some(&NbtTag::Long(77)));
		assert_eq!(saved.block_entities.len(), 1);
		assert_eq!(saved.block_entities[0].get("x"), Some(&NbtTag::Int(1)));
		assert_eq!(saved.is_light_on, Some(false));
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn unfinished_chunks_use_the_generator() {
		let dir = temp_dir("status");
		std::fs::create_dir_all(&dir).unwrap();
		let packet = ChunkDataUpdateLightPacket::new(0, 0, flat_chunk(ChunkPos::new(0, 0)).to_packet_data(), no_light(&DimensionType::OVERWORLD));
		let mut proto = anvil::Chunk::from_packet(
			&packet,
			&Dimension {
				min_section_y: -4,
				section_count: 24,
				biomes: vanilla_biomes(),
			},
		)
		.unwrap();
		proto.status = "minecraft:features".into();
		RegionFile::open(dir.join("r.0.0.mca")).unwrap().write_chunk(&proto, Compression::Zlib).unwrap();
		let loader = AnvilChunkLoader::new(&dir, DimensionType::OVERWORLD);
		assert!(loader.load(ChunkPos::new(0, 0), &DimensionType::OVERWORLD).unwrap().is_none());
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
