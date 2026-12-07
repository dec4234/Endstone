//! Chunk generators. A generator makes the chunks of an instance that its loader does not have.

use crate::instance::SpawnPoint;
use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::dimension::DimensionType;
use crate::instance::loader::ChunkLoader;
use sandstone::protocol::game::world::anvil::vanilla_biomes;
use sandstone::protocol::game::world::block_states::AIR;

/// A structure's registry ID and its locate coordinates in blocks.
#[derive(Debug, PartialEq, Eq)]
pub struct LocatedStructure {
	pub name: String,
	pub position: [i32; 3],
}

/// Makes new chunk columns for one instance. Streaming can call `generate` concurrently on
/// worker threads. A generator should produce the same chunk regardless of request order.
pub trait ChunkGenerator: Send + Sync {
	/// Fill `chunk` (all air, biome 0) with the blocks of the column at `pos`.
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk);

	/// The Y of the first free block above the ground at a block column. The instance uses it
	/// to find a spawn point.
	fn surface_y(&self, x: i32, z: i32) -> i32;

	/// Search for one of the structure IDs around a block position, using saved starts from
	/// the loader when available. The default generator has no structure placements.
	fn locate_structure(&self, _names: &[&str], _origin: [i32; 3], _loader: Option<&dyn ChunkLoader>) -> anyhow::Result<Option<LocatedStructure>> {
		Ok(None)
	}

	/// Find a matching biome in the generator's biome source without generating chunks.
	fn locate_biome(&self, _names: &[&str], _origin: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		None
	}

	/// The spawn point of a new instance with this generator. The default is the surface at 0, 0
	/// (`surface_y(0, 0)`). A generator can search for a better point, as the vanilla overworld
	/// does.
	fn spawn_point(&self) -> SpawnPoint {
		SpawnPoint {
			x: 0,
			y: self.surface_y(0, 0),
			z: 0,
			yaw: 0.0,
		}
	}
}

/// A boxed generator is a generator, so code can select a generator at run time.
impl<G: ChunkGenerator + ?Sized> ChunkGenerator for Box<G> {
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		(**self).generate(pos, chunk);
	}

	fn surface_y(&self, x: i32, z: i32) -> i32 {
		(**self).surface_y(x, z)
	}

	fn spawn_point(&self) -> SpawnPoint {
		(**self).spawn_point()
	}

	fn locate_structure(&self, names: &[&str], origin: [i32; 3], loader: Option<&dyn ChunkLoader>) -> anyhow::Result<Option<LocatedStructure>> {
		(**self).locate_structure(names, origin, loader)
	}

	fn locate_biome(&self, names: &[&str], origin: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		(**self).locate_biome(names, origin)
	}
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
	template: Chunk,
	surface_y: i32,
}

impl FlatGenerator {
	pub fn new(dimension: &DimensionType, layers: &[FlatLayer], biome: &str) -> Self {
		let total: u32 = layers.iter().map(|l| l.count).sum();
		let column: Vec<i32> = layers.iter().flat_map(|l| std::iter::repeat_n(l.block_state, l.count as usize)).collect();

		let mut template = Chunk::new(ChunkPos::default(), dimension);
		template.fill_biome(biome_id(biome));
		for (i, state) in column.iter().enumerate().take(dimension.height as usize) {
			let y = dimension.min_y + i as i32;
			if i % 16 == 0 && column.get(i..i + 16).is_some_and(|s| s.iter().all(|b| b == state)) {
				template.fill_section(i / 16, *state);
			}
			if *state != AIR {
				for x in 0..16 {
					for z in 0..16 {
						template.set_block(x, y, z, *state);
					}
				}
			}
		}
		Self {
			template,
			surface_y: (dimension.min_y + total as i32).min(dimension.min_y + dimension.height),
		}
	}
}

impl ChunkGenerator for FlatGenerator {
	fn generate(&self, _pos: ChunkPos, chunk: &mut Chunk) {
		chunk.copy_from(&self.template);
	}

	fn surface_y(&self, _x: i32, _z: i32) -> i32 {
		self.surface_y
	}

	fn locate_biome(&self, names: &[&str], [x, y, z]: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
		let name = biome_name(self.template.biome(0, self.template.min_y(), 0)?)?;
		names.contains(&name).then(|| (name, [x, y.clamp(self.template.min_y() + 1, self.template.max_y()), z]))
	}
}

/// A generator that makes only air.
pub struct VoidGenerator;

impl ChunkGenerator for VoidGenerator {
	fn generate(&self, _pos: ChunkPos, _chunk: &mut Chunk) {}

	fn surface_y(&self, _x: i32, _z: i32) -> i32 {
		0
	}
}

/// The index of a biome in the vanilla `minecraft:worldgen/biome` registry. The login handler sends
/// this order when the client has the `minecraft:core` pack. An unknown biome gives 0.
pub fn biome_id(name: &str) -> i32 {
	vanilla_biomes().iter().position(|b| *b == name).unwrap_or(0) as i32
}

/// The name of a biome from its index in the vanilla `minecraft:worldgen/biome` registry (the
/// opposite of `biome_id`), or `None` for an index that is not in the registry.
pub fn biome_name(id: i32) -> Option<&'static str> {
	usize::try_from(id).ok().and_then(|i| vanilla_biomes().get(i).copied())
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

		let mut chunk = Chunk::new(ChunkPos::new(5, -3), &DimensionType::OVERWORLD);
		generator.generate(ChunkPos::new(5, -3), &mut chunk);
		assert_eq!(chunk.pos(), ChunkPos::new(5, -3));
		assert_eq!(chunk.block(4, -64, 4), Some(BEDROCK));
		assert_eq!(chunk.block(4, -61, 4), Some(GRASS_BLOCK));
		assert_eq!(chunk.block(4, -60, 4), Some(AIR));
		let data = chunk.to_packet_data();
		assert_eq!(data.data.data.len(), 24);
		assert_eq!(data.data.data[0].block_count, 4 * 256);
		assert_eq!(data.data.data[1].block_count, 0);
	}

	#[test]
	fn full_layer_sections_stay_single_valued() {
		let generator = FlatGenerator::new(&DimensionType::THE_NETHER, &[FlatLayer::new(BEDROCK, 32)], "minecraft:nether_wastes");
		let mut chunk = Chunk::new(ChunkPos::default(), &DimensionType::THE_NETHER);
		generator.generate(ChunkPos::default(), &mut chunk);
		let data = chunk.to_packet_data();
		assert_eq!(data.data.data.len(), 16);
		assert_eq!(data.data.data[1].block_states.bits_per_entry, 0);
		assert_eq!(data.data.data[1].block_count, 4096);
	}

	#[test]
	fn vanilla_biome_ids() {
		assert_eq!(biome_id("minecraft:plains"), 41);
	}
}
