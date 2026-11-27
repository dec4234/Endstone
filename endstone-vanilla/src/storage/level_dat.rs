//! `level.dat`: the spawn point, the time and the seed of a vanilla level, and `session.lock`.
//!
//! A read and a write keep the tags that Endstone does not use, so a `level.dat` from vanilla
//! keeps its game rules, data packs and world generation settings.

use crate::storage::{read_nbt_file, write_nbt_file};
use endstone::instance::dimension::DimensionKey;
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtIntArray, NbtTag};
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The `version` tag of vanilla `level.dat` files (the Anvil format).
const ANVIL_VERSION: i32 = 19133;

/// The world spawn point.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSpawn {
	pub dimension: DimensionKey,
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub yaw: f32,
	pub pitch: f32,
}

/// The data in `level.dat` that Endstone uses.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelData {
	pub level_name: String,
	/// `None` if the file has no spawn point. The spawn of the default instance is then used.
	pub spawn: Option<WorldSpawn>,
	/// The ticks since the level was made (vanilla `Time`).
	pub time: i64,
	/// The time of day (vanilla `DayTime`).
	pub day_time: i64,
	pub seed: i64,
	/// The other tags of the `Data` compound.
	other: NbtCompound,
}

impl LevelData {
	/// The data of a new level, with a random seed.
	pub fn new(level_name: impl Into<String>) -> Self {
		Self {
			level_name: level_name.into(),
			spawn: None,
			time: 0,
			day_time: 0,
			seed: random_seed(),
			other: NbtCompound::new_no_name(),
		}
	}

	/// Read `level.dat`. Returns `Ok(None)` if the file does not exist.
	pub fn read(path: &Path) -> anyhow::Result<Option<Self>> {
		if !path.exists() {
			return Ok(None);
		}
		let root = read_nbt_file(path)?;
		let Some(NbtTag::Compound(data)) = root.get("Data") else {
			anyhow::bail!("{}: no Data compound", path.display());
		};
		Ok(Some(Self::from_nbt(data.clone())))
	}

	fn from_nbt(mut data: NbtCompound) -> Self {
		let long = |data: &NbtCompound, name: &str| match data.get(name) {
			Some(NbtTag::Long(v)) => Some(*v),
			_ => None,
		};
		let int = |data: &NbtCompound, name: &str| match data.get(name) {
			Some(NbtTag::Int(v)) => Some(*v),
			_ => None,
		};

		// 1.21.9 and later: a `spawn` compound. Before: SpawnX, SpawnY, SpawnZ and SpawnAngle.
		let spawn = match data.get("spawn") {
			Some(NbtTag::Compound(spawn)) => match spawn.get("pos") {
				Some(NbtTag::IntArray(pos)) if pos.list.len() == 3 => Some(WorldSpawn {
					dimension: DimensionKey::new(spawn.get_string("dimension").unwrap_or_else(|| DimensionKey::OVERWORLD.to_string())),
					x: pos.list[0],
					y: pos.list[1],
					z: pos.list[2],
					yaw: float(spawn.get("yaw")),
					pitch: float(spawn.get("pitch")),
				}),
				_ => None,
			},
			_ => match (int(&data, "SpawnX"), int(&data, "SpawnY"), int(&data, "SpawnZ")) {
				(Some(x), Some(y), Some(z)) => Some(WorldSpawn {
					dimension: DimensionKey::overworld(),
					x,
					y,
					z,
					yaw: float(data.get("SpawnAngle")),
					pitch: 0.0,
				}),
				_ => None,
			},
		};
		let seed = match data.get("WorldGenSettings") {
			Some(NbtTag::Compound(settings)) => long(settings, "seed"),
			_ => None,
		}
		.or_else(|| long(&data, "RandomSeed"))
		.unwrap_or_else(random_seed);

		let out = Self {
			level_name: data.get_string("LevelName").unwrap_or_default(),
			spawn,
			time: long(&data, "Time").unwrap_or(0),
			day_time: long(&data, "DayTime").unwrap_or(0),
			seed,
			other: NbtCompound::new_no_name(),
		};
		for tag in ["LevelName", "Time", "DayTime", "SpawnX", "SpawnY", "SpawnZ", "SpawnAngle", "RandomSeed"] {
			data.remove(tag);
		}
		data.root_name = None;
		Self {
			other: data,
			..out
		}
	}

	fn to_nbt(&self) -> NbtCompound {
		let mut data = self.other.clone();
		data.add("DataVersion", DATA_VERSION);
		data.add("version", ANVIL_VERSION);
		data.add("LevelName", self.level_name.as_str());
		data.add("LastPlayed", SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0));
		data.add("Time", self.time);
		data.add("DayTime", self.day_time);
		if let Some(spawn) = &self.spawn {
			let mut tag = NbtCompound::new_no_name();
			tag.add("dimension", spawn.dimension.as_str());
			tag.add("pos", NbtTag::IntArray(NbtIntArray::new(vec![spawn.x, spawn.y, spawn.z])));
			tag.add("yaw", spawn.yaw);
			tag.add("pitch", spawn.pitch);
			data.add("spawn", tag);
		}
		let mut settings = match data.get("WorldGenSettings") {
			Some(NbtTag::Compound(settings)) => settings.clone(),
			_ => NbtCompound::new_no_name(),
		};
		settings.add("seed", self.seed);
		data.add("WorldGenSettings", settings);

		let mut root = NbtCompound::new(Some(""));
		root.add("Data", data);
		root
	}

	/// Write `level.dat` (a temporary file, then a rename).
	pub fn write(&self, path: &Path) -> anyhow::Result<()> {
		write_nbt_file(path, &self.to_nbt())
	}
}

fn float(tag: Option<&NbtTag>) -> f32 {
	match tag {
		Some(NbtTag::Float(v)) => *v,
		_ => 0.0,
	}
}

fn random_seed() -> i64 {
	let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
	hasher.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
	hasher.finish() as i64
}

/// The `session.lock` file of a level. While a server holds it, a second server cannot open the
/// same level. The lock goes away when this value is dropped or the process stops.
#[derive(Debug)]
pub struct SessionLock {
	_file: File,
}

impl SessionLock {
	/// Make `session.lock` in `root` and lock it. Gives an error if another process has the lock.
	pub fn acquire(root: &Path) -> anyhow::Result<Self> {
		std::fs::create_dir_all(root)?;
		let path = root.join("session.lock");
		let mut file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&path)?;
		file.try_lock().map_err(|e| anyhow::anyhow!("{} is locked, so another server uses this level ({e})", path.display()))?;
		// Vanilla writes a snowman.
		file.set_len(0)?;
		file.write_all("\u{2603}".as_bytes())?;
		file.flush()?;
		Ok(Self {
			_file: file,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn temp_dir(name: &str) -> std::path::PathBuf {
		let dir = std::env::temp_dir().join(format!("endstone-level-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn level_dat_round_trip_keeps_other_tags() {
		let dir = temp_dir("dat");
		let path = dir.join("level.dat");
		assert_eq!(LevelData::read(&path).unwrap(), None);

		let mut level = LevelData::new("world");
		level.spawn = Some(WorldSpawn {
			dimension: DimensionKey::overworld(),
			x: 10,
			y: -60,
			z: -4,
			yaw: 90.0,
			pitch: 0.0,
		});
		level.time = 1234;
		level.other.add("GameRules", NbtCompound::new_no_name());
		level.write(&path).unwrap();

		let back = LevelData::read(&path).unwrap().unwrap();
		assert_eq!(back.spawn, level.spawn);
		assert_eq!((back.time, back.seed, back.level_name.as_str()), (1234, level.seed, "world"));
		assert!(back.other.get("GameRules").is_some());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn reads_the_old_spawn_tags() {
		let mut data = NbtCompound::new_no_name();
		data.add("SpawnX", 1);
		data.add("SpawnY", 2);
		data.add("SpawnZ", 3);
		data.add("RandomSeed", 99i64);
		let level = LevelData::from_nbt(data);
		assert_eq!(level.spawn.map(|s| (s.x, s.y, s.z)), Some((1, 2, 3)));
		assert_eq!(level.seed, 99);
	}

	#[test]
	fn a_second_lock_fails() {
		let dir = temp_dir("lock");
		let lock = SessionLock::acquire(&dir).unwrap();
		assert!(SessionLock::acquire(&dir).is_err());
		drop(lock);
		assert!(SessionLock::acquire(&dir).is_ok());
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
