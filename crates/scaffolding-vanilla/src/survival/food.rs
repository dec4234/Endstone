//! Eating and drinking: the item use time, the food values, the effects of the food, and the
//! item that stays after it (a bowl, a bottle, a bucket).
//!
//! A right click with a food item starts an item use (`GameContext::start_using_item`) if the
//! player can eat: the food is not full, the food can always be eaten (golden apples), or the
//! player is in creative mode. After the use time (vanilla: 32 ticks, 16 for dried kelp, 40 for
//! honey bottles), the player gets the food, and the stack loses one item (not in creative mode).
//! A release of the use key, a new held item, or a death stops it.
//!
//! The values come from the `food` and `consumable` components of a stack, if it has them (custom
//! foods), else from the vanilla table (`vanilla_consumable`).
//!
//! Potions give the effects of their `potion_contents` component (see `potion`). Chorus fruit
//! teleports the player to a random safe place up to 8 blocks away, and then the player cannot
//! eat chorus fruit for 1 second. The `on_consume_effects` of a `consumable` component replace
//! the vanilla effects of the item.
//!
//! Not done yet: the suspicious stew effects, and the sounds of the server (the client plays the
//! eat sounds).

use crate::effects::{self, Effect, EffectType};
use crate::survival::hunger;
use scaffolding_core::entity::Aabb;
use scaffolding_core::entity::ai::Random;
use scaffolding_core::event::ItemUse;
use scaffolding_core::instance::block::block_name;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::StructuredComponent;
use scaffolding_core::sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::sandstone::protocol::packets::packet_parts::effects::ConsumeEffect;
use scaffolding_core::sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use scaffolding_core::sandstone::protocol::packets::{EntityEventPacket, Packet, SetCooldownPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::internal_types::Identifier;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, GameContext, Hand, ItemStack, PlayerId, Priority, Vec3};
use std::str::FromStr;

/// The `minecraft:data_component_type` IDs of the food components.
const FOOD_COMPONENT: i32 = 23;
const CONSUMABLE_COMPONENT: i32 = 24;

/// The vanilla use time of food and drinks (1.6 seconds).
pub const DEFAULT_CONSUME_TICKS: u64 = 32;

/// What an item does when a player eats or drinks it.
#[derive(Debug, Clone, PartialEq)]
pub struct Consumable {
	/// The food and the saturation that the item gives. `None` for a drink with no food (milk).
	pub food: Option<(i32, f32)>,
	/// The player can eat it with full food (golden apples, chorus fruit, suspicious stew).
	pub can_always_eat: bool,
	/// The use time in ticks.
	pub consume_ticks: u64,
	/// The effects, each with the chance (0 to 1) that the player gets it.
	pub effects: Vec<(Effect, f32)>,
	/// The effects that the item removes (honey removes poison).
	pub cures: Vec<EffectType>,
	/// The item removes all effects (milk).
	pub clears_effects: bool,
	/// The item that stays after the use, for example `"bowl"`.
	pub remainder: Option<&'static str>,
	/// Teleport the player to a random safe place in a cube of this size (chorus fruit: 16).
	pub teleport: Option<f32>,
}

impl Consumable {
	fn food(nutrition: i32, saturation: f32) -> Self {
		Self {
			food: Some((nutrition, saturation)),
			can_always_eat: false,
			consume_ticks: DEFAULT_CONSUME_TICKS,
			effects: Vec::new(),
			cures: Vec::new(),
			clears_effects: false,
			remainder: None,
			teleport: None,
		}
	}

	fn always(mut self) -> Self {
		self.can_always_eat = true;
		self
	}

	fn ticks(mut self, ticks: u64) -> Self {
		self.consume_ticks = ticks;
		self
	}

	fn effect(mut self, kind: EffectType, duration: i32, amplifier: u8, chance: f32) -> Self {
		self.effects.push((Effect::new(kind, duration, amplifier), chance));
		self
	}

	fn remainder(mut self, item: &'static str) -> Self {
		self.remainder = Some(item);
		self
	}
}

/// The vanilla food values. The saturation is the value that the food adds (vanilla
/// `nutrition * saturation_modifier * 2`).
pub fn vanilla_consumable(item: &str) -> Option<Consumable> {
	use EffectType as E;
	let f = Consumable::food;
	let c = match item.trim_start_matches("minecraft:") {
		"apple" => f(4, 2.4),
		"baked_potato" => f(5, 6.0),
		"beef" => f(3, 1.8),
		"beetroot" => f(1, 1.2),
		"beetroot_soup" => f(6, 7.2).remainder("bowl"),
		"bread" => f(5, 6.0),
		"carrot" => f(3, 3.6),
		"chicken" => f(2, 1.2).effect(E::HUNGER, 600, 0, 0.3),
		"chorus_fruit" => Consumable {
			teleport: Some(16.0),
			..f(4, 2.4).always()
		},
		"cod" => f(2, 0.4),
		"cooked_beef" => f(8, 12.8),
		"cooked_chicken" => f(6, 7.2),
		"cooked_cod" => f(5, 6.0),
		"cooked_mutton" => f(6, 9.6),
		"cooked_porkchop" => f(8, 12.8),
		"cooked_rabbit" => f(5, 6.0),
		"cooked_salmon" => f(6, 9.6),
		"cookie" => f(2, 0.4),
		"dried_kelp" => f(1, 0.6).ticks(16),
		"enchanted_golden_apple" => f(4, 9.6)
			.always()
			.effect(E::REGENERATION, 400, 1, 1.0)
			.effect(E::RESISTANCE, 6000, 0, 1.0)
			.effect(E::FIRE_RESISTANCE, 6000, 0, 1.0)
			.effect(E::ABSORPTION, 2400, 3, 1.0),
		"glow_berries" => f(2, 0.4),
		"golden_apple" => f(4, 9.6).always().effect(E::REGENERATION, 100, 1, 1.0).effect(E::ABSORPTION, 2400, 0, 1.0),
		"golden_carrot" => f(6, 14.4),
		"honey_bottle" => Consumable {
			cures: vec![E::POISON],
			..f(6, 1.2).ticks(40).remainder("glass_bottle")
		},
		"melon_slice" => f(2, 1.2),
		"mushroom_stew" => f(6, 7.2).remainder("bowl"),
		"mutton" => f(2, 1.2),
		"poisonous_potato" => f(2, 1.2).effect(E::POISON, 100, 0, 0.6),
		"porkchop" => f(3, 1.8),
		"potato" => f(1, 0.6),
		"pufferfish" => f(1, 0.2).effect(E::POISON, 1200, 1, 1.0).effect(E::HUNGER, 300, 2, 1.0).effect(E::NAUSEA, 300, 0, 1.0),
		"pumpkin_pie" => f(8, 4.8),
		"rabbit" => f(3, 1.8),
		"rabbit_stew" => f(10, 12.0).remainder("bowl"),
		"rotten_flesh" => f(4, 0.8).effect(E::HUNGER, 600, 0, 0.8),
		"salmon" => f(2, 0.4),
		"spider_eye" => f(2, 3.2).effect(E::POISON, 100, 0, 1.0),
		"suspicious_stew" => f(6, 7.2).always().remainder("bowl"),
		"sweet_berries" => f(2, 0.4),
		"tropical_fish" => f(1, 0.2),
		"potion" => Consumable {
			food: None,
			can_always_eat: true,
			..f(0, 0.0).remainder("glass_bottle")
		},
		"milk_bucket" => Consumable {
			food: None,
			clears_effects: true,
			..f(0, 0.0).remainder("bucket")
		},
		_ => return None,
	};
	Some(c)
}

/// What a stack does when a player eats or drinks it: the vanilla values, changed by the `food`
/// and `consumable` components of the stack. `None` if the stack is not food or a drink.
pub fn consumable(stack: &ItemStack) -> Option<Consumable> {
	if stack.removed_components().contains(&CONSUMABLE_COMPONENT) {
		return None;
	}
	let mut c = vanilla_consumable(stack.name());
	if stack.removed_components().contains(&FOOD_COMPONENT)
		&& let Some(c) = &mut c
	{
		c.food = None;
		c.can_always_eat = true;
	}
	if let Some(StructuredComponent::Food(food)) = stack.component(FOOD_COMPONENT) {
		let c = c.get_or_insert_with(|| Consumable::food(0, 0.0));
		c.food = Some((food.nutrition.0, food.saturation));
		c.can_always_eat = food.can_always_eat;
	}
	if let Some(c) = &mut c
		&& stack.name() == "minecraft:potion"
	{
		c.effects = crate::potion::effects_of(stack).into_iter().map(|e| (e, 1.0)).collect();
	}
	if let Some(StructuredComponent::Consumable(consumable)) = stack.component(CONSUMABLE_COMPONENT) {
		let c = c.get_or_insert_with(|| Consumable {
			food: None,
			can_always_eat: true,
			..Consumable::food(0, 0.0)
		});
		c.consume_ticks = (consumable.consume_seconds.max(0.0) * 20.0).round() as u64;
		if !consumable.effects.slice().is_empty() {
			apply_consume_effects(c, consumable.effects.slice());
		}
	}
	// Vanilla eats only an item with a `consumable` component. The vanilla foods have it by
	// default; another item needs it in its patch.
	let vanilla = vanilla_consumable(stack.name()).is_some();
	c.filter(|_| vanilla || stack.component(CONSUMABLE_COMPONENT).is_some())
}

/// The `on_consume_effects` of a `consumable` component replace the vanilla effects. A
/// removal by tag is not supported.
fn apply_consume_effects(c: &mut Consumable, list: &[ConsumeEffect]) {
	c.effects.clear();
	c.cures.clear();
	c.clears_effects = false;
	c.teleport = None;
	for effect in list {
		match effect {
			ConsumeEffect::ApplyEffects(effects, chance) => {
				for e in effects.slice() {
					let Some(kind) = EffectType::from_id(e.type_id.0) else { continue };
					let d = &e.detail;
					let effect = Effect::new(kind, d.duration.0, d.amplifier.0.clamp(0, 255) as u8)
						.ambient(d.ambient)
						.with_particles(d.show_particles)
						.with_icon(d.show_icon);
					c.effects.push((effect, *chance));
				}
			}
			ConsumeEffect::RemoveEffects(set) => {
				c.cures.extend(set.ids.iter().flatten().filter_map(|id| EffectType::from_id(id.0)));
			}
			ConsumeEffect::ClearAllEffects => c.clears_effects = true,
			ConsumeEffect::TeleportRandomly(diameter) => c.teleport = Some(*diameter),
			ConsumeEffect::PlaySound(_) => {}
		}
	}
}

/// The tick when a player can eat chorus fruit again (an attachment).
struct ChorusCooldown(u64);

/// The vanilla cooldown of chorus fruit after a teleport (1 second).
pub const CHORUS_COOLDOWN_TICKS: u64 = 20;

/// Teleport a player to a random safe place in a cube of size `diameter` around it (vanilla
/// `TeleportRandomlyConsumeEffect`): 16 tries, each goes down to the ground and needs space for
/// the player and no liquid. Returns false if no try found a place.
pub fn teleport_randomly(ctx: &mut GameContext, id: PlayerId, diameter: f32) -> bool {
	let Some(p) = ctx.players.get(id) else { return false };
	let Some(world) = ctx.instances.get(p.instance()) else { return false };
	let (min_y, max_y) = (world.dimension_type.min_y, world.dimension_type.min_y + world.dimension_type.height - 1);
	let start = p.position;
	let diameter = diameter.max(1.0) as f64;
	let mut random = Random::from_counter();
	let mut found = None;
	for _ in 0..16 {
		let x = start.x + (random.float() - 0.5) * diameter;
		let y = (start.y + (random.below(diameter as u32) as f64 - diameter / 2.0)).clamp(min_y as f64, max_y as f64);
		let z = start.z + (random.float() - 0.5) * diameter;
		if let Some(position) = safe_place(world, x, y, z) {
			found = Some(position);
			break;
		}
	}
	let Some(position) = found else { return false };
	ctx.dismount(id);
	let Some(p) = ctx.players.get_mut(id) else { return false };
	p.teleport(position, p.yaw, p.pitch);
	p.set_fall_distance(0.0);
	true
}

/// The vanilla `randomTeleport`: go down to a block with collision, then check the space of a
/// player there.
fn safe_place(world: &scaffolding_core::Instance, x: f64, y: f64, z: f64) -> Option<Vec3> {
	let min_y = world.dimension_type.min_y;
	let (bx, bz) = (x.floor() as i32, z.floor() as i32);
	let mut by = y.floor() as i32;
	let solid = |pos: BlockPos| world.get_block(pos).and_then(collision_shape).is_some_and(|s| !s.is_empty());
	while by > min_y && !solid(BlockPos::new(bx, by - 1, bz)) {
		by -= 1;
	}
	if !solid(BlockPos::new(bx, by - 1, bz)) {
		return None;
	}
	let position = Vec3::new(x, by as f64, z);
	let body = Aabb::of_entity(position, 0.6, 1.8);
	for cx in body.min.x.floor() as i32..=body.max.x.floor() as i32 {
		for cy in body.min.y.floor() as i32..=body.max.y.floor() as i32 {
			for cz in body.min.z.floor() as i32..=body.max.z.floor() as i32 {
				let Some(state) = world.get_block(BlockPos::new(cx, cy, cz)) else { return None };
				if crate::survival::environment::is_water(state) || block_name(state) == Some("minecraft:lava") {
					return None;
				}
				let offset = Vec3::new(cx as f64, cy as f64, cz as f64);
				let blocked = collision_shape(state)
					.unwrap_or(&[])
					.iter()
					.any(|&[x0, y0, z0, x1, y1, z1]| Aabb::new(Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1)).offset(offset).intersects(&body));
				if blocked {
					return None;
				}
			}
		}
	}
	Some(position)
}

/// A player eats or drinks (an attachment).
#[derive(Debug, Clone)]
pub struct Eating {
	pub hand: Hand,
	/// The tick when the use started.
	pub start: u64,
	/// The tick when the player gets the food.
	pub finish: u64,
	pub item: ItemStack,
	pub consumable: Consumable,
}

/// Stop the meal of a player with no food (for example after a death).
pub(crate) fn stop_eating(ctx: &mut GameContext, player: PlayerId) {
	if let Some(p) = ctx.players.get_mut(player) {
		p.detach::<Eating>();
	}
}

pub(crate) fn listen(ctx: &mut GameContext) {
	ctx.events.listen::<ItemUse>().priority(Priority::NORMAL).ignore_cancelled().handle(|ctx, e| {
		let Some(consumable) = consumable(&e.item) else { return };
		let Some(p) = ctx.players.get(e.player) else { return };
		if consumable.teleport.is_some() && p.get::<ChorusCooldown>().is_some_and(|c| ctx.tick < c.0) {
			return;
		}
		let can_eat = consumable.food.is_none() || consumable.can_always_eat || p.food() < 20 || p.game_mode == GameMode::Creative;
		if !can_eat || !ctx.start_using_item(e.player, e.hand) {
			return;
		}
		let start = ctx.tick;
		if let Some(p) = ctx.players.get_mut(e.player) {
			p.attach(Eating {
				hand: e.hand,
				start,
				finish: start + consumable.consume_ticks,
				item: e.item.clone(),
				consumable,
			});
		}
	});
}

/// Finish the meals that reached their time, and forget the meals that stopped.
pub(crate) fn tick(ctx: &mut GameContext) {
	let tick = ctx.tick;
	let eaters: Vec<(PlayerId, Eating)> = ctx.players.iter().filter_map(|(id, p)| p.get::<Eating>().map(|e| (id, e.clone()))).collect();
	for (id, eating) in eaters {
		let Some(p) = ctx.players.get_mut(id) else { continue };
		let same_use = p.item_use_start() == Some(eating.start) && p.active_hand() == Some(eating.hand);
		let same_item = p.item_in_hand(eating.hand).is_some_and(|i| i.is_similar(&eating.item));
		if !same_use || !same_item {
			p.detach::<Eating>();
			continue;
		}
		if tick >= eating.finish {
			finish(ctx, id, eating);
		}
	}
}

fn finish(ctx: &mut GameContext, id: PlayerId, eating: Eating) {
	ctx.stop_using_item(id);
	let Some(p) = ctx.players.get_mut(id) else { return };
	p.detach::<Eating>();
	// Entity status 9: the client ends the use (the eat animation stops).
	p.connection.send(Packet::EntityEvent(EntityEventPacket::new(p.entity_id(), EntityStatusEnum::Player9)));
	let creative = p.game_mode == GameMode::Creative;
	let c = eating.consumable;

	if let Some((nutrition, saturation)) = c.food {
		hunger::eat(ctx, id, nutrition, saturation);
	}
	if c.clears_effects {
		effects::clear_effects(ctx, id);
	}
	for kind in &c.cures {
		effects::remove_effect(ctx, id, *kind);
	}
	let mut random = ctx.tick.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (eating.start << 7);
	for (effect, chance) in &c.effects {
		random ^= random << 13;
		random ^= random >> 7;
		random ^= random << 17;
		let roll = (random >> 11) as f64 / (1u64 << 53) as f64;
		if roll < *chance as f64 {
			effects::add_effect(ctx, id, *effect);
		}
	}
	if let Some(diameter) = c.teleport
		&& teleport_randomly(ctx, id, diameter)
		&& let Some(p) = ctx.players.get_mut(id)
	{
		p.attach(ChorusCooldown(ctx.tick + CHORUS_COOLDOWN_TICKS));
		if let Ok(item) = Identifier::from_str(eating.item.name()) {
			p.connection.send(Packet::SetCooldown(SetCooldownPacket::new(item, VarInt(CHORUS_COOLDOWN_TICKS as i32))));
		}
	}
	if !creative {
		use_one(ctx, id, eating.hand, c.remainder);
	}
}

/// Remove one item from the hand, and give the remainder (in the hand if the stack is empty, else
/// in the inventory, else on the ground).
fn use_one(ctx: &mut GameContext, id: PlayerId, hand: Hand, remainder: Option<&'static str>) {
	let Some(p) = ctx.players.get_mut(id) else { return };
	let slot = p.hand_slot(hand);
	let inventory = p.inventory_mut();
	let Some(mut stack) = inventory.take(slot) else { return };
	let remainder = remainder.and_then(ItemStack::of);
	if stack.count() > 1 {
		stack.set_count(stack.count() - 1);
		inventory.set(slot, stack);
		let Some(remainder) = remainder else { return };
		if let Some(left) = inventory.add_item(remainder) {
			let (instance, eyes) = (p.instance(), p.eye_position());
			crate::death::spawn_item(ctx, instance, Vec3::new(eyes.x, eyes.y - 0.3, eyes.z), left, Vec3::new(0.0, 0.2, 0.0));
		}
	} else {
		inventory.set(slot, remainder);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::sandstone::protocol::game::player::inventory::components::FoodComponent;
	use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;

	#[test]
	fn vanilla_foods() {
		let steak = consumable(&ItemStack::of("cooked_beef").unwrap()).unwrap();
		assert_eq!((steak.food, steak.consume_ticks, steak.can_always_eat), (Some((8, 12.8)), 32, false));
		assert_eq!(consumable(&ItemStack::of("dried_kelp").unwrap()).unwrap().consume_ticks, 16);
		assert!(consumable(&ItemStack::of("golden_apple").unwrap()).unwrap().can_always_eat);
		let milk = consumable(&ItemStack::of("milk_bucket").unwrap()).unwrap();
		assert!(milk.food.is_none() && milk.clears_effects && milk.remainder == Some("bucket"));
		assert!(consumable(&ItemStack::of("stone").unwrap()).is_none());
	}

	#[test]
	fn custom_food_components() {
		let stick = ItemStack::of("stick").unwrap().with_component(StructuredComponent::Food(FoodComponent {
			nutrition: VarInt(3),
			saturation: 1.5,
			can_always_eat: true,
		}));
		assert!(consumable(&stick).is_none(), "food with no consumable component");
		let bread = ItemStack::of("bread").unwrap().with_component(StructuredComponent::Food(FoodComponent {
			nutrition: VarInt(1),
			saturation: 0.0,
			can_always_eat: false,
		}));
		assert_eq!(consumable(&bread).unwrap().food, Some((1, 0.0)));
		let mut no_food = ItemStack::of("apple").unwrap();
		no_food.remove_component(CONSUMABLE_COMPONENT);
		assert!(consumable(&no_food).is_none());
	}
}
