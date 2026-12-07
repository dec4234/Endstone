use super::*;
use crate::entity::damage::DamageSource;
use crate::entity::path::tests::{at, wall, world};
use crate::entity::physics::{Physics, collect_boxes};
use crate::entity::{Entity, EntityType};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::player::gamemode::GameMode;
use crate::player::{PlayerId, Vec3};
use crate::testing;
use sandstone::protocol::game::world::block_states::GLASS;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A flat world with a spectator player at the origin, so that the chunks stay loaded (a
/// spectator is not a target, and `LookAtPlayer` does not see it).
fn context() -> (GameContext, InstanceId) {
	let mut ctx = testing::context();
	let instance = ctx.instances.add(world());
	player(&mut ctx, instance, Vec3::new(0.5, 10.0, 0.5), GameMode::Spectator);
	(ctx, instance)
}

fn ty(name: &str) -> EntityType {
	EntityType::from_name(name).unwrap()
}

fn run(ctx: &mut GameContext, ticks: usize) {
	for _ in 0..ticks {
		testing::tick(ctx);
	}
}

fn player(ctx: &mut GameContext, instance: InstanceId, position: Vec3, mode: GameMode) -> PlayerId {
	let (id, client) = testing::add_player(ctx, "Steve", instance, position, mode);
	// The test does not read the packets.
	std::mem::forget(client);
	id
}

fn ai_of(ctx: &mut GameContext, id: EntityId) -> &mut AiBehavior {
	ctx.entities.get_mut(id).unwrap().ai_mut().unwrap()
}

fn horizontal_distance(a: Vec3, b: Vec3) -> f64 {
	((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

// ---------------------------------------------------------------------------------------------
// The selector
// ---------------------------------------------------------------------------------------------

struct Probe {
	name: &'static str,
	flags: GoalFlags,
	can: Arc<AtomicBool>,
	interruptible: bool,
	log: Arc<Mutex<Vec<String>>>,
}

impl Goal for Probe {
	fn flags(&self) -> GoalFlags {
		self.flags
	}

	fn can_start(&mut self, _ai: &mut Ai) -> bool {
		self.can.load(Ordering::Relaxed)
	}

	fn start(&mut self, _ai: &mut Ai) {
		self.log.lock().unwrap().push(format!("start {}", self.name));
	}

	fn stop(&mut self, _ai: &mut Ai) {
		self.log.lock().unwrap().push(format!("stop {}", self.name));
	}

	fn is_interruptible(&self) -> bool {
		self.interruptible
	}
}

#[test]
fn the_selector_gives_flags_by_priority() {
	let (mut ctx, instance) = context();
	let entity = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0))).unwrap();
	let mut mob = Mob::new(ty("zombie"));
	let log = Arc::new(Mutex::new(Vec::new()));
	let probe = |name, flags, can: bool, interruptible| {
		let flag = Arc::new(AtomicBool::new(can));
		(
			Probe {
				name,
				flags,
				can: flag.clone(),
				interruptible,
				log: log.clone(),
			},
			flag,
		)
	};
	let (walk, _) = probe("walk", GoalFlags::MOVE, true, true);
	let (look, _) = probe("look", GoalFlags::LOOK, true, true);
	let (chase, chase_can) = probe("chase", GoalFlags::MOVE | GoalFlags::JUMP, false, true);
	let mut selector = GoalSelector::new();
	selector.add(5, walk).add(6, look).add(1, chase);
	let mut ai = Ai {
		ctx: &mut ctx,
		entity,
		mob: &mut mob,
	};
	let take = || std::mem::take(&mut *log.lock().unwrap());

	selector.tick(&mut ai);
	assert_eq!(take(), ["start walk", "start look"], "different flags run at the same time");
	selector.tick(&mut ai);
	assert!(take().is_empty());

	chase_can.store(true, Ordering::Relaxed);
	selector.tick(&mut ai);
	assert_eq!(take(), ["stop walk", "start chase"], "a higher priority takes the move flag; look runs on");
	assert!(selector.is_running::<Probe>());

	chase_can.store(false, Ordering::Relaxed);
	selector.tick(&mut ai);
	assert_eq!(take(), ["stop chase", "start walk"]);

	// A goal that is not interruptible keeps its flags.
	let mut selector = GoalSelector::new();
	let (stubborn, _) = probe("stubborn", GoalFlags::MOVE, true, false);
	let (urgent, urgent_can) = probe("urgent", GoalFlags::MOVE, false, true);
	selector.add(5, stubborn).add(1, urgent);
	selector.tick(&mut ai);
	urgent_can.store(true, Ordering::Relaxed);
	selector.tick(&mut ai);
	assert_eq!(take(), ["start stubborn"]);

	// A disabled flag stops the goal, and a removed goal stops and goes away.
	selector.set_disabled(GoalFlags::MOVE);
	selector.tick(&mut ai);
	assert_eq!(take(), ["stop stubborn"]);
	selector.set_disabled(GoalFlags::NONE);
	selector.remove::<Probe>();
	selector.tick(&mut ai);
	assert!(selector.is_empty());
	assert!(take().is_empty());
}

// ---------------------------------------------------------------------------------------------
// The controls
// ---------------------------------------------------------------------------------------------

/// A zombie walks at the vanilla speed (about 0.117 blocks in each tick on stone).
#[test]
fn the_move_control_walks_at_the_vanilla_speed() {
	let (mut ctx, instance) = context();
	let ai = AiBehavior::new(ty("zombie")).goal(0, MoveTo::new(at(30, 0), 1.0, |_| {}));
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(ai)).unwrap();
	run(&mut ctx, 40);
	let a = ctx.entities.get(z).unwrap().position();
	run(&mut ctx, 20);
	let b = ctx.entities.get(z).unwrap().position();
	let speed = horizontal_distance(a, b) / 20.0;
	assert!((speed - 0.1165).abs() < 0.005, "speed {speed}");
	assert!((b.z - 0.5).abs() < 0.05, "a straight line: {b:?}");
	let e = ctx.entities.get(z).unwrap();
	assert!((wrap_degrees(e.yaw() - yaw_of(1.0, 0.0))).abs() < 1.0, "the body faces east: {}", e.yaw());
}

/// The move control jumps a step of one block, and `MoveTo` calls its closure at the end and
/// goes away.
#[test]
fn move_to_jumps_a_step_and_calls_the_closure() {
	let (mut ctx, instance) = context();
	wall(ctx.instances.get_mut(instance).unwrap(), 3, -30, 30, 1);
	let arrived = Arc::new(AtomicBool::new(false));
	let flag = arrived.clone();
	let ai = AiBehavior::new(ty("zombie")).goal(0, MoveTo::new(at(6, 0), 1.0, move |_| flag.store(true, Ordering::Relaxed)));
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(ai)).unwrap();
	let mut top = 0.0f64;
	for _ in 0..200 {
		testing::tick(&mut ctx);
		top = top.max(ctx.entities.get(z).unwrap().position().y);
		if arrived.load(Ordering::Relaxed) {
			break;
		}
	}
	assert!(arrived.load(Ordering::Relaxed), "{:?}", ctx.entities.get(z).unwrap().position());
	assert!(top >= 1.0, "it went over the step: {top}");
	testing::tick(&mut ctx);
	assert!(ai_of(&mut ctx, z).goals.is_empty(), "the finished goal is removed");
}

#[test]
fn move_to_calls_on_fail_when_there_is_no_way() {
	let (mut ctx, instance) = context();
	// A closed box around the goal.
	let inst = ctx.instances.get_mut(instance).unwrap();
	wall(inst, 8, 8, 12, 3);
	wall(inst, 12, 8, 12, 3);
	for x in 9..12 {
		wall(inst, x, 8, 8, 3);
		wall(inst, x, 12, 12, 3);
	}
	let failed = Arc::new(AtomicBool::new(false));
	let flag = failed.clone();
	let goal = MoveTo::new(at(10, 10), 1.0, |_| panic!("no way in")).on_fail(move |_| flag.store(true, Ordering::Relaxed));
	let mut ai = AiBehavior::new(ty("zombie")).goal(0, goal);
	ai.mob.navigator.options.max_nodes = 2_000;
	ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(ai)).unwrap();
	for _ in 0..400 {
		testing::tick(&mut ctx);
		if failed.load(Ordering::Relaxed) {
			break;
		}
	}
	assert!(failed.load(Ordering::Relaxed));
}

/// A lobby NPC: it stands still and its head turns to the nearest player.
#[test]
fn look_at_player_always_turns_to_the_nearest_player() {
	let (mut ctx, instance) = context();
	let npc_type = EntityType::player();
	let ai = AiBehavior::new(npc_type).goal(0, LookAtPlayer::always(8.0));
	let npc = ctx.spawn_entity(instance, Entity::new(npc_type, at(0, 0)).with_ai(ai)).unwrap();
	let steve = player(&mut ctx, instance, Vec3::new(5.5, 0.0, 0.5), GameMode::Creative);
	run(&mut ctx, 30);
	let e = ctx.entities.get(npc).unwrap();
	assert!((wrap_degrees(e.head_yaw() - yaw_of(1.0, 0.0))).abs() < 1.0, "head yaw {}", e.head_yaw());
	assert!(e.pitch().abs() < 1.0, "the eyes are at the same height: {}", e.pitch());
	assert_eq!(horizontal_distance(e.position(), at(0, 0)), 0.0, "it does not walk");

	// The player moves behind the NPC on its east side.
	ctx.players.get_mut(steve).unwrap().position = Vec3::new(3.5, 0.0, -5.5);
	for _ in 0..40 {
		run(&mut ctx, 1);
		let e = ctx.entities.get(npc).unwrap();
		assert!(wrap_degrees(e.head_yaw() - e.yaw()).abs() <= 90.0);
	}
	let e = ctx.entities.get(npc).unwrap();
	assert_eq!(e.yaw(), 0.0);
	assert_eq!(e.head_yaw(), -90.0);

	// Out of range: the head turns back to the body.
	ctx.players.get_mut(steve).unwrap().position = Vec3::new(0.5, 0.0, -30.5);
	run(&mut ctx, 40);
	let e = ctx.entities.get(npc).unwrap();
	assert!((wrap_degrees(e.head_yaw() - e.yaw())).abs() < 1.0);
}

#[test]
fn look_at_player_can_turn_the_body_to_track_behind_it() {
	let (mut ctx, instance) = context();
	let npc_type = EntityType::player();
	let ai = AiBehavior::new(npc_type).goal(0, LookAtPlayer::always(8.0).with_body_turn());
	let npc = ctx.spawn_entity(instance, Entity::new(npc_type, at(0, 0)).with_ai(ai)).unwrap();
	player(&mut ctx, instance, Vec3::new(0.5, 0.0, -5.5), GameMode::Creative);

	let mut started_turning = false;
	for _ in 0..30 {
		run(&mut ctx, 1);
		let e = ctx.entities.get(npc).unwrap();
		if !started_turning && (e.yaw() != 0.0 || e.head_yaw() != 0.0) {
			assert_eq!(e.yaw(), -10.0);
			assert_eq!(e.head_yaw(), -10.0);
			started_turning = true;
		}
		assert!(wrap_degrees(e.head_yaw() - e.yaw()).abs() <= 90.0);
	}
	assert!(started_turning);
	let e = ctx.entities.get(npc).unwrap();
	assert!(wrap_degrees(e.head_yaw() - 180.0).abs() < 1.0);
	assert!(wrap_degrees(e.yaw() - 180.0).abs() < 1.0, "the body faces the player: {}", e.yaw());
	assert_eq!(horizontal_distance(e.position(), at(0, 0)), 0.0);
}

#[test]
fn look_at_player_keeps_head_in_front_during_turn_and_snapback() {
	for (look, idle_yaw, idle_pitch) in [
		(LookAtPlayer::always(8.0).with_body_turn().with_spawn_snapback(), 0.0, 15.0),
		(LookAtPlayer::always(8.0).with_body_turn().with_snapback(45.0, -20.0), 45.0, -20.0),
	] {
		let (mut ctx, instance) = context();
		let npc_type = EntityType::player();
		let ai = AiBehavior::new(npc_type).goal(0, look);
		let npc = ctx.spawn_entity(instance, Entity::new(npc_type, at(0, 0)).with_rotation(0.0, 15.0).with_ai(ai)).unwrap();
		let steve = player(&mut ctx, instance, Vec3::new(5.5, 0.0, 0.5), GameMode::Creative);
		run(&mut ctx, 30);
		assert_eq!(ctx.entities.get(npc).unwrap().head_yaw(), -90.0);

		// Move from the right edge of the NPC's view to behind its left shoulder,
		// so the body initially needs to turn away from the old head direction.
		for (position, expected_yaw) in [(Vec3::new(-2.5, 0.0, -5.5), yaw_of(-3.0, -6.0)), (Vec3::new(0.5, 0.0, -30.5), idle_yaw)] {
			ctx.players.get_mut(steve).unwrap().position = position;
			for _ in 0..40 {
				let e = ctx.entities.get(npc).unwrap();
				let (old_body, old_head) = (e.yaw(), e.head_yaw());
				run(&mut ctx, 1);
				let e = ctx.entities.get(npc).unwrap();
				for (body, head) in [(e.yaw(), e.head_yaw()), (old_body, e.head_yaw()), (e.yaw(), old_head)] {
					assert!(wrap_degrees(head - body).abs() <= 90.0);
				}
			}
			let e = ctx.entities.get(npc).unwrap();
			assert!(wrap_degrees(e.yaw() - expected_yaw).abs() < 0.01);
			assert!(wrap_degrees(e.head_yaw() - expected_yaw).abs() < 0.01);
		}
		assert_eq!(ctx.entities.get(npc).unwrap().pitch(), idle_pitch);
	}
}

#[test]
fn line_of_sight_stops_at_blocks() {
	let mut instance = world();
	let (a, b) = (Vec3::new(0.5, 1.5, 0.5), Vec3::new(6.5, 1.5, 0.5));
	assert!(line_of_sight(&instance, a, b));
	assert!(line_of_sight(&instance, a, Vec3::new(6.5, 1.5, 6.5)));
	instance.set_block(crate::BlockPos::new(3, 1, 0), GLASS);
	assert!(!line_of_sight(&instance, a, b));
	assert!(!line_of_sight(&instance, b, a));
	assert!(line_of_sight(&instance, Vec3::new(0.5, 2.5, 0.5), Vec3::new(6.5, 2.5, 0.5)), "over the block");
	assert!(!line_of_sight(&instance, a, Vec3::new(0.5, -1.5, 0.5)), "into the ground");
}

// ---------------------------------------------------------------------------------------------
// Attack and target goals
// ---------------------------------------------------------------------------------------------

fn hostile_zombie() -> AiBehavior {
	AiBehavior::new(ty("zombie"))
		.goal(2, MeleeAttack::new(1.0, 3.0))
		.goal(7, RandomStroll::new(1.0))
		.goal(8, LookAtPlayer::new(8.0))
		.target_goal(1, HurtByTarget::new())
		.target_goal(2, NearestAttackableTarget::players(16.0))
}

#[test]
fn a_zombie_attacks_a_survival_player_and_not_a_creative_player() {
	let (mut ctx, instance) = context();
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(hostile_zombie())).unwrap();
	let creative = player(&mut ctx, instance, Vec3::new(4.5, 0.0, 0.5), GameMode::Creative);
	run(&mut ctx, 100);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), None);
	assert_eq!(ctx.players.get(creative).unwrap().health().current(), 20.0);

	let survival = player(&mut ctx, instance, Vec3::new(-6.5, 0.0, 0.5), GameMode::Survival);
	let mut targeted = false;
	let mut hits = Vec::new();
	let mut health = 20.0;
	// The zombie can stroll away first, so give it time. It kills the player after 7 hits.
	for t in 0..200 {
		testing::tick(&mut ctx);
		targeted |= ai_of(&mut ctx, z).mob.target() == Some(survival.into());
		let now = ctx.players.get(survival).unwrap().health().current();
		if now < health {
			hits.push(t);
			assert!(health - now == 3.0 || now == 0.0, "a hit is 3 damage: {health} to {now}");
		}
		health = now;
	}
	assert!(targeted);
	assert!(hits.len() >= 3, "hits at {hits:?}");
	assert!(hits.windows(2).all(|w| w[1] - w[0] == 20), "one hit in 20 ticks: {hits:?}");
	let last = ctx.players.get(survival).unwrap().health().last_damage().unwrap().source.clone();
	assert_eq!(last.attacker, Some(z.into()));

	// The player goes to creative mode: the zombie forgets it.
	ctx.players.get_mut(survival).unwrap().game_mode = GameMode::Creative;
	run(&mut ctx, 5);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), None);
}

#[test]
fn a_zombie_does_not_target_a_player_that_it_cannot_see() {
	let (mut ctx, instance) = context();
	wall(ctx.instances.get_mut(instance).unwrap(), 3, -40, 40, 3);
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(hostile_zombie())).unwrap();
	player(&mut ctx, instance, Vec3::new(6.5, 0.0, 0.5), GameMode::Survival);
	run(&mut ctx, 100);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), None);
}

#[test]
fn hurt_by_target_targets_the_attacker_and_alerts_others() {
	let (mut ctx, instance) = context();
	let peaceful = || AiBehavior::new(ty("zombie")).target_goal(1, HurtByTarget::new().alerting_others());
	let a = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(peaceful())).unwrap();
	let b = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(3, 3)).with_ai(peaceful())).unwrap();
	let far = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(40, 40)).with_ai(peaceful())).unwrap();
	let steve = player(&mut ctx, instance, Vec3::new(2.5, 0.0, 0.5), GameMode::Survival);
	run(&mut ctx, 20);
	assert_eq!(ai_of(&mut ctx, a).mob.target(), None);
	ctx.damage(a, 1.0, DamageSource::player_attack(steve));
	testing::tick(&mut ctx);
	assert_eq!(ai_of(&mut ctx, a).mob.target(), Some(steve.into()));
	assert_eq!(ai_of(&mut ctx, b).mob.target(), Some(steve.into()), "alerted");
	assert_eq!(ai_of(&mut ctx, far).mob.target(), None, "too far");
}

/// The target goals of a mob with a target that dies stop, and the target is clear.
#[test]
fn a_dead_target_is_forgotten() {
	let (mut ctx, instance) = context();
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(hostile_zombie())).unwrap();
	let steve = player(&mut ctx, instance, Vec3::new(3.5, 0.0, 0.5), GameMode::Survival);
	run(&mut ctx, 60);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), Some(steve.into()));
	ctx.kill(steve, DamageSource::generic_kill());
	testing::tick(&mut ctx);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), None);
	assert!(!ai_of(&mut ctx, z).goals.is_running::<MeleeAttack>());
}

#[test]
fn ranged_attack_keeps_its_distance_and_shoots() {
	let (mut ctx, instance) = context();
	let shots = Arc::new(Mutex::new(Vec::new()));
	let log = shots.clone();
	let ai = AiBehavior::new(ty("skeleton"))
		.goal(2, RangedAttack::new(1.0, 20, 10.0, move |ai, target, power| log.lock().unwrap().push((ai.ctx.tick, target, power))))
		.target_goal(2, NearestAttackableTarget::players(16.0));
	let s = ctx.spawn_entity(instance, Entity::new(ty("skeleton"), at(0, 0)).with_ai(ai)).unwrap();
	let steve = player(&mut ctx, instance, Vec3::new(15.5, 0.0, 0.5), GameMode::Survival);
	run(&mut ctx, 200);
	let p = ctx.entities.get(s).unwrap().position();
	let d = horizontal_distance(p, Vec3::new(15.5, 0.0, 0.5));
	assert!(d <= 10.0 && d > 7.0, "it walks into range and stops: {d}");
	let shots = shots.lock().unwrap();
	assert!(shots.len() >= 5, "{} shots", shots.len());
	assert!(shots.iter().all(|(_, t, power)| *t == EntityRef::Player(steve) && (0.1..=1.0).contains(power)));
	assert!(shots.windows(2).all(|w| w[1].0 - w[0].0 == 20), "one shot in 20 ticks");
}

// ---------------------------------------------------------------------------------------------
// Move goals
// ---------------------------------------------------------------------------------------------

#[test]
fn flee_runs_away_from_a_player() {
	let (mut ctx, instance) = context();
	let ai = AiBehavior::new(ty("chicken")).goal(1, Flee::new(TargetFilter::players(), 8.0, 1.0, 1.4));
	let c = ctx.spawn_entity(instance, Entity::new(ty("chicken"), at(0, 0)).with_ai(ai)).unwrap();
	let steve = Vec3::new(2.5, 0.0, 0.5);
	player(&mut ctx, instance, steve, GameMode::Survival);
	run(&mut ctx, 100);
	let d = horizontal_distance(ctx.entities.get(c).unwrap().position(), steve);
	assert!(d > 7.0, "distance {d}");
}

#[test]
fn random_stroll_stays_in_its_area() {
	let (mut ctx, instance) = context();
	let area = Aabb::new(Vec3::new(-4.0, -1.0, -4.0), Vec3::new(4.0, 3.0, 4.0));
	let ai = AiBehavior::new(ty("sheep")).goal(1, RandomStroll::new(1.0).within(area).with_interval(10));
	// It starts outside the area and walks into it.
	let s = ctx.spawn_entity(instance, Entity::new(ty("sheep"), at(12, 0)).with_ai(ai)).unwrap();
	let mut inside = false;
	let mut points = Vec::new();
	for _ in 0..2000 {
		testing::tick(&mut ctx);
		let p = ctx.entities.get(s).unwrap().position();
		let now_inside = p.x >= -4.5 && p.x <= 4.5 && p.z >= -4.5 && p.z <= 4.5;
		if inside {
			assert!(now_inside, "it left the area: {p:?}");
		}
		inside |= now_inside;
		if inside && points.iter().all(|q: &Vec3| horizontal_distance(*q, p) > 1.5) {
			points.push(p);
		}
	}
	assert!(inside);
	assert!(points.len() >= 4, "it walks around: {points:?}");
}

#[test]
fn follow_walks_after_a_player_and_teleports_when_far() {
	let (mut ctx, instance) = context();
	let steve = player(&mut ctx, instance, at(0, 0), GameMode::Survival);
	let ai = AiBehavior::new(ty("wolf")).goal(1, Follow::new(steve, 1.0).with_teleport(24.0));
	let w = ctx.spawn_entity(instance, Entity::new(ty("wolf"), at(12, 0)).with_ai(ai)).unwrap();
	run(&mut ctx, 150);
	let d = horizontal_distance(ctx.entities.get(w).unwrap().position(), at(0, 0));
	assert!(d < 2.5, "distance {d}");
	// Far away: a teleport.
	ctx.players.get_mut(steve).unwrap().position = at(40, 40);
	run(&mut ctx, 3);
	let d = horizontal_distance(ctx.entities.get(w).unwrap().position(), at(40, 40));
	assert!((1.0..3.0).contains(&d), "next to the player: {d}");
}

#[test]
fn a_mob_opens_a_door_on_its_way() {
	let (mut ctx, instance) = context();
	use crate::instance::block::{property, with_property};
	use sandstone::protocol::game::world::block_states::OAK_DOOR;
	let inst = ctx.instances.get_mut(instance).unwrap();
	wall(inst, 3, -40, 40, 3);
	let door = with_property(OAK_DOOR, "facing", "west").unwrap();
	inst.set_block(crate::BlockPos::new(3, 0, 0), door);
	inst.set_block(crate::BlockPos::new(3, 1, 0), with_property(door, "half", "upper").unwrap());
	let arrived = Arc::new(AtomicBool::new(false));
	let flag = arrived.clone();
	let ai = AiBehavior::new(ty("villager"))
		.with_open_doors(true)
		.goal(0, MoveTo::new(at(6, 0), 1.0, move |_| flag.store(true, Ordering::Relaxed)));
	ctx.spawn_entity(instance, Entity::new(ty("villager"), at(0, 0)).with_ai(ai)).unwrap();
	run(&mut ctx, 200);
	assert!(arrived.load(Ordering::Relaxed));
	let door = ctx.instances.get(instance).unwrap().get_block(crate::BlockPos::new(3, 0, 0)).unwrap();
	assert_eq!(property(door, "open"), Some("true"));
}

// ---------------------------------------------------------------------------------------------
// Swimming, flying, climbing and doors
// ---------------------------------------------------------------------------------------------

fn fill(ctx: &mut GameContext, instance: InstanceId, min: (i32, i32, i32), max: (i32, i32, i32), state: i32) {
	let inst = ctx.instances.get_mut(instance).unwrap();
	for x in min.0..=max.0 {
		for y in min.1..=max.1 {
			for z in min.2..=max.2 {
				inst.set_block(crate::BlockPos::new(x, y, z), state);
			}
		}
	}
}

/// A zombie in deep water sinks slowly with no goals, and stays at the top with `Float`.
#[test]
fn water_slows_a_fall_and_float_keeps_a_mob_at_the_top() {
	use sandstone::protocol::game::world::block_states::WATER;
	let (mut ctx, instance) = context();
	fill(&mut ctx, instance, (0, -10, -8), (15, -1, 7), WATER);
	let sinker = ctx
		.spawn_entity(instance, Entity::new(ty("zombie"), Vec3::new(3.5, -1.0, 0.5)).with_ai(AiBehavior::new(ty("zombie"))))
		.unwrap();
	let floater = ctx
		.spawn_entity(instance, Entity::new(ty("zombie"), Vec3::new(8.5, -1.0, 0.5)).with_ai(AiBehavior::new(ty("zombie")).goal(0, Float)))
		.unwrap();
	run(&mut ctx, 10);
	let e = ctx.entities.get(sinker).unwrap();
	assert!(e.physics().unwrap().in_water());
	assert!(e.position().y > -2.0, "water slows the fall: {:?}", e.position());
	run(&mut ctx, 190);
	assert!(ctx.entities.get(sinker).unwrap().position().y < -4.0, "{:?}", ctx.entities.get(sinker).unwrap().position());
	let y = ctx.entities.get(floater).unwrap().position().y;
	assert!(y > -2.5, "the mob floats: {y}");
	assert!(ai_of(&mut ctx, floater).mob.navigator.options.can_float);
}

/// A mob with `with_climbing` walks to a ladder and climbs it to the top of a wall.
#[test]
fn a_mob_climbs_a_ladder() {
	use sandstone::protocol::game::world::block_states::LADDER;
	let (mut ctx, instance) = context();
	wall(ctx.instances.get_mut(instance).unwrap(), 3, -40, 40, 4);
	let ladder = crate::instance::block::with_property(LADDER, "facing", "west").unwrap();
	fill(&mut ctx, instance, (2, 0, 0), (2, 3, 0), ladder);
	let arrived = Arc::new(AtomicBool::new(false));
	let flag = arrived.clone();
	let ai = AiBehavior::new(ty("zombie"))
		.with_climbing(true)
		.goal(0, MoveTo::new(Vec3::new(3.5, 4.0, 0.5), 1.0, move |_| flag.store(true, Ordering::Relaxed)).with_reach(0.4));
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(ai)).unwrap();
	run(&mut ctx, 300);
	let p = ctx.entities.get(z).unwrap().position();
	assert!(arrived.load(Ordering::Relaxed), "{p:?}");
	assert!(p.y >= 4.0, "{p:?}");
}

/// A cod swims around a pillar to a point in the water, and a bee flies over a wall.
#[test]
fn a_fish_swims_and_a_bee_flies_to_a_point() {
	use sandstone::protocol::game::world::block_states::{STONE, WATER};
	let (mut ctx, instance) = context();
	fill(&mut ctx, instance, (0, -6, -8), (15, -1, 7), WATER);
	fill(&mut ctx, instance, (6, -6, -1), (6, -1, 1), STONE);
	let swam = Arc::new(AtomicBool::new(false));
	let flag = swam.clone();
	let ai = AiBehavior::new(ty("cod")).goal(0, MoveTo::new(Vec3::new(11.5, -4.0, 0.5), 1.0, move |_| flag.store(true, Ordering::Relaxed)));
	let cod = ctx.spawn_entity(instance, Entity::new(ty("cod"), Vec3::new(2.5, -4.0, 0.5)).with_ai(ai)).unwrap();

	wall(ctx.instances.get_mut(instance).unwrap(), -10, -40, 40, 4);
	let flew = Arc::new(AtomicBool::new(false));
	let flag = flew.clone();
	let ai = AiBehavior::new(ty("bee")).goal(0, MoveTo::new(Vec3::new(-14.5, 1.0, 0.5), 1.0, move |_| flag.store(true, Ordering::Relaxed)));
	let bee = ctx.spawn_entity(instance, Entity::new(ty("bee"), Vec3::new(-5.5, 1.0, 0.5)).with_ai(ai)).unwrap();
	let mut top = 0.0f64;
	for _ in 0..400 {
		testing::tick(&mut ctx);
		if let Some(e) = ctx.entities.get(bee) {
			top = top.max(e.position().y);
		}
		let p = ctx.entities.get(cod).unwrap().position();
		assert!(p.y < 0.0, "the cod stays in the water: {p:?}");
	}
	assert!(swam.load(Ordering::Relaxed), "{:?}", ctx.entities.get(cod).unwrap().position());
	assert!(flew.load(Ordering::Relaxed), "{:?}", ctx.entities.get(bee).unwrap().position());
	assert!(top >= 4.0, "over the wall: {top}");
	assert_eq!(ctx.entities.get(bee).unwrap().physics().unwrap().gravity, 0.0);
}

/// A villager opens a door on its way and `CloseDoors` closes it after it goes through.
#[test]
fn close_doors_closes_the_door_after_the_mob() {
	use crate::instance::block::{property, with_property};
	use sandstone::protocol::game::world::block_states::OAK_DOOR;
	let (mut ctx, instance) = context();
	let inst = ctx.instances.get_mut(instance).unwrap();
	wall(inst, 3, -40, 40, 3);
	let door = with_property(OAK_DOOR, "facing", "west").unwrap();
	inst.set_block(crate::BlockPos::new(3, 0, 0), door);
	inst.set_block(crate::BlockPos::new(3, 1, 0), with_property(door, "half", "upper").unwrap());
	let ai = AiBehavior::new(ty("villager"))
		.with_open_doors(true)
		.goal(0, CloseDoors::new())
		.goal(1, MoveTo::new(at(8, 0), 1.0, |_| {}));
	ctx.spawn_entity(instance, Entity::new(ty("villager"), at(0, 0)).with_ai(ai)).unwrap();
	let block = |ctx: &GameContext| ctx.instances.get(instance).unwrap().get_block(crate::BlockPos::new(3, 0, 0)).unwrap();
	let mut opened = false;
	for _ in 0..300 {
		testing::tick(&mut ctx);
		opened |= property(block(&ctx), "open") == Some("true");
	}
	assert!(opened, "the villager opened the door");
	assert_eq!(property(block(&ctx), "open"), Some("false"), "and closed it");
	let upper = ctx.instances.get(instance).unwrap().get_block(crate::BlockPos::new(3, 1, 0)).unwrap();
	assert_eq!(property(upper, "open"), Some("false"));
}

/// `MobTargetChange` fires with the reason, and a listener can cancel the change.
#[test]
fn target_changes_fire_an_event_that_can_cancel_them() {
	use crate::event::{Cancellable, MobTargetChange, TargetReason};
	let (mut ctx, instance) = context();
	let log = Arc::new(Mutex::new(Vec::new()));
	let seen = log.clone();
	let block = Arc::new(AtomicBool::new(true));
	let blocking = block.clone();
	ctx.events.on(move |_, e: &mut MobTargetChange| {
		seen.lock().unwrap().push((e.reason, e.previous, e.target));
		if blocking.load(Ordering::Relaxed) && e.reason == TargetReason::Closest {
			e.cancel();
		}
	});
	let z = ctx.spawn_entity(instance, Entity::new(ty("zombie"), at(0, 0)).with_ai(hostile_zombie())).unwrap();
	let steve = player(&mut ctx, instance, Vec3::new(3.5, 0.0, 0.5), GameMode::Survival);
	run(&mut ctx, 60);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), None, "the listener cancelled the target");
	assert!(log.lock().unwrap().iter().any(|(r, _, t)| *r == TargetReason::Closest && *t == Some(steve.into())));
	block.store(false, Ordering::Relaxed);
	run(&mut ctx, 60);
	assert_eq!(ai_of(&mut ctx, z).mob.target(), Some(steve.into()));
	ctx.kill(steve, DamageSource::generic_kill());
	testing::tick(&mut ctx);
	assert_eq!(log.lock().unwrap().last().copied(), Some((TargetReason::TargetLost, Some(steve.into()), None)));
}

// ---------------------------------------------------------------------------------------------
// The "done when" test of milestone 15
// ---------------------------------------------------------------------------------------------

/// True if the box goes into a block collision box.
fn in_a_block(instance: &crate::Instance, aabb: &Aabb, boxes: &mut Vec<Aabb>) -> bool {
	let shrunk = Aabb::new(
		Vec3::new(aabb.min.x + 1e-3, aabb.min.y + 1e-3, aabb.min.z + 1e-3),
		Vec3::new(aabb.max.x - 1e-3, aabb.max.y - 1e-3, aabb.max.z - 1e-3),
	);
	collect_boxes(instance, &shrunk, boxes);
	boxes.iter().any(|b| b.intersects(&shrunk))
}

/// 200 zombies with AI follow a player through a maze: the tick stays short, no zombie is ever
/// in a block, and all get to the player.
#[test]
fn benchmark_200_zombies_follow_a_player_through_a_maze() {
	let (mut ctx, instance) = context();
	let cells = crate::game::path::tests::maze(&mut ctx, instance);
	let goal = at(15, 15);
	let steve = player(&mut ctx, instance, goal, GameMode::Creative);
	let zombie = ty("zombie");
	let mut zombies = Vec::new();
	for i in 0..200 {
		let (x, z) = cells[(i * 37 + 11) % cells.len()];
		let ai = AiBehavior::new(zombie).goal(1, Follow::new(steve, 1.0).with_distances(1.5, 1.0)).goal(2, RandomLookAround::new());
		// No push between the zombies, so that all of them can get to the player in the narrow
		// ways of the maze.
		let entity = Entity::new(zombie, at(x, z)).with_physics(Physics::for_type(zombie).with_pushable(false)).with_ai(ai);
		zombies.push(ctx.spawn_entity(instance, entity).unwrap());
	}
	let mut slowest = Duration::ZERO;
	let mut total = Duration::ZERO;
	let mut boxes = Vec::new();
	let mut ticks = 0;
	let arrived = |ctx: &GameContext| zombies.iter().filter(|z| horizontal_distance(ctx.entities.get(**z).unwrap().position(), goal) < 2.5).count();
	while ticks < 4000 && arrived(&ctx) < zombies.len() {
		let start = Instant::now();
		testing::tick(&mut ctx);
		let time = start.elapsed();
		slowest = slowest.max(time);
		total += time;
		ticks += 1;
		let inst = ctx.instances.get(instance).unwrap();
		for z in &zombies {
			let e = ctx.entities.get(*z).unwrap();
			assert!(!in_a_block(inst, &e.bounding_box(), &mut boxes), "tick {ticks}: a zombie is in a block at {:?}", e.position());
		}
	}
	let count = arrived(&ctx);
	println!(
		"200 AI zombies in a maze: {count} at the player after {ticks} ticks, mean tick {:?}, slowest {slowest:?}",
		total / ticks.max(1)
	);
	assert_eq!(count, zombies.len(), "not all zombies got to the player");
	if !cfg!(debug_assertions) {
		assert!(slowest < Duration::from_millis(50), "a tick took {slowest:?}");
	}
}
