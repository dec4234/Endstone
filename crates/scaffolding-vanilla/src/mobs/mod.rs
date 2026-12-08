//! Vanilla mobs (milestone 15.4): the vanilla goal sets of the common mobs, their drops, and
//! natural spawning.
//!
//! - `create(kind, position)` makes a mob entity with the vanilla goals, physics, health and
//!   metadata of the kind. `spawn` also adds it to an instance. The mobs work without the
//!   plugin, but some parts need other plugins: the burn in the sun needs the fire of
//!   `SurvivalPlugin`, and the skeleton arrows move only while `MobsPlugin` or `PvpPlugin` is
//!   enabled.
//! - `MobsPlugin` adds the drops on death, natural spawning (`spawning`) and the despawn of
//!   monsters far from players. Its rules are in `ctx.resources` as `MobRules`.
//!
//! | Mob | Goals |
//! |---|---|
//! | Zombie | flee the sun, melee attack (raised arms), stroll, look; targets: last attacker (alerts others), players, villagers, iron golems; burns in the sun; 5 % are babies |
//! | Skeleton | flee the sun, avoid wolves, bow attack, stroll, look; targets: last attacker, players, iron golems; burns in the sun |
//! | Creeper | float, swell and explode, avoid cats and ocelots, chase, stroll, look; targets: players, last attacker; flint and steel ignites it |
//! | Spider | float, leap at the target, melee attack (it forgets the target in the light), stroll, look; targets: last attacker, players (only in the dark); climbs walls |
//! | Cow, pig, sheep, chicken | float, panic, breed, tempt, follow the parent, stroll, look; the sheep eats grass and can be sheared; the cow gives milk; the chicken lays eggs and falls slowly |
//! | Husk | the zombie goals; does not burn in the sun; its hit gives hunger; spawns in deserts |
//! | Stray | the skeleton goals; its arrows give slowness; spawns in snowy biomes |
//! | Zombie villager | the zombie goals; a zombie that kills a villager makes one (normal: 50 %, hard: always) |
//! | Villager | float, flee zombies, open and close doors, stroll, look; lightning makes it a witch |
//!
//! Zombies (and husks and zombie villagers) break wooden doors in hard difficulty (`BreakDoor`).
//! Natural monsters get random armor and zombies a random iron sword or shovel, more often in hard
//! difficulty (`equip_randomly`); a mob killed by a player drops each piece with a chance of
//! 8.5 %. A creeper that lightning hits (`lightning::strike`, or `charge_creeper`) is charged:
//! its explosion has a power of 6, and the first zombie, skeleton or creeper that it kills drops
//! its head. A mob that a player killed (or hit in the last 100 ticks) drops experience orbs
//! (`experience::mob_experience`).
//!
//! The spawn light, the burn in the sun and the spider rules use the vanilla "sky darken" value
//! (0 at noon, 11 at midnight) of the instance: `Instance::sky_darken`, from the instance time and
//! the weather. The core clock does not move: use `scaffolding-daylight` (or `/time`) to change
//! it. `MobRules::sky_darkness` replaces the value of all instances with a fixed value.

pub mod goals;
pub mod spawning;
#[cfg(test)]
mod tests;

use crate::effects::{Effect, EffectType, add_effect};
use crate::survival::{Difficulty, SurvivalRules};
use goals::{BreakDoor, Breed, ChaseTarget, EatGrass, FleeSun, Float, FollowParent, LeapAtTarget, MobTick, Panic, SpiderAttack, Swell, Tempt, WhenDark, bow_attack, zombie_attack};
use scaffolding_core::entity::EquipmentSlot;
use scaffolding_core::entity::ai::{AiBehavior, CloseDoors, Flee, HurtByTarget, LookAtPlayer, NearestAttackableTarget, Random, RandomLookAround, RandomStroll, TargetFilter};
use scaffolding_core::entity::damage::DamageType;
use scaffolding_core::entity::meta::MetadataValue;
use scaffolding_core::event::{Cancellable, EntityDamage, EntityDeath, ServerTick};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use scaffolding_core::sandstone::protocol::packets::{Packet, WorldEventPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::{Position, WorldEventType};
use scaffolding_core::sandstone::protocol_types::datatypes::nbt::NbtCompound;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, Entity, EntityId, EntityRef, EntityType, GameContext, Hand, InstanceId, ItemStack, PlayerId, Plugin, Priority, Vec3};

/// The metadata indexes of the mob classes (Java Edition 26.3).
pub mod index {
	/// Byte (`Mob`): 0x01 no AI, 0x02 left-handed, 0x04 aggressive (raised arms, a drawn bow).
	pub const MOB_FLAGS: u8 = 15;
	/// Boolean (`AgeableMob` and `Zombie`): a baby.
	pub const BABY: u8 = 16;
	/// VarInt (`Creeper`): -1 idle, 1 the fuse burns.
	pub const CREEPER_STATE: u8 = 16;
	/// Boolean (`Creeper`): charged by lightning.
	pub const CREEPER_CHARGED: u8 = 17;
	/// Boolean (`Creeper`): ignited with flint and steel.
	pub const CREEPER_IGNITED: u8 = 18;
	/// Byte (`Spider`): 0x01 climbing.
	pub const SPIDER_FLAGS: u8 = 16;
	/// Byte (`Sheep`): 0x0F the color, 0x10 sheared.
	pub const SHEEP_WOOL: u8 = 18;
}

/// The mob flag "aggressive".
pub const AGGRESSIVE: u8 = 0x04;

/// The vanilla time of a baby: 24000 ticks (20 minutes).
pub const BABY_AGE: i32 = -24000;
/// The time after breeding before an animal can breed again: 6000 ticks.
pub const BREED_COOLDOWN: i32 = 6000;
/// The time of the love mode after the food: 600 ticks.
pub const LOVE_TICKS: i32 = 600;
/// The creeper fuse: 30 ticks.
pub const CREEPER_FUSE: i32 = 30;

/// The mobs of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MobKind {
	Zombie,
	Skeleton,
	Creeper,
	Spider,
	Cow,
	Pig,
	Sheep,
	Chicken,
	Husk,
	Stray,
	ZombieVillager,
	Villager,
}

/// The vanilla spawn category of a mob (each has its own mob cap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MobCategory {
	Monster,
	Creature,
	/// No natural spawning and no mob cap (a villager).
	Misc,
}

impl MobKind {
	pub const ALL: [MobKind; 12] = [
		MobKind::Zombie,
		MobKind::Skeleton,
		MobKind::Creeper,
		MobKind::Spider,
		MobKind::Cow,
		MobKind::Pig,
		MobKind::Sheep,
		MobKind::Chicken,
		MobKind::Husk,
		MobKind::Stray,
		MobKind::ZombieVillager,
		MobKind::Villager,
	];

	/// The vanilla entity type name, for example `"zombie"`.
	pub fn name(self) -> &'static str {
		match self {
			MobKind::Zombie => "zombie",
			MobKind::Skeleton => "skeleton",
			MobKind::Creeper => "creeper",
			MobKind::Spider => "spider",
			MobKind::Cow => "cow",
			MobKind::Pig => "pig",
			MobKind::Sheep => "sheep",
			MobKind::Chicken => "chicken",
			MobKind::Husk => "husk",
			MobKind::Stray => "stray",
			MobKind::ZombieVillager => "zombie_villager",
			MobKind::Villager => "villager",
		}
	}

	pub fn from_name(name: &str) -> Option<Self> {
		let name = name.trim_start_matches("minecraft:");
		Self::ALL.into_iter().find(|k| k.name() == name)
	}

	pub fn entity_type(self) -> EntityType {
		EntityType::from_name(self.name()).expect("a vanilla entity type")
	}

	pub fn category(self) -> MobCategory {
		match self {
			MobKind::Zombie | MobKind::Skeleton | MobKind::Creeper | MobKind::Spider | MobKind::Husk | MobKind::Stray | MobKind::ZombieVillager => MobCategory::Monster,
			MobKind::Villager => MobCategory::Misc,
			_ => MobCategory::Creature,
		}
	}

	/// True for the zombies: the zombie, the husk and the zombie villager.
	pub fn is_zombie(self) -> bool {
		matches!(self, MobKind::Zombie | MobKind::Husk | MobKind::ZombieVillager)
	}

	/// True for the skeletons: the skeleton and the stray.
	pub fn is_skeleton(self) -> bool {
		matches!(self, MobKind::Skeleton | MobKind::Stray)
	}

	/// True for the mobs that can breed (and have babies).
	pub fn is_animal(self) -> bool {
		self.category() == MobCategory::Creature
	}

	/// True for the undead mobs that burn in the sun.
	pub fn burns_in_sun(self) -> bool {
		matches!(self, MobKind::Zombie | MobKind::Skeleton | MobKind::Stray | MobKind::ZombieVillager)
	}

	/// The head that the mob drops when a charged creeper kills it.
	pub fn head(self) -> Option<&'static str> {
		match self {
			MobKind::Zombie => Some("zombie_head"),
			MobKind::Skeleton => Some("skeleton_skull"),
			MobKind::Creeper => Some("creeper_head"),
			_ => None,
		}
	}

	/// The items that make the animal follow a player, and that it eats for the love mode.
	pub fn food(self) -> &'static [&'static str] {
		match self {
			MobKind::Cow | MobKind::Sheep => &["minecraft:wheat"],
			MobKind::Pig => &["minecraft:carrot", "minecraft:potato", "minecraft:beetroot"],
			MobKind::Chicken => &[
				"minecraft:wheat_seeds",
				"minecraft:melon_seeds",
				"minecraft:pumpkin_seeds",
				"minecraft:beetroot_seeds",
				"minecraft:torchflower_seeds",
				"minecraft:pitcher_pod",
			],
			_ => &[],
		}
	}
}

/// The vanilla state of a mob of this module (an attachment on the entity).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MobState {
	pub kind: MobKind,
	/// The age of an animal: less than 0 is a baby (it grows up at 0), more than 0 is the time
	/// before it can breed again. A baby zombie has -1 for all time.
	pub age: i32,
	/// The ticks of love mode that are left.
	pub love: i32,
	/// The player that fed the animal.
	#[serde(skip)]
	pub love_cause: Option<PlayerId>,
	/// The sheep wool color (0 to 15, the dye order).
	pub color: u8,
	pub sheared: bool,
	/// The ticks before the chicken lays an egg.
	pub egg_time: i32,
	/// The creeper fuse: 0 to `CREEPER_FUSE`.
	pub swell: i32,
	/// 1 while the creeper fuse burns, -1 otherwise.
	pub swell_dir: i32,
	pub ignited: bool,
	pub charged: bool,
	/// Sunlight contributed to the current fire.
	pub sun_fire: bool,
	/// A mob that never despawns (a mob from breeding or from `spawn`). Natural monsters are not
	/// persistent.
	pub persistent: bool,
	/// A zombie that breaks wooden doors in hard difficulty (`BreakDoor`). True for zombies.
	pub can_break_doors: bool,
	/// A charged creeper that made a mob drop its head (one head for each explosion).
	pub head_dropped: bool,
}

impl MobState {
	pub fn new(kind: MobKind) -> Self {
		Self {
			kind,
			age: 0,
			love: 0,
			love_cause: None,
			color: 0,
			sheared: false,
			egg_time: 6000,
			swell: 0,
			swell_dir: -1,
			ignited: false,
			charged: false,
			sun_fire: false,
			persistent: true,
			can_break_doors: kind.is_zombie(),
			head_dropped: false,
		}
	}

	pub fn is_baby(&self) -> bool {
		self.age < 0
	}

	/// True if an adult animal can go into love mode now.
	pub fn can_fall_in_love(&self) -> bool {
		self.age == 0 && self.love <= 0
	}
}

/// The vanilla state of a mob, or `None` if the entity is not a mob of this module.
pub fn mob_state(ctx: &GameContext, entity: EntityId) -> Option<&MobState> {
	ctx.entities.get(entity)?.get::<MobState>()
}

pub fn mob_state_mut(ctx: &mut GameContext, entity: EntityId) -> Option<&mut MobState> {
	ctx.entities.get_mut(entity)?.get_mut::<MobState>()
}

/// The rules of `MobsPlugin` (a resource). The mobs use the defaults when the plugin is not
/// enabled.
#[derive(Debug, Clone)]
pub struct MobRules {
	/// The vanilla game rule `mob_griefing`: creepers break blocks, sheep eat grass. The default
	/// is true.
	pub mob_griefing: bool,
	/// A fixed vanilla sky darken value (0 at noon to 11 at midnight) for all instances. `None`
	/// uses the time and the weather of each instance (`Instance::sky_darken`). The default is
	/// `None`.
	pub sky_darkness: Option<u8>,
	/// Drop items on death (the vanilla loot). The default is true.
	pub drops: bool,
	/// Natural spawning (the vanilla game rule `spawn_mobs`). The default is true.
	pub natural_spawning: bool,
	/// The mob cap of monsters (vanilla 70) and creatures (vanilla 10), for 289 chunks.
	pub monster_cap: u32,
	pub creature_cap: u32,
}

impl Default for MobRules {
	fn default() -> Self {
		Self {
			mob_griefing: true,
			sky_darkness: None,
			drops: true,
			natural_spawning: true,
			monster_cap: 70,
			creature_cap: 10,
		}
	}
}

impl MobRules {
	pub fn get(ctx: &GameContext) -> MobRules {
		ctx.resources.get::<MobRules>().cloned().unwrap_or_default()
	}

	pub fn get_mut(ctx: &mut GameContext) -> Option<&mut MobRules> {
		ctx.resources.get_mut::<MobRules>()
	}

	/// The sky darken value of an instance: the fixed `sky_darkness`, or the value from the time
	/// and the weather of the instance. 0 for an instance that does not exist.
	pub fn sky_darkness_in(&self, ctx: &GameContext, instance: InstanceId) -> u8 {
		match self.sky_darkness {
			Some(darkness) => darkness,
			None => ctx.instances.get(instance).map_or(0, |i| i.sky_darken()),
		}
	}

	/// True in the day of an instance (a sky darken value less than 4), when undead mobs burn.
	pub fn is_day_in(&self, ctx: &GameContext, instance: InstanceId) -> bool {
		self.sky_darkness_in(ctx, instance) < 4
	}
}

/// The sky darken value of an instance for the mob rules (see `MobRules::sky_darkness_in`).
pub fn sky_darkness(ctx: &GameContext, instance: InstanceId) -> u8 {
	MobRules::get(ctx).sky_darkness_in(ctx, instance)
}

/// True in the day of an instance for the mob rules (see `MobRules::is_day_in`).
pub fn is_day(ctx: &GameContext, instance: InstanceId) -> bool {
	sky_darkness(ctx, instance) < 4
}

/// The difficulty of `SurvivalPlugin`, or normal.
pub fn difficulty(ctx: &GameContext) -> Difficulty {
	SurvivalRules::get(ctx).map(|r| r.difficulty).unwrap_or_default()
}

/// The vanilla light level for the mob rules at a block: the larger of the sky light minus the
/// sky darkness and the block light. `None` if the chunk is not loaded or not lit.
pub fn light_level(ctx: &GameContext, instance: InstanceId, pos: BlockPos) -> Option<u8> {
	let world = ctx.instances.get(instance)?;
	let sky = world.sky_light(pos)?;
	let block = world.block_light(pos)?;
	Some(sky.saturating_sub(sky_darkness(ctx, instance)).max(block))
}

/// The vanilla brightness from a light level (for a dimension with no ambient light).
pub fn brightness(level: u8) -> f32 {
	let f = level.min(15) as f32 / 15.0;
	f / (4.0 - 3.0 * f)
}

// ---------------------------------------------------------------------------------------------
// Making mobs
// ---------------------------------------------------------------------------------------------

/// A mob entity with the vanilla goals of the kind, physics, health and metadata. A sheep gets
/// a random natural color, and a chicken a random egg time.
pub fn create(kind: MobKind, position: Vec3) -> Entity {
	create_with(kind, position, false)
}

/// A baby mob (an animal, or a baby zombie). The other kinds give an adult.
pub fn create_baby(kind: MobKind, position: Vec3) -> Entity {
	create_with(kind, position, true)
}

fn create_with(kind: MobKind, position: Vec3, baby: bool) -> Entity {
	let ty = kind.entity_type();
	let baby = baby && (kind.is_animal() || kind.is_zombie() || kind == MobKind::Villager);
	let mut random = scaffolding_core::entity::ai::Random::from_counter();
	let mut state = MobState::new(kind);
	if baby {
		state.age = if kind.is_zombie() {
			-1
		} else {
			BABY_AGE
		};
	}
	if kind == MobKind::Sheep {
		state.color = random_sheep_color(random.below(100_000));
	}
	if kind == MobKind::Chicken {
		state.egg_time = 6000 + random.below(6000) as i32;
	}
	let mut e = Entity::new(ty, position).with_rotation(random.range(-180.0, 180.0) as f32, 0.0).with_ai(mob_ai(&state));
	if baby {
		if let Some(p) = e.physics_mut() {
			p.width *= 0.5;
			p.height *= 0.5;
		}
		e.metadata_mut().set(index::BABY, MetadataValue::Boolean(true));
	}
	match kind {
		MobKind::Skeleton | MobKind::Stray => e.set_equipment(EquipmentSlot::MainHand, ItemStack::of("bow")),
		MobKind::Sheep => e.metadata_mut().set(index::SHEEP_WOOL, MetadataValue::Byte(state.color)),
		MobKind::Creeper => e.metadata_mut().set(index::CREEPER_STATE, MetadataValue::VarInt(VarInt(-1))),
		_ => {}
	}
	e.attach(state);
	e
}

fn mob_ai(state: &MobState) -> AiBehavior {
	let kind = state.kind;
	let mut ai = goal_set(kind, kind.entity_type());
	if state.is_baby() && kind.is_zombie() {
		// Vanilla: a baby zombie is 50 % faster.
		ai.mob.movement_speed *= 1.5;
	}
	if kind.is_animal() {
		let food = kind.food();
		ai.on_interact(move |ctx, entity, player, hand| interact(ctx, entity, player, hand, food))
	} else if kind == MobKind::Creeper {
		ai.on_interact(ignite_creeper)
	} else {
		ai
	}
}

fn save_mob(entity: &Entity) -> Option<NbtCompound> {
	let state = entity.get::<MobState>()?;
	let mut nbt = NbtCompound::new_no_name();
	nbt.add("state", serde_json::to_string(state).ok()?);
	Some(nbt)
}

fn load_mob(entity: &mut Entity, nbt: &NbtCompound) -> anyhow::Result<()> {
	let state: MobState = serde_json::from_str(&nbt.get_string("state").ok_or_else(|| anyhow::anyhow!("missing mob state"))?)?;
	anyhow::ensure!(state.kind.entity_type() == entity.entity_type(), "saved mob kind does not match the entity");
	entity.set_behavior(mob_ai(&state));
	entity.attach(state);
	Ok(())
}

/// The vanilla goals of a kind.
fn goal_set(kind: MobKind, ty: EntityType) -> AiBehavior {
	let ai = AiBehavior::new(ty).goal(-1, MobTick::new());
	let ai = if kind.burns_in_sun() {
		ai.goal(1, FleeSun::new(1.0))
	} else {
		ai
	};
	let iron_golem = EntityType::from_name("iron_golem").expect("vanilla");
	let types = |names: &[&str]| names.iter().filter_map(|n| EntityType::from_name(n)).collect::<Vec<_>>();
	match kind {
		MobKind::Zombie | MobKind::Husk | MobKind::ZombieVillager => ai
			.goal(1, BreakDoor::new())
			.goal(2, zombie_attack())
			.goal(7, RandomStroll::new(1.0))
			.goal(8, LookAtPlayer::new(8.0))
			.goal(8, RandomLookAround::new())
			.target_goal(1, HurtByTarget::new().alerting_others())
			.target_goal(2, NearestAttackableTarget::players(35.0))
			.target_goal(
				3,
				NearestAttackableTarget::new(TargetFilter::types(["villager", "wandering_trader"].iter().filter_map(|n| EntityType::from_name(n))), 35.0).with_must_see(false),
			)
			.target_goal(3, NearestAttackableTarget::new(TargetFilter::types([iron_golem]), 35.0)),
		MobKind::Skeleton | MobKind::Stray => ai
			.goal(3, Flee::new(TargetFilter::types([EntityType::from_name("wolf").expect("vanilla")]), 6.0, 1.0, 1.2))
			.goal(4, bow_attack())
			.goal(5, RandomStroll::new(1.0))
			.goal(6, LookAtPlayer::new(8.0))
			.goal(6, RandomLookAround::new())
			.target_goal(1, HurtByTarget::new())
			.target_goal(2, NearestAttackableTarget::players(16.0))
			.target_goal(3, NearestAttackableTarget::new(TargetFilter::types([iron_golem]), 16.0)),
		MobKind::Creeper => ai
			.goal(1, Float)
			.goal(2, Swell::new())
			.goal(
				3,
				scaffolding_core::entity::ai::Flee::new(TargetFilter::types(["ocelot", "cat"].iter().filter_map(|n| EntityType::from_name(n))), 6.0, 1.0, 1.2),
			)
			.goal(4, ChaseTarget::new(1.0))
			.goal(5, RandomStroll::new(0.8))
			.goal(6, LookAtPlayer::new(8.0))
			.goal(6, RandomLookAround::new())
			.target_goal(1, NearestAttackableTarget::players(16.0))
			.target_goal(2, HurtByTarget::new()),
		MobKind::Spider => ai
			.goal(1, Float)
			.goal(3, LeapAtTarget::new(0.4))
			.goal(4, SpiderAttack::new())
			.goal(5, RandomStroll::new(0.8))
			.goal(6, LookAtPlayer::new(8.0))
			.goal(6, RandomLookAround::new())
			.target_goal(1, HurtByTarget::new())
			.target_goal(2, WhenDark(NearestAttackableTarget::players(16.0)))
			.target_goal(3, WhenDark(NearestAttackableTarget::new(TargetFilter::types([iron_golem]), 16.0))),
		MobKind::Cow => animal(ai, kind, 2.0, 1.25, 1.25),
		MobKind::Pig => animal(ai, kind, 1.25, 1.2, 1.1),
		MobKind::Chicken => animal(ai, kind, 1.4, 1.0, 1.1),
		MobKind::Sheep => ai
			.goal(0, Float)
			.goal(1, Panic::new(1.25))
			.goal(2, Breed::new(1.0))
			.goal(3, Tempt::new(1.1, kind.food()))
			.goal(4, FollowParent::new(1.1))
			.goal(5, EatGrass::new())
			.goal(6, RandomStroll::new(1.0))
			.goal(7, LookAtPlayer::new(6.0))
			.goal(8, RandomLookAround::new()),
		MobKind::Villager => ai
			.with_open_doors(true)
			.goal(0, Float)
			.goal(
				1,
				Flee::new(TargetFilter::types(types(&["zombie", "husk", "zombie_villager", "drowned", "zombified_piglin"])), 8.0, 0.6, 0.7),
			)
			.goal(2, Panic::new(0.7))
			.goal(3, CloseDoors::new())
			.goal(6, RandomStroll::new(0.6))
			.goal(7, LookAtPlayer::new(8.0))
			.goal(8, RandomLookAround::new()),
	}
}

/// The goals of the cow, the pig and the chicken.
fn animal(ai: AiBehavior, kind: MobKind, panic: f64, tempt: f64, follow: f64) -> AiBehavior {
	let ai = ai.goal(0, Float).goal(1, Panic::new(panic)).goal(2, Breed::new(1.0)).goal(3, Tempt::new(tempt, kind.food()));
	let ai = if kind == MobKind::Pig {
		ai.goal(3, Tempt::new(tempt, &["minecraft:carrot_on_a_stick"]))
	} else {
		ai
	};
	ai.goal(4, FollowParent::new(follow))
		.goal(5, RandomStroll::new(1.0))
		.goal(6, LookAtPlayer::new(6.0))
		.goal(7, RandomLookAround::new())
}

/// The vanilla natural sheep color from a number from 0 to 99999: white 81.836 %, black, gray
/// and light gray 5 % each, brown 3 %, pink 0.164 %.
pub fn random_sheep_color(n: u32) -> u8 {
	match n {
		0..5000 => 15,      // black
		5000..10000 => 7,   // gray
		10000..15000 => 8,  // light gray
		15000..18000 => 12, // brown
		18000..18164 => 6,  // pink
		_ => 0,             // white
	}
}

/// The wool item of a color.
pub fn wool(color: u8) -> &'static str {
	const WOOL: [&str; 16] = [
		"white_wool",
		"orange_wool",
		"magenta_wool",
		"light_blue_wool",
		"yellow_wool",
		"lime_wool",
		"pink_wool",
		"gray_wool",
		"light_gray_wool",
		"cyan_wool",
		"purple_wool",
		"blue_wool",
		"brown_wool",
		"green_wool",
		"red_wool",
		"black_wool",
	];
	WOOL[(color & 15) as usize]
}

/// Make a mob with `create` and add it to an instance.
pub fn spawn(ctx: &mut GameContext, instance: InstanceId, kind: MobKind, position: Vec3) -> Option<EntityId> {
	ctx.spawn_entity(instance, create(kind, position))
}

// ---------------------------------------------------------------------------------------------
// Interactions
// ---------------------------------------------------------------------------------------------

/// Take one item from the hand of a player (not in creative mode), and put `result` in the hand
/// (or in the inventory, or on the ground) if there is one.
fn use_hand_item(ctx: &mut GameContext, player: PlayerId, hand: Hand, result: Option<ItemStack>) {
	let Some(p) = ctx.players.get_mut(player) else { return };
	if p.game_mode == GameMode::Creative {
		return;
	}
	let slot = p.hand_slot(hand);
	let left = p.inventory().get(slot).filter(|i| i.count() > 1).map(|i| i.copy_with_count(i.count() - 1));
	match (left, result) {
		(None, result) => {
			p.inventory_mut().set(slot, result);
		}
		(Some(left), result) => {
			p.inventory_mut().set(slot, Some(left));
			if let Some(result) = result
				&& let Some(free) = (9..45).rev().find(|s| p.inventory().get(*s).is_none())
			{
				p.inventory_mut().set(free, Some(result));
			}
		}
	}
}

/// Feed, shear or milk an animal.
fn interact(ctx: &mut GameContext, entity: EntityId, player: PlayerId, hand: Hand, food: &'static [&'static str]) {
	let Some(item) = ctx.players.get(player).and_then(|p| p.item_in_hand(hand)).map(|i| i.name()) else {
		return;
	};
	let Some(state) = mob_state(ctx, entity).cloned() else { return };
	if ctx.entities.get(entity).is_none_or(|e| e.is_dead()) {
		return;
	}
	if food.contains(&item) {
		if state.is_baby() {
			// Vanilla: the food takes 10 % of the time that is left.
			if let Some(s) = mob_state_mut(ctx, entity) {
				s.age = (s.age - s.age / 10).min(0);
			}
			use_hand_item(ctx, player, hand, None);
		} else if state.can_fall_in_love() {
			if let Some(s) = mob_state_mut(ctx, entity) {
				s.love = LOVE_TICKS;
				s.love_cause = Some(player);
			}
			if let Some(e) = ctx.entities.get_mut(entity) {
				e.send_status(EntityStatusEnum::AllayAnimal18);
			}
			use_hand_item(ctx, player, hand, None);
		}
		return;
	}
	match (state.kind, item) {
		(MobKind::Cow, "minecraft:bucket") if !state.is_baby() => use_hand_item(ctx, player, hand, ItemStack::of("milk_bucket")),
		(MobKind::Sheep, "minecraft:shears") if !state.is_baby() && !state.sheared => {
			shear(ctx, entity);
			if let Some(p) = ctx.players.get_mut(player) {
				p.swing(hand);
			}
		}
		_ => {}
	}
}

/// Shear a sheep: 1 to 3 wool of its color fall on the ground.
pub fn shear(ctx: &mut GameContext, entity: EntityId) {
	let Some(e) = ctx.entities.get_mut(entity) else { return };
	let (instance, position) = (e.instance(), e.position());
	let Some(state) = e.get_mut::<MobState>() else { return };
	if state.kind != MobKind::Sheep || state.sheared {
		return;
	}
	state.sheared = true;
	let color = state.color;
	e.metadata_mut().set(index::SHEEP_WOOL, MetadataValue::Byte(color | 0x10));
	let mut random = scaffolding_core::entity::ai::Random::new(ctx.tick ^ position.x.to_bits());
	for _ in 0..1 + random.below(3) {
		if let Some(item) = ItemStack::of(wool(color)) {
			let v = Vec3::new((random.float() - random.float()) * 0.1, random.float() * 0.05, (random.float() - random.float()) * 0.1);
			crate::death::spawn_item(ctx, instance, Vec3::new(position.x, position.y + 1.0, position.z), item, v);
		}
	}
}

/// Flint and steel ignites a creeper.
fn ignite_creeper(ctx: &mut GameContext, entity: EntityId, player: PlayerId, hand: Hand) {
	if ctx.players.get(player).and_then(|p| p.item_in_hand(hand)).is_none_or(|i| i.name() != "minecraft:flint_and_steel") {
		return;
	}
	if let Some(e) = ctx.entities.get_mut(entity) {
		e.metadata_mut().set(index::CREEPER_IGNITED, MetadataValue::Boolean(true));
		if let Some(s) = e.get_mut::<MobState>() {
			s.ignited = true;
		}
	}
	if let Some(p) = ctx.players.get_mut(player) {
		p.swing(hand);
	}
}

// ---------------------------------------------------------------------------------------------
// Drops
// ---------------------------------------------------------------------------------------------

/// The vanilla loot of a mob: `(item, min, max)`. A burning animal drops cooked meat.
pub fn loot(state: &MobState, on_fire: bool, killed_by_player: bool) -> Vec<(&'static str, u32, u32)> {
	if state.is_baby() && state.kind.is_animal() {
		return Vec::new();
	}
	let meat = |raw: &'static str, cooked: &'static str| {
		if on_fire {
			cooked
		} else {
			raw
		}
	};
	match state.kind {
		MobKind::Zombie | MobKind::Husk | MobKind::ZombieVillager => vec![("rotten_flesh", 0, 2)],
		MobKind::Skeleton | MobKind::Stray => vec![("bone", 0, 2), ("arrow", 0, 2)],
		MobKind::Villager => Vec::new(),
		MobKind::Creeper => vec![("gunpowder", 0, 2)],
		MobKind::Spider => {
			let mut v = vec![("string", 0, 2)];
			if killed_by_player {
				v.push(("spider_eye", 0, 1));
			}
			v
		}
		MobKind::Cow => vec![("leather", 0, 2), (meat("beef", "cooked_beef"), 1, 3)],
		MobKind::Pig => vec![(meat("porkchop", "cooked_porkchop"), 1, 3)],
		MobKind::Sheep => {
			let mut v = vec![(meat("mutton", "cooked_mutton"), 1, 2)];
			if !state.sheared {
				v.push((wool(state.color), 1, 1));
			}
			v
		}
		MobKind::Chicken => vec![("feather", 0, 2), (meat("chicken", "cooked_chicken"), 1, 1)],
	}
}

fn drop_loot(ctx: &mut GameContext, e: &mut EntityDeath) {
	let EntityRef::Entity(id) = e.target else { return };
	if !MobRules::get(ctx).drops {
		return;
	}
	let Some(entity) = ctx.entities.get(id) else { return };
	let Some(state) = entity.get::<MobState>().cloned() else { return };
	let position = entity.position();
	let on_fire = entity.metadata().has_flag(scaffolding_core::entity::meta::EntityFlag::ON_FIRE);
	let by_player = matches!(e.source.attacker, Some(EntityRef::Player(_)));
	let mut random = scaffolding_core::entity::ai::Random::new(ctx.tick ^ position.x.to_bits() ^ position.z.to_bits().rotate_left(13));
	let mut items = Vec::new();
	for (item, min, max) in loot(&state, on_fire, by_player) {
		let count = min + random.below(max - min + 1);
		if count == 0 {
			continue;
		}
		if let Some(stack) = ItemStack::of(item).map(|s| s.with_count(count as i32)) {
			items.push(stack);
		}
	}
	let equipment: Vec<ItemStack> = EquipmentSlot::ALL.iter().filter_map(|slot| entity.equipment().get(*slot).cloned()).collect();
	if by_player {
		items.extend(equipment.iter().filter(|_| random.chance(EQUIPMENT_DROP_CHANCE)).cloned());
	}
	// A charged creeper: the first mob with a head that it kills drops the head.
	if let Some(EntityRef::Entity(creeper)) = e.source.attacker
		&& e.source.damage_type == DamageType::EXPLOSION
		&& let Some(head) = state.kind.head()
		&& mob_state(ctx, creeper).is_some_and(|s| s.charged && !s.head_dropped)
	{
		if let Some(s) = mob_state_mut(ctx, creeper) {
			s.head_dropped = true;
		}
		items.extend(ItemStack::of(head));
	}
	for stack in items {
		let v = Vec3::new(random.range(-0.1, 0.1), 0.2, random.range(-0.1, 0.1));
		crate::death::spawn_item(ctx, e.instance, Vec3::new(position.x, position.y + 0.5, position.z), stack, v);
	}
	// Experience for a kill by a player, or after a hit from a player in the last 100 ticks.
	let hit_by_player = ctx
		.health(id)
		.and_then(|h| h.last_attacker())
		.is_some_and(|(a, tick)| matches!(a, EntityRef::Player(_)) && ctx.tick.saturating_sub(tick) <= 100);
	if by_player || hit_by_player {
		let xp = mob_experience(&state, equipment.len(), &mut random);
		if xp > 0 {
			crate::experience::spawn_orbs(ctx, e.instance, position, xp);
		}
	}
}

// ---------------------------------------------------------------------------------------------
// The plugin
// ---------------------------------------------------------------------------------------------

/// The vanilla mobs: drops, natural spawning and the despawn of far monsters. See the module
/// documentation.
#[derive(Debug, Clone, Default)]
pub struct MobsPlugin {
	pub rules: MobRules,
}

impl MobsPlugin {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn mob_griefing(mut self, on: bool) -> Self {
		self.rules.mob_griefing = on;
		self
	}

	pub fn drops(mut self, on: bool) -> Self {
		self.rules.drops = on;
		self
	}

	pub fn natural_spawning(mut self, on: bool) -> Self {
		self.rules.natural_spawning = on;
		self
	}

	/// A fixed vanilla sky darken value (0 at noon, 11 at midnight) for all instances, in place of
	/// the value from the time of each instance.
	pub fn sky_darkness(mut self, darkness: u8) -> Self {
		self.rules.sky_darkness = Some(darkness.min(15));
		self
	}

	pub fn mob_caps(mut self, monsters: u32, creatures: u32) -> Self {
		self.rules.monster_cap = monsters;
		self.rules.creature_cap = creatures;
		self
	}
}

impl Plugin for MobsPlugin {
	fn name(&self) -> &str {
		"vanilla-mobs"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.resources.insert(self.rules.clone());
		ctx.entity_persistence.register("scaffolding:mob", save_mob, load_mob);
		crate::pvp::projectile::start_flights(ctx);
		// LOW: before the drops, so that an infected villager drops nothing.
		ctx.events.listen::<EntityDeath>().priority(Priority::LOW).ignore_cancelled().handle(infect_villager);
		ctx.events.listen::<EntityDeath>().ignore_cancelled().handle(drop_loot);
		ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(hit_effects);
		ctx.events.on(|ctx, e: &mut ServerTick| spawning::tick(ctx, e.tick));
	}
}

// ---------------------------------------------------------------------------------------------
// Special behaviors
// ---------------------------------------------------------------------------------------------

/// Charge a creeper (lightning): its explosion has a power of 6, and the clients show the charge.
/// Returns false if the entity is not a creeper of this module.
pub fn charge_creeper(ctx: &mut GameContext, entity: EntityId) -> bool {
	let Some(e) = ctx.entities.get_mut(entity) else { return false };
	let Some(state) = e.get_mut::<MobState>().filter(|s| s.kind == MobKind::Creeper) else {
		return false;
	};
	state.charged = true;
	e.metadata_mut().set(index::CREEPER_CHARGED, MetadataValue::Boolean(true));
	true
}

/// Replace a mob with a mob of another type at the same place (a conversion): `to` is a kind of
/// this module, or another vanilla type (it gets simple goals: float, stroll and look). The new
/// mob keeps the rotation, the baby state, the custom name and the equipment, and is persistent.
/// Returns the new mob.
pub fn convert(ctx: &mut GameContext, entity: EntityId, to: &str) -> Option<EntityId> {
	let e = ctx.entities.get(entity)?;
	let (instance, position, yaw, pitch) = (e.instance(), e.position(), e.yaw(), e.pitch());
	let baby = e.get::<MobState>().is_some_and(|s| s.is_baby());
	let name = e.metadata().get(scaffolding_core::entity::meta::index::CUSTOM_NAME).cloned();
	let equipment: Vec<_> = EquipmentSlot::ALL.iter().filter_map(|slot| e.equipment().get(*slot).cloned().map(|i| (*slot, i))).collect();
	let mut new = match MobKind::from_name(to) {
		Some(kind) if baby => create_baby(kind, position),
		Some(kind) => create(kind, position),
		None => {
			let ty = EntityType::from_name(to)?;
			Entity::new(ty, position).with_ai(
				AiBehavior::new(ty)
					.goal(0, Float)
					.goal(5, RandomStroll::new(1.0))
					.goal(6, LookAtPlayer::new(8.0))
					.goal(7, RandomLookAround::new()),
			)
		}
	}
	.with_rotation(yaw, pitch);
	if let Some(name) = name {
		new.metadata_mut().set(scaffolding_core::entity::meta::index::CUSTOM_NAME, name);
	}
	for (slot, item) in equipment {
		new.set_equipment(slot, Some(item));
	}
	ctx.remove_entity(entity);
	ctx.spawn_entity(instance, new)
}

/// A zombie kills a villager: the villager becomes a zombie villager (normal difficulty: 50 %,
/// hard: always, like vanilla).
fn infect_villager(ctx: &mut GameContext, e: &mut EntityDeath) {
	let EntityRef::Entity(victim) = e.target else { return };
	if mob_state(ctx, victim).is_none_or(|s| s.kind != MobKind::Villager) {
		return;
	}
	let Some(EntityRef::Entity(attacker)) = e.source.attacker else { return };
	if mob_state(ctx, attacker).is_none_or(|s| !s.kind.is_zombie()) {
		return;
	}
	let chance = match difficulty(ctx) {
		Difficulty::Hard => 1.0,
		Difficulty::Normal => 0.5,
		_ => 0.0,
	};
	let position = e.instance;
	let mut random = Random::new(ctx.tick ^ at_bits(ctx, victim));
	if !random.chance(chance) {
		return;
	}
	let at = ctx.entities.get(victim).map(|v| v.position()).unwrap_or_default();
	e.cancel();
	if convert(ctx, victim, "zombie_villager").is_some() {
		world_event(ctx, position, at, WorldEventType::ZombieInfects);
	}
}

/// Bits of the position of an entity, for a random seed.
fn at_bits(ctx: &GameContext, entity: EntityId) -> u64 {
	ctx.entities.get(entity).map(|e| e.position().x.to_bits() ^ e.position().z.to_bits().rotate_left(11)).unwrap_or(0)
}

fn world_event(ctx: &GameContext, instance: InstanceId, at: Vec3, event: WorldEventType) {
	let packet = Packet::WorldEvent(WorldEventPacket::new(event, Position::new(at.x.floor() as i64, at.y.floor() as i64, at.z.floor() as i64), 0, false));
	for p in ctx
		.players
		.in_instance(instance)
		.filter(|p| (p.position.x - at.x).powi(2) + (p.position.z - at.z).powi(2) <= 64.0 * 64.0)
	{
		p.connection.send(packet.clone());
	}
}

/// The effects of a hit: a husk gives hunger (7 seconds, more in hard difficulty), and a stray
/// arrow gives slowness (30 seconds).
fn hit_effects(ctx: &mut GameContext, e: &mut EntityDamage) {
	let Some(EntityRef::Entity(attacker)) = e.source.attacker else { return };
	let Some(kind) = mob_state(ctx, attacker).map(|s| s.kind) else { return };
	match kind {
		MobKind::Husk if e.source.direct == Some(EntityRef::Entity(attacker)) => {
			let seconds = match difficulty(ctx) {
				Difficulty::Hard => 14,
				_ => 7,
			};
			add_effect(ctx, e.target, Effect::new(EffectType::HUNGER, seconds * 20, 0));
		}
		MobKind::Stray if e.source.damage_type == DamageType::ARROW => {
			add_effect(ctx, e.target, Effect::new(EffectType::SLOWNESS, 600, 0));
		}
		_ => {}
	}
}

/// Random armor and weapons of a natural monster (vanilla `populateDefaultEquipmentSlots`): armor
/// with a chance of `0.15 * multiplier` (the multiplier is 0 in easy, 0.5 in normal and 1 in
/// hard difficulty), from the feet up, in leather, gold, chain, iron or diamond; and an iron
/// sword or shovel for a zombie (1 % of zombies, 5 % in hard difficulty).
pub fn equip_randomly(entity: &mut Entity, kind: MobKind, difficulty: Difficulty, random: &mut Random) {
	if kind.category() != MobCategory::Monster {
		return;
	}
	let multiplier = match difficulty {
		Difficulty::Hard => 1.0,
		Difficulty::Normal => 0.5,
		_ => 0.0,
	};
	if random.float() < 0.15 * multiplier {
		let mut tier = random.below(2);
		for _ in 0..3 {
			if random.float() < 0.095 {
				tier += 1;
			}
		}
		let material = ["leather", "golden", "chainmail", "iron", "diamond"][tier.min(4) as usize];
		let stop = if difficulty == Difficulty::Hard {
			0.1
		} else {
			0.25
		};
		for (i, (slot, piece)) in [
			(EquipmentSlot::Feet, "boots"),
			(EquipmentSlot::Legs, "leggings"),
			(EquipmentSlot::Chest, "chestplate"),
			(EquipmentSlot::Head, "helmet"),
		]
		.into_iter()
		.enumerate()
		{
			if i > 0 && random.float() < stop {
				break;
			}
			if entity.equipment().get(slot).is_none() {
				entity.set_equipment(slot, ItemStack::of(&format!("{material}_{piece}")));
			}
		}
	}
	let weapon_chance = if difficulty == Difficulty::Hard {
		0.05
	} else {
		0.01
	};
	if kind.is_zombie() && random.float() < weapon_chance {
		let weapon = if random.below(3) == 0 {
			"iron_sword"
		} else {
			"iron_shovel"
		};
		entity.set_equipment(EquipmentSlot::MainHand, ItemStack::of(weapon));
	}
}

/// The vanilla chance that a mob killed by a player drops each piece of its equipment.
pub const EQUIPMENT_DROP_CHANCE: f64 = 0.085;

/// The vanilla experience of a mob kill: 5 for a monster (2.5 times for a baby zombie) and 1 to 3
/// more for each piece of equipment, 1 to 3 for an adult animal, and 0 for a baby animal or a
/// villager.
pub fn mob_experience(state: &MobState, equipment: usize, random: &mut Random) -> i32 {
	match state.kind.category() {
		MobCategory::Monster => {
			let mut xp = 5;
			for _ in 0..equipment {
				xp += 1 + random.below(3) as i32;
			}
			if state.kind.is_zombie() && state.is_baby() {
				xp = (xp as f64 * 2.5) as i32;
			}
			xp
		}
		MobCategory::Creature if !state.is_baby() => 1 + random.below(3) as i32,
		_ => 0,
	}
}
