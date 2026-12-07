//! `level.dat`: the spawn point, the time and the seed of a vanilla level, and `session.lock`.
//!
//! Since 26.1, vanilla keeps the seed in `data/minecraft/world_gen_settings.dat` (`data.seed`),
//! not in `level.dat`. A read takes the seed from that file first, and a write sets the seed in
//! that file too.
//!
//! A read and a write keep the tags that Scaffolding does not use, so a `level.dat` from vanilla
//! keeps its game rules, data packs and world generation settings.

use crate::storage::{read_nbt_file, write_nbt_file};
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtIntArray, NbtTag};
use scaffolding_core::instance::dimension::DimensionKey;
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

/// The data in `level.dat` that Scaffolding uses.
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

	/// Read `level.dat`. Returns `Ok(None)` if the file does not exist. The seed comes from
	/// `world_gen_settings.dat` next to it when that file exists (see `read_world_seed`).
	pub fn read(path: &Path) -> anyhow::Result<Option<Self>> {
		if !path.exists() {
			return Ok(None);
		}
		let root = read_nbt_file(path)?;
		let Some(NbtTag::Compound(data)) = root.get("Data") else {
			anyhow::bail!("{}: no Data compound", path.display());
		};
		let mut level = Self::from_nbt(data.clone());
		if let Some(seed) = world_gen_settings_seed(path)? {
			level.seed = seed;
		}
		Ok(Some(level))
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

	/// Write `level.dat` and the seed in `world_gen_settings.dat` (each a temporary file, then a
	/// rename). See `write_world_gen_settings`.
	pub fn write(&self, path: &Path) -> anyhow::Result<()> {
		write_nbt_file(path, &self.to_nbt())?;
		write_world_gen_settings(path, self.seed)
	}
}

/// The path of `data/minecraft/world_gen_settings.dat` for the `level.dat` at `level_dat`.
pub fn world_gen_settings_path(level_dat: &Path) -> std::path::PathBuf {
	level_dat.parent().unwrap_or(Path::new("")).join("data").join("minecraft").join("world_gen_settings.dat")
}

/// Set the seed in `world_gen_settings.dat` for the `level.dat` at `level_dat`. An existing file
/// keeps its other tags (the dimensions, `generate_structures` and `bonus_chest`). A new file gets
/// the settings that vanilla 26.3 writes for a new default world: the vanilla noise generators for
/// the three dimensions, structures on, and no bonus chest.
pub fn write_world_gen_settings(level_dat: &Path, seed: i64) -> anyhow::Result<()> {
	let path = world_gen_settings_path(level_dat);
	let mut root = if path.exists() {
		read_nbt_file(&path)?
	} else {
		NbtCompound::new(Some(""))
	};
	let mut data = match root.get("data") {
		Some(NbtTag::Compound(data)) => data.clone(),
		_ => default_world_gen_settings(),
	};
	data.add("seed", seed);
	root.add("data", data);
	root.add("DataVersion", DATA_VERSION);
	write_nbt_file(&path, &root)
}

/// The `data` compound of `world_gen_settings.dat` for a new default world, without the seed.
fn default_world_gen_settings() -> NbtCompound {
	let dimension = |kind: &str, settings: &str, biome_source: NbtCompound| {
		let mut generator = NbtCompound::new_no_name();
		generator.add("type", "minecraft:noise");
		generator.add("settings", settings);
		generator.add("biome_source", biome_source);
		let mut dimension = NbtCompound::new_no_name();
		dimension.add("type", kind);
		dimension.add("generator", generator);
		dimension
	};
	let multi_noise = |preset: &str| {
		let mut source = NbtCompound::new_no_name();
		source.add("type", "minecraft:multi_noise");
		source.add("preset", preset);
		source
	};
	let mut end_source = NbtCompound::new_no_name();
	end_source.add("type", "minecraft:the_end");

	let mut dimensions = NbtCompound::new_no_name();
	dimensions.add(DimensionKey::OVERWORLD, dimension(DimensionKey::OVERWORLD, "minecraft:overworld", multi_noise("minecraft:overworld")));
	dimensions.add(DimensionKey::THE_NETHER, dimension(DimensionKey::THE_NETHER, "minecraft:nether", multi_noise("minecraft:nether")));
	dimensions.add(DimensionKey::THE_END, dimension(DimensionKey::THE_END, "minecraft:end", end_source));

	let mut data = NbtCompound::new_no_name();
	data.add("bonus_chest", 0i8);
	data.add("generate_structures", 1i8);
	data.add("dimensions", dimensions);
	data
}

/// The seed in `world_gen_settings.dat` (26.1 and later), or `None` if the file does not exist or
/// has no seed.
fn world_gen_settings_seed(level_dat: &Path) -> anyhow::Result<Option<i64>> {
	let path = world_gen_settings_path(level_dat);
	if !path.exists() {
		return Ok(None);
	}
	let root = read_nbt_file(&path)?;
	Ok(match root.get("data") {
		Some(NbtTag::Compound(data)) => match data.get("seed") {
			Some(NbtTag::Long(seed)) => Some(*seed),
			_ => None,
		},
		_ => None,
	})
}

/// The seed of the level at `level_dat`, as vanilla reads it: from `world_gen_settings.dat`
/// (26.1 and later), else from `level.dat` (`WorldGenSettings.seed`, then `RandomSeed`). `None` if
/// no file has a seed. Unlike `LevelData::read`, this never makes a random seed.
pub fn read_world_seed(level_dat: &Path) -> anyhow::Result<Option<i64>> {
	if let Some(seed) = world_gen_settings_seed(level_dat)? {
		return Ok(Some(seed));
	}
	if !level_dat.exists() {
		return Ok(None);
	}
	let root = read_nbt_file(level_dat)?;
	let data = match root.get("Data") {
		Some(NbtTag::Compound(data)) => data,
		_ => return Ok(None),
	};
	let long = |c: &NbtCompound, name: &str| match c.get(name) {
		Some(NbtTag::Long(v)) => Some(*v),
		_ => None,
	};
	Ok(match data.get("WorldGenSettings") {
		Some(NbtTag::Compound(settings)) => long(settings, "seed"),
		_ => None,
	}
	.or_else(|| long(data, "RandomSeed")))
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
		let dir = std::env::temp_dir().join(format!("scaffolding-level-{name}-{}", std::process::id()));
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

	/// 26.1 and later keep the seed in `data/minecraft/world_gen_settings.dat`.
	#[test]
	fn the_seed_comes_from_world_gen_settings() {
		let dir = temp_dir("settings");
		let path = dir.join("level.dat");
		assert_eq!(read_world_seed(&path).unwrap(), None);

		// The older level.dat tag alone.
		let mut data = NbtCompound::new_no_name();
		data.add("RandomSeed", 5i64);
		let mut root = NbtCompound::new(Some(""));
		root.add("Data", data);
		write_nbt_file(&path, &root).unwrap();
		assert_eq!(read_world_seed(&path).unwrap(), Some(5), "the older level.dat tag");

		let mut data = NbtCompound::new_no_name();
		data.add("seed", -8712331004995642117i64);
		let mut root = NbtCompound::new(Some(""));
		root.add("data", data);
		let settings = world_gen_settings_path(&path);
		std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
		write_nbt_file(&settings, &root).unwrap();

		assert_eq!(read_world_seed(&path).unwrap(), Some(-8712331004995642117));
		assert_eq!(LevelData::read(&path).unwrap().unwrap().seed, -8712331004995642117);
		std::fs::remove_dir_all(&dir).unwrap();
	}

	/// A write makes the vanilla default `world_gen_settings.dat`, and a later write changes only
	/// the seed of an existing file.
	#[test]
	fn a_write_sets_the_seed_in_world_gen_settings() {
		let dir = temp_dir("write-settings");
		let path = dir.join("level.dat");
		let mut level = LevelData::new("world");
		level.seed = -42;
		level.write(&path).unwrap();
		assert_eq!(read_world_seed(&path).unwrap(), Some(-42));

		let settings = world_gen_settings_path(&path);
		let root = read_nbt_file(&settings).unwrap();
		let Some(NbtTag::Compound(data)) = root.get("data") else { panic!("no data") };
		let Some(NbtTag::Compound(dimensions)) = data.get("dimensions") else { panic!("no dimensions") };
		let Some(NbtTag::Compound(end)) = dimensions.get(DimensionKey::THE_END) else { panic!("no end") };
		let Some(NbtTag::Compound(generator)) = end.get("generator") else { panic!("no generator") };
		assert_eq!(generator.get_string("settings").as_deref(), Some("minecraft:end"));
		assert!(matches!(root.get("DataVersion"), Some(NbtTag::Int(v)) if *v == DATA_VERSION));

		// A vanilla file with structures off keeps that setting.
		let mut changed = data.clone();
		changed.add("generate_structures", 0i8);
		let mut root = root.clone();
		root.add("data", changed);
		write_nbt_file(&settings, &root).unwrap();
		level.seed = 7;
		level.write(&path).unwrap();
		let root = read_nbt_file(&settings).unwrap();
		let Some(NbtTag::Compound(data)) = root.get("data") else { panic!("no data") };
		assert!(matches!(data.get("generate_structures"), Some(NbtTag::Byte(0))));
		assert!(matches!(data.get("seed"), Some(NbtTag::Long(7))));
		std::fs::remove_dir_all(&dir).unwrap();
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
