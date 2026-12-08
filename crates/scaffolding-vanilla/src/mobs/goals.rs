//! The vanilla goals of the mobs in `mobs` that are not in the core (`scaffolding::entity::ai::goals`).
//!
//! | Goal | Flags | What it does |
//! |---|---|---|
//! | `MobTick` | none | The vanilla state of each tick: age, love, the burn in the sun, eggs, climbing, the creeper fuse. |
//! | `Float` | jump | Swims up in water (the core goal, with the vanilla fluid physics). |
//! | `BreakDoor` | none | A zombie breaks a wooden door on its path in hard difficulty. |
//! | `Panic` | move | Runs to a random point after damage from an attacker, or while it burns. |
//! | `Tempt` | move, look | Follows a player that holds its food. |
//! | `Breed` | move, look | An animal in love walks to a partner in love and makes a baby. |
//! | `FollowParent` | move | A baby follows an adult of its type. |
//! | `EatGrass` | move, look, jump | A sheep eats grass and grows its wool again. |
//! | `Swell` | move | A creeper near its target stands and lights its fuse. |
//! | `ChaseTarget` | move, look | Walks to the target (a creeper). |
//! | `LeapAtTarget` | move, jump | Jumps at the target (a spider). |
//! | `MobMelee` | move, look | `MeleeAttack` with the damage of the difficulty. |
//! | `SpiderAttack` | move, look | `MobMelee` that forgets the target in the light. |
//! | `WhenDark` | (inner) | Runs a goal only in the dark (the spider targets). |
//! | `FleeSun` | move | A mob burning from sunlight walks to shade, even during combat. |

use super::{AGGRESSIVE, BREED_COOLDOWN, CREEPER_FUSE, MobKind, MobRules, MobState, brightness, create_baby, difficulty, index, is_day, light_level, mob_state};
use crate::survival::Difficulty;
use crate::survival::environment::{env_state, is_water, set_fire_ticks};
use scaffolding_core::entity::EquipmentSlot;
use scaffolding_core::entity::NodeKind;
pub use scaffolding_core::entity::ai::Float;
use scaffolding_core::entity::ai::goals::standable;
use scaffolding_core::entity::ai::{Ai, Goal, GoalFlags, MeleeAttack, RangedAttack, eye_height, eye_position, is_attackable};
use scaffolding_core::entity::meta::MetadataValue;
use scaffolding_core::instance::block::block_name;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_states::{AIR, DIRT};
use scaffolding_core::sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use scaffolding_core::sandstone::protocol::packets::{Packet, SetBlockDestroyStagePacket, WorldEventPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::{Position, WorldEventType};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, EntityId, EntityRef, PlayerId, Vec3};

fn block_pos(p: Vec3) -> BlockPos {
	BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

fn state(ai: &Ai) -> Option<MobState> {
	mob_state(ai.ctx, ai.entity).cloned()
}

fn state_mut<'a>(ai: &'a mut Ai) -> Option<&'a mut MobState> {
	ai.ctx.entities.get_mut(ai.entity)?.get_mut::<MobState>()
}

fn set_meta(ai: &mut Ai, index: u8, value: MetadataValue) {
	if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
		e.metadata_mut().set(index, value);
	}
}

fn block_at(ai: &Ai, pos: BlockPos) -> Option<i32> {
	ai.ctx.instances.get(ai.instance())?.get_block(pos)
}

/// True if the block at `y + offset` of the mob is water.
fn in_water(ai: &Ai, offset: f64) -> bool {
	let p = ai.position();
	block_at(ai, block_pos(Vec3::new(p.x, p.y + offset, p.z))).is_some_and(is_water)
}

/// The vanilla brightness at the eyes of the mob (0 if the chunk is not lit).
fn mob_brightness(ai: &Ai) -> f32 {
	let eye = ai.eye_position();
	light_level(ai.ctx, ai.instance(), block_pos(eye)).map_or(0.0, brightness)
}

/// True if the sky is over the block (the sky light is 15).
fn sees_sky(ai: &Ai, pos: BlockPos) -> bool {
	ai.ctx.instances.get(ai.instance()).and_then(|w| w.sky_light(pos)) == Some(15)
}

fn has_headgear(ai: &Ai) -> bool {
	ai.ctx.entities.get(ai.entity).is_some_and(|e| e.equipment().get(EquipmentSlot::Head).is_some())
}

fn under_cover(ai: &Ai) -> bool {
	ai.ctx
		.instances
		.get(ai.instance())
		.is_some_and(|world| world.dimension_type.has_skylight && world.sky_light(block_pos(ai.eye_position())).is_some_and(|light| light < 15))
}

/// The vanilla damage of a mob to a player at a difficulty.
pub fn scale_damage(damage: f32, difficulty: Difficulty) -> f32 {
	match difficulty {
		Difficulty::Peaceful => 0.0,
		Difficulty::Easy => (damage / 2.0 + 1.0).min(damage),
		Difficulty::Normal => damage,
		Difficulty::Hard => damage * 1.5,
	}
}

/// A random point where the mob can stand, at most `horizontal` blocks away on X and Z and
/// `vertical` on Y, for which `test` is true.
fn random_point(ai: &mut Ai, horizontal: i32, vertical: i32, test: impl Fn(&Ai, Vec3) -> bool) -> Option<Vec3> {
	let p = ai.position();
	let (px, py, pz) = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
	for _ in 0..10 {
		let (dx, dy, dz) = (ai.random().spread(horizontal), ai.random().spread(vertical), ai.random().spread(horizontal));
		if let Some(point) = standable(ai, px + dx, py + dy, pz + dz, vertical)
			&& test(ai, point)
		{
			return Some(point);
		}
	}
	None
}

// ---------------------------------------------------------------------------------------------
// MobTick
// ---------------------------------------------------------------------------------------------

/// The vanilla state of the mob in each tick: the age of a baby and the breed cooldown, the love
/// hearts, the raised arms of a monster with a target, the burn in the sun, the chicken eggs and
/// slow fall, the spider climb, and the creeper fuse. It has no flags, so it runs with all other
/// goals.
#[derive(Debug, Default)]
pub struct MobTick {
	ticks: u32,
}

impl MobTick {
	pub fn new() -> Self {
		Self::default()
	}
}

impl Goal for MobTick {
	fn flags(&self) -> GoalFlags {
		GoalFlags::NONE
	}

	fn can_start(&mut self, _ai: &mut Ai) -> bool {
		true
	}

	fn is_interruptible(&self) -> bool {
		false
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.ticks = self.ticks.wrapping_add(1);
		let Some(s) = state(ai) else { return };
		let kind = s.kind;
		if kind.is_animal() {
			tick_animal(ai, &s);
		}
		if kind.category() == super::MobCategory::Monster {
			let aggressive = ai.target().is_some();
			set_meta(
				ai,
				index::MOB_FLAGS,
				MetadataValue::Byte(if aggressive {
					AGGRESSIVE
				} else {
					0
				}),
			);
		}
		if kind.burns_in_sun() {
			let keep_cover = is_day(ai.ctx, ai.instance()) && !has_headgear(ai) && under_cover(ai);
			ai.mob.navigator.set_shade_eye_height(ai.ctx, keep_cover.then(|| eye_height(kind.entity_type())));
			tick_sun(ai);
		}
		if kind.is_zombie() {
			// Paths go through doors only when the zombie can break them.
			let can_break = s.can_break_doors && difficulty(ai.ctx) == Difficulty::Hard && MobRules::get(ai.ctx).mob_griefing;
			ai.mob.navigator.options.open_doors = can_break;
		}
		match kind {
			MobKind::Chicken => tick_chicken(ai, &s),
			MobKind::Spider => tick_spider(ai),
			MobKind::Creeper => tick_creeper(ai, &s),
			_ => {}
		}
	}
}

fn tick_animal(ai: &mut Ai, s: &MobState) {
	let ty = ai.ctx.entities.get(ai.entity).map(|e| e.entity_type());
	let mut grew_up = false;
	let mut hearts = false;
	if let Some(st) = state_mut(ai) {
		if st.age < 0 {
			st.age += 1;
			grew_up = st.age == 0;
		} else if st.age > 0 {
			st.age -= 1;
		}
		if st.love > 0 {
			st.love -= 1;
			hearts = st.love % 10 == 0;
			if st.love == 0 {
				st.love_cause = None;
			}
		}
	}
	let _ = s;
	if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
		if grew_up {
			e.metadata_mut().set(index::BABY, MetadataValue::Boolean(false));
			if let (Some(ty), Some(p)) = (ty, e.physics_mut()) {
				let (width, height) = ty.size();
				p.width = width;
				p.height = height;
			}
		}
		if hearts {
			e.send_status(EntityStatusEnum::AllayAnimal18);
		}
	}
}

/// The vanilla burn of undead mobs in the sun: in the day, with a brightness of more than 0.5,
/// with the sky over the eyes, not in water and with no helmet.
fn tick_sun(ai: &mut Ai) {
	let fire_ticks = env_state(ai.ctx, ai.entity).fire_ticks;
	if fire_ticks <= 0
		&& let Some(state) = state_mut(ai)
	{
		state.sun_fire = false;
	}
	if !is_day(ai.ctx, ai.instance()) {
		return;
	}
	let b = mob_brightness(ai);
	if b <= 0.5 || ai.random().float() as f32 * 30.0 >= (b - 0.4) * 2.0 {
		return;
	}
	let eye = ai.eye_position();
	if !sees_sky(ai, block_pos(eye)) || in_water(ai, 0.0) {
		return;
	}
	if has_headgear(ai) || fire_ticks >= 8 * 20 {
		return;
	}
	set_fire_ticks(ai.ctx, ai.entity, 8 * 20);
	if let Some(state) = state_mut(ai) {
		state.sun_fire = true;
	}
}

fn tick_chicken(ai: &mut Ai, s: &MobState) {
	// Slow fall.
	if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
		let v = e.velocity();
		if !e.on_ground() && v.y < 0.0 {
			e.set_velocity(Vec3::new(v.x, v.y * 0.6, v.z));
		}
	}
	if s.is_baby() {
		return;
	}
	let lay = match state_mut(ai) {
		Some(st) => {
			st.egg_time -= 1;
			st.egg_time <= 0
		}
		None => false,
	};
	if lay {
		let next = 6000 + ai.random().below(6000) as i32;
		if let Some(st) = state_mut(ai) {
			st.egg_time = next;
		}
		let (instance, p) = (ai.instance(), ai.position());
		if let Some(egg) = scaffolding_core::ItemStack::of("egg") {
			crate::death::spawn_item(ai.ctx, instance, p, egg, Vec3::new(0.0, 0.1, 0.0));
		}
	}
}

/// A spider climbs a wall that it walks into (`Physics::climbs_walls`): the clients see the
/// climb.
fn tick_spider(ai: &mut Ai) {
	let Some(e) = ai.ctx.entities.get_mut(ai.entity) else { return };
	let climbing = e.physics().is_some_and(|p| p.collided_horizontally());
	e.metadata_mut().set(index::SPIDER_FLAGS, MetadataValue::Byte(climbing as u8));
}

fn tick_creeper(ai: &mut Ai, s: &MobState) {
	let dir = if s.ignited {
		1
	} else {
		s.swell_dir
	};
	let swell = (s.swell + dir).max(0);
	if let Some(st) = state_mut(ai) {
		st.swell_dir = dir;
		st.swell = swell.min(CREEPER_FUSE);
	}
	set_meta(ai, index::CREEPER_STATE, MetadataValue::VarInt(VarInt(dir)));
	if swell >= CREEPER_FUSE {
		explode_creeper(ai.ctx, ai.entity);
	}
}

/// The creeper explodes (power 3, or 6 when charged) and goes away.
pub fn explode_creeper(ctx: &mut scaffolding_core::GameContext, entity: EntityId) {
	let Some(e) = ctx.entities.get(entity) else { return };
	let (instance, position, dead) = (e.instance(), e.position(), e.is_dead());
	if dead {
		return;
	}
	let charged = e.get::<MobState>().is_some_and(|s| s.charged);
	let griefing = MobRules::get(ctx).mob_griefing;
	let power = if charged {
		6.0
	} else {
		3.0
	};
	crate::explosion::explode(ctx, instance, position, power, Some(entity), griefing);
	ctx.remove_entity(entity);
}

// ---------------------------------------------------------------------------------------------
// Movement goals
// ---------------------------------------------------------------------------------------------

/// Runs to random points after damage from an attacker in the last 100 ticks, or while it burns
/// (vanilla `PanicGoal`).
#[derive(Debug, Clone)]
pub struct Panic {
	pub speed: f64,
	point: Option<Vec3>,
}

impl Panic {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
			point: None,
		}
	}

	fn should_panic(ai: &Ai) -> bool {
		let hurt = ai.ctx.health(ai.entity).and_then(|h| h.last_attacker()).is_some_and(|(_, tick)| ai.ctx.tick.saturating_sub(tick) < 100);
		hurt || env_state(ai.ctx, ai.entity).fire_ticks > 0
	}
}

impl Goal for Panic {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if !Self::should_panic(ai) {
			return false;
		}
		self.point = random_point(ai, 5, 4, |_, _| true);
		self.point.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		!ai.mob.navigator.is_done()
	}

	fn start(&mut self, ai: &mut Ai) {
		if let Some(point) = self.point {
			ai.walk_to_new(point, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

/// Follows a player in 10 blocks that holds one of the items in a hand (vanilla `TemptGoal`). It
/// stops 2.5 blocks from the player, and waits 100 ticks after the end before it starts again.
#[derive(Debug, Clone)]
pub struct Tempt {
	pub speed: f64,
	pub items: &'static [&'static str],
	player: Option<PlayerId>,
	calm_down: u32,
}

impl Tempt {
	pub fn new(speed: f64, items: &'static [&'static str]) -> Self {
		Self {
			speed,
			items,
			player: None,
			calm_down: 0,
		}
	}

	fn tempts(&self, ai: &Ai, player: PlayerId) -> bool {
		ai.ctx.players.get(player).is_some_and(|p| {
			p.game_mode != GameMode::Spectator
				&& !p.is_dead()
				&& [scaffolding_core::Hand::Main, scaffolding_core::Hand::Off]
					.into_iter()
					.any(|h| p.item_in_hand(h).is_some_and(|i| self.items.contains(&i.name())))
		})
	}
}

impl Goal for Tempt {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if self.calm_down > 0 {
			self.calm_down -= 1;
			return false;
		}
		let position = ai.position();
		let instance = ai.instance();
		self.player = ai
			.mob
			.sensor
			.players()
			.filter(|id| self.tempts(ai, *id))
			.filter_map(|id| {
				let p = ai.ctx.players.get(id)?;
				let d = (p.position.x - position.x).powi(2) + (p.position.y - position.y).powi(2) + (p.position.z - position.z).powi(2);
				(p.instance() == instance && d <= 100.0).then_some((id, d))
			})
			.min_by(|a, b| a.1.total_cmp(&b.1))
			.map(|(id, _)| id);
		self.player.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(player) = self.player else { return false };
		self.tempts(ai, player) && ai.distance_sq(player.into()).is_some_and(|d| d <= 100.0)
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(player) = self.player else { return };
		ai.look_at_entity(player.into(), 30.0, 40.0);
		let Some((_, p)) = ai.ctx.position_of(player) else { return };
		if ai.distance_sq(player.into()).is_some_and(|d| d < 6.25) {
			ai.stop_walking();
		} else {
			ai.walk_to(p, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.player = None;
		self.calm_down = 100;
		ai.stop_walking();
	}

	fn sensor_range(&self) -> f64 {
		10.0
	}
}

/// The nearest other entity of the same type in `range` for which `test` is true.
fn nearest_same_type(ai: &Ai, range: f64, test: impl Fn(&MobState) -> bool) -> Option<EntityId> {
	let e = ai.ctx.entities.get(ai.entity)?;
	let (ty, position) = (e.entity_type(), e.position());
	ai.mob
		.sensor
		.entities()
		.filter(|id| *id != ai.entity)
		.filter_map(|id| {
			let other = ai.ctx.entities.get(id)?;
			let s = other.get::<MobState>()?;
			let p = other.position();
			let d = (p.x - position.x).powi(2) + (p.y - position.y).powi(2) + (p.z - position.z).powi(2);
			(other.entity_type() == ty && !other.is_dead() && other.instance() == e.instance() && d <= range * range && test(s)).then_some((id, d))
		})
		.min_by(|a, b| a.1.total_cmp(&b.1))
		.map(|(id, _)| id)
}

/// An animal in love walks to the nearest adult of its type in love in 8 blocks. After 60 ticks
/// near it, a baby comes, and the two parents wait `BREED_COOLDOWN` ticks (vanilla
/// `BreedGoal`).
#[derive(Debug, Clone)]
pub struct Breed {
	pub speed: f64,
	partner: Option<EntityId>,
	love_time: u32,
}

impl Breed {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
			partner: None,
			love_time: 0,
		}
	}

	fn in_love(s: &MobState) -> bool {
		s.love > 0 && !s.is_baby()
	}

	fn breed(ai: &mut Ai, partner: EntityId) {
		let Some(s) = state(ai) else { return };
		for id in [ai.entity, partner] {
			if let Some(st) = ai.ctx.entities.get_mut(id).and_then(|e| e.get_mut::<MobState>()) {
				st.age = BREED_COOLDOWN;
				st.love = 0;
				st.love_cause = None;
			}
		}
		let (instance, p) = (ai.instance(), ai.position());
		let baby = create_baby(s.kind, p);
		if let Some(id) = ai.ctx.spawn_entity(instance, baby)
			&& let Some(e) = ai.ctx.entities.get_mut(id)
		{
			e.send_status(EntityStatusEnum::AllayAnimal18);
		}
	}
}

impl Goal for Breed {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if !state(ai).is_some_and(|s| Self::in_love(&s)) {
			return false;
		}
		self.partner = nearest_same_type(ai, 8.0, Self::in_love);
		self.partner.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(partner) = self.partner else { return false };
		self.love_time < 60 && state(ai).is_some_and(|s| Self::in_love(&s)) && mob_state(ai.ctx, partner).is_some_and(Self::in_love)
	}

	fn start(&mut self, _ai: &mut Ai) {
		self.love_time = 0;
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(partner) = self.partner else { return };
		let Some((_, p)) = ai.ctx.position_of(partner) else { return };
		ai.look_at_entity(partner.into(), 10.0, 40.0);
		ai.walk_to(p, self.speed);
		self.love_time += 1;
		if self.love_time >= 60 && ai.distance_sq(partner.into()).is_some_and(|d| d < 9.0) {
			Self::breed(ai, partner);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.partner = None;
		self.love_time = 0;
		ai.stop_walking();
	}

	fn sensor_range(&self) -> f64 {
		8.0
	}
}

/// A baby follows the nearest adult of its type in 8 blocks when it is more than 3 blocks away
/// (vanilla `FollowParentGoal`).
#[derive(Debug, Clone)]
pub struct FollowParent {
	pub speed: f64,
	parent: Option<EntityId>,
	recalc: u32,
}

impl FollowParent {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
			parent: None,
			recalc: 0,
		}
	}
}

impl Goal for FollowParent {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if !state(ai).is_some_and(|s| s.is_baby()) {
			return false;
		}
		self.parent = nearest_same_type(ai, 8.0, |s| !s.is_baby());
		self.parent.is_some_and(|p| ai.distance_sq(p.into()).is_some_and(|d| d >= 9.0))
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(parent) = self.parent else { return false };
		state(ai).is_some_and(|s| s.is_baby()) && ai.ctx.entities.get(parent).is_some_and(|e| !e.is_dead()) && ai.distance_sq(parent.into()).is_some_and(|d| (9.0..=256.0).contains(&d))
	}

	fn start(&mut self, _ai: &mut Ai) {
		self.recalc = 0;
	}

	fn tick(&mut self, ai: &mut Ai) {
		if self.recalc > 0 {
			self.recalc -= 1;
			return;
		}
		self.recalc = 10;
		if let Some((_, p)) = self.parent.and_then(|id| ai.ctx.position_of(id)) {
			ai.walk_to(p, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.parent = None;
		ai.stop_walking();
	}

	fn sensor_range(&self) -> f64 {
		8.0
	}
}

/// A sheep eats the short grass at its feet, or the grass block under it (it becomes dirt), in 40
/// ticks. Then its wool grows again and a baby grows up faster (vanilla `EatBlockGoal`). With
/// `MobRules::mob_griefing` off, the blocks do not change, but the wool grows.
#[derive(Debug, Clone, Default)]
pub struct EatGrass {
	timer: u32,
}

impl EatGrass {
	pub fn new() -> Self {
		Self::default()
	}

	fn grass(ai: &Ai) -> Option<(BlockPos, bool)> {
		let feet = block_pos(ai.position());
		if block_at(ai, feet).and_then(block_name) == Some("minecraft:short_grass") {
			return Some((feet, true));
		}
		let below = BlockPos::new(feet.x, feet.y - 1, feet.z);
		(block_at(ai, below).and_then(block_name) == Some("minecraft:grass_block")).then_some((below, false))
	}
}

impl Goal for EatGrass {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK | GoalFlags::JUMP
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		let chance = if state(ai).is_some_and(|s| s.is_baby()) {
			50
		} else {
			1000
		};
		ai.random().below(chance) == 0 && Self::grass(ai).is_some()
	}

	fn can_continue(&mut self, _ai: &mut Ai) -> bool {
		self.timer > 0
	}

	fn start(&mut self, ai: &mut Ai) {
		self.timer = 40;
		ai.stop_walking();
		if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
			e.send_status(EntityStatusEnum::MinecartTntSheep10);
		}
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.timer = self.timer.saturating_sub(1);
		if self.timer != 4 {
			return;
		}
		let Some((pos, short)) = Self::grass(ai) else { return };
		if MobRules::get(ai.ctx).mob_griefing {
			let instance = ai.instance();
			if let Some(world) = ai.ctx.instances.get_mut(instance) {
				world.set_block(
					pos,
					if short {
						AIR
					} else {
						DIRT
					},
				);
			}
		}
		let Some(st) = state_mut(ai) else { return };
		st.sheared = false;
		if st.is_baby() {
			st.age = (st.age + 1200).min(0);
		}
		let color = st.color;
		set_meta(ai, index::SHEEP_WOOL, MetadataValue::Byte(color));
	}

	fn stop(&mut self, _ai: &mut Ai) {
		self.timer = 0;
	}
}

// ---------------------------------------------------------------------------------------------
// Monster goals
// ---------------------------------------------------------------------------------------------

/// A creeper with a target in 3 blocks stands and lights its fuse (vanilla `SwellGoal`). The fuse
/// goes back when the target is more than 7 blocks away or the creeper does not see it. `MobTick`
/// counts the fuse and makes the explosion.
#[derive(Debug, Clone, Default)]
pub struct Swell;

impl Swell {
	pub fn new() -> Self {
		Self
	}
}

impl Goal for Swell {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		state(ai).is_some_and(|s| s.swell_dir > 0) || ai.target().and_then(|t| ai.distance_sq(t)).is_some_and(|d| d < 9.0)
	}

	fn start(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}

	fn tick(&mut self, ai: &mut Ai) {
		let dir = match ai.target() {
			Some(t) if ai.distance_sq(t).is_some_and(|d| d <= 49.0) && ai.can_see(t) => 1,
			_ => -1,
		};
		if let Some(st) = state_mut(ai) {
			st.swell_dir = dir;
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		if let Some(st) = state_mut(ai) {
			st.swell_dir = -1;
		}
	}
}

/// Walks to the target while it is attackable (the creeper part of vanilla `MeleeAttackGoal`: a
/// creeper does no melee damage).
#[derive(Debug, Clone)]
pub struct ChaseTarget {
	pub speed: f64,
}

impl ChaseTarget {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
		}
	}
}

impl Goal for ChaseTarget {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::LOOK
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		ai.target().is_some_and(|t| is_attackable(ai.ctx, t))
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(t) = ai.target().filter(|t| is_attackable(ai.ctx, *t)) else { return false };
		!ai.mob.navigator.is_done() || ai.can_see(t)
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(t) = ai.target() else { return };
		ai.look_at_entity(t, 30.0, 30.0);
		if ai.can_see(t)
			&& let Some((_, p)) = ai.ctx.position_of(t)
		{
			ai.walk_to(p, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

/// Jumps at the target when it is 2 to 4 blocks away (vanilla `LeapAtTargetGoal`).
#[derive(Debug, Clone)]
pub struct LeapAtTarget {
	pub y: f64,
}

impl LeapAtTarget {
	pub fn new(y: f64) -> Self {
		Self {
			y,
		}
	}
}

impl Goal for LeapAtTarget {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE | GoalFlags::JUMP
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		let on_ground = ai.ctx.entities.get(ai.entity).is_some_and(|e| e.on_ground());
		let Some(d) = ai.target().and_then(|t| ai.distance_sq(t)) else { return false };
		on_ground && (4.0..=16.0).contains(&d) && ai.random().below(5) == 0
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		!ai.ctx.entities.get(ai.entity).is_some_and(|e| e.on_ground())
	}

	fn start(&mut self, ai: &mut Ai) {
		let Some((_, t)) = ai.target().and_then(|t| ai.ctx.position_of(t)) else { return };
		let y = self.y;
		let Some(e) = ai.ctx.entities.get_mut(ai.entity) else { return };
		let (p, v) = (e.position(), e.velocity());
		let (dx, dz) = (t.x - p.x, t.z - p.z);
		let length = (dx * dx + dz * dz).sqrt();
		if length > 1.0e-4 {
			e.set_velocity(Vec3::new(dx / length * 0.4 + v.x * 0.2, y, dz / length * 0.4 + v.z * 0.2));
		}
	}
}

/// `MeleeAttack` with the vanilla damage of the difficulty against players (easy: half + 1,
/// hard: 1.5 times; peaceful: none).
#[derive(Debug, Clone)]
pub struct MobMelee {
	pub inner: MeleeAttack,
	pub damage: f32,
}

impl MobMelee {
	pub fn new(speed: f64, damage: f32) -> Self {
		Self {
			inner: MeleeAttack::new(speed, damage),
			damage,
		}
	}
}

impl Goal for MobMelee {
	fn flags(&self) -> GoalFlags {
		self.inner.flags()
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		self.inner.can_start(ai)
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.inner.can_continue(ai)
	}

	fn start(&mut self, ai: &mut Ai) {
		self.inner.start(ai);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.inner.damage = match ai.target() {
			Some(EntityRef::Player(_)) => scale_damage(self.damage, difficulty(ai.ctx)),
			_ => self.damage,
		};
		self.inner.tick(ai);
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.inner.stop(ai);
	}
}

/// The zombie attack: 3 damage (the vanilla attack damage of a zombie).
pub fn zombie_attack() -> MobMelee {
	MobMelee::new(1.0, 3.0)
}

/// The spider attack (vanilla `SpiderAttackGoal`): 2 damage. In the light (a brightness of 0.5
/// or more), the spider forgets its target with a chance of 1 in 100 in each tick.
#[derive(Debug, Clone)]
pub struct SpiderAttack(pub MobMelee);

impl SpiderAttack {
	pub fn new() -> Self {
		Self(MobMelee::new(1.0, 2.0))
	}
}

impl Default for SpiderAttack {
	fn default() -> Self {
		Self::new()
	}
}

impl Goal for SpiderAttack {
	fn flags(&self) -> GoalFlags {
		self.0.flags()
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		self.0.can_start(ai)
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		if mob_brightness(ai) >= 0.5 && ai.random().below(100) == 0 {
			ai.set_target(None);
			return false;
		}
		self.0.can_continue(ai)
	}

	fn start(&mut self, ai: &mut Ai) {
		self.0.start(ai);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.0.tick(ai);
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.0.stop(ai);
	}
}

/// Runs the goal only when the mob is in the dark (a brightness less than 0.5): the spider
/// target goals.
#[derive(Debug, Clone)]
pub struct WhenDark<G>(pub G);

impl<G: Goal> Goal for WhenDark<G> {
	fn flags(&self) -> GoalFlags {
		self.0.flags()
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		mob_brightness(ai) < 0.5 && self.0.can_start(ai)
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.0.can_continue(ai)
	}

	fn start(&mut self, ai: &mut Ai) {
		self.0.start(ai);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.0.tick(ai);
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.0.stop(ai);
	}

	fn sensor_range(&self) -> f64 {
		self.0.sensor_range()
	}
}

/// A mob burning from sunlight walks to a point in the shade within 10 blocks.
#[derive(Debug, Clone)]
pub struct FleeSun {
	pub speed: f64,
	point: Option<Vec3>,
}

impl FleeSun {
	pub fn new(speed: f64) -> Self {
		Self {
			speed,
			point: None,
		}
	}

	fn should_flee(ai: &Ai) -> bool {
		mob_state(ai.ctx, ai.entity).is_some_and(|s| s.sun_fire)
			&& env_state(ai.ctx, ai.entity).fire_ticks > 0
			&& is_day(ai.ctx, ai.instance())
			&& !has_headgear(ai)
			&& sees_sky(ai, block_pos(ai.eye_position()))
	}
}

impl Goal for FleeSun {
	fn flags(&self) -> GoalFlags {
		GoalFlags::MOVE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if !Self::should_flee(ai) {
			return false;
		}
		let height = ai.eye_position().y - ai.position().y;
		self.point = random_point(ai, 10, 3, |ai, p| {
			let eye = block_pos(Vec3::new(p.x, p.y + height, p.z));
			ai.ctx.instances.get(ai.instance()).and_then(|w| w.sky_light(eye)).is_some_and(|light| light < 15)
		});
		self.point.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		Self::should_flee(ai) && !ai.mob.navigator.is_done()
	}

	fn start(&mut self, ai: &mut Ai) {
		if let Some(point) = self.point {
			ai.walk_to_new(point, self.speed);
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		ai.stop_walking();
	}
}

/// The skeleton bow attack (`RangedAttack` with `shoot_bow`): an arrow each 40 ticks (20 in hard
/// difficulty, the vanilla intervals), in 15 blocks.
pub struct BowAttack(pub RangedAttack);

impl std::fmt::Debug for BowAttack {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_tuple("BowAttack").field(&self.0).finish()
	}
}

pub fn bow_attack() -> BowAttack {
	BowAttack(RangedAttack::new(1.0, 40, 15.0, shoot_bow))
}

impl Goal for BowAttack {
	fn flags(&self) -> GoalFlags {
		self.0.flags()
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		self.0.can_start(ai)
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		self.0.can_continue(ai)
	}

	fn start(&mut self, ai: &mut Ai) {
		let interval = if difficulty(ai.ctx) == Difficulty::Hard {
			20
		} else {
			40
		};
		self.0.min_interval = interval;
		self.0.max_interval = interval;
		self.0.start(ai);
	}

	fn tick(&mut self, ai: &mut Ai) {
		self.0.tick(ai);
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.0.stop(ai);
	}
}

/// Shoot an arrow at the target like a vanilla skeleton: from the eyes, at a third of the height
/// of the target, a bit higher for a target that is far, at a speed of 1.6 with the inaccuracy of
/// the difficulty.
pub fn shoot_bow(ai: &mut Ai, target: EntityRef, _power: f32) {
	let (Some(eye), Some(b)) = (eye_position(ai.ctx, ai.entity.into()), scaffolding_core::entity::ai::bounding_box(ai.ctx, target)) else {
		return;
	};
	let from = Vec3::new(eye.x, eye.y - 0.1, eye.z);
	let to = Vec3::new((b.min.x + b.max.x) / 2.0, b.min.y + (b.max.y - b.min.y) / 3.0, (b.min.z + b.max.z) / 2.0);
	let (dx, dz) = (to.x - from.x, to.z - from.z);
	let horizontal = (dx * dx + dz * dz).sqrt();
	let dy = to.y - from.y + horizontal * 0.2;
	let length = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0e-6);
	let diff = difficulty(ai.ctx);
	let level = match diff {
		Difficulty::Peaceful => 0.0,
		Difficulty::Easy => 1.0,
		Difficulty::Normal => 2.0,
		Difficulty::Hard => 3.0,
	};
	let inaccuracy = (14.0 - level * 4.0) * 0.0075;
	let mut d = [dx / length, dy / length, dz / length];
	for v in &mut d {
		// A rough normal distribution: the sum of three uniform values.
		let g = (ai.random().float() + ai.random().float() + ai.random().float() - 1.5) * 2.0;
		*v += g * inaccuracy;
	}
	let speed = 1.6;
	let velocity = Vec3::new(d[0] * speed, d[1] * speed, d[2] * speed);
	let damage = 2.0 + level as f32 * 0.11;
	crate::pvp::projectile::shoot_arrow(ai.ctx, ai.entity, from, velocity, damage);
}

// ---------------------------------------------------------------------------------------------
// Doors
// ---------------------------------------------------------------------------------------------

/// The vanilla time to break a door: 240 ticks.
pub const DOOR_BREAK_TICKS: u32 = 240;

/// A zombie breaks a wooden door on its path (vanilla `BreakDoorGoal`), in hard difficulty with
/// `mob_griefing`: the next two nodes of the path have a closed wooden door less than 1.5 blocks
/// away. It hits the door (a sound and a swing now and then) and the crack grows for 240 ticks;
/// then the door breaks. It stops if the door opens or the zombie goes away. It has no flags.
#[derive(Debug, Clone, Default)]
pub struct BreakDoor {
	door: Option<BlockPos>,
	ticks: u32,
	stage: i8,
}

impl BreakDoor {
	pub fn new() -> Self {
		Self::default()
	}

	/// The closed wooden door (the lower half) on the next nodes of the path, if it is near.
	fn find_door(ai: &Ai) -> Option<BlockPos> {
		let path = ai.mob.navigator.path()?;
		let next = ai.mob.navigator.next_index();
		let position = ai.position();
		path.nodes()
			.iter()
			.skip(next.saturating_sub(1))
			.take(3)
			.filter(|n| n.kind == NodeKind::Door)
			.map(|n| n.pos)
			.find(|pos| {
				let (dx, dy, dz) = (pos.x as f64 + 0.5 - position.x, pos.y as f64 - position.y, pos.z as f64 + 0.5 - position.z);
				dx * dx + dy * dy + dz * dz <= 2.25 && is_closed_wooden_door(ai, *pos)
			})
	}

	fn set_stage(&mut self, ai: &mut Ai, stage: i8) {
		if self.stage == stage {
			return;
		}
		self.stage = stage;
		let (Some(door), Some(id)) = (self.door, ai.ctx.entities.get(ai.entity).map(|e| e.network_id())) else {
			return;
		};
		let packet = Packet::SetBlockDestroyStage(SetBlockDestroyStagePacket::new(VarInt(id), position(door), stage));
		send_near(ai, door, packet);
	}
}

fn position(pos: BlockPos) -> Position {
	Position::new(pos.x as i64, pos.y as i64, pos.z as i64)
}

fn send_near(ai: &Ai, at: BlockPos, packet: Packet) {
	for p in ai.ctx.players.in_instance(ai.instance()) {
		if (p.position.x - at.x as f64).powi(2) + (p.position.z - at.z as f64).powi(2) <= 64.0 * 64.0 {
			p.connection.send(packet.clone());
		}
	}
}

fn is_closed_wooden_door(ai: &Ai, pos: BlockPos) -> bool {
	block_at(ai, pos)
		.is_some_and(|state| block_name(state).is_some_and(|n| n.ends_with("_door") && n != "minecraft:iron_door") && scaffolding_core::instance::block::property(state, "open") == Some("false"))
}

impl Goal for BreakDoor {
	fn flags(&self) -> GoalFlags {
		GoalFlags::NONE
	}

	fn can_start(&mut self, ai: &mut Ai) -> bool {
		if difficulty(ai.ctx) != Difficulty::Hard || !MobRules::get(ai.ctx).mob_griefing || !state(ai).is_some_and(|s| s.can_break_doors) {
			return false;
		}
		self.door = Self::find_door(ai);
		self.door.is_some()
	}

	fn can_continue(&mut self, ai: &mut Ai) -> bool {
		let Some(door) = self.door else { return false };
		let p = ai.position();
		let (dx, dz) = (door.x as f64 + 0.5 - p.x, door.z as f64 + 0.5 - p.z);
		self.ticks <= DOOR_BREAK_TICKS && dx * dx + dz * dz < 4.0 && is_closed_wooden_door(ai, door) && difficulty(ai.ctx) == Difficulty::Hard
	}

	fn start(&mut self, _ai: &mut Ai) {
		self.ticks = 0;
		self.stage = -1;
	}

	fn tick(&mut self, ai: &mut Ai) {
		let Some(door) = self.door else { return };
		ai.look_at(Vec3::new(door.x as f64 + 0.5, door.y as f64 + 1.0, door.z as f64 + 0.5));
		if ai.random().below(20) == 0 {
			send_near(ai, door, Packet::WorldEvent(WorldEventPacket::new(WorldEventType::ZombieAttacksWoodenDoor, position(door), 0, false)));
			if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
				e.swing(scaffolding_core::Hand::Main);
			}
		}
		self.ticks += 1;
		let stage = (self.ticks as f32 / DOOR_BREAK_TICKS as f32 * 10.0) as i8;
		self.set_stage(ai, stage.min(9));
		if self.ticks >= DOOR_BREAK_TICKS {
			let instance = ai.instance();
			let state = block_at(ai, door);
			if let Some(world) = ai.ctx.instances.get_mut(instance) {
				world.set_block(door, AIR);
				world.set_block(BlockPos::new(door.x, door.y + 1, door.z), AIR);
			}
			send_near(ai, door, Packet::WorldEvent(WorldEventPacket::new(WorldEventType::ZombieBreaksWoodenDoor, position(door), 0, false)));
			if let Some(state) = state {
				send_near(ai, door, Packet::WorldEvent(WorldEventPacket::new(WorldEventType::BlockBreak, position(door), state, false)));
			}
		}
	}

	fn stop(&mut self, ai: &mut Ai) {
		self.set_stage(ai, -1);
		self.door = None;
		self.ticks = 0;
	}
}
