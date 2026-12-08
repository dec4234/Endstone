//! The block model of a chunk column. An instance keeps its loaded chunks as `Chunk` values,
//! and makes the chunk packets from them.
//!
//! A chunk also has the block entities of its blocks (the data of a chest, a sign or a spawner),
//! and the entities that a generator made with it (`GeneratedEntity`). The instance spawns these
//! entities when it puts the generated chunk into memory.

use crate::entity::EntityType;
use crate::instance::block::{self, is_air, is_fluid, is_valid_state};
use crate::instance::dimension::DimensionType;
use crate::player::Vec3;
use sandstone::protocol::game::world::block_state_table::{BLOCK_ENTITY_TYPES, STATE_LIGHT, STATE_LIGHT_OCCLUSION};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::game::world::chunk::{self as packet, ChunkByteData, ChunkData, ChunkSection, PackedXZ, PaletteFormatType, PalletedContainer};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::nbt::NbtCompound;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// The data of a block entity: its type and its NBT data. The data has no `id`, `x`, `y` and `z`
/// tags (the chunk keeps the position, and `kind` is the type), the same as the chunk packet.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockEntity {
	kind: u16,
	/// The data, as vanilla saves it (for example `LootTable` and `LootTableSeed` of a chest).
	pub data: NbtCompound,
}

impl BlockEntity {
	/// A block entity of a type of the `minecraft:block_entity_type` registry (`minecraft:chest`
	/// or `chest`), or `None` for an unknown type.
	pub fn new(kind: &str, data: NbtCompound) -> Option<Self> {
		let id = block_entity_type_id(kind)?;
		Some(Self {
			kind: id,
			data,
		})
	}

	/// A block entity of a type with no data.
	pub fn empty(kind: &str) -> Option<Self> {
		Self::new(kind, NbtCompound::new_no_name())
	}

	/// The type, for example `minecraft:chest`.
	pub fn kind(&self) -> &'static str {
		BLOCK_ENTITY_TYPES[self.kind as usize]
	}

	/// The protocol ID of the type.
	pub fn kind_id(&self) -> i32 {
		self.kind as i32
	}
}

/// The protocol ID of a block entity type, with or without the `minecraft:` prefix.
fn block_entity_type_id(kind: &str) -> Option<u16> {
	let name = kind.strip_prefix("minecraft:").unwrap_or(kind);
	BLOCK_ENTITY_TYPES.iter().position(|t| t.strip_prefix("minecraft:") == Some(name)).map(|i| i as u16)
}

/// An entity that a generator made with a chunk, for example an end crystal or a mob of a
/// structure. The instance spawns it (as an `Entity` of the type) when it puts the generated
/// chunk into memory, and fires `GeneratedEntitySpawn`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedEntity {
	pub kind: EntityType,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	/// The other data, as vanilla saves the entity (for example `LootTable` of a chest minecart
	/// or `PersistenceRequired` of a mob). It has no `id`, `Pos` and `Rotation` tags.
	pub data: NbtCompound,
}

impl GeneratedEntity {
	pub fn new(kind: EntityType, position: Vec3) -> Self {
		Self {
			kind,
			position,
			yaw: 0.0,
			pitch: 0.0,
			data: NbtCompound::new_no_name(),
		}
	}
}

/// The key of a block entity in a chunk: world Y, then local Z, then local X, so that the order is
/// the block order of the chunk.
type BlockEntityKey = (i32, u8, u8);

/// The position of a chunk column, in chunks (block coordinate `>> 4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ChunkPos {
	pub x: i32,
	pub z: i32,
}

impl ChunkPos {
	pub const fn new(x: i32, z: i32) -> Self {
		Self {
			x,
			z,
		}
	}

	/// The chunk that holds a block.
	pub const fn of_block(x: i32, z: i32) -> Self {
		Self::new(x >> 4, z >> 4)
	}

	/// The square of the distance to another chunk, in chunks.
	pub fn distance_squared(self, other: ChunkPos) -> i64 {
		let dx = (self.x - other.x) as i64;
		let dz = (self.z - other.z) as i64;
		dx * dx + dz * dz
	}
}

/// A changed block: local x, local y in the section, local z, and the new state.
pub(crate) type ChangedBlock = (u8, u8, u8, i32);

pub(crate) const SECTION_BLOCKS: usize = 4096;
pub(crate) const SECTION_BIOMES: usize = 64;

/// The block index in a section. The order is YZX, the same as the protocol.
const fn block_index(x: usize, y: usize, z: usize) -> usize {
	(y << 8) | (z << 4) | x
}

/// The blocks of a section. A full section is shared (copy on write): a copy of a chunk (for a
/// save, or from a template) shares the arrays, and the first change to a section copies only that
/// section.
#[derive(Debug, Clone)]
enum Blocks {
	/// All 4096 blocks are the same state.
	Single(u16),
	Full(Arc<[u16; SECTION_BLOCKS]>),
}

/// 16 x 16 x 16 blocks and 4 x 4 x 4 biome cells.
///
/// A clone is cheap: it shares the block array until one of the two copies changes.
#[derive(Debug, Clone)]
pub struct Section {
	blocks: Blocks,
	/// The number of blocks that are not air (the client does not draw a section with 0).
	non_air: u16,
	/// The number of water, lava and waterlogged blocks.
	fluids: u16,
	biomes: [u16; SECTION_BIOMES],
}

impl Section {
	fn filled(state: i32) -> Self {
		let mut section = Self {
			blocks: Blocks::Single(state as u16),
			non_air: 0,
			fluids: 0,
			biomes: [0; SECTION_BIOMES],
		};
		if !is_air(state) {
			section.non_air = SECTION_BLOCKS as u16;
		}
		if is_fluid(state) {
			section.fluids = SECTION_BLOCKS as u16;
		}
		section
	}

	fn get(&self, index: usize) -> i32 {
		match &self.blocks {
			Blocks::Single(state) => *state as i32,
			Blocks::Full(blocks) => blocks[index] as i32,
		}
	}

	/// Set one block and return the old state.
	fn set(&mut self, index: usize, state: i32) -> i32 {
		let old = self.get(index);
		if old == state {
			return old;
		}
		if let Blocks::Single(fill) = self.blocks {
			self.blocks = Blocks::Full(Arc::new([fill; SECTION_BLOCKS]));
		}
		let Blocks::Full(blocks) = &mut self.blocks else { unreachable!() };
		Arc::make_mut(blocks)[index] = state as u16;
		self.non_air = self.non_air + !is_air(state) as u16 - !is_air(old) as u16;
		self.fluids = self.fluids + is_fluid(state) as u16 - is_fluid(old) as u16;
		old
	}

	/// True if the section has only air.
	pub fn is_empty(&self) -> bool {
		self.non_air == 0
	}

	/// Iterate through this section's states in YZX order, with X changing fastest.
	pub fn block_states(&self) -> impl Iterator<Item = u16> + '_ {
		(0..SECTION_BLOCKS).map(|index| self.get(index) as u16)
	}

	/// A section from its block states (YZX order) and its biomes. The states must be valid
	/// state IDs.
	pub(crate) fn from_states(states: Box<[u16; SECTION_BLOCKS]>, biomes: [u16; SECTION_BIOMES]) -> Self {
		let first = states[0];
		let mut out = Self::filled(first as i32);
		out.biomes = biomes;
		if states.iter().any(|s| *s != first) {
			// Look up each different state one time: `is_fluid` searches the block table.
			let mut counts: HashMap<u16, u16> = HashMap::new();
			for run in states.chunk_by(|a, b| a == b) {
				*counts.entry(run[0]).or_default() += run.len() as u16;
			}
			out.non_air = counts.iter().filter(|(s, _)| !is_air(**s as i32)).map(|(_, n)| *n).sum();
			out.fluids = counts.iter().filter(|(s, _)| is_fluid(**s as i32)).map(|(_, n)| *n).sum();
			out.blocks = Blocks::Full(Arc::from(states));
		}
		out
	}

	/// A section with one state and the given biomes.
	pub(crate) fn uniform(state: i32, biomes: [u16; SECTION_BIOMES]) -> Self {
		let mut out = Self::filled(state);
		out.biomes = biomes;
		out
	}

	/// The state of all blocks, if they are all the same and the section is stored as one value.
	pub(crate) fn single_state(&self) -> Option<i32> {
		match self.blocks {
			Blocks::Single(state) => Some(state as i32),
			Blocks::Full(_) => None,
		}
	}

	/// The state at a block index (YZX order).
	pub(crate) fn state_at(&self, index: usize) -> i32 {
		self.get(index)
	}

	pub(crate) fn biomes(&self) -> &[u16; SECTION_BIOMES] {
		&self.biomes
	}

	/// True if the two sections have the same blocks for sure, with no compare of each block:
	/// the same single state, or the same shared array.
	pub(crate) fn same_blocks(&self, other: &Section) -> bool {
		match (&self.blocks, &other.blocks) {
			(Blocks::Single(a), Blocks::Single(b)) => a == b,
			(Blocks::Full(a), Blocks::Full(b)) => Arc::ptr_eq(a, b),
			_ => false,
		}
	}

	/// A section from the packet form. Each state must be a valid state ID.
	fn from_packet(section: &ChunkSection) -> anyhow::Result<Self> {
		let states = section.block_states.values(SECTION_BLOCKS).map_err(|e| anyhow::anyhow!("invalid block states: {e}"))?;
		let biome_values = section.biomes.values(SECTION_BIOMES).map_err(|e| anyhow::anyhow!("invalid biomes: {e}"))?;
		if let Some(bad) = states.iter().find(|s| !is_valid_state(**s)) {
			anyhow::bail!("unknown block state ID {bad}");
		}
		let mut biomes = [0u16; SECTION_BIOMES];
		for (biome, value) in biomes.iter_mut().zip(&biome_values) {
			*biome = u16::try_from(*value).map_err(|_| anyhow::anyhow!("invalid biome ID {value}"))?;
		}
		let mut blocks = Box::new([0u16; SECTION_BLOCKS]);
		for (block, state) in blocks.iter_mut().zip(&states) {
			*block = *state as u16;
		}
		Ok(Self::from_states(blocks, biomes))
	}

	fn to_packet(&self) -> ChunkSection {
		let block_states = match &self.blocks {
			Blocks::Single(state) => PalletedContainer::single_valued(VarInt(*state as i32)),
			Blocks::Full(blocks) => {
				let values: Vec<i32> = blocks.iter().map(|b| *b as i32).collect();
				PalletedContainer::from_values(&values, PaletteFormatType::BLOCKS).expect("valid state IDs always fit the direct palette")
			}
		};
		let biomes: Vec<i32> = self.biomes.iter().map(|b| *b as i32).collect();
		ChunkSection {
			block_count: self.non_air as i16,
			fluid_count: self.fluids as i16,
			block_states,
			biomes: PalletedContainer::from_values(&biomes, PaletteFormatType::BIOMES).expect("biome IDs fit the direct palette"),
		}
	}
}

/// One chunk column: the sections from the bottom to the top of the dimension.
///
/// `x` and `z` in the block methods are local (0 to 15). `y` is the world Y.
#[derive(Debug, Clone)]
pub struct Chunk {
	pos: ChunkPos,
	min_y: i32,
	sections: Vec<Section>,
	/// The changed block indices of each section, since the last sync pass. Only kept while
	/// `track` is true.
	changes: Vec<Vec<u16>>,
	track: bool,
	/// True after a block change, until a save. This is not the same as `changes`: the sync pass
	/// clears `changes` each tick, but this flag stays set until the chunk is saved.
	needs_save: bool,
	/// A generated or template chunk that has not been written to the loader.
	pub(crate) unstored: bool,
	/// True if the loader could not read the saved chunk, so the generator made it. The instance
	/// never saves this chunk, so the saved data stays on disk.
	save_blocked: bool,
	/// The blocks (`section << 12 | index`) that changed to a state with other light properties,
	/// since the light engine read them. Only kept while `track` is true.
	light_changes: Vec<u32>,
	/// The block stamp of the instance when the chunk was loaded or last sent its block changes
	/// (see `Instance::block_stamp`). The path cache uses it to find changed chunks.
	pub(crate) stamp: u64,
	/// The block entities, by position.
	block_entities: BTreeMap<BlockEntityKey, BlockEntity>,
	/// The block entities that changed since the last sync pass (only kept while `track` is true).
	/// A removed block entity is not in the list: the block change removes it on the client.
	block_entity_changes: Vec<BlockEntityKey>,
	/// The entities that the generator made with the chunk, until the instance spawns them.
	generated_entities: Vec<GeneratedEntity>,
	/// The latest saved entity snapshots, including an empty list when a save clears them.
	saved_entities: Option<Vec<NbtCompound>>,
}

impl Chunk {
	/// A chunk of air with biome 0.
	pub fn new(pos: ChunkPos, dimension: &DimensionType) -> Self {
		let count = dimension.section_count();
		Self::from_sections(pos, dimension.min_y, vec![Section::filled(AIR); count])
	}

	/// A chunk from the chunk data of a Chunk Data and Update Light packet (for example, from a
	/// loader that converts a file format to the packet form). The packet must have one section
	/// for each section of the dimension.
	pub fn from_packet_data(pos: ChunkPos, dimension: &DimensionType, data: &ChunkData) -> anyhow::Result<Self> {
		let sections = &data.data.data;
		if sections.len() != dimension.section_count() {
			anyhow::bail!("the chunk has {} sections, and the dimension has {}", sections.len(), dimension.section_count());
		}
		let mut chunk = Self::new(pos, dimension);
		for (i, section) in sections.iter().enumerate() {
			chunk.sections[i] = Section::from_packet(section).map_err(|e| anyhow::anyhow!("section {i}: {e:#}"))?;
		}
		for entity in data.block_entities.slice() {
			let kind = u16::try_from(entity.typ.0).ok().filter(|k| (*k as usize) < BLOCK_ENTITY_TYPES.len());
			let Some(kind) = kind else { anyhow::bail!("unknown block entity type ID {}", entity.typ.0) };
			let y = entity.y as i32;
			if y < chunk.min_y || y >= chunk.max_y() {
				anyhow::bail!("a block entity at Y {y} is outside the dimension");
			}
			let mut data = entity.data.clone();
			data.root_name = None;
			chunk.block_entities.insert(
				(y, entity.packed_xz.z(), entity.packed_xz.x()),
				BlockEntity {
					kind,
					data,
				},
			);
		}
		Ok(chunk)
	}

	pub fn pos(&self) -> ChunkPos {
		self.pos
	}

	pub fn min_y(&self) -> i32 {
		self.min_y
	}

	/// The Y above the highest block.
	pub fn max_y(&self) -> i32 {
		self.min_y + self.sections.len() as i32 * 16
	}

	pub fn sections(&self) -> &[Section] {
		&self.sections
	}

	/// A chunk from its sections, from the bottom up.
	pub(crate) fn from_sections(pos: ChunkPos, min_y: i32, sections: Vec<Section>) -> Self {
		Self {
			pos,
			min_y,
			changes: vec![Vec::new(); sections.len()],
			sections,
			track: false,
			needs_save: false,
			unstored: true,
			save_blocked: false,
			light_changes: Vec::new(),
			stamp: 0,
			block_entities: BTreeMap::new(),
			block_entity_changes: Vec::new(),
			generated_entities: Vec::new(),
			saved_entities: None,
		}
	}

	/// The same blocks and biomes at another position (for example, a template chunk that an
	/// instance uses). The copy shares the block arrays, so it is cheap.
	pub fn copy_at(&self, pos: ChunkPos) -> Chunk {
		let mut copy = self.save_copy();
		copy.pos = pos;
		copy.saved_entities = None;
		copy
	}

	/// Make the blocks and biomes the same as `base` (a chunk of the same height), and record
	/// each block that changes, so that the sync pass sends it. The save flag is cleared. Returns
	/// the number of changed blocks.
	pub(crate) fn reset_to(&mut self, base: &Chunk) -> usize {
		let mut changed = 0;
		for (i, (section, from)) in self.sections.iter_mut().zip(&base.sections).enumerate() {
			if !section.same_blocks(from) {
				for index in 0..SECTION_BLOCKS {
					let (old, new) = (section.get(index), from.get(index));
					if old != new {
						changed += 1;
						if self.track {
							self.changes[i].push(index as u16);
							if light_differs(old, new) {
								self.light_changes.push((i as u32) << 12 | index as u32);
							}
						}
					}
				}
			}
			// Share the arrays of the base again, so that the next reset is fast.
			section.clone_from(from);
		}
		if self.block_entities != base.block_entities {
			if self.track {
				self.block_entity_changes.extend(base.block_entities.keys().copied());
			}
			self.block_entities.clone_from(&base.block_entities);
		}
		self.needs_save = false;
		changed
	}

	fn locate(&self, x: u8, y: i32, z: u8) -> Option<(usize, usize)> {
		if x > 15 || z > 15 || y < self.min_y || y >= self.max_y() {
			return None;
		}
		let rel = (y - self.min_y) as usize;
		Some((rel >> 4, block_index(x as usize, rel & 15, z as usize)))
	}

	/// The block state at a local position, or `None` if `y` is outside the dimension.
	pub fn block(&self, x: u8, y: i32, z: u8) -> Option<i32> {
		let (section, index) = self.locate(x, y, z)?;
		Some(self.sections[section].get(index))
	}

	/// Set a block and return the old state, or `None` if `y` is outside the dimension. If the
	/// block changes to another block (not only another state of the same block), its block entity
	/// is removed, as vanilla does.
	///
	/// This does not check that `state` is a valid state ID. `Instance::set_block` does.
	pub fn set_block(&mut self, x: u8, y: i32, z: u8, state: i32) -> Option<i32> {
		let (section, index) = self.locate(x, y, z)?;
		let old = self.sections[section].set(index, state);
		if old != state {
			if !self.block_entities.is_empty() && block::block_index(old) != block::block_index(state) {
				self.block_entities.remove(&(y, z, x));
			}
			if self.track {
				self.changes[section].push(index as u16);
				self.needs_save = true;
				if light_differs(old, state) {
					self.light_changes.push((section as u32) << 12 | index as u32);
				}
			}
		}
		Some(old)
	}

	/// The block entity at a local position.
	pub fn block_entity(&self, x: u8, y: i32, z: u8) -> Option<&BlockEntity> {
		self.block_entities.get(&(y, z, x))
	}

	/// The block entity at a local position, to change its data. The change is not sent to the
	/// clients and does not mark the chunk for a save: use `set_block_entity` for that.
	pub fn block_entity_mut(&mut self, x: u8, y: i32, z: u8) -> Option<&mut BlockEntity> {
		self.block_entities.get_mut(&(y, z, x))
	}

	/// Set the block entity at a local position, and return the old one. Nothing is set if the
	/// position is outside the chunk. The chunk does not check that the block has this type of
	/// block entity.
	pub fn set_block_entity(&mut self, x: u8, y: i32, z: u8, entity: BlockEntity) -> Option<BlockEntity> {
		self.locate(x, y, z)?;
		if self.track {
			self.block_entity_changes.push((y, z, x));
			self.needs_save = true;
		}
		self.block_entities.insert((y, z, x), entity)
	}

	/// Remove the block entity at a local position, and return it.
	pub fn remove_block_entity(&mut self, x: u8, y: i32, z: u8) -> Option<BlockEntity> {
		let removed = self.block_entities.remove(&(y, z, x));
		if removed.is_some() && self.track {
			self.needs_save = true;
		}
		removed
	}

	/// The block entities, with their local positions `(x, y, z)`, in block order (Y, then Z,
	/// then X).
	pub fn block_entities(&self) -> impl Iterator<Item = ((u8, i32, u8), &BlockEntity)> {
		self.block_entities.iter().map(|((y, z, x), e)| ((*x, *y, *z), e))
	}

	/// The block entities that changed since the last call, with their local positions.
	pub(crate) fn take_block_entity_changes(&mut self) -> Vec<((u8, i32, u8), BlockEntity)> {
		let mut keys = std::mem::take(&mut self.block_entity_changes);
		keys.sort_unstable();
		keys.dedup();
		keys.into_iter().filter_map(|k| self.block_entities.get(&k).map(|e| ((k.2, k.0, k.1), e.clone()))).collect()
	}

	/// Add an entity that the generator made with this chunk.
	pub fn add_generated_entity(&mut self, entity: GeneratedEntity) {
		self.generated_entities.push(entity);
	}

	/// The entities that the generator made with this chunk and the instance did not spawn yet.
	pub fn generated_entities(&self) -> &[GeneratedEntity] {
		&self.generated_entities
	}

	/// Take the entities that the generator made with this chunk.
	pub fn take_generated_entities(&mut self) -> Vec<GeneratedEntity> {
		std::mem::take(&mut self.generated_entities)
	}

	/// Saved entity snapshots for the chunk loader. `None` means no entity snapshot was written.
	pub fn saved_entities(&self) -> Option<&[NbtCompound]> {
		self.saved_entities.as_deref()
	}

	/// Supply the entity snapshots when reading a chunk from storage.
	pub fn set_saved_entities(&mut self, entities: Vec<NbtCompound>) {
		self.saved_entities = Some(entities);
	}

	pub(crate) fn update_saved_entities(&mut self, entities: Vec<NbtCompound>) {
		if self.saved_entities().unwrap_or_default() != entities {
			self.set_saved_entities(entities);
			self.set_needs_save(true);
		}
	}

	/// Fill one section (index 0 is the bottom section) with one state. This is fast and does not
	/// record changes, so it is for generators.
	pub fn fill_section(&mut self, section: usize, state: i32) {
		if let Some(s) = self.sections.get_mut(section) {
			let biomes = s.biomes;
			*s = Section::filled(state);
			s.biomes = biomes;
		}
	}

	/// Set the biome (an index in the `minecraft:worldgen/biome` registry) of all cells.
	pub fn fill_biome(&mut self, biome: i32) {
		for s in &mut self.sections {
			s.biomes = [biome as u16; SECTION_BIOMES];
		}
	}

	/// Set the biome of the 4 x 4 x 4 cell that holds a local block position.
	pub fn set_biome(&mut self, x: u8, y: i32, z: u8, biome: i32) {
		if let Some((section, _)) = self.locate(x, y, z) {
			let rel = ((y - self.min_y) & 15) as usize;
			let cell = ((rel >> 2) << 4) | (((z as usize) >> 2) << 2) | ((x as usize) >> 2);
			self.sections[section].biomes[cell] = biome as u16;
		}
	}

	/// The biome (an index in the `minecraft:worldgen/biome` registry) of the 4 x 4 x 4 cell that
	/// holds a local block position, or `None` if `y` is outside the dimension.
	pub fn biome(&self, x: u8, y: i32, z: u8) -> Option<i32> {
		let (section, _) = self.locate(x, y, z)?;
		let rel = ((y - self.min_y) & 15) as usize;
		let cell = ((rel >> 2) << 4) | (((z as usize) >> 2) << 2) | ((x as usize) >> 2);
		Some(self.sections[section].biomes[cell] as i32)
	}

	/// Copy the blocks, biomes, block entities and generated entities of another chunk of the same
	/// height (a template). Changes are not recorded.
	pub fn copy_from(&mut self, other: &Chunk) {
		self.min_y = other.min_y;
		self.sections.clone_from(&other.sections);
		self.changes = vec![Vec::new(); self.sections.len()];
		self.block_entities.clone_from(&other.block_entities);
		self.block_entity_changes.clear();
		self.generated_entities.clone_from(&other.generated_entities);
	}

	/// True if a block changed after the last save (or after the load).
	pub fn needs_save(&self) -> bool {
		self.needs_save && !self.save_blocked
	}

	pub(crate) fn set_needs_save(&mut self, value: bool) {
		self.needs_save = value;
	}

	/// True if the chunk has changes but is never saved (its load failed). It stays in memory,
	/// so that the changes stay while the server runs.
	pub(crate) fn has_blocked_changes(&self) -> bool {
		self.save_blocked && self.needs_save
	}

	pub(crate) fn block_save(&mut self) {
		self.save_blocked = true;
	}

	pub(crate) fn save_blocked(&self) -> bool {
		self.save_blocked
	}

	/// A copy for a save: the blocks, biomes and block entities, with no recorded changes and no
	/// generated spawn requests. Saved entity snapshots are included.
	pub(crate) fn save_copy(&self) -> Chunk {
		let mut copy = Chunk::from_sections(self.pos, self.min_y, self.sections.clone());
		copy.unstored = self.unstored;
		copy.block_entities.clone_from(&self.block_entities);
		copy.saved_entities.clone_from(&self.saved_entities);
		copy
	}

	/// Start to record block changes for the sync pass. The instance calls this after the chunk
	/// is generated or loaded.
	pub(crate) fn start_tracking(&mut self) {
		self.track = true;
	}

	/// The world positions of the blocks that changed to a state with other light properties
	/// since the last call. A block can be in the list more than one time.
	pub(crate) fn take_light_changes(&mut self) -> Vec<(i32, i32, i32)> {
		let (bx, bz) = (self.pos.x * 16, self.pos.z * 16);
		self.light_changes
			.drain(..)
			.map(|change| {
				let (section, index) = ((change >> 12) as i32, (change & 0xFFF) as i32);
				(bx + (index & 15), self.min_y + section * 16 + (index >> 8), bz + ((index >> 4) & 15))
			})
			.collect()
	}

	pub(crate) fn has_light_changes(&self) -> bool {
		!self.light_changes.is_empty()
	}

	pub(crate) fn has_changes(&self) -> bool {
		self.changes.iter().any(|c| !c.is_empty()) || !self.block_entity_changes.is_empty()
	}

	/// The changed blocks since the last call, for each section index: `(local x, local y,
	/// local z, state)`. A block that changed two times is in the list one time.
	pub(crate) fn take_changes(&mut self) -> Vec<(usize, Vec<ChangedBlock>)> {
		let mut out = Vec::new();
		for (section, changes) in self.changes.iter_mut().enumerate() {
			if changes.is_empty() {
				continue;
			}
			let mut indices = std::mem::take(changes);
			indices.sort_unstable();
			indices.dedup();
			let blocks = indices
				.into_iter()
				.map(|i| {
					let i = i as usize;
					((i & 15) as u8, (i >> 8) as u8, ((i >> 4) & 15) as u8, self.sections[section].get(i))
				})
				.collect();
			out.push((section, blocks));
		}
		out
	}

	/// The section Y (in sections, not blocks) of a section index.
	pub(crate) fn section_y(&self, section: usize) -> i32 {
		(self.min_y >> 4) + section as i32
	}

	/// The chunk data of the Chunk Data and Update Light packet. The block entities have all
	/// their data.
	pub fn to_packet_data(&self) -> ChunkData {
		packet_data(&self.sections, self.block_entities.iter().map(|(key, entity)| (*key, entity.clone())))
	}

	/// A copy of the blocks, biomes and block entities that a chunk packet shows. The copy shares
	/// the block arrays of the sections (copy on write), so it is cheap. A later change to the
	/// chunk copies only the changed section and does not change the snapshot.
	pub(crate) fn snapshot(&self) -> ChunkSnapshot {
		ChunkSnapshot {
			sections: self.sections.clone(),
			block_entities: self.block_entities.iter().map(|(key, entity)| (*key, entity.clone())).collect(),
		}
	}
}

/// The contents of a chunk at one time, for a chunk packet that a worker thread makes. See
/// `Chunk::snapshot`.
#[derive(Debug, Clone)]
pub(crate) struct ChunkSnapshot {
	sections: Vec<Section>,
	block_entities: Vec<(BlockEntityKey, BlockEntity)>,
}

impl ChunkSnapshot {
	/// The chunk data of the Chunk Data and Update Light packet, the same as
	/// `Chunk::to_packet_data` at the time of the snapshot. This makes the palettes of each
	/// section, so it runs on a worker thread.
	pub(crate) fn into_packet_data(self) -> ChunkData {
		packet_data(&self.sections, self.block_entities)
	}
}

/// The chunk data of a chunk packet from its sections and block entities.
fn packet_data(sections: &[Section], block_entities: impl IntoIterator<Item = (BlockEntityKey, BlockEntity)>) -> ChunkData {
	let block_entities = block_entities
		.into_iter()
		.filter_map(|((y, z, x), entity)| {
			Some(packet::BlockEntity {
				packed_xz: PackedXZ::new(x, z).ok()?,
				y: i16::try_from(y).ok()?,
				typ: VarInt(entity.kind as i32),
				data: entity.data,
			})
		})
		.collect();
	ChunkData {
		heightmaps: PrefixedArray::new(vec![]),
		data: ChunkByteData {
			data: sections.iter().map(Section::to_packet).collect(),
		},
		block_entities: PrefixedArray::new(block_entities),
	}
}

/// True if two states have other light properties (emission, dampening or faces), so that a
/// change between them can change the light.
fn light_differs(a: i32, b: i32) -> bool {
	STATE_LIGHT[a as usize] != STATE_LIGHT[b as usize] || STATE_LIGHT_OCCLUSION[a as usize] != STATE_LIGHT_OCCLUSION[b as usize]
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{STONE, WATER};

	fn chunk() -> Chunk {
		Chunk::new(ChunkPos::new(0, 0), &DimensionType::OVERWORLD)
	}

	#[test]
	fn get_and_set_blocks() {
		let mut c = chunk();
		assert_eq!(c.block(0, -64, 0), Some(AIR));
		assert_eq!(c.block(0, -65, 0), None);
		assert_eq!(c.block(0, 320, 0), None);
		assert_eq!(c.block(16, 0, 0), None);

		assert_eq!(c.set_block(3, 5, 7, STONE), Some(AIR));
		assert_eq!(c.block(3, 5, 7), Some(STONE));
		assert_eq!(c.block(3, 6, 7), Some(AIR));
		let section = &c.sections()[(5 + 64) / 16];
		assert_eq!(section.non_air, 1);

		c.set_block(3, 5, 7, WATER);
		let section = &c.sections()[(5 + 64) / 16];
		assert_eq!((section.non_air, section.fluids), (1, 1));
		c.set_block(3, 5, 7, AIR);
		assert!(c.sections()[(5 + 64) / 16].is_empty());
	}

	#[test]
	fn changes_are_tracked_after_start() {
		let mut c = chunk();
		c.set_block(0, 0, 0, STONE);
		assert!(!c.has_changes() && !c.needs_save, "a generator change is not tracked");

		c.start_tracking();
		c.set_block(1, 0, 2, STONE);
		c.set_block(1, 0, 2, AIR);
		c.set_block(1, 0, 2, STONE);
		c.set_block(1, 0, 2, STONE);
		assert!(c.needs_save());
		let changes = c.take_changes();
		assert_eq!(changes, vec![(4, vec![(1, 0, 2, STONE)])]);
		assert_eq!(c.section_y(4), 0);
		assert!(!c.has_changes());
	}

	#[test]
	fn packet_has_the_blocks() {
		let mut c = chunk();
		c.fill_section(0, STONE);
		c.set_block(0, 0, 0, STONE);
		let data = c.to_packet_data();
		assert_eq!(data.data.data.len(), 24);
		assert_eq!(data.data.data[0].block_count, 4096);
		assert_eq!(data.data.data[4].block_count, 1);
		let values = data.data.data[4].block_states.values(4096).unwrap();
		assert_eq!(values[0], STONE);
		assert_eq!(values[1], AIR);
	}

	#[test]
	fn packet_data_round_trip() {
		let mut c = chunk();
		c.fill_section(0, STONE);
		c.set_block(3, 5, 7, WATER);
		c.set_biome(0, 0, 0, 7);
		let back = Chunk::from_packet_data(ChunkPos::new(2, 3), &DimensionType::OVERWORLD, &c.to_packet_data()).unwrap();
		assert_eq!(back.pos(), ChunkPos::new(2, 3));
		assert_eq!(back.block(0, -64, 0), Some(STONE));
		assert_eq!(back.block(3, 5, 7), Some(WATER));
		assert_eq!(back.block(3, 6, 7), Some(AIR));
		let section = &back.sections()[(5 + 64) / 16];
		assert_eq!((section.non_air, section.fluids), (1, 1));
		assert!(matches!(back.sections()[1].blocks, Blocks::Single(_)));
		assert_eq!(back.sections()[4].biomes[0], 7);
		assert!(!back.needs_save());
		assert!(Chunk::from_packet_data(ChunkPos::default(), &DimensionType::THE_END, &c.to_packet_data()).is_err());
	}

	#[test]
	fn a_snapshot_keeps_the_blocks_at_its_time() {
		let mut c = chunk();
		c.set_block(0, 0, 0, STONE);
		let before = c.to_packet_data();
		let snapshot = c.snapshot();
		assert!(snapshot.sections[4].same_blocks(&c.sections()[4]), "the snapshot shares the array");

		c.start_tracking();
		c.set_block(1, 0, 0, STONE);
		assert!(!snapshot.sections[4].same_blocks(&c.sections()[4]), "the change copies the section");
		assert_eq!(snapshot.into_packet_data(), before);
		assert_ne!(c.to_packet_data(), before);
	}

	#[test]
	fn copies_share_sections_until_a_change() {
		let mut base = chunk();
		base.set_block(0, 0, 0, STONE);
		let mut copy = base.copy_at(ChunkPos::new(4, 4));
		assert_eq!(copy.pos(), ChunkPos::new(4, 4));
		assert!(copy.sections()[4].same_blocks(&base.sections()[4]), "the copy shares the array");

		copy.start_tracking();
		copy.set_block(1, 0, 0, STONE);
		assert!(!copy.sections()[4].same_blocks(&base.sections()[4]));
		assert_eq!(base.block(1, 0, 0), Some(AIR), "the base does not change");
		assert_eq!(copy.block(0, 0, 0), Some(STONE));
		copy.set_block(2, 100, 0, STONE);
		copy.take_changes();

		assert_eq!(copy.reset_to(&base), 2);
		assert_eq!(copy.block(1, 0, 0), Some(AIR));
		assert_eq!(copy.block(2, 100, 0), Some(AIR));
		assert!(!copy.needs_save());
		let changes = copy.take_changes();
		assert_eq!(changes, vec![(4, vec![(1, 0, 0, AIR)]), (10, vec![(2, 4, 0, AIR)])]);
		assert!(copy.sections().iter().zip(base.sections()).all(|(a, b)| a.same_blocks(b)));
		assert_eq!(copy.reset_to(&base), 0);
	}

	fn chest_data(table: &str) -> NbtCompound {
		let mut data = NbtCompound::new_no_name();
		data.add("LootTable", table);
		data
	}

	#[test]
	fn block_entities_go_with_the_blocks() {
		let chest = crate::instance::block::default_state("chest").unwrap();
		let east_chest = crate::instance::block::with_property(chest, "facing", "east").unwrap();
		let mut c = chunk();
		c.set_block(1, 70, 2, chest);
		c.set_block_entity(1, 70, 2, BlockEntity::new("minecraft:chest", chest_data("minecraft:chests/simple_dungeon")).unwrap());
		c.set_block_entity(3, 70, 2, BlockEntity::empty("chest").unwrap());
		assert!(BlockEntity::empty("minecraft:no_such_type").is_none());
		assert!(c.set_block_entity(0, 400, 0, BlockEntity::empty("chest").unwrap()).is_none());
		assert_eq!(c.block_entities().count(), 2, "the Y outside the dimension is not set");

		let back = Chunk::from_packet_data(c.pos(), &DimensionType::OVERWORLD, &c.to_packet_data()).unwrap();
		let entity = back.block_entity(1, 70, 2).unwrap();
		assert_eq!(entity.kind(), "minecraft:chest");
		assert_eq!(entity.data, chest_data("minecraft:chests/simple_dungeon"));
		let copy = c.save_copy();
		assert_eq!(copy.block_entity(1, 70, 2), c.block_entity(1, 70, 2));

		c.set_block(1, 70, 2, east_chest);
		assert!(c.block_entity(1, 70, 2).is_some(), "another state of the same block keeps it");
		c.set_block(1, 70, 2, STONE);
		assert!(c.block_entity(1, 70, 2).is_none(), "another block removes it");
		assert_eq!(c.remove_block_entity(3, 70, 2).map(|e| e.kind()), Some("minecraft:chest"));
	}

	#[test]
	fn block_entity_changes_are_tracked() {
		let mut c = chunk();
		c.set_block_entity(0, 0, 0, BlockEntity::empty("chest").unwrap());
		assert!(!c.has_changes(), "a generator change is not tracked");
		c.start_tracking();
		c.set_block_entity(4, 1, 5, BlockEntity::new("chest", chest_data("a")).unwrap());
		c.set_block_entity(4, 1, 5, BlockEntity::new("chest", chest_data("b")).unwrap());
		assert!(c.has_changes() && c.needs_save());
		let changes = c.take_block_entity_changes();
		assert_eq!(changes.len(), 1);
		assert_eq!(changes[0].0, (4, 1, 5));
		assert_eq!(changes[0].1.data, chest_data("b"));
		assert!(!c.has_changes());
	}

	#[test]
	fn generated_entities_are_taken_once() {
		let mut c = chunk();
		let crystal = EntityType::from_name("end_crystal").unwrap();
		c.add_generated_entity(GeneratedEntity::new(crystal, Vec3::new(1.5, 70.0, 2.5)));
		let mut copy = chunk();
		copy.copy_from(&c);
		assert_eq!(copy.generated_entities().len(), 1, "a generator copy keeps them");
		assert!(c.save_copy().generated_entities().is_empty(), "a save does not");
		assert_eq!(copy.take_generated_entities()[0].kind, crystal);
		assert!(copy.generated_entities().is_empty());
	}

	#[test]
	fn biome_cells() {
		let mut c = chunk();
		c.fill_biome(3);
		c.set_biome(15, -64, 0, 7);
		assert_eq!(c.sections()[0].biomes[3], 7);
		assert_eq!(c.sections()[0].biomes[0], 3);
	}
}
