//! The Endstone map format: a fast single-file format for small maps (minigame arenas, lobbies),
//! similar to the Polar format of Minestom. A full map loads into memory in milliseconds, so a
//! server can keep maps in its jar folder and load them at start.
//!
//! The file keeps blocks and biomes by name (not by state ID), so a map stays correct after a game
//! version update. It does not keep light (the server calculates it) or block entities (they are
//! not in the Endstone block model yet).
//!
//! Use the format through `InstanceTemplate` (`read_map`, `write_map`). The functions here are
//! for tools that convert other formats.
//!
//! # Layout
//!
//! All numbers are little-endian.
//!
//! ```text
//! header:  "EMAP"  u16 version (1)  u8 compression (0 none, 1 zlib)  u32 body length (uncompressed)
//! body:    i32 data version
//!          i32 Y of the bottom section (in sections)  u16 sections in each chunk
//!          u8 has spawn  [i32 x  i32 y  i32 z  f32 yaw]
//!          u32 block palette length  { u16 length  UTF-8 block state string }
//!          u32 biome palette length  { u16 length  UTF-8 biome name }
//!          u32 chunk count  { i32 x  i32 z  section * sections in each chunk }
//! section: blocks: u8 kind
//!            0: u32 palette index (all blocks the same)
//!            1: u16 n  n * u32 palette index  4096 * u8 index in that list (YZX order)
//!            2: 4096 * u32 palette index
//!          biomes: u8 kind
//!            0: u32 palette index
//!            1: u8 n  n * u32 palette index  64 * u8 index in that list
//! ```

use crate::instance::SpawnPoint;
use crate::instance::block::{is_air, parse_state, state_string};
use crate::instance::chunk::{Chunk, ChunkPos, SECTION_BIOMES, SECTION_BLOCKS, Section};
use crate::instance::dimension::DimensionType;
use crate::instance::generator::biome_id;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sandstone::protocol::game::world::anvil::{DATA_VERSION, vanilla_biomes};
use sandstone::protocol::game::world::block_states::AIR;
use std::collections::HashMap;
use std::io::{Read, Write};

const MAGIC: &[u8; 4] = b"EMAP";
const VERSION: u16 = 1;
const HEADER_LEN: usize = 4 + 2 + 1 + 4;

/// The chunks and the spawn point of a map file.
#[derive(Debug, Clone)]
pub struct MapData {
	pub chunks: Vec<Chunk>,
	pub spawn: Option<SpawnPoint>,
	/// The data version of the game version that wrote the file.
	pub data_version: i32,
	/// The block states in the file that this game version does not have. These blocks are air.
	pub unknown_blocks: Vec<String>,
}

/// Write chunks to the map format. All chunks must have the same height. With `compress`, the
/// body is zlib compressed (a smaller file; the load is a little slower).
pub fn encode<'a>(chunks: impl IntoIterator<Item = &'a Chunk>, spawn: Option<SpawnPoint>, compress: bool) -> anyhow::Result<Vec<u8>> {
	let chunks: Vec<&Chunk> = chunks.into_iter().collect();
	let (min_y, count) = chunks.first().map(|c| (c.min_y(), c.sections().len())).unwrap_or((0, 0));
	if let Some(bad) = chunks.iter().find(|c| c.min_y() != min_y || c.sections().len() != count) {
		anyhow::bail!("chunk {}, {} has another height than the first chunk", bad.pos().x, bad.pos().z);
	}

	// The palettes have each state and biome that the chunks use.
	let mut blocks = Palette::default();
	let mut biomes = Palette::default();
	let mut body = Writer::default();
	for chunk in &chunks {
		body.i32(chunk.pos().x);
		body.i32(chunk.pos().z);
		for section in chunk.sections() {
			write_blocks(&mut body, section, &mut blocks);
			write_biomes(&mut body, section, &mut biomes);
		}
	}

	let mut head = Writer::default();
	head.i32(DATA_VERSION);
	head.i32(min_y >> 4);
	head.u16(count as u16);
	match spawn {
		Some(spawn) => {
			head.u8(1);
			head.i32(spawn.x);
			head.i32(spawn.y);
			head.i32(spawn.z);
			head.bytes(&spawn.yaw.to_le_bytes());
		}
		None => head.u8(0),
	}
	head.u32(blocks.values.len() as u32);
	for state in &blocks.values {
		head.string(&state_string(*state as i32).unwrap_or_else(|| "minecraft:air".into()));
	}
	head.u32(biomes.values.len() as u32);
	let names = vanilla_biomes();
	for biome in &biomes.values {
		head.string(names.get(*biome as usize).copied().unwrap_or("minecraft:plains"));
	}
	head.u32(chunks.len() as u32);
	head.bytes(&body.out);
	let body = head.out;

	let mut out = Vec::with_capacity(HEADER_LEN + body.len());
	out.extend_from_slice(MAGIC);
	out.extend_from_slice(&VERSION.to_le_bytes());
	out.push(compress as u8);
	out.extend_from_slice(&(body.len() as u32).to_le_bytes());
	if compress {
		let mut encoder = ZlibEncoder::new(out, Compression::fast());
		encoder.write_all(&body)?;
		out = encoder.finish()?;
	} else {
		out.extend_from_slice(&body);
	}
	Ok(out)
}

/// Read a map file for an instance of `dimension`. If the map has another height than the
/// dimension, the sections below and above the dimension are not used, and the missing sections
/// are air.
pub fn decode(bytes: &[u8], dimension: &DimensionType) -> anyhow::Result<MapData> {
	if bytes.len() < HEADER_LEN || &bytes[..4] != MAGIC {
		anyhow::bail!("not an Endstone map file");
	}
	let version = u16::from_le_bytes([bytes[4], bytes[5]]);
	if version != VERSION {
		anyhow::bail!("map format version {version} is not supported (this Endstone reads version {VERSION})");
	}
	let length = u32::from_le_bytes(bytes[7..11].try_into().expect("4 bytes")) as usize;
	let body = match bytes[6] {
		0 => bytes[HEADER_LEN..].to_vec(),
		1 => {
			let mut body = Vec::with_capacity(length);
			ZlibDecoder::new(&bytes[HEADER_LEN..]).read_to_end(&mut body)?;
			body
		}
		other => anyhow::bail!("unknown compression {other}"),
	};
	if body.len() != length {
		anyhow::bail!("the body has {} bytes, and the header says {length}", body.len());
	}

	let mut r = Reader {
		data: &body,
		at: 0,
	};
	let data_version = r.i32()?;
	let min_section = r.i32()?;
	let count = r.u16()? as usize;
	let spawn = match r.u8()? {
		0 => None,
		_ => Some(SpawnPoint {
			x: r.i32()?,
			y: r.i32()?,
			z: r.i32()?,
			yaw: f32::from_le_bytes(r.take(4)?.try_into().expect("4 bytes")),
		}),
	};

	let mut unknown_blocks = Vec::new();
	let block_count = r.u32()? as usize;
	let mut block_palette = Vec::with_capacity(block_count.min(1 << 16));
	for _ in 0..block_count {
		let name = r.string()?;
		block_palette.push(match parse_state(name) {
			Some(state) => state as u16,
			None => {
				unknown_blocks.push(name.to_string());
				AIR as u16
			}
		});
	}
	let biome_count = r.u32()? as usize;
	let mut biome_palette = Vec::with_capacity(biome_count.min(1 << 16));
	for _ in 0..biome_count {
		biome_palette.push(biome_id(r.string()?) as u16);
	}

	// The index in the map sections of the bottom section of the dimension.
	let first = (dimension.min_y >> 4) - min_section;
	let chunk_count = r.u32()? as usize;
	let mut chunks = Vec::with_capacity(chunk_count.min(1 << 16));
	for _ in 0..chunk_count {
		let pos = ChunkPos::new(r.i32()?, r.i32()?);
		let mut read = Vec::with_capacity(count);
		for _ in 0..count {
			read.push(read_section(&mut r, &block_palette, &biome_palette)?);
		}
		let sections = (0..dimension.section_count() as i32)
			.map(|i| match read.get((first + i) as usize).filter(|_| first + i >= 0) {
				Some(section) => section.clone(),
				// Air, with the biomes of the nearest section of the map.
				None => {
					let near = if first + i < 0 {
						read.first()
					} else {
						read.last()
					};
					Section::uniform(AIR, near.map(|s| *s.biomes()).unwrap_or([0; SECTION_BIOMES]))
				}
			})
			.collect();
		chunks.push(Chunk::from_sections(pos, dimension.min_y, sections));
	}
	if r.at != body.len() {
		anyhow::bail!("{} bytes after the last chunk", body.len() - r.at);
	}
	Ok(MapData {
		chunks,
		spawn,
		data_version,
		unknown_blocks,
	})
}

/// The values of a palette in the order that they were added.
#[derive(Default)]
struct Palette {
	values: Vec<u16>,
	index: HashMap<u16, u32>,
}

impl Palette {
	fn get(&mut self, value: u16) -> u32 {
		*self.index.entry(value).or_insert_with(|| {
			self.values.push(value);
			self.values.len() as u32 - 1
		})
	}
}

fn write_blocks(w: &mut Writer, section: &Section, palette: &mut Palette) {
	if let Some(state) = section.single_state() {
		w.u8(0);
		w.u32(palette.get(state as u16));
		return;
	}
	let mut local: Vec<u16> = Vec::new();
	let mut local_index: HashMap<u16, u8> = HashMap::new();
	let mut indices = Vec::with_capacity(SECTION_BLOCKS);
	for i in 0..SECTION_BLOCKS {
		let state = section.state_at(i) as u16;
		let index = match local_index.get(&state) {
			Some(index) => *index,
			None if local.len() < 256 => {
				local.push(state);
				local_index.insert(state, (local.len() - 1) as u8);
				(local.len() - 1) as u8
			}
			None => {
				// More than 256 states: use the global palette for each block.
				w.u8(2);
				for i in 0..SECTION_BLOCKS {
					w.u32(palette.get(section.state_at(i) as u16));
				}
				return;
			}
		};
		indices.push(index);
	}
	if let [state] = local[..] {
		w.u8(0);
		w.u32(palette.get(state));
		return;
	}
	w.u8(1);
	w.u16(local.len() as u16);
	for state in &local {
		w.u32(palette.get(*state));
	}
	w.bytes(&indices);
}

fn write_biomes(w: &mut Writer, section: &Section, palette: &mut Palette) {
	let biomes = section.biomes();
	if biomes.iter().all(|b| *b == biomes[0]) {
		w.u8(0);
		w.u32(palette.get(biomes[0]));
		return;
	}
	let mut local: Vec<u16> = Vec::new();
	let indices: Vec<u8> = biomes
		.iter()
		.map(|b| match local.iter().position(|l| l == b) {
			Some(i) => i as u8,
			None => {
				local.push(*b);
				(local.len() - 1) as u8
			}
		})
		.collect();
	w.u8(1);
	w.u8(local.len() as u8);
	for biome in &local {
		w.u32(palette.get(*biome));
	}
	w.bytes(&indices);
}

fn read_section(r: &mut Reader, blocks: &[u16], biomes: &[u16]) -> anyhow::Result<Section> {
	let block = |i: u32| blocks.get(i as usize).copied().ok_or_else(|| anyhow::anyhow!("block palette index {i} is out of range"));
	let biome = |i: u32| biomes.get(i as usize).copied().ok_or_else(|| anyhow::anyhow!("biome palette index {i} is out of range"));

	enum Read {
		Single(u16),
		Full(Box<[u16; SECTION_BLOCKS]>),
	}
	let states = match r.u8()? {
		0 => Read::Single(block(r.u32()?)?),
		1 => {
			let n = r.u16()? as usize;
			let local = (0..n).map(|_| block(r.u32()?)).collect::<anyhow::Result<Vec<u16>>>()?;
			let mut states = Box::new([0u16; SECTION_BLOCKS]);
			for (state, index) in states.iter_mut().zip(r.take(SECTION_BLOCKS)?) {
				*state = *local.get(*index as usize).ok_or_else(|| anyhow::anyhow!("section palette index {index} is out of range"))?;
			}
			Read::Full(states)
		}
		2 => {
			let mut states = Box::new([0u16; SECTION_BLOCKS]);
			for state in states.iter_mut() {
				*state = block(r.u32()?)?;
			}
			Read::Full(states)
		}
		other => anyhow::bail!("unknown block storage kind {other}"),
	};
	let mut section_biomes = [0u16; SECTION_BIOMES];
	match r.u8()? {
		0 => section_biomes = [biome(r.u32()?)?; SECTION_BIOMES],
		1 => {
			let n = r.u8()? as usize;
			let local = (0..n).map(|_| biome(r.u32()?)).collect::<anyhow::Result<Vec<u16>>>()?;
			for (b, index) in section_biomes.iter_mut().zip(r.take(SECTION_BIOMES)?) {
				*b = *local.get(*index as usize).ok_or_else(|| anyhow::anyhow!("section biome index {index} is out of range"))?;
			}
		}
		other => anyhow::bail!("unknown biome storage kind {other}"),
	}
	Ok(match states {
		Read::Single(state) => Section::uniform(state as i32, section_biomes),
		Read::Full(states) => Section::from_states(states, section_biomes),
	})
}

#[derive(Default)]
struct Writer {
	out: Vec<u8>,
}

impl Writer {
	fn u8(&mut self, v: u8) {
		self.out.push(v);
	}
	fn u16(&mut self, v: u16) {
		self.out.extend_from_slice(&v.to_le_bytes());
	}
	fn u32(&mut self, v: u32) {
		self.out.extend_from_slice(&v.to_le_bytes());
	}
	fn i32(&mut self, v: i32) {
		self.out.extend_from_slice(&v.to_le_bytes());
	}
	fn bytes(&mut self, v: &[u8]) {
		self.out.extend_from_slice(v);
	}
	fn string(&mut self, s: &str) {
		self.u16(s.len() as u16);
		self.bytes(s.as_bytes());
	}
}

struct Reader<'a> {
	data: &'a [u8],
	at: usize,
}

impl<'a> Reader<'a> {
	fn take(&mut self, n: usize) -> anyhow::Result<&'a [u8]> {
		let end = self.at.checked_add(n).filter(|end| *end <= self.data.len()).ok_or_else(|| anyhow::anyhow!("the file ends too soon"))?;
		let out = &self.data[self.at..end];
		self.at = end;
		Ok(out)
	}
	fn u8(&mut self) -> anyhow::Result<u8> {
		Ok(self.take(1)?[0])
	}
	fn u16(&mut self) -> anyhow::Result<u16> {
		Ok(u16::from_le_bytes(self.take(2)?.try_into().expect("2 bytes")))
	}
	fn u32(&mut self) -> anyhow::Result<u32> {
		Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
	}
	fn i32(&mut self) -> anyhow::Result<i32> {
		Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
	}
	fn string(&mut self) -> anyhow::Result<&'a str> {
		let n = self.u16()? as usize;
		std::str::from_utf8(self.take(n)?).map_err(|_| anyhow::anyhow!("a palette name is not UTF-8"))
	}
}

/// True if the chunk has only air. A map writer can leave these chunks out.
pub fn is_empty_chunk(chunk: &Chunk) -> bool {
	chunk.sections().iter().all(|s| s.single_state().is_some_and(is_air))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::block::with_property;
	use sandstone::protocol::game::world::block_states::{OAK_STAIRS, STONE, WATER};

	fn sample() -> Vec<Chunk> {
		let mut a = Chunk::new(ChunkPos::new(0, 0), &DimensionType::OVERWORLD);
		a.fill_section(0, STONE);
		a.fill_biome(biome_id("minecraft:desert"));
		a.set_block(3, 5, 7, WATER);
		a.set_block(4, 5, 7, with_property(OAK_STAIRS, "facing", "east").unwrap());
		a.set_biome(0, 0, 0, biome_id("minecraft:plains"));
		let mut b = Chunk::new(ChunkPos::new(-1, 2), &DimensionType::OVERWORLD);
		// More than 256 states in one section.
		for i in 0..4096 {
			b.set_block((i & 15) as u8, -64 + (i >> 8), ((i >> 4) & 15) as u8, STONE + 1 + (i % 300));
		}
		vec![a, b]
	}

	fn same_blocks(a: &Chunk, b: &Chunk) -> bool {
		a.sections()
			.iter()
			.zip(b.sections())
			.all(|(x, y)| (0..SECTION_BLOCKS).all(|i| x.state_at(i) == y.state_at(i)) && x.biomes() == y.biomes())
	}

	#[test]
	fn round_trip() {
		let chunks = sample();
		let spawn = SpawnPoint {
			x: 1,
			y: 2,
			z: 3,
			yaw: 90.0,
		};
		for compress in [false, true] {
			let bytes = encode(&chunks, Some(spawn), compress).unwrap();
			let map = decode(&bytes, &DimensionType::OVERWORLD).unwrap();
			assert_eq!(map.spawn, Some(spawn));
			assert_eq!(map.data_version, DATA_VERSION);
			assert!(map.unknown_blocks.is_empty());
			assert_eq!(map.chunks.len(), 2);
			for (a, b) in chunks.iter().zip(&map.chunks) {
				assert_eq!(a.pos(), b.pos());
				assert!(same_blocks(a, b));
			}
			let section = &map.chunks[0].sections()[4];
			assert_eq!((section.is_empty(), map.chunks[0].block(3, 5, 7)), (false, Some(WATER)));
			assert!(map.chunks[0].sections()[1].single_state().is_some(), "a uniform section stays one value");
		}
	}

	#[test]
	fn other_heights_are_cut_or_filled() {
		let chunks = sample();
		let bytes = encode(&chunks, None, false).unwrap();
		// The end goes from Y 0 to 256: the overworld sections from Y 0 to 256.
		let map = decode(&bytes, &DimensionType::THE_END).unwrap();
		let chunk = &map.chunks[0];
		assert_eq!(chunk.sections().len(), 16);
		assert_eq!(chunk.block(3, 5, 7), Some(WATER));
		assert_eq!(chunk.block(0, 0, 0), Some(AIR));

		let end = Chunk::new(ChunkPos::new(0, 0), &DimensionType::THE_END);
		let mut end = end;
		end.set_block(1, 1, 1, STONE);
		let bytes = encode([&end], None, false).unwrap();
		let map = decode(&bytes, &DimensionType::OVERWORLD).unwrap();
		assert_eq!(map.chunks[0].sections().len(), 24);
		assert_eq!(map.chunks[0].block(1, 1, 1), Some(STONE));
		assert_eq!(map.chunks[0].block(1, -10, 1), Some(AIR));
	}

	#[test]
	fn bad_files_are_errors() {
		let bytes = encode(&sample(), None, false).unwrap();
		assert!(decode(b"nope", &DimensionType::OVERWORLD).is_err());
		assert!(decode(&bytes[..bytes.len() - 1], &DimensionType::OVERWORLD).is_err());
		let mut wrong = bytes.clone();
		wrong[4] = 9;
		assert!(decode(&wrong, &DimensionType::OVERWORLD).is_err());
		let a = Chunk::new(ChunkPos::new(0, 0), &DimensionType::OVERWORLD);
		let b = Chunk::new(ChunkPos::new(1, 0), &DimensionType::THE_END);
		assert!(encode([&a, &b], None, false).is_err());
	}

	#[test]
	fn unknown_states_are_air() {
		let mut chunk = Chunk::new(ChunkPos::new(0, 0), &DimensionType::OVERWORLD);
		chunk.set_block(0, 0, 0, STONE);
		let mut bytes = encode([&chunk], None, false).unwrap();
		// Change "minecraft:stone" in the palette to a name that is not a block.
		let at = bytes.windows(15).position(|w| w == b"minecraft:stone").unwrap();
		bytes[at + 10..at + 15].copy_from_slice(b"stune");
		let map = decode(&bytes, &DimensionType::OVERWORLD).unwrap();
		assert_eq!(map.unknown_blocks, vec!["minecraft:stune".to_string()]);
		assert_eq!(map.chunks[0].block(0, 0, 0), Some(AIR));
	}
}
