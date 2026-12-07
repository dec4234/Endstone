//! Potions: the vanilla `minecraft:potion` registry, the effects of a potion item, and the
//! splash and the cloud of thrown potions.
//!
//! A potion item has the `potion_contents` component: a base potion (an ID in `POTIONS`) and
//! custom effects. `SurvivalPlugin` (with `eating`) lets players drink potions. `PvpPlugin`
//! throws splash and lingering potions: a splash potion gives its effects to the targets near
//! the impact, and a lingering potion makes an effect cloud (an `area_effect_cloud` entity).
//!
//! ```ignore
//! let healing = potion::potion_item("splash_potion", "strong_healing").unwrap();
//! for effect in potion::effects_of(&healing) { ... }
//! ```

use crate::effects::{self, Effect, EffectType};
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::meta::MetadataValue;
use scaffolding_core::event::ServerTick;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::effects::particle::Particle;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::{PotionContentsComponent, StructuredComponent};
use scaffolding_core::sandstone::protocol::packets::{Packet, WorldEventPacket};
use scaffolding_core::sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::{Position, WorldEventType};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{Entity, EntityId, EntityRef, EntityType, GameContext, InstanceId, ItemStack, Vec3};
use std::collections::HashMap;

/// The `minecraft:data_component_type` IDs of the potion components.
pub const POTION_CONTENTS_COMPONENT: i32 = 53;
pub const POTION_DURATION_SCALE_COMPONENT: i32 = 54;

/// The color of water (a potion with no effects).
pub const WATER_COLOR: u32 = 0x385DC6;

type E = EffectType;

/// One effect of a potion: the type, the duration in ticks and the amplifier.
pub type PotionEffect = (EffectType, i32, u8);

/// The vanilla potions in protocol ID order: the name and the effects.
pub const POTIONS: &[(&str, &[PotionEffect])] = &[
	("water", &[]),
	("mundane", &[]),
	("thick", &[]),
	("awkward", &[]),
	("night_vision", &[(E::NIGHT_VISION, 3600, 0)]),
	("long_night_vision", &[(E::NIGHT_VISION, 9600, 0)]),
	("invisibility", &[(E::INVISIBILITY, 3600, 0)]),
	("long_invisibility", &[(E::INVISIBILITY, 9600, 0)]),
	("leaping", &[(E::JUMP_BOOST, 3600, 0)]),
	("long_leaping", &[(E::JUMP_BOOST, 9600, 0)]),
	("strong_leaping", &[(E::JUMP_BOOST, 1800, 1)]),
	("fire_resistance", &[(E::FIRE_RESISTANCE, 3600, 0)]),
	("long_fire_resistance", &[(E::FIRE_RESISTANCE, 9600, 0)]),
	("swiftness", &[(E::SPEED, 3600, 0)]),
	("long_swiftness", &[(E::SPEED, 9600, 0)]),
	("strong_swiftness", &[(E::SPEED, 1800, 1)]),
	("slowness", &[(E::SLOWNESS, 1800, 0)]),
	("long_slowness", &[(E::SLOWNESS, 4800, 0)]),
	("strong_slowness", &[(E::SLOWNESS, 400, 3)]),
	("turtle_master", &[(E::SLOWNESS, 400, 3), (E::RESISTANCE, 400, 2)]),
	("long_turtle_master", &[(E::SLOWNESS, 800, 3), (E::RESISTANCE, 800, 2)]),
	("strong_turtle_master", &[(E::SLOWNESS, 400, 5), (E::RESISTANCE, 400, 3)]),
	("water_breathing", &[(E::WATER_BREATHING, 3600, 0)]),
	("long_water_breathing", &[(E::WATER_BREATHING, 9600, 0)]),
	("healing", &[(E::INSTANT_HEALTH, 1, 0)]),
	("strong_healing", &[(E::INSTANT_HEALTH, 1, 1)]),
	("harming", &[(E::INSTANT_DAMAGE, 1, 0)]),
	("strong_harming", &[(E::INSTANT_DAMAGE, 1, 1)]),
	("poison", &[(E::POISON, 900, 0)]),
	("long_poison", &[(E::POISON, 1800, 0)]),
	("strong_poison", &[(E::POISON, 432, 1)]),
	("regeneration", &[(E::REGENERATION, 900, 0)]),
	("long_regeneration", &[(E::REGENERATION, 1800, 0)]),
	("strong_regeneration", &[(E::REGENERATION, 450, 1)]),
	("strength", &[(E::STRENGTH, 3600, 0)]),
	("long_strength", &[(E::STRENGTH, 9600, 0)]),
	("strong_strength", &[(E::STRENGTH, 1800, 1)]),
	("weakness", &[(E::WEAKNESS, 1800, 0)]),
	("long_weakness", &[(E::WEAKNESS, 4800, 0)]),
	("luck", &[(E::LUCK, 6000, 0)]),
	("slow_falling", &[(E::SLOW_FALLING, 1800, 0)]),
	("long_slow_falling", &[(E::SLOW_FALLING, 4800, 0)]),
	("wind_charged", &[(E::WIND_CHARGED, 3600, 0)]),
	("weaving", &[(E::WEAVING, 3600, 0)]),
	("oozing", &[(E::OOZING, 3600, 0)]),
	("infested", &[(E::INFESTED, 3600, 0)]),
];

/// The protocol ID of a vanilla potion, for example `"strong_healing"` or
/// `"minecraft:swiftness"`.
pub fn potion_id(name: &str) -> Option<i32> {
	let name = name.strip_prefix("minecraft:").unwrap_or(name);
	POTIONS.iter().position(|(n, _)| *n == name).map(|i| i as i32)
}

/// The effects of a vanilla potion.
pub fn potion_effects(id: i32) -> Vec<Effect> {
	let Some((_, effects)) = usize::try_from(id).ok().and_then(|i| POTIONS.get(i)) else {
		return Vec::new();
	};
	effects.iter().map(|&(kind, duration, amplifier)| Effect::new(kind, duration, amplifier)).collect()
}

/// A potion item (`"potion"`, `"splash_potion"`, `"lingering_potion"` or `"tipped_arrow"`) with a
/// vanilla potion.
pub fn potion_item(item: &str, potion: &str) -> Option<ItemStack> {
	let id = potion_id(potion)?;
	Some(ItemStack::of(item)?.with_component(StructuredComponent::PotionContents(PotionContentsComponent {
		potion_id: PrefixedOptional::new(Some(VarInt(id))),
		custom_color: PrefixedOptional::new(None),
		custom_effects: Vec::new().into(),
		custom_name: String::new(),
	})))
}

/// The duration scale of an item: the `potion_duration_scale` component, or the vanilla default
/// (0.25 for lingering potions, 0.125 for tipped arrows, else 1).
pub fn duration_scale(stack: &ItemStack) -> f32 {
	if let Some(StructuredComponent::PotionDurationScale(scale)) = stack.component(POTION_DURATION_SCALE_COMPONENT) {
		return scale.max(0.0);
	}
	if stack.removed_components().contains(&POTION_DURATION_SCALE_COMPONENT) {
		return 1.0;
	}
	match stack.name() {
		"minecraft:lingering_potion" => 0.25,
		"minecraft:tipped_arrow" => 0.125,
		_ => 1.0,
	}
}

/// The effects of an item with the `potion_contents` component: the effects of the base potion
/// and the custom effects, with the duration scale of the item. An item with no component has
/// no effects (water).
pub fn effects_of(stack: &ItemStack) -> Vec<Effect> {
	let Some(StructuredComponent::PotionContents(contents)) = stack.component(POTION_CONTENTS_COMPONENT) else {
		return Vec::new();
	};
	let mut effects = contents.potion_id.value().map(|id| potion_effects(id.0)).unwrap_or_default();
	for custom in contents.custom_effects.slice() {
		let Some(kind) = EffectType::from_id(custom.type_id.0) else { continue };
		let d = &custom.detail;
		effects.push(
			Effect::new(kind, d.duration.0, d.amplifier.0.clamp(0, 255) as u8)
				.ambient(d.ambient)
				.with_particles(d.show_particles)
				.with_icon(d.show_icon),
		);
	}
	let scale = duration_scale(stack);
	effects.into_iter().map(|e| scaled(e, scale)).collect()
}

/// An effect with its duration times `scale` (vanilla `mapDuration`, rounded). An instant or an
/// infinite effect does not change.
fn scaled(mut effect: Effect, scale: f32) -> Effect {
	if !effect.kind.is_instant() && !effect.is_infinite() {
		effect.duration = (effect.duration as f32 * scale + 0.5) as i32;
	}
	effect
}

/// The color of a potion item: the custom color, else the vanilla mix of the effect colors
/// (weighted by the level), else the color of water.
pub fn color_of(stack: &ItemStack) -> u32 {
	if let Some(StructuredComponent::PotionContents(contents)) = stack.component(POTION_CONTENTS_COMPONENT)
		&& let Some(color) = contents.custom_color.value()
	{
		return *color as u32 & 0xFF_FFFF;
	}
	mix_colors(&effects_of(stack))
}

/// The vanilla mix of the colors of the effects with particles, weighted by the level.
pub fn mix_colors(effects: &[Effect]) -> u32 {
	let (mut r, mut g, mut b, mut total) = (0u32, 0u32, 0u32, 0u32);
	for effect in effects.iter().filter(|e| e.show_particles) {
		let color = effect.kind.color();
		let weight = effect.amplifier as u32 + 1;
		r += weight * ((color >> 16) & 0xFF);
		g += weight * ((color >> 8) & 0xFF);
		b += weight * (color & 0xFF);
		total += weight;
	}
	if total == 0 {
		return WATER_COLOR;
	}
	((r / total) << 16) | ((g / total) << 8) | (b / total)
}

/// A target that potions change: a living player in survival or adventure mode, or a living
/// entity, in `instance`.
fn living_targets(ctx: &GameContext, instance: InstanceId) -> Vec<(EntityRef, Vec3)> {
	let mut targets: Vec<(EntityRef, Vec3)> = ctx
		.players
		.in_instance(instance)
		.filter(|p| !p.is_dead() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure))
		.map(|p| (EntityRef::Player(p.id), p.position))
		.collect();
	targets.extend(
		ctx.entities
			.in_instance(instance)
			.filter(|(_, e)| e.health().is_some_and(|h| !h.is_dead()))
			.map(|(id, e)| (EntityRef::Entity(id), e.position())),
	);
	targets
}

/// Give one effect with the strength `scale` (0 to 1): an instant effect heals or damages less,
/// and another effect is shorter. Vanilla gives no effect of 20 ticks or less.
fn give_scaled(ctx: &mut GameContext, target: EntityRef, effect: Effect, scale: f64, source: Option<EntityRef>) {
	if effect.kind.is_instant() {
		let undead = effects::entity_type(ctx, target).is_some_and(effects::is_undead);
		let heals = (effect.kind == EffectType::INSTANT_HEALTH) != undead;
		let level = (1u32 << effect.amplifier.min(28)) as f64;
		if heals {
			ctx.heal(target, (4.0 * level * scale) as f32);
		} else {
			let damage = DamageSource::new(DamageType::INDIRECT_MAGIC);
			let damage = match source {
				Some(s) => DamageSource {
					attacker: Some(s),
					..damage
				},
				None => damage,
			};
			ctx.damage(target, (6.0 * level * scale) as f32, damage);
		}
		return;
	}
	let mut effect = effect;
	if !effect.is_infinite() {
		effect.duration = (scale * effect.duration as f64 + 0.5) as i32;
		if effect.duration <= 20 {
			return;
		}
	}
	effects::add_effect(ctx, target, effect);
}

fn world_event(ctx: &GameContext, instance: InstanceId, at: Vec3, event: WorldEventType, data: i32) {
	let packet = Packet::WorldEvent(WorldEventPacket::new(event, Position::new(at.x.floor() as i64, at.y.floor() as i64, at.z.floor() as i64), data, false));
	for p in ctx
		.players
		.in_instance(instance)
		.filter(|p| (p.position.x - at.x).powi(2) + (p.position.z - at.z).powi(2) <= 64.0_f64.powi(2))
	{
		p.connection.send(packet.clone());
	}
}

/// The splash of a splash potion at `impact` (vanilla `ThrownSplashPotion`): each target less
/// than 4 blocks away (in a box 8 wide and 4 high) gets the effects, weaker with the distance.
/// The target that the potion hit gets all of the effect. Water puts out fire. The viewers see
/// the splash particles in the color of the potion.
pub fn splash(ctx: &mut GameContext, instance: InstanceId, impact: Vec3, item: &ItemStack, hit: Option<EntityRef>, owner: Option<EntityRef>) {
	let effects = effects_of(item);
	let instant = effects.iter().any(|e| e.kind.is_instant());
	let event = if instant {
		WorldEventType::InstantSplashPotion
	} else {
		WorldEventType::SplashPotion
	};
	world_event(ctx, instance, impact, event, color_of(item) as i32);
	for (target, position) in living_targets(ctx, instance) {
		if (position.x - impact.x).abs() > 4.0 || (position.y - impact.y).abs() > 2.0 || (position.z - impact.z).abs() > 4.0 {
			continue;
		}
		// Vanilla measures from the impact to the middle of the bounding box.
		let height = if matches!(target, EntityRef::Player(_)) {
			1.8
		} else {
			ctx.entities.get(target.as_entity().unwrap()).map_or(0.0, |e| e.entity_type().size().1)
		};
		let middle = Vec3::new(position.x, position.y + height / 2.0, position.z);
		let distance_sq = (middle.x - impact.x).powi(2) + (middle.y - impact.y).powi(2) + (middle.z - impact.z).powi(2);
		if distance_sq >= 16.0 {
			continue;
		}
		if effects.is_empty() {
			crate::survival::environment::set_fire_ticks(ctx, target, 0);
			continue;
		}
		let scale = if Some(target) == hit {
			1.0
		} else {
			1.0 - distance_sq.sqrt() / 4.0
		};
		for effect in &effects {
			give_scaled(ctx, target, *effect, scale, owner);
		}
	}
}

/// The impact of a lingering potion: the splash particles, and an effect cloud (see
/// `spawn_cloud`). Water makes no cloud and puts out the fire of the targets near the impact.
pub fn linger(ctx: &mut GameContext, instance: InstanceId, impact: Vec3, item: &ItemStack, owner: Option<EntityRef>) {
	if effects_of(item).is_empty() {
		splash(ctx, instance, impact, item, None, owner);
		return;
	}
	world_event(ctx, instance, impact, WorldEventType::SplashPotion, color_of(item) as i32);
	spawn_cloud(ctx, instance, impact, item, owner);
}

/// The metadata indexes of an area effect cloud.
const CLOUD_RADIUS: u8 = 8;
const CLOUD_PARTICLE: u8 = 10;

/// An effect cloud of a lingering potion (an attachment of the `area_effect_cloud` entity).
#[derive(Debug, Clone)]
pub struct EffectCloud {
	pub effects: Vec<Effect>,
	pub owner: Option<EntityRef>,
	pub radius: f32,
	/// The radius change at each use (vanilla -0.5).
	pub radius_on_use: f32,
	/// The radius change in each tick (vanilla: the radius over the duration, so the cloud ends
	/// at the end of its time).
	pub radius_per_tick: f32,
	/// The tick when the cloud starts to give effects (vanilla: 10 ticks after the impact).
	pub start: u64,
	/// The tick when the cloud ends.
	pub end: u64,
	/// The tick when each target can get the effects again (vanilla: 20 ticks after a use).
	cooldowns: HashMap<EntityRef, u64>,
}

#[derive(Default)]
struct Clouds(Vec<EntityId>);

/// Make an effect cloud of a lingering potion at `impact` (vanilla `ThrownLingeringPotion`):
/// radius 3, 30 seconds. The effects have the duration scale of the item (a quarter for a
/// lingering potion).
pub fn spawn_cloud(ctx: &mut GameContext, instance: InstanceId, impact: Vec3, item: &ItemStack, owner: Option<EntityRef>) -> Option<EntityId> {
	let ty = EntityType::from_name("area_effect_cloud")?;
	let effects = effects_of(item);
	let color = color_of(item);
	let mut entity = Entity::new(ty, impact);
	let radius = 3.0;
	let duration = 600;
	entity.metadata_mut().set(CLOUD_RADIUS, MetadataValue::Float(radius));
	entity.metadata_mut().set(CLOUD_PARTICLE, MetadataValue::Particle(Particle::EntityEffect((0xFF00_0000 | color) as i32)));
	let id = ctx.spawn_entity(instance, entity)?;
	let tick = ctx.tick;
	ctx.entities.get_mut(id)?.attach(EffectCloud {
		effects,
		owner,
		radius,
		radius_on_use: -0.5,
		radius_per_tick: -radius / duration as f32,
		start: tick + 10,
		end: tick + 10 + duration,
		cooldowns: HashMap::new(),
	});
	if ctx.resources.get::<Clouds>().is_none() {
		ctx.resources.insert(Clouds::default());
		ctx.events.on(|ctx, _: &mut ServerTick| tick_clouds(ctx));
	}
	ctx.resources.get_mut::<Clouds>()?.0.push(id);
	Some(id)
}

fn tick_clouds(ctx: &mut GameContext) {
	let Some(clouds) = ctx.resources.get_mut::<Clouds>() else { return };
	let mut active = std::mem::take(&mut clouds.0);
	active.retain(|&id| tick_cloud(ctx, id));
	if let Some(clouds) = ctx.resources.get_mut::<Clouds>() {
		clouds.0.extend(active);
	}
}

/// One tick of a cloud. Returns false when the cloud is gone.
fn tick_cloud(ctx: &mut GameContext, id: EntityId) -> bool {
	let tick = ctx.tick;
	let Some(entity) = ctx.entities.get_mut(id) else { return false };
	let (instance, center) = (entity.instance(), entity.position());
	let Some(cloud) = entity.get_mut::<EffectCloud>() else { return false };
	if tick >= cloud.end || cloud.radius < 0.5 {
		ctx.remove_entity(id);
		return false;
	}
	if tick < cloud.start {
		return true;
	}
	cloud.radius += cloud.radius_per_tick;
	let radius = cloud.radius;
	entity.metadata_mut().set(CLOUD_RADIUS, MetadataValue::Float(radius));
	// Vanilla gives the effects every 5 ticks.
	if !(tick - 10).is_multiple_of(5) {
		return true;
	}
	let Some(cloud) = ctx.entities.get(id).and_then(|e| e.get::<EffectCloud>()).cloned() else {
		return false;
	};
	let targets: Vec<EntityRef> = living_targets(ctx, instance)
		.into_iter()
		.filter(|(target, pos)| {
			cloud.cooldowns.get(target).is_none_or(|until| tick >= *until)
				&& (pos.x - center.x).powi(2) + (pos.z - center.z).powi(2) <= (radius as f64).powi(2)
				&& pos.y >= center.y - 0.5
				&& pos.y <= center.y + 0.5 + 2.0
		})
		.map(|(target, _)| target)
		.collect();
	let mut used = 0;
	for target in targets {
		for effect in &cloud.effects {
			// Vanilla: an instant effect in a cloud is half as strong.
			let scale = if effect.kind.is_instant() {
				0.5
			} else {
				1.0
			};
			give_scaled(ctx, target, *effect, scale, cloud.owner);
		}
		used += 1;
		if let Some(c) = ctx.entities.get_mut(id).and_then(|e| e.get_mut::<EffectCloud>()) {
			c.cooldowns.insert(target, tick + 20);
		}
	}
	if let Some(c) = ctx.entities.get_mut(id).and_then(|e| e.get_mut::<EffectCloud>()) {
		c.radius += c.radius_on_use * used as f32;
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn registry_order() {
		assert_eq!(POTIONS.len(), 46);
		assert_eq!(potion_id("water"), Some(0));
		assert_eq!(potion_id("minecraft:strong_healing"), Some(25));
		assert_eq!(potion_id("infested"), Some(45));
		assert_eq!(potion_effects(19), vec![Effect::new(E::SLOWNESS, 400, 3), Effect::new(E::RESISTANCE, 400, 2)]);
	}

	#[test]
	fn item_effects_and_scale() {
		let potion = potion_item("potion", "swiftness").unwrap();
		assert_eq!(effects_of(&potion), vec![Effect::new(E::SPEED, 3600, 0)]);
		let lingering = potion_item("lingering_potion", "swiftness").unwrap();
		assert_eq!(effects_of(&lingering)[0].duration, 900);
		assert!(effects_of(&ItemStack::of("potion").unwrap()).is_empty());
		assert_eq!(color_of(&ItemStack::of("potion").unwrap()), WATER_COLOR);
		assert_eq!(color_of(&potion), E::SPEED.color());
	}
}
