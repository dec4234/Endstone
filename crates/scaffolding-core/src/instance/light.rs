//! The light engine: sky light and block light for each block, calculated from the blocks.
//!
//! The rules are the vanilla rules, so the client agrees with the server:
//!
//! - A block that gives light (a torch: 14) has that block light. Sky light is 15 above the world.
//! - Light loses `max(1, dampening)` levels for each step into a block. Dampening is 0 for air and
//!   glass, 1 for water and leaves, and 15 for full blocks such as stone.
//! - Sky light of level 15 goes down with no loss through blocks with dampening 0.
//! - Light cannot go between two blocks if their two touching faces together cover the full face
//!   (slabs, stairs, snow layers and other blocks that use their shape for light).
//!
//! An instance lights a chunk just before it sends the chunk for the first time ("lit" chunks).
//! Light goes only into lit chunks. When a chunk becomes lit, the light at its borders goes across
//! in the two directions. The light is then correct for all lit chunks. Block changes in lit chunks
//! are collected and processed at the end of the tick: first the old light is removed around the
//! changed blocks, then the light is added again from the sources and from the light around.
//!
//! The light of a new chunk is calculated in two steps. First the chunk is lit alone, as if no
//! other chunk is lit (`light_alone`). This step reads only a copy of the blocks of the chunk, so
//! a worker thread can do it. Then the instance adds the light (`Engine::add_lit`): the light at
//! the borders with the lit neighbors goes across in the two directions. The result is the same as
//! with one step, because light only goes to the highest level that its sources give.

use crate::instance::chunk::{Chunk, ChunkPos, SECTION_BLOCKS, Section};
use crate::instance::dimension::DimensionType;
use sandstone::protocol::game::world::block_state_table::{LIGHT_OCCLUSION_SHAPES, STATE_LIGHT, STATE_LIGHT_OCCLUSION};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::game::world::chunk::{LightArray, LightData};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::util::java::bitset::BitSet;
use slotmap::{SlotMap, new_key_type};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// How an instance gets the light of its blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lighting {
	/// The server calculates sky light and block light from the blocks, and updates it when
	/// blocks change. This is the default.
	#[default]
	Calculated,
	/// No calculation: full light everywhere, also in caves. In a dimension with a sky, this is
	/// sky light 15. In a dimension with no sky (the nether, the end), this is block light 15.
	/// Use this for maps that do not need light: it costs nothing.
	FullBright,
}

/// The light values of one section: 4096 values of 0 to 15.
#[derive(Debug, Clone)]
enum Nibbles {
	/// All values are the same.
	Uniform(u8),
	/// Two values in each byte. The block index is the same as for blocks (YZX). An even index
	/// is the low 4 bits (the vanilla and protocol order). The array is shared (copy on write), so
	/// a copy of the light for a chunk packet is cheap.
	Full(Arc<[u8; SECTION_BLOCKS / 2]>),
}

impl Nibbles {
	fn get(&self, index: usize) -> u8 {
		match self {
			Nibbles::Uniform(value) => *value,
			Nibbles::Full(data) => (data[index >> 1] >> ((index & 1) << 2)) & 15,
		}
	}

	/// Set one value. Returns true if it changed.
	fn set(&mut self, index: usize, value: u8) -> bool {
		if self.get(index) == value {
			return false;
		}
		if let Nibbles::Uniform(fill) = *self {
			*self = Nibbles::Full(Arc::new([fill | fill << 4; SECTION_BLOCKS / 2]));
		}
		let Nibbles::Full(data) = self else { unreachable!() };
		let data = Arc::make_mut(data);
		let shift = (index & 1) << 2;
		data[index >> 1] = (data[index >> 1] & !(15 << shift)) | (value << shift);
		true
	}

	/// The 2048 bytes of the protocol, or `None` if all values are 0.
	fn bytes(&self) -> Option<Vec<u8>> {
		match self {
			Nibbles::Uniform(0) => None,
			Nibbles::Uniform(value) => Some(vec![value | value << 4; SECTION_BLOCKS / 2]),
			Nibbles::Full(data) => data.iter().any(|b| *b != 0).then(|| data.to_vec()),
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Sky,
	Block,
}

/// The light of one lit chunk.
#[derive(Debug, Clone)]
pub(crate) struct ChunkLight {
	/// One entry for each section. Empty in a dimension with no sky.
	sky: Vec<Nibbles>,
	block: Vec<Nibbles>,
	/// The sections with a change that the clients do not have.
	dirty: Vec<bool>,
	/// Changes when the clients get new light for this chunk: when the chunk becomes lit and when
	/// its changes go out (`LightStore::take_updates`). A chunk packet with an older revision is
	/// out of date.
	revision: u64,
}

impl ChunkLight {
	fn new(sections: usize, has_sky: bool) -> Self {
		Self {
			sky: if has_sky {
				vec![Nibbles::Uniform(0); sections]
			} else {
				Vec::new()
			},
			block: vec![Nibbles::Uniform(0); sections],
			dirty: vec![false; sections],
			revision: 0,
		}
	}

	fn layer(&self, kind: Kind) -> &[Nibbles] {
		match kind {
			Kind::Sky => &self.sky,
			Kind::Block => &self.block,
		}
	}

	fn layer_mut(&mut self, kind: Kind) -> &mut [Nibbles] {
		match kind {
			Kind::Sky => &mut self.sky,
			Kind::Block => &mut self.block,
		}
	}
}

new_key_type! {
	struct LightKey;
}

/// The light of the lit chunks of one instance.
#[derive(Default)]
pub(crate) struct LightStore {
	keys: HashMap<ChunkPos, LightKey>,
	lights: SlotMap<LightKey, ChunkLight>,
	/// The last light revision. `clear` does not reset it, so a revision is never used twice.
	last_revision: u64,
}

impl LightStore {
	pub(crate) fn is_lit(&self, pos: ChunkPos) -> bool {
		self.keys.contains_key(&pos)
	}

	pub(crate) fn remove(&mut self, pos: ChunkPos) {
		if let Some(key) = self.keys.remove(&pos) {
			self.lights.remove(key);
		}
	}

	pub(crate) fn clear(&mut self) {
		self.keys.clear();
		self.lights.clear();
	}

	fn next_revision(&mut self) -> u64 {
		self.last_revision += 1;
		self.last_revision
	}

	/// The light revision of a lit chunk (see `ChunkLight::revision`).
	pub(crate) fn revision(&self, pos: ChunkPos) -> Option<u64> {
		self.get(pos).map(|light| light.revision)
	}

	fn get(&self, pos: ChunkPos) -> Option<&ChunkLight> {
		self.keys.get(&pos).map(|key| &self.lights[*key])
	}

	/// The sky light (`sky` true) or block light at a block, if the chunk is lit. `y` must be in
	/// the dimension.
	pub(crate) fn level(&self, sky: bool, x: i32, y: i32, z: i32, min_y: i32) -> Option<u8> {
		let light = self.get(ChunkPos::of_block(x, z))?;
		let (section, index) = local(x, y, z, min_y);
		let layer = if sky {
			&light.sky
		} else {
			&light.block
		};
		Some(layer.get(section).map_or(0, |n| n.get(index)))
	}

	/// The chunks with light changes that the clients do not have, and the Update Light packet
	/// data of the changed sections. This clears the changes.
	pub(crate) fn take_updates(&mut self, dimension: &DimensionType) -> Vec<(ChunkPos, LightData)> {
		let mut out = Vec::new();
		for (pos, key) in &self.keys {
			let light = &mut self.lights[*key];
			if light.dirty.iter().any(|d| *d) {
				out.push((*pos, light_data(light, dimension, Some(&light.dirty))));
				light.dirty.fill(false);
				self.last_revision += 1;
				light.revision = self.last_revision;
			}
		}
		out
	}

	/// A copy of the light of a lit chunk for a full chunk packet. The changes of the chunk stay:
	/// the other clients that have the chunk get them with `take_updates`, and so does this
	/// client, if it gets the packet before them.
	pub(crate) fn snapshot(&self, pos: ChunkPos, dimension: &DimensionType) -> Option<LightSnapshot> {
		Some(LightSnapshot {
			light: self.get(pos)?.clone(),
			dimension: *dimension,
		})
	}
}

/// The light of a lit chunk at one time, for a chunk packet that a worker thread makes. It shares
/// the light arrays with the chunk (copy on write), so it is cheap. A later light change copies
/// only the changed section and does not change the snapshot.
#[derive(Debug, Clone)]
pub(crate) struct LightSnapshot {
	light: ChunkLight,
	dimension: DimensionType,
}

impl LightSnapshot {
	/// The light data of the chunk packet. This copies the light arrays, so it runs on a worker
	/// thread.
	pub(crate) fn into_light_data(self) -> LightData {
		light_data(&self.light, &self.dimension, None)
	}
}

/// Calculate the light of a chunk alone, as if no other chunk is lit. `Engine::add_lit` adds the
/// result to the instance. This reads only `sections`, so it can run on a worker thread.
pub(crate) fn light_alone(pos: ChunkPos, sections: &[Section], dimension: &DimensionType) -> ChunkLight {
	let mut store = LightStore::default();
	let key = store.lights.insert(ChunkLight::new(sections.len(), dimension.has_skylight));
	store.keys.insert(pos, key);
	let mut engine = Engine::with_blocks(BlockSource::One(pos, sections), &mut store, dimension);
	engine.light_own(key, pos, sections);
	store.lights.remove(key).unwrap_or_else(|| ChunkLight::new(sections.len(), dimension.has_skylight))
}

/// The section and the block index of a block in its chunk.
fn local(x: i32, y: i32, z: i32, min_y: i32) -> (usize, usize) {
	let rel = (y - min_y) as usize;
	(rel >> 4, ((rel & 15) << 8) | (((z & 15) as usize) << 4) | (x & 15) as usize)
}

/// The steps to the six neighbors, in the vanilla direction order: down, up, north, south, west,
/// east. The opposite of direction `d` is `d ^ 1`.
const DIRECTIONS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
const DOWN: usize = 0;

fn emission(state: i32) -> u8 {
	(STATE_LIGHT[state as usize] & 15) as u8
}

fn dampening(state: i32) -> u8 {
	((STATE_LIGHT[state as usize] >> 4) & 15) as u8
}

/// True if light cannot go from a block with state `from` to its neighbor with state `to` in
/// direction `d` (vanilla `LightEngine.shapeOccludes`).
fn occludes(from: i32, to: i32, d: usize) -> bool {
	let a = STATE_LIGHT_OCCLUSION[from as usize];
	let b = STATE_LIGHT_OCCLUSION[to as usize];
	if a == 0 && b == 0 {
		return false;
	}
	let a = &LIGHT_OCCLUSION_SHAPES[a as usize][d];
	let b = &LIGHT_OCCLUSION_SHAPES[b as usize][d ^ 1];
	(0..4).all(|i| a[i] | b[i] == u64::MAX)
}

/// The light level that goes into a block with state `to` from a neighbor with `level`, in
/// direction `d`. This does not check the faces (see `occludes`).
fn propagated(kind: Kind, level: u8, to: i32, d: usize) -> u8 {
	let damp = dampening(to);
	if kind == Kind::Sky && d == DOWN && level == 15 && damp == 0 {
		15
	} else {
		level.saturating_sub(damp.max(1))
	}
}

/// One block of a lit chunk.
#[derive(Clone, Copy)]
struct Cell<'a> {
	key: LightKey,
	sections: &'a [Section],
	section: usize,
	index: usize,
}

impl Cell<'_> {
	fn state(&self) -> i32 {
		self.sections[self.section].state_at(self.index)
	}
}

/// The blocks that the engine reads.
#[derive(Clone, Copy)]
enum BlockSource<'a> {
	/// The loaded chunks of an instance.
	Instance(&'a HashMap<ChunkPos, Chunk>),
	/// The sections of one chunk (`light_alone`).
	One(ChunkPos, &'a [Section]),
}

impl<'a> BlockSource<'a> {
	fn sections(self, pos: ChunkPos) -> Option<&'a [Section]> {
		match self {
			BlockSource::Instance(chunks) => chunks.get(&pos).map(Chunk::sections),
			BlockSource::One(own, sections) => (own == pos).then_some(sections),
		}
	}
}

/// The light calculation of one instance: it reads the blocks and changes the light of the lit
/// chunks.
pub(crate) struct Engine<'a> {
	blocks: BlockSource<'a>,
	store: &'a mut LightStore,
	dimension: DimensionType,
	min_y: i32,
	max_y: i32,
	has_sky: bool,
	/// The last chunk that `cell` found. Most steps stay in the same chunk.
	cache: Option<(ChunkPos, LightKey, &'a [Section])>,
}

impl<'a> Engine<'a> {
	pub(crate) fn new(chunks: &'a HashMap<ChunkPos, Chunk>, store: &'a mut LightStore, dimension: &DimensionType) -> Self {
		Self::with_blocks(BlockSource::Instance(chunks), store, dimension)
	}

	fn with_blocks(blocks: BlockSource<'a>, store: &'a mut LightStore, dimension: &DimensionType) -> Self {
		Self {
			blocks,
			store,
			dimension: *dimension,
			min_y: dimension.min_y,
			max_y: dimension.min_y + dimension.height,
			has_sky: dimension.has_skylight,
			cache: None,
		}
	}

	fn kinds(&self) -> &'static [Kind] {
		if self.has_sky {
			&[Kind::Sky, Kind::Block]
		} else {
			&[Kind::Block]
		}
	}

	/// The block at a position, if it is in the dimension and in a lit chunk.
	fn cell(&mut self, x: i32, y: i32, z: i32) -> Option<Cell<'a>> {
		if y < self.min_y || y >= self.max_y {
			return None;
		}
		let pos = ChunkPos::of_block(x, z);
		let (key, sections) = match self.cache {
			Some((cached, key, sections)) if cached == pos => (key, sections),
			_ => {
				let key = *self.store.keys.get(&pos)?;
				let sections = self.blocks.sections(pos)?;
				self.cache = Some((pos, key, sections));
				(key, sections)
			}
		};
		let (section, index) = local(x, y, z, self.min_y);
		Some(Cell {
			key,
			sections,
			section,
			index,
		})
	}

	fn get(&self, kind: Kind, cell: &Cell) -> u8 {
		self.store.lights[cell.key].layer(kind)[cell.section].get(cell.index)
	}

	fn set(&mut self, kind: Kind, cell: &Cell, value: u8) {
		let light = &mut self.store.lights[cell.key];
		if light.layer_mut(kind)[cell.section].set(cell.index, value) {
			light.dirty[cell.section] = true;
		}
	}

	/// The light that a block has with no light from its neighbors: its emission for block light,
	/// and for sky light, the light from above the world into the top layer.
	fn source(&self, kind: Kind, y: i32, state: i32) -> u8 {
		match kind {
			Kind::Block => emission(state),
			Kind::Sky if y == self.max_y - 1 && !occludes(AIR, state, DOWN) => propagated(Kind::Sky, 15, state, DOWN),
			Kind::Sky => 0,
		}
	}

	/// Add light: each queued block gives its light to its neighbors, and each neighbor that gets
	/// more light goes into the queue.
	fn increase(&mut self, kind: Kind, queue: &mut VecDeque<(i32, i32, i32)>) {
		while let Some((x, y, z)) = queue.pop_front() {
			let Some(cell) = self.cell(x, y, z) else { continue };
			let level = self.get(kind, &cell);
			// Each step loses at least one level, except sky light 15 that goes down.
			if level <= 1 {
				continue;
			}
			let from = cell.state();
			for (d, (dx, dy, dz)) in DIRECTIONS.iter().enumerate() {
				let (nx, ny, nz) = (x + dx, y + dy, z + dz);
				let Some(next) = self.cell(nx, ny, nz) else { continue };
				let to = next.state();
				let new = propagated(kind, level, to, d);
				if new <= self.get(kind, &next) || occludes(from, to, d) {
					continue;
				}
				self.set(kind, &next, new);
				queue.push_back((nx, ny, nz));
			}
		}
	}

	/// Remove light: each queued block lost the light level in its entry. A neighbor with less
	/// light can have its light from that block, so it loses its light too, and goes into the
	/// queue. A neighbor with the same or more light keeps it, and goes into `increase` to give
	/// its light back to the blocks that lost it. This does not check the faces or the dampening
	/// of the old blocks, so it can remove more than necessary; `increase` adds it back.
	fn decrease(&mut self, kind: Kind, queue: &mut VecDeque<(i32, i32, i32, u8)>, increase: &mut VecDeque<(i32, i32, i32)>) {
		while let Some((x, y, z, old)) = queue.pop_front() {
			for (d, (dx, dy, dz)) in DIRECTIONS.iter().enumerate() {
				let (nx, ny, nz) = (x + dx, y + dy, z + dz);
				let Some(next) = self.cell(nx, ny, nz) else { continue };
				let level = self.get(kind, &next);
				if level == 0 {
					continue;
				}
				// Sky light 15 below a block with 15 can come from that block with no loss.
				let from_old = level < old || (kind == Kind::Sky && d == DOWN && old == 15 && level == 15);
				if !from_old {
					increase.push_back((nx, ny, nz));
					continue;
				}
				let source = self.source(kind, ny, next.state());
				if source >= level {
					increase.push_back((nx, ny, nz));
					continue;
				}
				self.set(kind, &next, source);
				queue.push_back((nx, ny, nz, level));
				if source > 0 {
					increase.push_back((nx, ny, nz));
				}
			}
		}
	}

	/// Update the light after the blocks at these positions changed. The positions must be in lit
	/// chunks (others are ignored).
	pub(crate) fn update(&mut self, changed: &[(i32, i32, i32)]) {
		if changed.is_empty() {
			return;
		}
		for &kind in self.kinds() {
			let mut decrease = VecDeque::new();
			let mut increase = VecDeque::new();
			for &(x, y, z) in changed {
				let Some(cell) = self.cell(x, y, z) else { continue };
				let old = self.get(kind, &cell);
				if old > 0 {
					self.set(kind, &cell, 0);
					decrease.push_back((x, y, z, old));
				}
			}
			self.decrease(kind, &mut decrease, &mut increase);
			for &(x, y, z) in changed {
				let Some(cell) = self.cell(x, y, z) else { continue };
				let source = self.source(kind, y, cell.state());
				if source > self.get(kind, &cell) {
					self.set(kind, &cell, source);
				}
				increase.push_back((x, y, z));
				for (dx, dy, dz) in DIRECTIONS {
					increase.push_back((x + dx, y + dy, z + dz));
				}
			}
			self.increase(kind, &mut increase);
		}
	}

	/// Calculate the light of a loaded chunk that is not lit, and make it lit. The light of the
	/// lit neighbors goes into it, and its light goes into them.
	pub(crate) fn light_chunk(&mut self, pos: ChunkPos) {
		if self.store.is_lit(pos) {
			return;
		}
		let Some(sections) = self.blocks.sections(pos) else { return };
		let light = light_alone(pos, sections, &self.dimension);
		self.add_lit(pos, light);
	}

	/// Make a loaded chunk lit with the light that `light_alone` calculated from its current
	/// blocks. The light of the lit neighbors goes into it, and its light goes into them. This does
	/// nothing if the chunk is lit or not loaded, or if `light` has a wrong number of sections.
	pub(crate) fn add_lit(&mut self, pos: ChunkPos, mut light: ChunkLight) {
		let sections = self.dimension.section_count();
		if self.store.is_lit(pos)
			|| self.blocks.sections(pos).is_none()
			|| light.block.len() != sections
			|| light.sky.len()
				!= if self.has_sky {
					sections
				} else {
					0
				} {
			return;
		}
		light.revision = self.store.next_revision();
		let key = self.store.lights.insert(light);
		self.store.keys.insert(pos, key);
		self.cache = None;
		for &kind in self.kinds() {
			let mut queue = VecDeque::new();
			self.border(kind, pos, &mut queue);
			self.increase(kind, &mut queue);
		}
		// The client gets the full light of the new chunk with its chunk packet.
		self.store.lights[key].dirty.fill(false);
	}

	/// Light a chunk from its own blocks only: the sky light from above and the light of the
	/// blocks that give light. `key` must be the light of the chunk, with all levels 0.
	fn light_own(&mut self, key: LightKey, pos: ChunkPos, sections: &[Section]) {
		let (bx, bz) = (pos.x * 16, pos.z * 16);

		if self.has_sky {
			let mut queue = VecDeque::new();
			self.seed_sky(key, sections, bx, bz, &mut queue);
			self.increase(Kind::Sky, &mut queue);
		}

		let mut queue = VecDeque::new();
		for (s, section) in sections.iter().enumerate() {
			let base_y = self.min_y + s as i32 * 16;
			let single = section.single_state();
			if single.is_some_and(|state| emission(state) == 0) {
				continue;
			}
			for index in 0..SECTION_BLOCKS {
				let level = emission(single.unwrap_or_else(|| section.state_at(index)));
				if level > 0 {
					self.store.lights[key].block[s].set(index, level);
					queue.push_back((bx + (index & 15) as i32, base_y + (index >> 8) as i32, bz + ((index >> 4) & 15) as i32));
				}
			}
		}
		self.increase(Kind::Block, &mut queue);
		self.store.lights[key].dirty.fill(false);
	}

	/// Set sky light 15 from the top of each column down to the first block that stops it, and
	/// queue the blocks that can give light to their neighbors.
	fn seed_sky(&mut self, key: LightKey, sections: &[Section], bx: i32, bz: i32, queue: &mut VecDeque<(i32, i32, i32)>) {
		// The lowest Y with light 15 in each column (z * 16 + x).
		let mut bottom = [self.max_y; 256];
		let mut top_section = sections.len();
		// Sections of air above all blocks are full of sky light. Most sections are like this.
		while top_section > 0 {
			let s = top_section - 1;
			match sections[s].single_state() {
				Some(state) if dampening(state) == 0 && STATE_LIGHT_OCCLUSION[state as usize] == 0 => {
					self.store.lights[key].sky[s] = Nibbles::Uniform(15);
					top_section = s;
				}
				_ => break,
			}
		}
		let open_from = self.min_y + top_section as i32 * 16;
		bottom.fill(open_from);
		for z in 0..16 {
			for x in 0..16 {
				let mut above = AIR;
				let mut y = open_from - 1;
				while y >= self.min_y {
					let (s, index) = local(x, y, z, self.min_y);
					let state = sections[s].state_at(index);
					if occludes(above, state, DOWN) {
						break;
					}
					let level = propagated(Kind::Sky, 15, state, DOWN);
					self.store.lights[key].sky[s].set(index, level);
					if level < 15 {
						if level > 1 {
							queue.push_back((bx + x, y, bz + z));
						}
						break;
					}
					bottom[(z * 16 + x) as usize] = y;
					above = state;
					y -= 1;
				}
			}
		}
		// A column gives light to the side where the next column has no light 15.
		for z in 0..16 {
			for x in 0..16 {
				let own = bottom[(z * 16 + x) as usize];
				let mut highest = own;
				for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
					let (nx, nz) = (x + dx, z + dz);
					if (0..16).contains(&nx) && (0..16).contains(&nz) {
						highest = highest.max(bottom[(nz * 16 + nx) as usize]);
					}
				}
				for y in own..highest {
					queue.push_back((bx + x, y, bz + z));
				}
			}
		}
	}

	/// Queue the blocks on the two sides of each border between a new chunk and its lit
	/// neighbors, where one side can give light to the other.
	fn border(&mut self, kind: Kind, pos: ChunkPos, queue: &mut VecDeque<(i32, i32, i32)>) {
		let own = self.store.keys[&pos];
		for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
			let Some(&other) = self.store.keys.get(&ChunkPos::new(pos.x + dx, pos.z + dz)) else { continue };
			for along in 0..16 {
				let (x, z) = match (dx, dz) {
					(0, -1) => (along, 0),
					(0, 1) => (along, 15),
					(-1, 0) => (0, along),
					_ => (15, along),
				};
				let (ox, oz) = ((x + dx) & 15, (z + dz) & 15);
				for y in self.min_y..self.max_y {
					let (s, index) = local(x, y, z, self.min_y);
					let (_, other_index) = local(ox, y, oz, self.min_y);
					let a = self.store.lights[own].layer(kind)[s].get(index);
					let b = self.store.lights[other].layer(kind)[s].get(other_index);
					if b > a + 1 {
						queue.push_back((pos.x * 16 + x + dx, y, pos.z * 16 + z + dz));
					} else if a > b + 1 {
						queue.push_back((pos.x * 16 + x, y, pos.z * 16 + z));
					}
				}
			}
		}
	}
}

/// The light data of a chunk packet (`dirty` is `None`) or of an Update Light packet (only the
/// sections in `dirty`). The light arrays have one more section below and above the world.
fn light_data(light: &ChunkLight, dimension: &DimensionType, dirty: Option<&[bool]>) -> LightData {
	let count = light.block.len() + 2;
	let (mut sky_light_mask, mut empty_light_mask, mut sky_light) = (BitSet::new(count), BitSet::new(count), Vec::new());
	let (mut block_light_mask, mut empty_block_light_mask, mut block_light) = (BitSet::new(count), BitSet::new(count), Vec::new());
	for i in 0..count {
		let section = i.checked_sub(1).filter(|s| *s < light.block.len());
		if let Some(dirty) = dirty {
			// An Update Light packet does not change the sections outside the world.
			if !section.is_some_and(|s| dirty[s]) {
				continue;
			}
		}
		let sky = if !dimension.has_skylight {
			None
		} else {
			match section {
				Some(s) => light.sky[s].bytes(),
				// Full sky light above the world, none below it.
				None if i > 0 => Some(vec![0xFF; SECTION_BLOCKS / 2]),
				None => None,
			}
		};
		push(&mut sky_light_mask, &mut empty_light_mask, &mut sky_light, i, sky);
		let block = section.and_then(|s| light.block[s].bytes());
		push(&mut block_light_mask, &mut empty_block_light_mask, &mut block_light, i, block);
	}
	LightData {
		sky_light_mask,
		block_light_mask,
		empty_light_mask,
		empty_block_light_mask,
		sky_light: PrefixedArray::new(sky_light),
		block_light: PrefixedArray::new(block_light),
	}
}

fn push(mask: &mut BitSet, empty: &mut BitSet, arrays: &mut Vec<LightArray>, i: usize, bytes: Option<Vec<u8>>) {
	match bytes {
		Some(bytes) => {
			mask.set_bit(i, true);
			arrays.push(LightArray {
				data: PrefixedArray::new(bytes),
			});
		}
		None => empty.set_bit(i, true),
	}
}

/// The light data of `Lighting::FullBright`: sky light 15 in all sections in a dimension with a
/// sky, else block light 15 in all sections.
pub(crate) fn full_bright(dimension: &DimensionType) -> LightData {
	let count = dimension.section_count() + 2;
	let mut all = BitSet::new(count);
	for i in 0..count {
		all.set_bit(i, true);
	}
	let full = || {
		PrefixedArray::new(
			(0..count)
				.map(|_| LightArray {
					data: PrefixedArray::new(vec![0xFF; SECTION_BLOCKS / 2]),
				})
				.collect(),
		)
	};
	if dimension.has_skylight {
		LightData {
			sky_light_mask: all.clone(),
			block_light_mask: BitSet::new(count),
			empty_light_mask: BitSet::new(count),
			empty_block_light_mask: all,
			sky_light: full(),
			block_light: PrefixedArray::new(vec![]),
		}
	} else {
		LightData {
			sky_light_mask: BitSet::new(count),
			block_light_mask: all.clone(),
			empty_light_mask: all,
			empty_block_light_mask: BitSet::new(count),
			sky_light: PrefixedArray::new(vec![]),
			block_light: full(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::Instance;
	use crate::instance::block::{BlockPos, default_state, parse_state};
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use sandstone::protocol::game::world::block_states::{BEDROCK, GLASS, GLOWSTONE, OAK_LEAVES, STONE, TORCH, WATER};
	use sandstone::protocol::packets::Packet;

	/// Bedrock at -64 and stone from -63 to -61, so the floor is at -60.
	fn flat(dimension: DimensionType) -> Instance {
		Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3)], "minecraft:plains"))
	}

	/// Light the chunks from -r to r on the two axes.
	fn light_around(instance: &mut Instance, r: i32) {
		for x in -r..=r {
			for z in -r..=r {
				instance.light_chunk(ChunkPos::new(x, z));
			}
		}
	}

	fn sky(instance: &Instance, x: i32, y: i32, z: i32) -> u8 {
		instance.sky_light(BlockPos::new(x, y, z)).expect("the chunk is lit")
	}

	fn block(instance: &Instance, x: i32, y: i32, z: i32) -> u8 {
		instance.block_light(BlockPos::new(x, y, z)).expect("the chunk is lit")
	}

	#[test]
	fn open_sky_is_full_above_the_ground_and_dark_below() {
		let mut instance = flat(DimensionType::OVERWORLD);
		assert_eq!(instance.sky_light(BlockPos::new(0, -60, 0)), None, "a chunk is not lit before its first send");
		light_around(&mut instance, 0);
		assert_eq!(sky(&instance, 3, -60, 3), 15);
		assert_eq!(sky(&instance, 3, 319, 3), 15);
		assert_eq!(sky(&instance, 3, -61, 3), 0, "stone stops sky light");
		assert_eq!(sky(&instance, 3, -64, 3), 0);
		assert_eq!(block(&instance, 3, -60, 3), 0);
		assert_eq!(instance.sky_light(BlockPos::new(0, 320, 0)), None);
	}

	#[test]
	fn torch_lights_a_dark_room() {
		let mut instance = flat(DimensionType::OVERWORLD);
		light_around(&mut instance, 1);
		// Stone walls and a roof around the air from (2, -60, 2) to (8, -56, 8).
		for x in 1..=9 {
			for z in 1..=9 {
				for y in -60..=-55 {
					let wall = x == 1 || x == 9 || z == 1 || z == 9 || y == -55;
					if wall {
						instance.set_block(BlockPos::new(x, y, z), STONE);
					}
				}
			}
		}
		instance.update_light();
		assert_eq!(sky(&instance, 5, -58, 5), 0, "the room is dark");
		assert_eq!(sky(&instance, 0, -58, 5), 15, "outside the wall, the sky light comes from above");
		assert_eq!(sky(&instance, 5, -54, 5), 15, "on the roof");

		instance.set_block(BlockPos::new(5, -60, 5), TORCH);
		instance.update_light();
		assert_eq!(block(&instance, 5, -60, 5), 14);
		assert_eq!(block(&instance, 6, -60, 5), 13);
		assert_eq!(block(&instance, 8, -59, 8), 14 - 3 - 3 - 1);
		assert_eq!(block(&instance, 9, -60, 5), 0, "a wall has no light");
		assert_eq!(block(&instance, 10, -60, 5), 0, "the light does not go through the wall");

		instance.set_block(BlockPos::new(5, -60, 5), AIR);
		instance.update_light();
		for (x, y, z) in [(5, -60, 5), (6, -60, 5), (8, -59, 8)] {
			assert_eq!(block(&instance, x, y, z), 0, "dark again at {x} {y} {z}");
		}
	}

	#[test]
	fn a_block_in_the_sky_makes_a_shadow_that_goes_away() {
		let mut instance = flat(DimensionType::OVERWORLD);
		light_around(&mut instance, 1);
		instance.set_block(BlockPos::new(4, 0, 4), STONE);
		instance.update_light();
		assert_eq!(sky(&instance, 4, 0, 4), 0);
		assert_eq!(sky(&instance, 4, -1, 4), 14, "light comes from the side, one level less");
		assert_eq!(sky(&instance, 4, -60, 4), 14);
		assert_eq!(sky(&instance, 5, -60, 4), 15);

		instance.set_block(BlockPos::new(4, 0, 4), GLASS);
		instance.update_light();
		assert_eq!(sky(&instance, 4, -60, 4), 15, "sky light goes down through glass with no loss");

		instance.set_block(BlockPos::new(4, 0, 4), OAK_LEAVES);
		instance.update_light();
		assert_eq!(sky(&instance, 4, 0, 4), 14, "leaves remove one level");
		assert_eq!(sky(&instance, 4, -60, 4), 14);

		instance.set_block(BlockPos::new(4, 0, 4), AIR);
		instance.update_light();
		assert_eq!(sky(&instance, 4, -60, 4), 15);
	}

	#[test]
	fn a_bottom_slab_stops_light_through_its_bottom_face() {
		let mut instance = flat(DimensionType::OVERWORLD);
		light_around(&mut instance, 1);
		let slab = parse_state("minecraft:stone_slab[type=bottom]").unwrap();
		let top = parse_state("minecraft:stone_slab[type=top]").unwrap();
		instance.set_block(BlockPos::new(4, 0, 4), slab);
		instance.update_light();
		assert_eq!(sky(&instance, 4, 0, 4), 15, "the slab has no dampening and its top face is open");
		assert_eq!(sky(&instance, 4, -1, 4), 14, "its bottom face stops the light from above");

		// A torch under a top slab: the bottom face of a top slab is open, so the light goes into the
		// slab block. Its top face stops the light, so the block above gets light only around it.
		instance.set_block(BlockPos::new(4, 0, 4), top);
		instance.set_block(BlockPos::new(4, -1, 4), TORCH);
		instance.update_light();
		assert_eq!(block(&instance, 4, 0, 4), 13);
		assert_eq!(block(&instance, 5, 0, 4), 12);
		assert_eq!(block(&instance, 4, 1, 4), 10, "not 12: the light goes around the slab");
	}

	#[test]
	fn light_crosses_chunk_borders_in_any_order() {
		let mut instance = flat(DimensionType::OVERWORLD);
		// The torch is in chunk 0, 0 on its east border. Chunk 1, 0 is lit after it.
		instance.set_block(BlockPos::new(15, -60, 3), TORCH);
		instance.light_chunk(ChunkPos::new(0, 0));
		assert_eq!(block(&instance, 15, -60, 3), 14);
		instance.load_chunk(ChunkPos::new(1, 0));
		assert_eq!(instance.block_light(BlockPos::new(16, -60, 3)), None);
		instance.light_chunk(ChunkPos::new(1, 0));
		assert_eq!(block(&instance, 16, -60, 3), 13);
		assert_eq!(block(&instance, 20, -60, 3), 9);
		let updates = instance.light.take_updates(&DimensionType::OVERWORLD);
		assert!(updates.is_empty(), "only the new chunk got light, and it goes with its chunk packet");

		// A change after the two chunks are lit: the light goes across, and the two chunks change.
		instance.set_block(BlockPos::new(15, -60, 10), GLOWSTONE);
		instance.update_light();
		assert_eq!(block(&instance, 16, -60, 10), 14);
		let changed: Vec<ChunkPos> = instance.light.take_updates(&DimensionType::OVERWORLD).into_iter().map(|(p, _)| p).collect();
		assert!(changed.contains(&ChunkPos::new(0, 0)) && changed.contains(&ChunkPos::new(1, 0)), "{changed:?}");

		// Light from a new chunk goes into an old chunk too, and the old chunk goes to the clients.
		instance.set_block(BlockPos::new(-1, -60, 3), GLOWSTONE);
		instance.light_chunk(ChunkPos::new(-1, 0));
		assert_eq!(block(&instance, 0, -60, 3), 14);
		let changed: Vec<ChunkPos> = instance.light.take_updates(&DimensionType::OVERWORLD).into_iter().map(|(p, _)| p).collect();
		assert_eq!(changed, [ChunkPos::new(0, 0)]);
	}

	/// A small random number generator, so that the test is the same each time.
	struct Rng(u64);

	impl Rng {
		fn next(&mut self, n: u64) -> i32 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;
			(self.0 % n) as i32
		}
	}

	/// The light after many changes must be the same as the light that the engine calculates from
	/// zero for the same blocks. If the update misses a case, light stays where it must not be, or
	/// is missing, and the client shows wrong light after a reload.
	#[test]
	fn updates_give_the_same_light_as_a_full_calculation() {
		let slab = parse_state("minecraft:stone_slab[type=bottom]").unwrap();
		let stairs = default_state("oak_stairs").unwrap();
		let states = [AIR, AIR, AIR, STONE, STONE, TORCH, GLASS, OAK_LEAVES, WATER, slab, stairs, GLOWSTONE];
		for dimension in [DimensionType::OVERWORLD, DimensionType::THE_NETHER] {
			let mut changed = flat(dimension);
			light_around(&mut changed, 1);
			let mut rng = Rng(0x2545F4914F6CDD1D);
			let mut blocks = HashMap::new();
			for _ in 0..40 {
				for _ in 0..25 {
					// Near the borders of the chunks, so that the light crosses them.
					let pos = BlockPos::new(rng.next(24) - 4, rng.next(12) - 62, rng.next(24) - 4);
					let state = states[rng.next(states.len() as u64) as usize];
					changed.set_block(pos, state);
					blocks.insert(pos, state);
				}
				changed.update_light();
			}

			let mut fresh = flat(dimension);
			for (pos, state) in &blocks {
				fresh.set_block(*pos, *state);
			}
			light_around(&mut fresh, 1);
			let floor = dimension.min_y;
			for x in -16..32 {
				for z in -16..32 {
					for y in floor..floor + 24 {
						let pos = BlockPos::new(x, y, z);
						assert_eq!(changed.sky_light(pos), fresh.sky_light(pos), "sky light at {pos:?} in {}", dimension.name);
						assert_eq!(changed.block_light(pos), fresh.block_light(pos), "block light at {pos:?} in {}", dimension.name);
					}
				}
			}
		}
	}

	/// Stone with random air holes, torches and glass in the lowest 128 blocks, and air above:
	/// much more work than a flat world.
	struct Caves;

	impl crate::instance::generator::ChunkGenerator for Caves {
		fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
			let mut rng = Rng(((pos.x as u64) << 32 ^ pos.z as u64).wrapping_mul(0x9E3779B97F4A7C15) | 1);
			for section in 0..8 {
				chunk.fill_section(section, STONE);
			}
			for _ in 0..3000 {
				let (x, y, z) = (rng.next(16) as u8, rng.next(128) - 64, rng.next(16) as u8);
				let state = [AIR, AIR, AIR, AIR, GLASS, TORCH][rng.next(6) as usize];
				chunk.set_block(x, y, z, state);
			}
		}

		fn surface_y(&self, _x: i32, _z: i32) -> i32 {
			64
		}
	}

	fn all_levels(instance: &Instance, chunks: i32) -> Vec<(Option<u8>, Option<u8>)> {
		let mut out = Vec::new();
		for x in -chunks * 16..(chunks + 1) * 16 {
			for z in -chunks * 16..(chunks + 1) * 16 {
				for y in -64..80 {
					let pos = BlockPos::new(x, y, z);
					out.push((instance.sky_light(pos), instance.block_light(pos)));
				}
			}
		}
		out
	}

	/// Each chunk is lit alone, and then its light goes across its borders. This is correct only
	/// if the order of the chunks does not change the light.
	#[test]
	fn the_order_of_the_chunks_does_not_change_the_light() {
		let mut rows = Instance::new(DimensionType::OVERWORLD, Caves);
		light_around(&mut rows, 1);
		let mut other = Instance::new(DimensionType::OVERWORLD, Caves);
		for (x, z) in [(0, 0), (1, 1), (-1, -1), (1, -1), (-1, 1), (0, 1), (1, 0), (0, -1), (-1, 0)] {
			other.light_chunk(ChunkPos::new(x, z));
		}
		assert!(all_levels(&rows, 1) == all_levels(&other, 1), "the two orders give other light");
	}

	/// The worker path: a light job gives the same light as the game thread, and its result is
	/// dropped if the blocks changed while it ran.
	#[test]
	fn a_light_job_gives_the_same_light_and_is_dropped_after_a_change() {
		let mut inline = Instance::new(DimensionType::OVERWORLD, Caves);
		light_around(&mut inline, 1);

		let mut worker = Instance::new(DimensionType::OVERWORLD, Caves);
		let mut lit = Vec::new();
		for x in -1..=1 {
			for z in -1..=1 {
				let pos = ChunkPos::new(x, z);
				worker.load_chunk(pos);
				let job = worker.start_light(pos).expect("the chunk is loaded and not lit");
				assert!(worker.start_light(pos).is_none(), "one job for each chunk");
				let light = Some(job.run());
				lit.push(crate::instance::stream::LitChunk {
					pos,
					sections: job.sections,
					light,
				});
			}
		}
		// A change in chunk 1, 1 after its job started.
		worker.set_block(BlockPos::new(20, -10, 20), TORCH);
		inline.set_block(BlockPos::new(20, -10, 20), TORCH);
		worker.finish_lights(lit);
		let changed = ChunkPos::new(1, 1);
		assert!(!worker.light.is_lit(changed), "the result of the changed chunk is dropped");
		assert!(worker.frames.needs_inline_light(changed));
		assert!(worker.start_light(changed).is_none(), "the next light runs on the game thread");
		worker.light_chunk(changed);
		assert!(!worker.frames.needs_inline_light(changed));

		inline.update_light();
		assert!(all_levels(&worker, 1) == all_levels(&inline, 1), "the worker light is not the same as the inline light");
	}

	/// A player that joins with view distance 10 gets 441 chunks. Each one is lit before its send.
	#[test]
	fn lighting_441_chunks_is_fast() {
		for (name, mut instance) in [("flat", flat(DimensionType::OVERWORLD)), ("caves", Instance::new(DimensionType::OVERWORLD, Caves))] {
			light_around(&mut instance, 10);
			// Load first, so that only the light is measured.
			let mut fresh = match name {
				"flat" => flat(DimensionType::OVERWORLD),
				_ => Instance::new(DimensionType::OVERWORLD, Caves),
			};
			for x in -10..=10 {
				for z in -10..=10 {
					fresh.load_chunk(ChunkPos::new(x, z));
				}
			}
			let start = std::time::Instant::now();
			light_around(&mut fresh, 10);
			let time = start.elapsed();
			println!("light of 441 chunks ({name}): {time:?}");
			assert!(time.as_secs_f64() < 10.0, "{time:?}");
		}
	}

	#[test]
	fn reset_updates_the_light() {
		let mut instance = flat(DimensionType::OVERWORLD);
		light_around(&mut instance, 0);
		instance.set_block(BlockPos::new(3, -60, 3), GLOWSTONE);
		instance.update_light();
		assert_eq!(block(&instance, 4, -60, 3), 14);
		instance.reset();
		instance.update_light();
		assert_eq!(block(&instance, 4, -60, 3), 0);
	}

	#[test]
	fn chunk_packet_has_the_light_of_each_section() {
		let mut instance = flat(DimensionType::OVERWORLD);
		let Packet::ChunkDataUpdateLight(packet) = instance.chunk_packet(ChunkPos::new(0, 0)) else {
			panic!()
		};
		let light = &packet.light;
		let count = DimensionType::OVERWORLD.section_count() + 2;
		for i in 0..count {
			assert_ne!(light.sky_light_mask.get_bit(i), light.empty_light_mask.get_bit(i), "each section is in one sky mask");
			assert_ne!(light.block_light_mask.get_bit(i), light.empty_block_light_mask.get_bit(i), "each section is in one block mask");
		}
		assert!(light.empty_light_mask.get_bit(0), "no sky light below the world");
		assert!(light.sky_light_mask.get_bit(1), "the bottom section has air above the ground");
		assert!(light.sky_light_mask.get_bit(count - 1), "full sky light above the world");
		assert_eq!(light.sky_light.slice().len(), count - 1);
		assert_eq!(light.block_light.slice().len(), 0);

		// A torch at Y -60 lights the blocks up to Y -47: the two lowest sections (light indexes 1
		// and 2). The Update Light packet has only those sections.
		instance.set_block(BlockPos::new(8, -60, 8), TORCH);
		let updates = instance.take_light_updates();
		// The packet needs lit neighbors, and the torch light goes into the 4 sides.
		assert_eq!(updates.len(), 5);
		let Some((_, Packet::UpdateLight(update))) = updates.iter().find(|(pos, _)| *pos == ChunkPos::new(0, 0)) else {
			panic!()
		};
		assert_eq!(update.data.block_light.slice().len(), 2);
		assert!(update.data.block_light_mask.get_bit(1) && update.data.block_light_mask.get_bit(2));
		for i in [0, 3, count - 1] {
			assert!(
				!update.data.block_light_mask.get_bit(i) && !update.data.empty_block_light_mask.get_bit(i),
				"section {i} has no change, so it is not in the packet"
			);
		}
		assert!(instance.take_light_updates().is_empty());
	}

	#[test]
	fn full_bright_calculates_nothing() {
		let mut instance = flat(DimensionType::OVERWORLD).with_lighting(Lighting::FullBright);
		let Packet::ChunkDataUpdateLight(packet) = instance.chunk_packet(ChunkPos::new(0, 0)) else {
			panic!()
		};
		assert_eq!(packet.light.sky_light.slice().len(), DimensionType::OVERWORLD.section_count() + 2);
		instance.set_block(BlockPos::new(8, -60, 8), TORCH);
		assert!(instance.take_light_updates().is_empty());
		assert_eq!(instance.sky_light(BlockPos::new(0, -63, 0)), Some(15), "also in the ground");
		assert_eq!(instance.block_light(BlockPos::new(8, -60, 8)), Some(0));

		let mut nether = flat(DimensionType::THE_NETHER).with_lighting(Lighting::FullBright);
		let Packet::ChunkDataUpdateLight(packet) = nether.chunk_packet(ChunkPos::new(0, 0)) else {
			panic!()
		};
		assert_eq!(packet.light.block_light.slice().len(), DimensionType::THE_NETHER.section_count() + 2, "no sky, so full block light");
		assert_eq!(nether.block_light(BlockPos::new(0, 10, 0)), Some(15));
	}
}
