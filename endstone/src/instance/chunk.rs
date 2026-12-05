//! The block model of a chunk column. An instance keeps its loaded chunks as `Chunk` values,
//! and makes the chunk packets from them.

use crate::instance::block::{is_air, is_fluid, is_valid_state};
use crate::instance::dimension::DimensionType;
use sandstone::protocol::game::world::block_state_table::{STATE_LIGHT, STATE_LIGHT_OCCLUSION};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::game::world::chunk::{ChunkByteData, ChunkData, ChunkSection, PaletteFormatType, PalletedContainer};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::HashMap;
use std::sync::Arc;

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
	fn same_blocks(&self, other: &Section) -> bool {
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
}

impl Chunk {
	/// A chunk of air with biome 0.
	pub fn new(pos: ChunkPos, dimension: &DimensionType) -> Self {
		let count = dimension.section_count();
		Self {
			pos,
			min_y: dimension.min_y,
			sections: vec![Section::filled(AIR); count],
			changes: vec![Vec::new(); count],
			track: false,
			needs_save: false,
			unstored: true,
			save_blocked: false,
			light_changes: Vec::new(),
			stamp: 0,
		}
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
		}
	}

	/// The same blocks and biomes at another position (for example, a template chunk that an
	/// instance uses). The copy shares the block arrays, so it is cheap.
	pub fn copy_at(&self, pos: ChunkPos) -> Chunk {
		let mut copy = self.save_copy();
		copy.pos = pos;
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

	/// Set a block and return the old state, or `None` if `y` is outside the dimension.
	///
	/// This does not check that `state` is a valid state ID. `Instance::set_block` does.
	pub fn set_block(&mut self, x: u8, y: i32, z: u8, state: i32) -> Option<i32> {
		let (section, index) = self.locate(x, y, z)?;
		let old = self.sections[section].set(index, state);
		if old != state && self.track {
			self.changes[section].push(index as u16);
			self.needs_save = true;
			if light_differs(old, state) {
				self.light_changes.push((section as u32) << 12 | index as u32);
			}
		}
		Some(old)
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

	/// Copy the blocks and biomes of another chunk of the same height (a template). Changes
	/// are not recorded.
	pub fn copy_from(&mut self, other: &Chunk) {
		self.min_y = other.min_y;
		self.sections.clone_from(&other.sections);
		self.changes = vec![Vec::new(); self.sections.len()];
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

	/// A copy for a save: the blocks and biomes only, with no recorded changes.
	pub(crate) fn save_copy(&self) -> Chunk {
		Chunk {
			pos: self.pos,
			min_y: self.min_y,
			sections: self.sections.clone(),
			changes: vec![Vec::new(); self.sections.len()],
			track: false,
			needs_save: false,
			unstored: self.unstored,
			save_blocked: false,
			light_changes: Vec::new(),
			stamp: 0,
		}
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
		self.changes.iter().any(|c| !c.is_empty())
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

	/// The chunk data of the Chunk Data and Update Light packet.
	pub fn to_packet_data(&self) -> ChunkData {
		ChunkData {
			heightmaps: PrefixedArray::new(vec![]),
			data: ChunkByteData {
				data: self.sections.iter().map(Section::to_packet).collect(),
			},
			block_entities: PrefixedArray::new(vec![]),
		}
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

	#[test]
	fn biome_cells() {
		let mut c = chunk();
		c.fill_biome(3);
		c.set_biome(15, -64, 0, 7);
		assert_eq!(c.sections()[0].biomes[3], 7);
		assert_eq!(c.sections()[0].biomes[0], 3);
	}
}
