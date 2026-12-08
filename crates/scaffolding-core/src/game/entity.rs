//! Entities and visibility in the game loop: spawn, remove, mount, the entity behaviors, the
//! player list (Player Info), the entity packets from clients, and the sync pass at the end of
//! the tick that shows each player the players and entities near it.

use crate::entity::ai::{distance_sq, eye_height, yaw_of};
use crate::entity::storage::DormantEntity;
use crate::entity::track::{Placement, SpawnInfo, Updates, prediction_interval, push_movement, spawn_packets, take_predicted_updates, take_shared_updates, take_updates};
use crate::entity::{Entity, EntityId, EntityRef, EntityType, PerViewerFacing, SentState, Tracked};
use crate::event::{EntityEnterView, EntityLeaveView, Event, PlayerAttackEntity, PlayerInteractEntity, PlayerSwing, PlayerToggleSneak, PlayerToggleSprint};
use crate::game::GameContext;
use crate::instance::chunk::ChunkPos;
use crate::instance::{ChunkEntityLoad, InstanceId, chunk_coord};
use crate::player::{Hand, Player, PlayerId, Vec3};
use log::debug;
use sandstone::protocol::game::player::player_action::{AddPlayerData, EnumSet, PlayerAction, PlayerInfoEntry, PlayerInfoUpdateData};
use sandstone::protocol::packets::packet_parts::{InteractHand, PlayerCommandAction, PlayerInputFlags, ProtocolPropertyElement};
use sandstone::protocol::packets::{BundleDelimiterPacket, Packet, PlayerInfoRemovePacket, PlayerInfoUpdatePacket, RemoveEntitiesPacket, SetPassengersPacket};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::ui::tablist::{INFO_ADD, INFO_DISPLAY_NAME, INFO_GAME_MODE, INFO_LATENCY, INFO_LISTED, INFO_ORDER};

const INFO_ALL: u8 = INFO_ADD | INFO_GAME_MODE | INFO_LISTED | INFO_LATENCY | INFO_DISPLAY_NAME | INFO_ORDER;
/// The actions of the player list entry of an NPC.
const INFO_NPC: u8 = INFO_ADD | INFO_LISTED;

/// The maximum distance from the eyes of a player to an entity that it can click. Vanilla uses
/// the entity interaction range (3 blocks, 5 in creative mode) to the hitbox, so this is more.
const MAX_INTERACT_DISTANCE: f64 = 8.0;

fn chunk_of(position: Vec3) -> ChunkPos {
	ChunkPos::new(chunk_coord(position.x), chunk_coord(position.z))
}

fn player_placement(p: &Player) -> Placement {
	Placement {
		position: p.position,
		yaw: p.yaw,
		pitch: p.pitch,
		head_yaw: p.yaw,
		on_ground: p.on_ground,
	}
}

fn entity_placement(e: &Entity) -> Placement {
	Placement {
		position: e.position(),
		yaw: e.yaw(),
		pitch: e.pitch(),
		head_yaw: e.head_yaw(),
		on_ground: e.on_ground(),
	}
}

fn viewer_placement(entity: &Entity, viewer: &Player, facing: PerViewerFacing) -> Placement {
	let mut placement = entity_placement(entity);
	let (mut yaw, mut pitch) = facing.snapback.unwrap_or(entity.spawn_rotation);
	if facing.range > 0.0 && distance_sq(placement.position, viewer.position) <= facing.range * facing.range {
		let eye = viewer.eye_position();
		let dx = eye.x - placement.position.x;
		let dy = eye.y - (placement.position.y + eye_height(entity.entity_type()));
		let dz = eye.z - placement.position.z;
		let horizontal = dx.hypot(dz);
		if horizontal > 1.0e-5 {
			yaw = yaw_of(dx, dz);
		}
		if horizontal > 1.0e-5 || dy.abs() > 1.0e-5 {
			pitch = -dy.atan2(horizontal).to_degrees() as f32;
		}
	}
	placement.yaw = yaw;
	placement.pitch = pitch;
	placement.head_yaw = yaw;
	placement
}

/// What the sync pass needs to know about each player and entity, so that it can read them
/// while it changes the viewers.
struct Target {
	network_id: i32,
	instance: InstanceId,
	chunk: ChunkPos,
	view_distance: i32,
	vehicle: Option<EntityRef>,
	has_passengers: bool,
	per_viewer_sync: Option<bool>,
}

impl GameContext {
	pub(crate) fn allocate_network_id(&mut self) -> i32 {
		// The client treats entity ID 0 as "not assigned", so the IDs start at 1. Like vanilla, an
		// ID is never used again.
		self.next_network_id += 1;
		self.next_network_id
	}

	/// Put an entity in an instance. The players near it see it at the end of the tick. Returns
	/// `None` if the instance does not exist.
	pub fn spawn_entity(&mut self, instance: InstanceId, entity: Entity) -> Option<EntityId> {
		if !self.instances.contains(instance) {
			return None;
		}
		let network_id = self.allocate_network_id();
		let id = self.entities.insert(entity, instance, network_id);
		let entity = self.entities.get_mut(id).expect("just added");
		let chunk = chunk_of(entity.position());
		entity.tracked.grid = Some((instance, chunk));
		self.instances.get_mut(instance).expect("checked").entity_grid.insert(chunk, id.into());
		Some(id)
	}

	/// Spawn the entities of the chunks that the generators made since the last call, and fire
	/// `GeneratedEntitySpawn` for each one.
	pub(crate) fn spawn_generated_entities(&mut self) {
		let mut spawned = Vec::new();
		let ids: Vec<InstanceId> = self.instances.iter().map(|(id, _)| id).collect();
		for instance in ids {
			let Some(pending) = self.instances.get_mut(instance).map(|i| i.take_generated_entities()) else {
				continue;
			};
			for (chunk, entities) in pending {
				for generated in entities {
					let entity = Entity::new(generated.kind, generated.position).with_rotation(generated.yaw, generated.pitch);
					if let Some(id) = self.spawn_entity(instance, entity) {
						spawned.push(crate::event::GeneratedEntitySpawn {
							entity: id,
							instance,
							chunk,
							data: generated.data,
						});
					}
				}
			}
		}
		for mut event in spawned {
			self.fire(&mut event);
		}
	}

	/// Bring back the entities of newly loaded chunks before ticking or sending them to clients.
	pub(super) fn restore_chunk_entities(&mut self) {
		let loads: Vec<_> = self
			.instances
			.iter_mut()
			.filter_map(|(id, world)| {
				let chunks = world.take_entity_loads();
				(!chunks.is_empty()).then_some((id, chunks))
			})
			.collect();
		for (instance, chunks) in loads {
			let mut active: HashMap<Uuid, EntityId> = self.entities.in_instance(instance).map(|(id, entity)| (entity.uuid(), id)).collect();
			let mut mounts = Vec::new();
			for ChunkEntityLoad {
				pos,
				mut dormant,
				saved,
			} in chunks
			{
				let in_memory: HashSet<_> = dormant.iter().map(|record| record.entity.uuid()).collect();
				for nbt in saved {
					if nbt.get_string("uuid").and_then(|uuid| uuid.parse().ok()).is_some_and(|uuid| in_memory.contains(&uuid)) {
						continue;
					}
					match Entity::from_chunk_snapshot(&nbt, &self.saved_attachments, &self.entity_persistence) {
						Ok(record) if chunk_of(record.entity.position()) == pos => dormant.push(record),
						Ok(_) => log::warn!("Saved entity has a position outside its chunk {pos:?}"),
						Err(e) => log::warn!("Cannot restore an entity in chunk {pos:?}: {e:#}"),
					}
				}
				for DormantEntity {
					mut entity,
					vehicle,
				} in dormant
				{
					let uuid = entity.uuid();
					if active.contains_key(&uuid) {
						continue;
					}
					let spawn_rotation = entity.spawn_rotation;
					entity.reset_tracking();
					if let Some(id) = self.spawn_entity(instance, entity) {
						if let Some(entity) = self.entities.get_mut(id) {
							entity.spawn_rotation = spawn_rotation;
						}
						active.insert(uuid, id);
						if let Some(vehicle) = vehicle {
							mounts.push((id, vehicle));
						}
					}
				}
			}
			for (id, vehicle) in mounts {
				if let Some(&vehicle) = active.get(&vehicle) {
					self.mount(vehicle, id);
				}
			}
		}
	}

	pub(super) fn entities_by_chunk(&self) -> HashMap<(InstanceId, ChunkPos), Vec<EntityId>> {
		let mut chunks: HashMap<_, Vec<_>> = HashMap::new();
		for (id, entity) in self.entities.iter() {
			chunks.entry((entity.instance(), chunk_of(entity.position()))).or_default().push(id);
		}
		chunks
	}

	fn saved_vehicle(&self, entity: &Entity, pos: ChunkPos) -> Option<Uuid> {
		let vehicle = self.entities.get(entity.vehicle()?.as_entity()?)?;
		(!vehicle.is_dead() && chunk_of(vehicle.position()) == pos).then(|| vehicle.uuid())
	}

	/// Update the entity snapshots in the same chunk copies used by the block saving pipeline.
	pub(super) fn snapshot_chunk_entities(&mut self, instance: InstanceId, pos: ChunkPos, ids: &[EntityId]) -> HashSet<EntityId> {
		let mut saved = HashSet::new();
		let Some(world) = self.instances.get(instance) else { return saved };
		if !world.can_save_entities() || !world.chunk(pos).is_some_and(|chunk| !chunk.save_blocked()) {
			return saved;
		}
		let mut snapshots = Vec::new();
		for &id in ids {
			let Some(entity) = self.entities.get(id).filter(|entity| !entity.is_dead()) else { continue };
			match entity.chunk_snapshot(&self.saved_attachments, &self.entity_persistence, self.saved_vehicle(entity, pos)) {
				Ok(snapshot) => {
					snapshots.push((entity.uuid(), snapshot));
					saved.insert(id);
				}
				Err(e) => log::warn!("Cannot save entity {} in chunk {pos:?}: {e:#}", entity.uuid()),
			}
		}
		snapshots.sort_unstable_by_key(|(uuid, _)| *uuid);
		if let Some(world) = self.instances.get_mut(instance) {
			world.update_saved_entities(pos, snapshots.into_iter().map(|(_, snapshot)| snapshot).collect());
		}
		saved
	}

	pub(super) fn hibernate_chunk_entities(&mut self, instance: InstanceId, pos: ChunkPos, ids: &[EntityId]) {
		let saved = self.snapshot_chunk_entities(instance, pos, ids);
		// Capture mounts before removing either side: removal dismounts both entities.
		let dormant: Vec<_> = ids
			.iter()
			.filter_map(|&id| {
				let entity = self.entities.get(id)?;
				let keep = !entity.is_dead() && (!saved.contains(&id) || entity.needs_runtime_state());
				Some((id, keep, self.saved_vehicle(entity, pos)))
			})
			.collect();
		for (id, keep, vehicle) in dormant {
			if let Some(entity) = self.remove_entity(id)
				&& keep
				&& let Some(world) = self.instances.get_mut(instance)
			{
				world.stash_entity(
					pos,
					DormantEntity {
						entity,
						vehicle,
					},
				);
			}
		}
	}

	/// Remove an entity. Its viewers remove it at the end of the tick. Its passengers get off.
	pub fn remove_entity(&mut self, id: EntityId) -> Option<Entity> {
		self.unmount_all(id.into());
		let entity = self.entities.remove(id)?;
		if let Some((instance, chunk)) = entity.tracked.grid
			&& let Some(instance) = self.instances.get_mut(instance)
		{
			instance.entity_grid.remove(chunk, id.into());
		}
		Some(entity)
	}

	/// Move an entity to a position in another instance (or the same instance). Its passengers
	/// get off. Returns false if the entity or the instance does not exist.
	pub fn transfer_entity(&mut self, id: EntityId, instance: InstanceId, position: Vec3) -> bool {
		if !self.instances.contains(instance) || !self.entities.contains(id) {
			return false;
		}
		self.unmount_all(id.into());
		let entity = self.entities.get_mut(id).expect("checked");
		entity.instance = instance;
		let (yaw, pitch) = (entity.yaw(), entity.pitch());
		entity.teleport(position, yaw, pitch);
		true
	}

	pub(crate) fn tracked(&self, target: EntityRef) -> Option<&Tracked> {
		match target {
			EntityRef::Player(id) => self.players.get(id).map(|p| &p.tracked),
			EntityRef::Entity(id) => self.entities.get(id).map(|e| &e.tracked),
		}
	}

	pub(crate) fn tracked_mut(&mut self, target: EntityRef) -> Option<&mut Tracked> {
		match target {
			EntityRef::Player(id) => self.players.get_mut(id).map(|p| &mut p.tracked),
			EntityRef::Entity(id) => self.entities.get_mut(id).map(|e| &mut e.tracked),
		}
	}

	/// The instance and the position of a player or an entity.
	pub fn position_of(&self, target: impl Into<EntityRef>) -> Option<(InstanceId, Vec3)> {
		match target.into() {
			EntityRef::Player(id) => self.players.get(id).map(|p| (p.instance, p.position)),
			EntityRef::Entity(id) => self.entities.get(id).map(|e| (e.instance, e.position())),
		}
	}

	/// The player or the entity with this protocol entity ID.
	pub fn by_network_id(&self, network_id: i32) -> Option<EntityRef> {
		if let Some(id) = self.entities.by_network_id(network_id) {
			return Some(id.into());
		}
		self.players.iter().find(|(_, p)| p.entity_id() == network_id).map(|(id, _)| id.into())
	}

	/// Put `passenger` on `vehicle`. If the passenger rides something already, it gets off
	/// first. Both must be in the same instance. Returns false if that is not possible.
	///
	/// The clients show the passenger on the vehicle. The core does not move the passenger
	/// with the vehicle and does not handle vehicle controls.
	pub fn mount(&mut self, vehicle: impl Into<EntityRef>, passenger: impl Into<EntityRef>) -> bool {
		let (vehicle, passenger) = (vehicle.into(), passenger.into());
		if vehicle == passenger {
			return false;
		}
		let (Some((a, _)), Some((b, _))) = (self.position_of(vehicle), self.position_of(passenger)) else {
			return false;
		};
		if a != b {
			return false;
		}
		// A vehicle must not ride its own passenger (directly or not).
		let mut next = Some(vehicle);
		while let Some(current) = next {
			if current == passenger {
				return false;
			}
			next = self.tracked(current).and_then(|t| t.vehicle);
		}
		self.dismount(passenger);
		let v = self.tracked_mut(vehicle).expect("checked");
		v.passengers.push(passenger);
		v.passengers_dirty = true;
		self.tracked_mut(passenger).expect("checked").vehicle = Some(vehicle);
		true
	}

	/// Take `passenger` off its vehicle. Returns false if it rides nothing.
	pub fn dismount(&mut self, passenger: impl Into<EntityRef>) -> bool {
		let passenger = passenger.into();
		let Some(vehicle) = self.tracked_mut(passenger).and_then(|t| t.vehicle.take()) else {
			return false;
		};
		if let Some(v) = self.tracked_mut(vehicle) {
			v.passengers.retain(|p| *p != passenger);
			v.passengers_dirty = true;
		}
		true
	}

	/// Take the target off its vehicle and take all its passengers off.
	pub(crate) fn unmount_all(&mut self, target: EntityRef) {
		self.dismount(target);
		let passengers = self.tracked_mut(target).map(|t| std::mem::take(&mut t.passengers)).unwrap_or_default();
		if !passengers.is_empty() {
			self.tracked_mut(target).expect("has passengers").passengers_dirty = true;
		}
		for p in passengers {
			if let Some(t) = self.tracked_mut(p) {
				t.vehicle = None;
			}
		}
	}

	/// Run `EntityBehavior::tick` of each entity with a behavior. Dead entities do nothing.
	pub(crate) fn tick_entities(&mut self) {
		for id in self.entities.ids() {
			let Some((mut behavior, entity_type)) = self.entities.get_mut(id).filter(|e| !e.is_dead()).and_then(|e| Some((e.behavior.take()?, e.entity_type()))) else {
				continue;
			};
			#[cfg(feature = "timings")]
			if self.timings.is_enabled() && self.timings.is_verbose() {
				let started = std::time::Instant::now();
				behavior.tick(self, id);
				self.timings.record_entity(entity_type.name(), started.elapsed());
				self.give_back_behavior(id, behavior);
				continue;
			}
			#[cfg(not(feature = "timings"))]
			let _ = entity_type;
			behavior.tick(self, id);
			self.give_back_behavior(id, behavior);
		}
	}

	fn give_back_behavior(&mut self, id: EntityId, behavior: Box<dyn crate::entity::EntityBehavior>) {
		if let Some(entity) = self.entities.get_mut(id)
			&& entity.behavior.is_none()
		{
			entity.behavior = Some(behavior);
		}
	}

	/// The Player Info Update entry of a player, with the actions in `mask`.
	fn info_entry(player: &Player) -> PlayerInfoEntry {
		PlayerInfoEntry {
			uuid: player.uuid,
			actions: PlayerAction {
				add_player: Some(AddPlayerData {
					name: player.name.clone(),
					properties: PrefixedArray::new(
						player
							.properties
							.iter()
							.map(|p| ProtocolPropertyElement {
								name: p.name.clone(),
								value: p.value.clone(),
								signature: PrefixedOptional::new(p.signature.clone()),
							})
							.collect(),
					),
				}),
				initialize_chat: None,
				update_game_mode: Some(VarInt(player.game_mode.id())),
				update_listed: Some(player.is_listed()),
				update_latency: Some(VarInt(player.shown_latency())),
				update_display_name: Some(PrefixedOptional::new(player.list_name().cloned())),
				update_list_priority: Some(VarInt(player.list_order())),
				update_hat: None,
			},
		}
	}

	/// The player list entry of a `player` entity (an NPC). The client shows a `player` entity
	/// only if it has an entry with the same UUID. Other entity types have no entry.
	fn npc_info_entry(entity: &Entity) -> Option<PlayerInfoEntry> {
		if entity.entity_type() != EntityType::player() {
			return None;
		}
		let (name, properties, listed) = match entity.profile() {
			Some(p) => (p.name.clone(), p.properties.as_slice(), p.listed),
			None => (String::new(), &[][..], false),
		};
		Some(PlayerInfoEntry {
			uuid: entity.uuid(),
			actions: PlayerAction {
				add_player: Some(AddPlayerData {
					name,
					properties: PrefixedArray::new(
						properties
							.iter()
							.map(|p| ProtocolPropertyElement {
								name: p.name.clone(),
								value: p.value.clone(),
								signature: PrefixedOptional::new(p.signature.clone()),
							})
							.collect(),
					),
				}),
				initialize_chat: None,
				update_game_mode: None,
				update_listed: Some(listed),
				update_latency: None,
				update_display_name: None,
				update_list_priority: None,
				update_hat: None,
			},
		})
	}

	/// Show the changed skins. The viewers of a changed player or NPC remove it now, so the sync
	/// pass spawns it again with the new player list entry. A changed player gets a new player
	/// list entry on all clients, and a Respawn on its own client.
	fn sync_skins(&mut self) {
		let npcs: Vec<EntityId> = self.entities.iter_mut().filter_map(|(id, e)| std::mem::take(&mut e.profile_changed).then_some(id)).collect();
		let players: Vec<PlayerId> = self.players.iter_mut().filter_map(|(id, p)| std::mem::take(&mut p.skin_changed).then_some(id)).collect();
		if npcs.is_empty() && players.is_empty() {
			return;
		}

		for (viewer_id, viewer) in self.players.iter_mut() {
			let mut entity_ids = Vec::new();
			let mut infos = Vec::new();
			for npc in &npcs {
				viewer.per_viewer_sent.remove(&EntityRef::Entity(*npc));
				if let Some(network_id) = viewer.visible.remove(&EntityRef::Entity(*npc)) {
					entity_ids.push(VarInt(network_id));
				}
				if let Some(uuid) = viewer.npc_infos.remove(npc) {
					infos.push(uuid);
				}
			}
			for player in players.iter().filter(|p| **p != viewer_id) {
				if let Some(network_id) = viewer.visible.remove(&EntityRef::Player(*player)) {
					entity_ids.push(VarInt(network_id));
				}
			}
			if !entity_ids.is_empty() {
				viewer.connection.send(Packet::RemoveEntities(RemoveEntitiesPacket::new(PrefixedArray::new(entity_ids))));
			}
			if !infos.is_empty() {
				viewer.connection.send(Packet::PlayerInfoRemove(PlayerInfoRemovePacket::new(PrefixedArray::new(infos))));
			}
		}

		for id in players {
			let Some(player) = self.players.get(id) else { continue };
			// The client keeps the first entry for a UUID, so remove the old entry first.
			let remove = Packet::PlayerInfoRemove(PlayerInfoRemovePacket::new(PrefixedArray::new(vec![player.uuid])));
			let add = Self::info_packet(INFO_ALL, vec![Self::info_entry(player)]);
			for other in self.players.values() {
				other.connection.send(remove.clone());
				other.connection.send(add.clone());
			}
			crate::game::join::respawn_in_place(self, id);
		}
	}

	fn info_packet(mask: u8, entries: Vec<PlayerInfoEntry>) -> Packet {
		Packet::PlayerInfoUpdate(PlayerInfoUpdatePacket::new(PlayerInfoUpdateData {
			actions: EnumSet::from_raw(mask),
			entries,
		}))
	}

	/// A new player gets the player list, and the other players get the new player. The client
	/// must have the Player Info of a player before it can show the player.
	pub(crate) fn send_player_info_join(&self, id: PlayerId) {
		let Some(new) = self.players.get(id) else { return };
		let all = self.players.values().map(Self::info_entry).collect();
		new.connection.send(Self::info_packet(INFO_ALL, all));
		let packet = Self::info_packet(INFO_ALL, vec![Self::info_entry(new)]);
		for other in self.players.values().filter(|p| p.id != id) {
			other.connection.send(packet.clone());
		}
	}

	/// Clean up after a player left: the other clients remove its entity and its player list
	/// entry now, its vehicle and its passengers lose it, and the grid forgets it.
	pub(crate) fn player_left_entities(&mut self, player: &mut Player) {
		let me = EntityRef::Player(player.id);
		if let Some(vehicle) = player.tracked.vehicle.take()
			&& let Some(v) = self.tracked_mut(vehicle)
		{
			v.passengers.retain(|p| *p != me);
			v.passengers_dirty = true;
		}
		for passenger in std::mem::take(&mut player.tracked.passengers) {
			if let Some(t) = self.tracked_mut(passenger) {
				t.vehicle = None;
			}
		}
		if let Some((instance, chunk)) = player.tracked.grid.take()
			&& let Some(instance) = self.instances.get_mut(instance)
		{
			instance.entity_grid.remove(chunk, me);
		}
		let remove = Packet::PlayerInfoRemove(PlayerInfoRemovePacket::new(PrefixedArray::new(vec![player.uuid])));
		for (_, other) in self.players.iter_mut() {
			if let Some(network_id) = other.visible.remove(&me) {
				other.connection.send(Packet::RemoveEntities(RemoveEntitiesPacket::new(PrefixedArray::new(vec![VarInt(network_id)]))));
			}
			other.connection.send(remove.clone());
		}
	}

	/// The viewers of a player or an entity remove it now. The sync pass shows it again at the
	/// end of the tick, with its current state (for example a player after a respawn).
	pub(crate) fn hide_from_viewers(&mut self, target: EntityRef) {
		for (_, viewer) in self.players.iter_mut() {
			viewer.per_viewer_sent.remove(&target);
			if let Some(network_id) = viewer.visible.remove(&target) {
				viewer.connection.send(Packet::RemoveEntities(RemoveEntitiesPacket::new(PrefixedArray::new(vec![VarInt(network_id)]))));
			}
		}
	}

	/// The client made a new level (Respawn), so it has no entities now.
	pub(crate) fn forget_visible(player: &mut Player) {
		player.visible.clear();
		player.per_viewer_sent.clear();
	}

	/// Send the changed player list values (game mode, latency, list name) to all players.
	fn sync_player_info(&mut self) {
		let changed: Vec<PlayerId> = self.players.iter().filter(|(_, p)| p.info_changes != 0).map(|(id, _)| id).collect();
		for id in changed {
			let player = self.players.get_mut(id).expect("from the map");
			let mask = std::mem::take(&mut player.info_changes);
			let packet = Self::info_packet(mask, vec![Self::info_entry(player)]);
			for other in self.players.values() {
				other.connection.send(packet.clone());
			}
		}
	}

	/// Move each player and entity to its chunk in the grid of its instance.
	fn update_grids(&mut self) {
		let GameContext {
			players,
			entities,
			instances,
			..
		} = self;
		let mut moves = Vec::new();
		for (id, p) in players.iter() {
			let now = (p.instance, chunk_of(p.position));
			if p.tracked.grid != Some(now) {
				moves.push((EntityRef::Player(id), p.tracked.grid, now));
			}
		}
		for (id, e) in entities.iter() {
			let now = (e.instance, chunk_of(e.position()));
			if e.tracked.grid != Some(now) {
				moves.push((EntityRef::Entity(id), e.tracked.grid, now));
			}
		}
		for (target, old, now) in moves {
			if let Some((instance, chunk)) = old
				&& let Some(instance) = instances.get_mut(instance)
			{
				instance.entity_grid.remove(chunk, target);
			}
			if let Some(instance) = instances.get_mut(now.0) {
				instance.entity_grid.insert(now.1, target);
			}
			let tracked = match target {
				EntityRef::Player(id) => &mut players.get_mut(id).expect("from the map").tracked,
				EntityRef::Entity(id) => &mut entities.get_mut(id).expect("from the map").tracked,
			};
			tracked.grid = Some(now);
		}
	}

	/// The SetPassengers packet of a vehicle, with the passengers that exist.
	fn passengers_packet(&self, vehicle: &Tracked) -> Packet {
		let ids = vehicle.passengers.iter().filter_map(|p| self.tracked(*p)).map(|t| VarInt(t.network_id)).collect();
		Packet::SetPassengers(SetPassengersPacket::new(VarInt(vehicle.network_id), PrefixedArray::new(ids)))
	}

	fn push_spawn(&self, target: EntityRef, viewer: &Player, out: &mut Vec<Packet>) -> Option<SentState> {
		match target {
			EntityRef::Player(id) => {
				let p = self.players.get(id)?;
				let info = SpawnInfo {
					uuid: p.uuid,
					type_id: EntityType::player().id(),
					data: 0,
					velocity: Vec3::default(),
				};
				spawn_packets(&p.tracked, &info, &player_placement(p), out);
				None
			}
			EntityRef::Entity(id) => {
				let e = self.entities.get(id)?;
				let info = SpawnInfo {
					uuid: e.uuid(),
					type_id: e.entity_type().id(),
					data: e.spawn_data(),
					velocity: e.velocity(),
				};
				let placement = e.per_viewer_facing.map_or_else(|| entity_placement(e), |facing| viewer_placement(e, viewer, facing));
				spawn_packets(&e.tracked, &info, &placement, out);
				e.per_viewer_facing.map(|_| placement.sent_state())
			}
		}
	}

	/// The sync pass at the end of the tick. For each player: remove the players and entities
	/// that it must not see now, send the changes of the ones that it sees, and spawn the new
	/// ones. Then fire `EntityLeaveView` and `EntityEnterView`.
	///
	/// A player sees a target in the same instance if the client has the chunk of the target
	/// and the target is at most `min(target view distance, server view distance)` chunks away
	/// (on each axis), and the player did not hide it.
	pub(crate) fn sync_entities(&mut self) {
		self.sync_health();
		self.sync_skins();
		self.sync_player_info();
		self.update_grids();
		let view_distance = self.config.view_distance;

		let mut updates: HashMap<EntityRef, Updates> = HashMap::new();
		let mut targets: HashMap<EntityRef, Target> = HashMap::with_capacity(self.players.len() + self.entities.len());
		let mut passengers_changed = Vec::new();
		for (id, p) in self.players.iter_mut() {
			let r = EntityRef::Player(id);
			let placement = player_placement(p);
			let u = take_updates(&mut p.tracked, &placement, true);
			if !u.viewers.is_empty() || !u.own.is_empty() {
				updates.insert(r, u);
			}
			if std::mem::take(&mut p.tracked.passengers_dirty) {
				passengers_changed.push(r);
			}
			targets.insert(r, target_of(&p.tracked, p.instance));
		}
		for (id, e) in self.entities.iter_mut() {
			let r = EntityRef::Entity(id);
			let mut target = target_of(&e.tracked, e.instance);
			let u = if e.per_viewer_facing.is_some() {
				target.per_viewer_sync = Some(e.tracked.force_sync);
				take_shared_updates(&mut e.tracked, false, Updates::default())
			} else if e.physics.is_some()
				&& e.tracked.vehicle.is_none()
				&& let Some(interval) = prediction_interval(e.entity_type())
			{
				let placement = entity_placement(e);
				let velocity = e.velocity();
				take_predicted_updates(&mut e.tracked, &placement, velocity, self.tick, interval)
			} else {
				let placement = entity_placement(e);
				take_updates(&mut e.tracked, &placement, false)
			};
			if !u.viewers.is_empty() {
				updates.insert(r, u);
			}
			if std::mem::take(&mut e.tracked.passengers_dirty) {
				passengers_changed.push(r);
			}
			targets.insert(r, target);
		}
		for r in passengers_changed {
			let packet = self.passengers_packet(self.tracked(r).expect("from the maps"));
			let u = updates.entry(r).or_default();
			u.viewers.push(packet.clone());
			// A player must know who rides it.
			if matches!(r, EntityRef::Player(_)) {
				u.own.push(packet);
			}
		}

		let want_enter = self.events.has_listeners::<EntityEnterView>();
		let want_leave = self.events.has_listeners::<EntityLeaveView>();
		let mut entered = Vec::new();
		let mut left = Vec::new();

		let viewers: Vec<PlayerId> = self.players.iter().map(|(id, _)| id).collect();
		for viewer_id in viewers {
			let viewer = self.players.get(viewer_id).expect("from the map");
			let me = EntityRef::Player(viewer_id);

			let mut desired: HashSet<EntityRef> = HashSet::new();
			if let (Some(view), Some(instance)) = (viewer.chunks.view(), self.instances.get(viewer.instance)) {
				let center = chunk_of(viewer.position);
				for candidate in instance.entity_grid.near(center, view.radius.min(view_distance)) {
					if candidate == me || viewer.is_hidden(candidate) {
						continue;
					}
					let Some(t) = targets.get(&candidate) else { continue };
					let range = t.view_distance.min(view_distance);
					if t.instance == viewer.instance && (t.chunk.x - center.x).abs() <= range && (t.chunk.z - center.z).abs() <= range && viewer.chunks.has(t.chunk) {
						desired.insert(candidate);
					}
				}
			}

			let mut out = Vec::new();
			let removed: Vec<(EntityRef, i32)> = viewer.visible.iter().filter(|(r, _)| !desired.contains(r)).map(|(r, id)| (*r, *id)).collect();
			// The player list entries of the NPCs that go (also NPCs that were removed).
			let removed_infos: Vec<(EntityId, Uuid)> = removed
				.iter()
				.filter_map(|(r, _)| match r {
					EntityRef::Entity(id) => viewer.npc_infos.get(id).map(|uuid| (*id, *uuid)),
					EntityRef::Player(_) => None,
				})
				.collect();
			if !removed.is_empty() {
				out.push(Packet::RemoveEntities(RemoveEntitiesPacket::new(PrefixedArray::new(
					removed.iter().map(|(_, id)| VarInt(*id)).collect(),
				))));
			}
			if !removed_infos.is_empty() {
				out.push(Packet::PlayerInfoRemove(PlayerInfoRemovePacket::new(PrefixedArray::new(
					removed_infos.iter().map(|(_, uuid)| *uuid).collect(),
				))));
			}
			let mut per_viewer_sent = Vec::new();
			for r in viewer.visible.keys().filter(|r| desired.contains(r)) {
				let target = &targets[r];
				if let Some(force_sync) = target.per_viewer_sync
					&& let EntityRef::Entity(id) = *r
					&& let Some(entity) = self.entities.get(id)
					&& let Some(facing) = entity.per_viewer_facing
				{
					let placement = viewer_placement(entity, viewer, facing);
					let now = placement.sent_state();
					let old = viewer.per_viewer_sent.get(r).copied();
					push_movement(&mut out, target.network_id, &placement, old.unwrap_or(now), now, force_sync || old.is_none());
					if old != Some(now) {
						per_viewer_sent.push((*r, now));
					}
				}
				if let Some(u) = updates.get(r) {
					out.extend(u.viewers.iter().cloned());
				}
			}
			let added: Vec<EntityRef> = desired.iter().filter(|r| !viewer.visible.contains_key(r)).copied().collect();
			let mut added_infos = Vec::new();
			for r in &added {
				// An NPC needs its player list entry first.
				if let EntityRef::Entity(id) = r
					&& !viewer.npc_infos.contains_key(id)
					&& let Some(entity) = self.entities.get(*id)
					&& let Some(entry) = Self::npc_info_entry(entity)
				{
					out.push(Self::info_packet(INFO_NPC, vec![entry]));
					added_infos.push((*id, entity.uuid()));
				}
				// A bundle, so the client shows the entity with all its data at once.
				out.push(Packet::BundleDelimiter(BundleDelimiterPacket::new()));
				if let Some(sent) = self.push_spawn(*r, viewer, &mut out) {
					per_viewer_sent.push((*r, sent));
				}
				out.push(Packet::BundleDelimiter(BundleDelimiterPacket::new()));
			}
			// Passengers: the new vehicles, and the vehicles of the new passengers.
			let added_set: HashSet<EntityRef> = added.iter().copied().collect();
			let mut vehicles: Vec<EntityRef> = Vec::new();
			for r in &added {
				let t = &targets[r];
				if t.has_passengers && !vehicles.contains(r) {
					vehicles.push(*r);
				}
				if let Some(v) = t.vehicle
					&& (desired.contains(&v) || v == me)
					&& !added_set.contains(&v)
					&& !vehicles.contains(&v)
				{
					vehicles.push(v);
				}
			}
			for v in vehicles {
				if let Some(t) = self.tracked(v) {
					out.push(self.passengers_packet(t));
				}
			}
			if let Some(u) = updates.get(&me) {
				out.extend(u.own.iter().cloned());
			}

			let viewer = self.players.get_mut(viewer_id).expect("from the map");
			for packet in out {
				viewer.connection.send(packet);
			}
			for (r, _) in &removed {
				viewer.visible.remove(r);
				viewer.per_viewer_sent.remove(r);
			}
			viewer.per_viewer_sent.extend(per_viewer_sent);
			for (id, _) in &removed_infos {
				viewer.npc_infos.remove(id);
			}
			viewer.npc_infos.extend(added_infos);
			for r in &added {
				viewer.visible.insert(*r, targets[r].network_id);
			}
			let instance = viewer.instance;
			if want_leave {
				left.extend(removed.into_iter().map(|(target, _)| EntityLeaveView {
					viewer: viewer_id,
					target,
					instance,
				}));
			}
			if want_enter {
				entered.extend(added.into_iter().map(|target| EntityEnterView {
					viewer: viewer_id,
					target,
					instance,
				}));
			}
		}

		for mut event in left {
			self.fire(&mut event);
		}
		for mut event in entered {
			self.fire(&mut event);
		}
	}

	/// The player that a packet names by its protocol entity ID, if the player can click it.
	fn clicked_target(&self, player: PlayerId, network_id: i32) -> Option<EntityRef> {
		let p = self.players.get(player)?;
		let target = *p.visible.iter().find(|(_, id)| **id == network_id)?.0;
		let (_, position) = self.position_of(target)?;
		let eye = p.eye_position();
		let (dx, dy, dz) = (position.x - eye.x, position.y - eye.y, position.z - eye.z);
		(dx * dx + dy * dy + dz * dz <= MAX_INTERACT_DISTANCE * MAX_INTERACT_DISTANCE).then_some(target)
	}

	pub(crate) fn handle_interact(&mut self, player: PlayerId, instance: InstanceId, network_id: i32, hand: InteractHand, offset: Vec3, sneaking: bool) {
		let Some(target) = self.clicked_target(player, network_id) else {
			debug!("Interact with entity {network_id} that the player cannot click");
			return;
		};
		let hand = match hand {
			InteractHand::Main => Hand::Main,
			InteractHand::OffHand => Hand::Off,
		};
		let mut event = PlayerInteractEntity::new(player, instance, target, hand, offset, sneaking);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}
		if let EntityRef::Entity(id) = target
			&& let Some(mut behavior) = self.entities.get_mut(id).and_then(|e| e.behavior.take())
		{
			behavior.interact(self, id, player, hand);
			self.give_back_behavior(id, behavior);
		}
	}

	pub(crate) fn handle_attack(&mut self, player: PlayerId, instance: InstanceId, network_id: i32) {
		let Some(target) = self.clicked_target(player, network_id) else {
			debug!("Attack on entity {network_id} that the player cannot click");
			return;
		};
		let mut event = PlayerAttackEntity::new(player, instance, target);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}
		if let EntityRef::Entity(id) = target
			&& let Some(mut behavior) = self.entities.get_mut(id).and_then(|e| e.behavior.take())
		{
			behavior.attack(self, id, player);
			self.give_back_behavior(id, behavior);
		}
	}

	pub(crate) fn handle_swing(&mut self, player: PlayerId, instance: InstanceId, hand: Hand) {
		let mut event = PlayerSwing::new(player, instance, hand);
		self.fire(&mut event);
		if !event.is_cancelled()
			&& let Some(p) = self.players.get_mut(player)
		{
			p.swing(hand);
		}
	}

	pub(crate) fn handle_player_command(&mut self, player: PlayerId, instance: InstanceId, action: PlayerCommandAction) {
		let sprinting = match action {
			PlayerCommandAction::StartSprinting => true,
			PlayerCommandAction::StopSprinting => false,
			_ => return,
		};
		let Some(p) = self.players.get_mut(player) else { return };
		if p.is_sprinting() == sprinting {
			return;
		}
		p.set_sprinting(sprinting);
		self.fire(&mut PlayerToggleSprint {
			player,
			instance,
			sprinting,
		});
	}

	pub(crate) fn handle_player_input(&mut self, player: PlayerId, instance: InstanceId, flags: PlayerInputFlags) {
		let sneaking = flags.sneaking();
		let Some(p) = self.players.get_mut(player) else { return };
		if p.is_sneaking() == sneaking {
			return;
		}
		p.set_sneaking(sneaking);
		self.fire(&mut PlayerToggleSneak {
			player,
			instance,
			sneaking,
		});
	}
}

fn target_of(tracked: &Tracked, instance: InstanceId) -> Target {
	Target {
		network_id: tracked.network_id,
		instance,
		chunk: tracked.grid.map_or_else(ChunkPos::default, |(_, c)| c),
		view_distance: tracked.view_distance,
		vehicle: tracked.vehicle,
		has_passengers: !tracked.passengers.is_empty(),
		per_viewer_sync: None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::entity::EntityBehavior;
	use crate::entity::meta::EntityFlag;
	use crate::game::join;
	use crate::game::tests::{count, packets, ready, setup, walk};
	use crate::network::login::GameProfile;
	use crate::network::{ConnectionHandle, ConnectionId, Outbound};
	use crate::player::PlayerSpawn;
	use crate::player::gamemode::GameMode;
	use sandstone::protocol::packets::packet_parts::player::{DisplayedSkinParts, PlayerActionStatus};
	use std::time::Instant;
	use tokio::sync::mpsc;

	/// Add a player at a position in the instance of `like`.
	fn add_player(ctx: &mut GameContext, like: PlayerId, n: u64, position: Vec3) -> (PlayerId, mpsc::UnboundedReceiver<Outbound>) {
		let (tx, rx) = mpsc::unbounded_channel();
		let profile = GameProfile {
			name: format!("P{n}"),
			uuid: uuid::Uuid::from_u128(100 + n as u128),
			properties: vec![],
		};
		let spawn = PlayerSpawn {
			instance: ctx.players.get(like).unwrap().instance(),
			position,
			yaw: 0.0,
			pitch: 0.0,
			game_mode: GameMode::Creative,
			previous_game_mode: None,
			permission_level: 0,
			last_death: None,
		};
		let id = join::place_new_player(ctx, ConnectionHandle::new(ConnectionId(n), tx), profile, spawn).unwrap();
		(id, rx)
	}

	fn zombie(x: f64, z: f64) -> Entity {
		Entity::new(EntityType::from_name("zombie").unwrap(), Vec3::new(x, -60.0, z))
	}

	#[test]
	fn generated_entities_spawn_with_an_event() {
		use crate::instance::chunk::{Chunk, GeneratedEntity};
		use crate::instance::generator::ChunkGenerator;

		struct CrystalGenerator;
		impl ChunkGenerator for CrystalGenerator {
			fn generate(&self, _pos: ChunkPos, chunk: &mut Chunk) {
				let mut crystal = GeneratedEntity::new(EntityType::from_name("end_crystal").unwrap(), Vec3::new(3.5, 70.0, 4.5));
				crystal.yaw = 90.0;
				chunk.add_generated_entity(crystal);
			}

			fn surface_y(&self, _x: i32, _z: i32) -> i32 {
				0
			}
		}

		let mut ctx = GameContext::new(crate::config::ServerConfig::default());
		let instance = ctx.instances.add(crate::Instance::new(crate::instance::dimension::DimensionType::THE_END, CrystalGenerator));
		let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
		let seen = events.clone();
		ctx.events
			.on(move |_: &mut GameContext, e: &mut crate::event::GeneratedEntitySpawn| seen.lock().unwrap().push((e.entity, e.chunk)));
		ctx.instances.get_mut(instance).unwrap().load_chunk(ChunkPos::new(0, 0));
		ctx.spawn_generated_entities();
		ctx.spawn_generated_entities();

		let events = events.lock().unwrap();
		assert_eq!(events.len(), 1);
		assert_eq!(events[0].1, ChunkPos::new(0, 0));
		let spawned = ctx.entities.get(events[0].0).unwrap();
		assert_eq!(spawned.entity_type(), EntityType::from_name("end_crystal").unwrap());
		assert_eq!(spawned.position(), Vec3::new(3.5, 70.0, 4.5));
		assert_eq!(spawned.yaw(), 90.0);
	}

	#[test]
	fn player_info_comes_before_spawn() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		packets(&mut rx_a);
		let (b, mut rx_b) = add_player(&mut ctx, a, 1, Vec3::new(3.0, -60.0, 3.0));

		let sent_b = packets(&mut rx_b);
		let info = sent_b.iter().find_map(|p| match p {
			Packet::PlayerInfoUpdate(p) => Some(p),
			_ => None,
		});
		assert_eq!(info.unwrap().data.entries.len(), 2, "the new player gets all players, also itself");
		let sent_a = packets(&mut rx_a);
		assert_eq!(count(&sent_a, |p| matches!(p, Packet::PlayerInfoUpdate(_))), 1);

		ctx.sync_entities();
		let sent_a = packets(&mut rx_a);
		let spawn = sent_a.iter().find_map(|p| match p {
			Packet::SpawnEntity(p) => Some(p),
			_ => None,
		});
		let spawn = spawn.expect("A sees B");
		assert_eq!(spawn.entity_id.0, ctx.players.get(b).unwrap().entity_id());
		assert_eq!(spawn.typ.0, EntityType::player().id());
		assert!(matches!(sent_a.first(), Some(Packet::BundleDelimiter(_))));
		assert_eq!(count(&packets(&mut rx_b), |p| matches!(p, Packet::SpawnEntity(_))), 1, "B sees A");
		assert!(ctx.players.get(a).unwrap().can_see(b));
	}

	#[test]
	fn players_see_each_other_move() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		let (b, mut rx_b) = add_player(&mut ctx, a, 1, Vec3::new(3.0, -60.0, 3.0));
		ready(&mut ctx, a, &mut rx_a);
		ready(&mut ctx, b, &mut rx_b);
		ctx.sync_entities();
		packets(&mut rx_a);
		packets(&mut rx_b);

		walk(&mut ctx, b, 4.0, 3.0);
		ctx.handle_packet(b, Packet::SetPlayerRotation(sandstone::protocol::packets::SetPlayerRotationPacket::new(90.0, 0.0, Default::default())));
		ctx.sync_entities();
		let sent = packets(&mut rx_a);
		assert!(matches!(&sent[..], [Packet::UpdateEntityPostitionRotation(p), Packet::SetHeadRotation(_)] if p.entity_id.0 == ctx.players.get(b).unwrap().entity_id()));
		assert!(packets(&mut rx_b).is_empty(), "B does not get its own movement");
	}

	#[test]
	fn far_players_and_hidden_players_are_not_seen() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		let (b, _rx_b) = add_player(&mut ctx, a, 1, Vec3::new(100.0, -60.0, 0.0));
		ctx.sync_entities();
		assert!(!ctx.players.get(a).unwrap().can_see(b), "B is outside the view of A");
		packets(&mut rx_a);

		ctx.players.get_mut(b).unwrap().position = Vec3::new(5.0, -60.0, 0.0);
		ctx.sync_entities();
		assert!(ctx.players.get(a).unwrap().can_see(b));
		packets(&mut rx_a);

		ctx.players.get_mut(a).unwrap().hide(b);
		ctx.sync_entities();
		assert!(!ctx.players.get(a).unwrap().can_see(b));
		assert!(matches!(&packets(&mut rx_a)[..], [Packet::RemoveEntities(p)] if p.entities.slice().len() == 1));
	}

	#[test]
	fn enter_and_leave_view_events() {
		let (mut ctx, a, [inst, ..], mut rx) = setup(2);
		use std::sync::{Arc, Mutex};
		let log = Arc::new(Mutex::new(Vec::new()));
		let l = log.clone();
		ctx.events.on(move |_, e: &mut EntityEnterView| l.lock().unwrap().push(("enter", e.target)));
		let l = log.clone();
		ctx.events.on(move |_, e: &mut EntityLeaveView| l.lock().unwrap().push(("leave", e.target)));

		let z = ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::SpawnEntity(s) if s.typ.0 == EntityType::from_name("zombie").unwrap().id())), 1);
		ctx.remove_entity(z);
		ctx.sync_entities();
		assert!(matches!(&packets(&mut rx)[..], [Packet::RemoveEntities(_)]));
		assert_eq!(*log.lock().unwrap(), vec![("enter", EntityRef::Entity(z)), ("leave", EntityRef::Entity(z))]);
		assert!(!ctx.players.get(a).unwrap().can_see(z));
		assert_eq!(ctx.instances.get(inst).unwrap().entity_grid().len(), 1, "only the player");
	}

	#[test]
	fn entity_view_distance() {
		let (mut ctx, a, [inst, ..], mut rx) = setup(3);
		let near = ctx.spawn_entity(inst, zombie(20.0, 0.0).with_view_distance(1)).unwrap();
		let far = ctx.spawn_entity(inst, zombie(40.0, 0.0).with_view_distance(1)).unwrap();
		ctx.sync_entities();
		packets(&mut rx);
		let p = ctx.players.get(a).unwrap();
		assert!(p.can_see(near) && !p.can_see(far));
	}

	#[test]
	fn entity_changes_go_to_viewers() {
		let (mut ctx, _a, [inst, ..], mut rx) = setup(2);
		let z = ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		ctx.sync_entities();
		packets(&mut rx);

		let e = ctx.entities.get_mut(z).unwrap();
		e.set_position(Vec3::new(2.5, -60.0, 2.0));
		e.metadata_mut().set_flag(EntityFlag::GLOWING, true);
		e.set_equipment(crate::entity::EquipmentSlot::Head, crate::item::ItemStack::of("iron_helmet"));
		e.swing(Hand::Main);
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert!(matches!(
			&sent[..],
			[Packet::UpdateEntityPosition(_), Packet::SetEntityMetadata(_), Packet::SetEquipment(_), Packet::SwingAnimation(_)]
		));

		ctx.entities.get_mut(z).unwrap().teleport(Vec3::new(3.0, -60.0, 3.0), 0.0, 0.0);
		ctx.sync_entities();
		assert!(matches!(&packets(&mut rx)[..], [Packet::EntityPositionSync(_), Packet::SetHeadRotation(_)]));
	}

	#[test]
	fn passengers() {
		let (mut ctx, a, [inst, ..], mut rx) = setup(2);
		let z = ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		let y = ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		assert!(ctx.mount(z, y));
		assert!(!ctx.mount(y, z), "no loops");
		assert!(ctx.mount(z, a));
		ctx.sync_entities();
		let sent = packets(&mut rx);
		let p = sent
			.iter()
			.filter_map(|p| match p {
				Packet::SetPassengers(p) => Some(p),
				_ => None,
			})
			.collect::<Vec<_>>();
		assert_eq!(p.len(), 1, "one packet for the new vehicle");
		assert_eq!(p[0].passengers.slice().len(), 2);
		assert_eq!(ctx.players.get(a).unwrap().vehicle(), Some(z.into()));

		ctx.remove_entity(z);
		assert_eq!(ctx.players.get(a).unwrap().vehicle(), None);
		assert_eq!(ctx.entities.get(y).unwrap().vehicle(), None);
	}

	struct Counter(u32);

	impl EntityBehavior for Counter {
		fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
			self.0 += 1;
			let e = ctx.entities.get_mut(entity).unwrap();
			let p = e.position();
			e.set_position(Vec3::new(p.x + 0.1, p.y, p.z));
			if self.0 == 3 {
				ctx.remove_entity(entity);
			}
		}

		fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, _player: PlayerId, _hand: Hand) {
			ctx.entities.get_mut(entity).unwrap().metadata_mut().set_flag(EntityFlag::ON_FIRE, true);
		}
	}

	#[test]
	fn behavior_ticks_and_can_remove_its_entity() {
		let (mut ctx, _, [inst, ..], _rx) = setup(1);
		let z = ctx.spawn_entity(inst, zombie(0.0, 0.0).with_behavior(Counter(0))).unwrap();
		ctx.tick_entities();
		ctx.tick_entities();
		assert!((ctx.entities.get(z).unwrap().position().x - 0.2).abs() < 1e-9);
		assert!(ctx.entities.get(z).unwrap().has_behavior());
		ctx.tick_entities();
		assert!(!ctx.entities.contains(z));
	}

	#[test]
	fn interact_fires_the_event_and_the_behavior() {
		let (mut ctx, a, [inst, ..], mut rx) = setup(1);
		ready(&mut ctx, a, &mut rx);
		let z = ctx.spawn_entity(inst, zombie(1.5, 1.5).with_behavior(Counter(0))).unwrap();
		let far = ctx.spawn_entity(inst, zombie(14.0, 14.0)).unwrap();
		ctx.sync_entities();
		let network_id = ctx.entities.get(z).unwrap().network_id();
		ctx.handle_packet(
			a,
			Packet::Interact(sandstone::protocol::packets::InteractPacket::new(
				VarInt(network_id),
				InteractHand::Main,
				sandstone::protocol_types::datatypes::internal_types::LpVec3 {
					x: 0.0,
					y: 1.0,
					z: 0.0,
				},
				false,
			)),
		);
		assert!(ctx.entities.get(z).unwrap().metadata().has_flag(EntityFlag::ON_FIRE));

		let attacked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
		let flag = attacked.clone();
		ctx.events.on(move |_, _: &mut PlayerAttackEntity| flag.store(true, std::sync::atomic::Ordering::SeqCst));
		let far_id = ctx.entities.get(far).unwrap().network_id();
		ctx.handle_packet(a, Packet::Attack(sandstone::protocol::packets::AttackPacket::new(VarInt(far_id))));
		assert!(!attacked.load(std::sync::atomic::Ordering::SeqCst), "the entity is too far away");
		ctx.handle_packet(a, Packet::Attack(sandstone::protocol::packets::AttackPacket::new(VarInt(network_id))));
		assert!(attacked.load(std::sync::atomic::Ordering::SeqCst));
	}

	#[test]
	fn sneak_sprint_swing_and_skin() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		let (b, mut rx_b) = add_player(&mut ctx, a, 1, Vec3::new(3.0, -60.0, 3.0));
		ctx.sync_entities();
		packets(&mut rx_a);
		packets(&mut rx_b);

		let mut input = PlayerInputFlags::default();
		input.set_sneaking(true);
		ctx.handle_packet(b, Packet::PlayerInput(sandstone::protocol::packets::PlayerInputPacket::new(input)));
		ctx.handle_packet(
			b,
			Packet::PlayerCommand(sandstone::protocol::packets::PlayerCommandPacket::new(VarInt(0), PlayerCommandAction::StartSprinting, VarInt(0))),
		);
		ctx.handle_packet(b, Packet::Punch(sandstone::protocol::packets::PunchPacket::new()));
		assert!(ctx.players.get(b).unwrap().is_sneaking() && ctx.players.get(b).unwrap().is_sprinting());
		ctx.sync_entities();
		let sent = packets(&mut rx_a);
		assert!(matches!(&sent[..], [Packet::SetEntityMetadata(m), Packet::SwingAnimation(_)] if m.metadata.entries.len() == 2));
		assert_eq!(count(&packets(&mut rx_b), |p| matches!(p, Packet::SetEntityMetadata(_))), 1, "B gets its own metadata");

		let parts = DisplayedSkinParts::new(true, false, false, false, false, false, true);
		ctx.handle_packet(
			b,
			Packet::ClientInformationPlay(sandstone::protocol::packets::ClientInformationPlayPacket::new(
				"en_us".into(),
				8,
				sandstone::protocol::packets::packet_parts::player::ChatMode::Enabled,
				true,
				parts,
				sandstone::protocol::packets::packet_parts::player::MainHand::Right,
				false,
				true,
				sandstone::protocol::packets::packet_parts::player::ParticleStatus::All,
			)),
		);
		assert_eq!(
			ctx.players.get(b).unwrap().metadata().get(crate::entity::meta::index::SKIN_PARTS),
			Some(&crate::entity::meta::MetadataValue::Byte(0x41))
		);
		let _ = PlayerActionStatus::StartedDigging;
	}

	#[test]
	fn leave_removes_the_player_from_other_clients() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		let (b, _rx_b) = add_player(&mut ctx, a, 1, Vec3::new(3.0, -60.0, 3.0));
		ctx.sync_entities();
		packets(&mut rx_a);
		let mut player = ctx.players.remove(b).unwrap();
		ctx.player_left_entities(&mut player);
		let sent = packets(&mut rx_a);
		assert!(matches!(&sent[..], [Packet::RemoveEntities(_), Packet::PlayerInfoRemove(_)]));
		assert!(!ctx.players.get(a).unwrap().can_see(b));
		ctx.sync_entities();
		assert!(packets(&mut rx_a).is_empty());
	}

	fn npc(x: f64, z: f64, skin: &str) -> Entity {
		Entity::new(EntityType::player(), Vec3::new(x, -60.0, z)).with_profile(crate::EntityProfile::new("Guide").with_skin(crate::Skin::new(skin, None)))
	}

	fn info_skin(packet: &Packet) -> Option<String> {
		let Packet::PlayerInfoUpdate(p) = packet else { return None };
		let add = p.data.entries.first()?.actions.add_player.as_ref()?;
		add.properties.slice().iter().find(|p| p.name == "textures").map(|p| p.value.clone())
	}

	#[test]
	fn npc_gets_a_player_list_entry_before_its_spawn_and_loses_it_after() {
		let (mut ctx, a, [inst, ..], mut rx) = setup(2);
		ctx.sync_entities();
		packets(&mut rx);
		let id = ctx.spawn_entity(inst, npc(2.0, 2.0, "one")).unwrap();
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert!(matches!(&sent[..], [Packet::PlayerInfoUpdate(_), Packet::BundleDelimiter(_), Packet::SpawnEntity(_), ..]));
		assert_eq!(info_skin(&sent[0]).as_deref(), Some("one"));
		assert!(ctx.players.get(a).unwrap().npc_infos.contains_key(&id));

		ctx.sync_entities();
		assert!(packets(&mut rx).is_empty());

		ctx.remove_entity(id);
		ctx.sync_entities();
		assert!(matches!(&packets(&mut rx)[..], [Packet::RemoveEntities(_), Packet::PlayerInfoRemove(_)]));
		assert!(ctx.players.get(a).unwrap().npc_infos.is_empty());
	}

	#[test]
	fn npc_facing_is_sent_per_viewer_on_spawn_and_range_changes() {
		use crate::entity::track::angle;

		let (mut ctx, a, [inst, ..], mut rx_a) = setup(2);
		ctx.players.get_mut(a).unwrap().position = Vec3::new(6.0, -60.0, 4.0);
		let (b, mut rx_b) = add_player(&mut ctx, a, 1, Vec3::new(2.0, -60.0, 4.0));
		let (far, mut rx_far) = add_player(&mut ctx, a, 2, Vec3::new(12.0, -60.0, 4.0));
		ready(&mut ctx, a, &mut rx_a);
		ready(&mut ctx, b, &mut rx_b);
		ready(&mut ctx, far, &mut rx_far);
		let npc = ctx
			.spawn_entity(
				inst,
				npc(4.0, 4.0, "one")
					.with_rotation(180.0, 0.0)
					.with_per_viewer_facing(PerViewerFacing::new(5.0).with_snapback(45.0, 20.0)),
			)
			.unwrap();
		let network_id = ctx.entities.get(npc).unwrap().tracked.network_id;

		ctx.sync_entities();
		for (rx, yaw, pitch) in [(&mut rx_a, -90.0, 0.0), (&mut rx_b, 90.0, 0.0), (&mut rx_far, 45.0, 20.0)] {
			let sent = packets(rx);
			let spawn = sent
				.iter()
				.find_map(|p| match p {
					Packet::SpawnEntity(p) if p.entity_id.0 == network_id => Some(p),
					_ => None,
				})
				.unwrap();
			assert_eq!((spawn.yaw.angle, spawn.head_yaw.angle, spawn.pitch.angle), (angle(yaw), angle(yaw), angle(pitch)));
		}

		walk(&mut ctx, a, 12.0, 4.0);
		ctx.sync_entities();
		let sent = packets(&mut rx_a);
		assert!(sent.iter().any(|p| matches!(p, Packet::UpdateEntityRotation(p)
			if p.entity_id.0 == network_id && p.yaw.angle == angle(45.0) && p.pitch.angle == angle(20.0))));
		assert!(sent.iter().any(|p| matches!(p, Packet::SetHeadRotation(p)
			if p.entity_id.0 == network_id && p.head_yaw.angle == angle(45.0))));
		for rx in [&mut rx_b, &mut rx_far] {
			assert!(!packets(rx).iter().any(|p| matches!(p, Packet::UpdateEntityRotation(p) if p.entity_id.0 == network_id)));
		}

		let e = ctx.entities.get(npc).unwrap();
		assert_eq!((e.yaw(), e.head_yaw(), e.pitch()), (180.0, 180.0, 0.0));
	}

	#[test]
	fn other_entities_get_no_player_list_entry() {
		let (mut ctx, _a, [inst, ..], mut rx) = setup(2);
		ctx.sync_entities();
		packets(&mut rx);
		ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		ctx.sync_entities();
		assert_eq!(count(&packets(&mut rx), |p| matches!(p, Packet::PlayerInfoUpdate(_))), 0);
	}

	#[test]
	fn npc_skin_change_spawns_it_again() {
		let (mut ctx, _a, [inst, ..], mut rx) = setup(2);
		let id = ctx.spawn_entity(inst, npc(2.0, 2.0, "one")).unwrap();
		ctx.sync_entities();
		packets(&mut rx);

		ctx.entities.get_mut(id).unwrap().set_skin(Some(crate::Skin::new("two", Some("sig".into()))));
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert!(matches!(
			&sent[..],
			[
				Packet::RemoveEntities(_),
				Packet::PlayerInfoRemove(_),
				Packet::PlayerInfoUpdate(_),
				Packet::BundleDelimiter(_),
				Packet::SpawnEntity(_),
				..
			]
		));
		assert_eq!(info_skin(&sent[2]).as_deref(), Some("two"));
	}

	#[test]
	fn player_skin_change_updates_others_and_respawns_the_player() {
		let (mut ctx, a, _, mut rx_a) = setup(2);
		let (b, mut rx_b) = add_player(&mut ctx, a, 1, Vec3::new(3.0, -60.0, 3.0));
		ctx.sync_entities();
		packets(&mut rx_a);
		packets(&mut rx_b);

		ctx.players.get_mut(b).unwrap().set_skin(Some(crate::Skin::new("new", Some("sig".into()))));
		ctx.sync_entities();
		let sent_a = packets(&mut rx_a);
		assert!(matches!(
			&sent_a[..],
			[
				Packet::RemoveEntities(_),
				Packet::PlayerInfoRemove(_),
				Packet::PlayerInfoUpdate(_),
				Packet::BundleDelimiter(_),
				Packet::SpawnEntity(_),
				..
			]
		));
		assert_eq!(info_skin(&sent_a[2]).as_deref(), Some("new"));
		assert!(ctx.players.get(a).unwrap().can_see(b));

		let sent_b = packets(&mut rx_b);
		assert!(matches!(&sent_b[..], [Packet::PlayerInfoRemove(_), Packet::PlayerInfoUpdate(_), Packet::Respawn(_), ..]));
		assert_eq!(count(&sent_b, |p| matches!(p, Packet::SyncPlayerPosition(_))), 1);
		assert!(ctx.players.get(b).unwrap().can_see(a), "B sees A again after the Respawn");

		ctx.players.get_mut(b).unwrap().set_skin(Some(crate::Skin::new("new", Some("sig".into()))));
		ctx.sync_entities();
		assert!(packets(&mut rx_a).is_empty());
	}

	#[test]
	fn transfer_to_another_instance_removes_the_entities() {
		let (mut ctx, a, [inst, b, end], mut rx) = setup(2);
		ctx.spawn_entity(inst, zombie(2.0, 2.0)).unwrap();
		let in_b = ctx.spawn_entity(b, zombie(2.0, 2.0)).unwrap();
		ctx.sync_entities();
		packets(&mut rx);

		ctx.transfer(a, b, Vec3::new(0.5, -60.0, 0.5));
		ctx.apply_commands();
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::RemoveEntities(_))), 1);
		assert!(ctx.players.get(a).unwrap().can_see(in_b));

		ctx.transfer(a, end, Vec3::new(0.5, 4.0, 0.5));
		ctx.apply_commands();
		assert_eq!(ctx.players.get(a).unwrap().visible().count(), 0, "Respawn removes all entities on the client");
		ctx.sync_entities();
		assert_eq!(count(&packets(&mut rx), |p| matches!(p, Packet::RemoveEntities(_))), 0);
	}

	/// The game thread must sustain 20 TPS with 1,000 moving entities and 20 viewers in one instance.
	#[test]
	fn benchmark_1000_entities_20_viewers() {
		struct Circle(f64);
		impl EntityBehavior for Circle {
			fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
				self.0 += 0.05;
				let e = ctx.entities.get_mut(entity).unwrap();
				let p = e.position();
				e.set_position(Vec3::new(p.x + self.0.cos() * 0.2, p.y, p.z + self.0.sin() * 0.2));
				e.set_rotation((self.0.to_degrees() as f32) % 360.0, 0.0);
				e.set_head_yaw((self.0.to_degrees() as f32) % 360.0);
			}
		}

		let (mut ctx, a, [inst, ..], rx) = setup(6);
		let mut receivers = vec![rx];
		for n in 1..20 {
			let (_, rx) = add_player(&mut ctx, a, n, Vec3::new((n % 5) as f64 * 4.0, -60.0, (n / 5) as f64 * 4.0));
			receivers.push(rx);
		}
		for i in 0..1000 {
			let (x, z) = ((i % 40) as f64 * 2.0 - 40.0, (i / 40) as f64 * 2.0 - 25.0);
			ctx.spawn_entity(inst, zombie(x, z).with_behavior(Circle(i as f64))).unwrap();
		}
		ctx.sync_entities();
		for rx in &mut receivers {
			packets(rx);
		}
		assert!(ctx.players.values().all(|p| p.visible().count() == 1019), "all viewers see all entities and the other players");

		let ticks = 100;
		let mut total = std::time::Duration::ZERO;
		let mut slowest = std::time::Duration::ZERO;
		let mut behaviors = std::time::Duration::ZERO;
		let mut sent = 0;
		for _ in 0..ticks {
			let tick = Instant::now();
			ctx.tick_entities();
			behaviors += tick.elapsed();
			ctx.sync_entities();
			let elapsed = tick.elapsed();
			total += elapsed;
			slowest = slowest.max(elapsed);
			// The connection tasks take the packets from the channels.
			for rx in &mut receivers {
				sent += packets(rx).len();
			}
		}
		let average = total / ticks;
		println!(
			"1000 entities, 20 viewers: average tick {average:?} (behaviors {:?}), slowest {slowest:?}, {} packets per tick",
			behaviors / ticks,
			sent / ticks as usize
		);
		assert!(sent >= ticks as usize * 20 * 1000, "each viewer gets the movement of each entity");
		// A debug build is much slower, so only a release build (`cargo test --release`) checks the
		// time.
		if !cfg!(debug_assertions) {
			assert!(slowest < std::time::Duration::from_millis(50), "a tick took {slowest:?}");
		}
	}
}
