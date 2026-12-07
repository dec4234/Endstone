//! Save data on disk. The folder layout is the same as a vanilla 26.x world:
//!
//! ```text
//! <level_name>/
//!   level.dat                               spawn, time, seed (gzip NBT)
//!   session.lock                            locked while a server uses the level
//!   dimensions/<namespace>/<path>/region/   the region files of each dimension (Anvil)
//!   players/data/<uuid>.dat                 player data (gzip NBT)
//! ```

pub mod anvil;
pub mod level_dat;
pub mod player_data;

use crate::storage::player_data::PlayerDataStorage;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sandstone::protocol::serialization::{McDeserializer, McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::nbt::NbtCompound;
use scaffolding_core::instance::dimension::DimensionKey;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The save folder of one server (vanilla: the `level-name` folder).
#[derive(Debug, Clone)]
pub struct LevelStorage {
	root: PathBuf,
}

impl LevelStorage {
	pub fn new(root: impl Into<PathBuf>) -> Self {
		Self {
			root: root.into(),
		}
	}

	pub fn root(&self) -> &Path {
		&self.root
	}

	/// The folder of one dimension, for example `world/dimensions/minecraft/the_nether`.
	pub fn dimension_dir(&self, key: &DimensionKey) -> PathBuf {
		self.root.join("dimensions").join(key.namespace()).join(key.path())
	}

	/// The region file folder of one dimension.
	pub fn region_dir(&self, key: &DimensionKey) -> PathBuf {
		self.dimension_dir(key).join("region")
	}

	pub fn level_dat(&self) -> PathBuf {
		self.root.join("level.dat")
	}

	pub fn player_data(&self) -> PlayerDataStorage {
		PlayerDataStorage::new(self.root.join("players").join("data"))
	}
}

/// Read a gzip file that holds one named root NBT compound.
pub fn read_nbt_file(path: &Path) -> anyhow::Result<NbtCompound> {
	let mut bytes = Vec::new();
	GzDecoder::new(std::fs::File::open(path)?).read_to_end(&mut bytes)?;
	let mut deserializer = McDeserializer::new(&bytes);
	NbtCompound::from_root(&mut deserializer).map_err(|e| anyhow::anyhow!("{}: invalid NBT: {e}", path.display()))
}

/// Write one named root NBT compound to a gzip file, the same as vanilla:
/// write `<name>.tmp`, move the old file to `<name>_old`, then move the new file into its place.
/// If the program stops in the middle, one complete copy stays on disk.
pub fn write_nbt_file(path: &Path, nbt: &NbtCompound) -> anyhow::Result<()> {
	let mut named = nbt.clone();
	if named.root_name.is_none() {
		named.root_name = Some(String::new());
	}
	let mut serializer = McSerializer::new();
	named.mc_serialize(&mut serializer).map_err(|e| anyhow::anyhow!("cannot serialize NBT: {e}"))?;

	if let Some(dir) = path.parent() {
		std::fs::create_dir_all(dir)?;
	}
	let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("data");
	let tmp = path.with_file_name(format!("{file_name}.tmp"));
	let old = path.with_file_name(format!("{file_name}_old"));

	let mut encoder = GzEncoder::new(std::fs::File::create(&tmp)?, Compression::default());
	encoder.write_all(&serializer.output)?;
	encoder.finish()?.sync_all()?;

	if path.exists() {
		std::fs::rename(path, &old)?;
	}
	std::fs::rename(&tmp, path)?;
	Ok(())
}
