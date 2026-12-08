//! Saving: chunks with the loader of each instance, and players with the `PlayerStore`.
//!
//! The game loop makes copies of the changed data, then a blocking thread of the tokio runtime
//! writes them (`Scheduler::spawn_async_then`). The results come back to the game loop. While a
//! save runs, the instance and the player saves keep the copies, and a load reads the copy first,
//! so that it never gets the old data from the disk.

use crate::event::{InstanceSave, InstanceSaved};
use crate::game::GameContext;
use crate::instance::{InstanceId, SaveBatch, SavePolicy, SaveResult};
use crate::player::store::{PlayerStore, SavedPlayer};
use crate::player::{Player, PlayerId};
use log::{debug, error, info, warn};
use std::collections::{HashMap, VecDeque, hash_map::Entry};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// How often `wait_for_saves` writes a log line.
const WAIT_LOG_INTERVAL: Duration = Duration::from_secs(5);

enum ChunkSave {
	Full,
	Unload,
	Pregen,
}

/// The state of the saves that run now.
pub(crate) struct Saves {
	store: Option<Arc<dyn PlayerStore>>,
	/// The number of save jobs that did not come back yet.
	in_flight: usize,
	/// A queue exists while one job for the instance is running. New copies wait in submission order.
	chunk_queues: HashMap<InstanceId, VecDeque<(SaveBatch, ChunkSave)>>,
	/// The player data that is in a save now, with the number of the save.
	pending_players: HashMap<Uuid, (u64, Arc<SavedPlayer>)>,
	next_player_save: u64,
	/// One player save job at a time, so that the saves of one player stay in order.
	player_lock: Arc<tokio::sync::Mutex<()>>,
}

impl Default for Saves {
	fn default() -> Self {
		Self {
			store: None,
			in_flight: 0,
			chunk_queues: HashMap::new(),
			pending_players: HashMap::new(),
			next_player_save: 0,
			player_lock: Arc::new(tokio::sync::Mutex::new(())),
		}
	}
}

impl GameContext {
	/// Use `store` to load and save the data of players. The server then loads the data of each
	/// player before `PlayerPreJoin`, and saves it at leave, at each autosave and at shutdown.
	pub fn set_player_store(&mut self, store: impl PlayerStore + 'static) {
		self.saves.store = Some(Arc::new(store));
	}

	pub fn has_player_store(&self) -> bool {
		self.saves.store.is_some()
	}

	/// The number of save jobs (chunks or players) that are not complete.
	pub fn saves_in_progress(&self) -> usize {
		self.saves.in_flight
	}

	/// Save all changed chunks of an instance. This fires `InstanceSave` now, and `InstanceSaved`
	/// when the chunks are on disk. Returns false (and fires nothing) if the instance does not
	/// exist or cannot save (no loader, or `SavePolicy::Never`).
	pub fn save_instance(&mut self, id: InstanceId) -> bool {
		if !self.instances.get(id).is_some_and(|i| i.can_save()) {
			return false;
		}
		self.fire(&mut InstanceSave {
			instance: id,
		});
		self.restore_chunk_entities();
		self.spawn_generated_entities();
		if let Some(instance) = self.instances.get(id).filter(|instance| instance.can_save_entities()) {
			let positions: Vec<_> = instance.loaded_chunks().map(|chunk| chunk.pos()).collect();
			self.snapshot_entities_at(id, &positions);
		}
		let Some(batch) = self.instances.get_mut(id).and_then(|i| i.take_save_batch()) else {
			self.fire(&mut InstanceSaved {
				instance: id,
				chunks: 0,
				failed: 0,
			});
			return true;
		};
		self.spawn_chunk_save(id, batch, ChunkSave::Full);
		true
	}

	pub(super) fn snapshot_entities_at(&mut self, id: InstanceId, positions: &[crate::instance::chunk::ChunkPos]) {
		let mut entities = self.entities_by_chunk();
		for &pos in positions {
			self.snapshot_chunk_entities(id, pos, &entities.remove(&(id, pos)).unwrap_or_default());
		}
	}

	/// Save the data of all online players.
	pub fn save_players(&mut self) {
		let ids: Vec<PlayerId> = self.players.iter().map(|(id, _)| id).collect();
		for id in ids {
			self.save_player(id);
		}
	}

	/// Save the data of one online player. Returns false if the player is not online or the
	/// server has no player store.
	pub fn save_player(&mut self, id: PlayerId) -> bool {
		let Some(player) = self.players.get(id) else { return false };
		let data = SavedPlayer::of(player, &self.instances, &self.saved_attachments);
		let (uuid, name) = (player.uuid, player.name.clone());
		self.spawn_player_save(uuid, name, data)
	}

	/// Save the players, then each instance that can save.
	pub fn save_all(&mut self) {
		self.save_players();
		let ids: Vec<InstanceId> = self.instances.iter().map(|(id, _)| id).collect();
		for id in ids {
			self.save_instance(id);
		}
	}

	/// The saved data of a player: the copy in a save, or the data from the store.
	pub(crate) fn load_saved_player(&self, uuid: Uuid, name: &str) -> Option<SavedPlayer> {
		if let Some((_, pending)) = self.saves.pending_players.get(&uuid) {
			return Some((**pending).clone());
		}
		match self.saves.store.as_ref()?.load(uuid) {
			Ok(saved) => saved,
			Err(e) => {
				warn!("Cannot read the player data of {name} ({uuid}), so the player starts as a new player: {e:#}");
				None
			}
		}
	}

	/// Save a player that left (it is not in `ctx.players` now).
	pub(crate) fn save_left_player(&mut self, player: &Player) {
		let data = SavedPlayer::of(player, &self.instances, &self.saved_attachments);
		self.spawn_player_save(player.uuid, player.name.clone(), data);
	}

	/// The end-of-tick save work: the autosave of players and instances.
	pub(crate) fn autosave(&mut self) {
		let tick = self.tick;
		let start = Instant::now();
		let mut saved = false;
		if let Some(interval) = self.saves.store.as_ref().map(|s| s.autosave_interval())
			&& interval > 0
			&& tick.is_multiple_of(interval)
		{
			debug!("Autosave of players");
			self.save_players();
			saved = true;
		}
		let due: Vec<InstanceId> = self
			.instances
			.iter()
			.filter(|(_, i)| matches!(i.save_policy(), SavePolicy::Autosave { interval } if interval > 0 && tick.is_multiple_of(interval)))
			.map(|(id, _)| id)
			.collect();
		for id in due {
			saved |= self.save_instance(id);
		}
		if saved {
			debug!("The autosave took {:.2} ms of the tick", start.elapsed().as_secs_f64() * 1000.0);
		}
	}

	/// Save the chunks that the unload pass removed.
	pub(crate) fn save_unloaded(&mut self, id: InstanceId, batch: SaveBatch) {
		debug!("Saving {} unloaded chunks", batch.chunks.len());
		self.spawn_chunk_save(id, batch, ChunkSave::Unload);
	}

	pub(super) fn save_pregen(&mut self, id: InstanceId, batch: SaveBatch) {
		self.spawn_chunk_save(id, batch, ChunkSave::Pregen);
	}

	fn spawn_chunk_save(&mut self, id: InstanceId, batch: SaveBatch, kind: ChunkSave) {
		self.saves.in_flight += 1;
		match self.saves.chunk_queues.entry(id) {
			Entry::Occupied(mut entry) => entry.get_mut().push_back((batch, kind)),
			Entry::Vacant(entry) => {
				entry.insert(VecDeque::new());
				self.run_chunk_save(id, batch, kind);
			}
		}
	}

	fn run_chunk_save(&mut self, id: InstanceId, batch: SaveBatch, kind: ChunkSave) {
		let SaveBatch {
			loader,
			chunks,
		} = batch;
		let count = chunks.len();
		let backup = chunks.clone();
		self.scheduler.spawn_async_then(
			async move {
				let job = tokio::task::spawn_blocking(move || {
					let mut results: Vec<SaveResult> = chunks
						.into_iter()
						.map(|(number, chunk)| {
							let result = loader.save(&chunk).map_err(|e| format!("{e:#}"));
							(number, chunk, result)
						})
						.collect();
					if let Err(e) = loader.flush() {
						error!("Cannot flush the chunk loader: {e:#}");
						for (_, _, result) in &mut results {
							if result.is_ok() {
								*result = Err(format!("cannot flush the chunk loader: {e:#}"));
							}
						}
					}
					results
				});
				match job.await {
					Ok(results) => results,
					Err(e) => backup.into_iter().map(|(number, chunk)| (number, chunk, Err(format!("the save thread failed: {e}")))).collect(),
				}
			},
			move |ctx, results| {
				ctx.saves.in_flight -= 1;
				let failed = if let Some(instance) = ctx.instances.get_mut(id) {
					instance.finish_save(results)
				} else {
					results.iter().filter(|(_, _, r)| r.is_err()).count()
				};
				if let Some((batch, kind)) = ctx.saves.chunk_queues.get_mut(&id).and_then(VecDeque::pop_front) {
					ctx.run_chunk_save(id, batch, kind);
				} else {
					ctx.saves.chunk_queues.remove(&id);
				}
				match kind {
					ChunkSave::Full => ctx.fire(&mut InstanceSaved {
						instance: id,
						chunks: count,
						failed,
					}),
					ChunkSave::Pregen => ctx.finish_pregen_batch(id, failed),
					ChunkSave::Unload => {}
				}
			},
		);
	}

	fn spawn_player_save(&mut self, uuid: Uuid, name: String, data: SavedPlayer) -> bool {
		let Some(store) = self.saves.store.clone() else { return false };
		self.saves.next_player_save += 1;
		let number = self.saves.next_player_save;
		let data = Arc::new(data);
		self.saves.pending_players.insert(uuid, (number, data.clone()));
		let lock = self.saves.player_lock.clone();
		self.saves.in_flight += 1;
		self.scheduler.spawn_async_then(
			async move {
				let _guard = lock.lock_owned().await;
				let save_name = name.clone();
				let result = tokio::task::spawn_blocking(move || store.save(uuid, &save_name, &data).map_err(|e| format!("{e:#}"))).await;
				(name, result.unwrap_or_else(|e| Err(format!("the save thread failed: {e}"))))
			},
			move |ctx, (name, result)| {
				ctx.saves.in_flight -= 1;
				if ctx.saves.pending_players.get(&uuid).is_some_and(|(n, _)| *n == number) {
					ctx.saves.pending_players.remove(&uuid);
				}
				if let Err(e) = result {
					error!("Cannot save the player data of {name} ({uuid}): {e}");
				}
			},
		);
		true
	}

	/// Wait until all save jobs are complete. The shutdown uses this.
	pub(crate) async fn wait_for_saves(&mut self) {
		let mut last_log = Instant::now();
		if self.saves.in_flight > 0 {
			info!("Waiting for {} saves", self.saves.in_flight);
		}
		while self.saves.in_flight > 0 {
			tokio::time::sleep(Duration::from_millis(2)).await;
			self.run_async_completions();
			if last_log.elapsed() >= WAIT_LOG_INTERVAL {
				info!("Still waiting for {} saves", self.saves.in_flight);
				last_log = Instant::now();
			}
		}
		let unsaved: usize = self.instances.iter().filter(|(_, i)| i.can_save()).map(|(_, i)| i.unsaved_chunk_count()).sum();
		if unsaved > 0 {
			error!("{unsaved} changed chunks could not be saved");
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;
	use crate::event::PlayerPreJoin;
	use crate::game::Game;
	use crate::instance::Instance;
	use crate::instance::block::BlockPos;
	use crate::instance::chunk::ChunkPos;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::instance::loader::MemoryChunkLoader;
	use crate::network::connection::SharedState;
	use crate::network::login::GameProfile;
	use crate::network::{ConnectionHandle, ConnectionId, Inbound};
	use crate::player::Vec3;
	use crate::player::gamemode::GameMode;
	use crate::player::store::SavedAttachment;
	use crate::plugin::PluginManager;
	use sandstone::protocol::game::world::block_states::STONE;
	use sandstone::protocol_types::datatypes::nbt::NbtTag;
	use std::sync::Mutex;
	use tokio::sync::mpsc;

	fn instance(loader: &Arc<MemoryChunkLoader>, policy: SavePolicy) -> Instance {
		let dimension = DimensionType::OVERWORLD;
		Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(STONE, 4)], "minecraft:plains"))
			.with_shared_loader(loader.clone())
			.with_save_policy(policy)
	}

	#[derive(Default)]
	struct Log(Vec<String>);

	#[tokio::test]
	async fn full_save_writes_changed_chunks_and_fires_events() {
		let mut ctx = GameContext::new(ServerConfig::default());
		let loader = Arc::new(MemoryChunkLoader::new());
		let id = ctx.instances.add(instance(&loader, SavePolicy::OnUnload));
		ctx.instances.get_mut(id).unwrap().set_block(BlockPos::new(1, -60, 1), STONE);
		ctx.instances.get_mut(id).unwrap().set_block(BlockPos::new(40, -60, 1), STONE);
		ctx.events.on(|ctx: &mut GameContext, e: &mut InstanceSave| {
			// A listener can still change blocks, and the change is in this save.
			ctx.instances.get_mut(e.instance).unwrap().set_block(BlockPos::new(-20, -60, 1), STONE);
			ctx.resources.get_or_insert_with(Log::default).0.push("before".into());
		});
		ctx.events.on(|ctx: &mut GameContext, e: &mut InstanceSaved| {
			ctx.resources.get_or_insert_with(Log::default).0.push(format!("after {} {}", e.chunks, e.failed));
		});

		assert!(ctx.save_instance(id));
		assert_eq!(ctx.saves_in_progress(), 1);
		ctx.wait_for_saves().await;
		assert_eq!(loader.len(), 3);
		assert_eq!(loader.block(ChunkPos::new(-2, 0), 12, -60, 1), Some(STONE));
		assert_eq!(ctx.resources.get::<Log>().unwrap().0, ["before", "after 3 0"]);
		assert_eq!(ctx.instances.get(id).unwrap().unsaved_chunk_count(), 0);

		// No changes: nothing is written, and the events still fire.
		assert!(ctx.save_instance(id));
		ctx.wait_for_saves().await;
		assert_eq!(loader.save_count(), 3);
	}

	#[tokio::test]
	async fn unload_saves_and_never_writes_nothing() {
		let mut ctx = GameContext::new(ServerConfig::default());
		let saved = Arc::new(MemoryChunkLoader::new());
		let never = Arc::new(MemoryChunkLoader::new());
		let a = ctx.instances.add(instance(&saved, SavePolicy::OnUnload));
		let b = ctx.instances.add(instance(&never, SavePolicy::Never));
		for id in [a, b] {
			ctx.instances.get_mut(id).unwrap().set_block(BlockPos::new(1, -60, 1), STONE);
		}
		ctx.unload_unused_chunks();
		assert!(!ctx.instances.get(a).unwrap().is_chunk_loaded(ChunkPos::new(0, 0)));
		assert!(ctx.instances.get(b).unwrap().is_chunk_loaded(ChunkPos::new(0, 0)), "a Never instance keeps its changes in memory");
		assert!(!ctx.save_instance(b));
		ctx.save_all();
		ctx.wait_for_saves().await;
		assert_eq!(saved.block(ChunkPos::new(0, 0), 1, -60, 1), Some(STONE));
		assert_eq!(never.save_count(), 0);
	}

	#[tokio::test]
	async fn entities_leave_tracking_and_restore_from_pending_and_completed_saves() {
		use crate::entity::meta::EntityFlag;
		use crate::entity::{Entity, EntityType, EquipmentSlot};
		use crate::item::ItemStack;
		use sandstone::protocol::game::player::inventory::components::StructuredComponent;
		use sandstone::protocol_types::datatypes::var_types::VarInt;

		let mut ctx = GameContext::new(ServerConfig::default());
		let loader = Arc::new(MemoryChunkLoader::new());
		let id = ctx.instances.add(instance(&loader, SavePolicy::OnUnload));
		let pos = ChunkPos::new(-2, 3);
		ctx.instances.get_mut(id).unwrap().load_chunk(pos);
		let location = Vec3::new(-20.5, -60.0, 50.5);
		let ty = EntityType::from_name("armor_stand").unwrap();
		let old_id = ctx.spawn_entity(id, Entity::new(ty, location)).unwrap();
		let entity = ctx.entities.get_mut(old_id).unwrap();
		entity.metadata_mut().set_flag(EntityFlag::GLOWING, true);
		entity.set_velocity(Vec3::new(0.125, 0.0, 0.0));
		let mut helmet = ItemStack::of("iron_helmet").unwrap();
		helmet.set_component(StructuredComponent::RepairCost(VarInt(7)));
		entity.set_equipment(EquipmentSlot::Head, Some(helmet.clone()));
		let uuid = entity.uuid();
		let network_id = entity.network_id();
		let rider = ctx.spawn_entity(id, Entity::new(ty, location)).unwrap();
		let rider_uuid = ctx.entities.get(rider).unwrap().uuid();
		assert!(ctx.mount(old_id, rider));

		ctx.unload_unused_chunks();
		assert!(ctx.entities.is_empty());
		assert!(ctx.entities.by_network_id(network_id).is_none());
		let world = ctx.instances.get_mut(id).unwrap();
		assert!(world.entity_grid().in_chunk(pos).is_empty());
		assert!(!world.is_chunk_loaded(pos));
		assert!(world.has_pending_save(pos));

		world.load_chunk(pos);
		ctx.restore_chunk_entities();
		ctx.restore_chunk_entities();
		assert_eq!(ctx.entities.len(), 2);
		let (restored_id, restored) = ctx.entities.iter().find(|(_, e)| e.uuid() == uuid).unwrap();
		assert_ne!(restored_id, old_id);
		assert_eq!(restored.position(), location);
		assert_eq!(restored.velocity(), Vec3::new(0.125, 0.0, 0.0));
		assert!(restored.metadata().has_flag(EntityFlag::GLOWING));
		assert_eq!(restored.equipment().get(EquipmentSlot::Head), Some(&helmet));
		let restored_rider = ctx.entities.iter().find(|(_, e)| e.uuid() == rider_uuid).unwrap().1;
		assert_eq!(restored_rider.vehicle(), Some(restored_id.into()));
		ctx.wait_for_saves().await;

		let mut restarted = GameContext::new(ServerConfig::default());
		let id = restarted.instances.add(instance(&loader, SavePolicy::OnUnload));
		restarted.instances.get_mut(id).unwrap().load_chunk(pos);
		restarted.restore_chunk_entities();
		assert_eq!(restarted.entities.len(), 2);
		let ids = restarted.entities.ids();
		restarted.entities.get_mut(ids[0]).unwrap().set_velocity(Vec3::new(0.25, 0.0, 0.0));
		assert!(restarted.save_instance(id));
		for entity in ids {
			restarted.remove_entity(entity);
		}
		restarted.unload_unused_chunks();
		assert_eq!(restarted.saves_in_progress(), 2);
		restarted.wait_for_saves().await;
		restarted.instances.get_mut(id).unwrap().load_chunk(pos);
		restarted.restore_chunk_entities();
		assert!(restarted.entities.is_empty(), "a later save clears removed entities");
	}

	#[tokio::test]
	async fn a_failed_unload_save_retains_entities_for_reload_and_retry() {
		use crate::entity::{Entity, EntityType};
		use crate::instance::chunk::Chunk;
		use crate::instance::loader::ChunkLoader;
		use std::sync::atomic::{AtomicBool, Ordering};

		#[derive(Default)]
		struct RetryLoader {
			fail: AtomicBool,
			memory: MemoryChunkLoader,
		}
		impl ChunkLoader for RetryLoader {
			fn stores_entities(&self) -> bool {
				true
			}

			fn load(&self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>> {
				self.memory.load(pos, dimension)
			}

			fn save(&self, chunk: &Chunk) -> anyhow::Result<()> {
				anyhow::ensure!(!self.fail.load(Ordering::Relaxed), "test write failure");
				self.memory.save(chunk)
			}
		}

		let mut ctx = GameContext::new(ServerConfig::default());
		let loader = Arc::new(RetryLoader::default());
		loader.fail.store(true, Ordering::Relaxed);
		let world = Instance::new(DimensionType::OVERWORLD, crate::instance::generator::VoidGenerator);
		let id = ctx.instances.add(world.with_shared_loader(loader.clone()).with_save_policy(SavePolicy::OnUnload));
		let pos = ChunkPos::new(0, 0);
		ctx.instances.get_mut(id).unwrap().load_chunk(pos);
		let entity = Entity::new(EntityType::from_name("chest_minecart").unwrap(), Vec3::new(0.5, 64.0, 0.5));
		let uuid = entity.uuid();
		ctx.spawn_entity(id, entity).unwrap();
		ctx.unload_unused_chunks();
		assert!(ctx.entities.is_empty());
		ctx.wait_for_saves().await;
		assert!(loader.memory.is_empty());
		ctx.restore_chunk_entities();
		assert_eq!(ctx.entities.iter().next().unwrap().1.uuid(), uuid);

		loader.fail.store(false, Ordering::Relaxed);
		ctx.unload_unused_chunks();
		ctx.wait_for_saves().await;
		ctx.instances.get_mut(id).unwrap().load_chunk(pos);
		ctx.restore_chunk_entities();
		assert_eq!(ctx.entities.len(), 1);
		assert_eq!(ctx.entities.iter().next().unwrap().1.uuid(), uuid);
	}

	#[test]
	fn entities_in_a_nonsaving_world_keep_their_runtime_state() {
		use crate::entity::{Entity, EntityBehavior, EntityId, EntityType};

		struct Behavior;
		impl EntityBehavior for Behavior {
			fn tick(&mut self, ctx: &mut GameContext, id: EntityId) {
				if let Some(count) = ctx.entities.get_mut(id).and_then(|entity| entity.get_mut::<u32>()) {
					*count += 1;
				}
			}
		}

		let mut ctx = GameContext::new(ServerConfig::default());
		let loader = Arc::new(MemoryChunkLoader::new());
		let id = ctx.instances.add(instance(&loader, SavePolicy::Never));
		let pos = ChunkPos::new(0, 0);
		ctx.instances.get_mut(id).unwrap().load_chunk(pos);
		let ty = EntityType::from_name("armor_stand").unwrap();
		let mut entity = Entity::new(ty, Vec3::new(0.5, -60.0, 0.5)).with_behavior(Behavior);
		entity.attach(7u32);
		let uuid = entity.uuid();
		ctx.spawn_entity(id, entity).unwrap();
		ctx.unload_unused_chunks();
		ctx.tick_entities();
		assert!(ctx.entities.is_empty());
		assert!(loader.is_empty());
		ctx.instances.get_mut(id).unwrap().load_chunk(pos);
		ctx.restore_chunk_entities();
		ctx.tick_entities();
		let entity = ctx.entities.iter().next().unwrap().1;
		assert_eq!(entity.uuid(), uuid);
		assert_eq!(entity.get::<u32>(), Some(&8));
	}

	#[tokio::test]
	async fn autosave_runs_at_the_interval_and_is_fast() {
		let mut ctx = GameContext::new(ServerConfig::default());
		let loader = Arc::new(MemoryChunkLoader::new());
		let id = ctx.instances.add(instance(
			&loader,
			SavePolicy::Autosave {
				interval: 100,
			},
		));
		for x in 0..32 {
			for z in 0..32 {
				ctx.instances.get_mut(id).unwrap().set_block(BlockPos::new(x * 16, -60, z * 16), STONE);
			}
		}
		ctx.tick = 99;
		ctx.autosave();
		assert_eq!(ctx.saves_in_progress(), 0);
		ctx.tick = 100;
		let start = Instant::now();
		ctx.autosave();
		let elapsed = start.elapsed();
		assert!(elapsed < Duration::from_millis(50), "the autosave took {elapsed:?} on the game thread");
		ctx.wait_for_saves().await;
		assert_eq!(loader.len(), 1024);
	}

	#[derive(Default)]
	struct MemoryPlayers {
		data: Mutex<HashMap<Uuid, SavedPlayer>>,
	}

	impl PlayerStore for Arc<MemoryPlayers> {
		fn load(&self, uuid: Uuid) -> anyhow::Result<Option<SavedPlayer>> {
			Ok(self.data.lock().unwrap().get(&uuid).cloned())
		}

		fn save(&self, uuid: Uuid, _name: &str, data: &SavedPlayer) -> anyhow::Result<()> {
			self.data.lock().unwrap().insert(uuid, data.clone());
			Ok(())
		}
	}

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

	fn join(game: &mut Game, connection: u64) -> mpsc::UnboundedReceiver<crate::network::Outbound> {
		let (tx, rx) = mpsc::unbounded_channel();
		game.handle_inbound(Inbound::Joined {
			handle: ConnectionHandle::new(ConnectionId(connection), tx),
			profile: GameProfile {
				name: "Tester".into(),
				uuid: Uuid::from_u128(9),
				properties: vec![],
			},
		});
		rx
	}

	#[tokio::test]
	async fn player_data_saves_at_leave_and_loads_at_join() {
		let config = ServerConfig::default();
		let mut game = Game::new(config.clone(), Arc::new(SharedState::new(config)), PluginManager::new());
		let store = Arc::new(MemoryPlayers::default());
		let ctx = &mut game.ctx;
		ctx.set_player_store(store.clone());
		ctx.saved_attachments.register::<Coins>();
		let lobby = ctx.instances.add(instance(&Arc::new(MemoryChunkLoader::new()), SavePolicy::Never));
		let arena = ctx.instances.add(instance(&Arc::new(MemoryChunkLoader::new()), SavePolicy::Never).with_name("arena"));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			if e.instance.is_none() {
				e.instance = Some(lobby);
			}
		});

		let _rx = join(&mut game, 0);
		let player = game.ctx.players.by_connection(ConnectionId(0)).unwrap();
		assert_eq!(game.ctx.players.get(player).unwrap().instance(), lobby, "a new player");
		game.ctx.transfer(player, arena, Vec3::new(5.5, -60.0, 7.5));
		game.ctx.apply_commands();
		let p = game.ctx.players.get_mut(player).unwrap();
		p.game_mode = GameMode::Adventure;
		p.attach(Coins(12));

		game.handle_inbound(Inbound::Left {
			id: ConnectionId(0),
		});
		// The player joins again before the save is complete: the data comes from the pending copy.
		let _rx = join(&mut game, 1);
		let player = game.ctx.players.by_connection(ConnectionId(1)).unwrap();
		let p = game.ctx.players.get(player).unwrap();
		assert_eq!((p.instance(), p.position, p.game_mode), (arena, Vec3::new(5.5, -60.0, 7.5), GameMode::Adventure));
		assert_eq!(p.get::<Coins>(), Some(&Coins(12)));

		game.ctx.wait_for_saves().await;
		let saved = store.data.lock().unwrap().get(&Uuid::from_u128(9)).cloned().unwrap();
		assert_eq!(saved.instance.as_deref(), Some("arena"));
		assert_eq!(saved.game_mode, GameMode::Adventure);
	}
}
