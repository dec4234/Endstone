//! The damage of the world: drowning, fire and lava, suffocation, the void, cactus, sweet berry
//! bushes, magma blocks, campfires and powder snow. It also stops the fall distance in water, in
//! powder snow, on ladders and in cobwebs.
//!
//! - Respiration on the helmet makes the air last longer (vanilla: each level is a chance that
//!   the air does not go down).
//! - Water, rain and powder snow put out fire. Rain needs an open sky above the target. The
//!   biome is not checked, so it also rains in dry biomes.
//! - In powder snow a target freezes: after 7 seconds it takes freeze damage every 2 seconds, and
//!   a frozen player is slower. Leather armor protects from freezing. A burning target melts the
//!   powder snow.
//! - Frost Walker boots protect from magma blocks (see `frost` for the ice).
//!
//! Each tick checks the blocks around each player (survival and adventure mode) and each living
//! entity with physics. The state that the core does not keep (the air and the fire time) is in
//! the attachment `EnvState`. The client sees the air (the bubbles, the `AIR_TICKS` metadata) and
//! the fire (the `ON_FIRE` flag).

use crate::attributes::{self, Operation};
use crate::effects::{self, EffectType, attachments, attachments_mut};
use crate::enchantment;
use crate::survival::SurvivalPlugin;
use scaffolding_core::entity::ai::Random;
use scaffolding_core::entity::attribute;
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::meta::{EntityFlag, MetadataValue, Pose, index};
use scaffolding_core::entity::{Aabb, EquipmentSlot};
use scaffolding_core::instance::block::{block_name, property};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, EntityRef, EntityType, GameContext, Instance, InstanceId, ItemStack, Vec3};

/// The air of a player out of water, in ticks.
pub const MAX_AIR: i32 = 300;
/// The fire time after lava (15 seconds).
pub const LAVA_FIRE_TICKS: i32 = 300;
/// The fire time after a fire block (8 seconds).
pub const FIRE_BLOCK_FIRE_TICKS: i32 = 160;
/// The void damage starts this far below the bottom of the world.
pub const VOID_DEPTH: f64 = 64.0;
/// The ticks in powder snow until a target is fully frozen (vanilla `TICKS_TO_FREEZE`).
pub const TICKS_TO_FREEZE: i32 = 140;
/// The vanilla movement speed modifier of a freezing player.
pub const POWDER_SNOW_MODIFIER: &str = "minecraft:powder_snow";

/// The air and the fire time of a player or an entity (an attachment).
#[derive(Debug, Clone, Copy)]
pub struct EnvState {
	/// The air in ticks (`MAX_AIR` out of water). Under water it goes down to -20, then the
	/// target takes drowning damage.
	pub air: i32,
	/// The ticks of fire that are left. 0: the target does not burn.
	pub fire_ticks: i32,
	/// The ticks in powder snow (0 to `TICKS_TO_FREEZE`). It goes down by 2 out of powder snow.
	pub frozen_ticks: i32,
	last_position: Option<Vec3>,
}

impl Default for EnvState {
	fn default() -> Self {
		Self {
			air: MAX_AIR,
			fire_ticks: 0,
			frozen_ticks: 0,
			last_position: None,
		}
	}
}

/// The air and the fire time of a player or an entity.
pub fn env_state(ctx: &GameContext, target: impl Into<EntityRef>) -> EnvState {
	attachments(ctx, target.into()).and_then(|a| a.get::<EnvState>()).copied().unwrap_or_default()
}

/// Set a player or an entity on fire for `ticks` ticks (0 stops the fire). The client sees the
/// fire. A creative mode player burns for 1 tick at most, like vanilla.
pub fn set_fire_ticks(ctx: &mut GameContext, target: impl Into<EntityRef>, ticks: i32) {
	let target = target.into();
	let creative = matches!(target, EntityRef::Player(id) if ctx.players.get(id).is_some_and(|p| !takes_damage(p.game_mode)));
	let ticks = if creative {
		ticks.min(1)
	} else {
		ticks
	}
	.max(0);
	if let Some(a) = attachments_mut(ctx, target) {
		a.get_or_insert_with(EnvState::default).fire_ticks = ticks;
	}
	let immune = effects::entity_type(ctx, target).is_some_and(is_fire_immune);
	set_flag(ctx, target, EntityFlag::ON_FIRE, ticks > 0 && !immune);
}

/// The vanilla mobs that fire and lava do not damage.
pub fn is_fire_immune(entity_type: EntityType) -> bool {
	matches!(
		entity_type.name().trim_start_matches("minecraft:"),
		"blaze" | "ghast" | "magma_cube" | "strider" | "wither" | "wither_skeleton" | "zombified_piglin" | "zoglin" | "ender_dragon" | "warden"
	)
}

/// True for water, blocks that are always in water (kelp, seagrass, bubble columns), and
/// waterlogged blocks.
pub fn is_water(state: i32) -> bool {
	match block_name(state).map(|n| n.trim_start_matches("minecraft:")) {
		Some("water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass") => true,
		_ => property(state, "waterlogged") == Some("true"),
	}
}

/// The height of the water in a block (0 to 1): a source is 8/9 high, and a flowing block is
/// lower. Water with water above it fills the block.
fn water_height(state: i32, above: Option<i32>) -> f64 {
	if above.is_some_and(is_water) {
		return 1.0;
	}
	match property(state, "level").and_then(|l| l.parse::<u8>().ok()) {
		Some(level @ 1..=7) => (8 - level) as f64 / 9.0,
		Some(8..) => 1.0,
		_ => 8.0 / 9.0,
	}
}

/// True if a block suffocates a target whose eyes are in it: a solid full block (vanilla
/// `isSuffocating`), except glass and leaves, and the vanilla blocks that always suffocate.
fn suffocates(state: i32) -> bool {
	let name = block_name(state).unwrap_or("").trim_start_matches("minecraft:");
	if matches!(name, "soul_sand" | "mud" | "farmland" | "dirt_path") {
		return true;
	}
	if name.contains("glass") || name.ends_with("leaves") || name == "moving_piston" {
		return false;
	}
	matches!(collision_shape(state), Some([[x0, y0, z0, x1, y1, z1]]) if *x0 == 0.0 && *y0 == 0.0 && *z0 == 0.0 && *x1 == 1.0 && *y1 == 1.0 && *z1 == 1.0)
}

fn takes_damage(mode: GameMode) -> bool {
	matches!(mode, GameMode::Survival | GameMode::Adventure)
}

fn set_flag(ctx: &mut GameContext, target: EntityRef, flag: EntityFlag, on: bool) {
	let metadata = match target {
		EntityRef::Player(id) => ctx.players.get_mut(id).map(|p| p.metadata_mut()),
		EntityRef::Entity(id) => ctx.entities.get_mut(id).map(|e| e.metadata_mut()),
	};
	if let Some(m) = metadata
		&& m.has_flag(flag) != on
	{
		m.set_flag(flag, on);
	}
}

fn set_air(ctx: &mut GameContext, target: EntityRef, air: i32) {
	let metadata = match target {
		EntityRef::Player(id) => ctx.players.get_mut(id).map(|p| p.metadata_mut()),
		EntityRef::Entity(id) => ctx.entities.get_mut(id).map(|e| e.metadata_mut()),
	};
	if let Some(m) = metadata {
		m.set(index::AIR_TICKS, MetadataValue::VarInt(VarInt(air)));
	}
}

fn set_frozen(ctx: &mut GameContext, target: EntityRef, ticks: i32) {
	let metadata = match target {
		EntityRef::Player(id) => ctx.players.get_mut(id).map(|p| p.metadata_mut()),
		EntityRef::Entity(id) => ctx.entities.get_mut(id).map(|e| e.metadata_mut()),
	};
	if let Some(m) = metadata
		&& (ticks != 0 || m.get(index::TICKS_FROZEN).is_some())
	{
		m.set(index::TICKS_FROZEN, MetadataValue::VarInt(VarInt(ticks)));
	}
	// Vanilla `tryAddFrost`: a freezing player is slower, up to -0.05 when fully frozen.
	if let EntityRef::Player(id) = target {
		if ticks > 0 {
			let amount = -0.05 * ticks.min(TICKS_TO_FREEZE) as f64 / TICKS_TO_FREEZE as f64;
			attributes::set_modifier(ctx, id, attribute::MOVEMENT_SPEED, POWDER_SNOW_MODIFIER, amount, Operation::AddValue);
		} else {
			attributes::remove_modifier(ctx, id, attribute::MOVEMENT_SPEED, POWDER_SNOW_MODIFIER);
		}
	}
}

/// The air, the fire and the frost of a dead target go back to the start (a respawned player
/// gets the metadata again).
pub(crate) fn reset(ctx: &mut GameContext, target: EntityRef) {
	if let Some(a) = attachments_mut(ctx, target) {
		a.remove::<EnvState>();
	}
	set_air(ctx, target, MAX_AIR);
	set_flag(ctx, target, EntityFlag::ON_FIRE, false);
	set_frozen(ctx, target, 0);
}

/// The armor item of a player or an entity in a slot.
pub(crate) fn armor(ctx: &GameContext, target: EntityRef, slot: EquipmentSlot) -> Option<&ItemStack> {
	match target {
		EntityRef::Player(id) => ctx.players.get(id)?.inventory().equipment(slot),
		EntityRef::Entity(id) => ctx.entities.get(id)?.equipment().get(slot),
	}
}

/// The vanilla mobs that do not freeze (`freeze_immune_entity_types`).
pub fn is_freeze_immune(entity_type: EntityType) -> bool {
	matches!(entity_type.name().trim_start_matches("minecraft:"), "stray" | "polar_bear" | "snow_golem" | "wither")
}

/// The vanilla mobs that take 5 freeze damage instead of 1 (`freeze_hurts_extra_types`).
fn freeze_hurts_extra(entity_type: EntityType) -> bool {
	matches!(entity_type.name().trim_start_matches("minecraft:"), "blaze" | "magma_cube" | "strider")
}

/// Vanilla `canFreeze`: no leather armor (`freeze_immune_wearables`).
fn wears_leather(ctx: &GameContext, target: EntityRef) -> bool {
	[EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet, EquipmentSlot::Body]
		.into_iter()
		.any(|slot| armor(ctx, target, slot).is_some_and(|item| item.name().starts_with("minecraft:leather_")))
}

/// True if no block that stops movement or holds a liquid is above `pos` (the vanilla
/// `canSeeSky` with the `MOTION_BLOCKING` height map).
fn open_sky(world: &Instance, pos: BlockPos) -> bool {
	let top = world.dimension_type.min_y + world.dimension_type.height;
	(pos.y + 1..top).all(|y| {
		let Some(state) = world.get_block(BlockPos::new(pos.x, y, pos.z)) else { return true };
		!is_water(state) && block_name(state) != Some("minecraft:lava") && collision_shape(state).is_none_or(|s| s.is_empty())
	})
}

/// The vanilla `isInRain`: it rains in the instance, and the feet or the top of the target are
/// under an open sky.
pub fn is_in_rain(world: &Instance, position: Vec3, height: f64) -> bool {
	if !world.weather().is_raining() || !world.dimension_type.has_skylight {
		return false;
	}
	let feet = BlockPos::containing(position.x, position.y, position.z);
	let top = BlockPos::containing(position.x, position.y + height, position.z);
	open_sky(world, feet) || open_sky(world, top)
}

/// A player or an entity to check.
struct Target {
	target: EntityRef,
	instance: InstanceId,
	position: Vec3,
	/// The size of the bounding box.
	width: f64,
	height: f64,
	eye_height: f64,
	sneaking: bool,
	on_ground: bool,
	entity_type: EntityType,
	/// A player in survival or adventure mode, or an entity.
	takes_damage: bool,
	player: bool,
}

/// What touches a target.
#[derive(Default)]
struct Contacts {
	lava: bool,
	/// The damage of a fire block (1, or 2 for soul fire), 0 for none.
	fire: f32,
	/// The damage of a lit campfire (1, or 2 for a soul campfire), 0 for none.
	campfire: f32,
	cactus: bool,
	berry_bush: bool,
	water: bool,
	eyes_in_water: bool,
	suffocating: bool,
	/// A ladder, a vine, scaffolding or a cobweb at the feet: the fall stops.
	stops_fall: bool,
	on_magma: bool,
	/// A powder snow block in the bounding box.
	powder_snow: Option<BlockPos>,
}

fn contacts(world: &Instance, t: &Target) -> Contacts {
	let mut c = Contacts::default();
	let block = |pos: BlockPos| world.get_block(pos);
	// The blocks in the bounding box (vanilla `checkInsideBlocks`, with the box 1e-5 smaller).
	let eps = 1e-5;
	let half = t.width / 2.0;
	let (min, max) = (
		Vec3::new(t.position.x - half + eps, t.position.y + eps, t.position.z - half + eps),
		Vec3::new(t.position.x + half - eps, t.position.y + t.height - eps, t.position.z + half - eps),
	);
	for x in min.x.floor() as i32..=max.x.floor() as i32 {
		for y in min.y.floor() as i32..=max.y.floor() as i32 {
			for z in min.z.floor() as i32..=max.z.floor() as i32 {
				let Some(state) = block(BlockPos::new(x, y, z)) else { continue };
				let name = block_name(state).unwrap_or("").trim_start_matches("minecraft:");
				match name {
					"lava" => c.lava = true,
					"fire" => c.fire = c.fire.max(1.0),
					"soul_fire" => c.fire = c.fire.max(2.0),
					"campfire" if property(state, "lit") == Some("true") => c.campfire = c.campfire.max(1.0),
					"soul_campfire" if property(state, "lit") == Some("true") => c.campfire = c.campfire.max(2.0),
					"cactus" => c.cactus = true,
					"sweet_berry_bush" if property(state, "age").is_some_and(|a| a != "0") => c.berry_bush = true,
					"cobweb" => c.stops_fall = true,
					"powder_snow" => {
						c.powder_snow = Some(BlockPos::new(x, y, z));
						c.stops_fall = true;
					}
					_ => {}
				}
				if is_water(state) {
					c.water = true;
				}
			}
		}
	}

	let feet = BlockPos::containing(t.position.x, t.position.y, t.position.z);
	if let Some(state) = block(feet) {
		let name = block_name(state).unwrap_or("").trim_start_matches("minecraft:");
		if matches!(
			name,
			"ladder" | "vine" | "scaffolding" | "twisting_vines" | "twisting_vines_plant" | "weeping_vines" | "weeping_vines_plant" | "cave_vines" | "cave_vines_plant"
		) {
			c.stops_fall = true;
		}
	}
	if t.on_ground {
		let below = block(BlockPos::containing(t.position.x, t.position.y - 0.2, t.position.z));
		c.on_magma = below.and_then(block_name).is_some_and(|n| n.ends_with("magma_block"));
	}

	// The eyes: in water (with the height of the water) and in a solid block.
	let eye_y = t.position.y + t.eye_height;
	let eye = BlockPos::containing(t.position.x, eye_y, t.position.z);
	if let Some(state) = block(eye)
		&& is_water(state)
		&& block_name(state) != Some("minecraft:bubble_column")
	{
		c.eyes_in_water = eye_y < eye.y as f64 + water_height(state, block(eye.offset(0, 1, 0)));
	}
	// Vanilla `isInWall`: a box at the eyes, 0.8 of the width and 0.1 high.
	let half = t.width * 0.4;
	let eyes = Aabb::new(
		Vec3::new(t.position.x - half, eye_y - 0.05, t.position.z - half),
		Vec3::new(t.position.x + half, eye_y + 0.05, t.position.z + half),
	);
	'cells: for x in eyes.min.x.floor() as i32..=eyes.max.x.floor() as i32 {
		for y in eyes.min.y.floor() as i32..=eyes.max.y.floor() as i32 {
			for z in eyes.min.z.floor() as i32..=eyes.max.z.floor() as i32 {
				let Some(state) = block(BlockPos::new(x, y, z)).filter(|s| suffocates(*s)) else { continue };
				let shapes = collision_shape(state).unwrap_or(&[]);
				let (fx, fy, fz) = (x as f64, y as f64, z as f64);
				if shapes
					.iter()
					.any(|s| Aabb::new(Vec3::new(fx + s[0], fy + s[1], fz + s[2]), Vec3::new(fx + s[3], fy + s[4], fz + s[5])).intersects(&eyes))
				{
					c.suffocating = true;
					break 'cells;
				}
			}
		}
	}
	c
}

fn targets(ctx: &GameContext) -> Vec<Target> {
	let mut targets = Vec::new();
	for (id, p) in ctx.players.iter() {
		if p.is_dead() || p.game_mode == GameMode::Spectator {
			continue;
		}
		let (height, eye_height) = match p.metadata().pose() {
			Pose::Sneaking => (1.5, 1.27),
			Pose::Swimming | Pose::FallFlying | Pose::SpinAttack => (0.6, 0.4),
			_ => (1.8, 1.62),
		};
		targets.push(Target {
			target: id.into(),
			instance: p.instance(),
			position: p.position,
			width: 0.6,
			height,
			eye_height,
			sneaking: p.is_sneaking(),
			on_ground: p.on_ground,
			entity_type: EntityType::player(),
			takes_damage: takes_damage(p.game_mode),
			player: true,
		});
	}
	for (id, e) in ctx.entities.iter() {
		if e.physics().is_none() || !e.health().is_some_and(|h| !h.is_dead()) {
			continue;
		}
		let aabb = e.bounding_box();
		let height = aabb.max.y - aabb.min.y;
		targets.push(Target {
			target: id.into(),
			instance: e.instance(),
			position: e.position(),
			width: aabb.max.x - aabb.min.x,
			height,
			eye_height: height * 0.85,
			sneaking: false,
			on_ground: e.on_ground(),
			entity_type: e.entity_type(),
			takes_damage: true,
			player: false,
		});
	}
	targets
}

/// One tick of the world damage of all players and living entities with physics.
pub(crate) fn tick(ctx: &mut GameContext, rules: &SurvivalPlugin) {
	for t in targets(ctx) {
		tick_target(ctx, rules, &t);
	}
	if rules.void_damage {
		// Entities with no health (items, projectiles) fall out of the world.
		let lost: Vec<_> = ctx
			.entities
			.iter()
			.filter(|(_, e)| e.health().is_none() && e.physics().is_some())
			.filter(|(_, e)| ctx.instances.get(e.instance()).is_some_and(|i| e.position().y < i.dimension_type.min_y as f64 - VOID_DEPTH))
			.map(|(id, _)| id)
			.collect();
		for id in lost {
			ctx.remove_entity(id);
		}
	}
}

fn damage(ctx: &mut GameContext, target: EntityRef, amount: f32, ty: DamageType) {
	ctx.damage(target, amount, DamageSource::new(ty));
}

fn alive(ctx: &GameContext, target: EntityRef) -> bool {
	ctx.health(target).is_some_and(|h| !h.is_dead())
}

fn tick_target(ctx: &mut GameContext, rules: &SurvivalPlugin, t: &Target) {
	let target = t.target;
	let mut state = attachments(ctx, target).and_then(|a| a.get::<EnvState>()).copied().unwrap_or_default();
	let Some(world) = ctx.instances.get(t.instance) else { return };
	let min_y = world.dimension_type.min_y as f64;
	let c = contacts(world, t);
	// The sky check costs more, so only a burning target does it.
	let in_rain = state.fire_ticks > 0 && is_in_rain(world, t.position, t.height);
	let moved = state.last_position.is_some_and(|last| (t.position.x - last.x).abs() >= 0.003 || (t.position.z - last.z).abs() >= 0.003);
	state.last_position = Some(t.position);

	if rules.void_damage && t.position.y < min_y - VOID_DEPTH {
		damage(ctx, target, 4.0, DamageType::OUT_OF_WORLD);
	}

	// The fall stops in water, on ladders and in cobwebs, and with slow falling.
	if rules.fall_damage && (c.water || c.stops_fall || effects::has_effect(ctx, target, EffectType::SLOW_FALLING)) {
		match target {
			EntityRef::Player(id) => {
				if let Some(p) = ctx.players.get_mut(id) {
					p.set_fall_distance(0.0);
				}
			}
			EntityRef::Entity(id) => {
				if let Some(physics) = ctx.entities.get_mut(id).and_then(|e| e.physics_mut()) {
					physics.set_fall_distance(0.0);
				}
			}
		}
	}

	if rules.fire_damage {
		let immune = is_fire_immune(t.entity_type);
		if c.water || in_rain || !t.takes_damage {
			state.fire_ticks = 0;
		}
		// Vanilla `PowderSnowBlock.entityInside`: the fire goes out, and a burning target melts
		// the powder snow.
		if let Some(pos) = c.powder_snow
			&& state.fire_ticks > 0
		{
			state.fire_ticks = 0;
			if let Some(world) = ctx.instances.get_mut(t.instance) {
				world.set_block(pos, 0);
			}
		}
		if immune {
			state.fire_ticks = (state.fire_ticks - 4).max(0);
		} else if state.fire_ticks > 0 {
			if state.fire_ticks % 20 == 0 && !c.lava {
				damage(ctx, target, 1.0, DamageType::ON_FIRE);
			}
			state.fire_ticks -= 1;
		}
		if c.lava && !immune && t.takes_damage {
			state.fire_ticks = state.fire_ticks.max(LAVA_FIRE_TICKS);
			damage(ctx, target, 4.0, DamageType::LAVA);
		}
		if c.fire > 0.0 && !c.water && !immune && t.takes_damage {
			state.fire_ticks = state.fire_ticks.max(FIRE_BLOCK_FIRE_TICKS);
			damage(ctx, target, c.fire, DamageType::IN_FIRE);
		}
		set_flag(ctx, target, EntityFlag::ON_FIRE, state.fire_ticks > 0 && !immune);
	}

	if rules.drowning && t.player {
		if c.eyes_in_water {
			let breathes = effects::has_effect(ctx, target, EffectType::WATER_BREATHING) || effects::has_effect(ctx, target, EffectType::CONDUIT_POWER);
			// Respiration: vanilla `decreaseAirSupply` with the oxygen bonus of the helmet.
			let respiration = armor(ctx, target, EquipmentSlot::Head).map_or(0, |helmet| enchantment::level(helmet, enchantment::RESPIRATION));
			let keeps_air = respiration > 0 && Random::from_counter().float() >= 1.0 / (respiration as f64 + 1.0);
			if !breathes && t.takes_damage && !keeps_air {
				state.air -= 1;
				if state.air <= -20 {
					state.air = 0;
					damage(ctx, target, 2.0, DamageType::DROWN);
				}
			}
		} else if state.air < MAX_AIR {
			state.air = (state.air + 4).min(MAX_AIR);
		}
		set_air(ctx, target, state.air);
	}

	if rules.suffocation && c.suffocating && alive(ctx, target) {
		damage(ctx, target, 1.0, DamageType::IN_WALL);
	}

	if rules.contact_damage {
		if c.cactus {
			damage(ctx, target, 1.0, DamageType::CACTUS);
		}
		let berry_safe = matches!(t.entity_type.name().trim_start_matches("minecraft:"), "fox" | "bee");
		if c.berry_bush && moved && !berry_safe {
			damage(ctx, target, 1.0, DamageType::SWEET_BERRY_BUSH);
		}
		let frost_walker = || armor(ctx, target, EquipmentSlot::Feet).is_some_and(|boots| enchantment::level(boots, enchantment::FROST_WALKER) > 0);
		if c.on_magma && !t.sneaking && !frost_walker() {
			damage(ctx, target, 1.0, DamageType::HOT_FLOOR);
		}
		if c.campfire > 0.0 {
			damage(ctx, target, c.campfire, DamageType::CAMPFIRE);
		}
	}

	if rules.freezing {
		let can_freeze = t.takes_damage && !is_freeze_immune(t.entity_type) && !wears_leather(ctx, target);
		let before = state.frozen_ticks;
		state.frozen_ticks = if c.powder_snow.is_some() && can_freeze {
			(state.frozen_ticks + 1).min(TICKS_TO_FREEZE)
		} else {
			(state.frozen_ticks - 2).max(0)
		};
		if state.frozen_ticks != before {
			set_frozen(ctx, target, state.frozen_ticks);
		}
		if ctx.tick.is_multiple_of(40) && state.frozen_ticks >= TICKS_TO_FREEZE && can_freeze {
			let amount = if freeze_hurts_extra(t.entity_type) {
				5.0
			} else {
				1.0
			};
			damage(ctx, target, amount, DamageType::FREEZE);
		}
	}

	// A target that died in this tick got a reset from the death listener: keep it.
	if alive(ctx, target)
		&& let Some(a) = attachments_mut(ctx, target)
	{
		a.insert(state);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::{default_state, with_property};

	#[test]
	fn water_blocks() {
		assert!(is_water(default_state("water").unwrap()));
		assert!(is_water(default_state("kelp").unwrap()));
		let slab = with_property(default_state("oak_slab").unwrap(), "waterlogged", "true").unwrap();
		assert!(is_water(slab));
		assert!(!is_water(default_state("stone").unwrap()));
		let water = default_state("water").unwrap();
		assert!((water_height(water, None) - 8.0 / 9.0).abs() < 1e-9);
		assert_eq!(water_height(water, Some(water)), 1.0);
	}

	#[test]
	fn suffocating_blocks() {
		assert!(suffocates(default_state("stone").unwrap()));
		assert!(suffocates(default_state("soul_sand").unwrap()));
		assert!(!suffocates(default_state("glass").unwrap()));
		assert!(!suffocates(default_state("oak_leaves").unwrap()));
		assert!(!suffocates(default_state("air").unwrap()));
		assert!(!suffocates(default_state("oak_slab").unwrap()));
	}
}
