//! Chunk loaders. A loader reads saved chunks (for example from Anvil region files) and writes
//! changed chunks back.
//!
//! Chunk streaming and pre-generation call `load` on a worker thread (see `game::chunks`). Explicit loads (for example
//! `Instance::load_chunk`) call it on the game thread. `save` runs on a blocking thread of the
//! tokio runtime (see `SavePolicy`). Loads and saves can run at the same time, so a loader uses
//! `&self` and must be `Sync`. The instance does not ask the loader for a chunk that is in a
//! save: it uses its own copy of that chunk. A worker read that started before a save is not
//! used.

use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::dimension::DimensionType;
use std::collections::HashMap;
use std::sync::Mutex;

/// Reads and writes the chunks of one instance. An instance without a loader makes all chunks
/// with its generator.
pub trait ChunkLoader: Send + Sync {
	/// Whether this loader round-trips the chunk's saved entity snapshots.
	fn stores_entities(&self) -> bool {
		false
	}

	/// Read the chunk at `pos`. `Ok(None)` means that the chunk was never saved, so the instance
	/// uses its generator. After an error, the instance uses the generator and does not save that
	/// chunk, so the saved data stays.
	fn load(&self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>>;

	/// The registry IDs of valid structure starts in a saved chunk.
	/// `None` means no saved metadata is available. An empty list means there are no starts.
	fn structure_starts(&self, _pos: ChunkPos) -> anyhow::Result<Option<Vec<String>>> {
		Ok(None)
	}

	/// Write a chunk. After an error, the chunk keeps its save flag, so the next save tries again.
	fn save(&self, chunk: &Chunk) -> anyhow::Result<()>;

	/// Called after each group of saves, for loaders that buffer their writes.
	fn flush(&self) -> anyhow::Result<()> {
		Ok(())
	}
}

/// A loader that keeps the saved chunks in memory. It is for tests, and for instances that must
/// keep their changes after an unload but not after a restart.
#[derive(Debug, Default)]
pub struct MemoryChunkLoader {
	chunks: Mutex<HashMap<ChunkPos, Chunk>>,
	saves: Mutex<usize>,
}

impl MemoryChunkLoader {
	pub fn new() -> Self {
		Self::default()
	}

	/// The number of saved chunks.
	pub fn len(&self) -> usize {
		self.chunks.lock().expect("not poisoned").len()
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	/// The number of `save` calls.
	pub fn save_count(&self) -> usize {
		*self.saves.lock().expect("not poisoned")
	}

	/// The block state at a local position in a saved chunk.
	pub fn block(&self, pos: ChunkPos, x: u8, y: i32, z: u8) -> Option<i32> {
		self.chunks.lock().expect("not poisoned").get(&pos)?.block(x, y, z)
	}
}

impl ChunkLoader for MemoryChunkLoader {
	fn stores_entities(&self) -> bool {
		true
	}

	fn load(&self, pos: ChunkPos, _dimension: &DimensionType) -> anyhow::Result<Option<Chunk>> {
		Ok(self.chunks.lock().expect("not poisoned").get(&pos).map(Chunk::save_copy))
	}

	fn save(&self, chunk: &Chunk) -> anyhow::Result<()> {
		*self.saves.lock().expect("not poisoned") += 1;
		self.chunks.lock().expect("not poisoned").insert(chunk.pos(), chunk.save_copy());
		Ok(())
	}
}
