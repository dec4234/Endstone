//! Entity AI: goals with priorities, the move, look and jump controls, and sensors. It uses the
//! same model as vanilla mobs (the goal selector), with no ECS types.
//!
//! - A `Goal` is one thing that a mob can do (walk around, attack, look at a player). It has
//!   flags (`GoalFlags`): the parts of the mob that it uses (move, look, jump, target).
//! - A `GoalSelector` holds goals with priorities. A lower number is a higher priority. In each
//!   tick, a goal that can start takes the flags that it needs from goals with a lower priority.
//!   Goals with different flags run at the same time.
//! - An `AiBehavior` is an `EntityBehavior` with two selectors (`goals` for actions, `targets`
//!   for the choice of a target), the controls, and a sensor. Give it to an entity with
//!   `Entity::with_ai`.
//! - The controls (`MoveControl`, `LookControl`, `JumpControl`) move the mob with physics and
//!   turn its head smoothly. The `Navigator` gives the move control the next point of a path.
//! - The `Sensor` finds the players and the living entities near the mob each `interval` ticks
//!   (not each tick) with the spatial grid of the instance.
//!
//! ```ignore
//! use scaffolding::entity::ai::*;
//! let ty = EntityType::from_name("zombie").unwrap();
//! let ai = AiBehavior::new(ty)
//!     .goal(2, MeleeAttack::new(1.0, 3.0))
//!     .goal(7, RandomStroll::new(1.0))
//!     .goal(8, LookAtPlayer::new(8.0))
//!     .target_goal(1, HurtByTarget::new())
//!     .target_goal(2, NearestAttackableTarget::new(TargetFilter::players(), 16.0));
//! ctx.spawn_entity(instance, Entity::new(ty, position).with_ai(ai));
//! ```
//!
//! The goals in `goals` are general: lobby NPCs, pets, minigame mobs. The vanilla goal sets of
//! each mob type are in `scaffolding-vanilla`.

mod control;
pub mod goals;
mod sensor;
#[cfg(test)]
mod tests;

pub use control::{JumpControl, LookControl, MoveControl, MoveOperation};
pub use goals::{CloseDoors, Flee, Float, Follow, HurtByTarget, LookAtPlayer, MeleeAttack, MoveTo, NearestAttackableTarget, RandomLookAround, RandomStroll, RangedAttack};
pub use sensor::Sensor;

use crate::entity::path::{Navigator, NodeKind};
use crate::entity::physics::Aabb;
use crate::entity::{EntityBehavior, EntityId, EntityRef, EntityType};
use crate::event::{Event, MobTargetChange, TargetReason};
use crate::game::GameContext;
use crate::instance::block::{BlockPos, block_name, property, with_property};
use crate::instance::{Instance, InstanceId};
use crate::player::gamemode::GameMode;
use crate::player::{Hand, PlayerId, Vec3};
use sandstone::protocol::game::world::block_physics::collision_shape;
use std::any::{Any, TypeId};
use std::fmt::{Debug, Formatter};
use std::ops::BitOr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------------------------------------
// Goals and the goal selector
// ---------------------------------------------------------------------------------------------

/// The parts of a mob that a goal uses. Two goals with a flag in common cannot run at the same
/// time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GoalFlags(u8);

impl GoalFlags {
	pub const NONE: GoalFlags = GoalFlags(0);
	/// The goal walks (the navigator and the move control).
	pub const MOVE: GoalFlags = GoalFlags(1);
	/// The goal turns the head (the look control).
	pub const LOOK: GoalFlags = GoalFlags(2);
	/// The goal jumps (the jump control).
	pub const JUMP: GoalFlags = GoalFlags(4);
	/// The goal chooses the target of the mob.
	pub const TARGET: GoalFlags = GoalFlags(8);
	const ALL: [GoalFlags; 4] = [Self::MOVE, Self::LOOK, Self::JUMP, Self::TARGET];

	pub fn contains(self, other: GoalFlags) -> bool {
		self.0 & other.0 == other.0
	}

	pub fn intersects(self, other: GoalFlags) -> bool {
		self.0 & other.0 != 0
	}

	pub fn is_empty(self) -> bool {
		self.0 == 0
	}
}

impl BitOr for GoalFlags {
	type Output = GoalFlags;

	fn bitor(self, rhs: GoalFlags) -> GoalFlags {
		GoalFlags(self.0 | rhs.0)
	}
}

impl Debug for GoalFlags {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		let names: Vec<&str> = [(Self::MOVE, "MOVE"), (Self::LOOK, "LOOK"), (Self::JUMP, "JUMP"), (Self::TARGET, "TARGET")]
			.into_iter()
			.filter(|(flag, _)| self.contains(*flag))
			.map(|(_, name)| name)
			.collect();
		write!(f, "GoalFlags({})", names.join(" | "))
	}
}

/// One thing that a mob can do. All methods get the `Ai` of the mob: the game, the entity ID,
/// and the controls.
///
/// The selector calls `can_start` for a goal that does not run, and `can_continue` for a goal
/// that runs, in each tick. A goal that runs gets `start` once, then `tick` in each tick, then
/// `stop` once (when it cannot continue, or a goal with a higher priority takes its flags).
pub trait Goal: Send + 'static {
	/// The parts of the mob that this goal uses.
	fn flags(&self) -> GoalFlags;

	/// True if the goal can start now.
	fn can_start(&mut self, ai: &mut Ai) -> bool;

	/// True if the goal can run for one more tick. The default is `can_start`.
	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.can_start(ai)
	}

	fn start(&mut self, _ai: &mut Ai) {}

	fn tick(&mut self, _ai: &mut Ai) {}

	fn stop(&mut self, _ai: &mut Ai) {}

	/// False if a goal with a higher priority must not stop this goal. The default is true.
	fn is_interruptible(&self) -> bool {
		true
	}

	/// True if the goal will never run again. The selector removes it when it does not run.
	fn is_finished(&self) -> bool {
		false
	}

	/// The range in blocks that this goal looks for players and entities in. The sensor of the
	/// `AiBehavior` uses the largest range of its goals.
	fn sensor_range(&self) -> f64 {
		0.0
	}

	/// Called once when the goal is added to an `AiBehavior`, to set up the mob (for example,
	/// `Float` lets the navigator swim across water).
	fn on_add(&mut self, _mob: &mut Mob) {}
}

struct Entry {
	priority: i32,
	goal: Box<dyn Goal>,
	type_id: TypeId,
	name: &'static str,
	running: bool,
	removed: bool,
}

/// A list of goals with priorities (a lower number is a higher priority). See the module
/// documentation.
#[derive(Default)]
pub struct GoalSelector {
	entries: Vec<Entry>,
	disabled: GoalFlags,
}

impl Debug for GoalSelector {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_list().entries(self.entries.iter().map(|e| (e.priority, e.name, e.running))).finish()
	}
}

impl GoalSelector {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a goal. Goals with the same priority keep the order in which they were added.
	pub fn add<G: Goal>(&mut self, priority: i32, goal: G) -> &mut Self {
		let at = self.entries.iter().position(|e| e.priority > priority).unwrap_or(self.entries.len());
		self.entries.insert(
			at,
			Entry {
				priority,
				goal: Box::new(goal),
				type_id: TypeId::of::<G>(),
				name: std::any::type_name::<G>(),
				running: false,
				removed: false,
			},
		);
		self
	}

	/// Remove all goals of the type `G`. A goal that runs gets `stop` in the next tick.
	pub fn remove<G: Goal>(&mut self) {
		for e in &mut self.entries {
			if e.type_id == TypeId::of::<G>() {
				e.removed = true;
			}
		}
	}

	/// Remove all goals. A goal that runs gets `stop` in the next tick.
	pub fn clear(&mut self) {
		for e in &mut self.entries {
			e.removed = true;
		}
	}

	/// True if a goal of the type `G` runs now.
	pub fn is_running<G: Goal>(&self) -> bool {
		self.entries.iter().any(|e| e.running && e.type_id == TypeId::of::<G>())
	}

	/// The type names of the goals that run now (for debug output).
	pub fn running(&self) -> impl Iterator<Item = &'static str> + '_ {
		self.entries.iter().filter(|e| e.running).map(|e| e.name)
	}

	/// The number of goals.
	pub fn len(&self) -> usize {
		self.entries.iter().filter(|e| !e.removed).count()
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	/// Goals with one of these flags do not run (for example `MOVE` while the mob rides
	/// something). Goals that run with a disabled flag stop in the next tick.
	pub fn set_disabled(&mut self, flags: GoalFlags) {
		self.disabled = flags;
	}

	pub fn disabled(&self) -> GoalFlags {
		self.disabled
	}

	/// Stop all goals that run.
	pub fn stop_all(&mut self, ai: &mut Ai) {
		for e in &mut self.entries {
			if e.running {
				e.running = false;
				e.goal.stop(ai);
			}
		}
	}

	/// One tick: stop the goals that cannot continue, start the goals that can start, and tick
	/// the goals that run.
	pub fn tick(&mut self, ai: &mut Ai) {
		// Stop.
		for e in &mut self.entries {
			if e.running && (e.removed || e.goal.flags().intersects(self.disabled) || !e.goal.can_continue(ai)) {
				e.running = false;
				e.goal.stop(ai);
			}
		}
		self.entries.retain(|e| e.running || !(e.removed || e.goal.is_finished()));

		// Start, in priority order.
		for i in 0..self.entries.len() {
			let (priority, flags) = {
				let e = &self.entries[i];
				if e.running || e.removed {
					continue;
				}
				(e.priority, e.goal.flags())
			};
			if flags.intersects(self.disabled) {
				continue;
			}
			// Each flag must be free, or held by an interruptible goal with a lower priority.
			let mut holders = Vec::new();
			let free = GoalFlags::ALL.iter().filter(|f| flags.contains(**f)).all(|flag| match self.holder(*flag) {
				None => true,
				Some(h) => {
					let holder = &self.entries[h];
					if holder.goal.is_interruptible() && holder.priority > priority {
						holders.push(h);
						true
					} else {
						false
					}
				}
			});
			if !free || !self.entries[i].goal.can_start(ai) {
				continue;
			}
			for h in holders {
				if self.entries[h].running {
					self.entries[h].running = false;
					self.entries[h].goal.stop(ai);
				}
			}
			self.entries[i].running = true;
			self.entries[i].goal.start(ai);
		}

		// Tick.
		for e in &mut self.entries {
			if e.running {
				e.goal.tick(ai);
			}
		}
	}

	/// The index of the goal that runs with this flag.
	fn holder(&self, flag: GoalFlags) -> Option<usize> {
		self.entries.iter().position(|e| e.running && e.goal.flags().contains(flag))
	}
}

// ---------------------------------------------------------------------------------------------
// The mob and the AI context
// ---------------------------------------------------------------------------------------------

/// A small random number generator (xorshift), one for each mob.
#[derive(Debug, Clone)]
pub struct Random(u64);

impl Random {
	pub fn new(seed: u64) -> Self {
		// splitmix64, so that near seeds give different sequences.
		let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
		z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
		z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
		Self((z ^ (z >> 31)) | 1)
	}

	/// A generator with a new seed each time.
	pub fn from_counter() -> Self {
		static NEXT: AtomicU64 = AtomicU64::new(0x5EED);
		Self::new(NEXT.fetch_add(1, Ordering::Relaxed))
	}

	pub fn next_u64(&mut self) -> u64 {
		let mut x = self.0;
		x ^= x << 13;
		x ^= x >> 7;
		x ^= x << 17;
		self.0 = x;
		x.wrapping_mul(0x2545_F491_4F6C_DD1D)
	}

	/// A number from 0 to `n - 1` (0 if `n` is 0).
	pub fn below(&mut self, n: u32) -> u32 {
		if n == 0 {
			0
		} else {
			((self.next_u64() >> 32) % n as u64) as u32
		}
	}

	/// A number from 0 (included) to 1 (not included).
	pub fn float(&mut self) -> f64 {
		(self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
	}

	/// True with the probability `p`.
	pub fn chance(&mut self, p: f64) -> bool {
		self.float() < p
	}

	/// A number from `min` to `max`.
	pub fn range(&mut self, min: f64, max: f64) -> f64 {
		min + self.float() * (max - min)
	}

	/// A number from `-n` to `n` (both included).
	pub fn spread(&mut self, n: i32) -> i32 {
		self.below((2 * n.max(0) + 1) as u32) as i32 - n.max(0)
	}
}

/// The state of a mob that all goals share: the controls, the navigator, the sensor and the
/// target.
#[derive(Debug)]
pub struct Mob {
	pub navigator: Navigator,
	pub move_control: MoveControl,
	pub look_control: LookControl,
	pub jump_control: JumpControl,
	pub sensor: Sensor,
	pub random: Random,
	/// The vanilla movement speed attribute (for example 0.23 for a zombie). A goal walks at this
	/// speed times its speed modifier. See `EntityType::movement_speed`.
	pub movement_speed: f64,
	/// The navigator opens the doors on its path (see `AiBehavior::with_open_doors`). A mob
	/// with paths through doors (`PathOptions::open_doors`) that does not open them can break them
	/// with a goal instead (a zombie).
	pub opens_doors: bool,
	/// The doors that the mob opened, and the tick when it opened them (for `CloseDoors`).
	pub opened_doors: Vec<(BlockPos, u64)>,
	/// The speed modifier of the navigator (from `Ai::walk_to`).
	nav_speed: f64,
	target: Option<EntityRef>,
}

impl Mob {
	pub fn new(entity_type: EntityType) -> Self {
		Self {
			navigator: Navigator::for_type(entity_type),
			move_control: MoveControl::new(),
			look_control: LookControl::new(),
			jump_control: JumpControl::new(),
			sensor: Sensor::new(),
			random: Random::from_counter(),
			movement_speed: entity_type.movement_speed(),
			opens_doors: false,
			opened_doors: Vec::new(),
			nav_speed: 1.0,
			target: None,
		}
	}

	/// The target of the mob (the entity that it attacks). The target goals set it.
	pub fn target(&self) -> Option<EntityRef> {
		self.target
	}

	/// Set the target with no `MobTargetChange` event. Goals use `Ai::set_target`, which fires
	/// the event.
	pub fn set_target(&mut self, target: Option<EntityRef>) {
		self.target = target;
	}

	/// The speed modifier of the navigator.
	pub fn nav_speed(&self) -> f64 {
		self.nav_speed
	}

	pub fn set_nav_speed(&mut self, speed: f64) {
		if speed.is_finite() {
			self.nav_speed = speed.max(0.0);
		}
	}

	/// The navigation, then the move, look and jump controls (after the goals).
	fn tick_controls(&mut self, ctx: &mut GameContext, entity: EntityId) {
		let point = self.navigator.tick(ctx, entity);
		if self.opens_doors
			&& self.navigator.options.open_doors
			&& let Some(node) = self.navigator.next_node().copied()
			&& node.kind == NodeKind::Door
			&& open_door(ctx, entity, node.pos)
			&& !self.opened_doors.iter().any(|(p, _)| *p == node.pos)
		{
			self.opened_doors.push((node.pos, ctx.tick));
		}
		if let Some(point) = point {
			self.move_control.move_to(point, self.nav_speed);
		}
		let walking = !self.navigator.is_done();
		self.move_control.tick(ctx, entity, self.movement_speed, &mut self.jump_control, &self.navigator.options);
		self.look_control.tick(ctx, entity, walking, walking || self.move_control.is_moving());
		self.jump_control.tick(ctx, entity);
	}
}

/// Open the two halves of a closed door (not iron) when the entity is near it. Returns true if
/// a half opened.
fn open_door(ctx: &mut GameContext, entity: EntityId, pos: BlockPos) -> bool {
	let Some(e) = ctx.entities.get(entity) else { return false };
	let (position, instance) = (e.position(), e.instance());
	let (dx, dz) = (pos.x as f64 + 0.5 - position.x, pos.z as f64 + 0.5 - position.z);
	if dx * dx + dz * dz > 2.0 * 2.0 {
		return false;
	}
	let Some(inst) = ctx.instances.get_mut(instance) else { return false };
	set_door_open(inst, pos, true)
}

/// Open or close the two halves of a door that a mob can open (not iron) at `pos` (the lower
/// half). Returns true if a half changed.
pub fn set_door_open(instance: &mut Instance, pos: BlockPos, open: bool) -> bool {
	let (from, to) = if open {
		("false", "true")
	} else {
		("true", "false")
	};
	let mut changed = false;
	for y in [pos.y, pos.y + 1] {
		let at = BlockPos::new(pos.x, y, pos.z);
		if let Some(state) = instance.get_block(at)
			&& block_name(state).is_some_and(|n| n.ends_with("_door") && n != "minecraft:iron_door")
			&& property(state, "open") == Some(from)
			&& let Some(next) = with_property(state, "open", to)
		{
			changed |= instance.set_block(at, next);
		}
	}
	changed
}

/// What a goal gets: the game, the mob entity, and the shared state of the mob.
pub struct Ai<'a> {
	pub ctx: &'a mut GameContext,
	pub entity: EntityId,
	pub mob: &'a mut Mob,
}

impl Ai<'_> {
	/// The position of the mob (the feet).
	pub fn position(&self) -> Vec3 {
		self.ctx.entities.get(self.entity).map(|e| e.position()).unwrap_or_default()
	}

	pub fn instance(&self) -> InstanceId {
		self.ctx.entities.get(self.entity).map(|e| e.instance()).unwrap_or_default()
	}

	/// The eye position of the mob.
	pub fn eye_position(&self) -> Vec3 {
		eye_position(self.ctx, self.entity.into()).unwrap_or_default()
	}

	pub fn target(&self) -> Option<EntityRef> {
		self.mob.target
	}

	/// Set the target (`TargetReason::Custom`). See `change_target`.
	pub fn set_target(&mut self, target: Option<EntityRef>) {
		self.change_target(target, TargetReason::Custom);
	}

	/// Set the target, after the `MobTargetChange` event: a listener can change the new target
	/// or cancel the change. Returns true if the target is now the target from the event.
	pub fn change_target(&mut self, target: Option<EntityRef>, reason: TargetReason) -> bool {
		match fire_target_change(self.ctx, self.entity, self.mob.target, target, reason) {
			Some(target) => {
				self.mob.target = target;
				true
			}
			None => false,
		}
	}

	/// The squared distance from the mob to a player or an entity, or `None` if the other is
	/// not in the same instance.
	pub fn distance_sq(&self, other: EntityRef) -> Option<f64> {
		let (instance, p) = self.ctx.position_of(other)?;
		(instance == self.instance()).then(|| distance_sq(self.position(), p))
	}

	/// Walk to a point with the navigator, at `speed` times the movement speed. Call it again
	/// with a new point to follow a target that moves: the navigator keeps its path for a small
	/// move.
	pub fn walk_to(&mut self, point: Vec3, speed: f64) {
		self.mob.navigator.set_goal(point);
		self.mob.set_nav_speed(speed);
	}

	/// Walk to a new point: forget the old path first.
	pub fn walk_to_new(&mut self, point: Vec3, speed: f64) {
		self.mob.navigator.stop();
		self.walk_to(point, speed);
	}

	/// Stop the navigator.
	pub fn stop_walking(&mut self) {
		self.mob.navigator.stop();
	}

	/// Turn the head to a point (with the default speeds of the look control).
	pub fn look_at(&mut self, point: Vec3) {
		self.mob.look_control.look_at(point);
	}

	/// Turn the head to the eyes of a player or an entity.
	pub fn look_at_entity(&mut self, other: EntityRef, yaw_speed: f32, pitch_speed: f32) {
		if let Some(eye) = eye_position(self.ctx, other) {
			self.mob.look_control.look_at_with(eye, yaw_speed, pitch_speed);
		}
	}

	/// True if the mob sees the eyes of the other (no block with a collision shape between the
	/// eyes). The result is cached for one tick.
	pub fn can_see(&mut self, other: EntityRef) -> bool {
		self.mob.sensor.can_see(self.ctx, self.entity, other)
	}

	/// The nearest player or living entity from the last scan of the sensor that matches the
	/// filter, is attackable (`is_attackable`) and is at most `range` blocks away now. With
	/// `must_see`, the mob must see it.
	pub fn nearest(&mut self, filter: &TargetFilter, range: f64, must_see: bool) -> Option<EntityRef> {
		let position = self.position();
		let instance = self.instance();
		let mut found: Vec<(EntityRef, f64)> = self
			.mob
			.sensor
			.candidates()
			.filter(|other| *other != EntityRef::Entity(self.entity))
			.filter_map(|other| {
				let (inst, p) = self.ctx.position_of(other)?;
				let d = distance_sq(position, p);
				(inst == instance && d <= range * range).then_some((other, d))
			})
			.filter(|(other, _)| is_attackable(self.ctx, *other) && filter.matches(self.ctx, *other))
			.collect();
		found.sort_by(|a, b| a.1.total_cmp(&b.1));
		found.into_iter().map(|(other, _)| other).find(|other| !must_see || self.can_see(*other))
	}

	/// The nearest player (not a spectator) at most `range` blocks away, from the last scan of
	/// the sensor.
	pub fn nearest_player(&self, range: f64) -> Option<PlayerId> {
		let position = self.position();
		let instance = self.instance();
		self.mob
			.sensor
			.players()
			.filter_map(|id| {
				let p = self.ctx.players.get(id)?;
				let d = distance_sq(position, p.position);
				(p.instance() == instance && p.game_mode != GameMode::Spectator && !p.is_dead() && d <= range * range).then_some((id, d))
			})
			.min_by(|a, b| a.1.total_cmp(&b.1))
			.map(|(id, _)| id)
	}

	pub fn random(&mut self) -> &mut Random {
		&mut self.mob.random
	}
}

/// Fire `MobTargetChange` for a change from `previous` to `target`. Returns the new target, or
/// `None` if a listener cancelled the change. No event fires when the target does not change.
pub(crate) fn fire_target_change(ctx: &mut GameContext, entity: EntityId, previous: Option<EntityRef>, target: Option<EntityRef>, reason: TargetReason) -> Option<Option<EntityRef>> {
	if previous == target || !ctx.events.has_listeners::<MobTargetChange>() {
		return Some(target);
	}
	let instance = ctx.entities.get(entity).map(|e| e.instance()).unwrap_or_default();
	let mut event = MobTargetChange::new(entity, instance, previous, target, reason);
	ctx.fire(&mut event);
	if event.is_cancelled() && reason != TargetReason::TargetLost {
		None
	} else if reason == TargetReason::TargetLost {
		Some(None)
	} else {
		Some(event.target)
	}
}

/// Set the target of another mob with AI (not the mob in its AI tick), after the
/// `MobTargetChange` event. Returns false if the entity has no AI or a listener cancelled the
/// change.
pub fn set_mob_target(ctx: &mut GameContext, entity: EntityId, target: Option<EntityRef>, reason: TargetReason) -> bool {
	let Some(previous) = ctx.entities.get_mut(entity).and_then(|e| e.ai_mut()).map(|ai| ai.mob.target) else {
		return false;
	};
	let Some(target) = fire_target_change(ctx, entity, previous, target, reason) else { return false };
	match ctx.entities.get_mut(entity).and_then(|e| e.ai_mut()) {
		Some(ai) => {
			ai.mob.target = target;
			true
		}
		None => false,
	}
}

// ---------------------------------------------------------------------------------------------
// The behavior
// ---------------------------------------------------------------------------------------------

type InteractHandler = Box<dyn FnMut(&mut GameContext, EntityId, PlayerId, Hand) + Send>;
type AttackHandler = Box<dyn FnMut(&mut GameContext, EntityId, PlayerId) + Send>;

/// An `EntityBehavior` with AI: a goal selector for actions (`goals`), one for targets
/// (`targets`), and the mob state (`mob`). Each tick: the sensor, the target goals, the goals,
/// the navigator, then the move, look and jump controls. The physics step then moves the
/// entity.
///
/// Use `Entity::with_ai` to give it to an entity, and `Entity::ai_mut` to change it later (for
/// example to add a goal).
pub struct AiBehavior {
	pub goals: GoalSelector,
	pub targets: GoalSelector,
	pub mob: Mob,
	on_interact: Option<InteractHandler>,
	on_attack: Option<AttackHandler>,
}

impl Debug for AiBehavior {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("AiBehavior")
			.field("goals", &self.goals)
			.field("targets", &self.targets)
			.field("mob", &self.mob)
			.finish_non_exhaustive()
	}
}

impl AiBehavior {
	/// AI with no goals, with the controls and the navigator for an entity type.
	pub fn new(entity_type: EntityType) -> Self {
		Self {
			goals: GoalSelector::new(),
			targets: GoalSelector::new(),
			mob: Mob::new(entity_type),
			on_interact: None,
			on_attack: None,
		}
	}

	/// Add an action goal (see `GoalSelector::add`).
	pub fn goal<G: Goal>(mut self, priority: i32, goal: G) -> Self {
		self.add_goal(priority, goal);
		self
	}

	/// Add a target goal (see `GoalSelector::add`).
	pub fn target_goal<G: Goal>(mut self, priority: i32, goal: G) -> Self {
		self.add_target_goal(priority, goal);
		self
	}

	pub fn add_goal<G: Goal>(&mut self, priority: i32, mut goal: G) {
		self.mob.sensor.range = self.mob.sensor.range.max(goal.sensor_range());
		goal.on_add(&mut self.mob);
		self.goals.add(priority, goal);
	}

	pub fn add_target_goal<G: Goal>(&mut self, priority: i32, mut goal: G) {
		self.mob.sensor.range = self.mob.sensor.range.max(goal.sensor_range());
		goal.on_add(&mut self.mob);
		self.targets.add(priority, goal);
	}

	/// Set the movement speed attribute (see `Mob::movement_speed`).
	pub fn with_movement_speed(mut self, speed: f64) -> Self {
		self.mob.movement_speed = speed;
		self
	}

	/// Let the navigator open doors (not iron doors). Add `CloseDoors` to close them after the
	/// mob goes through.
	pub fn with_open_doors(mut self, open_doors: bool) -> Self {
		self.mob.navigator.options.open_doors = open_doors;
		self.mob.opens_doors = open_doors;
		self
	}

	/// Let the navigator climb ladders, vines and scaffolding.
	pub fn with_climbing(mut self, climb: bool) -> Self {
		self.mob.navigator.options.climb = climb;
		self
	}

	/// Run `handler` when a player right-clicks the entity (for example, to open a menu). The
	/// vanilla client sends one click for each hand, so check the hand.
	pub fn on_interact(mut self, handler: impl FnMut(&mut GameContext, EntityId, PlayerId, Hand) + Send + 'static) -> Self {
		self.on_interact = Some(Box::new(handler));
		self
	}

	/// Run `handler` when a player left-clicks (attacks) the entity, after the
	/// `PlayerAttackEntity` listeners (for example the damage of a PvP plugin).
	pub fn on_attack(mut self, handler: impl FnMut(&mut GameContext, EntityId, PlayerId) + Send + 'static) -> Self {
		self.on_attack = Some(Box::new(handler));
		self
	}
}

impl EntityBehavior for AiBehavior {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		let Some(e) = ctx.entities.get(entity) else { return };
		let (instance, riding) = (e.instance(), e.vehicle().is_some());
		// A target that left, died or went to another instance is not a target.
		if let Some(target) = self.mob.target
			&& (!ctx.position_of(target).is_some_and(|(i, _)| i == instance) || ctx.health(target).is_some_and(|h| h.is_dead()))
		{
			fire_target_change(ctx, entity, Some(target), None, TargetReason::TargetLost);
			self.mob.target = None;
		}
		self.goals.set_disabled(if riding {
			GoalFlags::MOVE | GoalFlags::JUMP
		} else {
			GoalFlags::NONE
		});
		self.mob.sensor.update(ctx, entity);
		let mut ai = Ai {
			ctx,
			entity,
			mob: &mut self.mob,
		};
		self.targets.tick(&mut ai);
		self.goals.tick(&mut ai);
		if !riding {
			self.mob.tick_controls(ctx, entity);
		}
	}

	fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, player: PlayerId, hand: Hand) {
		if let Some(handler) = &mut self.on_interact {
			handler(ctx, entity, player, hand);
		}
	}

	fn attack(&mut self, ctx: &mut GameContext, entity: EntityId, player: PlayerId) {
		if let Some(handler) = &mut self.on_attack {
			handler(ctx, entity, player);
		}
	}

	fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
		Some(self)
	}
}

// ---------------------------------------------------------------------------------------------
// Targets
// ---------------------------------------------------------------------------------------------

type TargetTest = Arc<dyn Fn(&GameContext, EntityRef) -> bool + Send + Sync>;

/// Which players and entities a goal looks for (targets, or entities to flee from).
#[derive(Clone, Default)]
pub struct TargetFilter {
	players: bool,
	types: Vec<EntityType>,
	all_living: bool,
	test: Option<TargetTest>,
}

impl Debug for TargetFilter {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("TargetFilter")
			.field("players", &self.players)
			.field("types", &self.types)
			.field("all_living", &self.all_living)
			.field("test", &self.test.is_some())
			.finish()
	}
}

impl TargetFilter {
	/// Players.
	pub fn players() -> Self {
		Self {
			players: true,
			..Self::default()
		}
	}

	/// Entities of these types.
	pub fn types(types: impl IntoIterator<Item = EntityType>) -> Self {
		Self {
			types: types.into_iter().collect(),
			..Self::default()
		}
	}

	/// All living entities, but not players.
	pub fn living() -> Self {
		Self {
			all_living: true,
			..Self::default()
		}
	}

	/// Players too.
	pub fn or_players(mut self) -> Self {
		self.players = true;
		self
	}

	/// Entities of this type too.
	pub fn or_type(mut self, entity_type: EntityType) -> Self {
		self.types.push(entity_type);
		self
	}

	/// Only players and entities for which `test` is true too (for example, not on the same
	/// team).
	pub fn with(mut self, test: impl Fn(&GameContext, EntityRef) -> bool + Send + Sync + 'static) -> Self {
		self.test = Some(Arc::new(test));
		self
	}

	pub fn matches(&self, ctx: &GameContext, other: EntityRef) -> bool {
		let kind = match other {
			EntityRef::Player(_) => self.players,
			EntityRef::Entity(id) => ctx
				.entities
				.get(id)
				.is_some_and(|e| (self.all_living && e.entity_type().is_living()) || self.types.contains(&e.entity_type())),
		};
		kind && self.test.as_ref().is_none_or(|t| t(ctx, other))
	}
}

/// True if a mob can attack the target: a player that is alive and in survival or adventure
/// mode, or a living entity that is alive and not invulnerable.
pub fn is_attackable(ctx: &GameContext, target: EntityRef) -> bool {
	match target {
		EntityRef::Player(id) => ctx.players.get(id).is_some_and(|p| !p.is_dead() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure)),
		EntityRef::Entity(id) => ctx.entities.get(id).is_some_and(|e| !e.is_invulnerable() && e.health().is_some_and(|h| !h.is_dead())),
	}
}

/// The eye height of an entity type: 1.62 for players, else 0.85 of the height (the vanilla
/// default).
pub fn eye_height(entity_type: EntityType) -> f64 {
	if entity_type == EntityType::player() {
		1.62
	} else {
		entity_type.size().1 * 0.85
	}
}

/// The eye position of a player or an entity.
pub fn eye_position(ctx: &GameContext, target: EntityRef) -> Option<Vec3> {
	match target {
		EntityRef::Player(id) => ctx.players.get(id).map(|p| p.eye_position()),
		EntityRef::Entity(id) => ctx.entities.get(id).map(|e| {
			let p = e.position();
			Vec3::new(p.x, p.y + eye_height(e.entity_type()), p.z)
		}),
	}
}

/// The bounding box of a player or an entity.
pub fn bounding_box(ctx: &GameContext, target: EntityRef) -> Option<Aabb> {
	match target {
		EntityRef::Player(id) => ctx.players.get(id).map(|p| {
			let height = if p.is_sneaking() {
				1.5
			} else {
				1.8
			};
			Aabb::of_entity(p.position, 0.6, height)
		}),
		EntityRef::Entity(id) => ctx.entities.get(id).map(|e| e.bounding_box()),
	}
}

/// Vanilla knockback: push the target away from the point `(from_x, from_z)` with `strength`
/// (0.4 for a normal hit). An entity keeps half of its velocity; a player gets the push as its
/// new velocity.
pub fn knockback(ctx: &mut GameContext, target: EntityRef, strength: f64, from_x: f64, from_z: f64) {
	let Some((_, p)) = ctx.position_of(target) else { return };
	let (mut dx, mut dz) = (from_x - p.x, from_z - p.z);
	let len = (dx * dx + dz * dz).sqrt();
	if len < 1.0e-5 || strength <= 0.0 {
		return;
	}
	dx /= len;
	dz /= len;
	match target {
		EntityRef::Entity(id) => {
			if let Some(e) = ctx.entities.get_mut(id) {
				let v = e.velocity();
				let y = if e.on_ground() {
					(v.y / 2.0 + strength).min(0.4)
				} else {
					v.y
				};
				e.set_velocity(Vec3::new(v.x / 2.0 - dx * strength, y, v.z / 2.0 - dz * strength));
			}
		}
		EntityRef::Player(id) => {
			if let Some(player) = ctx.players.get_mut(id) {
				let y = if player.on_ground {
					strength.min(0.4)
				} else {
					0.0
				};
				player.set_velocity(Vec3::new(-dx * strength, y, -dz * strength));
			}
		}
	}
}

/// True if no block with a collision shape is between the two points.
pub fn line_of_sight(instance: &Instance, from: Vec3, to: Vec3) -> bool {
	const FULL: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];
	let d = Vec3::new(to.x - from.x, to.y - from.y, to.z - from.z);
	let length = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
	if length < 1.0e-6 {
		return true;
	}
	// A voxel walk (Amanatides and Woo) from the block of `from` to the block of `to`.
	let mut block = [from.x.floor() as i32, from.y.floor() as i32, from.z.floor() as i32];
	let end = [to.x.floor() as i32, to.y.floor() as i32, to.z.floor() as i32];
	let (start, dir) = ([from.x, from.y, from.z], [d.x, d.y, d.z]);
	let mut step = [0i32; 3];
	let mut t_max = [f64::INFINITY; 3];
	let mut t_delta = [f64::INFINITY; 3];
	for a in 0..3 {
		if dir[a] > 0.0 {
			step[a] = 1;
			t_max[a] = ((block[a] + 1) as f64 - start[a]) / dir[a];
			t_delta[a] = 1.0 / dir[a];
		} else if dir[a] < 0.0 {
			step[a] = -1;
			t_max[a] = (block[a] as f64 - start[a]) / dir[a];
			t_delta[a] = -1.0 / dir[a];
		}
	}
	let limit = (end[0] - block[0]).abs() + (end[1] - block[1]).abs() + (end[2] - block[2]).abs() + 1;
	for _ in 0..=limit {
		if let Some(state) = instance.get_block(BlockPos::new(block[0], block[1], block[2])) {
			let shapes = collision_shape(state).unwrap_or(FULL);
			for b in shapes {
				let min = [block[0] as f64 + b[0], block[1] as f64 + b[1], block[2] as f64 + b[2]];
				let max = [block[0] as f64 + b[3], block[1] as f64 + b[4], block[2] as f64 + b[5]];
				if segment_hits_box(start, dir, min, max) {
					return false;
				}
			}
		}
		if block == end {
			return true;
		}
		let a = if t_max[0] < t_max[1] {
			if t_max[0] < t_max[2] {
				0
			} else {
				2
			}
		} else if t_max[1] < t_max[2] {
			1
		} else {
			2
		};
		if t_max[a] > 1.0 {
			return true;
		}
		block[a] += step[a];
		t_max[a] += t_delta[a];
	}
	true
}

/// True if the segment `start + t * dir` (t from 0 to 1) goes into the box.
fn segment_hits_box(start: [f64; 3], dir: [f64; 3], min: [f64; 3], max: [f64; 3]) -> bool {
	let (mut t0, mut t1) = (0.0f64, 1.0f64);
	for a in 0..3 {
		if dir[a].abs() < 1.0e-12 {
			if start[a] <= min[a] || start[a] >= max[a] {
				return false;
			}
		} else {
			let (mut near, mut far) = ((min[a] - start[a]) / dir[a], (max[a] - start[a]) / dir[a]);
			if near > far {
				std::mem::swap(&mut near, &mut far);
			}
			t0 = t0.max(near);
			t1 = t1.min(far);
			if t0 >= t1 {
				return false;
			}
		}
	}
	true
}

pub(crate) fn distance_sq(a: Vec3, b: Vec3) -> f64 {
	(a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)
}

/// Turn the angle `from` to `to` by at most `max` degrees. The result is from -180 to 180.
pub fn rotate_towards(from: f32, to: f32, max: f32) -> f32 {
	let delta = wrap_degrees(to - from).clamp(-max, max);
	wrap_degrees(from + delta)
}

/// The angle from -180 (included) to 180 (not included).
pub fn wrap_degrees(angle: f32) -> f32 {
	let a = angle.rem_euclid(360.0);
	if a >= 180.0 {
		a - 360.0
	} else {
		a
	}
}

/// The yaw (in degrees, the Minecraft convention) of a direction on X and Z.
pub fn yaw_of(dx: f64, dz: f64) -> f32 {
	(dz.atan2(dx).to_degrees() - 90.0) as f32
}

impl EntityType {
	/// The vanilla movement speed attribute of the type (0.25 for a type that is not in the
	/// table). The `player` type gets 0.3, so that a player NPC walks at about the speed of a
	/// player (mobs and players use different move inputs).
	pub fn movement_speed(self) -> f64 {
		match self.name().trim_start_matches("minecraft:") {
			"player" => 0.3,
			"zombie" | "husk" | "drowned" | "zombie_villager" | "zombified_piglin" | "sheep" => 0.23,
			"cow" | "mooshroom" | "goat" | "camel" => 0.2,
			"spider" | "cave_spider" | "wolf" | "cat" | "ocelot" | "fox" | "enderman" | "parrot" => 0.3,
			"piglin" | "piglin_brute" => 0.35,
			"villager" | "wandering_trader" => 0.5,
			"rabbit" => 0.3,
			"horse" | "donkey" | "mule" => 0.225,
			"llama" | "trader_llama" | "polar_bear" | "panda" | "turtle" => 0.25,
			"iron_golem" => 0.25,
			"snow_golem" => 0.2,
			"slime" | "magma_cube" => 0.3,
			"blaze" => 0.23,
			"vindicator" | "pillager" => 0.35,
			"evoker" | "illusioner" => 0.5,
			"witch" => 0.25,
			"ravager" => 0.3,
			"hoglin" | "zoglin" => 0.3,
			"silverfish" | "endermite" => 0.25,
			"armadillo" => 0.14,
			"frog" => 1.0,
			"axolotl" => 1.0,
			_ => 0.25,
		}
	}
}
