//! The physics step of the game loop: entity push, then the move of each entity with physics.
//! Also the server copy of the player physics state (on ground, fall distance) and the push API.

use crate::entity::physics::{self, Aabb, push_between};
use crate::entity::{EntityId, EntityRef};
use crate::event::{EntityLand, EntityMove};
use crate::game::GameContext;
use crate::instance::chunk::ChunkPos;
use crate::instance::{InstanceId, chunk_coord};
use crate::player::{PlayerId, Vec3};
use std::collections::HashMap;

/// The player hitbox, for the push of entities.
const PLAYER_WIDTH: f64 = 0.6;
const PLAYER_HEIGHT: f64 = 1.8;

fn chunk_of(position: Vec3) -> ChunkPos {
	ChunkPos::new(chunk_coord(position.x), chunk_coord(position.z))
}

impl GameContext {
	/// Add an impulse to the velocity of a player or an entity (knockback, explosions). Returns
	/// false if the target does not exist.
	///
	/// An entity adds the impulse to its velocity (see `Entity::push`). The client moves a
	/// player, and the server does not know its velocity, so a player gets the impulse as its new
	/// velocity (the same as vanilla knockback).
	pub fn push(&mut self, target: impl Into<EntityRef>, impulse: Vec3) -> bool {
		if !impulse.is_finite() {
			return false;
		}
		match target.into() {
			EntityRef::Entity(id) => self.entities.get_mut(id).map(|e| e.push(impulse)).is_some(),
			EntityRef::Player(id) => self.players.get_mut(id).map(|p| p.set_velocity(impulse)).is_some(),
		}
	}

	/// One physics step: entity push, then the move of each entity with physics. Fire
	/// `EntityMove` and `EntityLand` after all moves.
	pub(crate) fn tick_physics(&mut self) {
		self.push_entities();

		let want_move = self.events.has_listeners::<EntityMove>();
		let want_land = self.events.has_listeners::<EntityLand>();
		let mut moves = Vec::new();
		let mut lands = Vec::new();
		let mut boxes = Vec::new();
		for (id, e) in self.entities.iter_mut() {
			// A passenger moves with its vehicle, not by itself.
			if e.physics.is_none() || e.tracked.vehicle.is_some() {
				continue;
			}
			let Some(instance) = self.instances.get(e.instance) else { continue };
			let (from, velocity, on_ground) = (e.position(), e.velocity(), e.on_ground());
			let physics = e.physics.as_deref_mut().expect("checked");
			let Some(step) = physics::step(instance, physics, from, velocity, on_ground, &mut boxes) else {
				continue;
			};
			e.set_position(step.position);
			e.set_velocity_silent(step.velocity);
			e.set_on_ground(step.on_ground);
			if want_move && step.position != from {
				moves.push(EntityMove {
					entity: id,
					instance: e.instance,
					from,
					to: step.position,
				});
			}
			if want_land && let Some(fall_distance) = step.landed {
				lands.push(EntityLand {
					target: id.into(),
					instance: e.instance,
					fall_distance,
				});
			}
		}
		for mut event in moves {
			self.fire(&mut event);
		}
		for mut event in lands {
			self.fire(&mut event);
		}
	}

	/// Push apart the entities with pushable physics that touch each other or a player. The
	/// spatial grid of the last sync pass finds the entities near each entity.
	fn push_entities(&mut self) {
		// The boxes of all targets that can push, by reference.
		let mut boxes: HashMap<EntityRef, (InstanceId, Vec3, Aabb)> = HashMap::new();
		for (id, e) in self.entities.iter() {
			if let Some(p) = e.physics()
				&& p.pushable
				&& e.vehicle().is_none()
			{
				boxes.insert(id.into(), (e.instance(), e.position(), p.bounding_box(e.position())));
			}
		}
		if boxes.is_empty() {
			return;
		}
		for (id, p) in self.players.iter() {
			if p.tracked.vehicle.is_none() {
				boxes.insert(id.into(), (p.instance(), p.position, Aabb::of_entity(p.position, PLAYER_WIDTH, PLAYER_HEIGHT)));
			}
		}

		let mut pushes: Vec<(EntityId, Vec3)> = Vec::new();
		for (&target, &(instance, position, aabb)) in &boxes {
			let EntityRef::Entity(id) = target else { continue };
			let Some(inst) = self.instances.get(instance) else { continue };
			let mut total = Vec3::default();
			for other in inst.entity_grid.near(chunk_of(position), 1) {
				if other == target {
					continue;
				}
				let Some(&(other_instance, other_position, other_box)) = boxes.get(&other) else { continue };
				if other_instance != instance {
					continue;
				}
				if let Some(push) = push_between((position, &aabb), (other_position, &other_box)) {
					total.x += push.x;
					total.z += push.z;
				}
			}
			if total != Vec3::default() {
				pushes.push((id, total));
			}
		}
		for (id, push) in pushes {
			if let Some(e) = self.entities.get_mut(id) {
				let v = e.velocity();
				e.set_velocity_silent(Vec3::new(v.x + push.x, v.y, v.z + push.z));
			}
		}
	}

	/// Update the server copy of the player physics state from a movement packet: the on-ground
	/// flag and the fall distance. Fire `EntityLand` when the player lands after a fall.
	pub(crate) fn update_player_physics(&mut self, id: PlayerId, dy: f64, on_ground: bool) {
		let Some(player) = self.players.get_mut(id) else { return };
		player.on_ground = on_ground;
		if player.flying {
			player.fall_distance = 0.0;
			return;
		}
		if on_ground {
			let fall_distance = std::mem::take(&mut player.fall_distance);
			if fall_distance > 0.0 {
				let instance = player.instance();
				self.fire(&mut EntityLand {
					target: id.into(),
					instance,
					fall_distance,
				});
			}
		} else if dy < 0.0 {
			player.fall_distance -= dy;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::entity::{Entity, EntityType, Physics};
	use crate::game::tests::{packets, ready, setup};
	use crate::instance::block::BlockPos;
	use sandstone::protocol::game::world::block_states::{OAK_SLAB, STONE};
	use sandstone::protocol::packets::packet_parts::PlayerPositionFlags;
	use sandstone::protocol::packets::{Packet, SetPlayerPositionPacket};
	use std::sync::{Arc, Mutex};
	use std::time::{Duration, Instant};

	/// The setup world is 4 blocks of stone: the top is at y = -60.
	const GROUND: f64 = -60.0;

	fn zombie(position: Vec3) -> Entity {
		let ty = EntityType::from_name("zombie").unwrap();
		Entity::new(ty, position).with_physics(Physics::for_type(ty))
	}

	fn load(ctx: &mut GameContext, instance: InstanceId, radius: i32) {
		let inst = ctx.instances.get_mut(instance).unwrap();
		for x in -radius..=radius {
			for z in -radius..=radius {
				inst.load_chunk(ChunkPos::new(x, z));
			}
		}
	}

	#[test]
	fn entity_falls_lands_and_stays() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		load(&mut ctx, a, 1);
		let lands = Arc::new(Mutex::new(Vec::new()));
		let l = lands.clone();
		ctx.events.on(move |_, e: &mut EntityLand| l.lock().unwrap().push(e.fall_distance));
		let id = ctx.spawn_entity(a, zombie(Vec3::new(0.5, GROUND + 10.0, 0.5))).unwrap();
		for _ in 0..60 {
			ctx.tick_physics();
		}
		let e = ctx.entities.get(id).unwrap();
		assert!((e.position().y - GROUND).abs() < 1e-9, "{:?}", e.position());
		assert!(e.on_ground());
		let lands = lands.lock().unwrap();
		assert_eq!(lands.len(), 1);
		// Like vanilla, the move of the tick that lands does not count.
		assert!(lands[0] > 9.0 && lands[0] <= 10.0, "{}", lands[0]);
		// No jitter: the position does not change at rest.
		let rest = e.position();
		for _ in 0..20 {
			ctx.tick_physics();
			assert_eq!(ctx.entities.get(id).unwrap().position(), rest);
		}
	}

	#[test]
	fn entity_pushed_into_a_wall_stops_at_the_wall() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		load(&mut ctx, a, 1);
		let inst = ctx.instances.get_mut(a).unwrap();
		for y in -60..-57 {
			for z in -2..3 {
				inst.set_block(BlockPos::new(3, y, z), STONE);
			}
		}
		let id = ctx.spawn_entity(a, zombie(Vec3::new(0.5, GROUND, 0.5))).unwrap();
		ctx.push(id, Vec3::new(3.0, 0.2, 0.0));
		for _ in 0..40 {
			ctx.tick_physics();
		}
		let e = ctx.entities.get(id).unwrap();
		assert!((e.position().x - 2.7).abs() < 1e-9, "the box touches the wall at x = 3: {:?}", e.position());
		assert_eq!(e.velocity().x, 0.0);
	}

	#[test]
	fn entity_walks_up_a_slab() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		load(&mut ctx, a, 1);
		for x in 2..10 {
			ctx.instances.get_mut(a).unwrap().set_block(BlockPos::new(x, -60, 0), OAK_SLAB);
		}
		let id = ctx.spawn_entity(a, zombie(Vec3::new(0.5, GROUND, 0.5))).unwrap();
		ctx.tick_physics();
		for _ in 0..20 {
			let e = ctx.entities.get_mut(id).unwrap();
			let v = e.velocity();
			e.set_velocity(Vec3::new(0.2, v.y, 0.0));
			ctx.tick_physics();
		}
		let e = ctx.entities.get(id).unwrap();
		assert!(e.position().x > 2.5, "{:?}", e.position());
		assert!((e.position().y - (GROUND + 0.5)).abs() < 1e-9, "{:?}", e.position());
	}

	#[test]
	fn entities_push_each_other_apart() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		load(&mut ctx, a, 1);
		let one = ctx.spawn_entity(a, zombie(Vec3::new(0.5, GROUND, 0.5))).unwrap();
		let two = ctx.spawn_entity(a, zombie(Vec3::new(0.7, GROUND, 0.5))).unwrap();
		for _ in 0..40 {
			ctx.tick_physics();
		}
		let (x1, x2) = (ctx.entities.get(one).unwrap().position().x, ctx.entities.get(two).unwrap().position().x);
		assert!(x2 - x1 >= 0.59, "{x1} {x2}");
	}

	#[test]
	fn entity_with_no_physics_does_not_move() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		let ty = EntityType::from_name("zombie").unwrap();
		let id = ctx.spawn_entity(a, Entity::new(ty, Vec3::new(0.5, GROUND + 10.0, 0.5))).unwrap();
		ctx.tick_physics();
		assert_eq!(ctx.entities.get(id).unwrap().position().y, GROUND + 10.0);
	}

	#[test]
	fn player_fall_distance_and_knockback() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		let lands = Arc::new(Mutex::new(Vec::new()));
		let l = lands.clone();
		ctx.events.on(move |_, e: &mut EntityLand| l.lock().unwrap().push((e.target, e.fall_distance)));
		let mv = |ctx: &mut GameContext, y: f64, on_ground: bool| {
			let mut flags = PlayerPositionFlags::default();
			flags.set_on_ground(on_ground);
			ctx.handle_packet(player, Packet::SetPlayerPosition(SetPlayerPositionPacket::new(0.5, y, 0.5, flags)));
		};
		mv(&mut ctx, -55.0, false);
		mv(&mut ctx, -58.0, false);
		assert_eq!(ctx.players.get(player).unwrap().fall_distance(), 3.0);
		mv(&mut ctx, -60.0, true);
		// Like vanilla, the move of the packet that lands does not count.
		assert_eq!(*lands.lock().unwrap(), vec![(EntityRef::Player(player), 3.0)]);
		assert_eq!(ctx.players.get(player).unwrap().fall_distance(), 0.0);

		packets(&mut rx);
		assert!(ctx.push(player, Vec3::new(0.4, 0.4, 0.0)));
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert!(sent.iter().any(|p| matches!(p, Packet::SetEntityVelocity(_))), "the player gets its knockback");
	}

	/// The milestone 13 test: 500 entities with physics fall onto uneven ground, stop with no
	/// jitter, and the tick stays below 50 ms.
	#[test]
	fn benchmark_500_falling_entities() {
		let (mut ctx, _, [a, ..], _) = setup(1);
		load(&mut ctx, a, 2);
		let inst = ctx.instances.get_mut(a).unwrap();
		// Uneven ground: columns of 0 to 3 blocks and slabs on the stone.
		for x in -16i32..16 {
			for z in -16..16 {
				let h = (x * 7 + z * 13).rem_euclid(5);
				for y in 0..h.min(3) {
					inst.set_block(BlockPos::new(x, -60 + y, z), STONE);
				}
				if h == 4 {
					inst.set_block(BlockPos::new(x, -60, z), OAK_SLAB);
				}
			}
		}
		for i in 0..500 {
			let (x, z) = ((i % 25) as f64 * 1.2 - 15.0, (i / 25) as f64 * 1.5 - 15.0);
			ctx.spawn_entity(a, zombie(Vec3::new(x, GROUND + 10.0 + (i % 7) as f64, z))).unwrap();
		}
		ctx.sync_entities();

		let mut slowest = Duration::ZERO;
		for _ in 0..200 {
			let start = Instant::now();
			ctx.tick_physics();
			ctx.sync_entities();
			slowest = slowest.max(start.elapsed());
		}
		assert!(ctx.entities.iter().all(|(_, e)| e.on_ground()), "all entities are on the ground");
		let rest: Vec<Vec3> = ctx.entities.iter().map(|(_, e)| e.position()).collect();
		let mut sum_moved = 0.0;
		for _ in 0..20 {
			let start = Instant::now();
			ctx.tick_physics();
			ctx.sync_entities();
			slowest = slowest.max(start.elapsed());
		}
		for ((_, e), r) in ctx.entities.iter().zip(&rest) {
			sum_moved += (e.position().y - r.y).abs();
		}
		assert_eq!(sum_moved, 0.0, "no vertical jitter at rest");
		println!("500 entities with physics: slowest tick {slowest:?}");
		if !cfg!(debug_assertions) {
			assert!(slowest < Duration::from_millis(50), "a tick took {slowest:?}");
		}
	}
}
