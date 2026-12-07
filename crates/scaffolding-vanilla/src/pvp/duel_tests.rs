//! A repeatable two-client duel. Two test clients send the packets of a vanilla client (attack,
//! movement, sprint, bow use), and each step checks the result against the vanilla numbers:
//! the damage, the attack cooldown, the hurt cooldown, critical hits, knockback, arrows, death,
//! the last death location and the respawn.
//!
//! The expected values come from the vanilla formulas (`Player.attack`, `LivingEntity.hurt`,
//! `AbstractArrow.onHitEntity`) for an iron sword (6 damage, 1.6 attacks each second).

use super::*;
use crate::survival::SurvivalPlugin;
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::sandstone::protocol::game::entity::EntityMetadataValue;
use scaffolding_core::sandstone::protocol::game::world::block_states::STONE;
use scaffolding_core::sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::sandstone::protocol::packets::packet_parts::player::{PlayerActionStatus, UseItemHand};
use scaffolding_core::sandstone::protocol::packets::packet_parts::{PlayerCommandAction, PlayerPositionFlags};
use scaffolding_core::sandstone::protocol::packets::{AttackPacket, PlayerActionPacket, PlayerCommandPacket, SetPlayerPositionPacket, UseItemPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::Position;
use scaffolding_core::testing::{self, TestClient};
use scaffolding_core::{ChunkPos, EntityType, Instance, ItemStack};

const FLOOR: f64 = -60.0;

struct Duel {
	ctx: GameContext,
	attacker: PlayerId,
	victim: PlayerId,
	attacker_client: TestClient,
	victim_client: TestClient,
}

impl Duel {
	/// The attacker stands 2 blocks south of the victim and looks north, with an iron sword.
	fn new(style: CombatStyle) -> Self {
		let mut ctx = testing::context();
		let dimension = DimensionType::OVERWORLD;
		let mut world = Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(STONE, 4)], "minecraft:plains"));
		for x in -1..=1 {
			for z in -1..=1 {
				world.load_chunk(ChunkPos::new(x, z));
			}
		}
		let instance = ctx.instances.add(world);
		let (victim, victim_client) = testing::add_player(&mut ctx, "Victim", instance, Vec3::new(0.5, FLOOR, 0.5), GameMode::Survival);
		let (attacker, attacker_client) = testing::add_player(&mut ctx, "Attacker", instance, Vec3::new(0.5, FLOOR, 2.5), GameMode::Survival);
		for id in [victim, attacker] {
			testing::confirm_teleport(&mut ctx, id);
		}
		ctx.players.get_mut(attacker).unwrap().yaw = 180.0;
		SurvivalPlugin::none().hurt_cooldown(true).effects(true).on_enable(&mut ctx);
		PvpPlugin {
			style,
			..PvpPlugin::default()
		}
		.on_enable(&mut ctx);
		ctx.players.get_mut(attacker).unwrap().inventory_mut().set(36, ItemStack::of("iron_sword").unwrap());
		let mut duel = Self {
			ctx,
			attacker,
			victim,
			attacker_client,
			victim_client,
		};
		duel.ticks(1);
		duel
	}

	fn ticks(&mut self, n: u32) {
		for _ in 0..n {
			testing::tick(&mut self.ctx);
		}
	}

	fn health(&self) -> f32 {
		self.ctx.players.get(self.victim).unwrap().health().current()
	}

	fn attack(&mut self) {
		let id = self.ctx.players.get(self.victim).unwrap().entity_id();
		testing::receive(&mut self.ctx, self.attacker, Packet::Attack(AttackPacket::new(VarInt(id))));
	}

	fn move_attacker(&mut self, y: f64, on_ground: bool) {
		let packet = Packet::SetPlayerPosition(SetPlayerPositionPacket::new(0.5, y, 2.5, PlayerPositionFlags::new(on_ground, false)));
		testing::receive(&mut self.ctx, self.attacker, packet);
	}

	fn command(&mut self, action: PlayerCommandAction) {
		let id = self.ctx.players.get(self.attacker).unwrap().entity_id();
		testing::receive(&mut self.ctx, self.attacker, Packet::PlayerCommand(PlayerCommandPacket::new(VarInt(id), action, VarInt(0))));
	}

	/// The last velocity that the victim client got for its own player.
	fn knockback(&mut self) -> Option<(f64, f64, f64)> {
		let id = self.ctx.players.get(self.victim).unwrap().entity_id();
		self.victim_client.packets().into_iter().rev().find_map(|p| match p {
			Packet::SetEntityVelocity(v) if v.entity_id.0 == id => Some((v.velocity.x, v.velocity.y, v.velocity.z)),
			_ => None,
		})
	}
}

fn close(actual: f32, expected: f32) -> bool {
	(actual - expected).abs() < 1e-3
}

#[test]
fn modern_duel_matches_vanilla() {
	let mut d = Duel::new(CombatStyle::Modern);
	d.ticks(25);
	d.victim_client.packets();

	// A charged hit: 6 damage and the base knockback of 0.4 away from the attacker (north).
	d.attack();
	d.ticks(1);
	assert!(close(d.health(), 14.0), "full hit: {}", d.health());
	let (x, y, z) = d.knockback().expect("the victim gets knockback");
	assert!(x.abs() < 1e-6 && close(y as f32, 0.4) && close(z as f32, -0.4), "knockback {x} {y} {z}");

	// A spam click at once: strength 0.04, so 6 * (0.2 + 0.8 * 0.04²) = 1.21, less than the last
	// damage in the hurt cooldown: no damage.
	d.attack();
	assert!(close(d.health(), 14.0));

	// 10 ticks after the first hit the hurt cooldown is over. The spam click started the attack
	// cooldown again 9 ticks ago, so it is at (9 + 0.5) * 1.6 / 20 = 0.76:
	// 6 * (0.2 + 0.8 * 0.76²) = 3.972.
	d.ticks(9);
	d.attack();
	assert!(close(d.health(), 14.0 - 3.972_48), "partial hit: {}", d.health());

	// A critical hit: the attacker falls (not on the ground), full charge: 6 * 1.5 = 9.
	d.ticks(25);
	d.move_attacker(FLOOR + 1.0, false);
	d.move_attacker(FLOOR + 0.5, false);
	d.attacker_client.packets();
	d.attack();
	assert!(close(d.health(), 14.0 - 3.972_48 - 9.0), "critical hit: {}", d.health());
	d.ticks(1);
	let victim_id = d.ctx.players.get(d.victim).unwrap().entity_id();
	assert!(
		d.attacker_client
			.packets()
			.iter()
			.any(|p| matches!(p, Packet::EntityAnimation(a) if a.entity_id.0 == victim_id && a.animation == scaffolding_core::entity::Animation::CriticalHit as u8)),
		"the viewers see the critical hit particles"
	);
	d.move_attacker(FLOOR, true);

	// A sprint hit kills the victim: the death location is the block of the victim.
	d.ticks(25);
	d.command(PlayerCommandAction::StartSprinting);
	d.attack();
	let p = d.ctx.players.get(d.victim).unwrap();
	assert!(p.is_dead());
	let death = p.last_death_location().expect("a death location");
	assert_eq!(death.position, BlockPos::new(0, -60, 0));
	assert_eq!(kill_credit(&d.ctx, d.victim), Some(d.attacker.into()));

	// The respawn sends the death location (the recovery compass).
	d.victim_client.packets();
	d.ctx.respawn(d.victim);
	d.ticks(1);
	let respawn = d
		.victim_client
		.packets()
		.into_iter()
		.find_map(|p| match p {
			Packet::Respawn(r) => Some(r),
			_ => None,
		})
		.expect("a Respawn");
	assert!(respawn.has_death_location);
	assert_eq!(respawn.death_location.map(|p| (p.x(), p.y(), p.z())), Some((0, -60, 0)));
	assert_eq!(d.health(), 20.0);
}

#[test]
fn legacy_duel_matches_legacy_rules() {
	let mut d = Duel::new(CombatStyle::Legacy);
	d.victim_client.packets();
	// No attack cooldown: each hit after the hurt cooldown does the full 6.
	d.attack();
	d.ticks(1);
	assert!(close(d.health(), 14.0));
	let (_, y, z) = d.knockback().unwrap();
	assert!(close(y as f32, 0.35) && close(z as f32, -0.35), "legacy knockback {y} {z}");
	d.ticks(9);
	d.attack();
	assert!(close(d.health(), 8.0), "second hit: {}", d.health());
	// A sprint hit has more knockback.
	d.ticks(10);
	d.command(PlayerCommandAction::StartSprinting);
	d.victim_client.packets();
	d.attack();
	d.ticks(1);
	let (_, _, z) = d.knockback().unwrap();
	assert!(close(z as f32, -0.75), "legacy sprint knockback {z}");
	assert!(close(d.health(), 2.0));
}

#[test]
fn a_full_power_arrow_is_critical() {
	let mut d = Duel::new(CombatStyle::Modern);
	let p = d.ctx.players.get_mut(d.attacker).unwrap();
	p.inventory_mut().set(36, ItemStack::of("bow").unwrap());
	p.inventory_mut().set(9, ItemStack::of("arrow").unwrap().with_count(4));
	testing::receive(&mut d.ctx, d.attacker, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 180.0, 0.0)));
	d.ticks(20);
	let release = PlayerActionPacket::new(PlayerActionStatus::ShootArrowOrFinishEating, Position::new(0, 0, 0), BlockFace::Bottom, VarInt(0));
	testing::receive(&mut d.ctx, d.attacker, Packet::PlayerAction(release));
	d.ticks(5);
	// Vanilla: ceil(2 * speed 3) = 6 (7 when the rounding of the speed is above 3), plus a random
	// 0 to damage / 2 + 1 for a critical arrow.
	let taken = 20.0 - d.health();
	assert!((6.0..=11.0).contains(&taken) && taken.fract() == 0.0, "arrow damage {taken}");
	assert_eq!(d.ctx.players.get(d.attacker).unwrap().inventory().get(9).map(|i| i.count()), Some(3));
}

#[test]
fn viewers_see_the_critical_flag_of_a_full_power_arrow() {
	for (draw_ticks, critical) in [(20, true), (5, false)] {
		let mut d = Duel::new(CombatStyle::Modern);
		let p = d.ctx.players.get_mut(d.attacker).unwrap();
		// Shoot south, away from the victim, so that the arrow flies for more than one tick.
		p.yaw = 0.0;
		p.inventory_mut().set(36, ItemStack::of("bow").unwrap());
		p.inventory_mut().set(9, ItemStack::of("arrow").unwrap().with_count(4));
		testing::receive(&mut d.ctx, d.attacker, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 0.0, 0.0)));
		d.ticks(draw_ticks);
		d.victim_client.packets();
		let release = PlayerActionPacket::new(PlayerActionStatus::ShootArrowOrFinishEating, Position::new(0, 0, 0), BlockFace::Bottom, VarInt(0));
		testing::receive(&mut d.ctx, d.attacker, Packet::PlayerAction(release));
		d.ticks(1);
		// The client shows the crit particles behind an arrow with the critical flag (index 8, 0x01).
		let sent = d.victim_client.packets();
		let arrow_type = EntityType::from_name("arrow").unwrap().id();
		let arrow = sent
			.iter()
			.find_map(|p| match p {
				Packet::SpawnEntity(s) if s.typ.0 == arrow_type => Some(s.entity_id.0),
				_ => None,
			})
			.expect("the victim sees the arrow");
		let flagged = sent.iter().any(|p| {
			matches!(p, Packet::SetEntityMetadata(m) if m.entity_id.0 == arrow
				&& m.metadata.entries.iter().any(|e| e.index == 8 && matches!(e.value, EntityMetadataValue::Byte(f) if f & 0x01 != 0)))
		});
		assert_eq!(flagged, critical, "{draw_ticks} ticks of draw");
	}
}
