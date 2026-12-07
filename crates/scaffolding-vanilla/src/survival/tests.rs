//! Tests of the survival rules with a game context and a test player (`scaffolding::testing`).

use super::*;
use crate::effects::{self, Effect, EffectType};
use crate::survival::environment::{self, MAX_AIR};
use crate::survival::{food, hunger, hurt};
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::meta::{EntityFlag, MetadataValue, index};
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_states::STONE;
use scaffolding_core::sandstone::protocol::packets::packet_parts::PlayerPositionFlags;
use scaffolding_core::sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use scaffolding_core::sandstone::protocol::packets::packet_parts::player::{PlayerActionStatus, UseItemHand};
use scaffolding_core::sandstone::protocol::packets::{Packet, PlayerActionPacket, SetPlayerPositionPacket, UseItemPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::testing::{self, TestClient};
use scaffolding_core::{BlockPos, ChunkPos, Entity, EntityType, Instance, InstanceId, ItemStack, PlayerId, Vec3};

/// The top of the stone floor (4 layers from y -64).
pub(super) const FLOOR: f64 = -60.0;

pub(super) struct World {
	pub(super) ctx: GameContext,
	pub(super) instance: InstanceId,
	pub(super) player: PlayerId,
	pub(super) client: TestClient,
}

impl World {
	pub(super) fn new(rules: SurvivalPlugin) -> Self {
		let mut ctx = testing::context();
		let ty = DimensionType::OVERWORLD;
		let mut instance = Instance::new(ty, FlatGenerator::new(&ty, &[FlatLayer::new(STONE, 4)], "minecraft:plains"));
		for x in -1..=1 {
			for z in -1..=1 {
				instance.load_chunk(ChunkPos::new(x, z));
			}
		}
		let instance = ctx.instances.add(instance);
		let (player, client) = testing::add_player(&mut ctx, "Steve", instance, Vec3::new(0.5, FLOOR, 0.5), GameMode::Survival);
		testing::confirm_teleport(&mut ctx, player);
		let mut plugin = rules;
		plugin.on_enable(&mut ctx);
		let mut world = Self {
			ctx,
			instance,
			player,
			client,
		};
		world.ticks(1);
		world.client.packets();
		world
	}

	pub(super) fn ticks(&mut self, n: u32) {
		for _ in 0..n {
			testing::tick(&mut self.ctx);
		}
	}

	pub(super) fn set_block(&mut self, pos: BlockPos, name: &str) {
		let state = scaffolding_core::instance::block::default_state(name).unwrap();
		assert!(self.ctx.instances.get_mut(self.instance).unwrap().set_block(pos, state));
	}

	pub(super) fn health(&self) -> f32 {
		self.ctx.players.get(self.player).unwrap().health().current()
	}

	pub(super) fn player_mut(&mut self) -> &mut scaffolding_core::Player {
		self.ctx.players.get_mut(self.player).unwrap()
	}

	pub(super) fn move_to(&mut self, y: f64, on_ground: bool) {
		let packet = Packet::SetPlayerPosition(SetPlayerPositionPacket::new(0.5, y, 0.5, PlayerPositionFlags::new(on_ground, false)));
		testing::receive(&mut self.ctx, self.player, packet);
	}

	/// Fall from `height` blocks above the floor like a vanilla client: the velocity goes down
	/// by 0.08 and then times 0.98 each tick, with one movement packet each tick.
	pub(super) fn fall(&mut self, height: f64) {
		self.player_mut().teleport(Vec3::new(0.5, FLOOR + height, 0.5), 0.0, 0.0);
		testing::confirm_teleport(&mut self.ctx, self.player);
		let (mut y, mut velocity) = (FLOOR + height, 0.0);
		loop {
			velocity = (velocity - 0.08) * 0.98;
			y += velocity;
			if y <= FLOOR {
				self.move_to(FLOOR, true);
				return;
			}
			self.move_to(y, false);
		}
	}

	pub(super) fn hold(&mut self, item: &str, count: i32) {
		let stack = ItemStack::of(item).unwrap().with_count(count);
		let slot = self.player_mut().hand_slot(scaffolding_core::Hand::Main);
		self.player_mut().inventory_mut().set(slot, stack);
	}

	pub(super) fn held(&self) -> Option<ItemStack> {
		self.ctx.players.get(self.player).unwrap().item_in_hand(scaffolding_core::Hand::Main).cloned()
	}

	pub(super) fn use_item(&mut self) {
		testing::receive(&mut self.ctx, self.player, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 0.0, 0.0)));
	}
}

#[test]
fn a_fall_of_10_blocks_gives_7_damage() {
	let mut w = World::new(SurvivalPlugin::default());
	w.fall(10.0);
	assert_eq!(w.health(), 13.0);
	let last = w.ctx.players.get(w.player).unwrap().health().last_damage().unwrap().source.damage_type;
	assert_eq!(last, DamageType::FALL);
}

#[test]
fn falls_into_water_and_short_falls_do_no_damage() {
	let mut w = World::new(SurvivalPlugin::default());
	w.player_mut().teleport(Vec3::new(0.5, FLOOR + 3.0, 0.5), 0.0, 0.0);
	testing::confirm_teleport(&mut w.ctx, w.player);
	w.move_to(FLOOR + 1.0, false);
	w.move_to(FLOOR, true);
	assert_eq!(w.health(), 20.0, "3 blocks is safe");

	w.set_block(BlockPos::new(0, -60, 0), "water");
	w.player_mut().teleport(Vec3::new(0.5, FLOOR + 20.0, 0.5), 0.0, 0.0);
	testing::confirm_teleport(&mut w.ctx, w.player);
	w.move_to(FLOOR + 10.0, false);
	w.move_to(FLOOR, true);
	assert_eq!(w.health(), 20.0, "water stops the fall");
}

#[test]
fn jump_boost_and_slow_falling_lower_fall_damage() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::JUMP_BOOST, 1000, 1));
	w.fall(10.0);
	assert_eq!(w.health(), 15.0, "safe distance 3 + 2");
	effects::remove_effect(&mut w.ctx, w.player, EffectType::JUMP_BOOST);

	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::SLOW_FALLING, 1000, 0));
	w.ticks(10);
	w.fall(20.0);
	assert_eq!(w.health(), 15.0, "slow falling");
}

#[test]
fn the_hurt_cooldown_takes_only_more_damage() {
	let mut w = World::new(SurvivalPlugin::default());
	let p = w.player;
	assert_eq!(w.ctx.damage(p, 5.0, DamageSource::generic()), Some(5.0));
	assert_eq!(w.ctx.damage(p, 3.0, DamageSource::generic()), None, "less damage in the cooldown");
	assert_eq!(w.ctx.damage(p, 8.0, DamageSource::generic()), Some(3.0), "only the difference");
	assert!(hurt::hurt_time(&w.ctx, p).unwrap().in_cooldown(w.ctx.tick));
	w.ticks(hurt::HURT_COOLDOWN_TICKS as u32);
	assert_eq!(w.ctx.damage(p, 2.0, DamageSource::generic()), Some(2.0), "the cooldown ended");
}

#[test]
fn lava_burns_and_water_stops_the_fire() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	w.set_block(BlockPos::new(0, -60, 0), "lava");
	w.ticks(1);
	assert_eq!(w.health(), 16.0);
	assert_eq!(environment::env_state(&w.ctx, w.player).fire_ticks, environment::LAVA_FIRE_TICKS);
	assert!(w.ctx.players.get(w.player).unwrap().metadata().has_flag(EntityFlag::ON_FIRE));
	w.ticks(9);
	assert_eq!(w.health(), 16.0, "the cooldown");
	w.ticks(1);
	assert_eq!(w.health(), 12.0);

	w.set_block(BlockPos::new(0, -60, 0), "water");
	w.ticks(1);
	assert_eq!(environment::env_state(&w.ctx, w.player).fire_ticks, 0);
	assert!(!w.ctx.players.get(w.player).unwrap().metadata().has_flag(EntityFlag::ON_FIRE));
}

#[test]
fn burning_hurts_each_second_and_fire_resistance_stops_it() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	environment::set_fire_ticks(&mut w.ctx, w.player, 100);
	w.ticks(100);
	assert_eq!(w.health(), 15.0, "fire ticks 100, 80, 60, 40, 20");

	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::FIRE_RESISTANCE, 1000, 0));
	environment::set_fire_ticks(&mut w.ctx, w.player, 100);
	w.ticks(100);
	assert_eq!(w.health(), 15.0);
}

#[test]
fn drowning_after_the_air_ends() {
	let mut w = World::new(SurvivalPlugin::default());
	w.set_block(BlockPos::new(0, -60, 0), "water");
	w.set_block(BlockPos::new(0, -59, 0), "water");
	w.ticks(MAX_AIR as u32 + 19);
	assert_eq!(environment::env_state(&w.ctx, w.player).air, -19);
	assert_eq!(w.health(), 20.0);
	w.ticks(1);
	assert_eq!(w.health(), 18.0);
	assert_eq!(environment::env_state(&w.ctx, w.player).air, 0);
	let air = w.ctx.players.get(w.player).unwrap().metadata().get(index::AIR_TICKS).cloned();
	assert_eq!(air, Some(MetadataValue::VarInt(VarInt(0))));

	w.set_block(BlockPos::new(0, -59, 0), "air");
	w.ticks(2);
	assert_eq!(environment::env_state(&w.ctx, w.player).air, 8, "the air comes back 4 each tick");
}

#[test]
fn water_breathing_keeps_the_air() {
	let mut w = World::new(SurvivalPlugin::default());
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::WATER_BREATHING, 1000, 0));
	w.set_block(BlockPos::new(0, -59, 0), "water");
	w.ticks(50);
	assert_eq!(environment::env_state(&w.ctx, w.player).air, MAX_AIR);
}

#[test]
fn suffocation_cactus_magma_and_the_void() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	w.set_block(BlockPos::new(0, -59, 0), "stone");
	w.ticks(1);
	assert_eq!(w.health(), 19.0);
	assert_eq!(w.ctx.players.get(w.player).unwrap().health().last_damage().unwrap().source.damage_type, DamageType::IN_WALL);
	w.set_block(BlockPos::new(0, -59, 0), "air");

	w.set_block(BlockPos::new(1, -60, 0), "cactus");
	w.player_mut().position = Vec3::new(0.75, FLOOR, 0.5);
	w.ticks(10);
	assert_eq!(w.health(), 18.0, "the cactus touches the box");
	w.set_block(BlockPos::new(1, -60, 0), "air");

	w.player_mut().position = Vec3::new(0.5, FLOOR, 0.5);
	w.player_mut().on_ground = true;
	w.set_block(BlockPos::new(0, -61, 0), "magma_block");
	w.ticks(10);
	assert_eq!(w.health(), 17.0);
	w.set_block(BlockPos::new(0, -61, 0), "stone");
	// Out of the cooldown of the magma damage.
	w.ticks(10);

	w.player_mut().position = Vec3::new(0.5, -129.0, 0.5);
	w.ticks(10);
	assert_eq!(w.health(), 13.0);
}

#[test]
fn mobs_with_physics_burn_in_lava() {
	let mut w = World::new(SurvivalPlugin::default());
	w.set_block(BlockPos::new(4, -60, 4), "lava");
	let zombie = EntityType::from_name("zombie").unwrap();
	let id = w
		.ctx
		.spawn_entity(
			w.instance,
			Entity::new(zombie, Vec3::new(4.5, FLOOR, 4.5)).with_physics(scaffolding_core::entity::Physics::for_type(zombie)),
		)
		.unwrap();
	let still = w.ctx.spawn_entity(w.instance, Entity::new(zombie, Vec3::new(4.5, FLOOR, 4.5))).unwrap();
	w.ticks(1);
	assert_eq!(w.ctx.health(id).unwrap().current(), 16.0);
	assert!(w.ctx.entities.get(id).unwrap().metadata().has_flag(EntityFlag::ON_FIRE));
	assert_eq!(w.ctx.health(still).unwrap().current(), 20.0, "an entity with no physics is not checked");
}

#[test]
fn exhaustion_takes_saturation_then_food() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	w.player_mut().set_saturation(1.0);
	hunger::add_exhaustion(&mut w.ctx, w.player, 4.5);
	w.ticks(1);
	let p = w.ctx.players.get(w.player).unwrap();
	assert_eq!((p.food(), p.saturation()), (20, 0.0));
	assert!((hunger::exhaustion(&w.ctx, w.player) - 0.5).abs() < 1e-6);
	hunger::add_exhaustion(&mut w.ctx, w.player, 4.0);
	w.ticks(1);
	assert_eq!(w.ctx.players.get(w.player).unwrap().food(), 19);
}

#[test]
fn damage_and_sprinting_add_exhaustion() {
	let mut w = World::new(SurvivalPlugin::default());
	w.ctx.damage(w.player, 1.0, DamageSource::new(DamageType::CACTUS));
	assert!((hunger::exhaustion(&w.ctx, w.player) - 0.1).abs() < 1e-6, "cactus damage: 0.1");

	let mut w = World::new(SurvivalPlugin::default());
	let entity_id = w.ctx.players.get(w.player).unwrap().entity_id();
	testing::receive(
		&mut w.ctx,
		w.player,
		Packet::PlayerCommand(scaffolding_core::sandstone::protocol::packets::PlayerCommandPacket::new(
			VarInt(entity_id),
			scaffolding_core::sandstone::protocol::packets::packet_parts::PlayerCommandAction::StartSprinting,
			VarInt(0),
		)),
	);
	w.player_mut().on_ground = true;
	let packet = Packet::SetPlayerPosition(SetPlayerPositionPacket::new(10.5, FLOOR, 0.5, PlayerPositionFlags::new(true, false)));
	testing::receive(&mut w.ctx, w.player, packet);
	assert!((hunger::exhaustion(&w.ctx, w.player) - 1.0).abs() < 1e-4, "{}", hunger::exhaustion(&w.ctx, w.player));
}

#[test]
fn natural_regeneration_and_starvation() {
	let mut w = World::new(SurvivalPlugin::default());
	w.player_mut().health_mut().set(10.0);
	w.player_mut().set_saturation(6.0);
	w.ticks(10);
	assert!((w.health() - 11.0).abs() < 1e-5, "full food and saturation: 6/6 health each 10 ticks");

	// The heal added 6 exhaustion: remove it, so the food stays at 18.
	hunger::reset(&mut w.ctx, w.player);
	w.player_mut().set_saturation(0.0);
	w.player_mut().set_food(18);
	let before = w.health();
	w.ticks(80);
	assert!((w.health() - before - 1.0).abs() < 1e-5, "18 food: 1 health each 80 ticks");

	w.player_mut().set_food(0);
	w.player_mut().health_mut().set(2.0);
	w.ticks(80);
	assert_eq!(w.health(), 1.0);
	w.ticks(160);
	assert_eq!(w.health(), 1.0, "normal difficulty stops at 1 health");
}

#[test]
fn hard_starvation_kills() {
	let mut w = World::new(SurvivalPlugin::default().difficulty(Difficulty::Hard));
	w.player_mut().set_food(0);
	w.player_mut().health_mut().set(1.0);
	w.ticks(80);
	assert!(w.ctx.players.get(w.player).unwrap().is_dead());
}

#[test]
fn eating_bread_takes_32_ticks() {
	let mut w = World::new(SurvivalPlugin::default().hunger(false));
	w.player_mut().set_food(10);
	w.player_mut().set_saturation(0.0);
	w.hold("bread", 3);
	w.use_item();
	assert!(w.ctx.players.get(w.player).unwrap().is_using_item());
	w.ticks(31);
	assert_eq!(w.ctx.players.get(w.player).unwrap().food(), 10);
	w.client.packets();
	w.ticks(1);
	let p = w.ctx.players.get(w.player).unwrap();
	assert_eq!((p.food(), p.saturation(), p.is_using_item()), (15, 6.0, false));
	assert_eq!(w.held().unwrap().count(), 2);
	let sent = w.client.packets();
	assert!(sent.iter().any(|p| matches!(p, Packet::EntityEvent(e) if e.entity_status == EntityStatusEnum::Player9)));
	assert!(sent.iter().any(|p| matches!(p, Packet::SetHealth(h) if h.food.0 == 15)));
}

#[test]
fn a_full_player_cannot_eat_but_can_eat_golden_apples() {
	let mut w = World::new(SurvivalPlugin::default());
	w.hold("bread", 1);
	w.use_item();
	assert!(!w.ctx.players.get(w.player).unwrap().is_using_item());

	w.hold("golden_apple", 1);
	w.use_item();
	w.ticks(food::DEFAULT_CONSUME_TICKS as u32);
	assert!(w.held().is_none());
	assert_eq!(effects::amplifier(&w.ctx, w.player, EffectType::REGENERATION), Some(1));
	assert_eq!(w.ctx.players.get(w.player).unwrap().health().absorption(), 4.0);
}

#[test]
fn a_release_or_a_new_slot_stops_the_meal() {
	let mut w = World::new(SurvivalPlugin::default());
	w.player_mut().set_food(5);
	w.hold("bread", 1);
	w.use_item();
	w.ticks(10);
	let release = PlayerActionPacket::new(
		PlayerActionStatus::ShootArrowOrFinishEating,
		scaffolding_core::sandstone::protocol_types::datatypes::game_types::Position::new(0, 0, 0),
		BlockFace::Bottom,
		VarInt(0),
	);
	testing::receive(&mut w.ctx, w.player, Packet::PlayerAction(release));
	w.ticks(40);
	assert_eq!(w.ctx.players.get(w.player).unwrap().food(), 5);
	assert_eq!(w.held().unwrap().count(), 1);
}

#[test]
fn soup_leaves_a_bowl_and_milk_clears_effects() {
	let mut w = World::new(SurvivalPlugin::default());
	w.player_mut().set_food(5);
	w.hold("mushroom_stew", 1);
	w.use_item();
	w.ticks(32);
	assert_eq!(w.held().unwrap().name(), "minecraft:bowl");

	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::POISON, 1000, 0));
	w.hold("milk_bucket", 1);
	w.use_item();
	w.ticks(32);
	assert!(!effects::has_effect(&w.ctx, w.player, EffectType::POISON));
	assert_eq!(w.held().unwrap().name(), "minecraft:bucket");
}

#[test]
fn regeneration_poison_and_wither() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false).hurt_cooldown(false));
	w.player_mut().health_mut().set(10.0);
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::REGENERATION, 100, 0));
	w.ticks(100);
	assert_eq!(w.health(), 12.0, "duration 100 and 50: 2 heals");
	assert!(!effects::has_effect(&w.ctx, w.player, EffectType::REGENERATION), "the effect ended");

	w.player_mut().health_mut().set(3.0);
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::POISON, 1000, 1));
	w.ticks(200);
	assert_eq!(w.health(), 1.0, "poison stops at 1 health");
	effects::remove_effect(&mut w.ctx, w.player, EffectType::POISON);

	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::WITHER, 1000, 0));
	w.ticks(40);
	assert!(w.ctx.players.get(w.player).unwrap().is_dead(), "wither kills");
	assert!(effects::effects(&w.ctx, w.player).is_empty(), "a death removes the effects");
}

#[test]
fn effects_change_damage() {
	let mut w = World::new(SurvivalPlugin::default().hurt_cooldown(false));
	let p = w.player;
	effects::add_effect(&mut w.ctx, p, Effect::new(EffectType::RESISTANCE, 1000, 1));
	assert_eq!(w.ctx.damage(p, 10.0, DamageSource::generic()), Some(6.0), "resistance II: 40% less");
	assert_eq!(w.ctx.damage(p, 1.0, DamageSource::out_of_world()), Some(1.0), "the void bypasses resistance");
	effects::remove_effect(&mut w.ctx, p, EffectType::RESISTANCE);

	let zombie = w
		.ctx
		.spawn_entity(w.instance, Entity::new(EntityType::from_name("zombie").unwrap(), Vec3::new(3.5, FLOOR, 0.5)))
		.unwrap();
	effects::add_effect(&mut w.ctx, p, Effect::new(EffectType::STRENGTH, 1000, 0));
	assert_eq!(w.ctx.damage(zombie, 1.0, DamageSource::player_attack(p)), Some(4.0), "strength I: +3");
	effects::add_effect(&mut w.ctx, p, Effect::new(EffectType::WEAKNESS, 1000, 0));
	assert_eq!(w.ctx.damage(zombie, 1.0, DamageSource::player_attack(p)), None, "weakness I: -4");
	assert_eq!(w.ctx.damage(zombie, 1.0, DamageSource::generic()), Some(1.0), "not a melee attack");

	effects::add_effect(&mut w.ctx, zombie, Effect::new(EffectType::INSTANT_HEALTH, 1, 0));
	assert_eq!(w.ctx.health(zombie).unwrap().current(), 9.0, "instant health damages the undead");
	w.ctx.health_mut(p).unwrap().set(10.0);
	effects::add_effect(&mut w.ctx, p, Effect::new(EffectType::INSTANT_HEALTH, 1, 1));
	assert_eq!(w.health(), 18.0);
}

#[test]
fn the_client_gets_the_effects() {
	let mut w = World::new(SurvivalPlugin::default());
	w.client.packets();
	assert!(effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::SPEED, 5, 2)));
	assert!(!effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::SPEED, 100, 0)), "a lower level stays out");
	let sent = w.client.packets();
	let effect = sent.iter().find_map(|p| match p {
		Packet::EntityEffect(e) => Some(e),
		_ => None,
	});
	let effect = effect.expect("Entity Effect");
	assert_eq!((effect.effect_id.0, effect.amplifier, effect.duration.0, effect.flags), (EffectType::SPEED.id(), 2, 5, 0x06));
	w.ticks(5);
	assert!(w.client.packets().iter().any(|p| matches!(p, Packet::RemoveEntityEffect(r) if r.effect_id.0 == EffectType::SPEED.id())));

	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::HEALTH_BOOST, 100, 1));
	assert_eq!(w.ctx.players.get(w.player).unwrap().health().max(), 28.0);
	effects::remove_effect(&mut w.ctx, w.player, EffectType::HEALTH_BOOST);
	assert_eq!(w.ctx.players.get(w.player).unwrap().health().max(), 20.0);
}

#[test]
fn creative_players_take_no_world_damage() {
	let mut w = World::new(SurvivalPlugin::default());
	w.player_mut().set_game_mode(GameMode::Creative);
	w.set_block(BlockPos::new(0, -60, 0), "lava");
	w.set_block(BlockPos::new(0, -59, 0), "lava");
	w.ticks(20);
	assert_eq!(w.health(), 20.0);
	assert_eq!(environment::env_state(&w.ctx, w.player).fire_ticks, 0);
	hunger::add_exhaustion(&mut w.ctx, w.player, 10.0);
	assert_eq!(hunger::exhaustion(&w.ctx, w.player), 0.0);
}
