//! Optional vanilla combat rules. Install alongside `SurvivalPlugin` for the usual hurt
//! cooldown and effect ticking. Select `CombatStyle::Legacy` for fast attacks and legacy
//! knockback. Enable combat tagging with `PvpPlugin::combat_tag_ticks`.
//!
//! Melee attacks use the vanilla server reach rule (the interaction range plus 3 blocks). Add
//! `checks::CombatChecksPlugin` for stricter reach and attack rate checks.
pub mod checks;
mod gear;
pub(crate) mod projectile;

use crate::effects::{self, Effect, EffectType};
use scaffolding_core::entity::Animation;
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::event::{EntityDamage, EntityDeath, ItemUse, PlayerAttackEntity, PlayerJoin, PlayerRespawn, ServerTick};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use scaffolding_core::sandstone::protocol::packets::{EntityEventPacket, Packet, SetCooldownPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, Cancellable, EntityRef, GameContext, Hand, InstanceId, PlayerId, Plugin, Priority, Vec3};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CombatStyle {
	#[default]
	Modern,
	Legacy,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct PvpPlugin {
	pub style: CombatStyle,
	pub friendly_fire: bool,
	/// How long an accepted hit tags both players, in ticks. Zero disables tagging.
	pub combat_tag_ticks: u64,
}

/// Assign the same team to players to suppress their damage when friendly fire is disabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatTeam(pub String);

#[derive(Default)]
struct CombatState {
	last_attack: Option<u64>,
	shield_disabled_until: u64,
	tagged_until: u64,
	last_weapon: Option<scaffolding_core::ItemStack>,
}

/// Return the last attacker if the hit occurred within ten seconds at 20 TPS.
pub fn kill_credit(ctx: &GameContext, target: impl Into<EntityRef>) -> Option<EntityRef> {
	let (attacker, tick) = ctx.health(target)?.last_attacker()?;
	(ctx.tick.saturating_sub(tick) <= 200).then_some(attacker)
}

/// Check this before voluntary arena exits or plugin-owned teleports.
pub fn combat_tagged(ctx: &GameContext, player: PlayerId) -> bool {
	ctx.players.get(player).and_then(|p| p.get::<CombatState>()).is_some_and(|s| ctx.tick < s.tagged_until)
}

impl Plugin for PvpPlugin {
	fn name(&self) -> &str {
		"vanilla-pvp"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let rules = *self;
		ctx.events.listen::<PlayerAttackEntity>().priority(Priority::MONITOR).ignore_cancelled().handle(move |ctx, e| {
			attack(ctx, e.player, e.instance, e.target, rules.style);
		});
		ctx.events.listen::<EntityDamage>().priority(Priority::LOWEST).ignore_cancelled().handle(move |ctx, e| {
			if !rules.friendly_fire
				&& let (EntityRef::Player(victim), Some(EntityRef::Player(attacker))) = (e.target, e.source.attacker)
				&& let Some(team) = ctx.players.get(victim).and_then(|p| p.get::<CombatTeam>())
				&& ctx.players.get(attacker).and_then(|p| p.get::<CombatTeam>()) == Some(team)
			{
				e.cancel();
				return;
			}
			block_with_shield(ctx, e);
		});
		ctx.events.listen::<EntityDamage>().ignore_cancelled().handle(|ctx, e| {
			gear::reduce_damage(ctx, e);
		});
		ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(move |ctx, e| {
			if rules.combat_tag_ticks != 0
				&& e.amount > 0.0
				&& let (EntityRef::Player(victim), Some(EntityRef::Player(attacker))) = (e.target, e.source.attacker)
				&& victim != attacker
			{
				for id in [victim, attacker] {
					if let Some(p) = ctx.players.get_mut(id) {
						p.attachments_mut().get_or_insert_with(CombatState::default).tagged_until = ctx.tick.saturating_add(rules.combat_tag_ticks);
					}
				}
			}
		});
		ctx.events.listen::<ItemUse>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
			if e.item.name() == "minecraft:shield" && ctx.players.get(e.player).is_some_and(|p| p.get::<CombatState>().is_none_or(|s| s.shield_disabled_until <= ctx.tick)) {
				ctx.start_using_item(e.player, e.hand);
			}
		});
		ctx.events.listen::<EntityDeath>().priority(Priority::HIGH).ignore_cancelled().handle(totem);
		ctx.events.listen::<PlayerJoin>().handle(move |ctx, e| sync_attack_speed(ctx, e.player, rules.style));
		ctx.events.listen::<PlayerRespawn>().handle(move |ctx, e| {
			if let Some(p) = ctx.players.get_mut(e.player) {
				p.detach::<CombatState>();
			}
			sync_attack_speed(ctx, e.player, rules.style);
		});
		ctx.events.on(|ctx, _: &mut ServerTick| {
			for (_, p) in ctx.players.iter_mut() {
				let weapon = p.item_in_hand(Hand::Main).map(|item| item.copy_with_count(1));
				let state = p.attachments_mut().get_or_insert_with(CombatState::default);
				if state.last_weapon != weapon {
					state.last_weapon = weapon;
					state.last_attack = Some(ctx.tick);
				}
			}
		});
		projectile::listen(ctx);
	}
}

fn sync_attack_speed(ctx: &mut GameContext, player: PlayerId, style: CombatStyle) {
	crate::attributes::set_base(ctx, player, gear::ATTACK_SPEED, base_attack_speed(style));
}

fn base_attack_speed(style: CombatStyle) -> f64 {
	match style {
		CombatStyle::Modern => 4.0,
		CombatStyle::Legacy => 1024.0,
	}
}

fn attack(ctx: &mut GameContext, player: PlayerId, instance: InstanceId, target: EntityRef, style: CombatStyle) {
	let Some((target_instance, position)) = ctx.position_of(target) else { return };
	let Some(p) = ctx.players.get(player) else { return };
	if target_instance != instance || target == player.into() || p.is_dead() || p.game_mode == GameMode::Spectator {
		return;
	}
	// The vanilla server rule: the interaction range plus 3 blocks. `checks` has stricter checks.
	if !checks::within_vanilla_reach(ctx, player, target) || ctx.health(target).is_none() {
		return;
	}
	// Haste and mining fatigue: the vanilla attack speed modifiers of the effects.
	let level = |kind| effects::amplifier(ctx, player, kind).map_or(0.0, |a| a as f64 + 1.0);
	let effect_factor = (1.0 + 0.1 * level(EffectType::HASTE)) * (1.0 - 0.1 * level(EffectType::MINING_FATIGUE));
	let Some(p) = ctx.players.get_mut(player) else { return };
	let item = p.item_in_hand(Hand::Main).cloned();
	let weapon = item.as_ref().map(|item| item.copy_with_count(1));
	let state = p.attachments_mut().get_or_insert_with(CombatState::default);
	let elapsed = if state.last_weapon == weapon {
		state.last_attack.map_or(u64::MAX, |last| ctx.tick.saturating_sub(last))
	} else {
		0
	};
	state.last_weapon = weapon;
	state.last_attack = Some(ctx.tick);
	let speed = (gear::weapon_attribute(item.as_ref(), gear::ATTACK_SPEED, base_attack_speed(style)) * effect_factor).clamp(0.0, 1024.0);
	let strength = (((elapsed as f64 + 0.5) * speed) / 20.0).min(1.0) as f32;
	let full = strength > 0.9;
	let sprint = full && p.is_sprinting();
	let feet = BlockPos::containing(p.position.x, p.position.y, p.position.z);
	let critical = full
		&& !p.is_sprinting()
		&& !p.on_ground
		&& !p.is_flying()
		&& p.fall_distance() > 0.0
		&& p.vehicle().is_none()
		&& !effects::has_effect(ctx, player, EffectType::BLINDNESS)
		&& !ctx.instances.get(instance).and_then(|world| world.get_block(feet)).is_some_and(crate::survival::environment::is_water);
	let p = ctx.players.get(player).unwrap();
	let origin = p.position;
	let sweep = full && !critical && !sprint && p.on_ground && item.as_ref().is_some_and(|i| i.name().ends_with("_sword"));
	let base = gear::weapon_attribute(item.as_ref(), gear::ATTACK_DAMAGE, 1.0).clamp(0.0, 2048.0) as f32;
	let amount = base
		* (0.2 + 0.8 * strength * strength)
		* if critical {
			1.5
		} else {
			1.0
		};
	let source = DamageSource::entity(DamageType::PLAYER_ATTACK, player);
	if ctx.damage(target, amount, source.clone()).is_none() {
		return;
	}
	if critical {
		match target {
			EntityRef::Player(id) => {
				if let Some(p) = ctx.players.get_mut(id) {
					p.play_animation(Animation::CriticalHit);
				}
			}
			EntityRef::Entity(id) => {
				if let Some(e) = ctx.entities.get_mut(id) {
					e.play_animation(Animation::CriticalHit);
				}
			}
		}
	}
	let horizontal = match (style, sprint) {
		(CombatStyle::Modern, false) => 0.4,
		(CombatStyle::Modern, true) => 0.9,
		(CombatStyle::Legacy, false) => 0.35,
		(CombatStyle::Legacy, true) => 0.75,
	};
	knockback(
		ctx,
		target,
		origin,
		horizontal,
		if style == CombatStyle::Legacy {
			0.35
		} else {
			0.4
		},
	);
	if sweep {
		let level = item.as_ref().map_or(0, |item| gear::enchantment(item, 37)) as f32;
		let sweep_damage = 1.0 + level / (level + 1.0) * base;
		let candidates: Vec<_> = projectile::targets(ctx, instance)
			.filter(|other| *other != target && *other != player.into())
			.filter(|other| {
				ctx.position_of(*other).is_some_and(|(_, pos)| {
					(pos.x - position.x).abs() <= 1.3 && (pos.y - position.y).abs() <= 0.5 && (pos.z - position.z).abs() <= 1.3 && (pos.x - origin.x).hypot(pos.z - origin.z) < 3.0
				})
			})
			.collect();
		for other in candidates {
			if ctx.damage(other, sweep_damage, source.clone()).is_some() {
				knockback(ctx, other, origin, 0.4, 0.4);
			}
		}
	}
}

fn knockback(ctx: &mut GameContext, target: EntityRef, from: Vec3, horizontal: f64, vertical: f64) {
	let Some((_, pos)) = ctx.position_of(target) else { return };
	let (x, z) = (pos.x - from.x, pos.z - from.z);
	let length = x.hypot(z);
	if length < 1e-6 {
		return;
	}
	let impulse = Vec3::new(x / length * horizontal, vertical, z / length * horizontal);
	match target {
		EntityRef::Player(id) => {
			if let Some(p) = ctx.players.get_mut(id).filter(|p| !p.is_dead()) {
				p.set_velocity(impulse);
			}
		}
		EntityRef::Entity(id) => {
			if let Some(e) = ctx.entities.get_mut(id).filter(|e| e.physics().is_some()) {
				e.push(impulse);
			}
		}
	}
}

fn block_with_shield(ctx: &mut GameContext, e: &mut EntityDamage) {
	let EntityRef::Player(id) = e.target else { return };
	if e.source.damage_type.is_in_tag("minecraft:bypasses_shield") {
		return;
	}
	let Some(p) = ctx.players.get(id) else { return };
	if !p.active_hand().and_then(|h| p.item_in_hand(h)).is_some_and(|s| s.name() == "minecraft:shield") || p.item_use_start().is_none_or(|start| ctx.tick.saturating_sub(start) < 5) {
		return;
	}
	let Some(from) = e.source.position.or_else(|| e.source.direct.and_then(|a| ctx.position_of(a)).map(|(_, p)| p)) else {
		return;
	};
	let yaw = (p.yaw as f64).to_radians();
	if (from.z - p.position.z) * yaw.cos() - (from.x - p.position.x) * yaw.sin() <= 0.0 {
		return;
	}
	status(ctx, id, EntityStatusEnum::LivingEntity29);
	e.cancel();
	let disable = match e.source.attacker {
		Some(EntityRef::Player(attacker)) if e.source.damage_type == DamageType::PLAYER_ATTACK => {
			ctx.players.get(attacker).and_then(|p| p.item_in_hand(Hand::Main)).map_or(0, gear::shield_disable_ticks)
		}
		_ => 0,
	};
	if disable > 0 {
		ctx.stop_using_item(id);
		if let Some(p) = ctx.players.get_mut(id) {
			p.attachments_mut().get_or_insert_with(CombatState::default).shield_disabled_until = ctx.tick.saturating_add(disable);
			let shield = scaffolding_core::sandstone::protocol_types::datatypes::internal_types::Identifier::minecraft("shield").unwrap();
			p.connection.send(Packet::SetCooldown(SetCooldownPacket::new(shield, VarInt(disable as i32))));
		}
		status(ctx, id, EntityStatusEnum::LivingEntity30);
	}
}

fn status(ctx: &GameContext, id: PlayerId, status: EntityStatusEnum) {
	let Some(p) = ctx.players.get(id) else { return };
	let packet = Packet::EntityEvent(EntityEventPacket::new(p.entity_id(), status));
	for viewer in ctx.players.in_instance(p.instance()).filter(|viewer| viewer.id == id || viewer.can_see(id)) {
		viewer.connection.send(packet.clone());
	}
}

fn totem(ctx: &mut GameContext, e: &mut EntityDeath) {
	let EntityRef::Player(id) = e.target else { return };
	if e.source.damage_type.bypasses_invulnerability() {
		return;
	}
	let Some(p) = ctx.players.get_mut(id) else { return };
	let Some(hand) = [Hand::Main, Hand::Off]
		.into_iter()
		.find(|&hand| p.item_in_hand(hand).is_some_and(|item| item.name() == "minecraft:totem_of_undying"))
	else {
		return;
	};
	let slot = p.hand_slot(hand);
	let remainder = p.item_in_hand(hand).filter(|item| item.count() > 1).map(|item| item.copy_with_count(item.count() - 1));
	status(ctx, id, EntityStatusEnum::LivingEntity35);
	let p = ctx.players.get_mut(id).unwrap();
	p.inventory_mut().set(slot, remainder);
	p.health_mut().set(1.0);
	e.cancel();
	effects::clear_effects(ctx, id);
	for (kind, duration, amplifier) in [(EffectType::REGENERATION, 900, 1), (EffectType::ABSORPTION, 100, 1), (EffectType::FIRE_RESISTANCE, 800, 0)] {
		effects::add_effect(ctx, id, Effect::new(kind, duration, amplifier));
	}
}

#[cfg(test)]
mod duel_tests;
#[cfg(test)]
mod tests;
