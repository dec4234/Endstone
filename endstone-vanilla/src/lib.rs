//! Optional vanilla parts for Endstone.
//!
//! `VanillaPlugin` makes the three vanilla dimensions as instances, saves player data in the
//! vanilla 26.x folder layout, and puts each player back where the player left.

pub mod storage;

use crate::storage::LevelStorage;
use crate::storage::player_data::PlayerData;
use endstone::instance::dimension::{DimensionKey, DimensionType};
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::{GameContext, Instance, InstanceId, Player, PlayerPreJoin, Plugin};
use log::{debug, error, info, warn};
use sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, END_STONE, GRASS_BLOCK, NETHERRACK};
use std::collections::HashMap;

/// Vanilla saves every 6000 ticks (5 minutes at 20 TPS).
pub const AUTOSAVE_INTERVAL_TICKS: u64 = 6000;

/// The vanilla dimensions (overworld, the nether, the end) as flat instances.
/// TODO(plan milestone 11): replace the flat generators with terrain generators.
pub fn vanilla_instances() -> Vec<Instance> {
	vec![
		Instance::new(
			DimensionType::OVERWORLD,
			FlatGenerator::new(
				&DimensionType::OVERWORLD,
				&[FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)],
				"minecraft:plains",
			),
		),
		Instance::new(
			DimensionType::THE_NETHER,
			FlatGenerator::new(&DimensionType::THE_NETHER, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(NETHERRACK, 3)], "minecraft:nether_wastes"),
		),
		Instance::new(
			DimensionType::THE_END,
			FlatGenerator::new(&DimensionType::THE_END, &[FlatLayer::new(END_STONE, 4)], "minecraft:the_end"),
		),
	]
}

/// A vanilla-style server: one instance for each vanilla dimension, and player data files.
pub struct VanillaPlugin {
	storage: LevelStorage,
	instances: Vec<Instance>,
	/// The instance of each dimension key. Vanilla has one level for each key.
	dimensions: HashMap<DimensionKey, InstanceId>,
	/// The instance for new players.
	default_instance: Option<InstanceId>,
}

impl VanillaPlugin {
	/// Save to the folder `level_name` (vanilla: `level-name`), with the vanilla dimensions.
	pub fn new(level_name: impl Into<std::path::PathBuf>) -> Self {
		Self::with_instances(level_name, vanilla_instances())
	}

	/// Use other instances. Each instance must have a different dimension key. New players go to
	/// the overworld, or to the first instance if there is no overworld.
	pub fn with_instances(level_name: impl Into<std::path::PathBuf>, instances: Vec<Instance>) -> Self {
		Self {
			storage: LevelStorage::new(level_name),
			instances,
			dimensions: HashMap::new(),
			default_instance: None,
		}
	}

	pub fn storage(&self) -> &LevelStorage {
		&self.storage
	}

	/// The instance of a dimension key, for example `minecraft:the_nether`.
	pub fn instance(&self, key: &DimensionKey) -> Option<InstanceId> {
		self.dimensions.get(key).copied()
	}

	/// The state to save in the player data file.
	pub fn player_data(ctx: &GameContext, player: &Player) -> Option<PlayerData> {
		Some(PlayerData {
			dimension: ctx.instances.get(player.instance())?.dimension_key.clone(),
			position: player.position,
			yaw: player.yaw,
			pitch: player.pitch,
			on_ground: player.on_ground,
			game_mode: player.game_mode,
			previous_game_mode: player.previous_game_mode,
		})
	}

	/// Save the data of one player. Errors go to the log, the same as vanilla.
	pub fn save_player(&self, ctx: &GameContext, player: &Player) {
		let Some(data) = Self::player_data(ctx, player) else {
			warn!("Cannot save the player data of {}: the player is not in an instance", player.name);
			return;
		};
		if let Err(e) = self.storage.player_data().save(&player.uuid, &data) {
			error!("Cannot save the player data of {} ({}): {e:#}", player.name, player.uuid);
		}
	}

	/// Save all players that are online.
	/// TODO(plan milestone 7): save changed chunks.
	pub fn save_all(&self, ctx: &GameContext) {
		for player in ctx.players.values() {
			self.save_player(ctx, player);
		}
	}
}

impl Plugin for VanillaPlugin {
	fn name(&self) -> &str {
		"vanilla"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		for instance in self.instances.drain(..) {
			let key = instance.dimension_key.clone();
			if self.dimensions.contains_key(&key) {
				warn!("Two vanilla instances have the dimension key {key}, so the second one is not used");
				continue;
			}
			self.dimensions.insert(key, ctx.instances.add(instance));
		}
		self.default_instance = self.dimensions.get(&DimensionKey::overworld()).or(self.dimensions.values().next()).copied();
		let mut keys: Vec<_> = self.dimensions.keys().map(|k| k.as_str()).collect();
		keys.sort();
		info!("Vanilla dimensions: {}", keys.join(", "));
		info!("Saving to {}", self.storage.root().display());
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		info!("Saving players");
		self.save_all(ctx);
	}

	fn on_tick(&mut self, ctx: &mut GameContext) {
		if ctx.tick.is_multiple_of(AUTOSAVE_INTERVAL_TICKS) {
			debug!("Autosave");
			self.save_all(ctx);
		}
	}

	/// Put the player where the saved data says, or at the spawn point of the default instance.
	fn on_player_pre_join(&mut self, _ctx: &mut GameContext, join: &mut PlayerPreJoin) {
		let profile = &join.profile;
		let saved = match self.storage.player_data().load(&profile.uuid) {
			Ok(saved) => saved,
			Err(e) => {
				warn!("Cannot read the player data of {} ({}), so the player starts at spawn: {e:#}", profile.name, profile.uuid);
				None
			}
		};

		join.instance = self.default_instance;
		let Some(data) = saved else { return };
		join.game_mode = data.game_mode;
		join.previous_game_mode = data.previous_game_mode;
		match self.dimensions.get(&data.dimension) {
			Some(instance) => {
				info!("Loaded player data of {} in {} at {:?}", profile.name, data.dimension, data.position);
				join.instance = Some(*instance);
				join.position = Some(data.position);
				join.rotation = Some((data.yaw, data.pitch));
			}
			None => warn!("Player {} was in unknown dimension {}, so the player starts at spawn", profile.name, data.dimension),
		}
	}

	fn on_player_leave(&mut self, ctx: &mut GameContext, player: &Player) {
		self.save_player(ctx, player);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vanilla_has_three_dimensions() {
		let instances = vanilla_instances();
		let keys: Vec<_> = instances.iter().map(|i| i.dimension_key.as_str()).collect();
		assert_eq!(keys, [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END]);
		assert_eq!(instances[0].spawn.y, -60);
	}
}
