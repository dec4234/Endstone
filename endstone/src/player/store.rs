//! Player data that stays after a restart.
//!
//! A plugin gives the server one `PlayerStore` (`ctx.set_player_store`). The server then loads
//! the data of each player before `PlayerPreJoin`, and saves it when the player leaves, at each
//! autosave and at shutdown. The saves run off the game thread.
//!
//! The store saves the position, the look direction, the instance (by its name, see
//! `Instance::with_name`), the game mode, the health, the absorption, the food, the inventory (not the crafting grid, which goes back
//! into the inventory when a player leaves), the held slot, the last death location, and the attachments whose types are
//! in `ctx.saved_attachments`.

use crate::attachment::Attachments;
use crate::instance::Instances;
use crate::inventory::slot;
use crate::item::ItemStack;
use crate::player::gamemode::GameMode;
use crate::player::{DeathLocation, Player, Vec3};
use log::warn;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::any::Any;
use uuid::Uuid;

/// Vanilla saves every 6000 ticks (5 minutes at 20 TPS).
pub const DEFAULT_AUTOSAVE_INTERVAL: u64 = 6000;

/// The saved state of one player.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPlayer {
	/// The name of the instance of the player, or `None` if the instance has no name.
	pub instance: Option<String>,
	/// The position of the feet.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	/// The items, by player inventory window slot (see `inventory::slot`): armor, main, hotbar
	/// and off hand.
	pub inventory: Vec<(usize, ItemStack)>,
	/// The selected hotbar slot (0 to 8).
	pub held_slot: u8,
	pub health: f32,
	pub absorption: f32,
	/// The food level (0 to 20).
	pub food: i32,
	pub saturation: f32,
	/// The saved attachments: one tag for each `SavedAttachment::KEY`.
	pub attachments: NbtCompound,
	/// The place of the last death (`Player::last_death_location`).
	pub last_death: Option<DeathLocation>,
}

impl SavedPlayer {
	/// The state of an online player.
	pub fn of(player: &Player, instances: &Instances, saved: &SavedAttachments) -> Self {
		Self {
			instance: instances.get(player.instance()).and_then(|i| i.name()).map(str::to_string),
			position: player.position,
			yaw: player.yaw,
			pitch: player.pitch,
			on_ground: player.on_ground,
			game_mode: player.game_mode,
			previous_game_mode: player.previous_game_mode,
			inventory: player.inventory().iter().filter(|(s, _)| *s >= slot::HEAD).map(|(s, i)| (s, i.clone())).collect(),
			held_slot: player.held_slot(),
			health: player.health().current(),
			absorption: player.health().absorption(),
			food: player.food(),
			saturation: player.saturation(),
			attachments: saved.save(&player.attachments),
			last_death: player.last_death_location().cloned(),
		}
	}
}

/// Reads and writes player data. `load` runs on the game thread before `PlayerPreJoin`. `save`
/// runs on a blocking thread of the tokio runtime, one save at a time, in the order of the calls.
pub trait PlayerStore: Send + Sync {
	/// Read the data of a player. `Ok(None)` means a new player.
	fn load(&self, uuid: Uuid) -> anyhow::Result<Option<SavedPlayer>>;

	/// Write the data of a player. `name` is the player name, for the log.
	fn save(&self, uuid: Uuid, name: &str, data: &SavedPlayer) -> anyhow::Result<()>;

	/// The number of ticks between two saves of all online players. 0 turns the autosave off.
	fn autosave_interval(&self) -> u64 {
		DEFAULT_AUTOSAVE_INTERVAL
	}
}

/// An attachment type that the player store saves. Add the type with
/// `ctx.saved_attachments.register::<T>()`.
///
/// ```ignore
/// struct Coins(i32);
///
/// impl SavedAttachment for Coins {
///     const KEY: &'static str = "myplugin:coins";
///     fn to_nbt(&self) -> NbtTag { NbtTag::Int(self.0) }
///     fn from_nbt(tag: &NbtTag) -> anyhow::Result<Self> {
///         match tag { NbtTag::Int(v) => Ok(Coins(*v)), _ => anyhow::bail!("not an int") }
///     }
/// }
/// ```
pub trait SavedAttachment: Any + Send + Sized {
	/// The name of the tag. Use a namespace (`myplugin:coins`), so that two plugins do not use
	/// the same name.
	const KEY: &'static str;

	fn to_nbt(&self) -> NbtTag;

	fn from_nbt(tag: &NbtTag) -> anyhow::Result<Self>;
}

struct SavedType {
	key: &'static str,
	save: fn(&Attachments) -> Option<NbtTag>,
	load: fn(&mut Attachments, &NbtTag) -> anyhow::Result<()>,
}

fn save_one<T: SavedAttachment>(attachments: &Attachments) -> Option<NbtTag> {
	attachments.get::<T>().map(T::to_nbt)
}

fn load_one<T: SavedAttachment>(attachments: &mut Attachments, tag: &NbtTag) -> anyhow::Result<()> {
	attachments.insert(T::from_nbt(tag)?);
	Ok(())
}

/// The attachment types that the player store saves (`ctx.saved_attachments`).
#[derive(Default)]
pub struct SavedAttachments {
	types: Vec<SavedType>,
}

impl SavedAttachments {
	pub fn new() -> Self {
		Self::default()
	}

	/// Save the attachments of type `T`. Returns false if another type has the same key, and
	/// then `T` is not added.
	pub fn register<T: SavedAttachment>(&mut self) -> bool {
		if self.types.iter().any(|t| t.key == T::KEY) {
			warn!("Two saved attachment types have the key {}, so the second one is not saved", T::KEY);
			return false;
		}
		self.types.push(SavedType {
			key: T::KEY,
			save: save_one::<T>,
			load: load_one::<T>,
		});
		true
	}

	pub fn len(&self) -> usize {
		self.types.len()
	}

	pub fn is_empty(&self) -> bool {
		self.types.is_empty()
	}

	/// The tags of the saved attachments that `attachments` has.
	pub fn save(&self, attachments: &Attachments) -> NbtCompound {
		let mut nbt = NbtCompound::new_no_name();
		for t in &self.types {
			if let Some(tag) = (t.save)(attachments) {
				nbt.add(t.key, tag);
			}
		}
		nbt
	}

	/// Add the attachments in `nbt` to `attachments`. A tag that does not read gives a warning,
	/// and the other tags still load.
	pub fn load(&self, nbt: &NbtCompound, attachments: &mut Attachments) {
		for t in &self.types {
			if let Some(tag) = nbt.get(t.key)
				&& let Err(e) = (t.load)(attachments, tag)
			{
				warn!("Cannot read the saved attachment {}: {e:#}", t.key);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[derive(Debug, PartialEq)]
	struct Coins(i32);

	impl SavedAttachment for Coins {
		const KEY: &'static str = "test:coins";

		fn to_nbt(&self) -> NbtTag {
			NbtTag::Int(self.0)
		}

		fn from_nbt(tag: &NbtTag) -> anyhow::Result<Self> {
			match tag {
				NbtTag::Int(v) => Ok(Coins(*v)),
				_ => anyhow::bail!("not an int"),
			}
		}
	}

	struct NotSaved;

	#[test]
	fn registered_types_round_trip() {
		let mut saved = SavedAttachments::new();
		assert!(saved.register::<Coins>());
		assert!(!saved.register::<Coins>());

		let mut a = Attachments::new();
		a.insert(Coins(7));
		a.insert(NotSaved);
		let nbt = saved.save(&a);
		assert_eq!(nbt.get("test:coins"), Some(&NbtTag::Int(7)));

		let mut b = Attachments::new();
		saved.load(&nbt, &mut b);
		assert_eq!(b.get::<Coins>(), Some(&Coins(7)));
		assert!(!b.contains::<NotSaved>());

		let mut wrong = NbtCompound::new_no_name();
		wrong.add("test:coins", "text");
		let mut c = Attachments::new();
		saved.load(&wrong, &mut c);
		assert!(!c.contains::<Coins>());
	}
}
