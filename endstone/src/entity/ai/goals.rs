//! The standard goals: general goals for NPCs, pets and minigame mobs. Each goal has the vanilla
//! values by default.
//!
//! | Goal | Flags | What it does |
//! |---|---|---|
//! | `LookAtPlayer` | look | Looks at the nearest player (`always` for a lobby NPC). |
//! | `RandomLookAround` | move, look | Looks in a random direction now and then. |
//! | `RandomStroll` | move | Walks to a random point now and then, in an area if it has one. |
//! | `Follow` | move, look | Follows a player or an entity. |
//! | `MoveTo` | move | Walks to a point once, then calls a closure. |
//! | `MeleeAttack` | move, look | Walks to the target and hits it. |
//! | `RangedAttack` | move, look | Keeps a distance to the target and calls a closure to shoot. |
//! | `Flee` | move | Runs away from players or entities. |
//! | `NearestAttackableTarget` | target | Makes the nearest player or entity the target. |
//! | `HurtByTarget` | target | Makes the last attacker the target. |
//! | `Float` | jump | Swims up in water and lava, and lets the navigator swim across water. |
//! | `CloseDoors` | none | Closes the doors that the mob opened, after it goes through. |
//!
//! Put the target goals in `AiBehavior::targets` (with `target_goal`), and the others in
//! `AiBehavior::goals` (with `goal`).

use super::control::LookYaw;
use super::{Ai, Goal, GoalFlags, Mob, TargetFilter, bounding_box, distance_sq, eye_height, eye_position, is_attackable, knockback, set_door_open, set_mob_target};
use crate::entity::damage::DamageSource;
use crate::entity::path::{LAVA, WATER, block_flags, node_floor};
use crate::entity::physics::Aabb;
use crate::entity::{EntityRef, EntityType};
use crate::event::TargetReason;
use crate::instance::block::BlockPos;
use crate::instance::chunk::ChunkPos;
use crate::player::gamemode::GameMode;
use crate::player::{Hand, PlayerId, Vec3};
use std::f64::consts::TAU;

/// Find a point where the mob can stand, near the block column `(x, z)`: the nearest floor to
/// `y` within `vertical` blocks up or down.
pub fn standable(ai: &Ai, x: i32, y: i32, z: i32, vertical: i32) -> Option<Vec3> {
	let inst = ai.ctx.instances.get(ai.instance())?;
	let options = &ai.mob.navigator.options;
	(0..=vertical.max(0)).flat_map(|d| [d, -d]).take(2 * vertical.max(0) as usize + 1).find_map(|dy| {
		let floor = node_floor(inst, BlockPos::new(x, y + dy, z), options)?;
		Some(Vec3::new(x as f64 + 0.5, floor, z as f64 + 0.5))
	})
}

fn contains(area: &Aabb, p: Vec3) -> bool {
	p.x >= area.min.x && p.x <= area.max.x && p.y >= area.min.y && p.y <= area.max.y && p.z >= area.min.z && p.z <= area.max.z
}

// ---------------------------------------------------------------------------------------------
// Look goals
// ---------------------------------------------------------------------------------------------

/// Looks at the nearest player (not a spectator) in `range`. By default it is the vanilla goal:
/// it starts with a chance of `chance` in each tick and looks for 40 to 80 ticks. With
/// `always` it looks at the nearest player at all times (a lobby NPC). The head stays within
/// 90 degrees of the body on either side.
#[derive(Debug, Clone)]
pub struct LookAtPlayer {
	pub range: f64,
	/// The chance to start in each tick. The default is 0.02.
	pub chance: f64,
	always: bool,
	yaw_mode: LookYaw,
	snapback: Option<Snapback>,
	player: Option<PlayerId>,
	ticks_left: u32,
}

#[derive(Debug, Clone, Copy)]
enum Snapback {
	Spawn,
	Rotation(f32, f32),
}

impl LookAtPlayer {
	pub fn new(range: f64) -> Self {
		Self {
			range,
			chance: 0.02,
			always: false,
			yaw_mode: LookYaw::Front,
			snapback: None,
			player: None,
			ticks_left: 0,
		}
	}

	/// Look at the nearest player in `range` at all times.
	pub fn always(range: f64) -> Self {
		Self {
			chance: 1.0,
			always: true,
			..Self::new(range)
		}
	}

	pub fn with_chance(mut self, chance: f64) -> Self {
		self.chance = chance;
		self
	}

	/// When a player goes past the head's turn limit, let a stationary entity turn its
	/// body to face the player. The body keeps its new facing after the player leaves.
	pub fn with_body_turn(mut self) -> Self {
		self.yaw_mode = LookYaw::TurnBody;
		self
	}

	/// Return to this yaw and pitch in degrees when no eligible player is in range.
	pub fn with_snapback(mut self, yaw: f32, pitch: f32) -> Self {
		if yaw.is_finite() && pitch.is_finite() {
			self.snapback = Some(Snapback::Rotation(super::wrap_degrees(yaw), pitch.clamp(-90.0, 90.0)));
		}
		self
	}

	/// Return to the yaw and pitch the entity had when it was spawned.
	pub fn with_spawn_snapback(mut self) -> Self {
		self.snapback = Some(Snapback::Spawn);
		self
	}

	fn idle_rotation(&self, ai: &Ai) -> Option<(f32, f32)> {
		match self.snapback? {
			Snapback::Spawn => Some(ai.ctx.entities.get(ai.entity)?.spawn_rotation),
			Snapback::Rotation(yaw, pitch) => Some((yaw, pitch)),
		}
	}

	fn in_range(&self, ai: &Ai, player: PlayerId) -> bool {
		ai.ctx
			.players
			.get(player)
			.is_some_and(|p| p.instance() == ai.instance() && p.game_mode != GameMode::Spectator && !p.is_dead() && distance_sq(ai.position(), p.position) <= self.range * self.range)
	}
}

impl Goal for LookAtPlayer {
	fn flags(&self) -> GoalFlags {
		GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		self.player = None;
		if self.always || ai.random().chance(self.chance) {
			self.player = ai.nearest_player(self.range);
			return self.player.is_some() || self.snapback.is_some();
		}
		self.snapback.is_some() && ai.nearest_player(self.range).is_none()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		if self.always {
			// Turn to a player that comes nearer.
			self.player = ai.nearest_player(self.range);
			return self.player.is_some() || self.snapback.is_some();
		}
		if self.player.is_none() {
			return self.snapback.is_some() && ai.nearest_player(self.range).is_none();
		}
		self.ticks_left > 0 && self.player.is_some_and(|p| self.in_range(ai, p))
	}

	fn start(&mut self, ai: &mut Ai) {
		self.ticks_left = 40 + ai.random().below(40);
	}

	fn tick(&mut self, ai: &mut Ai) {
		if let Some(player) = self.player {
			if let Some(eye) = eye_position(ai.ctx, player.into()) {
				ai.mob.look_control.look_at_player(eye, self.yaw_mode);
			}
		} else if let Some((yaw, pitch)) = self.idle_rotation(ai) {
			ai.mob.look_control.snap_back(yaw, pitch);
		}
		self.ticks_left = self.ticks_left.saturating_sub(1);
	}

	fn stop(&mut self, _ai: &mut Ai) {
		self.player = None;
	}

	fn sensor_range(&self) -> f64 {
		self.range
	}
}

/// Looks in a random direction for 20 to 40 ticks, with a chance of `chance` to start in each
/// tick (vanilla `RandomLookAroundGoal`). It uses the move flag too, so the mob stands still.
#[derive(Debug, Clone)]
pub struct RandomLookAround {
	/// The default is 0.02.
	pub chance: f64,
	direction: (f64, f64),
	ticks_left: u32,
}

impl Default for RandomLookAround {
	fn default() -> Self {
		Self::new()
	}
}

impl RandomLookAround {
	pub fn new() -> Self {
		Self {
			chance: 0.02,
			direction: (0.0, 1.0),
			ticks_left: 0,
		}
	}
}

impl Goal for RandomLookAround {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		ai.random().chance(self.chance)
	}

	fn can_continue(&mut self, _ai: &mut Ai) -> bool {
		self.ticks_left > 0
	}

	fn start(&mut self, ai: &mut Ai) {
		let angle = ai.random().float() * TAU;
		self.direction = (angle.cos(), angle.sin());
		self.ticks_left = 20 + ai.random().below(20);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.ticks_left = self.ticks_left.saturating_sub(1);
		let eye = ai.eye_position();
		ai.look_at(Vec3::new(eye.x + self.direction.0, eye.y, eye.z + self.direction.1));
	}
}

// ---------------------------------------------------------------------------------------------
// Move goals
// ---------------------------------------------------------------------------------------------

/// Walks to a random point now and then (vanilla `RandomStrollGoal`): with a chance of 1 in
/// `interval` in each tick, to a point at most `horizontal` blocks away on X and Z and
/// `vertical` blocks on Y. With an area (`within`), the points are in the area, and a mob
/// outside the area walks back into it.
#[derive(Debug, Clone)]
pub struct RandomStroll {
	pub speed: f64,
	/// The default is 120.
	pub interval: u32,
	pub area: Option<Aabb>,
	/// The default is 10.
	pub horizontal: i32,
	/// The default is 7.
	pub vertical: i32,
	point: Option<Vec3>,
	ticks: u32,
}

impl RandomStroll {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
			interval: 120,
			area: None,
			horizontal: 10,
			vertical: 7,
			point: None,
			ticks: 0,
		}
	}

	/// Walk only in this area.
	pub fn within(mut self, area: Aabb) -> Self {
		self.area = Some(area);
		self
	}

	pub fn with_interval(mut self, interval: u32) -> Self {
		self.interval = interval;
		self
	}

	fn pick(&self, ai: &mut Ai) -> Option<Vec3> {
		let position = ai.position();
		let (px, py, pz) = (position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
		for _ in 0..10 {
			let (x, y, z) = match &self.area {
				Some(area) if !contains(area, position) => {
					let x = ai.random().range(area.min.x, area.max.x).floor() as i32;
					let z = ai.random().range(area.min.z, area.max.z).floor() as i32;
					(x, (position.y.clamp(area.min.y, area.max.y)).floor() as i32, z)
				}
				_ => (px + ai.random().spread(self.horizontal), py, pz + ai.random().spread(self.horizontal)),
			};
			if let Some(point) = standable(ai, x, y, z, self.vertical)
				&& self.area.as_ref().is_none_or(|a| contains(a, point))
				&& distance_sq(point, position) > 1.0
			{
				return Some(point);
			}
		}
		None
	}
}

impl Goal for RandomStroll {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		// A mob outside its area walks back at once.
		let outside = self.area.as_ref().is_some_and(|a| !contains(a, ai.position()));
		if !outside && ai.random().below(self.interval.max(1)) != 0 {
			return false;
		}
		self.point = self.pick(ai);
		self.point.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.ticks < 200 && !ai.mob.navigator.is_done()
	}

	fn start(&mut self, ai: &mut Ai) {
		self.ticks = 0;
		if let Some(point) = self.point {
			ai.walk_to_new(point, self.speed);
		}
	}

	fn tick(&mut self, _ai: &mut Ai) {
		self.ticks += 1;
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

/// Follows a player or an entity (vanilla `FollowOwnerGoal`): it starts when the other is
/// farther than `start_distance`, and stops when it is nearer than `stop_distance`. With
/// `teleport_distance`, a mob that is farther than that teleports next to the other (a pet).
#[derive(Debug, Clone)]
pub struct Follow {
	pub target: EntityRef,
	pub speed: f64,
	/// The default is 5.
	pub start_distance: f64,
	/// The default is 2.
	pub stop_distance: f64,
	/// The default is `None` (no teleport).
	pub teleport_distance: Option<f64>,
}

impl Follow {
	pub fn new(target: impl Into<EntityRef>, speed: f64) -> Self {
		Self {
			target: target.into(),
			speed,
			start_distance: 5.0,
			stop_distance: 2.0,
			teleport_distance: None,
		}
	}

	pub fn with_distances(mut self, start: f64, stop: f64) -> Self {
		self.start_distance = start;
		self.stop_distance = stop;
		self
	}

	pub fn with_teleport(mut self, distance: f64) -> Self {
		self.teleport_distance = Some(distance);
		self
	}

	fn alive(&self, ai: &Ai) -> bool {
		match self.target {
			EntityRef::Player(id) => ai.ctx.players.get(id).is_some_and(|p| !p.is_dead() && p.game_mode != GameMode::Spectator),
			EntityRef::Entity(id) => ai.ctx.entities.get(id).is_some_and(|e| !e.is_dead()),
		}
	}

	/// Teleport next to the target: a free node in the 5 x 5 blocks around it, not the block of
	/// the target.
	fn teleport(&self, ai: &mut Ai, to: Vec3) {
		let (tx, ty, tz) = (to.x.floor() as i32, to.y.floor() as i32, to.z.floor() as i32);
		for _ in 0..10 {
			let (dx, dz) = (ai.random().spread(2), ai.random().spread(2));
			if dx.abs() < 1 && dz.abs() < 1 {
				continue;
			}
			if let Some(point) = standable(ai, tx + dx, ty, tz + dz, 1) {
				ai.stop_walking();
				if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
					let (yaw, pitch) = (e.yaw(), e.pitch());
					e.teleport(point, yaw, pitch);
					e.set_velocity_silent(Vec3::default());
				}
				return;
			}
		}
	}
}

impl Goal for Follow {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		self.alive(ai) && ai.distance_sq(self.target).is_some_and(|d| d > self.start_distance * self.start_distance)
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.alive(ai) && ai.distance_sq(self.target).is_some_and(|d| d > self.stop_distance * self.stop_distance)
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some((_, to)) = ai.ctx.position_of(self.target) else { return };
		ai.look_at_entity(self.target, 10.0, 40.0);
		let d = distance_sq(ai.position(), to);
		if let Some(t) = self.teleport_distance
			&& d > t * t
		{
			self.teleport(ai, to);
		} else {
			ai.walk_to(to, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

type AiCallback = Box<dyn FnOnce(&mut Ai) + Send>;

/// Walks to a point once, then calls `on_arrive`. If the mob cannot get there (no path, or the
/// timeout), it calls `on_fail`. The selector then removes the goal. A goal with a higher
/// priority can stop it for a time; then it walks again.
///
/// ```ignore
/// ai.goals.add(0, MoveTo::new(point, 1.0, |ai| ai.ctx.players.broadcast("I am here")));
/// ```
pub struct MoveTo {
	pub position: Vec3,
	pub speed: f64,
	/// The distance from the point at which the mob is there. The default is 1.
	pub reach: f64,
	/// The largest number of ticks for the walk. The default is `None` (no limit).
	pub timeout: Option<u32>,
	on_arrive: Option<AiCallback>,
	on_fail: Option<AiCallback>,
	done: bool,
	ticks: u32,
}

impl std::fmt::Debug for MoveTo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("MoveTo")
			.field("position", &self.position)
			.field("speed", &self.speed)
			.field("done", &self.done)
			.finish_non_exhaustive()
	}
}

impl MoveTo {
	pub fn new(position: Vec3, speed: f64, on_arrive: impl FnOnce(&mut Ai) + Send + 'static) -> Self {
		Self {
			position,
			speed,
			reach: 1.0,
			timeout: None,
			on_arrive: Some(Box::new(on_arrive)),
			on_fail: None,
			done: false,
			ticks: 0,
		}
	}

	pub fn with_reach(mut self, reach: f64) -> Self {
		self.reach = reach;
		self
	}

	pub fn with_timeout(mut self, ticks: u32) -> Self {
		self.timeout = Some(ticks);
		self
	}

	pub fn on_fail(mut self, on_fail: impl FnOnce(&mut Ai) + Send + 'static) -> Self {
		self.on_fail = Some(Box::new(on_fail));
		self
	}

	fn finish(&mut self, ai: &mut Ai, arrived: bool) {
		self.done = true;
		ai.stop_walking();
		let callback = if arrived {
			self.on_arrive.take()
		} else {
			self.on_fail.take()
		};
		if let Some(callback) = callback {
			callback(ai);
		}
	}
}

impl Goal for MoveTo {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, _ai: &mut Ai) -> bool {
		!self.done
	}

	fn start(&mut self, ai: &mut Ai) {
		ai.walk_to_new(self.position, self.speed);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.ticks += 1;
		if distance_sq(ai.position(), self.position) <= self.reach * self.reach {
			self.finish(ai, true);
		} else if ai.mob.navigator.is_done() || self.timeout.is_some_and(|t| self.ticks > t) {
			self.finish(ai, false);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		if !self.done {
			ai.stop_walking();
		}
	}

	fn is_finished(&self) -> bool {
		self.done
	}
}

// ---------------------------------------------------------------------------------------------
// Attack goals
// ---------------------------------------------------------------------------------------------

/// The vanilla attack reach of a mob: its box made larger on X and Z by this value must touch
/// the box of the target (sqrt(2.04) - 0.6).
pub const ATTACK_REACH: f64 = 0.828_427_124_746_190_1;

/// Walks to the target (`Ai::target`) and hits it (vanilla `MeleeAttackGoal`). A hit is
/// `GameContext::damage` with a `mob_attack` source, an arm swing, and vanilla knockback
/// (`knockback`, 0.4 by default; 0 for none) if the target took damage. The mob hits once in
/// `interval` ticks, when its box (larger by `ATTACK_REACH`) touches the target and it sees the
/// target.
#[derive(Debug, Clone)]
pub struct MeleeAttack {
	pub speed: f64,
	pub damage: f32,
	/// The default is 0.4 (vanilla knockback of a hit).
	pub knockback: f64,
	/// The default is 20.
	pub interval: u32,
	/// Follow the target when the mob does not see it. The default is false.
	pub follow_unseen: bool,
	cooldown: u32,
}

impl MeleeAttack {
	pub fn new(speed: f64, damage: f32) -> Self {
		Self {
			speed,
			damage,
			knockback: 0.4,
			interval: 20,
			follow_unseen: false,
			cooldown: 0,
		}
	}

	pub fn with_knockback(mut self, knockback: f64) -> Self {
		self.knockback = knockback;
		self
	}

	pub fn with_interval(mut self, interval: u32) -> Self {
		self.interval = interval;
		self
	}

	pub fn following_unseen(mut self, follow: bool) -> Self {
		self.follow_unseen = follow;
		self
	}

	fn in_reach(ai: &Ai, target: EntityRef) -> bool {
		let (Some(e), Some(other)) = (ai.ctx.entities.get(ai.entity), bounding_box(ai.ctx, target)) else {
			return false;
		};
		let b = e.bounding_box();
		let reach = Aabb::new(
			Vec3::new(b.min.x - ATTACK_REACH, b.min.y, b.min.z - ATTACK_REACH),
			Vec3::new(b.max.x + ATTACK_REACH, b.max.y, b.max.z + ATTACK_REACH),
		);
		reach.intersects(&other)
	}

	fn attack(&mut self, ai: &mut Ai, target: EntityRef) {
		self.cooldown = self.interval;
		let position = ai.position();
		if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
			e.swing(Hand::Main);
		}
		let taken = ai.ctx.damage(target, self.damage, DamageSource::mob_attack(ai.entity));
		if taken.is_some() {
			knockback(ai.ctx, target, self.knockback, position.x, position.z);
		}
	}
}

impl Goal for MeleeAttack {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		ai.target().is_some_and(|t| is_attackable(ai.ctx, t))
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(target) = ai.target().filter(|t| is_attackable(ai.ctx, *t)) else {
			return false;
		};
		self.follow_unseen || !ai.mob.navigator.is_done() || Self::in_reach(ai, target) || ai.can_see(target)
	}

	fn start(&mut self, ai: &mut Ai) {
		if let Some((_, p)) = ai.target().and_then(|t| ai.ctx.position_of(t)) {
			ai.walk_to_new(p, self.speed);
		}
		self.cooldown = 0;
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(target) = ai.target() else { return };
		let Some((_, p)) = ai.ctx.position_of(target) else { return };
		ai.look_at_entity(target, 30.0, 30.0);
		let seen = ai.can_see(target);
		if self.follow_unseen || seen {
			ai.walk_to(p, self.speed);
		}
		self.cooldown = self.cooldown.saturating_sub(1);
		if self.cooldown == 0 && seen && Self::in_reach(ai, target) {
			self.attack(ai, target);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

type ShootFn = Box<dyn FnMut(&mut Ai, EntityRef, f32) + Send>;

/// Keeps a distance to the target and shoots (vanilla `RangedAttackGoal`). The mob walks to the
/// target until it is in `range` and it saw the target for 5 ticks, then it stands. It shoots
/// when it sees the target, each `min_interval` to `max_interval` ticks (more for a target that
/// is farther). The `shoot` closure makes the projectile: it gets the target and a power from
/// 0.1 to 1 (the distance divided by the range).
pub struct RangedAttack {
	pub speed: f64,
	pub min_interval: u32,
	pub max_interval: u32,
	pub range: f64,
	shoot: ShootFn,
	seen_ticks: i32,
	attack_time: i32,
}

impl std::fmt::Debug for RangedAttack {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("RangedAttack")
			.field("speed", &self.speed)
			.field("range", &self.range)
			.field("attack_time", &self.attack_time)
			.finish_non_exhaustive()
	}
}

impl RangedAttack {
	pub fn new(speed: f64, interval: u32, range: f64, shoot: impl FnMut(&mut Ai, EntityRef, f32) + Send + 'static) -> Self {
		Self {
			speed,
			min_interval: interval,
			max_interval: interval,
			range,
			shoot: Box::new(shoot),
			seen_ticks: 0,
			attack_time: -1,
		}
	}

	pub fn with_interval(mut self, min: u32, max: u32) -> Self {
		self.min_interval = min;
		self.max_interval = max.max(min);
		self
	}

	fn interval_for(&self, f: f64) -> i32 {
		(f * (self.max_interval as f64 - self.min_interval as f64) + self.min_interval as f64).floor() as i32
	}
}

impl Goal for RangedAttack {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		ai.target().is_some_and(|t| is_attackable(ai.ctx, t))
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.seen_ticks = 0;
		self.attack_time = -1;
		ai.stop_walking();
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(target) = ai.target() else { return };
		let (Some(d2), Some((_, p))) = (ai.distance_sq(target), ai.ctx.position_of(target)) else { return };
		let seen = ai.can_see(target);
		if seen {
			self.seen_ticks += 1;
		} else {
			self.seen_ticks = 0;
		}
		if d2 <= self.range * self.range && self.seen_ticks >= 5 {
			ai.stop_walking();
		} else {
			ai.walk_to(p, self.speed);
		}
		ai.look_at_entity(target, 30.0, 30.0);
		self.attack_time -= 1;
		let f = d2.sqrt() / self.range.max(0.1);
		if self.attack_time == 0 {
			if !seen {
				return;
			}
			(self.shoot)(ai, target, f.clamp(0.1, 1.0) as f32);
			self.attack_time = self.interval_for(f);
		} else if self.attack_time < 0 {
			self.attack_time = self.interval_for(f.clamp(0.0, 1.0));
		}
	}
}

/// Runs away from the nearest player or entity of the filter that the mob sees in `range`
/// (vanilla `AvoidEntityGoal`): to a point at most 16 blocks away that is farther from the
/// threat. It walks at `walk_speed`, and at `sprint_speed` when the threat is nearer than
/// `sprint_distance` (7 by default). Players in creative or spectator mode are not threats.
#[derive(Debug, Clone)]
pub struct Flee {
	pub filter: TargetFilter,
	pub range: f64,
	pub walk_speed: f64,
	pub sprint_speed: f64,
	pub sprint_distance: f64,
	threat: Option<EntityRef>,
	point: Option<Vec3>,
}

impl Flee {
	pub fn new(filter: TargetFilter, range: f64, walk_speed: f64, sprint_speed: f64) -> Self {
		Self {
			filter,
			range,
			walk_speed,
			sprint_speed,
			sprint_distance: 7.0,
			threat: None,
			point: None,
		}
	}

	/// A point away from the threat: random points at most 16 blocks away, in the half that is
	/// away from the threat, farther from the threat than the mob.
	fn escape(ai: &mut Ai, threat: Vec3) -> Option<Vec3> {
		let position = ai.position();
		let (ax, az) = (position.x - threat.x, position.z - threat.z);
		let now = distance_sq(position, threat);
		let (px, py, pz) = (position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
		for _ in 0..10 {
			let (dx, dz) = (ai.random().spread(16), ai.random().spread(16));
			if (dx as f64) * ax + (dz as f64) * az < 0.0 {
				continue;
			}
			if let Some(point) = standable(ai, px + dx, py, pz + dz, 7)
				&& distance_sq(point, threat) > now
			{
				return Some(point);
			}
		}
		None
	}
}

impl Goal for Flee {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		let Some(threat) = ai.nearest(&self.filter, self.range, true) else { return false };
		let Some((_, at)) = ai.ctx.position_of(threat) else { return false };
		self.point = Self::escape(ai, at);
		self.threat = Some(threat);
		self.point.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		!ai.mob.navigator.is_done()
	}

	fn start(&mut self, ai: &mut Ai) {
		if let Some(point) = self.point {
			ai.walk_to_new(point, self.walk_speed);
		}
	}

	fn tick(&mut self, ai: &mut Ai) {
		let near = self.threat.and_then(|t| ai.distance_sq(t)).is_some_and(|d| d < self.sprint_distance * self.sprint_distance);
		ai.mob.set_nav_speed(if near {
			self.sprint_speed
		} else {
			self.walk_speed
		});
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.threat = None;
		ai.stop_walking();
	}

	fn sensor_range(&self) -> f64 {
		self.range
	}
}

// ---------------------------------------------------------------------------------------------
// Target goals
// ---------------------------------------------------------------------------------------------

/// The vanilla rule to keep a target: it is the target of the mob, it is attackable, it is in
/// `range`, and (with `must_see`) the mob saw it in the last `memory` ticks.
fn keep_target(ai: &mut Ai, target: EntityRef, range: f64, must_see: bool, unseen: &mut u32, memory: u32) -> bool {
	if ai.target() != Some(target) || !is_attackable(ai.ctx, target) {
		return false;
	}
	if !ai.distance_sq(target).is_some_and(|d| d <= range * range) {
		return false;
	}
	if must_see {
		if ai.can_see(target) {
			*unseen = 0;
		} else {
			*unseen += 1;
			if *unseen > memory {
				return false;
			}
		}
	}
	true
}

/// Makes the nearest player or entity of the filter the target (vanilla
/// `NearestAttackableTargetGoal`). It looks with a chance of 1 in `interval` in each tick (10
/// by default), for an attackable target (`is_attackable`) in `range` that the mob sees (if
/// `must_see`). It keeps the target while it is in range and the mob saw it in the last 60
/// ticks.
#[derive(Debug, Clone)]
pub struct NearestAttackableTarget {
	pub filter: TargetFilter,
	pub range: f64,
	/// The default is true.
	pub must_see: bool,
	/// The default is 10.
	pub interval: u32,
	/// The default is 60.
	pub unseen_memory: u32,
	target: Option<EntityRef>,
	unseen: u32,
}

impl NearestAttackableTarget {
	pub fn new(filter: TargetFilter, range: f64) -> Self {
		Self {
			filter,
			range,
			must_see: true,
			interval: 10,
			unseen_memory: 60,
			target: None,
			unseen: 0,
		}
	}

	/// Target players in `range`.
	pub fn players(range: f64) -> Self {
		Self::new(TargetFilter::players(), range)
	}

	pub fn with_must_see(mut self, must_see: bool) -> Self {
		self.must_see = must_see;
		self
	}

	pub fn with_interval(mut self, interval: u32) -> Self {
		self.interval = interval;
		self
	}
}

impl Goal for NearestAttackableTarget {
	fn flags(&self) -> GoalFlags {
		GoalFlags::TARGET
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if self.interval > 1 && ai.random().below(self.interval) != 0 {
			return false;
		}
		self.target = ai.nearest(&self.filter, self.range, self.must_see);
		self.target.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(target) = self.target else { return false };
		keep_target(ai, target, self.range, self.must_see, &mut self.unseen, self.unseen_memory)
	}

	fn start(&mut self, ai: &mut Ai) {
		if !ai.change_target(self.target, TargetReason::Closest) {
			self.target = None;
		}
		self.unseen = 0;
	}

	fn stop(&mut self, ai: &mut Ai) {
		if self.target.is_some() && ai.target() == self.target {
			ai.change_target(None, TargetReason::Forgotten);
		}
		self.target = None;
	}

	fn sensor_range(&self) -> f64 {
		self.range
	}
}

/// Makes the last attacker of the mob its target (vanilla `HurtByTargetGoal`), when the mob
/// takes damage from a player or an entity that is attackable. With `alert_others`, the mobs of
/// the same type in `range` with no target get the same target. It keeps the target like
/// `NearestAttackableTarget`.
#[derive(Debug, Clone)]
pub struct HurtByTarget {
	/// The default is false.
	pub alert_others: bool,
	/// The range to keep the target and to alert others. The default is 16.
	pub range: f64,
	/// The default is true.
	pub must_see: bool,
	/// The default is 60.
	pub unseen_memory: u32,
	/// Attackers of these types do not become the target.
	pub ignore: Vec<EntityType>,
	last_hurt: Option<u64>,
	target: Option<EntityRef>,
	unseen: u32,
}

impl Default for HurtByTarget {
	fn default() -> Self {
		Self::new()
	}
}

impl HurtByTarget {
	pub fn new() -> Self {
		Self {
			alert_others: false,
			range: 16.0,
			must_see: true,
			unseen_memory: 60,
			ignore: Vec::new(),
			last_hurt: None,
			target: None,
			unseen: 0,
		}
	}

	pub fn alerting_others(mut self) -> Self {
		self.alert_others = true;
		self
	}

	pub fn ignoring(mut self, entity_type: EntityType) -> Self {
		self.ignore.push(entity_type);
		self
	}

	pub fn with_range(mut self, range: f64) -> Self {
		self.range = range;
		self
	}

	fn alert(&self, ai: &mut Ai, attacker: EntityRef) {
		let Some(ty) = ai.ctx.entities.get(ai.entity).map(|e| e.entity_type()) else { return };
		let position = ai.position();
		let others: Vec<_> = ai.mob.sensor.entities().collect();
		for id in others {
			if EntityRef::Entity(id) == attacker {
				continue;
			}
			let Some(other) = ai.ctx.entities.get_mut(id) else { continue };
			if other.entity_type() != ty || distance_sq(position, other.position()) > self.range * self.range {
				continue;
			}
			if other.ai_mut().is_some_and(|other_ai| other_ai.mob.target().is_none()) {
				set_mob_target(ai.ctx, id, Some(attacker), TargetReason::Alerted);
			}
		}
	}
}

impl Goal for HurtByTarget {
	fn flags(&self) -> GoalFlags {
		GoalFlags::TARGET
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		let Some((attacker, tick)) = ai.ctx.health(ai.entity).and_then(|h| h.last_attacker()) else {
			return false;
		};
		if self.last_hurt == Some(tick) || attacker == EntityRef::Entity(ai.entity) || !is_attackable(ai.ctx, attacker) {
			return false;
		}
		if let EntityRef::Entity(id) = attacker
			&& ai.ctx.entities.get(id).is_some_and(|e| self.ignore.contains(&e.entity_type()))
		{
			return false;
		}
		self.last_hurt = Some(tick);
		self.target = Some(attacker);
		true
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(target) = self.target else { return false };
		keep_target(ai, target, self.range, self.must_see, &mut self.unseen, self.unseen_memory)
	}

	fn start(&mut self, ai: &mut Ai) {
		if !ai.change_target(self.target, TargetReason::HurtBy) {
			self.target = None;
		}
		self.unseen = 0;
		if self.alert_others
			&& let Some(attacker) = self.target
		{
			self.alert(ai, attacker);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		if self.target.is_some() && ai.target() == self.target {
			ai.change_target(None, TargetReason::Forgotten);
		}
		self.target = None;
	}

	fn sensor_range(&self) -> f64 {
		if self.alert_others {
			self.range
		} else {
			0.0
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Fluids and doors
// ---------------------------------------------------------------------------------------------

/// Swims up in water and lava (vanilla `FloatGoal`): while the fluid is 0.4 blocks above the
/// feet (or at the eyes, for a small mob), the mob wants to go up with a chance of 0.8 in each
/// tick (`JumpControl`, so `Physics::jumping`). When it is added, the navigator can swim across
/// water (`PathOptions::can_float`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Float;

impl Goal for Float {
	fn flags(&self) -> GoalFlags {
		GoalFlags::JUMP
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		let Some(e) = ai.ctx.entities.get(ai.entity) else { return false };
		if !e.physics().is_some_and(|p| p.in_water() || p.in_lava()) {
			return false;
		}
		let p = e.position();
		let threshold = eye_height(e.entity_type()).min(0.4);
		let pos = BlockPos::new(p.x.floor() as i32, (p.y + threshold).floor() as i32, p.z.floor() as i32);
		ai.ctx.instances.get(e.instance()).and_then(|w| w.get_block(pos)).is_some_and(|s| block_flags(s) & (WATER | LAVA) != 0)
	}

	fn tick(&mut self, ai: &mut Ai) {
		if ai.random().chance(0.8) {
			ai.mob.jump_control.jump();
		}
	}

	fn on_add(&mut self, mob: &mut Mob) {
		mob.navigator.options.can_float = true;
	}
}

/// Closes the doors that the mob opened (the vanilla `OpenDoorGoal` that closes the door): a
/// door closes `delay` ticks after the mob opened it, when the mob is out of the door block and
/// no player or entity is in it. Use it with `AiBehavior::with_open_doors`. It has no flags.
#[derive(Debug, Clone)]
pub struct CloseDoors {
	/// The default is 20 ticks.
	pub delay: u64,
}

impl Default for CloseDoors {
	fn default() -> Self {
		Self::new()
	}
}

impl CloseDoors {
	pub fn new() -> Self {
		Self {
			delay: 20,
		}
	}
}

impl Goal for CloseDoors {
	fn flags(&self) -> GoalFlags {
		GoalFlags::NONE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		!ai.mob.opened_doors.is_empty()
	}

	fn tick(&mut self, ai: &mut Ai) {
		let (now, position, instance) = (ai.ctx.tick, ai.position(), ai.instance());
		let doors = std::mem::take(&mut ai.mob.opened_doors);
		let mut keep = Vec::new();
		for (pos, opened) in doors {
			let center = Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
			let (dx, dz) = (center.x - position.x, center.z - position.z);
			// A door far away (the mob was moved) is forgotten.
			if dx * dx + dz * dz > 16.0 * 16.0 {
				continue;
			}
			if now.saturating_sub(opened) < self.delay || is_occupied(ai, pos) {
				keep.push((pos, opened));
				continue;
			}
			if let Some(world) = ai.ctx.instances.get_mut(instance) {
				set_door_open(world, pos, false);
			}
		}
		ai.mob.opened_doors = keep;
	}
}

/// True if a player or an entity (the mob too) is in the two blocks of a door.
fn is_occupied(ai: &Ai, pos: BlockPos) -> bool {
	let door = Aabb::new(
		Vec3::new(pos.x as f64, pos.y as f64, pos.z as f64),
		Vec3::new(pos.x as f64 + 1.0, pos.y as f64 + 2.0, pos.z as f64 + 1.0),
	);
	let Some(world) = ai.ctx.instances.get(ai.instance()) else { return false };
	world
		.entity_grid()
		.near(ChunkPos::new(pos.x >> 4, pos.z >> 4), 1)
		.chain(std::iter::once(EntityRef::Entity(ai.entity)))
		.filter_map(|other| bounding_box(ai.ctx, other))
		.any(|b| b.intersects(&door))
}
