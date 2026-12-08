//! Entities: all objects in an instance that are not blocks and not players (mobs, items, armor
//! stands, display entities and others).
//!
//! There is one `Entity` struct for all entity types. It has the common fields: the IDs, the
//! type, the position, the velocity, the metadata, the equipment, the passengers and plugin data
//! (attachments). Behavior is optional: give an entity a `Box<dyn EntityBehavior>` to make it
//! do something each tick or when a player clicks it.
//!
//! Spawn an entity with `GameContext::spawn_entity` and remove it with
//! `GameContext::remove_entity`. Change it with the setters. At the end of each tick, the sync
//! pass sends the changes to the players that see the entity (its viewers).
//! When a chunk unloads, its entities leave the active store and stop ticking. Loading the
//! chunk restores them with the same UUIDs and new `EntityId`s. Without a saving loader their
//! state is held in memory. Plugins can register disk codecs in `GameContext::entity_persistence`.
//!
//! Players are not in `ctx.entities`, but they are entities for the client. An `EntityRef`
//! points to a player or to an entity, so the visibility, the passengers and the events use one
//! type for both.
//!
//! Living entities (see `EntityType::is_living`) have health (`Entity::health`). Use
//! `GameContext::damage`, `heal` and `kill` to change it with events.
//!
//! Item entities (`item`) are stacks on the ground that despawn and that players pick up:
//! `GameContext::spawn_item`.
//!
//! Physics is optional: an entity with a `Physics` component (see `Entity::with_physics`) falls,
//! stops at blocks, walks up steps and gets pushed. Other entities use no physics time.
//!
//! Pathfinding (`path`) finds a way for an entity through the blocks. A `Navigator` keeps a path
//! to a goal for an `EntityBehavior`.
//!
//! AI (`ai`) gives an entity goals with priorities, like vanilla mobs: `Entity::with_ai` with an
//! `ai::AiBehavior`.

pub mod ai;
pub mod attribute;
pub mod damage;
pub mod display;
pub mod item;
pub mod meta;
pub mod npc;
pub mod path;
pub mod physics;
pub mod storage;
pub(crate) mod track;

use crate::attachment::{Attachments, impl_attachments};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::instance::chunk::ChunkPos;
use crate::item::ItemStack;
use crate::player::{Hand, PlayerId, Vec3};
use crate::skin::{EntityProfile, Skin, set_skin_property};
pub use damage::{DamageSource, DamageType, Health};
pub use item::{DroppedItem, ItemLifetime};
use meta::Metadata;
pub use path::{NavMode, Navigator, NodeKind, Path, PathNode, PathOptions, PathPoll, PathTicket};
pub use physics::{Aabb, Physics};
use sandstone::protocol::game::world::block_state_table::ENTITY_TYPES;
use sandstone::protocol::packets::Packet;
use sandstone::protocol::packets::packet_parts::{EquipmentEntry, EquipmentList};
use sandstone::protocol_types::datatypes::game_types::EquipmentSlot as ProtocolSlot;
use sandstone::protocol_types::datatypes::nbt::NbtCompound;
use slotmap::{SlotMap, new_key_type};
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::sync::LazyLock;
use uuid::Uuid;

new_key_type! {
	/// The ID of an entity. It is a generational key: after the entity is removed, the ID gives
	/// `None`.
	pub struct EntityId;
}

/// A player or an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityRef {
	Player(PlayerId),
	Entity(EntityId),
}

impl EntityRef {
	/// The player, if this is a player.
	pub fn as_player(self) -> Option<PlayerId> {
		match self {
			EntityRef::Player(id) => Some(id),
			EntityRef::Entity(_) => None,
		}
	}

	/// The entity, if this is an entity (not a player).
	pub fn as_entity(self) -> Option<EntityId> {
		match self {
			EntityRef::Entity(id) => Some(id),
			EntityRef::Player(_) => None,
		}
	}
}

impl From<PlayerId> for EntityRef {
	fn from(id: PlayerId) -> Self {
		EntityRef::Player(id)
	}
}

impl From<EntityId> for EntityRef {
	fn from(id: EntityId) -> Self {
		EntityRef::Entity(id)
	}
}

/// An entity type of the `minecraft:entity_type` registry.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityType(i32);

static PLAYER_TYPE: LazyLock<EntityType> = LazyLock::new(|| EntityType::from_name("minecraft:player").expect("the registry has the player"));

impl EntityType {
	/// The type with this name, for example `"minecraft:zombie"` or `"zombie"`.
	pub fn from_name(name: &str) -> Option<Self> {
		let name = name.strip_prefix("minecraft:").unwrap_or(name);
		ENTITY_TYPES.iter().position(|n| n.strip_prefix("minecraft:") == Some(name)).map(|i| Self(i as i32))
	}

	/// The type with this protocol ID.
	pub fn from_id(id: i32) -> Option<Self> {
		usize::try_from(id).ok().filter(|i| *i < ENTITY_TYPES.len()).map(|_| Self(id))
	}

	pub fn player() -> Self {
		*PLAYER_TYPE
	}

	/// The protocol ID.
	pub fn id(self) -> i32 {
		self.0
	}

	/// The name with the namespace, for example `"minecraft:zombie"`.
	pub fn name(self) -> &'static str {
		ENTITY_TYPES[self.0 as usize]
	}

	/// All type names, in protocol ID order.
	pub fn names() -> &'static [&'static str] {
		ENTITY_TYPES
	}
}

impl Debug for EntityType {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		write!(f, "EntityType({})", self.name())
	}
}

/// An equipment slot of an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlot {
	MainHand,
	OffHand,
	Feet,
	Legs,
	Chest,
	Head,
	/// Horse armor, wolf armor and other body armor.
	Body,
	Saddle,
}

impl EquipmentSlot {
	pub const ALL: [EquipmentSlot; 8] = [
		EquipmentSlot::MainHand,
		EquipmentSlot::OffHand,
		EquipmentSlot::Feet,
		EquipmentSlot::Legs,
		EquipmentSlot::Chest,
		EquipmentSlot::Head,
		EquipmentSlot::Body,
		EquipmentSlot::Saddle,
	];

	fn index(self) -> usize {
		self as usize
	}

	fn to_protocol(self) -> ProtocolSlot {
		match self {
			EquipmentSlot::MainHand => ProtocolSlot::MainHand,
			EquipmentSlot::OffHand => ProtocolSlot::OffHand,
			EquipmentSlot::Feet => ProtocolSlot::Boots,
			EquipmentSlot::Legs => ProtocolSlot::Leggigns,
			EquipmentSlot::Chest => ProtocolSlot::Chestplate,
			EquipmentSlot::Head => ProtocolSlot::Helmet,
			EquipmentSlot::Body => ProtocolSlot::Body,
			EquipmentSlot::Saddle => ProtocolSlot::Saddle,
		}
	}
}

impl From<Hand> for EquipmentSlot {
	fn from(hand: Hand) -> Self {
		match hand {
			Hand::Main => EquipmentSlot::MainHand,
			Hand::Off => EquipmentSlot::OffHand,
		}
	}
}

/// The items that other players see on an entity.
#[derive(Debug, Clone, Default)]
pub struct Equipment {
	items: [Option<ItemStack>; 8],
	/// One bit for each slot that changed since the last sync.
	dirty: u8,
}

impl Equipment {
	pub fn get(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
		self.items[slot.index()].as_ref()
	}

	pub fn set(&mut self, slot: EquipmentSlot, item: Option<ItemStack>) {
		if self.items[slot.index()] != item {
			self.items[slot.index()] = item;
			self.dirty |= 1 << slot.index();
		}
	}

	fn list(&self, slots: impl Iterator<Item = EquipmentSlot>) -> Option<EquipmentList> {
		let entries: Vec<EquipmentEntry> = slots
			.map(|slot| EquipmentEntry {
				slot: slot.to_protocol(),
				item: ItemStack::slot_data(self.items[slot.index()].as_ref()),
			})
			.collect();
		(!entries.is_empty()).then_some(EquipmentList {
			entries,
		})
	}

	/// All items that are set, for a new viewer.
	pub(crate) fn full(&self) -> Option<EquipmentList> {
		self.list(EquipmentSlot::ALL.into_iter().filter(|s| self.items[s.index()].is_some()))
	}

	/// The slots that changed since the last call (also slots that are now empty).
	pub(crate) fn take_changes(&mut self) -> Option<EquipmentList> {
		let dirty = std::mem::take(&mut self.dirty);
		self.list(EquipmentSlot::ALL.into_iter().filter(|s| dirty & (1 << s.index()) != 0))
	}
}

/// A one-time animation that the viewers of an entity see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animation {
	/// A player leaves a bed.
	LeaveBed = 0,
	/// The particles of a critical hit.
	CriticalHit = 1,
	/// The particles of an enchanted (magic) critical hit.
	MagicCriticalHit = 2,
}

/// The vanilla time of an arm swing, in ticks.
pub const SWING_DURATION: i32 = 6;

/// A client-side facing override. Each viewer in range sees the entity face their eyes.
/// Viewers outside the range see its spawn rotation or the configured snapback rotation.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct PerViewerFacing {
	pub(crate) range: f64,
	pub(crate) snapback: Option<(f32, f32)>,
}

impl PerViewerFacing {
	/// Use a range in blocks and the entity's spawn rotation as the idle facing.
	pub fn new(range: f64) -> Self {
		Self {
			range: range.max(0.0),
			snapback: None,
		}
	}

	/// Set the idle yaw and pitch in degrees.
	pub fn with_snapback(mut self, yaw: f32, pitch: f32) -> Self {
		if yaw.is_finite() && pitch.is_finite() {
			self.snapback = Some((ai::wrap_degrees(yaw), pitch.clamp(-90.0, 90.0)));
		}
		self
	}
}

/// The last state that the viewers got (position, look direction).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SentState {
	/// The position in steps of 1/4096 block, the same as the movement packets.
	pub pos: [i64; 3],
	pub yaw: u8,
	pub pitch: u8,
	pub head_yaw: u8,
	pub on_ground: bool,
}

/// The state that the sync pass needs, the same for players and entities.
#[derive(Debug)]
pub(crate) struct Tracked {
	/// The entity ID of the protocol. 0 means "not spawned yet".
	pub network_id: i32,
	pub metadata: Metadata,
	pub equipment: Equipment,
	pub passengers: Vec<EntityRef>,
	pub passengers_dirty: bool,
	pub vehicle: Option<EntityRef>,
	pub animations: Vec<Animation>,
	pub swings: Vec<Hand>,
	/// A velocity to send at the end of the tick.
	pub velocity: Option<Vec3>,
	/// Packets for the viewers (and for the player itself, if the target is a player) at the end
	/// of the tick: Damage Event and Entity Event.
	pub events: Vec<Packet>,
	/// Send the full position (Entity Position Sync) at the end of the tick, not a delta.
	pub force_sync: bool,
	pub position_changed: bool,
	pub sent: Option<SentState>,
	pub predicted_motion: Option<(u64, Vec3)>,
	/// The instance and the chunk of the spatial grid that holds this entity.
	pub grid: Option<(InstanceId, ChunkPos)>,
	/// The distance in chunks at which players can see this entity. The server view distance
	/// limits it.
	pub view_distance: i32,
}

impl Tracked {
	pub(crate) fn new(view_distance: i32) -> Self {
		Self {
			network_id: 0,
			metadata: Metadata::new(),
			equipment: Equipment::default(),
			passengers: Vec::new(),
			passengers_dirty: false,
			vehicle: None,
			animations: Vec::new(),
			swings: Vec::new(),
			velocity: None,
			events: Vec::new(),
			force_sync: false,
			position_changed: false,
			sent: None,
			predicted_motion: None,
			grid: None,
			view_distance,
		}
	}
}

/// The default view distance of entities, in chunks (vanilla mobs use 8).
pub const DEFAULT_VIEW_DISTANCE: i32 = 8;
/// The view distance of players, in chunks (vanilla uses 32). The server view distance limits
/// it.
pub const PLAYER_VIEW_DISTANCE: i32 = 32;

/// What an entity does. All methods are optional.
///
/// The game loop takes the behavior out of the entity while a method runs, so the method can
/// change the entity through `ctx.entities.get_mut(entity)`. If the method removes the entity,
/// the behavior is dropped.
pub trait EntityBehavior: Send + 'static {
	/// Runs once each tick, after `InstanceTick`.
	fn tick(&mut self, _ctx: &mut GameContext, _entity: EntityId) {}

	/// A player right-clicked the entity, and no listener cancelled `PlayerInteractEntity`.
	fn interact(&mut self, _ctx: &mut GameContext, _entity: EntityId, _player: PlayerId, _hand: Hand) {}

	/// A player left-clicked (attacked) the entity, and no listener cancelled
	/// `PlayerAttackEntity`.
	fn attack(&mut self, _ctx: &mut GameContext, _entity: EntityId, _player: PlayerId) {}

	/// The behavior as `Any`, for read-only access through `Entity::behavior`.
	fn as_any(&self) -> Option<&dyn std::any::Any> {
		None
	}

	/// The behavior as `Any`, so that `Entity::behavior_mut` can give the concrete type.
	/// Implement it as `Some(self)` to allow that. The default is `None`.
	fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
		None
	}
}

pub struct Entity {
	id: EntityId,
	uuid: Uuid,
	entity_type: EntityType,
	pub(crate) instance: InstanceId,
	position: Vec3,
	yaw: f32,
	pitch: f32,
	head_yaw: f32,
	pub(crate) spawn_rotation: (f32, f32),
	pub(crate) per_viewer_facing: Option<PerViewerFacing>,
	velocity: Vec3,
	on_ground: bool,
	data: i32,
	/// The name and skin of a `player` entity (an NPC).
	profile: Option<Box<EntityProfile>>,
	/// The profile changed. The sync pass spawns the entity again for its viewers.
	pub(crate) profile_changed: bool,
	pub(crate) tracked: Tracked,
	pub(crate) behavior: Option<Box<dyn EntityBehavior>>,
	pub(crate) physics: Option<Box<Physics>>,
	/// The health of a living entity.
	pub(crate) health: Option<Health>,
	/// The entity takes only damage that bypasses invulnerability (for example `/kill` and the
	/// void), and mobs do not attack it.
	invulnerable: bool,
	/// The state of an item entity (see `new_item`).
	pub(crate) dropped: Option<Box<DroppedItem>>,
	attachments: Attachments,
	/// Data belonging to persistence callbacks that could not load it.
	saved_plugin_data: Option<Box<NbtCompound>>,
}

impl_attachments!(Entity);

impl Debug for Entity {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Entity")
			.field("id", &self.id)
			.field("network_id", &self.tracked.network_id)
			.field("type", &self.entity_type)
			.field("instance", &self.instance)
			.field("position", &self.position)
			.finish_non_exhaustive()
	}
}

impl Entity {
	/// A new entity. It is not in the game until `GameContext::spawn_entity`.
	pub fn new(entity_type: EntityType, position: Vec3) -> Self {
		let health = entity_type.max_health().map(Health::new);
		let mut tracked = Tracked::new(DEFAULT_VIEW_DISTANCE);
		if let Some(h) = &health {
			// The client default is 1.
			tracked.metadata.set(meta::index::HEALTH, meta::MetadataValue::Float(h.current()));
		}
		Self {
			id: EntityId::default(),
			uuid: Uuid::new_v4(),
			entity_type,
			instance: InstanceId::default(),
			position,
			yaw: 0.0,
			pitch: 0.0,
			head_yaw: 0.0,
			spawn_rotation: (0.0, 0.0),
			per_viewer_facing: None,
			velocity: Vec3::default(),
			on_ground: false,
			data: 0,
			profile: None,
			profile_changed: false,
			tracked,
			behavior: None,
			physics: None,
			health,
			invulnerable: false,
			dropped: None,
			attachments: Attachments::new(),
			saved_plugin_data: None,
		}
	}

	/// A new item entity with the vanilla item physics. It despawns after its lifetime, and
	/// players can pick it up. See `GameContext::spawn_item`.
	pub fn new_item(position: Vec3, item: impl Into<DroppedItem>) -> Self {
		static ITEM_TYPE: LazyLock<EntityType> = LazyLock::new(|| EntityType::from_name("minecraft:item").expect("the registry has the item"));
		let item = item.into();
		let mut entity = Self::new(*ITEM_TYPE, position).with_physics(Physics::for_type(*ITEM_TYPE));
		entity.tracked.metadata.set(item::ITEM_INDEX, item::render_stack(&item.stack));
		entity.dropped = Some(Box::new(item));
		entity
	}

	/// The state of an item entity. `None` for other entities.
	pub fn dropped_item(&self) -> Option<&DroppedItem> {
		self.dropped.as_deref()
	}

	/// Change the pickup delay, the lifetime or the age of an item entity. To change the items,
	/// use `set_item_stack`.
	pub fn dropped_item_mut(&mut self) -> Option<&mut DroppedItem> {
		self.dropped.as_deref_mut()
	}

	/// Change the items of an item entity. The viewers see them at the end of the tick. Returns
	/// false if this is not an item entity (see `new_item`).
	pub fn set_item_stack(&mut self, stack: ItemStack) -> bool {
		let Some(dropped) = self.dropped.as_deref_mut() else { return false };
		self.tracked.metadata.set(item::ITEM_INDEX, item::render_stack(&stack));
		dropped.stack = stack;
		true
	}

	/// Give the entity physics: gravity, drag, block collision, step-up and push. Use
	/// `Physics::for_type(ty)` for the vanilla values of the type.
	///
	/// ```ignore
	/// let ty = EntityType::from_name("zombie").unwrap();
	/// ctx.spawn_entity(instance, Entity::new(ty, position).with_physics(Physics::for_type(ty)));
	/// ```
	pub fn with_physics(mut self, physics: Physics) -> Self {
		self.physics = Some(Box::new(physics));
		self
	}

	/// The physics state. `None` if the entity has no physics.
	pub fn physics(&self) -> Option<&Physics> {
		self.physics.as_deref()
	}

	pub fn physics_mut(&mut self) -> Option<&mut Physics> {
		self.physics.as_deref_mut()
	}

	/// Add or remove the physics of the entity.
	pub fn set_physics(&mut self, physics: Option<Physics>) {
		self.physics = physics.map(Box::new);
	}

	/// The bounding box of the entity at its position. An entity with no physics gets the
	/// vanilla size of its type.
	pub fn bounding_box(&self) -> Aabb {
		match &self.physics {
			Some(p) => p.bounding_box(self.position),
			None => {
				let (width, height) = self.entity_type.size();
				Aabb::of_entity(self.position, width, height)
			}
		}
	}

	/// The health of a living entity. `None` for a type that is not living.
	pub fn health(&self) -> Option<&Health> {
		self.health.as_ref()
	}

	/// Change the health with no events. The viewers get the new health at the end of the tick.
	pub fn health_mut(&mut self) -> Option<&mut Health> {
		self.health.as_mut()
	}

	/// Set the max health and the health of a living entity. It does nothing for a type that is
	/// not living.
	pub fn with_max_health(mut self, max: f32) -> Self {
		if let Some(h) = &mut self.health {
			h.set_max(max);
			h.set(max);
		}
		self
	}

	/// See `set_invulnerable`.
	pub fn with_invulnerable(mut self, invulnerable: bool) -> Self {
		self.invulnerable = invulnerable;
		self
	}

	/// True if the entity takes only damage that bypasses invulnerability.
	pub fn is_invulnerable(&self) -> bool {
		self.invulnerable
	}

	/// An invulnerable entity takes only damage that bypasses invulnerability (for example
	/// `/kill` and the void), and `ai::is_attackable` is false for it, so mobs do not attack it.
	/// Use it for NPCs.
	pub fn set_invulnerable(&mut self, invulnerable: bool) {
		self.invulnerable = invulnerable;
	}

	/// True after the death of the entity. The server removes it `damage::DEATH_DURATION` ticks
	/// after the death.
	pub fn is_dead(&self) -> bool {
		self.health.as_ref().is_some_and(Health::is_dead)
	}

	pub fn with_behavior(mut self, behavior: impl EntityBehavior) -> Self {
		self.set_behavior(behavior);
		self
	}

	pub fn set_behavior(&mut self, behavior: impl EntityBehavior) {
		self.behavior = Some(Box::new(behavior));
	}

	/// The look direction. The head looks the same way.
	pub fn with_rotation(mut self, yaw: f32, pitch: f32) -> Self {
		self.yaw = yaw;
		self.pitch = pitch;
		self.head_yaw = yaw;
		self
	}

	/// The NPC should always look at each player independently (client side viewing). When the viewer is out of range,
	/// it shows the NPC looking at the nearest other player.
	pub fn with_per_viewer_facing(mut self, facing: PerViewerFacing) -> Self {
		self.per_viewer_facing = Some(facing);
		self
	}

	pub fn with_uuid(mut self, uuid: Uuid) -> Self {
		self.uuid = uuid;
		self
	}

	/// The "data" value of Spawn Entity. Some types use it (for example, the block state of a
	/// falling block). See <https://minecraft.wiki/w/Java_Edition_protocol/Object_data>.
	pub fn with_data(mut self, data: i32) -> Self {
		self.data = data;
		self
	}

	/// The name and skin of an entity of the `player` type (an NPC). It also shows all skin
	/// parts (hat, jacket, sleeves). Other entity types do not use a profile.
	///
	/// ```ignore
	/// let npc = Entity::new(EntityType::player(), position)
	///     .with_profile(EntityProfile::new("Guide").with_skin(skin));
	/// ctx.spawn_entity(instance, npc);
	/// ```
	pub fn with_profile(mut self, profile: EntityProfile) -> Self {
		self.tracked.metadata.set(meta::index::SKIN_PARTS, meta::MetadataValue::Byte(0x7F));
		self.profile = Some(Box::new(profile));
		self
	}

	pub fn profile(&self) -> Option<&EntityProfile> {
		self.profile.as_deref()
	}

	/// Change the profile. The viewers get the entity again with the new name and skin at the
	/// end of the tick.
	pub fn set_profile(&mut self, profile: Option<EntityProfile>) {
		self.profile = profile.map(Box::new);
		self.profile_changed = true;
	}

	/// The skin of a `player` entity.
	pub fn skin(&self) -> Option<Skin> {
		self.profile.as_ref().and_then(|p| p.skin())
	}

	/// Change the skin of a `player` entity. If the entity has no profile, it gets one with an
	/// empty name. The viewers see the new skin at the end of the tick.
	pub fn set_skin(&mut self, skin: Option<Skin>) {
		let profile = self.profile.get_or_insert_with(|| Box::new(EntityProfile::new("")));
		set_skin_property(&mut profile.properties, skin.as_ref());
		self.profile_changed = true;
	}

	/// See `set_view_distance`.
	pub fn with_view_distance(mut self, chunks: i32) -> Self {
		self.tracked.view_distance = chunks.max(0);
		self
	}

	pub fn id(&self) -> EntityId {
		self.id
	}

	/// The entity ID of the protocol (the ID that packets use).
	pub fn network_id(&self) -> i32 {
		self.tracked.network_id
	}

	pub fn uuid(&self) -> Uuid {
		self.uuid
	}

	pub fn entity_type(&self) -> EntityType {
		self.entity_type
	}

	pub fn instance(&self) -> InstanceId {
		self.instance
	}

	pub fn position(&self) -> Vec3 {
		self.position
	}

	pub fn yaw(&self) -> f32 {
		self.yaw
	}

	pub fn pitch(&self) -> f32 {
		self.pitch
	}

	pub fn head_yaw(&self) -> f32 {
		self.head_yaw
	}

	pub fn velocity(&self) -> Vec3 {
		self.velocity
	}

	pub fn on_ground(&self) -> bool {
		self.on_ground
	}

	/// Move the entity. The viewers see a smooth move. For a move of more than 8 blocks, the
	/// sync pass sends the full position.
	pub fn set_position(&mut self, position: Vec3) {
		self.tracked.position_changed |= position.is_finite() && self.position != position;
		self.set_physics_position(position);
	}

	pub(crate) fn set_physics_position(&mut self, position: Vec3) {
		if position.is_finite() {
			self.position = position;
		}
	}

	/// Move the entity and set the look direction. The viewers get the full position, with no
	/// smooth move.
	pub fn teleport(&mut self, position: Vec3, yaw: f32, pitch: f32) {
		if position.is_finite() {
			self.position = position;
			self.set_rotation(yaw, pitch);
			self.head_yaw = yaw;
			self.tracked.force_sync = true;
			if let Some(physics) = &mut self.physics {
				physics.set_fall_distance(0.0);
			}
		}
	}

	/// The look direction of the body. The head does not change (see `set_head_yaw`).
	pub fn set_rotation(&mut self, yaw: f32, pitch: f32) {
		if yaw.is_finite() && pitch.is_finite() {
			self.yaw = yaw;
			self.pitch = pitch.clamp(-90.0, 90.0);
		}
	}

	pub fn set_head_yaw(&mut self, yaw: f32) {
		if yaw.is_finite() {
			self.head_yaw = yaw;
		}
	}

	pub fn set_on_ground(&mut self, on_ground: bool) {
		self.on_ground = on_ground;
	}

	/// Set the velocity in blocks for each tick, and send it to the viewers. An entity with
	/// physics moves with this velocity. For an entity with no physics, the server position does
	/// not change: only the client moves some types (for example, items and arrows).
	pub fn set_velocity(&mut self, velocity: Vec3) {
		if velocity.is_finite() {
			self.velocity = velocity;
			self.tracked.velocity = Some(velocity);
		}
	}

	/// Add an impulse to the velocity (for example knockback or an explosion), and send the new
	/// velocity to the viewers.
	pub fn push(&mut self, impulse: Vec3) {
		let v = self.velocity;
		self.set_velocity(Vec3::new(v.x + impulse.x, v.y + impulse.y, v.z + impulse.z));
	}

	/// Change the velocity with no packet to the viewers (the physics step uses it).
	pub(crate) fn set_velocity_silent(&mut self, velocity: Vec3) {
		self.velocity = velocity;
	}

	pub fn metadata(&self) -> &Metadata {
		&self.tracked.metadata
	}

	/// Change the metadata. The viewers get the changed values at the end of the tick.
	pub fn metadata_mut(&mut self) -> &mut Metadata {
		&mut self.tracked.metadata
	}

	pub fn equipment(&self) -> &Equipment {
		&self.tracked.equipment
	}

	pub fn set_equipment(&mut self, slot: EquipmentSlot, item: Option<ItemStack>) {
		self.tracked.equipment.set(slot, item);
	}

	/// Play an animation for the viewers.
	pub fn play_animation(&mut self, animation: Animation) {
		self.tracked.animations.push(animation);
	}

	/// Send an entity event (the "entity status", for example 18 for the hearts of an animal in
	/// love) to the viewers. The meaning of each status depends on the entity type.
	pub fn send_status(&mut self, status: sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum) {
		let packet = Packet::EntityEvent(sandstone::protocol::packets::EntityEventPacket::new(self.tracked.network_id, status));
		self.tracked.events.push(packet);
	}

	/// Swing an arm for the viewers.
	pub fn swing(&mut self, hand: Hand) {
		self.tracked.swings.push(hand);
	}

	/// The entities that ride this entity. Use `GameContext::mount` to change them.
	pub fn passengers(&self) -> &[EntityRef] {
		&self.tracked.passengers
	}

	/// The entity that this entity rides.
	pub fn vehicle(&self) -> Option<EntityRef> {
		self.tracked.vehicle
	}

	/// The distance in chunks at which players can see this entity. The server view distance
	/// limits it.
	pub fn view_distance(&self) -> i32 {
		self.tracked.view_distance
	}

	pub fn set_view_distance(&mut self, chunks: i32) {
		self.tracked.view_distance = chunks.max(0);
	}

	/// The "data" value of Spawn Entity (see `with_data`).
	pub fn spawn_data(&self) -> i32 {
		self.data
	}

	pub fn has_behavior(&self) -> bool {
		self.behavior.is_some()
	}

	pub fn behavior<T: EntityBehavior>(&self) -> Option<&T> {
		self.behavior.as_ref()?.as_any()?.downcast_ref::<T>()
	}

	/// The behavior as its concrete type, if it is a `T` and it implements
	/// `EntityBehavior::as_any_mut`. `None` while the behavior runs (the game loop takes it out
	/// of the entity).
	pub fn behavior_mut<T: EntityBehavior>(&mut self) -> Option<&mut T> {
		self.behavior.as_mut()?.as_any_mut()?.downcast_mut::<T>()
	}

	/// Give the entity AI (see `ai::AiBehavior`). An entity with no physics gets the vanilla
	/// physics of its type, because the move control walks with physics.
	///
	/// ```ignore
	/// let ty = EntityType::from_name("zombie").unwrap();
	/// let ai = AiBehavior::new(ty).goal(1, MeleeAttack::new(1.0, 3.0)).goal(7, RandomStroll::new(1.0)).target_goal(2, NearestAttackableTarget::players());
	/// ctx.spawn_entity(instance, Entity::new(ty, position).with_ai(ai));
	/// ```
	pub fn with_ai(mut self, ai: ai::AiBehavior) -> Self {
		if self.physics.is_none() {
			self.physics = Some(Box::new(Physics::for_type(self.entity_type)));
		}
		self.behavior = Some(Box::new(ai));
		self
	}

	/// The AI of the entity, if its behavior is an `ai::AiBehavior` (see `behavior_mut`).
	pub fn ai_mut(&mut self) -> Option<&mut ai::AiBehavior> {
		self.behavior_mut()
	}
}

/// All entities of the server, in all instances.
#[derive(Default)]
pub struct Entities {
	map: SlotMap<EntityId, Entity>,
	by_network_id: HashMap<i32, EntityId>,
}

impl Entities {
	pub fn get(&self, id: EntityId) -> Option<&Entity> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
		self.map.get_mut(id)
	}

	/// Mutable references to two or more different entities at the same time. Returns `None` if
	/// an entity does not exist or if an ID is in the list two times.
	pub fn get_disjoint_mut<const N: usize>(&mut self, ids: [EntityId; N]) -> Option<[&mut Entity; N]> {
		self.map.get_disjoint_mut(ids)
	}

	/// The entity with this protocol entity ID.
	pub fn by_network_id(&self, network_id: i32) -> Option<EntityId> {
		self.by_network_id.get(&network_id).copied()
	}

	pub fn contains(&self, id: EntityId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (EntityId, &Entity)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (EntityId, &mut Entity)> {
		self.map.iter_mut()
	}

	/// The entities in one instance.
	pub fn in_instance(&self, instance: InstanceId) -> impl Iterator<Item = (EntityId, &Entity)> {
		self.map.iter().filter(move |(_, e)| e.instance == instance)
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	pub(crate) fn insert(&mut self, mut entity: Entity, instance: InstanceId, network_id: i32) -> EntityId {
		entity.instance = instance;
		entity.spawn_rotation = (entity.yaw, entity.pitch);
		entity.tracked.network_id = network_id;
		let id = self.map.insert_with_key(|id| {
			entity.id = id;
			entity
		});
		self.by_network_id.insert(network_id, id);
		id
	}

	pub(crate) fn remove(&mut self, id: EntityId) -> Option<Entity> {
		let entity = self.map.remove(id)?;
		self.by_network_id.remove(&entity.tracked.network_id);
		Some(entity)
	}

	pub(crate) fn ids(&self) -> Vec<EntityId> {
		self.map.keys().collect()
	}
}

/// The players and entities of one instance, in buckets of one chunk, for queries near a
/// position. The sync pass updates it at the end of each tick, and a spawn adds the entity at
/// once.
#[derive(Debug, Default)]
pub struct SpatialGrid {
	cells: HashMap<ChunkPos, Vec<EntityRef>>,
}

impl SpatialGrid {
	/// The players and entities in a chunk.
	pub fn in_chunk(&self, pos: ChunkPos) -> &[EntityRef] {
		self.cells.get(&pos).map_or(&[], |v| v.as_slice())
	}

	/// The players and entities in the chunks at most `radius` chunks from `center`.
	pub fn near(&self, center: ChunkPos, radius: i32) -> impl Iterator<Item = EntityRef> + '_ {
		(-radius..=radius).flat_map(move |dx| (-radius..=radius).flat_map(move |dz| self.in_chunk(ChunkPos::new(center.x + dx, center.z + dz)).iter().copied()))
	}

	pub(crate) fn insert(&mut self, pos: ChunkPos, entity: EntityRef) {
		self.cells.entry(pos).or_default().push(entity);
	}

	pub(crate) fn remove(&mut self, pos: ChunkPos, entity: EntityRef) {
		if let Some(cell) = self.cells.get_mut(&pos) {
			if let Some(i) = cell.iter().position(|e| *e == entity) {
				cell.swap_remove(i);
			}
			if cell.is_empty() {
				self.cells.remove(&pos);
			}
		}
	}

	pub fn len(&self) -> usize {
		self.cells.values().map(Vec::len).sum()
	}

	pub fn is_empty(&self) -> bool {
		self.cells.is_empty()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn entity_types_by_name() {
		let zombie = EntityType::from_name("zombie").unwrap();
		assert_eq!(EntityType::from_name("minecraft:zombie"), Some(zombie));
		assert_eq!(zombie.name(), "minecraft:zombie");
		assert_eq!(EntityType::player().name(), "minecraft:player");
		assert_eq!(EntityType::from_name("minecraft:nothing"), None);
		assert_eq!(EntityType::from_id(-1), None);
	}

	#[test]
	fn equipment_changes() {
		let mut e = Equipment::default();
		assert!(e.full().is_none());
		e.set(EquipmentSlot::Head, ItemStack::of("iron_helmet"));
		e.set(EquipmentSlot::MainHand, ItemStack::of("stone"));
		let changes = e.take_changes().unwrap();
		assert_eq!(changes.entries.len(), 2);
		assert!(e.take_changes().is_none());
		e.set(EquipmentSlot::Head, None);
		let changes = e.take_changes().unwrap();
		assert_eq!(changes.entries[0].item.item_count.0, 0, "an empty slot is a change too");
		assert_eq!(e.full().unwrap().entries.len(), 1);
	}

	#[test]
	fn grid_buckets() {
		let mut grid = SpatialGrid::default();
		let a = EntityRef::Entity(EntityId::default());
		grid.insert(ChunkPos::new(0, 0), a);
		grid.insert(ChunkPos::new(3, 0), a);
		assert_eq!(grid.near(ChunkPos::new(1, 0), 1).count(), 1);
		assert_eq!(grid.near(ChunkPos::new(1, 0), 2).count(), 2);
		grid.remove(ChunkPos::new(0, 0), a);
		assert_eq!(grid.len(), 1);
	}
}
