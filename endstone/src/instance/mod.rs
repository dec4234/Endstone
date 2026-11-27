//! Instances. An instance is one world that players can be in: it has a dimension type, a chunk
//! generator, a spawn point and plugin data. A server can have many instances, and many
//! instances can use the same dimension type (for example, 50 copies of one arena).
//!
//! The core has no default instance. A plugin adds instances (`ctx.instances.add`) and selects
//! the instance of each new player in `Plugin::on_player_pre_join`.

pub mod dimension;
pub mod generator;

use crate::attachment::{Attachments, impl_attachments};
use crate::instance::dimension::{DimensionKey, DimensionType};
use crate::instance::generator::ChunkGenerator;
use crate::network::ConnectionHandle;
use crate::player::Vec3;
use sandstone::protocol::game::world::chunk::{ChunkData, LightData};
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::{ChunkBatchFinishedPacket, ChunkBatchStartPacket, ChunkDataUpdateLightPacket, GameEventPacket, Packet, SetCenterChunkPacket, UnloadChunkPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};

new_key_type! {
	/// The ID of an instance. It is a generational key: after the instance is removed, the ID
	/// gives `None`, and a new instance never gets the same ID.
	pub struct InstanceId;
}

/// A block position and a look direction. Players without a selected position appear here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPoint {
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub yaw: f32,
}

impl SpawnPoint {
	/// The position of the feet of a player at this spawn point: the center of the block.
	pub fn position(&self) -> Vec3 {
		Vec3 {
			x: self.x as f64 + 0.5,
			y: self.y as f64,
			z: self.z as f64 + 0.5,
		}
	}
}

pub struct Instance {
	/// The dimension name that the client gets (Login and Respawn). It is not an ID: many
	/// instances can have the same key.
	pub dimension_key: DimensionKey,
	pub dimension_type: DimensionType,
	pub spawn: SpawnPoint,
	/// The client shows a flat world horizon (no fog below Y 0) if this is true.
	pub flat: bool,
	generator: Box<dyn ChunkGenerator>,
	attachments: Attachments,
	// TODO(plan milestone 4): loaded chunks, block get and set, a ChunkLoader.
}

impl_attachments!(Instance);

impl Instance {
	/// Make an instance. The dimension key is the name of the dimension type, and the spawn point
	/// is on the surface at 0, 0.
	pub fn new(dimension_type: DimensionType, generator: impl ChunkGenerator + 'static) -> Self {
		let spawn = SpawnPoint {
			x: 0,
			y: generator.surface_y(0, 0),
			z: 0,
			yaw: 0.0,
		};
		Self {
			dimension_key: DimensionKey::new(dimension_type.name),
			dimension_type,
			spawn,
			flat: true,
			generator: Box::new(generator),
			attachments: Attachments::new(),
		}
	}

	/// Set the dimension name that the client gets.
	pub fn with_key(mut self, key: DimensionKey) -> Self {
		self.dimension_key = key;
		self
	}

	pub fn with_spawn(mut self, spawn: SpawnPoint) -> Self {
		self.spawn = spawn;
		self
	}

	pub fn chunk(&self, chunk_x: i32, chunk_z: i32) -> (ChunkData, LightData) {
		self.generator.generate(chunk_x, chunk_z)
	}
}

/// All instances of the server.
#[derive(Default)]
pub struct Instances {
	map: SlotMap<InstanceId, Instance>,
}

impl Instances {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn add(&mut self, instance: Instance) -> InstanceId {
		self.map.insert(instance)
	}

	pub fn get(&self, id: InstanceId) -> Option<&Instance> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: InstanceId) -> Option<&mut Instance> {
		self.map.get_mut(id)
	}

	pub fn contains(&self, id: InstanceId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (InstanceId, &Instance)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (InstanceId, &mut Instance)> {
		self.map.iter_mut()
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	/// The dimension keys of all instances, with no duplicates, in the order of the instances.
	pub fn dimension_keys(&self) -> Vec<&DimensionKey> {
		let mut keys: Vec<&DimensionKey> = Vec::new();
		for (_, instance) in self.map.iter() {
			if !keys.contains(&&instance.dimension_key) {
				keys.push(&instance.dimension_key);
			}
		}
		keys
	}
}

/// The chunk that holds a block coordinate.
pub fn chunk_coord(block: f64) -> i32 {
	(block.floor() as i32) >> 4
}

/// A square of chunks that a client has loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkView {
	pub center_x: i32,
	pub center_z: i32,
	pub radius: i32,
}

impl ChunkView {
	/// A view of `radius` chunks around the chunk that holds `position`.
	pub fn around(position: Vec3, radius: i32) -> Self {
		Self {
			center_x: chunk_coord(position.x),
			center_z: chunk_coord(position.z),
			radius,
		}
	}

	/// All chunks of the view, nearest to the center first. The client shows the world when the
	/// chunk at the player arrives, so that chunk must not wait for the others.
	pub fn chunks(&self) -> Vec<(i32, i32)> {
		let ChunkView {
			center_x,
			center_z,
			radius,
		} = *self;
		let mut chunks: Vec<(i32, i32)> = (-radius..=radius).flat_map(|dx| (-radius..=radius).map(move |dz| (dx, dz))).collect();
		chunks.sort_by_key(|(dx, dz)| dx * dx + dz * dz);
		chunks.into_iter().map(|(dx, dz)| (center_x + dx, center_z + dz)).collect()
	}

	pub fn contains(&self, chunk_x: i32, chunk_z: i32) -> bool {
		(chunk_x - self.center_x).abs() <= self.radius && (chunk_z - self.center_z).abs() <= self.radius
	}
}

/// Send all chunks of `view` to a client.
///
/// Set `after_respawn` after Login (play) and Respawn. Then the client gets the "start waiting for
/// level chunks" event, and it shows the world when the chunk at its position arrives.
///
/// TODO(plan milestone 4): load and unload chunks as the player moves, and use the client
/// "chunks per tick" answer to limit the send speed.
pub fn send_chunks(conn: &ConnectionHandle, instance: &Instance, view: ChunkView, after_respawn: bool) {
	if after_respawn {
		conn.send(Packet::GameEvent(GameEventPacket::new(GameEventType::StartWaitingForLevelChunks, 0.0)));
	}
	conn.send(Packet::SetCenterChunk(SetCenterChunkPacket::new(VarInt(view.center_x), VarInt(view.center_z))));
	conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));

	let mut count = 0;
	for (x, z) in view.chunks() {
		let (chunk, light) = instance.chunk(x, z);
		conn.send(Packet::ChunkDataUpdateLight(ChunkDataUpdateLightPacket::new(x, z, chunk, light)));
		count += 1;
	}

	conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(count))));
}

/// Tell a client to forget the chunks of `old` that are not in `keep`.
pub fn unload_chunks(conn: &ConnectionHandle, old: ChunkView, keep: Option<ChunkView>) {
	for (x, z) in old.chunks() {
		if keep.is_some_and(|k| k.contains(x, z)) {
			continue;
		}
		conn.send(Packet::UnloadChunk(UnloadChunkPacket::new(z, x)));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use sandstone::protocol::game::world::block_states::{BEDROCK, STONE};

	fn flat(dimension_type: DimensionType) -> Instance {
		Instance::new(
			dimension_type,
			FlatGenerator::new(&dimension_type, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3)], "minecraft:plains"),
		)
	}

	#[test]
	fn instances_can_share_a_dimension_type() {
		let mut instances = Instances::new();
		let a = instances.add(flat(DimensionType::OVERWORLD));
		let b = instances.add(flat(DimensionType::OVERWORLD));
		let c = instances.add(flat(DimensionType::THE_END).with_key(DimensionKey::new("test:arena")));
		assert_ne!(a, b);
		assert_eq!(instances.len(), 3);
		assert_eq!(instances.get(a).unwrap().spawn.y, -60);
		assert_eq!(instances.get(c).unwrap().spawn.y, 4);
		let keys: Vec<_> = instances.dimension_keys().iter().map(|k| k.as_str()).collect();
		assert_eq!(keys, [DimensionKey::OVERWORLD, "test:arena"]);
	}

	#[test]
	fn chunk_view_covers_the_square() {
		let view = ChunkView {
			center_x: -1,
			center_z: 2,
			radius: 1,
		};
		let chunks = view.chunks();
		assert_eq!(chunks.len(), 9);
		assert_eq!(chunks[0], (-1, 2), "the center comes first");
		assert!(view.contains(0, 3) && !view.contains(1, 2));
		assert!(chunks.contains(&(-2, 1)) && chunks.contains(&(0, 3)));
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
