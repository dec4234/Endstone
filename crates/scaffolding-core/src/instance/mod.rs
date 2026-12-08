//! Instances. An instance is one world that players can be in: it has a dimension type, its
//! loaded chunks, a chunk loader and a chunk generator, a spawn point and plugin data. A server
//! can have many instances, and many instances can use the same dimension type (for example, 50
//! copies of one arena).
//!
//! An instance saves its changed chunks with its loader only if its `SavePolicy` says so. The
//! default is `SavePolicy::Never`, because most minigame instances must not save.
//!
//! The core has no default instance. A plugin adds instances (`ctx.instances.add`) and selects
//! the instance of each new player in a `PlayerPreJoin` listener.

pub mod block;
pub mod chunk;
pub mod dimension;
pub mod generator;
pub mod light;
pub mod loader;
pub mod map;
pub mod placement;
pub mod schematic;
pub(crate) mod stream;
pub mod template;
pub mod time;
pub mod view;
pub mod weather;

use crate::attachment::{Attachments, impl_attachments};
use crate::entity::SpatialGrid;
use crate::entity::storage::DormantEntity;
use crate::instance::block::{BlockPos, is_valid_state};
use crate::instance::chunk::{Chunk, ChunkPos, GeneratedEntity};
use crate::instance::dimension::{DimensionKey, DimensionType};
use crate::instance::generator::{ChunkGenerator, VoidGenerator};
use crate::instance::light::{Engine, LightStore, Lighting};
use crate::instance::loader::ChunkLoader;
use crate::instance::stream::ChunkFrames;
use crate::instance::template::InstanceTemplate;
use crate::player::Vec3;
use log::error;
use sandstone::protocol::packets::{BlockEntityDataPacket, BlockUpdatePacket, Packet, SectionBlocksUpdatePacket, UpdateLightPacket};
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::game_types::{ChunkSectionPosition, SectionBlockEntry};
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

pub use view::{ChunkView, chunk_coord};

new_key_type! {
	/// The ID of an instance. It is a generational key: after the instance is removed, the ID
	/// gives `None`, and a new instance never gets the same ID.
	pub struct InstanceId;
}

/// When an instance gives its changed chunks to its loader.
///
/// An instance with no loader never saves. An instance that does not save keeps its changed
/// chunks in memory (they do not unload), so the changes stay while the server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SavePolicy {
	/// Never save. No files are written. This is the default.
	#[default]
	Never,
	/// Save a changed chunk when it unloads, and save all changed chunks at `ctx.save_all()`
	/// (also at shutdown) and `ctx.save_instance()`.
	OnUnload,
	/// The same as `OnUnload`, and also save all changed chunks every `interval` ticks.
	Autosave { interval: u64 },
}

/// A chunk copy that waits for its save, and the number of the save. A later save of the same
/// chunk has a higher number.
type PendingSave = (u64, Arc<Chunk>);

/// Cumulative counts and generation time for chunks brought into an instance.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChunkPerformance {
	/// Chunks made by the generator.
	pub generated: u64,
	/// Chunks read from the loader, template, or a pending save copy.
	pub loaded: u64,
	/// Total time spent calling the generator for these chunks, including work on worker threads.
	pub generation_time: Duration,
}

pub(crate) struct PreparedChunk {
	chunk: Chunk,
	generation_time: Option<Duration>,
}

/// The chunks to save in one job, and what the job needs to run off the game thread.
pub(crate) struct SaveBatch {
	pub loader: Arc<dyn ChunkLoader>,
	pub chunks: Vec<PendingSave>,
}

/// The result of the save of one chunk.
pub(crate) type SaveResult = (u64, Arc<Chunk>, Result<(), String>);

pub(crate) struct ChunkEntityLoad {
	pub pos: ChunkPos,
	pub dormant: Vec<DormantEntity>,
	pub saved: Vec<NbtCompound>,
}

/// A block position and a look direction. Players without a selected position appear here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPoint {
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub yaw: f32,
}

impl SpawnPoint {
	/// The position of the feet of a player at this spawn point: the center of the block.
	pub fn position(&self) -> Vec3 {
		Vec3 {
			x: self.x as f64 + 0.5,
			y: self.y as f64,
			z: self.z as f64 + 0.5,
		}
	}
}

pub struct Instance {
	/// A name that stays the same after a restart (an `InstanceId` does not). A `PlayerStore`
	/// saves it, so that a player can go back to the same instance.
	name: Option<String>,
	/// The dimension name that the client gets (Login and Respawn). It is not an ID: many
	/// instances can have the same key.
	pub dimension_key: DimensionKey,
	pub dimension_type: DimensionType,
	pub spawn: SpawnPoint,
	/// The client shows a flat world horizon (no fog below Y 0) if this is true.
	pub flat: bool,
	/// Instant respawn (the vanilla game rule `immediate_respawn`): a player who dies here gets
	/// no death screen and respawns at once. The players in the instance get a change at the end
	/// of the tick. The default is false.
	pub immediate_respawn: bool,
	/// The lifetime of the item entities here that have no lifetime of their own (see
	/// `entity::DroppedItem::with_lifetime`). The default is `ItemLifetime::VANILLA` (6000
	/// ticks).
	pub item_lifetime: crate::entity::ItemLifetime,
	/// Item entities near each other merge into one stack, as vanilla does (see
	/// `entity::item`). The default is true.
	pub merge_items: bool,
	/// The rain and the thunder. See `weather`.
	weather: weather::Weather,
	/// The world age and the clock of the sky. See `time`.
	time: time::WorldTime,
	generator: Arc<dyn ChunkGenerator>,
	loader: Option<Arc<dyn ChunkLoader>>,
	/// The map that this instance was made from. Its chunks come after the loader and before the
	/// generator, and `reset` goes back to it.
	template: Option<Arc<InstanceTemplate>>,
	save_policy: SavePolicy,
	/// Also save the generated chunks that did not change. See `with_save_generated`.
	save_generated: bool,
	chunks: HashMap<ChunkPos, Chunk>,
	chunk_performance: ChunkPerformance,
	/// The chunks that are in a save now. `load_chunk` reads from here first, so that a chunk
	/// does not load again from the old saved data.
	pending_saves: HashMap<ChunkPos, PendingSave>,
	next_save: u64,
	lighting: Lighting,
	/// The light of the lit chunks (`Lighting::Calculated` only). A chunk becomes lit just before
	/// its first send.
	light: LightStore,
	/// The players and entities in this instance, by chunk. See `entity_grid()`.
	pub(crate) entity_grid: SpatialGrid,
	/// The counter of the chunk stamps (see `block_stamp`).
	block_stamp: u64,
	/// The pathfinding budget: the largest number of path nodes that searches on the game
	/// thread can visit in one tick, for all entities in this instance together.
	path_budget: usize,
	/// The encoded chunk packets, and the chunk reads and encodes that are in progress.
	pub(crate) frames: ChunkFrames,
	attachments: Attachments,
	/// The entities of the generated chunks that the game loop did not spawn yet.
	pending_generated: Vec<(ChunkPos, Vec<GeneratedEntity>)>,
	/// The chunks whose generated entities this instance spawned. A chunk that the instance
	/// generates again (it was not saved) does not spawn its entities a second time.
	generated_spawned: HashSet<ChunkPos>,
	/// Entities whose state must stay in memory while their chunks are unloaded.
	dormant_entities: HashMap<ChunkPos, Vec<DormantEntity>>,
	pending_entity_loads: HashSet<ChunkPos>,
	/// A chunk saved before saving was disabled may have an older entity list on disk.
	entity_load_overrides: HashSet<ChunkPos>,
}

impl_attachments!(Instance);

impl Instance {
	/// Make an instance. The dimension key is the name of the dimension type, and the spawn point
	/// comes from the generator (`ChunkGenerator::spawn_point`: by default on the surface at 0, 0).
	pub fn new(dimension_type: DimensionType, generator: impl ChunkGenerator + 'static) -> Self {
		let spawn = generator.spawn_point();
		Self {
			name: None,
			dimension_key: DimensionKey::new(dimension_type.name),
			dimension_type,
			spawn,
			flat: true,
			immediate_respawn: false,
			item_lifetime: crate::entity::ItemLifetime::VANILLA,
			merge_items: true,
			weather: weather::Weather::default(),
			time: time::WorldTime::default(),
			generator: Arc::new(generator),
			loader: None,
			template: None,
			save_policy: SavePolicy::Never,
			save_generated: false,
			chunks: HashMap::new(),
			chunk_performance: ChunkPerformance::default(),
			pending_saves: HashMap::new(),
			next_save: 0,
			lighting: Lighting::default(),
			light: LightStore::default(),
			entity_grid: SpatialGrid::default(),
			block_stamp: 0,
			path_budget: crate::entity::path::DEFAULT_PATH_BUDGET,
			frames: ChunkFrames::default(),
			attachments: Attachments::new(),
			pending_generated: Vec::new(),
			generated_spawned: HashSet::new(),
			dormant_entities: HashMap::new(),
			pending_entity_loads: HashSet::new(),
			entity_load_overrides: HashSet::new(),
		}
	}

	/// An instance made from a template: it has the dimension type, the chunks and the spawn
	/// point of the template, and air outside the chunks of the template. The instance shares the
	/// block data of the template until its blocks change, so this is fast. See `reset`.
	pub fn from_template(template: Arc<InstanceTemplate>) -> Self {
		let spawn = template.spawn.unwrap_or_else(|| SpawnPoint {
			x: 0,
			y: template.surface_y(0, 0).unwrap_or(template.dimension_type().min_y.max(0)),
			z: 0,
			yaw: 0.0,
		});
		Self::new(*template.dimension_type(), VoidGenerator).with_spawn(spawn).with_template(template)
	}

	/// Use the chunks of a template. They come after the loader and before the generator, so the
	/// generator makes the chunks outside the template. This does not change the spawn point.
	///
	/// Panics if the template has another height than the dimension type of the instance.
	pub fn with_template(mut self, template: Arc<InstanceTemplate>) -> Self {
		let t = template.dimension_type();
		assert!(
			t.min_y == self.dimension_type.min_y && t.height == self.dimension_type.height,
			"the template ({}) has another height than the instance ({})",
			t.name,
			self.dimension_type.name
		);
		self.template = Some(template);
		self
	}

	/// Set instant respawn (see `immediate_respawn`).
	pub fn with_immediate_respawn(mut self, immediate_respawn: bool) -> Self {
		self.immediate_respawn = immediate_respawn;
		self
	}

	/// The rain and the thunder.
	pub fn weather(&self) -> &weather::Weather {
		&self.weather
	}

	/// Change the rain and the thunder. The players in the instance see the change.
	pub fn weather_mut(&mut self) -> &mut weather::Weather {
		&mut self.weather
	}

	/// Start with rain (and thunder), at full level.
	pub fn with_weather(mut self, raining: bool, thundering: bool) -> Self {
		self.weather.set_now(raining, thundering);
		self
	}

	/// The world age and the clock of the sky.
	pub fn time(&self) -> &time::WorldTime {
		&self.time
	}

	/// The vanilla "sky darken" value of the time and the weather, 0 (noon) to 11 (midnight).
	/// See `time::WorldTime::sky_darken`.
	pub fn sky_darken(&self) -> u8 {
		self.time.sky_darken(&self.weather)
	}

	/// Change the clock of the sky. The players in the instance see the change.
	pub fn time_mut(&mut self) -> &mut time::WorldTime {
		&mut self.time
	}

	/// Start at a time of day (see `time::NOON` and the other constants).
	pub fn with_time_of_day(mut self, time_of_day: i64) -> Self {
		self.time.set_time_of_day(time_of_day);
		self
	}

	/// Set the default lifetime of items on the ground (see `item_lifetime`). For example
	/// `ItemLifetime::Ticks(200)`, `ItemLifetime::IMMEDIATE`, `ItemLifetime::Never`, or
	/// `ItemLifetime::from_ticks(-1)` for a value from a config file.
	pub fn with_item_lifetime(mut self, lifetime: impl Into<crate::entity::ItemLifetime>) -> Self {
		self.item_lifetime = lifetime.into();
		self
	}

	/// Turn the merge of item entities on or off (see `merge_items`).
	pub fn with_merge_items(mut self, merge: bool) -> Self {
		self.merge_items = merge;
		self
	}

	/// Set how the instance gets the light of its blocks. The default is
	/// `Lighting::Calculated`. Set this before players join: the clients get the new light only
	/// with the chunks that they get after the change.
	pub fn with_lighting(mut self, lighting: Lighting) -> Self {
		self.set_lighting(lighting);
		self
	}

	/// See `with_lighting`.
	pub fn set_lighting(&mut self, lighting: Lighting) {
		self.lighting = lighting;
		self.light.clear();
		self.frames.clear();
	}

	pub fn lighting(&self) -> Lighting {
		self.lighting
	}

	/// The sky light (0 to 15) at a block. `None` if the chunk is not lit (the instance lights a
	/// chunk just before its first send) or `y` is outside the dimension. With
	/// `Lighting::FullBright`, this is 15 in a dimension with a sky and 0 in others.
	pub fn sky_light(&self, pos: BlockPos) -> Option<u8> {
		self.light_level(true, pos)
	}

	/// The block light (0 to 15) at a block: the light from torches, lava and other blocks that
	/// give light. `None` in the same cases as `sky_light`. With `Lighting::FullBright`, this is
	/// 0 in a dimension with a sky and 15 in others.
	pub fn block_light(&self, pos: BlockPos) -> Option<u8> {
		self.light_level(false, pos)
	}

	fn light_level(&self, sky: bool, pos: BlockPos) -> Option<u8> {
		let dimension = &self.dimension_type;
		if pos.y < dimension.min_y || pos.y >= dimension.min_y + dimension.height {
			return None;
		}
		match self.lighting {
			Lighting::Calculated => self.light.level(sky, pos.x, pos.y, pos.z, dimension.min_y),
			Lighting::FullBright => self.is_chunk_loaded(ChunkPos::of_block(pos.x, pos.z)).then_some(if sky == dimension.has_skylight {
				15
			} else {
				0
			}),
		}
	}

	/// Update the light for the blocks that changed in lit chunks.
	pub(crate) fn update_light(&mut self) {
		let mut changed = Vec::new();
		for (pos, chunk) in self.chunks.iter_mut().filter(|(_, c)| c.has_light_changes()) {
			let changes = chunk.take_light_changes();
			if self.lighting == Lighting::Calculated && self.light.is_lit(*pos) {
				changed.extend(changes);
			}
		}
		if !changed.is_empty() {
			Engine::new(&self.chunks, &mut self.light, &self.dimension_type).update(&changed);
		}
	}

	/// The Update Light packets of the lit chunks with light changes that the clients do not
	/// have. This updates the light for the changed blocks first.
	pub(crate) fn take_light_updates(&mut self) -> Vec<(ChunkPos, Packet)> {
		self.update_light();
		self.light
			.take_updates(&self.dimension_type)
			.into_iter()
			.map(|(pos, data)| (pos, Packet::from(UpdateLightPacket::new(VarInt(pos.x), VarInt(pos.z), data))))
			.collect()
	}

	/// The template of this instance.
	pub fn template(&self) -> Option<&Arc<InstanceTemplate>> {
		self.template.as_ref()
	}

	/// Make the instance the same as its template again: each loaded chunk gets the blocks and
	/// biomes of the template (or of the generator, outside the template), and at the end of the
	/// tick the players get the blocks that changed back. Returns the number of changed blocks.
	///
	/// The changes are not saved, and their save flags are cleared. A reset does not change the
	/// chunks that a loader saved before, so use it with `SavePolicy::Never` (the default). An
	/// instance with no template goes back to its generator. Entities do not change.
	pub fn reset(&mut self) -> usize {
		let Self {
			chunks,
			template,
			generator,
			dimension_type,
			..
		} = self;
		let mut changed = 0;
		for (pos, chunk) in chunks.iter_mut() {
			changed += match template.as_ref().and_then(|t| t.chunk(*pos)) {
				Some(base) => chunk.reset_to(base),
				None => {
					let mut base = Chunk::new(*pos, dimension_type);
					generator.generate(*pos, &mut base);
					chunk.reset_to(&base)
				}
			};
		}
		changed
	}

	/// Read saved chunks with `loader`. The generator makes the chunks that the loader does not
	/// have. The instance writes changed chunks to the loader only if its `SavePolicy` is not
	/// `Never`.
	pub fn with_loader(self, loader: impl ChunkLoader + 'static) -> Self {
		self.with_shared_loader(Arc::new(loader))
	}

	/// The same as `with_loader`, with a loader that the caller keeps a reference to (for
	/// example, to read a `MemoryChunkLoader` in a test).
	pub fn with_shared_loader(mut self, loader: Arc<dyn ChunkLoader>) -> Self {
		self.loader = Some(loader);
		self
	}

	/// Share this instance's generator with a worker.
	pub fn generator(&self) -> Arc<dyn ChunkGenerator> {
		self.generator.clone()
	}

	/// Share this instance's chunk loader with a worker, if it has one.
	pub fn loader(&self) -> Option<Arc<dyn ChunkLoader>> {
		self.loader.clone()
	}

	pub fn with_save_policy(mut self, policy: SavePolicy) -> Self {
		self.save_policy = policy;
		self
	}

	/// Also save the chunks that the generator (or the template) made and that did not change,
	/// as vanilla does. Then the next load reads them from the loader and does not generate them
	/// again. These chunks save at the same times as the changed chunks (see `SavePolicy`). The
	/// default is false: only changed chunks save.
	pub fn with_save_generated(mut self, value: bool) -> Self {
		self.save_generated = value;
		self
	}

	pub fn save_generated(&self) -> bool {
		self.save_generated
	}

	pub fn set_save_generated(&mut self, value: bool) {
		self.save_generated = value;
	}

	/// Set the name that stays the same after a restart. See `Instances::by_name`.
	pub fn with_name(mut self, name: impl Into<String>) -> Self {
		self.name = Some(name.into());
		self
	}

	pub fn name(&self) -> Option<&str> {
		self.name.as_deref()
	}

	pub fn save_policy(&self) -> SavePolicy {
		self.save_policy
	}

	pub fn set_save_policy(&mut self, policy: SavePolicy) {
		self.save_policy = policy;
	}

	/// True if the instance has a loader and its policy is not `SavePolicy::Never`.
	pub fn can_save(&self) -> bool {
		self.loader.is_some() && self.save_policy != SavePolicy::Never
	}

	pub(crate) fn can_save_entities(&self) -> bool {
		self.can_save() && self.loader.as_ref().is_some_and(|loader| loader.stores_entities())
	}

	/// The number of loaded chunks with changes that are not saved.
	pub fn unsaved_chunk_count(&self) -> usize {
		self.chunks.values().filter(|c| c.needs_save()).count()
	}

	/// True if the next save writes `chunk`: it changed, or `save_generated` is true and the
	/// loader does not have it yet.
	fn wants_save(save_generated: bool, chunk: &Chunk) -> bool {
		chunk.needs_save() || (save_generated && chunk.unstored && !chunk.save_blocked())
	}

	/// The number of chunks that are in a save now.
	pub fn pending_save_count(&self) -> usize {
		self.pending_saves.len()
	}

	pub(crate) fn has_pending_save(&self, pos: ChunkPos) -> bool {
		self.pending_saves.contains_key(&pos)
	}

	/// Set the dimension name that the client gets.
	pub fn with_key(mut self, key: DimensionKey) -> Self {
		self.dimension_key = key;
		self
	}

	pub fn with_spawn(mut self, spawn: SpawnPoint) -> Self {
		self.spawn = spawn;
		self
	}

	/// The players and entities of this instance, by chunk, for queries near a position. It is
	/// up to date at the end of each tick; a spawn adds the entity at once.
	pub fn entity_grid(&self) -> &SpatialGrid {
		&self.entity_grid
	}

	/// A counter that goes up each time a chunk loads, and each tick in which the blocks of a
	/// chunk change (the sync pass). Compare it with `chunk_stamp` to find the chunks that
	/// changed after a time.
	pub fn block_stamp(&self) -> u64 {
		self.block_stamp
	}

	/// The `block_stamp` of the last load or block change of a chunk, or `None` if the chunk is
	/// not loaded. Block changes get a stamp in the sync pass at the end of the tick.
	pub fn chunk_stamp(&self, pos: ChunkPos) -> Option<u64> {
		self.chunks.get(&pos).map(|c| c.stamp)
	}

	/// The pathfinding budget for each tick: the largest number of path nodes that the path
	/// searches on the game thread visit in one tick, for all entities in this instance. A
	/// search that needs more continues in the next tick. The default is
	/// `entity::path::DEFAULT_PATH_BUDGET`.
	pub fn path_budget(&self) -> usize {
		self.path_budget
	}

	pub fn set_path_budget(&mut self, nodes: usize) {
		self.path_budget = nodes.max(1);
	}

	pub fn with_path_budget(mut self, nodes: usize) -> Self {
		self.set_path_budget(nodes);
		self
	}

	/// A loaded chunk.
	pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
		self.chunks.get(&pos)
	}

	/// Snapshot a chunk in memory, including an unloaded chunk whose save is still pending.
	/// The snapshot shares block arrays with the live chunk until they change.
	pub fn chunk_snapshot(&self, pos: ChunkPos) -> Option<Chunk> {
		self.chunk(pos).or_else(|| self.pending_saves.get(&pos).map(|(_, chunk)| chunk.as_ref())).map(Chunk::save_copy)
	}

	pub fn is_chunk_loaded(&self, pos: ChunkPos) -> bool {
		self.chunks.contains_key(&pos)
	}

	/// All loaded chunks.
	pub fn loaded_chunks(&self) -> impl Iterator<Item = &Chunk> {
		self.chunks.values()
	}

	pub fn loaded_chunk_count(&self) -> usize {
		self.chunks.len()
	}

	/// Chunk work since the instance was created. Chunks already in memory and discarded worker
	/// results do not affect these counters.
	pub fn chunk_performance(&self) -> ChunkPerformance {
		self.chunk_performance
	}

	/// The chunk at `pos`. If it is not loaded, read it with the loader, or make it with the
	/// generator.
	pub fn load_chunk(&mut self, pos: ChunkPos) -> &mut Chunk {
		// The caller can change the chunk in ways that the chunk does not record (for example
		// `fill_section`), so the encoded packet of the chunk is out of date.
		self.frames.edit(pos);
		self.ensure_loaded(pos)
	}

	/// The same as `load_chunk`, for the server: the encoded packet of the chunk stays.
	pub(crate) fn ensure_loaded(&mut self, pos: ChunkPos) -> &mut Chunk {
		if !self.chunks.contains_key(&pos) {
			self.frames.invalidate_load(pos);
			let chunk = if let Some((_, pending)) = self.pending_saves.get(&pos) {
				PreparedChunk {
					chunk: pending.save_copy(),
					generation_time: None,
				}
			} else {
				self.chunk_job().load(pos)
			};
			self.insert_chunk(chunk);
		}
		self.chunks.get_mut(&pos).expect("the chunk is loaded")
	}

	fn insert_chunk(&mut self, prepared: PreparedChunk) {
		if let Some(time) = prepared.generation_time {
			self.chunk_performance.generated += 1;
			self.chunk_performance.generation_time += time;
		} else {
			self.chunk_performance.loaded += 1;
		}
		let mut chunk = prepared.chunk;
		let generated = chunk.take_generated_entities();
		if !generated.is_empty() && self.generated_spawned.insert(chunk.pos()) {
			self.pending_generated.push((chunk.pos(), generated));
		}
		chunk.start_tracking();
		self.block_stamp += 1;
		chunk.stamp = self.block_stamp;
		self.queue_entity_load(&chunk);
		self.chunks.insert(chunk.pos(), chunk);
	}

	fn queue_entity_load(&mut self, chunk: &Chunk) {
		if chunk.saved_entities().is_some_and(|entities| !entities.is_empty()) || self.dormant_entities.contains_key(&chunk.pos()) {
			self.pending_entity_loads.insert(chunk.pos());
		}
	}

	pub(crate) fn take_entity_loads(&mut self) -> Vec<ChunkEntityLoad> {
		std::mem::take(&mut self.pending_entity_loads)
			.into_iter()
			.filter_map(|pos| {
				let chunk = self.chunks.get(&pos)?;
				let dormant = self.dormant_entities.remove(&pos).unwrap_or_default();
				let saved = if self.entity_load_overrides.remove(&pos) {
					Vec::new()
				} else {
					chunk.saved_entities().unwrap_or_default().to_vec()
				};
				Some(ChunkEntityLoad {
					pos,
					dormant,
					saved,
				})
			})
			.collect()
	}

	pub(crate) fn stash_entity(&mut self, pos: ChunkPos, entity: DormantEntity) {
		self.dormant_entities.entry(pos).or_default().push(entity);
	}

	pub(crate) fn update_saved_entities(&mut self, pos: ChunkPos, entities: Vec<NbtCompound>) {
		if let Some(chunk) = self.chunks.get_mut(&pos)
			&& !chunk.save_blocked()
		{
			chunk.update_saved_entities(entities);
		}
	}

	/// Take the entities of the generated chunks that were not spawned yet. The game loop spawns
	/// them.
	pub(crate) fn take_generated_entities(&mut self) -> Vec<(ChunkPos, Vec<GeneratedEntity>)> {
		std::mem::take(&mut self.pending_generated)
	}

	/// Remove a chunk from memory, and return it. It is not saved (the changes are lost). The
	/// clients that have the chunk keep it, so use this only for chunks that no player sees.
	pub fn unload_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
		self.frames.invalidate_load(pos);
		self.light.remove(pos);
		self.frames.forget(pos);
		self.pending_entity_loads.remove(&pos);
		self.chunks.remove(&pos)
	}

	/// The block state at `pos`, or `None` if its chunk is not loaded or `y` is outside the
	/// dimension.
	pub fn get_block(&self, pos: BlockPos) -> Option<i32> {
		self.chunks.get(&ChunkPos::of_block(pos.x, pos.z))?.block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8)
	}

	/// The biome (an index in the `minecraft:worldgen/biome` registry, see
	/// `generator::biome_name`) at `pos`, or `None` if its chunk is not loaded or `y` is outside the
	/// dimension.
	pub fn biome(&self, pos: BlockPos) -> Option<i32> {
		self.chunks.get(&ChunkPos::of_block(pos.x, pos.z))?.biome((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8)
	}

	/// Set a block. This loads the chunk if necessary. At the end of the tick, the players that
	/// have the chunk get the change.
	///
	/// Returns false if `y` is outside the dimension or `state` is not a valid state ID.
	pub fn set_block(&mut self, pos: BlockPos, state: i32) -> bool {
		if !is_valid_state(state) || pos.y < self.dimension_type.min_y || pos.y >= self.dimension_type.min_y + self.dimension_type.height {
			return false;
		}
		// The chunk records the change, so the encoded packet stays until the sync pass.
		self.ensure_loaded(ChunkPos::of_block(pos.x, pos.z))
			.set_block((pos.x & 15) as u8, pos.y, (pos.z & 15) as u8, state)
			.is_some()
	}

	/// The Chunk Data and Update Light packet of a chunk. This loads the chunk (and with
	/// calculated light, its neighbors) if necessary. The chunk sends use `frame_now` and the
	/// chunk jobs instead.
	#[cfg(test)]
	pub(crate) fn chunk_packet(&mut self, pos: ChunkPos) -> Packet {
		for needed in self.packet_chunks(pos) {
			self.ensure_loaded(needed);
		}
		self.chunk_packet_parts(pos).expect("the chunks are loaded").0.into_packet()
	}

	/// Calculate the light of a chunk, if it is not lit. This loads the chunk if necessary.
	pub(crate) fn light_chunk(&mut self, pos: ChunkPos) {
		if self.lighting == Lighting::Calculated && !self.light.is_lit(pos) {
			// Changes before the light are in the new light.
			self.ensure_loaded(pos).take_light_changes();
			Engine::new(&self.chunks, &mut self.light, &self.dimension_type).light_chunk(pos);
			self.frames.lit_inline(pos);
		}
	}

	/// The block change packets since the last call, for each chunk with changes. One change in
	/// a section gives Block Update, more changes give Update Section Blocks.
	pub(crate) fn take_block_changes(&mut self) -> Vec<(ChunkPos, Vec<Packet>)> {
		let mut out = Vec::new();
		for (pos, chunk) in self.chunks.iter_mut().filter(|(_, c)| c.has_changes()) {
			self.block_stamp += 1;
			chunk.stamp = self.block_stamp;
			let base_y = chunk.min_y();
			let mut packets = Vec::new();
			let block_entities = chunk.take_block_entity_changes();
			for (section, blocks) in chunk.take_changes() {
				if let [(x, y, z, state)] = blocks[..] {
					let block = BlockPos::new(pos.x * 16 + x as i32, base_y + section as i32 * 16 + y as i32, pos.z * 16 + z as i32);
					packets.push(Packet::BlockUpdate(BlockUpdatePacket::new(block.to_position(), VarInt(state))));
				} else {
					let entries = blocks.into_iter().map(|(x, y, z, state)| SectionBlockEntry::new(state, x, y, z)).collect();
					packets.push(Packet::SectionBlocksUpdate(SectionBlocksUpdatePacket::new(
						ChunkSectionPosition::new(pos.x, chunk.section_y(section), pos.z),
						PrefixedArray::new(entries),
					)));
				}
			}
			// After the block changes: a new block removes the block entity on the client.
			for ((x, y, z), entity) in block_entities {
				let block = BlockPos::new(pos.x * 16 + x as i32, y, pos.z * 16 + z as i32);
				packets.push(Packet::BlockEntityData(BlockEntityDataPacket::new(
					block.to_position(),
					VarInt(entity.kind_id()),
					NbtTag::Compound(entity.data),
				)));
			}
			out.push((*pos, packets));
		}
		out
	}

	/// Find the chunks outside `keep` whose changes can be saved or that have no changes.
	pub(crate) fn unused_chunks(&self, keep: &HashSet<ChunkPos>) -> Vec<ChunkPos> {
		let can_save = self.can_save();
		self.chunks
			.iter()
			.filter(|(pos, chunk)| !keep.contains(pos) && (can_save || !chunk.needs_save()) && !chunk.has_blocked_changes())
			.map(|(pos, _)| *pos)
			.collect()
	}

	#[cfg(test)]
	pub(crate) fn unload_unused(&mut self, keep: &HashSet<ChunkPos>) -> Option<SaveBatch> {
		self.unload_chunks(self.unused_chunks(keep))
	}

	/// Remove the selected chunks and make a save batch for those with changes.
	pub(crate) fn unload_chunks(&mut self, unload: Vec<ChunkPos>) -> Option<SaveBatch> {
		let can_save = self.can_save();
		let can_save_entities = self.can_save_entities();
		let save_generated = can_save && self.save_generated;
		let mut to_save = Vec::new();
		for pos in unload {
			self.pending_entity_loads.remove(&pos);
			self.light.remove(pos);
			self.frames.forget(pos);
			let Some(chunk) = self.chunks.remove(&pos) else { continue };
			if !can_save_entities && chunk.saved_entities().is_some_and(|entities| !entities.is_empty()) {
				self.entity_load_overrides.insert(pos);
			}
			if can_save && Self::wants_save(save_generated, &chunk) {
				to_save.push(self.add_pending(chunk.save_copy()));
			}
		}
		self.batch(to_save)
	}

	/// Copy all changed chunks for a save, and clear their save flags. `None` if the instance
	/// cannot save or has no changes.
	pub(crate) fn take_save_batch(&mut self) -> Option<SaveBatch> {
		if !self.can_save() {
			return None;
		}
		let save_generated = self.save_generated;
		let changed: Vec<Chunk> = self
			.chunks
			.values_mut()
			.filter(|c| Self::wants_save(save_generated, c))
			.map(|c| {
				c.set_needs_save(false);
				// A failed save sets the save flag again (`finish_save`), so the next save tries
				// again. This stops a second save of the same chunk while this one runs.
				c.unstored = false;
				c.save_copy()
			})
			.collect();
		let to_save = changed.into_iter().map(|c| self.add_pending(c)).collect();
		self.batch(to_save)
	}

	/// Save only newly generated chunks in the pregen batch. Chunks read from disk already
	/// have a saved version, and a failed read must never result in a write.
	pub(crate) fn take_pregen_save(&mut self, positions: &[ChunkPos]) -> Option<SaveBatch> {
		if !self.can_save() {
			return None;
		}
		let mut pending = Vec::new();
		for pos in positions {
			let Some(chunk) = self.chunks.get_mut(pos).filter(|c| c.unstored && !c.save_blocked()) else {
				continue;
			};
			chunk.set_needs_save(false);
			let copy = chunk.save_copy();
			pending.push(self.add_pending(copy));
		}
		self.batch(pending)
	}

	fn add_pending(&mut self, chunk: Chunk) -> PendingSave {
		self.frames.invalidate_load(chunk.pos());
		self.next_save += 1;
		let pending = (self.next_save, Arc::new(chunk));
		self.pending_saves.insert(pending.1.pos(), pending.clone());
		pending
	}

	fn batch(&self, chunks: Vec<PendingSave>) -> Option<SaveBatch> {
		if chunks.is_empty() {
			return None;
		}
		Some(SaveBatch {
			loader: self.loader.clone()?,
			chunks,
		})
	}

	/// Apply the results of a save job. A chunk that did not save gets its save flag again: if
	/// it unloaded, it goes back into memory, so the next save tries again. Returns the number of
	/// chunks that did not save.
	pub(crate) fn finish_save(&mut self, results: Vec<SaveResult>) -> usize {
		let mut failed = 0;
		for (number, chunk, result) in results {
			let pos = chunk.pos();
			let latest = self.pending_saves.get(&pos).is_some_and(|(n, _)| *n == number);
			if latest {
				self.pending_saves.remove(&pos);
			}
			let Err(e) = result else {
				if let Some(loaded) = self.chunks.get_mut(&pos) {
					loaded.unstored = false;
				}
				continue;
			};
			failed += 1;
			error!("Cannot save chunk {}, {}: {e}", pos.x, pos.z);
			if let Some(loaded) = self.chunks.get_mut(&pos) {
				loaded.set_needs_save(true);
			} else if latest {
				// If a later save of the chunk is pending, it has newer data, so this copy is not
				// necessary.
				let mut chunk = Arc::unwrap_or_clone(chunk);
				chunk.start_tracking();
				chunk.set_needs_save(true);
				self.queue_entity_load(&chunk);
				self.chunks.insert(pos, chunk);
			}
		}
		failed
	}
}

/// All instances of the server.
#[derive(Default)]
pub struct Instances {
	map: SlotMap<InstanceId, Instance>,
}

impl Instances {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn add(&mut self, instance: Instance) -> InstanceId {
		self.map.insert(instance)
	}

	/// The first instance with this name (see `Instance::with_name`).
	pub fn by_name(&self, name: &str) -> Option<InstanceId> {
		self.map.iter().find(|(_, i)| i.name() == Some(name)).map(|(id, _)| id)
	}

	pub fn get(&self, id: InstanceId) -> Option<&Instance> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: InstanceId) -> Option<&mut Instance> {
		self.map.get_mut(id)
	}

	pub fn contains(&self, id: InstanceId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (InstanceId, &Instance)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (InstanceId, &mut Instance)> {
		self.map.iter_mut()
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	/// The dimension keys of all instances, with no duplicates, in the order of the instances.
	pub fn dimension_keys(&self) -> Vec<&DimensionKey> {
		let mut keys: Vec<&DimensionKey> = Vec::new();
		for (_, instance) in self.map.iter() {
			if !keys.contains(&&instance.dimension_key) {
				keys.push(&instance.dimension_key);
			}
		}
		keys
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::instance::loader::MemoryChunkLoader;
	use sandstone::protocol::game::world::block_states::{BEDROCK, STONE};

	fn flat(dimension_type: DimensionType) -> Instance {
		Instance::new(
			dimension_type,
			FlatGenerator::new(&dimension_type, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3)], "minecraft:plains"),
		)
	}

	#[test]
	fn instances_can_share_a_dimension_type() {
		let mut instances = Instances::new();
		let a = instances.add(flat(DimensionType::OVERWORLD));
		let b = instances.add(flat(DimensionType::OVERWORLD));
		let c = instances.add(flat(DimensionType::THE_END).with_key(DimensionKey::new("test:arena")));
		assert_ne!(a, b);
		assert_eq!(instances.len(), 3);
		assert_eq!(instances.get(a).unwrap().spawn.y, -60);
		assert_eq!(instances.get(c).unwrap().spawn.y, 4);
		let keys: Vec<_> = instances.dimension_keys().iter().map(|k| k.as_str()).collect();
		assert_eq!(keys, [DimensionKey::OVERWORLD, "test:arena"]);
	}

	#[test]
	fn set_block_loads_the_chunk_and_tracks_the_change() {
		let mut instance = flat(DimensionType::OVERWORLD);
		let pos = BlockPos::new(-1, -60, 17);
		assert_eq!(instance.get_block(pos), None, "the chunk is not loaded");
		assert!(instance.set_block(pos, STONE));
		assert_eq!(instance.get_block(pos), Some(STONE));
		assert_eq!(instance.get_block(BlockPos::new(-1, -64, 17)), Some(BEDROCK));
		assert!(instance.is_chunk_loaded(ChunkPos::new(-1, 1)));
		assert!(!instance.set_block(BlockPos::new(0, 320, 0), STONE));
		assert!(!instance.set_block(pos, -5));

		let changes = instance.take_block_changes();
		assert_eq!(changes.len(), 1);
		assert_eq!(changes[0].0, ChunkPos::new(-1, 1));
		assert!(matches!(&changes[0].1[..], [Packet::BlockUpdate(p)] if p.block_id.0 == STONE && p.location.x() == -1 && p.location.z() == 17));
		assert!(instance.take_block_changes().is_empty());

		instance.set_block(BlockPos::new(0, -60, 0), STONE);
		instance.set_block(BlockPos::new(1, -60, 0), STONE);
		let changes = instance.take_block_changes();
		assert!(matches!(&changes[0].1[..], [Packet::SectionBlocksUpdate(p)] if p.blocks.slice().len() == 2 && p.chunk_section_position.section_y() == -4));
	}

	#[test]
	fn block_entity_changes_send_their_data() {
		let mut instance = flat(DimensionType::OVERWORLD);
		let chest = crate::instance::block::default_state("chest").unwrap();
		instance.set_block(BlockPos::new(17, -60, 2), chest);
		let chunk = instance.load_chunk(ChunkPos::new(1, 0));
		chunk.set_block_entity(1, -60, 2, crate::instance::chunk::BlockEntity::empty("chest").unwrap());
		let changes = instance.take_block_changes();
		assert!(matches!(&changes[0].1[..], [Packet::BlockUpdate(_), Packet::BlockEntityData(p)] if p.location.x() == 17 && p.location.y() == -60));
	}

	/// A generator that makes one entity with each chunk.
	struct EntityGenerator;

	impl ChunkGenerator for EntityGenerator {
		fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
			let kind = crate::entity::EntityType::from_name("end_crystal").unwrap();
			chunk.add_generated_entity(GeneratedEntity::new(kind, Vec3::new(pos.x as f64 * 16.0, 70.0, pos.z as f64 * 16.0)));
		}

		fn surface_y(&self, _x: i32, _z: i32) -> i32 {
			0
		}
	}

	#[test]
	fn generated_entities_spawn_once_for_each_chunk() {
		let mut instance = Instance::new(DimensionType::OVERWORLD, EntityGenerator);
		instance.load_chunk(ChunkPos::new(2, 3));
		let pending = instance.take_generated_entities();
		assert_eq!(pending.len(), 1);
		assert_eq!(pending[0].0, ChunkPos::new(2, 3));
		assert_eq!(pending[0].1[0].position, Vec3::new(32.0, 70.0, 48.0));
		assert!(instance.chunk(ChunkPos::new(2, 3)).unwrap().generated_entities().is_empty());

		// The chunk did not save, so it generates again, but its entities do not spawn again.
		instance.unload_chunk(ChunkPos::new(2, 3));
		instance.load_chunk(ChunkPos::new(2, 3));
		assert!(instance.take_generated_entities().is_empty());
	}

	#[test]
	fn unused_unchanged_chunks_unload() {
		let mut instance = flat(DimensionType::OVERWORLD);
		instance.load_chunk(ChunkPos::new(0, 0));
		instance.load_chunk(ChunkPos::new(1, 0));
		instance.load_chunk(ChunkPos::new(2, 0));
		instance.set_block(BlockPos::new(32, -60, 0), STONE);
		instance.unload_unused(&HashSet::from([ChunkPos::new(0, 0)]));
		assert!(instance.is_chunk_loaded(ChunkPos::new(0, 0)));
		assert!(!instance.is_chunk_loaded(ChunkPos::new(1, 0)));
		assert!(instance.is_chunk_loaded(ChunkPos::new(2, 0)), "a changed chunk stays if the instance cannot save");
	}

	#[test]
	fn changed_chunks_go_to_a_save_at_unload_and_load_again_from_it() {
		let loader = Arc::new(MemoryChunkLoader::new());
		let mut instance = flat(DimensionType::OVERWORLD).with_shared_loader(loader.clone()).with_save_policy(SavePolicy::OnUnload);
		instance.set_block(BlockPos::new(0, -60, 0), STONE);
		instance.load_chunk(ChunkPos::new(1, 0));
		let batch = instance.unload_unused(&HashSet::new()).expect("one changed chunk");
		assert_eq!(batch.chunks.len(), 1);
		assert_eq!(instance.loaded_chunk_count(), 0);
		assert_eq!(instance.pending_save_count(), 1);

		// The save did not run yet, so the chunk comes from the pending copy, not the loader.
		assert_eq!(instance.load_chunk(ChunkPos::new(0, 0)).block(0, -60, 0), Some(STONE));
		assert!(!instance.chunk(ChunkPos::new(0, 0)).unwrap().needs_save());

		let (number, chunk) = batch.chunks[0].clone();
		loader.save(&chunk).unwrap();
		assert_eq!(instance.finish_save(vec![(number, chunk, Ok(()))]), 0);
		assert_eq!(instance.pending_save_count(), 0);
		instance.unload_unused(&HashSet::new());
		assert_eq!(instance.load_chunk(ChunkPos::new(0, 0)).block(0, -60, 0), Some(STONE), "from the loader");
	}

	#[test]
	fn save_generated_also_saves_unchanged_generated_chunks() {
		let loader = Arc::new(MemoryChunkLoader::new());
		let mut instance = flat(DimensionType::OVERWORLD).with_shared_loader(loader.clone()).with_save_policy(SavePolicy::OnUnload);
		instance.load_chunk(ChunkPos::new(0, 0));
		assert!(instance.take_save_batch().is_none(), "by default, an unchanged chunk does not save");

		instance.set_save_generated(true);
		instance.load_chunk(ChunkPos::new(1, 0));
		let batch = instance.take_save_batch().expect("two generated chunks");
		assert_eq!(batch.chunks.len(), 2);
		assert!(instance.take_save_batch().is_none(), "a chunk in a save does not save again");
		let results = batch.chunks.into_iter().map(|(n, c)| (n, c, Ok(()))).collect();
		assert_eq!(instance.finish_save(results), 0);
		assert!(instance.unload_unused(&HashSet::new()).is_none(), "the saved chunks do not save again at unload");

		instance.load_chunk(ChunkPos::new(2, 0));
		let batch = instance.unload_unused(&HashSet::new()).expect("the generated chunk saves at unload");
		assert_eq!(batch.chunks.len(), 1);
	}

	#[test]
	fn a_failed_save_keeps_the_chunk() {
		let mut instance = flat(DimensionType::OVERWORLD).with_loader(MemoryChunkLoader::new()).with_save_policy(SavePolicy::OnUnload);
		instance.set_block(BlockPos::new(0, -60, 0), STONE);
		instance.set_block(BlockPos::new(16, -60, 0), STONE);
		let batch = instance.take_save_batch().unwrap();
		assert_eq!(instance.unsaved_chunk_count(), 0);
		instance.unload_unused(&HashSet::from([ChunkPos::new(1, 0)]));
		assert_eq!(instance.loaded_chunk_count(), 1);

		let results = batch.chunks.into_iter().map(|(n, c)| (n, c, Err("disk full".to_string()))).collect();
		assert_eq!(instance.finish_save(results), 2);
		assert_eq!(instance.unsaved_chunk_count(), 2, "the loaded chunk gets its flag again, and the unloaded chunk comes back");
		assert_eq!(instance.get_block(BlockPos::new(0, -60, 0)), Some(STONE));
	}

	#[test]
	fn never_policy_gives_no_batch() {
		let loader = Arc::new(MemoryChunkLoader::new());
		let mut instance = flat(DimensionType::OVERWORLD).with_shared_loader(loader.clone());
		instance.set_block(BlockPos::new(0, -60, 0), STONE);
		assert!(instance.take_save_batch().is_none());
		assert!(instance.unload_unused(&HashSet::new()).is_none());
		assert_eq!(instance.loaded_chunk_count(), 1, "the change stays in memory");
		assert!(loader.is_empty());
	}

	struct OneChunk;

	impl ChunkLoader for OneChunk {
		fn load(&self, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Option<Chunk>> {
			if pos == ChunkPos::new(0, 0) {
				let mut chunk = Chunk::new(pos, dimension);
				chunk.set_block(0, 0, 0, STONE);
				Ok(Some(chunk))
			} else if pos == ChunkPos::new(1, 0) {
				anyhow::bail!("broken")
			} else {
				Ok(None)
			}
		}

		fn save(&self, _chunk: &Chunk) -> anyhow::Result<()> {
			Ok(())
		}
	}

	#[test]
	fn loader_comes_before_the_generator() {
		let mut instance = flat(DimensionType::OVERWORLD).with_loader(OneChunk);
		instance.load_chunk(ChunkPos::new(0, 0));
		assert_eq!(instance.get_block(BlockPos::new(0, 0, 0)), Some(STONE));
		assert_eq!(instance.get_block(BlockPos::new(0, -64, 0)), Some(sandstone::protocol::game::world::block_states::AIR));
		instance.load_chunk(ChunkPos::new(1, 0));
		assert_eq!(instance.get_block(BlockPos::new(16, -64, 0)), Some(BEDROCK), "a load error uses the generator");
		instance.set_block(BlockPos::new(16, -60, 0), STONE);
		assert!(!instance.chunk(ChunkPos::new(1, 0)).unwrap().needs_save(), "a chunk that did not load is never saved");
		instance.load_chunk(ChunkPos::new(2, 0));
		assert_eq!(instance.get_block(BlockPos::new(32, -64, 0)), Some(BEDROCK));
	}
}
