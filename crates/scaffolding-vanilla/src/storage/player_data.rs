//! Player data files: `players/data/<uuid>.dat`. The tag names are the same as vanilla, so a
//! vanilla server can read the position, the dimension and the game mode, and the reverse.
//!
//! A save keeps the tags of the old file that Scaffolding does not use (for example the abilities of a
//! player from a vanilla server).
//!
//! The inventory uses the vanilla 26.x tags: `Inventory` (slots 0 to 35), `equipment` (armor and
//! off hand) and `SelectedItemSlot`. Only some item components are saved (see
//! `ItemStack::to_nbt`).

use crate::storage::{read_nbt_file, write_nbt_file};
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtIntArray, NbtTag};
use scaffolding_core::instance::dimension::DimensionKey;
use scaffolding_core::inventory::slot;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{BlockPos, DeathLocation, ItemStack, PlayerStore, SavedPlayer, Vec3};
use std::path::PathBuf;
use uuid::Uuid;

/// The tag that holds the saved attachments of plugins. Vanilla ignores it.
pub const ATTACHMENTS_TAG: &str = "scaffolding:attachments";

/// The saved state of a player.
///
/// TODO: add the other vanilla tags (ender items, abilities, effects) when the game has them.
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
	/// The items by player inventory window slot (see `scaffolding::inventory::slot`).
	pub inventory: Vec<(usize, ItemStack)>,
	pub held_slot: u8,
	/// `Health`.
	pub health: f32,
	/// `AbsorptionAmount`.
	pub absorption: f32,
	/// `foodLevel`.
	pub food: i32,
	/// `foodSaturationLevel`.
	pub saturation: f32,
	/// The saved attachments (`ATTACHMENTS_TAG`).
	pub attachments: NbtCompound,
	/// `LastDeathLocation`: the dimension and the block of the last death.
	pub last_death: Option<DeathLocation>,
}

/// The `equipment` tag names of the window slots.
const EQUIPMENT: [(&str, usize); 5] = [("head", slot::HEAD), ("chest", slot::CHEST), ("legs", slot::LEGS), ("feet", slot::FEET), ("offhand", slot::OFF_HAND)];

/// The vanilla `Inventory` slot (0 to 8 hotbar, 9 to 35 main) of a window slot.
fn vanilla_slot(window_slot: usize) -> Option<i8> {
	if slot::HOTBAR.contains(&window_slot) {
		Some((window_slot - slot::HOTBAR.start) as i8)
	} else if slot::MAIN.contains(&window_slot) {
		Some(window_slot as i8)
	} else {
		None
	}
}

/// The window slot of a vanilla `Inventory` slot. Also reads the armor and off hand slots of
/// files from before 1.21.5 (100 to 103 and -106).
fn window_slot(vanilla: i8) -> Option<usize> {
	match vanilla {
		0..=8 => Some(slot::HOTBAR.start + vanilla as usize),
		9..=35 => Some(vanilla as usize),
		100 => Some(slot::FEET),
		101 => Some(slot::LEGS),
		102 => Some(slot::CHEST),
		103 => Some(slot::HEAD),
		-106 => Some(slot::OFF_HAND),
		_ => None,
	}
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
		let mut inventory = Vec::new();
		let mut equipment = NbtCompound::new_no_name();
		for (window_slot, item) in &self.inventory {
			if let Some(vanilla) = vanilla_slot(*window_slot) {
				let mut tag = item.to_nbt();
				tag.add("Slot", vanilla);
				inventory.push(tag);
			} else if let Some((name, _)) = EQUIPMENT.iter().find(|(_, s)| s == window_slot) {
				equipment.add(*name, item.to_nbt());
			}
		}
		nbt.add("Inventory", inventory);
		nbt.add("equipment", equipment);
		nbt.add("SelectedItemSlot", self.held_slot as i32);
		nbt.add("Health", self.health);
		nbt.add("AbsorptionAmount", self.absorption);
		nbt.add("foodLevel", self.food);
		nbt.add("foodSaturationLevel", self.saturation);
		nbt.add(ATTACHMENTS_TAG, self.attachments.clone());
		match &self.last_death {
			Some(death) => {
				let mut tag = NbtCompound::new_no_name();
				tag.add("dimension", death.dimension.as_str());
				let p = death.position;
				tag.add("pos", NbtTag::IntArray(NbtIntArray::new(vec![p.x, p.y, p.z])));
				nbt.add("LastDeathLocation", tag);
			}
			None => nbt.remove("LastDeathLocation"),
		}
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
			inventory: self.inventory.clone(),
			held_slot: self.held_slot,
			health: self.health,
			absorption: self.absorption,
			food: self.food,
			saturation: self.saturation,
			attachments: self.attachments.clone(),
			last_death: self.last_death.clone(),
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
			inventory: saved.inventory.clone(),
			held_slot: saved.held_slot,
			health: saved.health,
			absorption: saved.absorption,
			food: saved.food,
			saturation: saved.saturation,
			attachments: saved.attachments.clone(),
			last_death: saved.last_death.clone(),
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

		let mut inventory = Vec::new();
		if let Some(NbtTag::List(list)) = nbt.get("Inventory") {
			for tag in &list.list {
				let NbtTag::Compound(item) = tag else { continue };
				let Some(NbtTag::Byte(vanilla)) = item.get("Slot") else { continue };
				if let (Some(window_slot), Some(stack)) = (window_slot(*vanilla), ItemStack::from_nbt(item)) {
					inventory.push((window_slot, stack));
				}
			}
		}
		if let Some(NbtTag::Compound(equipment)) = nbt.get("equipment") {
			for (name, window_slot) in EQUIPMENT {
				if let Some(NbtTag::Compound(item)) = equipment.get(name)
					&& let Some(stack) = ItemStack::from_nbt(item)
				{
					inventory.push((window_slot, stack));
				}
			}
		}
		let held_slot = match nbt.get("SelectedItemSlot") {
			Some(NbtTag::Int(s)) => (*s).clamp(0, 8) as u8,
			_ => 0,
		};
		let float = |name: &str, default: f32| match nbt.get(name) {
			Some(NbtTag::Float(v)) if v.is_finite() => *v,
			_ => default,
		};
		let food = match nbt.get("foodLevel") {
			Some(NbtTag::Int(v)) => (*v).clamp(0, 20),
			_ => 20,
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
			inventory,
			held_slot,
			health: float("Health", 20.0),
			absorption: float("AbsorptionAmount", 0.0),
			food,
			saturation: float("foodSaturationLevel", 5.0),
			attachments: match nbt.get(ATTACHMENTS_TAG) {
				Some(NbtTag::Compound(c)) => {
					let mut c = c.clone();
					c.root_name = None;
					c
				}
				_ => NbtCompound::new_no_name(),
			},
			last_death: last_death(nbt),
		})
	}
}

/// The vanilla `LastDeathLocation`: `{dimension: "minecraft:overworld", pos: [I; x, y, z]}`.
fn last_death(nbt: &NbtCompound) -> Option<DeathLocation> {
	let Some(NbtTag::Compound(tag)) = nbt.get("LastDeathLocation") else { return None };
	let dimension = tag.get_string("dimension")?;
	let Some(NbtTag::IntArray(pos)) = tag.get("pos") else { return None };
	let [x, y, z] = pos.list[..] else { return None };
	Some(DeathLocation {
		dimension: DimensionKey::new(dimension),
		position: BlockPos::new(x, y, z),
	})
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
		let dir = std::env::temp_dir().join(format!("scaffolding-test-{name}-{}", std::process::id()));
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
			inventory: vec![
				(slot::hotbar(0), ItemStack::of("stone").unwrap().with_count(12)),
				(slot::MAIN.start, ItemStack::of("diamond_sword").unwrap().with_name("Blade")),
				(slot::HEAD, ItemStack::of("iron_helmet").unwrap()),
				(slot::OFF_HAND, ItemStack::of("shield").unwrap()),
			],
			held_slot: 3,
			health: 13.5,
			absorption: 2.0,
			food: 17,
			saturation: 1.5,
			attachments,
			last_death: Some(DeathLocation {
				dimension: DimensionKey::the_nether(),
				position: BlockPos::new(-4, 70, 12),
			}),
		}
	}

	#[test]
	fn save_keeps_unknown_tags() {
		let level = temp_level("player-tags");
		let storage = level.player_data();
		let uuid = Uuid::from_u128(2);
		let mut vanilla = sample().to_nbt();
		vanilla.add("XpLevel", 30);
		write_nbt_file(&storage.path(&uuid), &vanilla).unwrap();

		let mut data = sample();
		data.previous_game_mode = None;
		storage.save(&uuid, &data).unwrap();
		let nbt = read_nbt_file(&storage.path(&uuid)).unwrap();
		assert_eq!(nbt.get("XpLevel"), Some(&NbtTag::Int(30)));
		assert_eq!(nbt.get("Health"), Some(&NbtTag::Float(13.5)));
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
	fn inventory_uses_the_vanilla_tags() {
		let nbt = sample().to_nbt();
		let Some(NbtTag::List(items)) = nbt.get("Inventory") else { panic!("no Inventory list") };
		let slots: Vec<&NbtTag> = items
			.list
			.iter()
			.filter_map(|t| match t {
				NbtTag::Compound(c) => c.get("Slot"),
				_ => None,
			})
			.collect();
		assert_eq!(slots, vec![&NbtTag::Byte(0), &NbtTag::Byte(9)], "hotbar slot 0 is 0, the first main slot is 9");
		let Some(NbtTag::Compound(equipment)) = nbt.get("equipment") else { panic!("no equipment") };
		assert!(equipment.get("head").is_some() && equipment.get("offhand").is_some());
		assert_eq!(nbt.get("SelectedItemSlot"), Some(&NbtTag::Int(3)));
	}

	#[test]
	fn reads_old_armor_slots() {
		let mut nbt = sample().to_nbt();
		let mut boots = ItemStack::of("iron_boots").unwrap().to_nbt();
		boots.add("Slot", 100i8);
		nbt.add("Inventory", vec![boots]);
		nbt.remove("equipment");
		let data = PlayerData::from_nbt(&nbt).unwrap();
		assert_eq!(data.inventory, vec![(slot::FEET, ItemStack::of("iron_boots").unwrap())]);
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
