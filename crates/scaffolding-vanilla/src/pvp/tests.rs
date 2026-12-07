use super::*;
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::sandstone::protocol::game::effects::particle::Particle;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::{AttributeModifierEntry, AttributeModifierList, StructuredComponent};
use scaffolding_core::sandstone::protocol::game::player::inventory::slotdata::ItemStackTemplate;
use scaffolding_core::sandstone::protocol::game::world::block_states::STONE;
use scaffolding_core::sandstone::protocol::packets::UseItemPacket;
use scaffolding_core::sandstone::protocol::packets::packet_parts::player::UseItemHand;
use scaffolding_core::sandstone::protocol_types::datatypes::internal_types::Identifier;
use scaffolding_core::testing;
use scaffolding_core::{ChunkPos, Entity, EntityType, Instance, ItemStack};

fn duel(style: CombatStyle) -> (GameContext, InstanceId, PlayerId, PlayerId) {
	let mut ctx = testing::context();
	let dimension = DimensionType::OVERWORLD;
	let mut world = Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(STONE, 4)], "minecraft:plains"));
	world.load_chunk(ChunkPos::new(0, 0));
	let instance = ctx.instances.add(world);
	let (attacker, _) = testing::add_player(&mut ctx, "Attacker", instance, Vec3::new(0.5, -60.0, 2.5), GameMode::Survival);
	let (victim, _) = testing::add_player(&mut ctx, "Victim", instance, Vec3::new(0.5, -60.0, 0.5), GameMode::Survival);
	PvpPlugin {
		style,
		combat_tag_ticks: 20,
		..PvpPlugin::default()
	}
	.on_enable(&mut ctx);
	(ctx, instance, attacker, victim)
}

#[test]
fn same_tick_melee_uses_the_selected_style_and_weapon_component() {
	for (style, expected) in [(CombatStyle::Modern, 15.168), (CombatStyle::Legacy, 12.0)] {
		let (mut ctx, instance, attacker, victim) = duel(style);
		let item = ItemStack::of("diamond_sword").unwrap().with_component(StructuredComponent::AttributeModifiers(AttributeModifierList {
			entries: vec![AttributeModifierEntry {
				attribute_id: VarInt(gear::ATTACK_DAMAGE),
				modifier_id: Identifier::minecraft("test_damage").unwrap(),
				value: 3.0,
				operation: VarInt(0),
				slot: VarInt(1),
			}]
			.into(),
		}));
		ctx.players.get_mut(attacker).unwrap().inventory_mut().set(36, item);
		testing::tick(&mut ctx);
		for _ in 0..10 {
			testing::tick(&mut ctx);
		}
		attack(&mut ctx, attacker, instance, victim.into(), style);
		attack(&mut ctx, attacker, instance, victim.into(), style);
		assert!((ctx.health(victim).unwrap().current() - expected).abs() < 1e-4);
		assert!(combat_tagged(&ctx, attacker));
		assert_eq!(kill_credit(&ctx, victim), Some(attacker.into()));
	}
}

#[test]
fn shield_blocks_a_front_hit_and_axe_disables_it() {
	let (mut ctx, _, attacker, victim) = duel(CombatStyle::Modern);
	ctx.players.get_mut(victim).unwrap().inventory_mut().set(45, ItemStack::of("shield").unwrap());
	ctx.players.get_mut(attacker).unwrap().inventory_mut().set(36, ItemStack::of("diamond_axe").unwrap());
	assert!(ctx.start_using_item(victim, Hand::Off));
	ctx.tick += 5;
	let source = DamageSource::entity(DamageType::PLAYER_ATTACK, attacker);
	assert_eq!(ctx.damage(victim, 9.0, source.clone()), None);
	assert!(!ctx.players.get(victim).unwrap().is_using_item());
	assert_eq!(ctx.damage(victim, 9.0, source), Some(9.0));
}

#[test]
fn armor_reduces_damage_and_totem_stops_death() {
	let (mut ctx, _, attacker, victim) = duel(CombatStyle::Modern);
	let p = ctx.players.get_mut(victim).unwrap();
	p.inventory_mut().set(6, ItemStack::of("diamond_chestplate").unwrap());
	p.inventory_mut().set(45, ItemStack::of("totem_of_undying").unwrap());
	let source = DamageSource::entity(DamageType::PLAYER_ATTACK, attacker);
	let taken = ctx.damage(victim, 6.0, source.clone()).unwrap();
	assert!((taken - 4.656).abs() < 1e-4);
	ctx.damage(victim, 100.0, source).unwrap();
	let p = ctx.players.get(victim).unwrap();
	assert!(!p.is_dead());
	assert_eq!(p.health().current(), 1.0);
	assert!(p.item_in_hand(Hand::Off).is_none());
	assert!(effects::has_effect(&ctx, victim, EffectType::REGENERATION));
}

#[test]
fn snowballs_and_eggs_show_an_impact_without_hurting_or_moving_a_golem() {
	for name in ["snowball", "egg"] {
		let (mut ctx, instance, _, _) = duel(CombatStyle::Modern);
		let (thrower, mut client) = testing::add_player(&mut ctx, "Thrower", instance, Vec3::new(3.5, -60.0, 2.5), GameMode::Survival);
		let position = Vec3::new(3.5, -60.0, 5.5);
		let golem = ctx.spawn_entity(instance, Entity::new(EntityType::from_name("iron_golem").unwrap(), position)).unwrap();
		let health = ctx.health(golem).unwrap().current();
		let item = ItemStack::of(name).unwrap();
		let particle = if name == "snowball" {
			Particle::ItemSnowball
		} else {
			Particle::Item(ItemStackTemplate {
				item_id: VarInt(item.item()),
				item_count: VarInt(1),
				components_to_add: vec![],
				components_to_remove: vec![],
			})
		};
		ctx.players.get_mut(thrower).unwrap().inventory_mut().set(36, item);
		testing::receive(&mut ctx, thrower, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 0.0, 0.0)));
		for _ in 0..4 {
			testing::tick(&mut ctx);
		}
		assert_eq!(ctx.health(golem).unwrap().current(), health);
		assert_eq!(ctx.entities.get(golem).unwrap().position(), position);
		assert!(
			client
				.packets()
				.iter()
				.any(|packet| matches!(packet, Packet::ParticlePacket(p) if p.particle == particle && (4.4..5.0).contains(&p.z))),
			"missing {name} impact at the golem"
		);
	}
}

#[test]
fn a_splash_potion_is_weaker_far_from_the_impact() {
	let (mut ctx, instance, attacker, victim) = duel(CombatStyle::Modern);
	let harming = crate::potion::potion_item("splash_potion", "harming").unwrap();
	// The victim is at z 0.5 (the middle of its box is 0.9 up), the attacker 2 blocks away.
	crate::potion::splash(&mut ctx, instance, Vec3::new(0.5, -59.1, 0.5), &harming, Some(victim.into()), Some(attacker.into()));
	assert_eq!(ctx.health(victim).unwrap().current(), 14.0, "a direct hit: 6 damage");
	let far = ctx.health(attacker).unwrap().current();
	assert!(far > 14.0 && far < 20.0, "less damage 2 blocks away: {far}");
	assert_eq!(kill_credit(&ctx, victim), Some(attacker.into()));

	let regeneration = crate::potion::potion_item("splash_potion", "regeneration").unwrap();
	crate::potion::splash(&mut ctx, instance, Vec3::new(0.5, -59.1, 0.5), &regeneration, Some(victim.into()), None);
	assert_eq!(effects::effect(&ctx, victim, EffectType::REGENERATION).unwrap().duration, 900);
}

#[test]
fn a_thrown_lingering_potion_makes_an_effect_cloud() {
	let (mut ctx, instance, attacker, victim) = duel(CombatStyle::Modern);
	let (far, _) = testing::add_player(&mut ctx, "Far", instance, Vec3::new(0.5, -60.0, 7.5), GameMode::Survival);
	let item = crate::potion::potion_item("lingering_potion", "poison").unwrap();
	ctx.players.get_mut(attacker).unwrap().pitch = 90.0;
	ctx.players.get_mut(attacker).unwrap().inventory_mut().set(36, item);
	testing::receive(&mut ctx, attacker, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 0.0, 90.0)));
	for _ in 0..40 {
		testing::tick(&mut ctx);
	}
	let cloud = ctx
		.entities
		.in_instance(instance)
		.find(|(_, e)| e.entity_type().name() == "minecraft:area_effect_cloud")
		.map(|(id, _)| id);
	assert!(cloud.is_some(), "a cloud");
	// The cloud is under the attacker: the attacker gets a quarter of the poison (900 / 4).
	let poison = effects::effect(&ctx, attacker, EffectType::POISON).expect("poison from the cloud");
	assert!(poison.duration > 200 && poison.duration <= 225, "{}", poison.duration);
	// Vanilla: the radius is 3, so the victim 2 blocks away also gets poison, but not a player
	// 5 blocks away.
	assert!(effects::has_effect(&ctx, victim, EffectType::POISON), "the victim is 2 blocks away");
	assert!(!effects::has_effect(&ctx, far, EffectType::POISON), "a player 5 blocks away");
	assert!(ctx.players.get(attacker).unwrap().inventory().get(36).is_none());
}

#[test]
fn combat_checks_cancel_far_and_fast_attacks() {
	let (mut ctx, _, attacker, victim) = duel(CombatStyle::Legacy);
	checks::CombatChecksPlugin {
		max_reach: Some(3.0),
		rewind_ticks: 0,
		max_attacks_per_second: Some(3),
	}
	.on_enable(&mut ctx);
	let failed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
	let log = failed.clone();
	ctx.events.on(move |_, e: &mut checks::CombatCheckFailed| log.lock().unwrap().push(e.check));
	testing::tick(&mut ctx);
	let victim_id = ctx.players.get(victim).unwrap().entity_id();
	let attack = |ctx: &mut GameContext| testing::receive(ctx, attacker, Packet::Attack(scaffolding_core::sandstone::protocol::packets::AttackPacket::new(VarInt(victim_id))));

	// 2 blocks: inside the reach.
	assert!((checks::reach_distance(&ctx, attacker, victim.into()).unwrap() - 1.7).abs() < 1e-6);
	attack(&mut ctx);
	assert!(ctx.health(victim).unwrap().current() < 20.0);
	assert!(failed.lock().unwrap().is_empty());

	// 5 blocks away: the reach check fails, but the vanilla rule (6) allows it.
	ctx.players.get_mut(victim).unwrap().position = Vec3::new(0.5, -60.0, -2.5);
	assert!(checks::within_vanilla_reach(&ctx, attacker, victim.into()));
	let health = ctx.health(victim).unwrap().current();
	attack(&mut ctx);
	assert_eq!(ctx.health(victim).unwrap().current(), health, "the attack was cancelled");
	assert!(matches!(failed.lock().unwrap()[0], checks::CombatCheck::Reach { .. }));

	// More than 3 attacks in one second.
	ctx.players.get_mut(victim).unwrap().position = Vec3::new(0.5, -60.0, 0.5);
	attack(&mut ctx);
	attack(&mut ctx);
	assert!(matches!(
		failed.lock().unwrap().last(),
		Some(checks::CombatCheck::AttackRate {
			per_second: 4,
			max: 3
		})
	));
	assert_eq!(checks::attacks_per_second(&ctx, attacker), 4);
}
