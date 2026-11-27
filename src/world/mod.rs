//! The world layer. A server has one or more worlds (vanilla calls them levels). Each world is one
//! dimension: it has a key, a dimension type, a generator and a spawn point.

pub mod dimension;
pub mod generator;

use crate::network::ConnectionHandle;
use crate::world::dimension::{DimensionKey, DimensionType};
use crate::world::generator::{ChunkGenerator, FlatGenerator, FlatLayer};
use sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, END_STONE, GRASS_BLOCK, NETHERRACK};
use sandstone::protocol::game::world::chunk::{ChunkData, LightData};
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::{ChunkBatchFinishedPacket, ChunkBatchStartPacket, ChunkDataUpdateLightPacket, GameEventPacket, Packet, SetCenterChunkPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// A block position and a look direction. Players without saved data appear here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPoint {
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub yaw: f32,
}

/// One dimension.
pub struct World {
	pub key: DimensionKey,
	pub dimension_type: DimensionType,
	pub spawn: SpawnPoint,
	generator: Box<dyn ChunkGenerator>,
	// TODO(plan step 5): loaded chunks, block get and set, region file storage in
	// `LevelStorage::dimension_dir(&self.key)`.
}

impl World {
	/// Make a world. The spawn point is on the surface at 0, 0.
	pub fn new(key: DimensionKey, dimension_type: DimensionType, generator: impl ChunkGenerator + 'static) -> Self {
		let spawn = SpawnPoint {
			x: 0,
			y: generator.surface_y(0, 0),
			z: 0,
			yaw: 0.0,
		};
		Self {
			key,
			dimension_type,
			spawn,
			generator: Box::new(generator),
		}
	}

	pub fn chunk(&self, chunk_x: i32, chunk_z: i32) -> (ChunkData, LightData) {
		self.generator.generate(chunk_x, chunk_z)
	}
}

/// All worlds of the server. The order is the order of the dimension list in Login (play).
pub struct Worlds {
	worlds: Vec<World>,
}

impl Worlds {
	pub fn new() -> Self {
		Self {
			worlds: Vec::new(),
		}
	}

	/// The three vanilla dimensions: overworld, the nether and the end.
	/// TODO(plan step 10): replace the flat generators with terrain generators.
	pub fn vanilla() -> Self {
		let mut worlds = Self::new();
		worlds.add(World::new(
			DimensionKey::overworld(),
			DimensionType::OVERWORLD,
			FlatGenerator::new(
				&DimensionType::OVERWORLD,
				&[FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)],
				"minecraft:plains",
			),
		));
		worlds.add(World::new(
			DimensionKey::the_nether(),
			DimensionType::THE_NETHER,
			FlatGenerator::new(&DimensionType::THE_NETHER, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(NETHERRACK, 3)], "minecraft:nether_wastes"),
		));
		worlds.add(World::new(
			DimensionKey::the_end(),
			DimensionType::THE_END,
			FlatGenerator::new(&DimensionType::THE_END, &[FlatLayer::new(END_STONE, 4)], "minecraft:the_end"),
		));
		worlds
	}

	/// Add a world. A world with the same key is replaced.
	pub fn add(&mut self, world: World) {
		match self.worlds.iter_mut().find(|w| w.key == world.key) {
			Some(old) => *old = world,
			None => self.worlds.push(world),
		}
	}

	pub fn get(&self, key: &DimensionKey) -> Option<&World> {
		self.worlds.iter().find(|w| &w.key == key)
	}

	pub fn get_mut(&mut self, key: &DimensionKey) -> Option<&mut World> {
		self.worlds.iter_mut().find(|w| &w.key == key)
	}

	/// The world for new players: the overworld, or the first world if there is no overworld.
	///
	/// Panics if there are no worlds.
	pub fn default_world(&self) -> &World {
		self.get(&DimensionKey::overworld()).or(self.worlds.first()).expect("the server has at least one world")
	}

	pub fn iter(&self) -> impl Iterator<Item = &World> {
		self.worlds.iter()
	}

	pub fn is_empty(&self) -> bool {
		self.worlds.is_empty()
	}
}

impl Default for Worlds {
	fn default() -> Self {
		Self::vanilla()
	}
}

/// The chunk that holds a block coordinate.
pub fn chunk_coord(block: f64) -> i32 {
	(block.floor() as i32) >> 4
}

/// Send the chunks in view distance around a chunk to a player.
///
/// TODO(plan step 4): load and unload chunks as the player moves, and use the client
/// "chunks per tick" answer to limit the send speed.
pub fn send_chunks_around(conn: &ConnectionHandle, world: &World, center_x: i32, center_z: i32, view_distance: i32) {
	conn.send(Packet::GameEvent(GameEventPacket::new(GameEventType::StartWaitingForLevelChunks, 0.0)));
	conn.send(Packet::SetCenterChunk(SetCenterChunkPacket::new(VarInt(center_x), VarInt(center_z))));
	conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));

	let mut count = 0;
	for x in center_x - view_distance..=center_x + view_distance {
		for z in center_z - view_distance..=center_z + view_distance {
			let (chunk, light) = world.chunk(x, z);
			conn.send(Packet::ChunkDataUpdateLight(ChunkDataUpdateLightPacket::new(x, z, chunk, light)));
			count += 1;
		}
	}

	conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(count))));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vanilla_has_three_dimensions() {
		let worlds = Worlds::vanilla();
		let keys: Vec<_> = worlds.iter().map(|w| w.key.as_str().to_string()).collect();
		assert_eq!(keys, [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END]);
		assert_eq!(worlds.default_world().key, DimensionKey::overworld());
		assert_eq!(worlds.default_world().spawn.y, -60);
	}

	#[test]
	fn chunk_coords() {
		assert_eq!(chunk_coord(15.9), 0);
		assert_eq!(chunk_coord(16.0), 1);
		assert_eq!(chunk_coord(-0.1), -1);
		assert_eq!(chunk_coord(-16.0), -1);
		assert_eq!(chunk_coord(-16.1), -2);
	}
}
