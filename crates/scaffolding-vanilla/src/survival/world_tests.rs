//! Tests of the effect visuals, potions, chorus fruit, powder snow, rain, Frost Walker and
//! respawn points.

use super::tests::{FLOOR, World};
use super::*;
use crate::effects::{Effect, EffectType};
use crate::survival::environment::{self, TICKS_TO_FREEZE};
use crate::{potion, respawn};
use scaffolding_core::entity::ai::AiBehavior;
use scaffolding_core::entity::attribute;
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::meta::{EntityFlag, MetadataValue, index};
use scaffolding_core::instance::block::{block_name, default_state, property, with_property};
use scaffolding_core::sandstone::protocol::game::player::inventory::components::{EnchantmentEntry, EnchantmentList, StructuredComponent};
use scaffolding_core::sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::sandstone::protocol::packets::packet_parts::player::UseItemHand;
use scaffolding_core::sandstone::protocol::packets::packet_parts::{GameEventType, PlayerPositionFlags};
use scaffolding_core::sandstone::protocol::packets::{Packet, SetPlayerPositionPacket, UseItemOnPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::Position;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::testing;
use scaffolding_core::{BlockPos, Entity, EntityType, ItemStack, Plugin, Vec3};

fn enchanted(item: &str, enchantment: i32, level: i32) -> ItemStack {
	ItemStack::of(item).unwrap().with_component(StructuredComponent::Enchantments(EnchantmentList {
		entries: vec![EnchantmentEntry {
			type_id: VarInt(enchantment),
			level: VarInt(level),
		}]
		.into(),
	}))
}

#[test]
fn viewers_see_effect_particles_and_flags() {
	let mut w = World::new(SurvivalPlugin::default());
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::SPEED, 100, 0));
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::INVISIBILITY, 100, 0).ambient(true));
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::GLOWING, 100, 0).with_particles(false));
	let m = w.ctx.players.get(w.player).unwrap().metadata();
	let Some(MetadataValue::Particles(particles)) = m.get(index::EFFECT_PARTICLES) else {
		panic!("no effect particles")
	};
	assert_eq!(particles.slice().len(), 2, "glowing has no particles");
	assert_eq!(m.get(index::EFFECT_AMBIENT), Some(&MetadataValue::Boolean(false)));
	assert!(m.has_flag(EntityFlag::INVISIBLE) && m.has_flag(EntityFlag::GLOWING));

	effects::clear_effects(&mut w.ctx, w.player);
	let m = w.ctx.players.get(w.player).unwrap().metadata();
	assert!(!m.has_flag(EntityFlag::INVISIBLE) && !m.has_flag(EntityFlag::GLOWING));
	assert!(matches!(m.get(index::EFFECT_PARTICLES), Some(MetadataValue::Particles(p)) if p.slice().is_empty()));
}

#[test]
fn speed_and_slowness_send_movement_modifiers() {
	let mut w = World::new(SurvivalPlugin::default());
	w.client.packets();
	effects::add_effect(&mut w.ctx, w.player, Effect::new(EffectType::SPEED, 100, 1));
	w.ticks(1);
	let update = w
		.client
		.packets()
		.into_iter()
		.find_map(|p| match p {
			Packet::UpdateAttributes(u) => u.modifiers.slice().iter().find(|a| a.id.0 == attribute::MOVEMENT_SPEED).cloned(),
			_ => None,
		})
		.expect("the movement speed");
	assert_eq!(update.value, 0.1);
	let modifiers = update.modifiers.slice();
	assert_eq!(modifiers.len(), 1);
	assert_eq!(modifiers[0].id.to_string(), "minecraft:effect.speed");
	assert!((modifiers[0].amount - 0.4).abs() < 1e-9, "level II is 0.4");
	assert!((crate::attributes::value(&w.ctx, w.player, attribute::MOVEMENT_SPEED) - 0.14).abs() < 1e-9);

	effects::remove_effect(&mut w.ctx, w.player, EffectType::SPEED);
	w.ticks(1);
	assert!(
		w.client
			.packets()
			.iter()
			.any(|p| matches!(p, Packet::UpdateAttributes(u) if u.modifiers.slice().iter().any(|a| a.id.0 == attribute::MOVEMENT_SPEED && a.modifiers.slice().is_empty())))
	);
}

#[test]
fn mobs_walk_faster_and_levitate() {
	let mut w = World::new(SurvivalPlugin::default());
	let zombie = EntityType::from_name("zombie").unwrap();
	let id = w
		.ctx
		.spawn_entity(w.instance, Entity::new(zombie, Vec3::new(4.5, FLOOR, 4.5)).with_ai(AiBehavior::new(zombie)))
		.unwrap();
	let base = w.ctx.entities.get_mut(id).unwrap().ai_mut().unwrap().mob.movement_speed;
	effects::add_effect(&mut w.ctx, id, Effect::new(EffectType::SPEED, 100, 0));
	let fast = w.ctx.entities.get_mut(id).unwrap().ai_mut().unwrap().mob.movement_speed;
	assert!((fast - base * 1.2).abs() < 1e-9);
	effects::remove_effect(&mut w.ctx, id, EffectType::SPEED);
	assert_eq!(w.ctx.entities.get_mut(id).unwrap().ai_mut().unwrap().mob.movement_speed, base);

	effects::add_effect(&mut w.ctx, id, Effect::new(EffectType::LEVITATION, 40, 1));
	w.ticks(20);
	let y = w.ctx.entities.get(id).unwrap().position().y;
	assert!(y > FLOOR + 0.5, "the zombie floats up: {y}");
}

#[test]
fn drinking_a_potion_gives_its_effects_and_a_bottle() {
	let mut w = World::new(SurvivalPlugin::default());
	let slot = w.player_mut().hand_slot(scaffolding_core::Hand::Main);
	let potion = potion::potion_item("potion", "strong_swiftness").unwrap();
	w.player_mut().inventory_mut().set(slot, potion);
	w.use_item();
	w.ticks(33);
	let speed = effects::effect(&w.ctx, w.player, EffectType::SPEED).expect("speed");
	assert_eq!(speed.amplifier, 1);
	assert!(speed.duration > 1700 && speed.duration <= 1800);
	assert_eq!(w.held().unwrap().name(), "minecraft:glass_bottle");
}

#[test]
fn chorus_fruit_teleports_to_a_safe_place() {
	let mut w = World::new(SurvivalPlugin::default());
	w.hold("chorus_fruit", 2);
	let start = w.ctx.players.get(w.player).unwrap().position;
	w.use_item();
	w.ticks(33);
	let p = w.ctx.players.get(w.player).unwrap();
	assert_ne!(p.position, start, "the player moved");
	assert!((p.position.x - start.x).abs() <= 8.0 && (p.position.z - start.z).abs() <= 8.0);
	assert_eq!(p.position.y, FLOOR, "on the floor");
	assert_eq!(w.held().unwrap().count(), 1);
	// The cooldown: no second meal for 20 ticks.
	testing::confirm_teleport(&mut w.ctx, w.player);
	w.use_item();
	assert!(!w.ctx.players.get(w.player).unwrap().is_using_item());
}

#[test]
fn powder_snow_freezes_and_leather_protects() {
	let mut w = World::new(SurvivalPlugin::default().natural_regeneration(false));
	w.set_block(BlockPos::new(0, -60, 0), "powder_snow");
	w.set_block(BlockPos::new(0, -59, 0), "powder_snow");
	w.ticks(TICKS_TO_FREEZE as u32);
	assert_eq!(environment::env_state(&w.ctx, w.player).frozen_ticks, TICKS_TO_FREEZE);
	let m = w.ctx.players.get(w.player).unwrap().metadata();
	assert_eq!(m.get(index::TICKS_FROZEN), Some(&MetadataValue::VarInt(VarInt(TICKS_TO_FREEZE))));
	assert!(crate::attributes::value(&w.ctx, w.player, attribute::MOVEMENT_SPEED) < 0.1, "a frozen player is slower");
	w.ticks(41);
	assert!(w.health() < 20.0, "freeze damage");
	let last = w.ctx.players.get(w.player).unwrap().health().last_damage().unwrap().source.damage_type;
	assert_eq!(last, DamageType::FREEZE);

	// Leather boots: the frost goes away.
	w.player_mut().inventory_mut().set(scaffolding_core::inventory::slot::FEET, ItemStack::of("leather_boots").unwrap());
	w.ticks(70);
	assert_eq!(environment::env_state(&w.ctx, w.player).frozen_ticks, 0);
}

#[test]
fn rain_puts_out_fire_under_an_open_sky() {
	let mut w = World::new(SurvivalPlugin::default());
	w.ctx.instances.get_mut(w.instance).unwrap().weather_mut().set_now(true, false);
	w.set_block(BlockPos::new(0, -50, 0), "stone");
	environment::set_fire_ticks(&mut w.ctx, w.player, 100);
	w.ticks(1);
	assert!(environment::env_state(&w.ctx, w.player).fire_ticks > 0, "the roof keeps the rain off");
	w.set_block(BlockPos::new(0, -50, 0), "air");
	w.ticks(1);
	assert_eq!(environment::env_state(&w.ctx, w.player).fire_ticks, 0);
}

#[test]
fn rain_reaches_the_client() {
	let mut w = World::new(SurvivalPlugin::none());
	w.client.packets();
	w.ctx.instances.get_mut(w.instance).unwrap().weather_mut().set_now(true, false);
	w.ticks(1);
	let events: Vec<(GameEventType, f32)> = w
		.client
		.packets()
		.into_iter()
		.filter_map(|p| match p {
			Packet::GameEvent(e) => Some((e.event, e.value)),
			_ => None,
		})
		.collect();
	assert_eq!(events, [(GameEventType::BeginRaining, 0.0), (GameEventType::RainLevelChange, 1.0)]);
}

#[test]
fn frost_walker_freezes_still_water_and_it_melts() {
	let mut w = World::new(SurvivalPlugin::default());
	for x in -3..=3 {
		for z in -3..=3 {
			w.set_block(BlockPos::new(x, -61, z), "water");
		}
	}
	w.set_block(BlockPos::new(3, -61, 3), "stone");
	w.player_mut()
		.inventory_mut()
		.set(scaffolding_core::inventory::slot::FEET, enchanted("diamond_boots", crate::enchantment::FROST_WALKER, 1));
	let packet = Packet::SetPlayerPosition(SetPlayerPositionPacket::new(0.5, FLOOR, 0.6, PlayerPositionFlags::new(true, false)));
	testing::receive(&mut w.ctx, w.player, packet);
	w.ticks(1);
	let world = w.ctx.instances.get(w.instance).unwrap();
	let name = |x, z| block_name(world.get_block(BlockPos::new(x, -61, z)).unwrap()).unwrap();
	assert_eq!(name(0, 0), "minecraft:frosted_ice");
	assert_eq!(name(2, 0), "minecraft:frosted_ice", "radius 3 for level I");
	assert_eq!(name(3, 0), "minecraft:water");
	assert_eq!(name(3, 3), "minecraft:stone");
	// The player stands still, so no new ice forms, and all of it melts.
	w.ticks(3000);
	let world = w.ctx.instances.get(w.instance).unwrap();
	assert_eq!(block_name(world.get_block(BlockPos::new(0, -61, 0)).unwrap()), Some("minecraft:water"));
	assert!(w.ctx.resources.get::<frost::FrostedIce>().unwrap().is_empty());
}

fn click(w: &mut World, pos: BlockPos) {
	let packet = UseItemOnPacket::new(
		UseItemHand::MainHand,
		Position::new(pos.x as i64, pos.y as i64, pos.z as i64),
		BlockFace::Top,
		0.5,
		1.0,
		0.5,
		false,
		false,
		VarInt(1),
	);
	testing::receive(&mut w.ctx, w.player, Packet::UseItemOn(packet));
}

#[test]
fn a_bed_sets_the_respawn_point() {
	let mut w = World::new(SurvivalPlugin::default());
	respawn::RespawnPlugin.on_enable(&mut w.ctx);
	let foot = with_property(default_state("red_bed").unwrap(), "facing", "east").unwrap();
	let head = with_property(foot, "part", "head").unwrap();
	let world = w.ctx.instances.get_mut(w.instance).unwrap();
	world.set_block(BlockPos::new(5, -60, 5), foot);
	world.set_block(BlockPos::new(6, -60, 5), head);
	// Too far.
	click(&mut w, BlockPos::new(5, -60, 5));
	assert!(respawn::respawn_point(&w.ctx, w.player).is_none());

	w.player_mut().teleport(Vec3::new(4.5, FLOOR, 4.5), 0.0, 0.0);
	testing::confirm_teleport(&mut w.ctx, w.player);
	click(&mut w, BlockPos::new(5, -60, 5));
	let point = respawn::respawn_point(&w.ctx, w.player).expect("a respawn point");
	assert_eq!(point.position, BlockPos::new(6, -60, 5), "the head of the bed");

	// Death far away, then the respawn is next to the bed.
	w.player_mut().teleport(Vec3::new(-10.5, FLOOR, -10.5), 0.0, 0.0);
	testing::confirm_teleport(&mut w.ctx, w.player);
	w.ctx.kill(w.player, DamageSource::generic());
	w.ctx.respawn(w.player);
	w.ticks(1);
	let p = w.ctx.players.get(w.player).unwrap();
	assert!(!p.is_dead());
	assert!((p.position.x - 5.5).abs() <= 2.0 && (p.position.z - 5.0).abs() <= 2.0, "next to the bed: {:?}", p.position);

	// Without the bed the point is gone, and the client gets "no respawn block".
	w.ctx.instances.get_mut(w.instance).unwrap().set_block(BlockPos::new(6, -60, 5), 0);
	w.client.packets();
	w.ctx.kill(w.player, DamageSource::generic());
	w.ctx.respawn(w.player);
	w.ticks(1);
	assert!(respawn::respawn_point(&w.ctx, w.player).is_none());
	assert!(
		w.client
			.packets()
			.iter()
			.any(|p| matches!(p, Packet::GameEvent(e) if e.event == GameEventType::NoRespawnBlockAvailable))
	);
}

#[test]
fn a_respawn_anchor_charges_and_explodes_outside_the_nether() {
	let mut w = World::new(SurvivalPlugin::default());
	respawn::RespawnPlugin.on_enable(&mut w.ctx);
	let anchor = BlockPos::new(1, -60, 0);
	w.set_block(anchor, "respawn_anchor");
	w.hold("glowstone", 2);
	click(&mut w, anchor);
	let state = w.ctx.instances.get(w.instance).unwrap().get_block(anchor).unwrap();
	assert_eq!(property(state, "charges"), Some("1"));
	assert_eq!(w.held().unwrap().count(), 1);
	// A charged anchor in the overworld explodes.
	w.player_mut().inventory_mut().set(36, None);
	click(&mut w, anchor);
	assert_eq!(w.ctx.instances.get(w.instance).unwrap().get_block(anchor), Some(0));
	assert!(w.health() < 20.0);
	assert!(respawn::respawn_point(&w.ctx, w.player).is_none());
}
