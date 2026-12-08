//! Entity physics: gravity, drag, block collision, step-up, entity push, fluids and climbing.
//!
//! Physics is optional for each entity. An entity without a `Physics` component uses no physics
//! time: it moves only when a plugin moves it. Give an entity physics with
//! `Entity::with_physics(Physics::for_type(ty))`.
//!
//! The collision uses the block collision shapes of sandstone. The move is a swept AABB move on
//! each axis: Y first, then X and Z (the axis with the smaller move last), the same order as the
//! client, so that the client and the server agree.
//!
//! Living entities (see `Physics::fluid_physics`) swim: in water the drag is 0.8 (or
//! `Physics::water_drag`) and the gravity is 1/16, in lava the drag is 0.5 and the gravity is 1/4.
//! An entity that wants to go up (`Physics::jumping`) swims up, and an entity that swims into a
//! wall with space above it jumps out of the fluid. On ladders, vines and scaffolding (and on
//! walls, for an entity with `Physics::climbs_walls`, such as a spider) the speed is at most 0.15
//! blocks in each tick, the entity does not fall faster than 0.15, and it climbs up at 0.2 when
//! it walks into a wall or wants to go up. A flying entity (`Physics::with_flying`) has no gravity.
//!
//! Players are different: the client moves the player. The server keeps only the on-ground flag
//! and the fall distance from the movement packets (see `Player::fall_distance`).

use crate::entity::EntityType;
use crate::entity::path::{CLIMBABLE, LAVA, WATER, block_flags};
use crate::instance::Instance;
use crate::instance::block::{BlockPos, block_name};
use crate::instance::chunk::ChunkPos;
use crate::player::Vec3;
use sandstone::protocol::game::world::block_physics::collision_shape;

/// The smallest distance that the collision uses. Smaller moves are no move (vanilla uses the
/// same value).
const EPSILON: f64 = 1.0e-7;
/// The largest move on one axis in one tick, in blocks. A faster entity moves at this speed, so
/// that the collision reads a small number of blocks.
pub const MAX_SPEED: f64 = 10.0;
/// A velocity smaller than this on one axis becomes 0 (vanilla uses the same value).
const MIN_VELOCITY: f64 = 0.003;
/// The push speed between two entities that touch, in blocks for each tick (vanilla uses 0.05).
const PUSH_STRENGTH: f64 = 0.05;
/// The friction of most blocks. Ice and slime have less friction.
pub const DEFAULT_FRICTION: f64 = 0.6;

/// An axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
	pub min: Vec3,
	pub max: Vec3,
}

impl Aabb {
	pub const fn new(min: Vec3, max: Vec3) -> Self {
		Self {
			min,
			max,
		}
	}

	/// The box of an entity: `width` on X and Z around the position, and `height` up from the
	/// position (the feet).
	pub fn of_entity(position: Vec3, width: f64, height: f64) -> Self {
		let half = width / 2.0;
		Self::new(
			Vec3::new(position.x - half, position.y, position.z - half),
			Vec3::new(position.x + half, position.y + height, position.z + half),
		)
	}

	/// The box moved by `delta`.
	pub fn offset(&self, delta: Vec3) -> Self {
		Self::new(add(self.min, delta), add(self.max, delta))
	}

	/// The box made larger in the direction of `delta`, so that it holds all positions of a move.
	pub fn expand_towards(&self, delta: Vec3) -> Self {
		let mut out = *self;
		for axis in 0..3 {
			let d = get(delta, axis);
			if d < 0.0 {
				let value = get(out.min, axis) + d;
				set(&mut out.min, axis, value);
			} else {
				let value = get(out.max, axis) + d;
				set(&mut out.max, axis, value);
			}
		}
		out
	}

	/// The box made larger by `x`, `y` and `z` on each side.
	pub fn inflate(&self, x: f64, y: f64, z: f64) -> Self {
		Self::new(Vec3::new(self.min.x - x, self.min.y - y, self.min.z - z), Vec3::new(self.max.x + x, self.max.y + y, self.max.z + z))
	}

	/// True if the two boxes overlap (touching faces do not overlap).
	pub fn intersects(&self, other: &Aabb) -> bool {
		self.min.x < other.max.x && self.max.x > other.min.x && self.min.y < other.max.y && self.max.y > other.min.y && self.min.z < other.max.z && self.max.z > other.min.z
	}
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
	Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn get(v: Vec3, axis: usize) -> f64 {
	match axis {
		0 => v.x,
		1 => v.y,
		_ => v.z,
	}
}

fn set(v: &mut Vec3, axis: usize, value: f64) {
	match axis {
		0 => v.x = value,
		1 => v.y = value,
		_ => v.z = value,
	}
}

/// The physics state of one entity. All fields have vanilla values from `Physics::for_type`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Physics {
	/// The size of the bounding box on X and Z, in blocks.
	pub width: f64,
	/// The size of the bounding box on Y, in blocks.
	pub height: f64,
	/// The speed that the entity loses on Y in each tick, in blocks for each tick. 0 for no
	/// gravity.
	pub gravity: f64,
	/// The velocity on Y is multiplied by this value in each tick (for example 0.98).
	pub vertical_drag: f64,
	/// The velocity on X and Z is multiplied by this value in each tick (for example 0.91). On
	/// the ground, it is multiplied by the friction of the block below too (0.6 for most blocks).
	pub horizontal_drag: f64,
	/// The highest block step that the entity can walk up with no jump (0.6 for most mobs, so
	/// that they walk up slabs and stairs). 0 for no step-up.
	pub step_height: f64,
	/// The entity stops at blocks. If false, it moves through blocks.
	pub collides: bool,
	/// Other entities with physics and players push this entity away when they touch it.
	pub pushable: bool,
	/// The order of gravity and move in a tick. True (mobs, the vanilla order for living
	/// entities): move with the velocity, then subtract the gravity, so that a jump with a
	/// velocity of 0.42 goes up 1.25 blocks. False (items, falling blocks, projectiles): subtract
	/// the gravity, then move.
	pub gravity_after_move: bool,
	/// The entity swims in water and lava (the drag and the gravity of the fluid). True for
	/// living entities.
	pub fluid_physics: bool,
	/// The drag in water on X and Z (vanilla 0.8; 0.9 for fish). The drag on Y is 0.8.
	pub water_drag: f64,
	/// The entity climbs ladders, vines and scaffolding. True for living entities.
	pub can_climb: bool,
	/// The entity climbs a wall that it walks into (a spider).
	pub climbs_walls: bool,
	/// The entity wants to go up in this tick (the vanilla `jumping`): it swims up in a fluid and
	/// climbs up a ladder. The AI `JumpControl` sets it in each tick.
	pub jumping: bool,
	fall_distance: f64,
	horizontal_collision: bool,
	in_water: bool,
	in_lava: bool,
	climbing: bool,
}

impl Physics {
	/// The physics of a mob: gravity 0.08, drag 0.98 (vertical) and 0.91 (horizontal), and
	/// step-up 0.6.
	pub fn new(width: f64, height: f64) -> Self {
		Self {
			width,
			height,
			gravity: 0.08,
			vertical_drag: 0.98,
			horizontal_drag: 0.91,
			step_height: 0.6,
			collides: true,
			pushable: true,
			gravity_after_move: true,
			fluid_physics: true,
			water_drag: 0.8,
			can_climb: true,
			climbs_walls: false,
			jumping: false,
			fall_distance: 0.0,
			horizontal_collision: false,
			in_water: false,
			in_lava: false,
			climbing: false,
		}
	}

	/// The vanilla physics of an entity type: the bounding box, the gravity and the drag.
	pub fn for_type(entity_type: EntityType) -> Self {
		let (width, height) = entity_type.size();
		let mut physics = Self::new(width, height);
		let name = entity_type.name().trim_start_matches("minecraft:");
		physics.gravity_after_move = entity_type.is_living();
		physics.fluid_physics = entity_type.is_living();
		physics.can_climb = entity_type.is_living();
		match name {
			"item" | "falling_block" | "tnt" => {
				physics.gravity = 0.04;
				physics.horizontal_drag = 0.98;
				physics.step_height = 0.0;
				physics.pushable = false;
			}
			"experience_orb" => {
				physics.gravity = 0.03;
				physics.horizontal_drag = 0.98;
				physics.step_height = 0.0;
				physics.pushable = false;
			}
			"arrow" | "spectral_arrow" | "trident" => {
				physics.gravity = 0.05;
				physics.vertical_drag = 0.99;
				physics.horizontal_drag = 0.99;
				physics.step_height = 0.0;
				physics.pushable = false;
			}
			"snowball" | "egg" | "ender_pearl" | "potion" | "splash_potion" | "lingering_potion" | "experience_bottle" => {
				physics.gravity = 0.03;
				physics.vertical_drag = 0.99;
				physics.horizontal_drag = 0.99;
				physics.step_height = 0.0;
				physics.pushable = false;
			}
			_ if name.ends_with("minecart") || name.ends_with("boat") || name.ends_with("raft") => {
				physics.gravity = 0.04;
				physics.vertical_drag = 0.95;
				physics.horizontal_drag = 0.95;
				physics.step_height = 0.0;
			}
			"armor_stand" => {
				physics.step_height = 0.0;
				physics.can_climb = false;
			}
			"spider" | "cave_spider" => physics.climbs_walls = true,
			_ if is_flying_type(name) => physics = physics.with_flying(),
			_ if is_aquatic_type(name) => physics.water_drag = 0.9,
			_ => {}
		}
		physics
	}

	/// No gravity, and the vanilla air drag of a flying mob (0.91 on all axes).
	pub fn with_flying(mut self) -> Self {
		self.gravity = 0.0;
		self.vertical_drag = 0.91;
		self.horizontal_drag = 0.91;
		self
	}

	/// True if the entity is in water (the box touches a water block or a waterlogged block).
	/// Updated in each physics step.
	pub fn in_water(&self) -> bool {
		self.in_water
	}

	/// True if the entity is in lava. Updated in each physics step.
	pub fn in_lava(&self) -> bool {
		self.in_lava
	}

	/// True if the entity climbs now (on a ladder, or on a wall with `climbs_walls`).
	pub fn is_climbing(&self) -> bool {
		self.climbing
	}

	/// Set the push flag (see `pushable`).
	pub fn with_pushable(mut self, pushable: bool) -> Self {
		self.pushable = pushable;
		self
	}

	/// Set the gravity (see `gravity`).
	pub fn with_gravity(mut self, gravity: f64) -> Self {
		self.gravity = gravity;
		self
	}

	/// Set the step height (see `step_height`).
	pub fn with_step_height(mut self, step_height: f64) -> Self {
		self.step_height = step_height;
		self
	}

	/// The distance that the entity fell since it was last on the ground, in blocks.
	/// `EntityLand` gets this value when the entity lands. Like vanilla, the move of the tick
	/// that lands does not count.
	pub fn fall_distance(&self) -> f64 {
		self.fall_distance
	}

	pub fn set_fall_distance(&mut self, distance: f64) {
		if distance.is_finite() {
			self.fall_distance = distance.max(0.0);
		}
	}

	/// True if a block stopped the entity on X or Z in the last tick (for example, a wall).
	pub fn collided_horizontally(&self) -> bool {
		self.horizontal_collision
	}

	/// The bounding box at a position.
	pub fn bounding_box(&self, position: Vec3) -> Aabb {
		Aabb::of_entity(position, self.width, self.height)
	}
}

/// The result of one physics step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Step {
	pub position: Vec3,
	pub velocity: Vec3,
	pub on_ground: bool,
	/// The fall distance when the entity landed in this step.
	pub landed: Option<f64>,
}

/// The collision boxes of the blocks in `area`. Returns false if a chunk in the area is not
/// loaded: then the entity must not move, or it falls through the missing blocks.
pub(crate) fn collect_boxes(instance: &Instance, area: &Aabb, out: &mut Vec<Aabb>) -> bool {
	const FULL: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];
	out.clear();
	// One more block below, for fences and walls (1.5 blocks high).
	let (x0, x1) = ((area.min.x - EPSILON).floor() as i32, (area.max.x + EPSILON).floor() as i32);
	let (y0, y1) = ((area.min.y - EPSILON).floor() as i32 - 1, (area.max.y + EPSILON).floor() as i32);
	let (z0, z1) = ((area.min.z - EPSILON).floor() as i32, (area.max.z + EPSILON).floor() as i32);
	for cx in (x0 >> 4)..=(x1 >> 4) {
		for cz in (z0 >> 4)..=(z1 >> 4) {
			if !instance.is_chunk_loaded(ChunkPos::new(cx, cz)) {
				return false;
			}
		}
	}
	for x in x0..=x1 {
		for z in z0..=z1 {
			for y in y0..=y1 {
				// `None`: outside the height of the dimension, so no block.
				let Some(state) = instance.get_block(BlockPos::new(x, y, z)) else { continue };
				let shapes = collision_shape(state).unwrap_or(FULL);
				for [min_x, min_y, min_z, max_x, max_y, max_z] in shapes {
					let (bx, by, bz) = (x as f64, y as f64, z as f64);
					out.push(Aabb::new(Vec3::new(bx + min_x, by + min_y, bz + min_z), Vec3::new(bx + max_x, by + max_y, bz + max_z)));
				}
			}
		}
	}
	true
}

/// The part of `delta` on `axis` that `aabb` can move before it hits a box.
fn clip(boxes: &[Aabb], aabb: &Aabb, axis: usize, mut delta: f64) -> f64 {
	if delta.abs() < EPSILON {
		return 0.0;
	}
	let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
	for other in boxes {
		// The boxes must overlap on the two other axes.
		if get(aabb.max, a) - EPSILON <= get(other.min, a) || get(aabb.min, a) + EPSILON >= get(other.max, a) {
			continue;
		}
		if get(aabb.max, b) - EPSILON <= get(other.min, b) || get(aabb.min, b) + EPSILON >= get(other.max, b) {
			continue;
		}
		if delta > 0.0 && get(aabb.max, axis) <= get(other.min, axis) + EPSILON {
			delta = delta.min(get(other.min, axis) - get(aabb.max, axis));
		} else if delta < 0.0 && get(aabb.min, axis) >= get(other.max, axis) - EPSILON {
			delta = delta.max(get(other.max, axis) - get(aabb.min, axis));
		}
	}
	if delta.abs() < EPSILON {
		0.0
	} else {
		delta
	}
}

/// Move `aabb` by `movement` and stop at the boxes: Y first, then X and Z. Like the client, the
/// axis with the larger move (X or Z) goes first. Returns the move that is possible.
pub(crate) fn collide(boxes: &[Aabb], aabb: &Aabb, movement: Vec3) -> Vec3 {
	let mut aabb = *aabb;
	let mut out = Vec3::default();
	let order: [usize; 3] = if movement.x.abs() < movement.z.abs() {
		[1, 2, 0]
	} else {
		[1, 0, 2]
	};
	for axis in order {
		let d = clip(boxes, &aabb, axis, get(movement, axis));
		set(&mut out, axis, d);
		let mut step = Vec3::default();
		set(&mut step, axis, d);
		aabb = aabb.offset(step);
	}
	out
}

fn horizontal_sq(v: Vec3) -> f64 {
	v.x * v.x + v.z * v.z
}

/// `collide` with step-up: if a block stops the entity on X or Z while it is on the ground, try
/// the move `step_height` higher, then go down again. Use the step if it goes farther.
pub(crate) fn collide_with_step(boxes: &[Aabb], aabb: &Aabb, movement: Vec3, step_height: f64, on_ground: bool) -> Vec3 {
	let moved = collide(boxes, aabb, movement);
	let blocked_x = moved.x != movement.x;
	let blocked_z = moved.z != movement.z;
	let landed = moved.y != movement.y && movement.y < 0.0;
	if step_height <= 0.0 || !(on_ground || landed) || !(blocked_x || blocked_z) {
		return moved;
	}
	let mut best = collide(boxes, aabb, Vec3::new(movement.x, step_height, movement.z));
	let up = collide(boxes, &aabb.expand_towards(Vec3::new(movement.x, 0.0, movement.z)), Vec3::new(0.0, step_height, 0.0));
	if up.y < step_height {
		let side = collide(boxes, &aabb.offset(up), Vec3::new(movement.x, 0.0, movement.z));
		let side = add(side, up);
		if horizontal_sq(side) > horizontal_sq(best) {
			best = side;
		}
	}
	if horizontal_sq(best) > horizontal_sq(moved) {
		let down = collide(boxes, &aabb.offset(best), Vec3::new(0.0, -best.y + movement.y, 0.0));
		return add(best, down);
	}
	moved
}

/// The friction of the block that the entity stands on.
pub(crate) fn friction(instance: &Instance, position: Vec3) -> f64 {
	let pos = BlockPos::new(position.x.floor() as i32, (position.y - 0.500001).floor() as i32, position.z.floor() as i32);
	match instance.get_block(pos).and_then(block_name) {
		Some("minecraft:ice" | "minecraft:packed_ice" | "minecraft:frosted_ice") => 0.98,
		Some("minecraft:blue_ice") => 0.989,
		Some("minecraft:slime_block") => 0.8,
		_ => DEFAULT_FRICTION,
	}
}

fn clamp_speed(v: Vec3) -> Vec3 {
	Vec3::new(v.x.clamp(-MAX_SPEED, MAX_SPEED), v.y.clamp(-MAX_SPEED, MAX_SPEED), v.z.clamp(-MAX_SPEED, MAX_SPEED))
}

/// One tick of physics for an entity. Returns `None` if a chunk near the entity is not loaded
/// (then the entity does not move).
pub(crate) fn step(instance: &Instance, physics: &mut Physics, position: Vec3, velocity: Vec3, on_ground: bool, boxes: &mut Vec<Aabb>) -> Option<Step> {
	let mut velocity = velocity;
	let aabb = physics.bounding_box(position);
	let (in_water, in_lava) = if physics.fluid_physics {
		fluids(instance, &aabb)
	} else {
		(false, false)
	};
	physics.in_water = in_water;
	physics.in_lava = in_lava;
	let climbing = physics.can_climb && (on_climbable(instance, position) || (physics.climbs_walls && physics.horizontal_collision));
	physics.climbing = climbing;
	if climbing {
		// The vanilla `handleOnClimbable`.
		velocity.x = velocity.x.clamp(-0.15, 0.15);
		velocity.z = velocity.z.clamp(-0.15, 0.15);
		velocity.y = velocity.y.max(-0.15);
		physics.fall_distance = 0.0;
	}
	if (in_water || in_lava) && physics.jumping {
		// The vanilla `jumpInLiquid`.
		velocity.y += 0.04;
	}
	if !physics.gravity_after_move {
		velocity.y -= physics.gravity;
	}
	let movement = clamp_speed(velocity);

	let moved = if physics.collides {
		let area = aabb.expand_towards(movement).expand_towards(Vec3::new(0.0, physics.step_height, 0.0));
		if !collect_boxes(instance, &area, boxes) {
			return None;
		}
		collide_with_step(boxes, &aabb, movement, physics.step_height, on_ground)
	} else {
		if !instance.is_chunk_loaded(ChunkPos::new((position.x.floor() as i32) >> 4, (position.z.floor() as i32) >> 4)) {
			return None;
		}
		movement
	};

	let blocked_x = moved.x != movement.x;
	let blocked_y = moved.y != movement.y;
	let blocked_z = moved.z != movement.z;
	let on_ground = blocked_y && movement.y < 0.0;
	physics.horizontal_collision = blocked_x || blocked_z;
	if blocked_x {
		velocity.x = 0.0;
	}
	if blocked_y {
		velocity.y = 0.0;
	}
	if blocked_z {
		velocity.z = 0.0;
	}
	let position = add(position, moved);

	let mut landed = None;
	if on_ground {
		if physics.fall_distance > 0.0 {
			landed = Some(physics.fall_distance);
		}
		physics.fall_distance = 0.0;
	} else if moved.y < 0.0 {
		physics.fall_distance -= moved.y;
	}
	if climbing && (physics.horizontal_collision || physics.jumping) {
		velocity.y = 0.2;
	}

	if in_water || in_lava {
		// The vanilla `travelInFluid`.
		let (drag, vertical, gravity) = if in_lava {
			(0.5, 0.5, physics.gravity / 4.0)
		} else {
			(physics.water_drag, 0.8, physics.gravity / 16.0)
		};
		velocity.x *= drag;
		velocity.z *= drag;
		velocity.y = velocity.y * vertical - gravity;
		if in_water {
			physics.fall_distance = 0.0;
		} else {
			physics.fall_distance *= 0.5;
		}
		// Swim into a wall with space above: jump out of the fluid.
		if physics.horizontal_collision && physics.collides {
			let above = physics.bounding_box(position).offset(Vec3::new(velocity.x, velocity.y + 0.6 - moved.y, velocity.z));
			if !boxes.iter().any(|b| b.intersects(&above)) {
				velocity.y = 0.3;
			}
		}
		for axis in 0..3 {
			if get(velocity, axis).abs() < MIN_VELOCITY {
				set(&mut velocity, axis, 0.0);
			}
		}
		return Some(Step {
			position,
			velocity,
			on_ground,
			landed,
		});
	}

	let horizontal = physics.horizontal_drag
		* if on_ground {
			friction(instance, position)
		} else {
			1.0
		};
	if physics.gravity_after_move {
		velocity.y -= physics.gravity;
	}
	velocity.x *= horizontal;
	velocity.z *= horizontal;
	velocity.y *= physics.vertical_drag;
	for axis in 0..3 {
		if get(velocity, axis).abs() < MIN_VELOCITY {
			set(&mut velocity, axis, 0.0);
		}
	}
	Some(Step {
		position,
		velocity,
		on_ground,
		landed,
	})
}

/// The push on `a` from `b` (on X and Z) if the two boxes touch. Vanilla pushes two entities
/// apart with a speed of 0.05 blocks for each tick.
pub(crate) fn push_between(a: (Vec3, &Aabb), b: (Vec3, &Aabb)) -> Option<Vec3> {
	if !a.1.intersects(b.1) {
		return None;
	}
	let (mut dx, mut dz) = (b.0.x - a.0.x, b.0.z - a.0.z);
	let distance = dx.abs().max(dz.abs());
	if distance < 0.01 {
		return None;
	}
	let distance = distance.sqrt();
	dx /= distance;
	dz /= distance;
	let scale = (1.0 / distance).min(1.0) * PUSH_STRENGTH;
	Some(Vec3::new(-dx * scale, 0.0, -dz * scale))
}

/// The types that fly (no gravity, see `Physics::with_flying`).
pub(crate) fn is_flying_type(name: &str) -> bool {
	matches!(name, "allay" | "bat" | "bee" | "ghast" | "happy_ghast" | "phantom" | "vex")
}

/// The types that live in water (see `NavMode::Swim`).
pub(crate) fn is_aquatic_type(name: &str) -> bool {
	matches!(
		name,
		"cod" | "salmon" | "tropical_fish" | "pufferfish" | "squid" | "glow_squid" | "dolphin" | "guardian" | "elder_guardian" | "tadpole"
	)
}

/// The fluids that the box touches: `(water, lava)`.
fn fluids(instance: &Instance, aabb: &Aabb) -> (bool, bool) {
	let b = aabb.inflate(-0.001, -0.001, -0.001);
	let (mut water, mut lava) = (false, false);
	for x in b.min.x.floor() as i32..=b.max.x.floor() as i32 {
		for y in b.min.y.floor() as i32..=b.max.y.floor() as i32 {
			for z in b.min.z.floor() as i32..=b.max.z.floor() as i32 {
				if let Some(state) = instance.get_block(BlockPos::new(x, y, z)) {
					let flags = block_flags(state);
					water |= flags & WATER != 0;
					lava |= flags & LAVA != 0;
				}
			}
		}
	}
	(water, lava)
}

/// True if the block at the feet is a ladder, a vine or scaffolding.
pub(crate) fn on_climbable(instance: &Instance, position: Vec3) -> bool {
	let pos = BlockPos::new(position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
	instance.get_block(pos).is_some_and(|s| block_flags(s) & CLIMBABLE != 0)
}

impl EntityType {
	/// The vanilla size of the bounding box: `(width, height)` in blocks. A type that this table
	/// does not know gets the size of a player (0.6 by 1.8).
	pub fn size(self) -> (f64, f64) {
		let name = self.name().trim_start_matches("minecraft:");
		match name {
			"allay" => (0.35, 0.6),
			"area_effect_cloud" => (6.0, 0.5),
			"armadillo" => (0.7, 0.65),
			"armor_stand" => (0.5, 1.975),
			"arrow" | "spectral_arrow" | "trident" => (0.5, 0.5),
			"axolotl" => (0.75, 0.42),
			"bat" => (0.5, 0.9),
			"bee" => (0.7, 0.6),
			"blaze" => (0.6, 1.8),
			"bogged" | "skeleton" | "stray" => (0.6, 1.99),
			"breeze" => (0.6, 1.77),
			"breeze_wind_charge" | "wind_charge" | "shulker_bullet" | "small_fireball" | "wither_skull" => (0.3125, 0.3125),
			"camel" => (1.7, 2.375),
			"cat" | "ocelot" | "fox" => (0.6, 0.7),
			"cave_spider" => (0.7, 0.5),
			"chicken" => (0.4, 0.7),
			"cod" => (0.5, 0.3),
			"cow" | "mooshroom" => (0.9, 1.4),
			"creaking" => (0.9, 2.7),
			"creeper" => (0.6, 1.7),
			"dolphin" => (0.9, 0.6),
			"donkey" => (1.3964844, 1.5),
			"dragon_fireball" | "fireball" | "shulker" | "interaction" => (1.0, 1.0),
			"drowned" | "evoker" | "husk" | "illusioner" | "piglin" | "piglin_brute" | "pillager" | "villager" | "vindicator" | "wandering_trader" | "witch" | "zombie" | "zombie_villager"
			| "zombified_piglin" => (0.6, 1.95),
			"egg"
			| "ender_pearl"
			| "experience_bottle"
			| "eye_of_ender"
			| "firework_rocket"
			| "fishing_bobber"
			| "item"
			| "llama_spit"
			| "lingering_potion"
			| "ominous_item_spawner"
			| "potion"
			| "snowball"
			| "splash_potion" => (0.25, 0.25),
			"elder_guardian" => (1.9975, 1.9975),
			"end_crystal" => (2.0, 2.0),
			"ender_dragon" => (16.0, 8.0),
			"enderman" => (0.6, 2.9),
			"endermite" | "silverfish" => (0.4, 0.3),
			"evoker_fangs" => (0.5, 0.8),
			"experience_orb" | "frog" | "item_frame" | "glow_item_frame" | "painting" => (0.5, 0.5),
			"falling_block" | "tnt" => (0.98, 0.98),
			"ghast" | "happy_ghast" => (4.0, 4.0),
			"giant" => (3.6, 12.0),
			"glow_squid" | "squid" => (0.8, 0.8),
			"goat" | "sheep" => (0.9, 1.3),
			"guardian" => (0.85, 0.85),
			"hoglin" | "zoglin" => (1.3964844, 1.4),
			"horse" | "mule" | "skeleton_horse" | "zombie_horse" => (1.3964844, 1.6),
			"iron_golem" => (1.4, 2.7),
			"leash_knot" => (0.375, 0.5),
			"llama" | "trader_llama" => (0.9, 1.87),
			"magma_cube" | "slime" => (0.52, 0.52),
			"panda" => (1.3, 1.25),
			"parrot" => (0.5, 0.9),
			"phantom" => (0.9, 0.5),
			"pig" => (0.9, 0.9),
			"polar_bear" => (1.4, 1.4),
			"pufferfish" => (0.7, 0.7),
			"rabbit" => (0.4, 0.5),
			"ravager" => (1.95, 2.2),
			"salmon" => (0.7, 0.4),
			"sniffer" => (1.9, 1.75),
			"snow_golem" => (0.7, 1.9),
			"spider" => (1.4, 0.9),
			"strider" => (0.9, 1.7),
			"tadpole" => (0.4, 0.3),
			"tropical_fish" => (0.5, 0.4),
			"turtle" => (1.2, 0.4),
			"vex" => (0.4, 0.8),
			"warden" => (0.9, 2.9),
			"wither" => (0.9, 3.5),
			"wither_skeleton" => (0.7, 2.4),
			"wolf" => (0.6, 0.85),
			"block_display" | "item_display" | "text_display" | "marker" | "lightning_bolt" => (0.0, 0.0),
			_ if name.ends_with("minecart") => (0.98, 0.7),
			_ if name.ends_with("boat") || name.ends_with("raft") => (1.375, 0.5625),
			_ => (0.6, 1.8),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn block(x: i32, y: i32, z: i32) -> Aabb {
		Aabb::new(Vec3::new(x as f64, y as f64, z as f64), Vec3::new(x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0))
	}

	fn slab(x: i32, y: i32, z: i32) -> Aabb {
		Aabb::new(Vec3::new(x as f64, y as f64, z as f64), Vec3::new(x as f64 + 1.0, y as f64 + 0.5, z as f64 + 1.0))
	}

	#[test]
	fn fall_stops_on_the_block() {
		let boxes = [block(0, 0, 0)];
		let aabb = Aabb::of_entity(Vec3::new(0.5, 1.3, 0.5), 0.6, 1.8);
		let moved = collide(&boxes, &aabb, Vec3::new(0.0, -1.0, 0.0));
		assert!((moved.y + 0.3).abs() < 1e-9);
		// On the block, a fall does not move the entity.
		let aabb = aabb.offset(moved);
		assert_eq!(collide(&boxes, &aabb, Vec3::new(0.0, -0.08, 0.0)).y, 0.0);
	}

	#[test]
	fn wall_stops_the_entity() {
		let boxes = [block(2, 0, 0), block(2, 1, 0)];
		let aabb = Aabb::of_entity(Vec3::new(0.5, 0.0, 0.5), 0.6, 1.8);
		let moved = collide(&boxes, &aabb, Vec3::new(5.0, 0.0, 0.0));
		assert!((moved.x - 1.2).abs() < 1e-9, "the box (0.3 wide on each side) touches the wall at x = 2");
	}

	#[test]
	fn step_up_a_slab_but_not_a_block() {
		let floor: Vec<Aabb> = (-2..4).map(|x| block(x, -1, 0)).collect();
		let aabb = Aabb::of_entity(Vec3::new(0.5, 0.0, 0.5), 0.6, 1.8);
		let movement = Vec3::new(0.5, -0.08, 0.0);

		let mut with_slab = floor.clone();
		with_slab.push(slab(1, 0, 0));
		let moved = collide_with_step(&with_slab, &aabb, movement, 0.6, true);
		assert!((moved.x - 0.5).abs() < 1e-9 && (moved.y - 0.5).abs() < 1e-9, "{moved:?}");

		let mut with_block = floor;
		with_block.push(block(1, 0, 0));
		let moved = collide_with_step(&with_block, &aabb, movement, 0.6, true);
		assert!(moved.y.abs() < 1e-9 && (moved.x - 0.2).abs() < 1e-9, "{moved:?}");
	}

	#[test]
	fn push_apart() {
		let (a, b) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0));
		let push = push_between((a, &Aabb::of_entity(a, 0.6, 1.8)), (b, &Aabb::of_entity(b, 0.6, 1.8))).unwrap();
		assert!(push.x < 0.0 && push.z == 0.0);
		let far = Vec3::new(2.0, 0.0, 0.0);
		assert!(push_between((a, &Aabb::of_entity(a, 0.6, 1.8)), (far, &Aabb::of_entity(far, 0.6, 1.8))).is_none());
	}

	/// A mob jump (velocity 0.42) goes up more than one block, like vanilla (about 1.25).
	#[test]
	fn a_mob_jump_clears_one_block() {
		use crate::instance::dimension::DimensionType;
		use crate::instance::generator::{FlatGenerator, FlatLayer};
		use sandstone::protocol::game::world::block_states::STONE;
		let dim = DimensionType::OVERWORLD;
		let mut instance = Instance::new(dim, FlatGenerator::new(&dim, &[FlatLayer::new(STONE, 64)], "minecraft:plains"));
		instance.load_chunk(ChunkPos::new(0, 0));
		let mut physics = Physics::for_type(EntityType::from_name("zombie").unwrap());
		assert!(physics.gravity_after_move);
		let (mut position, mut velocity, mut on_ground, mut boxes) = (Vec3::new(8.5, 0.0, 8.5), Vec3::new(0.0, 0.42, 0.0), true, Vec::new());
		let mut peak: f64 = 0.0;
		for _ in 0..30 {
			let s = step(&instance, &mut physics, position, velocity, on_ground, &mut boxes).unwrap();
			(position, velocity, on_ground) = (s.position, s.velocity, s.on_ground);
			peak = peak.max(position.y);
		}
		assert!(peak > 1.2 && peak < 1.3, "{peak}");
		assert!(on_ground && position.y == 0.0);
		assert!(!Physics::for_type(EntityType::from_name("item").unwrap()).gravity_after_move);
	}

	#[test]
	fn sizes() {
		assert_eq!(EntityType::from_name("zombie").unwrap().size(), (0.6, 1.95));
		assert_eq!(EntityType::from_name("oak_boat").unwrap().size(), (1.375, 0.5625));
		assert_eq!(EntityType::player().size(), (0.6, 1.8));
		assert_eq!(Physics::for_type(EntityType::from_name("item").unwrap()).gravity, 0.04);
	}
}
