//! Sponge schematics (`.schem`, versions 1, 2 and 3), the format of WorldEdit and other tools.
//! Read a schematic, then paste it into an instance or a template.
//!
//! Only the blocks are read. Block entities (chest items, sign text), entities and biomes are not
//! in the Scaffolding block model yet, so they are not used.

use crate::instance::Instance;
use crate::instance::block::{BlockPos, is_air, parse_state};
use crate::instance::template::InstanceTemplate;
use flate2::read::GzDecoder;
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::serialization::McDeserializer;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::io::Read;
use std::path::Path;

/// Something that blocks can be pasted into.
pub trait BlockWriter {
	/// Set one block. Returns false if the position is outside the world.
	fn write_block(&mut self, pos: BlockPos, state: i32) -> bool;
}

impl BlockWriter for Instance {
	fn write_block(&mut self, pos: BlockPos, state: i32) -> bool {
		self.set_block(pos, state)
	}
}

impl BlockWriter for InstanceTemplate {
	fn write_block(&mut self, pos: BlockPos, state: i32) -> bool {
		self.set_block(pos, state)
	}
}

/// How `Schematic::paste` puts the blocks.
#[derive(Debug, Clone, Copy, Default)]
pub struct PasteOptions {
	/// Do not paste air, so the blocks that are there stay.
	pub skip_air: bool,
	/// Add the offset of the schematic to the origin, the same as WorldEdit: the origin is then
	/// the position where the player stood when the schematic was copied. Without this, the
	/// origin is the lowest corner (min X, min Y, min Z) of the schematic.
	pub use_offset: bool,
}

/// The blocks of a Sponge schematic.
#[derive(Debug, Clone)]
pub struct Schematic {
	width: u16,
	height: u16,
	length: u16,
	offset: BlockPos,
	/// The state of each block. The index is `x + z * width + y * width * length`.
	blocks: Vec<i32>,
	unknown_blocks: Vec<String>,
}

impl Schematic {
	/// Read a schematic file (gzip compressed NBT, or NBT with no compression).
	pub fn read(path: impl AsRef<Path>) -> anyhow::Result<Self> {
		let path = path.as_ref();
		let bytes = std::fs::read(path).map_err(|e| anyhow::anyhow!("cannot read {}: {e}", path.display()))?;
		Self::from_bytes(&bytes).map_err(|e| anyhow::anyhow!("{}: {e:#}", path.display()))
	}

	/// Read the bytes of a schematic file.
	pub fn from_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
		let mut raw = Vec::new();
		let nbt = if bytes.starts_with(&[0x1f, 0x8b]) {
			GzDecoder::new(bytes).read_to_end(&mut raw)?;
			&raw[..]
		} else {
			bytes
		};
		let root = NbtCompound::from_root(&mut McDeserializer::new(nbt)).map_err(|e| anyhow::anyhow!("invalid NBT: {e}"))?;
		Self::from_nbt(&root)
	}

	/// Read a schematic from its root NBT compound.
	pub fn from_nbt(root: &NbtCompound) -> anyhow::Result<Self> {
		// Version 3 puts the schematic in a "Schematic" compound in the root.
		let schematic = match root.get("Schematic") {
			Some(NbtTag::Compound(inner)) => inner,
			_ => root,
		};
		let version = int(schematic, "Version").unwrap_or(1);
		let size = |name: &str| match schematic.get(name) {
			Some(NbtTag::Short(v)) => Ok(*v as u16),
			_ => Err(anyhow::anyhow!("no {name}")),
		};
		let (width, height, length) = (size("Width")?, size("Height")?, size("Length")?);
		let offset = match schematic.get("Offset") {
			Some(NbtTag::IntArray(a)) if a.list.len() == 3 => BlockPos::new(a.list[0], a.list[1], a.list[2]),
			_ => BlockPos::default(),
		};

		// Version 3 has the palette and the data in "Blocks". Versions 1 and 2 have them in the
		// root, and the data is "BlockData".
		let (palette, data) = if version >= 3 {
			let Some(NbtTag::Compound(blocks)) = schematic.get("Blocks") else {
				anyhow::bail!("no Blocks");
			};
			(blocks.get("Palette"), blocks.get("Data"))
		} else {
			(schematic.get("Palette"), schematic.get("BlockData"))
		};
		let Some(NbtTag::Compound(palette)) = palette else {
			anyhow::bail!("no block palette");
		};
		let Some(NbtTag::ByteArray(data)) = data else {
			anyhow::bail!("no block data");
		};

		let mut unknown_blocks = Vec::new();
		let mut states = Vec::new();
		for (name, index) in palette.iter() {
			let NbtTag::Int(index) = index else {
				anyhow::bail!("the palette value of {name} is not an int");
			};
			let index = usize::try_from(*index).map_err(|_| anyhow::anyhow!("negative palette index for {name}"))?;
			if index >= 1 << 20 {
				anyhow::bail!("palette index {index} is too large");
			}
			if states.len() <= index {
				states.resize(index + 1, None);
			}
			states[index] = Some(parse_state(name).unwrap_or_else(|| {
				unknown_blocks.push(name.clone());
				AIR
			}));
		}
		unknown_blocks.sort();

		let count = width as usize * height as usize * length as usize;
		let mut blocks = Vec::with_capacity(count);
		let mut bytes = data.list.iter().map(|b| *b as u8);
		while blocks.len() < count {
			let index = read_varint(&mut bytes).ok_or_else(|| anyhow::anyhow!("the block data ends after {} of {count} blocks", blocks.len()))?;
			let state = states
				.get(index as usize)
				.copied()
				.flatten()
				.ok_or_else(|| anyhow::anyhow!("block palette index {index} is not in the palette"))?;
			blocks.push(state);
		}

		Ok(Self {
			width,
			height,
			length,
			offset,
			blocks,
			unknown_blocks,
		})
	}

	/// The size: (width (X), height (Y), length (Z)).
	pub fn size(&self) -> (u16, u16, u16) {
		(self.width, self.height, self.length)
	}

	/// The offset that WorldEdit saved: the position of the lowest corner, from the position of
	/// the player that copied it.
	pub fn offset(&self) -> BlockPos {
		self.offset
	}

	/// The block states of the schematic that this game version does not have. These blocks are
	/// air.
	pub fn unknown_blocks(&self) -> &[String] {
		&self.unknown_blocks
	}

	/// The block at a position in the schematic (0, 0, 0 is the lowest corner).
	pub fn block(&self, x: u16, y: u16, z: u16) -> Option<i32> {
		if x >= self.width || y >= self.height || z >= self.length {
			return None;
		}
		let (w, l) = (self.width as usize, self.length as usize);
		self.blocks.get(x as usize + z as usize * w + y as usize * w * l).copied()
	}

	/// Paste the blocks. Returns the number of blocks that were set (blocks outside the world are
	/// not set).
	pub fn paste(&self, target: &mut impl BlockWriter, origin: BlockPos, options: PasteOptions) -> usize {
		let origin = if options.use_offset {
			origin.offset(self.offset.x, self.offset.y, self.offset.z)
		} else {
			origin
		};
		let mut set = 0;
		for y in 0..self.height {
			for z in 0..self.length {
				for x in 0..self.width {
					let state = self.block(x, y, z).expect("inside the size");
					if options.skip_air && is_air(state) {
						continue;
					}
					if target.write_block(origin.offset(x as i32, y as i32, z as i32), state) {
						set += 1;
					}
				}
			}
		}
		set
	}
}

fn int(compound: &NbtCompound, name: &str) -> Option<i32> {
	match compound.get(name) {
		Some(NbtTag::Int(v)) => Some(*v),
		_ => None,
	}
}

/// One unsigned LEB128 value (the protocol VarInt), at most 5 bytes.
fn read_varint(bytes: &mut impl Iterator<Item = u8>) -> Option<u32> {
	let mut value = 0u32;
	for i in 0..5 {
		let byte = bytes.next()?;
		value |= ((byte & 0x7f) as u32) << (7 * i);
		if byte & 0x80 == 0 {
			return Some(value);
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::block::with_property;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::VoidGenerator;
	use flate2::Compression;
	use flate2::write::GzEncoder;
	use sandstone::protocol::game::world::block_states::{OAK_STAIRS, STONE};
	use sandstone::protocol::serialization::{McSerialize, McSerializer};
	use sandstone::protocol_types::datatypes::nbt::{NbtByteArray, NbtIntArray};
	use std::io::Write;

	fn varints(values: &[u32]) -> Vec<i8> {
		let mut out = Vec::new();
		for v in values {
			let mut v = *v;
			loop {
				let byte = (v & 0x7f) as u8;
				v >>= 7;
				if v == 0 {
					out.push(byte as i8);
					break;
				}
				out.push((byte | 0x80) as i8);
			}
		}
		out
	}

	/// A 3 x 2 x 2 schematic. Palette: 0 air, 1 stone, 2 east stairs, 200 an unknown block (so its
	/// index needs two VarInt bytes).
	fn schematic(version: i32) -> NbtCompound {
		let mut palette = NbtCompound::new_no_name();
		palette.add("minecraft:air", NbtTag::Int(0));
		palette.add("minecraft:stone", NbtTag::Int(1));
		palette.add("minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]", NbtTag::Int(2));
		palette.add("minecraft:old_block", NbtTag::Int(200));
		// y 0: all stone. y 1: stairs, air, air, 200, air, air.
		let data = NbtByteArray::new(varints(&[1, 1, 1, 1, 1, 1, 2, 0, 0, 200, 0, 0]));

		let mut s = NbtCompound::new_no_name();
		s.add("Version", NbtTag::Int(version));
		s.add("DataVersion", NbtTag::Int(4000));
		s.add("Width", NbtTag::Short(3));
		s.add("Height", NbtTag::Short(2));
		s.add("Length", NbtTag::Short(2));
		s.add("Offset", NbtTag::IntArray(NbtIntArray::new(vec![-1, 0, -2])));
		if version >= 3 {
			let mut blocks = NbtCompound::new_no_name();
			blocks.add("Palette", NbtTag::Compound(palette));
			blocks.add("Data", NbtTag::ByteArray(data));
			s.add("Blocks", NbtTag::Compound(blocks));
			let mut root = NbtCompound::new(Some(""));
			root.add("Schematic", NbtTag::Compound(s));
			root
		} else {
			s.add("PaletteMax", NbtTag::Int(201));
			s.add("Palette", NbtTag::Compound(palette));
			s.add("BlockData", NbtTag::ByteArray(data));
			s.root_name = Some("Schematic".into());
			s
		}
	}

	fn gzip(root: &NbtCompound) -> Vec<u8> {
		let mut serializer = McSerializer::new();
		root.mc_serialize(&mut serializer).unwrap();
		let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
		encoder.write_all(&serializer.output).unwrap();
		encoder.finish().unwrap()
	}

	#[test]
	fn reads_versions_2_and_3() {
		let east = with_property(OAK_STAIRS, "facing", "east").unwrap();
		for version in [2, 3] {
			let s = Schematic::from_bytes(&gzip(&schematic(version))).unwrap();
			assert_eq!(s.size(), (3, 2, 2));
			assert_eq!(s.offset(), BlockPos::new(-1, 0, -2));
			assert_eq!(s.block(2, 0, 1), Some(STONE));
			assert_eq!(s.block(0, 1, 0), Some(east));
			assert_eq!(s.block(0, 1, 1), Some(AIR), "the unknown block is air");
			assert_eq!(s.block(3, 0, 0), None);
			assert_eq!(s.unknown_blocks(), ["minecraft:old_block"]);
		}
	}

	#[test]
	fn paste_into_an_instance() {
		let s = Schematic::from_bytes(&gzip(&schematic(3))).unwrap();
		let east = with_property(OAK_STAIRS, "facing", "east").unwrap();
		let mut instance = Instance::new(DimensionType::OVERWORLD, VoidGenerator);
		instance.set_block(BlockPos::new(11, 21, 10), STONE);

		assert_eq!(
			s.paste(
				&mut instance,
				BlockPos::new(10, 20, 10),
				PasteOptions {
					skip_air: true,
					use_offset: false
				}
			),
			7
		);
		assert_eq!(instance.get_block(BlockPos::new(12, 20, 11)), Some(STONE));
		assert_eq!(instance.get_block(BlockPos::new(10, 21, 10)), Some(east));
		assert_eq!(instance.get_block(BlockPos::new(11, 21, 10)), Some(STONE), "air is skipped");

		assert_eq!(
			s.paste(
				&mut instance,
				BlockPos::new(10, 20, 10),
				PasteOptions {
					skip_air: false,
					use_offset: true
				}
			),
			12
		);
		assert_eq!(instance.get_block(BlockPos::new(9, 21, 8)), Some(east));

		// Blocks above the world are not set.
		assert_eq!(s.paste(&mut instance, BlockPos::new(0, 319, 0), PasteOptions::default()), 6);
	}

	#[test]
	fn paste_into_a_template() {
		let s = Schematic::from_bytes(&gzip(&schematic(2))).unwrap();
		let mut template = InstanceTemplate::new(DimensionType::OVERWORLD);
		s.paste(&mut template, BlockPos::new(-1, 0, -1), PasteOptions::default());
		assert_eq!(template.get_block(BlockPos::new(-1, 0, -1)), Some(STONE));
		assert_eq!(template.chunk_count(), 4, "x -1 to 1 and z -1 to 0 are in four chunks");
	}

	#[test]
	fn bad_data_is_an_error() {
		let mut root = schematic(2);
		root.add("BlockData", NbtTag::ByteArray(NbtByteArray::new(varints(&[1, 1]))));
		assert!(Schematic::from_nbt(&root).is_err());
		let mut root = schematic(2);
		root.add("BlockData", NbtTag::ByteArray(NbtByteArray::new(varints(&[1; 11]).into_iter().chain(varints(&[7])).collect())));
		assert!(Schematic::from_nbt(&root).is_err(), "index 7 is not in the palette");
		assert!(Schematic::from_bytes(b"not nbt").is_err());
	}
}
