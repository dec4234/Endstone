//! The world layer. A `ChunkProvider` gives chunk data to the game loop.

use crate::network::ConnectionHandle;
use sandstone::protocol::game::world::chunk::{ChunkData, LightData};
use sandstone::protocol::game::world::generator::superflat;
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::{ChunkBatchFinishedPacket, ChunkBatchStartPacket, ChunkDataUpdateLightPacket, GameEventPacket, Packet, SetCenterChunkPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// Gives chunk data for a chunk column.
///
/// TODO(plan step 5): add block get/set, an Anvil (region file) provider, and chunk caching.
pub trait ChunkProvider: Send {
	fn chunk(&self, x: i32, z: i32) -> (ChunkData, LightData);
}

/// A flat world where every chunk is the same.
pub struct SuperflatProvider {
	chunk: (ChunkData, LightData),
}

impl SuperflatProvider {
	pub fn new() -> Self {
		Self { chunk: superflat::superflat_chunk() }
	}
}

impl ChunkProvider for SuperflatProvider {
	fn chunk(&self, _x: i32, _z: i32) -> (ChunkData, LightData) {
		self.chunk.clone()
	}
}

/// Send the chunks around spawn to a player who just joined.
///
/// TODO(plan step 4): send chunks around the player's position, and load and unload chunks as the player moves.
pub fn send_spawn_chunks(conn: &ConnectionHandle, world: &dyn ChunkProvider, view_distance: i32) {
	conn.send(Packet::GameEvent(GameEventPacket::new(GameEventType::StartWaitingForLevelChunks, 0.0)));
	conn.send(Packet::SetCenterChunk(SetCenterChunkPacket::new(VarInt(0), VarInt(0))));
	conn.send(Packet::ChunkBatchStart(ChunkBatchStartPacket::new()));

	let mut count = 0;
	for x in -view_distance..=view_distance {
		for z in -view_distance..=view_distance {
			let (chunk, light) = world.chunk(x, z);
			conn.send(Packet::ChunkDataUpdateLight(ChunkDataUpdateLightPacket::new(x, z, chunk, light)));
			count += 1;
		}
	}

	conn.send(Packet::ChunkBatchFinished(ChunkBatchFinishedPacket::new(VarInt(count))));
}
