use super::*;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::sandstone::protocol::game::effects::particle::Particle;
use endstone::sandstone::protocol::game::player::inventory::components::{AttributeModifierEntry, AttributeModifierList, StructuredComponent};
use endstone::sandstone::protocol::game::player::inventory::slotdata::ItemStackTemplate;
use endstone::sandstone::protocol::game::world::block_states::STONE;
use endstone::sandstone::protocol::packets::UseItemPacket;
use endstone::sandstone::protocol::packets::packet_parts::player::UseItemHand;
use endstone::sandstone::protocol_types::datatypes::internal_types::Identifier;
use endstone::testing;
use endstone::{ChunkPos, Entity, EntityType, Instance, ItemStack};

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
