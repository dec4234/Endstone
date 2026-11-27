//! Chunk loaders. A loader reads saved chunks (for example from Anvil region files) and writes
//! changed chunks back.

use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::dimension::DimensionType;

/// Reads and writes the chunks of one instance. An instance without a loader makes all chunks
/// with its generator.
///
/// TODO(plan milestone 4.5): the instance calls `save` (off the game thread) for changed chunks.
pub trait ChunkLoader: Send {
	/// Read the chunk at `pos`. `Ok(None)` means that the chunk was never saved, so the instance
	/// uses its generator.
	fn load(&mut self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>>;

	/// Write a chunk.
	fn save(&mut self, chunk: &Chunk) -> anyhow::Result<()>;
}
