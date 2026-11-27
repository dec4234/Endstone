//! Player data files: `players/data/<uuid>.dat`. The tag names are the same as vanilla, so a
//! vanilla server can read the position, the dimension and the game mode, and the reverse.
//!
//! A save keeps the tags of the old file that Endstone does not use (for example the inventory
//! of a player from a vanilla server).

use crate::storage::{read_nbt_file, write_nbt_file};
use endstone::instance::dimension::DimensionKey;
use endstone::player::gamemode::GameMode;
use endstone::{PlayerStore, SavedPlayer, Vec3};
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::path::PathBuf;
use uuid::Uuid;

/// The tag that holds the saved attachments of plugins. Vanilla ignores it.
pub const ATTACHMENTS_TAG: &str = "endstone:attachments";

/// The saved state of a player.
///
/// TODO: add the other vanilla tags (health, food, inventory, ender items, abilities) when the
/// game has them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerData {
	/// `None` if the player was in an instance with no name. Vanilla always writes a dimension.
	pub dimension: Option<DimensionKey>,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	/// The saved attachments (`ATTACHMENTS_TAG`).
	pub attachments: NbtCompound,
}

impl PlayerData {
	pub fn to_nbt(&self) -> NbtCompound {
		let mut nbt = NbtCompound::new(Some(""));
		self.write_into(&mut nbt);
		nbt
	}

	/// Write the tags into `nbt`, and keep its other tags.
	pub fn write_into(&self, nbt: &mut NbtCompound) {
		nbt.root_name = Some(String::new());
		nbt.add("DataVersion", DATA_VERSION);
		match &self.dimension {
			Some(dimension) => nbt.add("Dimension", dimension.as_str()),
			None => nbt.remove("Dimension"),
		}
		nbt.add("Pos", vec![self.position.x, self.position.y, self.position.z]);
		nbt.add("Rotation", vec![self.yaw, self.pitch]);
		nbt.add("OnGround", self.on_ground);
		nbt.add("playerGameType", self.game_mode.id());
		match self.previous_game_mode {
			Some(previous) => nbt.add("previousPlayerGameType", previous.id()),
			None => nbt.remove("previousPlayerGameType"),
		}
		nbt.add(ATTACHMENTS_TAG, self.attachments.clone());
	}

	/// The saved player for the core. The instance name is the dimension key.
	pub fn to_saved(&self) -> SavedPlayer {
		SavedPlayer {
			instance: self.dimension.as_ref().map(|d| d.as_str().to_string()),
			position: self.position,
			yaw: self.yaw,
			pitch: self.pitch,
			on_ground: self.on_ground,
			game_mode: self.game_mode,
			previous_game_mode: self.previous_game_mode,
			attachments: self.attachments.clone(),
		}
	}

	pub fn from_saved(saved: &SavedPlayer) -> Self {
		Self {
			dimension: saved.instance.as_deref().map(DimensionKey::new),
			position: saved.position,
			yaw: saved.yaw,
			pitch: saved.pitch,
			on_ground: saved.on_ground,
			game_mode: saved.game_mode,
			previous_game_mode: saved.previous_game_mode,
			attachments: saved.attachments.clone(),
		}
	}

	/// Read the data. A missing or wrong tag gives an error, except the optional tags.
	pub fn from_nbt(nbt: &NbtCompound) -> anyhow::Result<Self> {
		let pos: Vec<f64> = list(nbt, "Pos")?;
		let rotation: Vec<f32> = list(nbt, "Rotation")?;
		let [x, y, z] = pos[..] else { anyhow::bail!("Pos must have 3 values") };
		let [yaw, pitch] = rotation[..] else { anyhow::bail!("Rotation must have 2 values") };
		if !(x.is_finite() && y.is_finite() && z.is_finite() && yaw.is_finite() && pitch.is_finite()) {
			anyhow::bail!("Pos or Rotation is not a finite number");
		}

		let game_mode = match nbt.get("playerGameType") {
			Some(NbtTag::Int(id)) => GameMode::from_id(*id).unwrap_or_default(),
			_ => GameMode::default(),
		};
		let previous_game_mode = match nbt.get("previousPlayerGameType") {
			Some(NbtTag::Int(id)) => GameMode::from_id(*id),
			_ => None,
		};

		Ok(Self {
			dimension: nbt.get_string("Dimension").map(DimensionKey::new),
			position: Vec3 {
				x,
				y,
				z,
			},
			yaw,
			pitch,
			on_ground: matches!(nbt.get("OnGround"), Some(NbtTag::Byte(b)) if *b != 0),
			game_mode,
			previous_game_mode,
			attachments: match nbt.get(ATTACHMENTS_TAG) {
				Some(NbtTag::Compound(c)) => {
					let mut c = c.clone();
					c.root_name = None;
					c
				}
				_ => NbtCompound::new_no_name(),
			},
		})
	}
}

fn list<T>(nbt: &NbtCompound, name: &str) -> anyhow::Result<Vec<T>>
where
	Vec<T>: TryFrom<NbtTag>,
	<Vec<T> as TryFrom<NbtTag>>::Error: std::fmt::Debug,
{
	let tag = nbt.get(name).ok_or_else(|| anyhow::anyhow!("missing tag {name}"))?;
	Vec::<T>::try_from(tag.clone()).map_err(|e| anyhow::anyhow!("invalid tag {name}: {e:?}"))
}

/// Reads and writes the player data folder.
#[derive(Debug, Clone)]
pub struct PlayerDataStorage {
	dir: PathBuf,
}

impl PlayerDataStorage {
	pub fn new(dir: impl Into<PathBuf>) -> Self {
		Self {
			dir: dir.into(),
		}
	}

	pub fn path(&self, uuid: &Uuid) -> PathBuf {
		self.dir.join(format!("{uuid}.dat"))
	}

	/// Read a player's data. Returns `Ok(None)` if the player has no file (a new player).
	pub fn load(&self, uuid: &Uuid) -> anyhow::Result<Option<PlayerData>> {
		let path = self.path(uuid);
		if !path.exists() {
			return Ok(None);
		}
		PlayerData::from_nbt(&read_nbt_file(&path)?).map(Some)
	}

	/// Write a player's data. The tags of the old file that `PlayerData` does not have stay.
	pub fn save(&self, uuid: &Uuid, data: &PlayerData) -> anyhow::Result<()> {
		let path = self.path(uuid);
		let mut nbt = if path.exists() {
			read_nbt_file(&path).unwrap_or_else(|_| NbtCompound::new(Some("")))
		} else {
			NbtCompound::new(Some(""))
		};
		data.write_into(&mut nbt);
		write_nbt_file(&path, &nbt)
	}
}

impl PlayerStore for PlayerDataStorage {
	fn load(&self, uuid: Uuid) -> anyhow::Result<Option<SavedPlayer>> {
		Ok(PlayerDataStorage::load(self, &uuid)?.map(|d| d.to_saved()))
	}

	fn save(&self, uuid: Uuid, _name: &str, data: &SavedPlayer) -> anyhow::Result<()> {
		PlayerDataStorage::save(self, &uuid, &PlayerData::from_saved(data))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::storage::LevelStorage;

	fn temp_level(name: &str) -> LevelStorage {
		let dir = std::env::temp_dir().join(format!("endstone-test-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		LevelStorage::new(dir)
	}

	fn sample() -> PlayerData {
		let mut attachments = NbtCompound::new_no_name();
		attachments.add("test:coins", 5);
		PlayerData {
			dimension: Some(DimensionKey::the_nether()),
			position: Vec3 {
				x: 12.5,
				y: 70.0,
				z: -3.25,
			},
			yaw: 90.0,
			pitch: -10.0,
			on_ground: true,
			game_mode: GameMode::Creative,
			previous_game_mode: Some(GameMode::Survival),
			attachments,
		}
	}

	#[test]
	fn save_keeps_unknown_tags() {
		let level = temp_level("player-tags");
		let storage = level.player_data();
		let uuid = Uuid::from_u128(2);
		let mut vanilla = sample().to_nbt();
		vanilla.add("Health", 20.0f32);
		write_nbt_file(&storage.path(&uuid), &vanilla).unwrap();

		let mut data = sample();
		data.previous_game_mode = None;
		storage.save(&uuid, &data).unwrap();
		let nbt = read_nbt_file(&storage.path(&uuid)).unwrap();
		assert_eq!(nbt.get("Health"), Some(&NbtTag::Float(20.0)));
		assert!(nbt.get("previousPlayerGameType").is_none());
		assert_eq!(storage.load(&uuid).unwrap(), Some(data.clone()));
		assert_eq!(PlayerData::from_saved(&data.to_saved()), data);
		std::fs::remove_dir_all(level.root()).unwrap();
	}

	#[test]
	fn nbt_round_trip() {
		assert_eq!(PlayerData::from_nbt(&sample().to_nbt()).unwrap(), sample());
	}

	#[test]
	fn file_round_trip_and_backup() {
		let level = temp_level("player-data");
		let storage = level.player_data();
		let uuid = Uuid::from_u128(1);
		assert!(storage.load(&uuid).unwrap().is_none());

		storage.save(&uuid, &sample()).unwrap();
		let mut moved = sample();
		moved.position.x = 100.0;
		storage.save(&uuid, &moved).unwrap();

		assert_eq!(storage.load(&uuid).unwrap(), Some(moved));
		assert!(level.root().join("players/data").join(format!("{uuid}.dat_old")).exists());
		std::fs::remove_dir_all(level.root()).unwrap();
	}

	#[test]
	fn dimension_folders_match_vanilla() {
		let level = LevelStorage::new("world");
		assert_eq!(level.dimension_dir(&DimensionKey::the_end()), PathBuf::from("world/dimensions/minecraft/the_end"));
	}
}
