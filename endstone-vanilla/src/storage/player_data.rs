//! Player data files: `players/data/<uuid>.dat`. The tag names are the same as vanilla, so a
//! vanilla server can read the position, the dimension and the game mode, and the reverse.

use crate::storage::{read_nbt_file, write_nbt_file};
use endstone::Vec3;
use endstone::instance::dimension::DimensionKey;
use endstone::player::gamemode::GameMode;
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::path::PathBuf;
use uuid::Uuid;

/// The saved state of a player.
///
/// TODO: add the other vanilla tags (health, food, inventory, ender items, abilities) when the
/// game has them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerData {
	pub dimension: DimensionKey,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
}

impl PlayerData {
	pub fn to_nbt(&self) -> NbtCompound {
		let mut nbt = NbtCompound::new(Some(""));
		nbt.add("DataVersion", DATA_VERSION);
		nbt.add("Dimension", self.dimension.as_str());
		nbt.add("Pos", vec![self.position.x, self.position.y, self.position.z]);
		nbt.add("Rotation", vec![self.yaw, self.pitch]);
		nbt.add("OnGround", self.on_ground);
		nbt.add("playerGameType", self.game_mode.id());
		if let Some(previous) = self.previous_game_mode {
			nbt.add("previousPlayerGameType", previous.id());
		}
		nbt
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
			dimension: DimensionKey::new(nbt.get_string("Dimension").unwrap_or_else(|| DimensionKey::OVERWORLD.to_string())),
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

	pub fn save(&self, uuid: &Uuid, data: &PlayerData) -> anyhow::Result<()> {
		write_nbt_file(&self.path(uuid), &data.to_nbt())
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
		PlayerData {
			dimension: DimensionKey::the_nether(),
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
		}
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
