//! The move, look and jump controls. They run after the goals, in this order, and change the
//! velocity and the rotation of the entity. The physics step then moves it.

use super::{eye_height, rotate_towards, wrap_degrees, yaw_of};
use crate::entity::EntityId;
use crate::entity::path::{NavMode, PathOptions, wants_jump};
use crate::entity::physics::friction;
use crate::game::GameContext;
use crate::player::Vec3;

/// What the move control does in this tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum MoveOperation {
	/// Stand still (no move input).
	#[default]
	Wait,
	/// Walk straight to a point, at `speed` times the movement speed.
	MoveTo { target: Vec3, speed: f64 },
	/// Walk with no turn: forward and to the right (both from -1 to 1), at `speed` times the
	/// movement speed. A ranged mob uses it to circle its target.
	Strafe { forward: f64, right: f64, speed: f64 },
}

/// Walks the entity with physics, like the vanilla `MoveControl`. A goal (or the navigator)
/// sets the operation in each tick; with no new operation, the entity stands still.
///
/// The move: the body turns to the point (at most `max_turn` degrees in each tick), and the
/// velocity gets the vanilla walk input. On the ground the input is `speed * speed * 0.216 /
/// friction^3` (0.6 friction gives `speed * speed`), and in the air it is `speed * 0.02`. With
/// the drag of the physics step, a zombie (speed 0.23) walks at about 0.117 blocks in each tick,
/// the same as vanilla.
///
/// In water and lava the input is 0.02 (the vanilla swim input). A flying entity
/// (`NavMode::Fly`), and a swimming entity (`NavMode::Swim`) in water, steer in three
/// dimensions: the velocity gets `speed * 0.1` in the direction of the point, and the pitch
/// turns to it.
#[derive(Debug, Clone)]
pub struct MoveControl {
	operation: MoveOperation,
	/// The largest turn of the body in one tick, in degrees. The default is 90.
	pub max_turn: f32,
	/// The input of the last tick (forward, right), for debug output.
	input: (f64, f64),
}

impl Default for MoveControl {
	fn default() -> Self {
		Self::new()
	}
}

impl MoveControl {
	pub fn new() -> Self {
		Self {
			operation: MoveOperation::Wait,
			max_turn: 90.0,
			input: (0.0, 0.0),
		}
	}

	/// Walk straight to a point in this tick. The navigator calls it with the next point of
	/// the path.
	pub fn move_to(&mut self, target: Vec3, speed: f64) {
		if target.is_finite() && speed.is_finite() {
			self.operation = MoveOperation::MoveTo {
				target,
				speed,
			};
		}
	}

	/// Walk forward and to the right with no turn in this tick.
	pub fn strafe(&mut self, forward: f64, right: f64, speed: f64) {
		if forward.is_finite() && right.is_finite() && speed.is_finite() {
			self.operation = MoveOperation::Strafe {
				forward,
				right,
				speed,
			};
		}
	}

	pub fn operation(&self) -> MoveOperation {
		self.operation
	}

	/// True if the entity got move input in the last tick.
	pub fn is_moving(&self) -> bool {
		self.input != (0.0, 0.0)
	}

	/// Fly or swim straight to a point.
	fn steer(&mut self, ctx: &mut GameContext, entity: EntityId, position: Vec3, target: Vec3, speed: f64) {
		let (dx, dy, dz) = (target.x - position.x, target.y - position.y, target.z - position.z);
		let length = (dx * dx + dy * dy + dz * dz).sqrt();
		if length < 1.0e-4 || speed <= 0.0 {
			return;
		}
		let Some(e) = ctx.entities.get_mut(entity) else { return };
		let accel = speed * 0.1 / length;
		let v = e.velocity();
		e.set_velocity_silent(Vec3::new(v.x + dx * accel, v.y + dy * accel, v.z + dz * accel));
		let horizontal = (dx * dx + dz * dz).sqrt();
		let yaw = if horizontal > 1.0e-4 {
			rotate_towards(e.yaw(), yaw_of(dx, dz), self.max_turn)
		} else {
			e.yaw()
		};
		let pitch = rotate_towards(e.pitch(), -(dy.atan2(horizontal).to_degrees() as f32), 10.0);
		e.set_rotation(yaw, pitch);
		self.input = (1.0, 0.0);
	}

	pub(crate) fn tick(&mut self, ctx: &mut GameContext, entity: EntityId, movement_speed: f64, jump: &mut JumpControl, options: &PathOptions) {
		let operation = std::mem::take(&mut self.operation);
		self.input = (0.0, 0.0);
		let Some(e) = ctx.entities.get(entity) else { return };
		if e.physics().is_none() {
			return;
		}
		let (position, mut yaw, on_ground, instance) = (e.position(), e.yaw(), e.on_ground(), e.instance());
		let physics = e.physics().expect("checked");
		let in_fluid = physics.in_water() || physics.in_lava();
		let steer_3d = options.mode == NavMode::Fly || (options.mode == NavMode::Swim && physics.in_water());
		let Some(inst) = ctx.instances.get(instance) else { return };
		if steer_3d
			&& let MoveOperation::MoveTo {
				target,
				speed,
			} = operation
		{
			self.steer(ctx, entity, position, target, speed * movement_speed);
			return;
		}
		let (forward, right, speed, should_jump) = match operation {
			MoveOperation::Wait => return,
			MoveOperation::MoveTo {
				target,
				speed,
			} => {
				let (dx, dy, dz) = (target.x - position.x, target.y - position.y, target.z - position.z);
				if dx * dx + dy * dy + dz * dz < 2.5e-7 {
					return;
				}
				if dx * dx + dz * dz > 2.5e-7 {
					yaw = rotate_towards(yaw, yaw_of(dx, dz), self.max_turn);
				}
				let speed = speed * movement_speed;
				// A point straight above or below (a ladder): no walk, only the climb.
				let forward = if dx * dx + dz * dz < 0.01 {
					0.0
				} else {
					speed
				};
				(forward, 0.0, speed, options.permits_light_at(inst, target) && wants_jump(inst, position, target, options))
			}
			MoveOperation::Strafe {
				forward,
				right,
				speed,
			} => {
				let speed = speed * movement_speed;
				let k = speed / (forward * forward + right * right).sqrt().max(1.0);
				(forward * k, right * k, speed, false)
			}
		};
		// The vanilla `travel` input: the input vector (normalized if longer than 1) times the
		// friction speed, turned by the yaw.
		let accel = if in_fluid {
			0.02
		} else if on_ground {
			let f = friction(inst, position);
			speed * 0.216 / (f * f * f)
		} else {
			0.02
		};
		let length_sq = forward * forward + right * right;
		let scale = accel / length_sq.sqrt().max(1.0);
		let (x, z) = (right * scale, forward * scale);
		let (sin, cos) = (yaw as f64).to_radians().sin_cos();
		let v = e.velocity();
		let next_velocity = Vec3::new(v.x + x * cos - z * sin, v.y, v.z + z * cos + x * sin);
		// Direct move input and turns between waypoints can aim outside the shaded route.
		let next = Vec3::new(position.x + next_velocity.x, position.y, position.z + next_velocity.z);
		if !options.permits_light_at(inst, next) {
			return;
		}
		if should_jump {
			jump.jump();
		}
		if length_sq < 1.0e-7 {
			return;
		}
		self.input = (forward, right);
		let e = ctx.entities.get_mut(entity).expect("checked");
		e.set_velocity_silent(next_velocity);
		let pitch = e.pitch();
		e.set_rotation(yaw, pitch);
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LookYaw {
	Free,
	Front,
	TurnBody,
}

/// Turns the head of the entity to a point, smoothly, like the vanilla `LookControl`. A goal
/// calls `look_at` in each tick; two ticks after the last call, the head turns back to the
/// body.
#[derive(Debug, Clone)]
pub struct LookControl {
	wanted: Option<Vec3>,
	cooldown: u32,
	yaw_speed: f32,
	pitch_speed: f32,
	yaw_mode: LookYaw,
	turning_body: bool,
	snapback: Option<(f32, f32)>,
	/// The default largest turn of the head in one tick on Y (yaw), in degrees. Vanilla uses 10.
	pub default_yaw_speed: f32,
	/// The default largest pitch change in one tick, in degrees. Vanilla uses 40.
	pub default_pitch_speed: f32,
	/// While the entity walks, the head turns at most this angle away from the body. Vanilla
	/// uses 75.
	pub max_head_turn: f32,
}

impl Default for LookControl {
	fn default() -> Self {
		Self::new()
	}
}

impl LookControl {
	pub fn new() -> Self {
		Self {
			wanted: None,
			cooldown: 0,
			yaw_speed: 10.0,
			pitch_speed: 40.0,
			yaw_mode: LookYaw::Free,
			turning_body: false,
			snapback: None,
			default_yaw_speed: 10.0,
			default_pitch_speed: 40.0,
			max_head_turn: 75.0,
		}
	}

	/// Look at a point with the default speeds.
	pub fn look_at(&mut self, point: Vec3) {
		self.look_at_with(point, self.default_yaw_speed, self.default_pitch_speed);
	}

	/// Look at a point with these speeds (degrees in each tick).
	pub fn look_at_with(&mut self, point: Vec3, yaw_speed: f32, pitch_speed: f32) {
		self.set_target(point, yaw_speed, pitch_speed, LookYaw::Free);
	}

	pub(super) fn look_at_player(&mut self, point: Vec3, yaw_mode: LookYaw) {
		self.set_target(point, self.default_yaw_speed, self.default_pitch_speed, yaw_mode);
	}

	pub(super) fn snap_back(&mut self, yaw: f32, pitch: f32) {
		self.snapback = Some((yaw, pitch));
		self.cooldown = 0;
		self.turning_body = false;
	}

	fn set_target(&mut self, point: Vec3, yaw_speed: f32, pitch_speed: f32, yaw_mode: LookYaw) {
		if point.is_finite() {
			if self.yaw_mode != yaw_mode || self.cooldown == 0 {
				self.turning_body = false;
			}
			self.wanted = Some(point);
			self.cooldown = 2;
			self.yaw_speed = yaw_speed;
			self.pitch_speed = pitch_speed;
			self.yaw_mode = yaw_mode;
		}
	}

	/// The point that the entity looks at now.
	pub fn wanted(&self) -> Option<Vec3> {
		(self.cooldown > 0).then_some(self.wanted).flatten()
	}

	pub(super) fn tick(&mut self, ctx: &mut GameContext, entity: EntityId, walking: bool, moving: bool) {
		let snapback = self.snapback.take();
		let Some(e) = ctx.entities.get_mut(entity) else { return };
		let (mut body, mut head) = (e.yaw(), e.head_yaw());
		let limit = match (self.yaw_mode, walking) {
			(LookYaw::Free, false) => None,
			(LookYaw::Free, true) => Some(self.max_head_turn),
			(_, false) => Some(90.0),
			(_, true) => Some(self.max_head_turn.min(90.0)),
		};
		// Like vanilla, the pitch goes back to 0 when the entity looks at nothing.
		let mut pitch = 0.0;
		if let Some((yaw, idle_pitch)) = snapback.filter(|_| !moving) {
			(body, head) = turn_head_and_body(body, head, yaw, true, 90.0, self.default_yaw_speed);
			pitch = rotate_towards(e.pitch(), idle_pitch, self.default_pitch_speed);
		} else if self.cooldown > 0 {
			self.cooldown -= 1;
			if let Some(point) = self.wanted {
				let p = e.position();
				let eye = p.y + eye_height(e.entity_type());
				let (dx, dy, dz) = (point.x - p.x, point.y - eye, point.z - p.z);
				let horizontal = (dx * dx + dz * dz).sqrt();
				if horizontal > 1.0e-5 {
					let target = yaw_of(dx, dz);
					if self.yaw_mode != LookYaw::Free {
						let limit = limit.unwrap_or(90.0);
						let turn_body = self.yaw_mode == LookYaw::TurnBody && !moving && (self.turning_body || wrap_degrees(target - body).abs() > limit);
						(body, head) = turn_head_and_body(body, head, target, turn_body, limit, self.yaw_speed);
						self.turning_body = turn_body && wrap_degrees(target - body) != 0.0;
					} else {
						head = rotate_towards(head, target, self.yaw_speed);
					}
				}
				let wanted_pitch = -(dy.atan2(horizontal).to_degrees() as f32);
				pitch = rotate_towards(0.0, wanted_pitch, self.pitch_speed);
			}
		} else {
			head = rotate_towards(head, body, 10.0);
		}
		if let Some(limit) = limit {
			let delta = wrap_degrees(head - body).clamp(-limit, limit);
			head = wrap_degrees(body + delta);
		}
		e.set_head_yaw(head);
		e.set_rotation(body, pitch);
	}
}

fn turn_head_and_body(body: f32, head: f32, target: f32, turn_body: bool, limit: f32, speed: f32) -> (f32, f32) {
	let head_offset = wrap_degrees(head - body).clamp(-limit, limit);
	let body_step = if turn_body {
		wrap_degrees(target - body).clamp(-speed, speed).clamp(head_offset - limit, head_offset + limit)
	} else {
		0.0
	};
	let target_offset = body_step + wrap_degrees(target - body - body_step).clamp(-limit, limit);
	let next_head = head_offset + (target_offset - head_offset).clamp(-speed, speed);
	// The client interpolates the two rotations independently. Keep the new head yaw
	// within the forward arc of both the old and new body yaw.
	let next_head = next_head.clamp(-limit + body_step.max(0.0), limit + body_step.min(0.0));
	(wrap_degrees(body + body_step), wrap_degrees(body + next_head))
}

/// Makes the entity jump, like the vanilla `JumpControl`: a goal or the move control calls
/// `jump`, and the entity jumps if it is on the ground. While it wants to jump, it jumps again
/// only after 10 ticks. It also sets `Physics::jumping`, so that the entity swims up in a fluid
/// and climbs up a ladder.
#[derive(Debug, Clone)]
pub struct JumpControl {
	jumping: bool,
	delay: u32,
	/// The jump velocity. The vanilla value is 0.42 (a jump of 1.25 blocks).
	pub power: f64,
}

impl Default for JumpControl {
	fn default() -> Self {
		Self::new()
	}
}

impl JumpControl {
	pub fn new() -> Self {
		Self {
			jumping: false,
			delay: 0,
			power: 0.42,
		}
	}

	/// Jump in this tick (if the entity is on the ground).
	pub fn jump(&mut self) {
		self.jumping = true;
	}

	pub(crate) fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.delay = self.delay.saturating_sub(1);
		let jumping = std::mem::take(&mut self.jumping);
		let Some(e) = ctx.entities.get_mut(entity) else { return };
		if let Some(p) = e.physics_mut() {
			p.jumping = jumping;
		}
		if !jumping {
			self.delay = 0;
			return;
		}
		if self.delay == 0 && e.on_ground() && e.physics().is_some() {
			let v = e.velocity();
			e.set_velocity_silent(Vec3::new(v.x, self.power, v.z));
			self.delay = 10;
		}
	}
}
