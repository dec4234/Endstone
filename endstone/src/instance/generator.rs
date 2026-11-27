//! Chunk generators. A generator makes the chunks of a world that are not on disk.

use crate::instance::dimension::DimensionType;
use sandstone::protocol::game::world::anvil::vanilla_biomes;
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::game::world::chunk::{ChunkByteData, ChunkData, ChunkSection, LightArray, LightData, PaletteFormatType, PalletedContainer};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use sandstone::util::java::bitset::BitSet;

/// Makes chunk columns for one world.
///
/// TODO(plan step 5): return a block model (`Chunk`) instead of packet data, so the world can
/// change and save blocks.
pub trait ChunkGenerator: Send {
	fn generate(&self, chunk_x: i32, chunk_z: i32) -> (ChunkData, LightData);

	/// The Y of the first free block above the ground at a block column. The world uses it to find
	/// a spawn point.
	fn surface_y(&self, x: i32, z: i32) -> i32;
}

/// One layer of a flat world: `count` blocks of the same block state, from the bottom up.
#[derive(Debug, Clone, Copy)]
pub struct FlatLayer {
	pub block_state: i32,
	pub count: u32,
}

impl FlatLayer {
	pub const fn new(block_state: i32, count: u32) -> Self {
		Self {
			block_state,
			count,
		}
	}
}

/// A world where every chunk is the same: a stack of layers from `min_y`, with one biome.
pub struct FlatGenerator {
	chunk: (ChunkData, LightData),
	surface_y: i32,
}

impl FlatGenerator {
	pub fn new(dimension: &DimensionType, layers: &[FlatLayer], biome: &str) -> Self {
		let biome = biome_id(biome);
		let total: u32 = layers.iter().map(|l| l.count).sum();
		let column: Vec<i32> = layers.iter().flat_map(|l| std::iter::repeat_n(l.block_state, l.count as usize)).collect();

		let sections = (0..dimension.section_count())
			.map(|s| {
				let blocks: Vec<i32> = (0..16).map(|y| column.get(s * 16 + y).copied().unwrap_or(AIR)).collect();
				layered_section(&blocks, biome)
			})
			.collect();

		let data = ChunkData {
			heightmaps: PrefixedArray::new(vec![]),
			data: ChunkByteData {
				data: sections,
			},
			block_entities: PrefixedArray::new(vec![]),
		};
		Self {
			chunk: (data, light_data(dimension)),
			surface_y: (dimension.min_y + total as i32).min(dimension.min_y + dimension.height),
		}
	}
}

impl ChunkGenerator for FlatGenerator {
	fn generate(&self, _chunk_x: i32, _chunk_z: i32) -> (ChunkData, LightData) {
		self.chunk.clone()
	}

	fn surface_y(&self, _x: i32, _z: i32) -> i32 {
		self.surface_y
	}
}

/// The index of a biome in the vanilla `minecraft:worldgen/biome` registry. The login handler sends
/// this order when the client has the `minecraft:core` pack. An unknown biome gives 0.
pub fn biome_id(name: &str) -> i32 {
	vanilla_biomes().iter().position(|b| *b == name).unwrap_or(0) as i32
}

/// A chunk section where each of the 16 Y levels has one block state.
fn layered_section(blocks: &[i32], biome: i32) -> ChunkSection {
	let mut palette: Vec<i32> = Vec::new();
	for b in blocks {
		if !palette.contains(b) {
			palette.push(*b);
		}
	}
	let solid_levels = blocks.iter().filter(|b| **b != AIR).count();

	let block_states = if palette.len() == 1 {
		PalletedContainer::single_valued(VarInt(palette[0]))
	} else {
		// The index order is YZX: index = (y << 8) | (z << 4) | x.
		let indices: Vec<u16> = blocks.iter().flat_map(|b| std::iter::repeat_n(palette.iter().position(|p| p == b).unwrap() as u16, 256)).collect();
		PalletedContainer::indirect(palette.into_iter().map(VarInt).collect(), &indices, PaletteFormatType::BLOCKS).expect("a palette with 2 to 16 entries is valid")
	};

	ChunkSection {
		block_count: (solid_levels * 256) as i16,
		fluid_count: 0,
		block_states,
		biomes: PalletedContainer::single_valued(VarInt(biome)),
	}
}

/// Full sky light in a dimension with a sky, and no light in other dimensions.
/// TODO(plan step 5): calculate light from the blocks.
fn light_data(dimension: &DimensionType) -> LightData {
	// The light arrays have one more section below and above the world.
	let count = dimension.section_count() + 2;
	let mut all = BitSet::new(count);
	for i in 0..count {
		all.set_bit(i, true);
	}

	let (sky_light_mask, empty_light_mask, sky_light) = if dimension.has_skylight {
		(
			all.clone(),
			BitSet::new(count),
			(0..count)
				.map(|_| LightArray {
					data: PrefixedArray::new(vec![0xFF; 2048]),
				})
				.collect(),
		)
	} else {
		(BitSet::new(count), all.clone(), Vec::new())
	};

	LightData {
		sky_light_mask,
		block_light_mask: BitSet::new(count),
		empty_light_mask,
		empty_block_light_mask: all,
		sky_light: PrefixedArray::new(sky_light),
		block_light: PrefixedArray::new(vec![]),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};

	#[test]
	fn flat_surface_and_sections() {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let generator = FlatGenerator::new(&DimensionType::OVERWORLD, &layers, "minecraft:plains");
		assert_eq!(generator.surface_y(0, 0), -60);

		let (chunk, light) = generator.generate(0, 0);
		assert_eq!(chunk.data.data.len(), 24);
		assert_eq!(chunk.data.data[0].block_count, 4 * 256);
		assert_eq!(chunk.data.data[1].block_count, 0);
		assert_eq!(light.sky_light.slice().len(), 26);
	}

	#[test]
	fn nether_has_no_sky_light() {
		let generator = FlatGenerator::new(&DimensionType::THE_NETHER, &[FlatLayer::new(BEDROCK, 1)], "minecraft:nether_wastes");
		let (chunk, light) = generator.generate(0, 0);
		assert_eq!(chunk.data.data.len(), 16);
		assert!(light.sky_light.slice().is_empty());
	}

	#[test]
	fn vanilla_biome_ids() {
		assert_eq!(biome_id("minecraft:plains"), 41);
	}
}
