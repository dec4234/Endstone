//! Hunger: exhaustion, saturation, food, natural regeneration and starvation.
//!
//! The vanilla `FoodData` rules. Actions add exhaustion: sprinting (0.1 for each block), swimming
//! (0.01 for each block), jumps (0.05, or 0.2 with sprinting), attacks (0.1), block breaks
//! (0.005) and damage (the exhaustion of the damage type). At 4 exhaustion, the saturation goes
//! down by 1, or the food when there is no saturation.
//!
//! With natural regeneration, full food and saturation heal fast (up to 1 health each 10 ticks),
//! and 18 or more food heals 1 health each 80 ticks. With no food, the player takes 1
//! starvation damage each 80 ticks (down to 10 health in easy, 1 health in normal, and to death in
//! hard). In peaceful, the food does not go down, and the health and the food come back.

use crate::survival::environment::is_water;
use crate::survival::{Difficulty, SurvivalPlugin, SurvivalRules};
use scaffolding_core::entity::damage::DamageSource;
use scaffolding_core::event::{BlockBreak, EntityDamage, PlayerAttackEntity, PlayerMove};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{BlockPos, EntityRef, GameContext, PlayerId, Priority};

/// The exhaustion that takes 1 saturation or 1 food.
pub const EXHAUSTION_PER_FOOD: f32 = 4.0;
/// The largest exhaustion.
pub const MAX_EXHAUSTION: f32 = 40.0;

pub const SPRINT_EXHAUSTION_PER_BLOCK: f32 = 0.1;
pub const SWIM_EXHAUSTION_PER_BLOCK: f32 = 0.01;
pub const JUMP_EXHAUSTION: f32 = 0.05;
pub const SPRINT_JUMP_EXHAUSTION: f32 = 0.2;
pub const ATTACK_EXHAUSTION: f32 = 0.1;
pub const BLOCK_BREAK_EXHAUSTION: f32 = 0.005;

/// The hunger state of a player that the core does not keep (an attachment): the exhaustion and
/// the regeneration timer.
#[derive(Debug, Default, Clone, Copy)]
pub struct FoodState {
	pub exhaustion: f32,
	timer: u32,
}

fn takes_hunger(ctx: &GameContext, player: PlayerId) -> bool {
	ctx.players.get(player).is_some_and(|p| !p.is_dead() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure))
}

/// The exhaustion of a player (0 to `MAX_EXHAUSTION`).
pub fn exhaustion(ctx: &GameContext, player: PlayerId) -> f32 {
	ctx.players.get(player).and_then(|p| p.get::<FoodState>()).map_or(0.0, |s| s.exhaustion)
}

/// Add exhaustion to a player in survival or adventure mode (vanilla `causeFoodExhaustion`).
pub fn add_exhaustion(ctx: &mut GameContext, player: PlayerId, amount: f32) {
	if !amount.is_finite() || amount <= 0.0 || !takes_hunger(ctx, player) {
		return;
	}
	let Some(p) = ctx.players.get_mut(player) else { return };
	let state = p.attachments_mut().get_or_insert_with(FoodState::default);
	state.exhaustion = (state.exhaustion + amount).min(MAX_EXHAUSTION);
}

/// Add food and saturation (vanilla `FoodData.add`): the food goes up to 20, and the saturation
/// goes up to the new food level.
pub fn eat(ctx: &mut GameContext, player: PlayerId, nutrition: i32, saturation: f32) {
	let Some(p) = ctx.players.get_mut(player) else { return };
	let food = (p.food() + nutrition).clamp(0, 20);
	p.set_food(food);
	p.set_saturation((p.saturation() + saturation).clamp(0.0, food as f32));
}

/// Remove the exhaustion and the timer (after a death).
pub(crate) fn reset(ctx: &mut GameContext, player: PlayerId) {
	if let Some(p) = ctx.players.get_mut(player) {
		p.detach::<FoodState>();
	}
}

/// One tick of the food of all players (vanilla `FoodData.tick` and the peaceful part of
/// `Player.aiStep`).
pub(crate) fn tick(ctx: &mut GameContext, rules: &SurvivalPlugin) {
	let players: Vec<PlayerId> = ctx.players.iter().map(|(id, _)| id).collect();
	for id in players {
		if takes_hunger(ctx, id) {
			tick_player(ctx, id, rules);
		}
	}
}

fn tick_player(ctx: &mut GameContext, id: PlayerId, rules: &SurvivalPlugin) {
	let tick = ctx.tick;
	let peaceful = rules.difficulty == Difficulty::Peaceful;
	if peaceful && rules.natural_regeneration {
		if tick.is_multiple_of(20) {
			ctx.heal(id, 1.0);
		}
		if tick.is_multiple_of(10)
			&& let Some(p) = ctx.players.get_mut(id)
			&& p.food() < 20
		{
			p.set_food(p.food() + 1);
		}
	}

	let Some(p) = ctx.players.get_mut(id) else { return };
	let (mut food, mut saturation) = (p.food(), p.saturation());
	let (health, max) = (p.health().current(), p.health().max());
	let state = p.attachments_mut().get_or_insert_with(FoodState::default);

	if rules.hunger && state.exhaustion > EXHAUSTION_PER_FOOD {
		state.exhaustion -= EXHAUSTION_PER_FOOD;
		if saturation > 0.0 {
			saturation = (saturation - 1.0).max(0.0);
		} else if !peaceful {
			food = (food - 1).max(0);
		}
	}

	let hurt = health < max;
	let regen = rules.natural_regeneration;
	let mut heal = 0.0;
	let mut exhaust = 0.0;
	let mut starve = false;
	if regen && saturation > 0.0 && hurt && food >= 20 {
		state.timer += 1;
		if state.timer >= 10 {
			let amount = saturation.min(6.0);
			heal = amount / 6.0;
			exhaust = amount;
			state.timer = 0;
		}
	} else if regen && food >= 18 && hurt {
		state.timer += 1;
		if state.timer >= 80 {
			heal = 1.0;
			exhaust = 6.0;
			state.timer = 0;
		}
	} else if rules.hunger && food <= 0 {
		state.timer += 1;
		if state.timer >= 80 {
			starve = match rules.difficulty {
				Difficulty::Hard => true,
				Difficulty::Normal => health > 1.0,
				Difficulty::Easy => health > 10.0,
				Difficulty::Peaceful => false,
			};
			state.timer = 0;
		}
	} else {
		state.timer = 0;
	}
	p.set_food(food);
	p.set_saturation(saturation);

	if heal > 0.0 {
		ctx.heal(id, heal);
		if rules.hunger {
			add_exhaustion(ctx, id, exhaust);
		}
	}
	if starve {
		ctx.damage(id, 1.0, DamageSource::new(scaffolding_core::entity::DamageType::STARVE));
	}
}

/// The exhaustion of actions: movement, jumps, attacks, block breaks and damage.
pub(crate) fn listen(ctx: &mut GameContext) {
	ctx.events.listen::<PlayerMove>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		let Some(p) = ctx.players.get(e.player) else { return };
		let (was_on_ground, sprinting, instance) = (p.on_ground, p.is_sprinting(), p.instance());
		let (from, to) = (e.from.position, e.to.position);
		let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
		// Like vanilla, a jump is a move up from the ground to the air.
		if was_on_ground && !e.on_ground && dy > 0.0 {
			add_exhaustion(
				ctx,
				e.player,
				if sprinting {
					SPRINT_JUMP_EXHAUSTION
				} else {
					JUMP_EXHAUSTION
				},
			);
		}
		let horizontal = (dx * dx + dz * dz).sqrt() as f32;
		if horizontal <= 0.0 && dy == 0.0 {
			return;
		}
		let feet = ctx.instances.get(instance).and_then(|i| i.get_block(BlockPos::containing(to.x, to.y, to.z)));
		let eyes = ctx.instances.get(instance).and_then(|i| i.get_block(BlockPos::containing(to.x, to.y + 1.62, to.z)));
		// Vanilla counts the distance in centimeters.
		let centimeters = |d: f32| (d * 100.0).round() * 0.01;
		if eyes.is_some_and(is_water) {
			let distance = ((dx * dx + dy * dy + dz * dz).sqrt()) as f32;
			add_exhaustion(ctx, e.player, SWIM_EXHAUSTION_PER_BLOCK * centimeters(distance));
		} else if feet.is_some_and(is_water) {
			add_exhaustion(ctx, e.player, SWIM_EXHAUSTION_PER_BLOCK * centimeters(horizontal));
		} else if e.on_ground && sprinting {
			add_exhaustion(ctx, e.player, SPRINT_EXHAUSTION_PER_BLOCK * centimeters(horizontal));
		}
	});
	ctx.events.listen::<PlayerAttackEntity>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		add_exhaustion(ctx, e.player, ATTACK_EXHAUSTION);
	});
	ctx.events.listen::<BlockBreak>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		add_exhaustion(ctx, e.player, BLOCK_BREAK_EXHAUSTION);
	});
	ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		let EntityRef::Player(id) = e.target else { return };
		if SurvivalRules::get(ctx).is_none_or(|r| !r.hunger) {
			return;
		}
		if let Some(info) = ctx.damage_types.info(e.source.damage_type) {
			add_exhaustion(ctx, id, info.exhaustion);
		}
	});
}
