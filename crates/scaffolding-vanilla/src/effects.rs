//! Status effects (potion effects): the data, the vanilla rules and the packets.
//!
//! The effects of a player or a living entity are in its attachments (`ActiveEffects`). Use the
//! functions of this module to change them: they send the changes to the client (the effect
//! icons and the HUD of a player) and apply the vanilla side effects (absorption, health boost).
//!
//! `SurvivalPlugin` (see `survival`) ticks the effects and applies the vanilla rules of the
//! effects that change damage and health:
//!
//! - regeneration, poison and wither: heal or damage at the vanilla interval;
//! - instant health and instant damage (inverted for undead mobs);
//! - resistance (less damage), fire resistance (no fire damage);
//! - strength and weakness (more or less melee damage);
//! - absorption and health boost (extra health), hunger and saturation (food);
//! - jump boost and slow falling (less fall damage, see `survival::fall`), water breathing (no
//!   drowning).
//!
//! The viewers see the effect particles (in the colors of the effects), an invisible target
//! (invisibility) and the outline of a glowing target (glowing). Speed and slowness change the
//! movement speed attribute of a player (see `attributes`) and the walk speed of a mob. Haste and
//! mining fatigue change the attack speed. The client of a player applies jump boost, slow
//! falling, levitation and the visual effects (night vision, blindness, darkness, nausea) itself.
//! Levitation and slow falling also move mobs with physics.
//!
//! ```ignore
//! effects::add_effect(ctx, player, Effect::new(EffectType::REGENERATION, 200, 1));
//! if effects::has_effect(ctx, player, EffectType::POISON) { ... }
//! ```

use crate::attributes::{self, Operation};
use scaffolding_core::entity::attribute;
use scaffolding_core::entity::damage::DamageType;
use scaffolding_core::entity::meta::{EntityFlag, MetadataValue, index};
use scaffolding_core::event::EntityDamage;
use scaffolding_core::sandstone::protocol::game::effects::particle::Particle;
use scaffolding_core::sandstone::protocol::packets::{EntityEffectPacket, Packet, RemoveEntityEffectPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{Attachments, Cancellable, EntityRef, EntityType, GameContext, InstanceId, Vec3};
use std::fmt::{Debug, Formatter};

/// An entry of the built-in `minecraft:mob_effect` registry. The value is the protocol ID.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct EffectType(i32);

/// The names of the vanilla effects, in protocol ID order.
const NAMES: &[&str] = &[
	"speed",
	"slowness",
	"haste",
	"mining_fatigue",
	"strength",
	"instant_health",
	"instant_damage",
	"jump_boost",
	"nausea",
	"regeneration",
	"resistance",
	"fire_resistance",
	"water_breathing",
	"invisibility",
	"blindness",
	"night_vision",
	"hunger",
	"weakness",
	"poison",
	"wither",
	"health_boost",
	"absorption",
	"saturation",
	"glowing",
	"levitation",
	"luck",
	"unluck",
	"slow_falling",
	"conduit_power",
	"dolphins_grace",
	"bad_omen",
	"hero_of_the_village",
	"darkness",
	"trial_omen",
	"raid_omen",
	"wind_charged",
	"weaving",
	"oozing",
	"infested",
	"breath_of_the_nautilus",
];

/// The particle colors of the vanilla effects (RGB), in protocol ID order.
const COLORS: [u32; 40] = [
	0x33EBFF, 0x8BAFE0, 0xD9C043, 0x4A4217, 0xFFC700, 0xF82423, 0xA9656A, 0xFDFF84, 0x551D4A, 0xCD5CAB, 0x9146F0, 0xFF9900, 0x98DAC0, 0xF6F6F6, 0x1F1F23, 0xC2FF66, 0x587653, 0x484D48, 0x87A363,
	0x736156, 0xF87D23, 0x2552A5, 0xF82423, 0x94A061, 0xCEFFFF, 0x59C106, 0xC0A44D, 0xF3CFB9, 0x1DC2D1, 0x88A3BE, 0x0B6138, 0x44FF44,
	// The color of breath of the nautilus is not from the vanilla data.
	0x292721, 0x16A6A6, 0xDE4058, 0xBDC9FF, 0x78695A, 0x99FFA3, 0x8C9B8C, 0x2F7FBF,
];

impl EffectType {
	pub const SPEED: EffectType = EffectType(0);
	pub const SLOWNESS: EffectType = EffectType(1);
	pub const HASTE: EffectType = EffectType(2);
	pub const MINING_FATIGUE: EffectType = EffectType(3);
	pub const STRENGTH: EffectType = EffectType(4);
	pub const INSTANT_HEALTH: EffectType = EffectType(5);
	pub const INSTANT_DAMAGE: EffectType = EffectType(6);
	pub const JUMP_BOOST: EffectType = EffectType(7);
	pub const NAUSEA: EffectType = EffectType(8);
	pub const REGENERATION: EffectType = EffectType(9);
	pub const RESISTANCE: EffectType = EffectType(10);
	pub const FIRE_RESISTANCE: EffectType = EffectType(11);
	pub const WATER_BREATHING: EffectType = EffectType(12);
	pub const INVISIBILITY: EffectType = EffectType(13);
	pub const BLINDNESS: EffectType = EffectType(14);
	pub const NIGHT_VISION: EffectType = EffectType(15);
	pub const HUNGER: EffectType = EffectType(16);
	pub const WEAKNESS: EffectType = EffectType(17);
	pub const POISON: EffectType = EffectType(18);
	pub const WITHER: EffectType = EffectType(19);
	pub const HEALTH_BOOST: EffectType = EffectType(20);
	pub const ABSORPTION: EffectType = EffectType(21);
	pub const SATURATION: EffectType = EffectType(22);
	pub const GLOWING: EffectType = EffectType(23);
	pub const LEVITATION: EffectType = EffectType(24);
	pub const LUCK: EffectType = EffectType(25);
	pub const UNLUCK: EffectType = EffectType(26);
	pub const SLOW_FALLING: EffectType = EffectType(27);
	pub const CONDUIT_POWER: EffectType = EffectType(28);
	pub const DOLPHINS_GRACE: EffectType = EffectType(29);
	pub const BAD_OMEN: EffectType = EffectType(30);
	pub const HERO_OF_THE_VILLAGE: EffectType = EffectType(31);
	pub const DARKNESS: EffectType = EffectType(32);
	pub const TRIAL_OMEN: EffectType = EffectType(33);
	pub const RAID_OMEN: EffectType = EffectType(34);
	pub const WIND_CHARGED: EffectType = EffectType(35);
	pub const WEAVING: EffectType = EffectType(36);
	pub const OOZING: EffectType = EffectType(37);
	pub const INFESTED: EffectType = EffectType(38);
	pub const BREATH_OF_THE_NAUTILUS: EffectType = EffectType(39);

	/// The vanilla effect with this name, for example `"minecraft:regeneration"` or `"speed"`.
	pub fn from_name(name: &str) -> Option<Self> {
		let name = name.strip_prefix("minecraft:").unwrap_or(name);
		NAMES.iter().position(|n| *n == name).map(|i| Self(i as i32))
	}

	/// The names of the vanilla effects with no namespace, in protocol ID order.
	pub fn names() -> &'static [&'static str] {
		NAMES
	}

	/// The effect with this protocol ID.
	pub fn from_id(id: i32) -> Option<Self> {
		usize::try_from(id).ok().filter(|i| *i < NAMES.len()).map(|_| Self(id))
	}

	pub fn id(self) -> i32 {
		self.0
	}

	/// The name with the namespace, for example `"minecraft:speed"`.
	pub fn name(self) -> String {
		format!("minecraft:{}", NAMES[self.0 as usize])
	}

	/// The particle color (RGB).
	pub fn color(self) -> u32 {
		COLORS[self.0 as usize]
	}

	/// True for the effects that act one time and are not kept (instant health, instant damage).
	pub fn is_instant(self) -> bool {
		self == Self::INSTANT_HEALTH || self == Self::INSTANT_DAMAGE
	}
}

impl Debug for EffectType {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		write!(f, "EffectType({})", NAMES[self.0 as usize])
	}
}

/// The duration of an effect that does not end.
pub const INFINITE: i32 = -1;

/// One status effect: the type, the level and the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
	pub kind: EffectType,
	/// The level minus 1: 0 is level I.
	pub amplifier: u8,
	/// The time that is left, in ticks, or `INFINITE`.
	pub duration: i32,
	/// From a beacon or a conduit: fewer particles, and the icon has a blue border.
	pub ambient: bool,
	pub show_particles: bool,
	/// Show the icon in the HUD and the inventory of a player.
	pub show_icon: bool,
}

impl Effect {
	/// An effect with particles and an icon.
	pub fn new(kind: EffectType, duration: i32, amplifier: u8) -> Self {
		Self {
			kind,
			amplifier,
			duration,
			ambient: false,
			show_particles: true,
			show_icon: true,
		}
	}

	pub fn ambient(mut self, ambient: bool) -> Self {
		self.ambient = ambient;
		self
	}

	pub fn with_particles(mut self, show: bool) -> Self {
		self.show_particles = show;
		self
	}

	pub fn with_icon(mut self, show: bool) -> Self {
		self.show_icon = show;
		self
	}

	pub fn is_infinite(&self) -> bool {
		self.duration == INFINITE
	}

	/// The vanilla rule for an effect of the same type that the target has: a higher level
	/// replaces it, and the same level with a longer time makes it longer.
	fn replaces(&self, old: &Effect) -> bool {
		if self.amplifier != old.amplifier {
			return self.amplifier > old.amplifier;
		}
		if old.is_infinite() {
			return false;
		}
		self.is_infinite() || self.duration > old.duration || self.ambient != old.ambient || self.show_particles != old.show_particles || self.show_icon != old.show_icon
	}

	fn packet_flags(&self) -> i8 {
		let mut flags = 0;
		if self.ambient {
			flags |= 0x01;
		}
		if self.show_particles {
			flags |= 0x02;
		}
		if self.show_icon {
			flags |= 0x04;
		}
		// The darkness effect fades in on the client.
		if self.kind == EffectType::DARKNESS {
			flags |= 0x08;
		}
		flags
	}
}

#[derive(Debug, Clone, Copy)]
struct Active {
	effect: Effect,
	/// The ticks from the start (for the interval of an infinite effect).
	age: u64,
}

/// The effects of a player or a living entity (an attachment). Change them with the functions of
/// this module.
#[derive(Debug, Default)]
pub struct ActiveEffects {
	effects: Vec<Active>,
	/// The max health that health boost added.
	health_boost: f32,
	/// The instance of the player when the client last got the effects. A transfer to another
	/// instance (a Respawn) removes the effects on the client, so they are sent again.
	client_instance: Option<InstanceId>,
	/// The walk speed of a mob with no speed and slowness.
	mob_speed: Option<f64>,
	/// The gravity of a mob with no levitation and slow falling.
	mob_gravity: Option<f64>,
}

impl ActiveEffects {
	pub fn get(&self, kind: EffectType) -> Option<Effect> {
		self.effects.iter().find(|a| a.effect.kind == kind).map(|a| a.effect)
	}

	pub fn iter(&self) -> impl Iterator<Item = Effect> + '_ {
		self.effects.iter().map(|a| a.effect)
	}

	pub fn is_empty(&self) -> bool {
		self.effects.is_empty()
	}
}

/// The attachments of a player or an entity.
pub(crate) fn attachments(ctx: &GameContext, target: EntityRef) -> Option<&Attachments> {
	match target {
		EntityRef::Player(id) => ctx.players.get(id).map(|p| p.attachments()),
		EntityRef::Entity(id) => ctx.entities.get(id).map(|e| e.attachments()),
	}
}

pub(crate) fn attachments_mut(ctx: &mut GameContext, target: EntityRef) -> Option<&mut Attachments> {
	match target {
		EntityRef::Player(id) => ctx.players.get_mut(id).map(|p| p.attachments_mut()),
		EntityRef::Entity(id) => ctx.entities.get_mut(id).map(|e| e.attachments_mut()),
	}
}

/// The entity type of a player or an entity.
pub(crate) fn entity_type(ctx: &GameContext, target: EntityRef) -> Option<EntityType> {
	match target {
		EntityRef::Player(id) => ctx.players.contains(id).then(EntityType::player),
		EntityRef::Entity(id) => ctx.entities.get(id).map(|e| e.entity_type()),
	}
}

/// True for the undead mobs: instant health damages them, instant damage heals them, and
/// regeneration and poison do nothing.
pub fn is_undead(entity_type: EntityType) -> bool {
	matches!(
		entity_type.name().trim_start_matches("minecraft:"),
		"zombie"
			| "husk"
			| "drowned"
			| "zombie_villager"
			| "zombified_piglin"
			| "zoglin"
			| "skeleton"
			| "stray"
			| "wither_skeleton"
			| "bogged"
			| "parched"
			| "phantom"
			| "wither"
			| "skeleton_horse"
			| "zombie_horse"
			| "zombie_nautilus"
			| "camel_husk"
	)
}

fn is_alive(ctx: &GameContext, target: EntityRef) -> bool {
	ctx.health(target).is_some_and(|h| !h.is_dead())
}

/// The effect of this type that the target has.
pub fn effect(ctx: &GameContext, target: impl Into<EntityRef>, kind: EffectType) -> Option<Effect> {
	attachments(ctx, target.into())?.get::<ActiveEffects>()?.get(kind)
}

pub fn has_effect(ctx: &GameContext, target: impl Into<EntityRef>, kind: EffectType) -> bool {
	effect(ctx, target, kind).is_some()
}

/// The amplifier (the level minus 1) of an effect of the target.
pub fn amplifier(ctx: &GameContext, target: impl Into<EntityRef>, kind: EffectType) -> Option<u8> {
	effect(ctx, target, kind).map(|e| e.amplifier)
}

/// All effects of the target.
pub fn effects(ctx: &GameContext, target: impl Into<EntityRef>) -> Vec<Effect> {
	attachments(ctx, target.into()).and_then(|a| a.get::<ActiveEffects>()).map(|e| e.iter().collect()).unwrap_or_default()
}

/// Give an effect to a player or a living entity, with the vanilla rules: an effect of the same
/// type stays if it has a higher level, or the same level and more time. An instant effect acts
/// now. Returns false if the target has no health, is dead, or kept its effect.
pub fn add_effect(ctx: &mut GameContext, target: impl Into<EntityRef>, effect: Effect) -> bool {
	let target = target.into();
	if !is_alive(ctx, target) || (effect.duration <= 0 && !effect.is_infinite() && !effect.kind.is_instant()) {
		return false;
	}
	if effect.kind.is_instant() {
		apply_instant(ctx, target, effect.kind, effect.amplifier);
		return true;
	}
	let instance = match target {
		EntityRef::Player(id) => ctx.players.get(id).map(|p| p.instance()),
		EntityRef::Entity(_) => None,
	};
	let Some(attachments) = attachments_mut(ctx, target) else { return false };
	let effects = attachments.get_or_insert_with(ActiveEffects::default);
	effects.client_instance = instance;
	match effects.effects.iter_mut().find(|a| a.effect.kind == effect.kind) {
		Some(old) if !effect.replaces(&old.effect) => return false,
		Some(old) => old.effect = effect,
		None => effects.effects.push(Active {
			effect,
			age: 0,
		}),
	}
	send_effect(ctx, target, &effect);
	on_change(ctx, target, effect.kind, Some(effect.amplifier));
	true
}

/// Remove an effect. Returns false if the target did not have it.
pub fn remove_effect(ctx: &mut GameContext, target: impl Into<EntityRef>, kind: EffectType) -> bool {
	let target = target.into();
	let Some(effects) = attachments_mut(ctx, target).and_then(|a| a.get_mut::<ActiveEffects>()) else {
		return false;
	};
	let before = effects.effects.len();
	effects.effects.retain(|a| a.effect.kind != kind);
	if effects.effects.len() == before {
		return false;
	}
	send_remove(ctx, target, kind);
	on_change(ctx, target, kind, None);
	true
}

/// Remove all effects (like milk). Returns the number of effects that were removed.
pub fn clear_effects(ctx: &mut GameContext, target: impl Into<EntityRef>) -> usize {
	let target = target.into();
	let kinds: Vec<EffectType> = effects(ctx, target).iter().map(|e| e.kind).collect();
	kinds.into_iter().filter(|kind| remove_effect(ctx, target, *kind)).count()
}

/// Remove all effects with no packets, for a dead player (the client makes a new player on
/// respawn). The side effects (absorption, health boost) are undone.
pub(crate) fn forget_effects(ctx: &mut GameContext, target: EntityRef) {
	let Some(effects) = attachments_mut(ctx, target).and_then(|a| a.remove::<ActiveEffects>()) else {
		return;
	};
	if effects.health_boost > 0.0
		&& let Some(health) = ctx.health_mut(target)
	{
		health.set_max(health.max() - effects.health_boost);
	}
	for kind in effects.iter().map(|e| e.kind).collect::<Vec<_>>() {
		update_modifiers(ctx, target, kind, None);
	}
	restore_mob(ctx, target, &effects);
	set_visuals(ctx, target, &[]);
	if effects.get(EffectType::INVISIBILITY).is_some() {
		set_flag(ctx, target, EntityFlag::INVISIBLE, false);
	}
	if effects.get(EffectType::GLOWING).is_some() {
		set_flag(ctx, target, EntityFlag::GLOWING, false);
	}
}

fn apply_instant(ctx: &mut GameContext, target: EntityRef, kind: EffectType, amplifier: u8) {
	let undead = entity_type(ctx, target).is_some_and(is_undead);
	let heals = (kind == EffectType::INSTANT_HEALTH) != undead;
	let level = 1u32 << amplifier.min(28);
	if heals {
		ctx.heal(target, (4 * level) as f32);
	} else {
		ctx.damage(target, (6 * level) as f32, scaffolding_core::entity::damage::DamageSource::new(DamageType::MAGIC));
	}
}

/// The vanilla side effects of a change of an effect: the particles and the flags that the
/// viewers see, the attribute modifiers, absorption and health boost.
fn on_change(ctx: &mut GameContext, target: EntityRef, kind: EffectType, amplifier: Option<u8>) {
	let all = effects(ctx, target);
	set_visuals(ctx, target, &all);
	if kind == EffectType::INVISIBILITY {
		set_flag(ctx, target, EntityFlag::INVISIBLE, amplifier.is_some());
	}
	if kind == EffectType::GLOWING {
		set_flag(ctx, target, EntityFlag::GLOWING, amplifier.is_some());
	}
	update_modifiers(ctx, target, kind, amplifier);
	if matches!(kind, EffectType::SPEED | EffectType::SLOWNESS) {
		update_mob_speed(ctx, target);
	}
	if amplifier.is_none() && matches!(kind, EffectType::LEVITATION | EffectType::SLOW_FALLING) {
		move_mob(ctx, target);
	}
	let level = amplifier.map_or(0.0, |a| a as f32 + 1.0);
	if kind == EffectType::ABSORPTION
		&& let Some(health) = ctx.health_mut(target)
	{
		// Vanilla raises the absorption to the new max, and a removal takes the absorption away.
		let absorption = if amplifier.is_some() {
			health.absorption().max(4.0 * level)
		} else {
			0.0
		};
		health.set_absorption(absorption);
	}
	if kind == EffectType::HEALTH_BOOST {
		let Some(old) = attachments(ctx, target).and_then(|a| a.get::<ActiveEffects>()).map(|e| e.health_boost) else {
			return;
		};
		let new = 4.0 * level;
		if let Some(health) = ctx.health_mut(target) {
			health.set_max(health.max() - old + new);
		}
		if let Some(effects) = attachments_mut(ctx, target).and_then(|a| a.get_mut::<ActiveEffects>()) {
			effects.health_boost = new;
		}
	}
}

fn metadata_mut(ctx: &mut GameContext, target: EntityRef) -> Option<&mut scaffolding_core::entity::meta::Metadata> {
	match target {
		EntityRef::Player(id) => ctx.players.get_mut(id).map(|p| p.metadata_mut()),
		EntityRef::Entity(id) => ctx.entities.get_mut(id).map(|e| e.metadata_mut()),
	}
}

fn set_flag(ctx: &mut GameContext, target: EntityRef, flag: EntityFlag, on: bool) {
	if let Some(m) = metadata_mut(ctx, target)
		&& m.has_flag(flag) != on
	{
		m.set_flag(flag, on);
	}
}

/// The particle of one effect: `entity_effect` in the color of the effect, more transparent if
/// the effect is ambient (vanilla alpha 0.15).
pub fn particle(effect: &Effect) -> Particle {
	let alpha: u32 = if effect.ambient {
		38
	} else {
		255
	};
	Particle::EntityEffect(((alpha << 24) | effect.kind.color()) as i32)
}

/// The vanilla effect particles for the viewers: one colored particle for each effect with
/// particles, and the ambient flag if all of them are ambient (from a beacon or a conduit).
fn set_visuals(ctx: &mut GameContext, target: EntityRef, effects: &[Effect]) {
	let visible: Vec<&Effect> = effects.iter().filter(|e| e.show_particles).collect();
	let particles: Vec<Particle> = visible.iter().map(|e| particle(e)).collect();
	let ambient = !visible.is_empty() && visible.iter().all(|e| e.ambient);
	let Some(m) = metadata_mut(ctx, target) else { return };
	if particles.is_empty() && m.get(index::EFFECT_PARTICLES).is_none() {
		return;
	}
	m.set(index::EFFECT_PARTICLES, MetadataValue::Particles(particles.into()));
	m.set(index::EFFECT_AMBIENT, MetadataValue::Boolean(ambient));
}

/// The vanilla attribute modifier of an effect: the attribute and the amount for each level
/// (all are `AddMultipliedTotal`). Only the modifiers that the client needs: the movement
/// speed and the attack speed.
fn modifier(kind: EffectType) -> Option<(i32, f64)> {
	Some(match kind {
		EffectType::SPEED => (attribute::MOVEMENT_SPEED, 0.2),
		EffectType::SLOWNESS => (attribute::MOVEMENT_SPEED, -0.15),
		EffectType::HASTE => (attribute::ATTACK_SPEED, 0.1),
		EffectType::MINING_FATIGUE => (attribute::ATTACK_SPEED, -0.1),
		_ => return None,
	})
}

fn modifier_id(kind: EffectType) -> String {
	format!("minecraft:effect.{}", NAMES[kind.0 as usize])
}

fn update_modifiers(ctx: &mut GameContext, target: EntityRef, kind: EffectType, amplifier: Option<u8>) {
	let (EntityRef::Player(player), Some((id, amount))) = (target, modifier(kind)) else { return };
	match amplifier {
		Some(a) => attributes::set_modifier(ctx, player, id, &modifier_id(kind), amount * (a as f64 + 1.0), Operation::AddMultipliedTotal),
		None => {
			attributes::remove_modifier(ctx, player, id, &modifier_id(kind));
		}
	}
}

/// Speed and slowness change the walk speed of a mob (the vanilla movement speed modifiers).
fn update_mob_speed(ctx: &mut GameContext, target: EntityRef) {
	let EntityRef::Entity(id) = target else { return };
	let level = |kind| amplifier(ctx, target, kind).map_or(0.0, |a| a as f64 + 1.0);
	let factor = (1.0 + 0.2 * level(EffectType::SPEED)) * (1.0 - 0.15 * level(EffectType::SLOWNESS)).max(0.0);
	let Some(entity) = ctx.entities.get_mut(id) else { return };
	let saved = entity.get::<ActiveEffects>().and_then(|e| e.mob_speed);
	let Some(ai) = entity.ai_mut() else { return };
	let base = saved.unwrap_or(ai.mob.movement_speed);
	ai.mob.movement_speed = base * factor;
	let changed = factor != 1.0;
	if let Some(effects) = entity.get_mut::<ActiveEffects>() {
		effects.mob_speed = changed.then_some(base);
	}
}

/// Put back the walk speed and the gravity of a mob that lost all effects.
fn restore_mob(ctx: &mut GameContext, target: EntityRef, effects: &ActiveEffects) {
	let EntityRef::Entity(id) = target else { return };
	let Some(entity) = ctx.entities.get_mut(id) else { return };
	if let Some(speed) = effects.mob_speed
		&& let Some(ai) = entity.ai_mut()
	{
		ai.mob.movement_speed = speed;
	}
	if let Some(gravity) = effects.mob_gravity
		&& let Some(physics) = entity.physics_mut()
	{
		physics.gravity = gravity;
	}
}

/// Levitation and slow falling move a mob with physics (the client moves a player).
fn move_mob(ctx: &mut GameContext, target: EntityRef) {
	let EntityRef::Entity(id) = target else { return };
	let levitation = amplifier(ctx, target, EffectType::LEVITATION);
	let slow_falling = has_effect(ctx, target, EffectType::SLOW_FALLING);
	let Some(entity) = ctx.entities.get_mut(id) else { return };
	let Some(saved) = entity.get::<ActiveEffects>().map(|e| e.mob_gravity) else { return };
	let Some(base) = saved.or_else(|| entity.physics().map(|p| p.gravity)) else { return };
	let velocity = entity.velocity();
	let gravity = if let Some(a) = levitation {
		// Vanilla: the vertical speed moves 20% of the way to 0.05 for each level.
		let target_speed = 0.05 * (a as f64 + 1.0);
		entity.set_velocity(Vec3::new(velocity.x, velocity.y + (target_speed - velocity.y) * 0.2, velocity.z));
		0.0
	} else if slow_falling && velocity.y <= 0.0 {
		base.min(0.01)
	} else {
		base
	};
	if let Some(physics) = entity.physics_mut() {
		physics.gravity = gravity;
	}
	if let Some(effects) = entity.get_mut::<ActiveEffects>() {
		effects.mob_gravity = (gravity != base).then_some(base);
	}
}

fn send_effect(ctx: &GameContext, target: EntityRef, effect: &Effect) {
	let EntityRef::Player(id) = target else { return };
	let Some(p) = ctx.players.get(id) else { return };
	p.connection.send(Packet::EntityEffect(EntityEffectPacket::new(
		VarInt(p.entity_id()),
		VarInt(effect.kind.id()),
		effect.amplifier.min(127) as i8,
		VarInt(effect.duration),
		effect.packet_flags(),
	)));
}

fn send_remove(ctx: &GameContext, target: EntityRef, kind: EffectType) {
	let EntityRef::Player(id) = target else { return };
	let Some(p) = ctx.players.get(id) else { return };
	p.connection.send(Packet::RemoveEntityEffect(RemoveEntityEffectPacket::new(VarInt(p.entity_id()), VarInt(kind.id()))));
}

/// The vanilla `shouldApplyEffectTickThisTick` of the effects that act at an interval.
fn acts_this_tick(effect: &Effect, age: u64) -> bool {
	let base = match effect.kind {
		EffectType::REGENERATION => 50,
		EffectType::POISON => 25,
		EffectType::WITHER => 40,
		EffectType::HUNGER | EffectType::SATURATION => return true,
		_ => return false,
	};
	let interval = base >> effect.amplifier.min(31);
	if interval == 0 {
		return true;
	}
	if effect.is_infinite() {
		age.is_multiple_of(interval as u64)
	} else {
		effect.duration % interval == 0
	}
}

/// One tick of the effects of all players and living entities: the effects act, the time goes
/// down, and the effects that end are removed.
pub(crate) fn tick_effects(ctx: &mut GameContext) {
	let mut targets: Vec<EntityRef> = ctx
		.players
		.iter()
		.filter(|(_, p)| p.get::<ActiveEffects>().is_some_and(|e| !e.is_empty()))
		.map(|(id, _)| EntityRef::Player(id))
		.collect();
	targets.extend(
		ctx.entities
			.iter()
			.filter(|(_, e)| e.get::<ActiveEffects>().is_some_and(|e| !e.is_empty()))
			.map(|(id, _)| EntityRef::Entity(id)),
	);
	for target in targets {
		tick_target(ctx, target);
	}
}

fn tick_target(ctx: &mut GameContext, target: EntityRef) {
	if !is_alive(ctx, target) {
		return;
	}
	resend_after_respawn(ctx, target);
	let active: Vec<Active> = attachments(ctx, target).and_then(|a| a.get::<ActiveEffects>()).map(|e| e.effects.clone()).unwrap_or_default();
	let undead = entity_type(ctx, target).is_some_and(is_undead);
	for a in &active {
		if is_alive(ctx, target) && acts_this_tick(&a.effect, a.age) {
			act(ctx, target, &a.effect, undead);
		}
	}
	let Some(effects) = attachments_mut(ctx, target).and_then(|a| a.get_mut::<ActiveEffects>()) else {
		return;
	};
	let mut ended = Vec::new();
	for a in &mut effects.effects {
		a.age += 1;
		if !a.effect.is_infinite() {
			a.effect.duration -= 1;
			if a.effect.duration <= 0 {
				ended.push(a.effect.kind);
			}
		}
	}
	for kind in ended {
		remove_effect(ctx, target, kind);
	}
	move_mob(ctx, target);
}

/// After a Respawn to a new dimension, the client has no effects: send them again.
fn resend_after_respawn(ctx: &mut GameContext, target: EntityRef) {
	let EntityRef::Player(id) = target else { return };
	let Some(instance) = ctx.players.get(id).map(|p| p.instance()) else { return };
	let Some(effects) = attachments_mut(ctx, target).and_then(|a| a.get_mut::<ActiveEffects>()) else {
		return;
	};
	if effects.client_instance == Some(instance) {
		return;
	}
	effects.client_instance = Some(instance);
	for effect in effects.iter().collect::<Vec<_>>() {
		send_effect(ctx, target, &effect);
	}
}

fn act(ctx: &mut GameContext, target: EntityRef, effect: &Effect, undead: bool) {
	let level = effect.amplifier as f32 + 1.0;
	match effect.kind {
		EffectType::REGENERATION if !undead => {
			if ctx.health(target).is_some_and(|h| h.current() < h.max()) {
				ctx.heal(target, 1.0);
			}
		}
		EffectType::POISON if !undead => {
			if ctx.health(target).is_some_and(|h| h.current() > 1.0) {
				ctx.damage(target, 1.0, scaffolding_core::entity::damage::DamageSource::new(DamageType::MAGIC));
			}
		}
		EffectType::WITHER => {
			ctx.damage(target, 1.0, scaffolding_core::entity::damage::DamageSource::new(DamageType::WITHER));
		}
		EffectType::HUNGER => {
			if let EntityRef::Player(id) = target {
				crate::survival::hunger::add_exhaustion(ctx, id, 0.005 * level);
			}
		}
		EffectType::SATURATION => {
			if let EntityRef::Player(id) = target {
				crate::survival::hunger::eat(ctx, id, level as i32, 2.0 * level);
			}
		}
		_ => {}
	}
}

/// The melee damage types that strength and weakness change.
fn is_melee(ty: DamageType) -> bool {
	ty == DamageType::PLAYER_ATTACK || ty == DamageType::MOB_ATTACK || ty == DamageType::MOB_ATTACK_NO_AGGRO
}

/// The damage rules of the effects:
///
/// - `LOWEST`: fire resistance cancels fire damage; strength and weakness change melee damage
///   (vanilla changes the attack damage attribute, before all other rules).
/// - `HIGH`: resistance takes 20% for each level (after armor in vanilla, so after the armor
///   listeners at `NORMAL`).
pub(crate) fn listen(ctx: &mut GameContext) {
	ctx.events.listen::<EntityDamage>().priority(scaffolding_core::Priority::LOWEST).handle(|ctx, e| {
		if e.source.damage_type.is_in_tag("minecraft:is_fire") && has_effect(ctx, e.target, EffectType::FIRE_RESISTANCE) {
			e.cancel();
			return;
		}
		if !is_melee(e.source.damage_type) || e.source.attacker.is_none() || e.source.attacker != e.source.direct {
			return;
		}
		let attacker = e.source.attacker.expect("checked");
		if let Some(a) = amplifier(ctx, attacker, EffectType::STRENGTH) {
			e.amount += 3.0 * (a as f32 + 1.0);
		}
		if let Some(a) = amplifier(ctx, attacker, EffectType::WEAKNESS) {
			e.amount = (e.amount - 4.0 * (a as f32 + 1.0)).max(0.0);
		}
	});
	ctx.events.listen::<EntityDamage>().priority(scaffolding_core::Priority::HIGH).ignore_cancelled().handle(|ctx, e| {
		if e.source.damage_type.is_in_tag("minecraft:bypasses_resistance") {
			return;
		}
		if let Some(a) = amplifier(ctx, e.target, EffectType::RESISTANCE) {
			let reduction = ((a as f32 + 1.0) * 5.0).min(25.0);
			e.amount = (e.amount * (25.0 - reduction) / 25.0).max(0.0);
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_and_ids() {
		assert_eq!(EffectType::from_name("minecraft:regeneration"), Some(EffectType::REGENERATION));
		assert_eq!(EffectType::from_name("infested"), Some(EffectType::INFESTED));
		assert_eq!(EffectType::STRENGTH.name(), "minecraft:strength");
		assert_eq!(EffectType::from_id(39), Some(EffectType::BREATH_OF_THE_NAUTILUS));
		assert_eq!(EffectType::from_id(40), None);
		assert!(EffectType::INSTANT_DAMAGE.is_instant());
	}

	#[test]
	fn vanilla_replace_rules() {
		let old = Effect::new(EffectType::SPEED, 100, 1);
		assert!(Effect::new(EffectType::SPEED, 10, 2).replaces(&old), "a higher level");
		assert!(!Effect::new(EffectType::SPEED, 1000, 0).replaces(&old), "a lower level");
		assert!(Effect::new(EffectType::SPEED, 200, 1).replaces(&old), "more time");
		assert!(!Effect::new(EffectType::SPEED, 50, 1).replaces(&old));
		assert!(Effect::new(EffectType::SPEED, INFINITE, 1).replaces(&old));
	}

	#[test]
	fn intervals() {
		let regen = |duration, amplifier| acts_this_tick(&Effect::new(EffectType::REGENERATION, duration, amplifier), 0);
		assert!(regen(100, 0) && !regen(99, 0));
		assert!(regen(75, 1), "level II: every 25 ticks");
		assert!(regen(13, 6), "50 >> 6 is 0: every tick");
		let poison = Effect::new(EffectType::POISON, INFINITE, 0);
		assert!(acts_this_tick(&poison, 50) && !acts_this_tick(&poison, 51));
		assert!(!acts_this_tick(&Effect::new(EffectType::SPEED, 100, 0), 0));
	}
}
