//! Optional vanilla parts for Scaffolding.
//!
//! `LevelPlugin` opens a level folder in the vanilla 26.x layout: it makes the three vanilla
//! dimensions as instances that load and save Anvil region files, reads and writes `level.dat`,
//! holds `session.lock`, and saves player data, so each player comes back where the player left.
//! A player respawns in the overworld. `VanillaCommandsPlugin` (see `commands`) adds the vanilla
//! commands, with the bans, the operators and the whitelist in the vanilla files (see `lists`).
//! `DeathPlugin` (see `death`) adds the death messages and the item drops. `MapsPlugin` (see
//! `maps`) adds the vanilla maps.
//! `SurvivalPlugin` (see `survival`) adds fall damage, hunger, eating, the damage of the world
//! and the status effects (see `effects`). `BlocksPlugin` (see `blocks`) adds the vanilla
//! placement rules: fences and walls connect, doors have two halves and open, and torches hang
//! on walls.

pub mod attributes;
pub mod block_drops;
#[cfg(feature = "blocks")]
pub mod blocks;
pub mod commands;
pub mod death;
pub mod effects;
pub mod enchantment;
pub mod experience;
pub mod explosion;
#[cfg(feature = "mobs")]
pub mod lightning;
pub mod lists;
pub mod maps;
#[cfg(feature = "mobs")]
pub mod mobs;
pub mod potion;
#[cfg(feature = "pvp")]
pub mod pvp;
pub mod respawn;
pub mod storage;
pub mod survival;
#[cfg(feature = "world-generation")]
pub mod worldgen;

#[cfg(feature = "blocks")]
pub use blocks::BlocksPlugin;
pub use commands::VanillaCommandsPlugin;
pub use death::DeathPlugin;
pub use maps::MapsPlugin;
#[cfg(feature = "mobs")]
pub use mobs::MobsPlugin;
#[cfg(feature = "pvp")]
pub use pvp::{CombatStyle, PvpPlugin};
pub use respawn::RespawnPlugin;
pub use survival::SurvivalPlugin;

use crate::storage::LevelStorage;
use crate::storage::anvil::AnvilChunkLoader;
use crate::storage::level_dat::{LevelData, SessionLock, WorldSpawn};
#[cfg(feature = "world-generation")]
use crate::worldgen::structure::template::StructureTemplates;
use log::{error, info, warn};
use sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, END_STONE, GRASS_BLOCK, NETHERRACK};
use scaffolding_core::event::{InstanceSave, PlayerPreJoin, PlayerRespawn};
use scaffolding_core::instance::SpawnPoint;
use scaffolding_core::instance::dimension::{DimensionKey, DimensionType};
#[cfg(feature = "world-generation")]
use scaffolding_core::instance::generator::ChunkGenerator;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::{GameContext, Instance, InstanceId, Plugin, Priority, SavePolicy};
use std::collections::HashMap;
#[cfg(feature = "world-generation")]
use std::sync::Arc;

/// Vanilla saves every 6000 ticks (5 minutes at 20 TPS).
pub const AUTOSAVE_INTERVAL_TICKS: u64 = 6000;

/// The vanilla dimensions (overworld, the nether, the end) as flat instances.
pub fn vanilla_instances() -> Vec<Instance> {
	VANILLA_DIMENSIONS.into_iter().map(|dimension| Instance::new(dimension, flat_vanilla_generator(&dimension))).collect()
}

/// The vanilla dimensions with the vanilla terrain of the world seed `seed`, where Scaffolding has
/// it (see `vanilla_generator`).
#[cfg(feature = "world-generation")]
pub fn vanilla_instances_with_seed(seed: i64) -> Vec<Instance> {
	seeded_instances(seed, None)
}

#[cfg(feature = "world-generation")]
fn seeded_instances(seed: i64, templates: Option<Arc<StructureTemplates>>) -> Vec<Instance> {
	VANILLA_DIMENSIONS
		.into_iter()
		.map(|dimension| {
			let mut instance = Instance::new(dimension, vanilla_generator_with_templates(&dimension, seed, templates.clone()));
			instance.flat = !has_vanilla_terrain(&dimension);
			instance
		})
		.collect()
}

const VANILLA_DIMENSIONS: [DimensionType; 3] = [DimensionType::OVERWORLD, DimensionType::THE_NETHER, DimensionType::THE_END];

/// True if `vanilla_generator` makes the vanilla terrain for this dimension type, not flat layers.
/// The overworld, the nether, and the End have it.
#[cfg(feature = "world-generation")]
pub fn has_vanilla_terrain(dimension: &DimensionType) -> bool {
	VANILLA_DIMENSIONS.iter().any(|d| d.name == dimension.name)
}

/// The generator of a vanilla dimension for the world seed `seed`: the vanilla terrain for the
/// overworld (`worldgen::overworld::OverworldGenerator`), the nether
/// (`worldgen::nether::NetherGenerator`), and the End (`worldgen::end::EndGenerator`). Another
/// dimension type gets the flat layers of `flat_vanilla_generator`.
///
/// The overworld has the vanilla biomes, terrain, aquifers, surface, and caves, the ores and the
/// snow and ice of the feature stage, and the vanilla world spawn (`ChunkGenerator::spawn_point`).
/// The nether has the vanilla biomes, terrain, surface, and caves, the structures (the
/// fortresses, the bastions, the fossils, and the ruined portals), and the features of its five
/// biomes. The End has its islands, features, and end cities. Chunk streaming runs the
/// generators on the configured worker threads.
#[cfg(feature = "world-generation")]
pub fn vanilla_generator(dimension: &DimensionType, seed: i64) -> Box<dyn ChunkGenerator> {
	vanilla_generator_with_templates(dimension, seed, None)
}

/// The vanilla generator with other structure templates than the built-in vanilla templates.
/// `None` keeps the built-in templates.
#[cfg(feature = "world-generation")]
pub fn vanilla_generator_with_templates(dimension: &DimensionType, seed: i64, templates: Option<Arc<StructureTemplates>>) -> Box<dyn ChunkGenerator> {
	match dimension.name {
		n if n == DimensionType::OVERWORLD.name => {
			let mut generator = worldgen::overworld::OverworldGenerator::new(seed, *dimension);
			if templates.is_some() {
				generator.set_structure_templates(templates);
			}
			Box::new(generator)
		}
		n if n == DimensionType::THE_NETHER.name => {
			let mut generator = worldgen::nether::NetherGenerator::new(seed, *dimension);
			if templates.is_some() {
				generator.set_structure_templates(templates);
			}
			Box::new(generator)
		}
		n if n == DimensionType::THE_END.name => {
			let mut generator = worldgen::end::EndGenerator::new(seed, *dimension);
			if templates.is_some() {
				generator.set_structure_templates(templates);
			}
			Box::new(generator)
		}
		_ => Box::new(flat_vanilla_generator(dimension)),
	}
}

/// The flat generator that `vanilla_instances` uses for a vanilla dimension type. Another
/// dimension type gets the overworld layers.
pub fn flat_vanilla_generator(dimension: &DimensionType) -> FlatGenerator {
	match dimension.name {
		n if n == DimensionType::THE_NETHER.name => FlatGenerator::new(dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(NETHERRACK, 3)], "minecraft:nether_wastes"),
		n if n == DimensionType::THE_END.name => FlatGenerator::new(dimension, &[FlatLayer::new(END_STONE, 4)], "minecraft:the_end"),
		_ => FlatGenerator::new(dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)], "minecraft:plains"),
	}
}

/// A vanilla-style server: one instance for each vanilla dimension, Anvil region files,
/// `level.dat` and player data files.
///
/// When it is enabled, the plugin puts a `VanillaLevel` in `ctx.resources`, so other plugins can
/// find the vanilla instances.
pub struct LevelPlugin {
	level: Option<VanillaLevel>,
	instances: Vec<Instance>,
}

impl LevelPlugin {
	/// Open (or make) the level folder `level_name` (vanilla: `level-name`) with the vanilla
	/// dimensions. Gives an error if another server holds the `session.lock` of the folder, or
	/// if `level.dat` does not read.
	///
	/// The dimensions get the vanilla terrain of the level's seed where Scaffolding has it (see
	/// `vanilla_instances_with_seed`). Without the `world-generation` feature, they are flat
	/// (see `vanilla_instances`).
	pub fn open(level_name: impl Into<std::path::PathBuf>) -> anyhow::Result<Self> {
		#[cfg(feature = "world-generation")]
		return Self::open_with(level_name, vanilla_instances_with_seed);
		#[cfg(not(feature = "world-generation"))]
		return Self::open_with(level_name, |_| vanilla_instances());
	}

	/// Open a world with other structure templates than the built-in vanilla templates, for
	/// example the changed templates of a data pack (`StructureTemplates::from_folder`). `open`
	/// already generates all vanilla structures.
	#[cfg(feature = "world-generation")]
	pub fn open_with_structure_templates(level_name: impl Into<std::path::PathBuf>, templates: StructureTemplates) -> anyhow::Result<Self> {
		let templates = Arc::new(templates);
		Self::open_with(level_name, |seed| seeded_instances(seed, Some(templates)))
	}

	/// Use other instances. Each instance must have a different dimension key. New players go to
	/// the overworld, or to the first instance if there is no overworld.
	///
	/// Each instance gets an `AnvilChunkLoader` for the region folder of its dimension key, and
	/// its name becomes its dimension key (the player data saves the dimension). An instance
	/// with `SavePolicy::Never` gets `SavePolicy::Autosave` every `AUTOSAVE_INTERVAL_TICKS`.
	pub fn open_with_instances(level_name: impl Into<std::path::PathBuf>, instances: Vec<Instance>) -> anyhow::Result<Self> {
		Self::open_with(level_name, |_| instances)
	}

	/// Like `open_with_instances`, but `make_instances` makes the instances from the seed of the
	/// level (a new level gets a random seed).
	pub fn open_with(level_name: impl Into<std::path::PathBuf>, make_instances: impl FnOnce(i64) -> Vec<Instance>) -> anyhow::Result<Self> {
		let storage = LevelStorage::new(level_name);
		let lock = SessionLock::acquire(storage.root())?;
		let level_data = match LevelData::read(&storage.level_dat())? {
			Some(data) => {
				info!("Loaded {}", storage.level_dat().display());
				data
			}
			None => LevelData::new(storage.root().file_name().and_then(|n| n.to_str()).unwrap_or("world")),
		};

		let instances = make_instances(level_data.seed)
			.into_iter()
			.map(|instance| {
				let key = instance.dimension_key.clone();
				let loader = AnvilChunkLoader::new(storage.region_dir(&key), instance.dimension_type);
				let mut instance = instance.with_loader(loader).with_name(key.as_str());
				if instance.save_policy() == SavePolicy::Never {
					instance.set_save_policy(SavePolicy::Autosave {
						interval: AUTOSAVE_INTERVAL_TICKS,
					});
				}
				if let Some(spawn) = level_data.spawn.as_ref().filter(|s| s.dimension == key) {
					instance.spawn = SpawnPoint {
						x: spawn.x,
						y: spawn.y,
						z: spawn.z,
						yaw: spawn.yaw,
					};
				}
				instance
			})
			.collect();

		Ok(Self {
			level: Some(VanillaLevel {
				storage,
				dimensions: HashMap::new(),
				default_instance: None,
				start_time: level_data.time,
				level_data,
				start_tick: 0,
				stopping: false,
				_lock: lock,
			}),
			instances,
		})
	}
}

/// The vanilla level: the folder, the instance of each dimension key and `level.dat`. It is in
/// `ctx.resources` while `LevelPlugin` is enabled.
#[derive(Debug)]
pub struct VanillaLevel {
	storage: LevelStorage,
	/// The instance of each dimension key. Vanilla has one level for each key.
	dimensions: HashMap<DimensionKey, InstanceId>,
	/// The instance for new players.
	default_instance: Option<InstanceId>,
	/// `level.dat` as it was read (or made) at the start.
	level_data: LevelData,
	/// The `Time` of `level.dat` and the server tick at the start.
	start_time: i64,
	start_tick: u64,
	/// True after `on_disable`: the shutdown wrote `level.dat`, so a later save does not write it.
	stopping: bool,
	_lock: SessionLock,
}

impl VanillaLevel {
	/// The vanilla level of the server, if `LevelPlugin` is enabled.
	pub fn get(ctx: &GameContext) -> Option<&VanillaLevel> {
		ctx.resources.get()
	}

	pub fn storage(&self) -> &LevelStorage {
		&self.storage
	}

	/// The instance of a dimension key, for example `minecraft:the_nether`.
	pub fn instance(&self, key: &DimensionKey) -> Option<InstanceId> {
		self.dimensions.get(key).copied()
	}

	/// The instance for new players.
	pub fn default_instance(&self) -> Option<InstanceId> {
		self.default_instance
	}

	/// The current `level.dat` data: the time and the spawn point of the default instance now.
	pub fn level_data(&self, ctx: &GameContext) -> LevelData {
		let mut data = self.level_data.clone();
		data.time = self.start_time + ctx.tick.saturating_sub(self.start_tick) as i64;
		if let Some(instance) = self.default_instance.and_then(|id| ctx.instances.get(id)) {
			data.spawn = Some(WorldSpawn {
				dimension: instance.dimension_key.clone(),
				x: instance.spawn.x,
				y: instance.spawn.y,
				z: instance.spawn.z,
				yaw: instance.spawn.yaw,
				pitch: 0.0,
			});
		}
		data
	}

	/// Put a new player in the default instance. The core already used the saved data of a
	/// player who was here before. Returns true if the player goes to the world spawn.
	fn pre_join(&self, join: &mut PlayerPreJoin) -> bool {
		if join.instance.is_some() {
			return false;
		}
		if let Some(saved) = &join.saved {
			warn!(
				"Player {} was in unknown dimension {}, so the player starts at spawn",
				join.profile.name,
				saved.instance.as_deref().unwrap_or("(none)")
			);
		}
		join.instance = self.default_instance;
		join.position = None;
		join.rotation = None;
		join.instance.is_some()
	}
}

impl Plugin for LevelPlugin {
	fn name(&self) -> &str {
		"level"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let Some(mut level) = self.level.take() else {
			error!("The level plugin can be enabled one time only");
			return;
		};
		for instance in self.instances.drain(..) {
			let key = instance.dimension_key.clone();
			if level.dimensions.contains_key(&key) {
				warn!("Two vanilla instances have the dimension key {key}, so the second one is not used");
				continue;
			}
			level.dimensions.insert(key, ctx.instances.add(instance));
		}
		level.default_instance = level.dimensions.get(&DimensionKey::overworld()).or(level.dimensions.values().next()).copied();
		level.start_tick = ctx.tick;
		let mut keys: Vec<_> = level.dimensions.keys().map(|k| k.as_str()).collect();
		keys.sort();
		info!("Vanilla dimensions: {}", keys.join(", "));
		info!("Saving to {}", level.storage.root().display());
		ctx.set_player_store(level.storage.player_data());
		ctx.resources.insert(level);

		// A low priority, so that other plugins can change the choice.
		// The player stands on the surface of the spawn column, as in vanilla, also if the Y of
		// the world spawn is in the ground.
		ctx.events.listen::<PlayerPreJoin>().priority(Priority::LOW).handle(|ctx, join| {
			if !VanillaLevel::get(ctx).is_some_and(|level| level.pre_join(join)) {
				return;
			}
			if let Some(world) = join.instance.and_then(|id| ctx.instances.get_mut(id)) {
				join.position = Some(respawn::world_spawn_position(world));
			}
		});
		// Like vanilla with no respawn point (no bed): respawn at the spawn point of the
		// default instance (the overworld), also after a death in the nether or the end.
		ctx.events.listen::<PlayerRespawn>().priority(Priority::LOW).handle(|ctx, respawn| {
			let Some(instance) = VanillaLevel::get(ctx).and_then(|l| l.default_instance) else { return };
			let Some(world) = ctx.instances.get_mut(instance) else { return };
			respawn.respawn_instance = instance;
			respawn.position = respawn::world_spawn_position(world);
			respawn.yaw = world.spawn.yaw;
		});
		// Write level.dat with each save of the default instance (autosave and `ctx.save_all`).
		ctx.events.on(|ctx: &mut GameContext, e: &mut InstanceSave| {
			let Some(level) = ctx.resources.get::<VanillaLevel>() else { return };
			if level.stopping || level.default_instance != Some(e.instance) {
				return;
			}
			let data = level.level_data(ctx);
			let path = level.storage.level_dat();
			ctx.scheduler.spawn_async_then(
				async move { tokio::task::spawn_blocking(move || data.write(&path).map_err(|e| format!("{e:#}"))).await },
				|_, result| match result {
					Ok(Ok(())) => {}
					Ok(Err(e)) => error!("Cannot save level.dat: {e}"),
					Err(e) => error!("Cannot save level.dat: {e}"),
				},
			);
		});
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		let Some(level) = ctx.resources.get::<VanillaLevel>() else { return };
		if let Err(e) = level.level_data(ctx).write(&level.storage.level_dat()) {
			error!("Cannot save level.dat: {e:#}");
		}
		if let Some(level) = ctx.resources.get_mut::<VanillaLevel>() {
			level.stopping = true;
		}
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

	/// A world spawn in the ground (for example from an old `level.dat`) puts the player on the
	/// surface of the spawn column. The nether keeps the Y of the spawn.
	#[test]
	fn players_spawn_on_the_surface() {
		let mut instances = vanilla_instances();
		let overworld = &mut instances[0];
		overworld.spawn = SpawnPoint {
			x: 3,
			y: -64,
			z: -5,
			yaw: 0.0,
		};
		let position = respawn::world_spawn_position(overworld);
		assert_eq!((position.x, position.y, position.z), (3.5, -60.0, -4.5));

		overworld.spawn.y = 100;
		assert_eq!(respawn::world_spawn_position(overworld).y, -60.0);

		let nether = &mut instances[1];
		nether.spawn.y = 10;
		assert_eq!(respawn::world_spawn_position(nether).y, 10.0);
	}

	#[test]
	fn open_sets_loaders_names_and_policy() {
		let dir = std::env::temp_dir().join(format!("scaffolding-vanilla-open-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let plugin = LevelPlugin::open(&dir).unwrap();
		assert!(LevelPlugin::open(&dir).is_err(), "the session lock is held");
		let overworld = &plugin.instances[0];
		assert_eq!(overworld.name(), Some(DimensionKey::OVERWORLD));
		assert!(overworld.can_save());
		assert_eq!(
			overworld.save_policy(),
			SavePolicy::Autosave {
				interval: AUTOSAVE_INTERVAL_TICKS
			}
		);
		drop(plugin);
		std::fs::remove_dir_all(&dir).unwrap();
	}

	/// The seeded `open` path gives the Nether the vanilla generator. A missing chunk is
	/// generated, and a saved chunk loads from the Nether region folder after the level opens
	/// again, with the blocks and block entities of its fortress. `/locate` with the loader still
	/// finds the fortress.
	#[cfg(feature = "world-generation")]
	#[test]
	fn the_nether_generates_saves_and_reopens() {
		use scaffolding_core::ChunkPos;

		let dir = std::env::temp_dir().join(format!("scaffolding-vanilla-nether-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let storage = LevelStorage::new(&dir);
		let mut level = LevelData::new("world");
		level.seed = 12345;
		std::fs::create_dir_all(&dir).unwrap();
		level.write(&storage.level_dat()).unwrap();

		// The vanilla structure dump has a fortress at chunk 6, -32 of the seed 12345.
		let pos = ChunkPos::new(6, -32);
		let nether = |plugin: LevelPlugin| plugin.instances.into_iter().find(|i| i.name() == Some(DimensionKey::THE_NETHER)).unwrap();
		let mut instance = nether(LevelPlugin::open(&dir).unwrap());
		assert!(!instance.flat);
		let generated = instance.load_chunk(pos).clone();
		assert_eq!(instance.chunk_performance().generated, 1);
		let bricks = (generated.min_y()..generated.max_y())
			.flat_map(|y| (0..16u8).flat_map(move |z| (0..16u8).map(move |x| (x, y, z))))
			.filter(|&(x, y, z)| generated.block(x, y, z).and_then(scaffolding_core::instance::block::block_name) == Some("minecraft:nether_bricks"))
			.count();
		assert!(bricks > 0, "the fortress is in the chunk");
		let loader = instance.loader().unwrap();
		loader.save(&generated).unwrap();
		loader.flush().unwrap();
		drop((loader, instance));
		assert!(storage.region_dir(&DimensionKey::new(DimensionKey::THE_NETHER)).join("r.0.-1.mca").exists());

		let mut instance = nether(LevelPlugin::open(&dir).unwrap());
		let loaded = instance.load_chunk(pos).clone();
		assert_eq!(instance.chunk_performance().loaded, 1);
		assert_eq!(instance.chunk_performance().generated, 0);
		for y in generated.min_y()..generated.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					assert_eq!(loaded.block(x, y, z), generated.block(x, y, z), "{x} {y} {z}");
				}
			}
		}
		let entities = |c: &scaffolding_core::Chunk| c.block_entities().map(|(at, e)| (at, e.kind())).collect::<Vec<_>>();
		assert_eq!(entities(&loaded), entities(&generated));
		let loader = instance.loader();
		let fortress = instance.generator().locate_structure(&["minecraft:fortress"], [100, 64, -500], loader.as_deref()).unwrap().unwrap();
		assert_eq!(ChunkPos::of_block(fortress.position[0], fortress.position[2]), pos);
		drop((loader, instance));
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
