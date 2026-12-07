//! Item entities in the game loop: spawn, player throws, despawn, merge and pickup.

use crate::entity::ai::Random;
use crate::entity::item::{ITEM_INDEX, PLAYER_DROP_PICKUP_DELAY};
use crate::entity::physics::Aabb;
use crate::entity::{DroppedItem, Entity, EntityId, EntityRef, ItemLifetime};
use crate::event::{Event, PlayerPickupItem};
use crate::game::GameContext;
use crate::instance::chunk::ChunkPos;
use crate::instance::{InstanceId, chunk_coord};
use crate::item::ItemStack;
use crate::player::gamemode::GameMode;
use crate::player::{PlayerId, Vec3};
use sandstone::protocol::packets::{Packet, PickupItemPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The player hitbox, for the pickup of items.
const PLAYER_WIDTH: f64 = 0.6;
const PLAYER_HEIGHT: f64 = 1.8;
/// A moving item looks for items to merge with each 2 ticks, an item at rest each 40 ticks
/// (vanilla `ItemEntity.tick`).
const MERGE_INTERVAL_MOVING: u64 = 2;
const MERGE_INTERVAL_AT_REST: u64 = 40;
/// Vanilla looks for items in the item box made 0.5 blocks larger on X and Z.
const MERGE_REACH: f64 = 0.5;

/// The vanilla throw of a player (`Player.drop` with no random throw): forward in the look
/// direction, a little up, with a small random spread.
pub(crate) fn throw_velocity(yaw: f32, pitch: f32, random: &mut Random) -> Vec3 {
	let (sin_yaw, cos_yaw) = (yaw as f64).to_radians().sin_cos();
	let (sin_pitch, cos_pitch) = (pitch as f64).to_radians().sin_cos();
	let angle = random.float() * std::f64::consts::TAU;
	let spread = 0.02 * random.float();
	let up = (random.float() - random.float()) * 0.1;
	Vec3::new(
		-sin_yaw * cos_pitch * 0.3 + angle.cos() * spread,
		-sin_pitch * 0.3 + 0.1 + up,
		cos_yaw * cos_pitch * 0.3 + angle.sin() * spread,
	)
}

impl GameContext {
	/// Spawn an item entity: a stack on the ground that despawns after its lifetime and that
	/// players can pick up. `item` is an `ItemStack` (with `DEFAULT_PICKUP_DELAY` and the
	/// lifetime of the instance) or a `DroppedItem`. Returns `None` if the instance does not
	/// exist.
	///
	/// ```ignore
	/// ctx.spawn_item(instance, position, ItemStack::of("diamond").unwrap(), Vec3::default());
	/// let item = DroppedItem::new(stack).with_lifetime(ItemLifetime::Never).with_pickup_delay(0);
	/// ctx.spawn_item(instance, position, item, Vec3::new(0.0, 0.2, 0.0));
	/// ```
	pub fn spawn_item(&mut self, instance: InstanceId, position: Vec3, item: impl Into<DroppedItem>, velocity: Vec3) -> Option<EntityId> {
		let mut entity = Entity::new_item(position, item);
		entity.set_velocity(velocity);
		self.spawn_entity(instance, entity)
	}

	/// Throw items from the eyes of a player, as the vanilla drop key does, with
	/// `PLAYER_DROP_PICKUP_DELAY` and the lifetime of the instance. This fires no event (the
	/// core fires `PlayerDropItem` for the drops of the client). Returns `None` if the player
	/// does not exist.
	pub fn drop_item(&mut self, player: PlayerId, item: ItemStack) -> Option<EntityId> {
		let dropped = DroppedItem::new(item).with_pickup_delay(PLAYER_DROP_PICKUP_DELAY);
		self.throw_from(player, dropped)
	}

	/// Throw an item entity from the eyes of a player. The item gets the player as its thrower.
	pub(crate) fn throw_from(&mut self, player: PlayerId, item: DroppedItem) -> Option<EntityId> {
		let p = self.players.get(player)?;
		let eyes = p.eye_position();
		let velocity = throw_velocity(p.yaw, p.pitch, &mut Random::from_counter());
		let instance = p.instance();
		self.spawn_item(instance, Vec3::new(eyes.x, eyes.y - 0.3, eyes.z), item.with_thrower(player), velocity)
	}

	/// The item step of the game loop: the age, the pickup delay and the despawn of each item
	/// entity, then the merges, then the pickups.
	pub(crate) fn tick_items(&mut self) {
		let mut expired = Vec::new();
		let mut merging = Vec::new();
		for (id, e) in self.entities.iter_mut() {
			let Some(item) = e.dropped.as_deref_mut() else { continue };
			let default = self.instances.get(e.instance).map_or(ItemLifetime::VANILLA, |i| i.item_lifetime);
			if item.tick(default) {
				expired.push(id);
				continue;
			}
			let velocity = e.velocity();
			let moving = !e.on_ground() || velocity.x.abs() + velocity.z.abs() > 1e-3;
			let interval = if moving {
				MERGE_INTERVAL_MOVING
			} else {
				MERGE_INTERVAL_AT_REST
			};
			let item = e.dropped.as_deref().expect("checked");
			if item.age % interval == 0 && item.can_merge(default) {
				merging.push(id);
			}
		}
		for id in expired {
			self.remove_entity(id);
		}
		for id in merging {
			self.merge_with_neighbours(id);
		}
		self.pick_up_items();
	}

	/// Merge an item entity with the item entities that it touches (vanilla
	/// `ItemEntity.mergeWithNeighbours`). It stops when the item is gone or full.
	fn merge_with_neighbours(&mut self, id: EntityId) {
		let Some(e) = self.entities.get(id) else { return };
		let Some(instance) = self.instances.get(e.instance).filter(|i| i.merge_items) else { return };
		if !e.dropped.as_deref().is_some_and(|d| d.can_merge(instance.item_lifetime)) {
			return;
		}
		let pos = e.position();
		let chunk = ChunkPos::new(chunk_coord(pos.x), chunk_coord(pos.z));
		let near: Vec<EntityId> = instance
			.entity_grid
			.near(chunk, 1)
			.filter_map(|target| match target {
				EntityRef::Entity(other) if other != id => Some(other),
				_ => None,
			})
			.collect();
		for other in near {
			if !self.try_merge(id, other) {
				return;
			}
		}
	}

	/// Merge two item entities if they touch and can merge: the items of the smaller stack go
	/// into the larger stack. The larger stack gets the larger pickup delay and the smaller age.
	/// Returns false if `id` is gone or cannot merge more.
	fn try_merge(&mut self, id: EntityId, other: EntityId) -> bool {
		let Some(a) = self.entities.get(id) else { return false };
		let Some(default) = self.instances.get(a.instance).map(|i| i.item_lifetime) else { return false };
		let Some(da) = a.dropped.as_deref().filter(|d| d.can_merge(default)) else { return false };
		let Some(b) = self.entities.get(other).filter(|b| b.instance == a.instance) else { return true };
		let Some(db) = b.dropped.as_deref().filter(|d| d.can_merge(default)) else { return true };
		let same = da.stack.is_similar(&db.stack) && da.lifetime.unwrap_or(default) == db.lifetime.unwrap_or(default);
		if !same || !a.bounding_box().inflate(MERGE_REACH, 0.0, MERGE_REACH).intersects(&b.bounding_box()) {
			return true;
		}

		// Vanilla: the stack with fewer items goes into the other one.
		let (target, source) = if db.stack.count() < da.stack.count() {
			(id, other)
		} else {
			(other, id)
		};
		let (dt, ds) = if target == id {
			(da, db)
		} else {
			(db, da)
		};
		let moved = (dt.stack.max_stack_size() - dt.stack.count()).min(ds.stack.count());
		if moved <= 0 {
			return true;
		}
		let target_stack = dt.stack.copy_with_count(dt.stack.count() + moved);
		let source_left = ds.stack.count() - moved;
		let source_stack = ds.stack.copy_with_count(source_left);
		let (pickup_delay, age) = (dt.pickup_delay.max(ds.pickup_delay), dt.age.min(ds.age));

		let t = self.entities.get_mut(target).expect("checked");
		t.set_item_stack(target_stack);
		let dt = t.dropped.as_deref_mut().expect("checked");
		dt.pickup_delay = pickup_delay;
		dt.age = age;
		if source_left <= 0 {
			self.remove_entity(source);
		} else {
			self.entities.get_mut(source).expect("checked").set_item_stack(source_stack);
		}
		self.entities.get(id).and_then(|e| e.dropped.as_deref()).is_some_and(|d| d.can_merge(default))
	}

	/// Each player picks up the items that it touches (its hitbox, 1 block larger on X and Z and
	/// 0.5 blocks on Y, as vanilla).
	fn pick_up_items(&mut self) {
		let mut touches = Vec::new();
		for (player_id, player) in self.players.iter() {
			if player.game_mode == GameMode::Spectator || player.is_dead() {
				continue;
			}
			let Some(instance) = self.instances.get(player.instance()) else { continue };
			let pos = player.position;
			let reach = Aabb::of_entity(pos, PLAYER_WIDTH, PLAYER_HEIGHT);
			let reach = Aabb::new(
				Vec3::new(reach.min.x - 1.0, reach.min.y - 0.5, reach.min.z - 1.0),
				Vec3::new(reach.max.x + 1.0, reach.max.y + 0.5, reach.max.z + 1.0),
			);
			let chunk = ChunkPos::new(chunk_coord(pos.x), chunk_coord(pos.z));
			for target in instance.entity_grid.near(chunk, 1) {
				let EntityRef::Entity(id) = target else { continue };
				let Some(entity) = self.entities.get(id) else { continue };
				let can_pick_up = entity.dropped.as_deref().is_some_and(|d| d.pickup_delay == 0);
				if can_pick_up && entity.instance == player.instance() && reach.intersects(&entity.bounding_box()) {
					touches.push((player_id, id));
				}
			}
		}
		for (player, item) in touches {
			self.pick_up(player, item);
		}
	}

	/// A player picks up an item entity: fire `PlayerPickupItem`, then move the items.
	fn pick_up(&mut self, player_id: PlayerId, item_id: EntityId) {
		// An earlier pickup or a listener can change the item and the player, so check again.
		let Some(stack) = self.entities.get(item_id).and_then(|e| e.dropped.as_deref()).filter(|d| d.pickup_delay == 0).map(|d| d.stack.clone()) else {
			return;
		};
		let Some(player) = self.players.get(player_id).filter(|p| p.game_mode != GameMode::Spectator && !p.is_dead()) else {
			return;
		};
		let instance = player.instance();
		let count = player.inventory.room_for(&stack);
		if count <= 0 {
			return;
		}
		let mut event = PlayerPickupItem::new(player_id, instance, item_id, stack.copy_with_count(count), stack.count() - count);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}

		let Some(stack) = self.entities.get(item_id).and_then(|e| e.dropped.as_deref()).map(|d| d.stack.clone()) else {
			return;
		};
		let Some(player) = self.players.get_mut(player_id) else { return };
		let wanted = count.min(stack.count());
		let rest = player.inventory.add_item(stack.copy_with_count(wanted)).map_or(0, |r| r.count());
		let taken = wanted - rest;
		if taken <= 0 {
			return;
		}
		let collector = player.entity_id();

		let entity = self.entities.get_mut(item_id).expect("checked");
		let collected = entity.network_id();
		let packet = Packet::PickupItem(PickupItemPacket::new(VarInt(collected), VarInt(collector), VarInt(taken)));
		let target = EntityRef::Entity(item_id);
		for viewer in self.players.values().filter(|p| p.visible.contains_key(&target)) {
			viewer.connection.send(packet.clone());
		}
		if taken >= stack.count() {
			self.remove_entity(item_id);
		} else {
			entity.set_item_stack(stack.copy_with_count(stack.count() - taken));
			// The pickup packet shrinks the client's stack even if its render tier stays the same.
			entity.metadata_mut().resend(ITEM_INDEX);
		}
	}
}

#[cfg(test)]
mod tests;
