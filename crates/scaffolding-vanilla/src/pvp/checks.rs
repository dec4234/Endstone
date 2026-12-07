//! Optional combat checks: reach and attack rate.
//!
//! `PvpPlugin` uses the vanilla server rule for melee reach: the interaction range (3 blocks, 5
//! in creative mode) plus 3 blocks for latency. That rule is lenient, so a validation plugin can
//! use the helpers here for a stricter check, or enable `CombatChecksPlugin`.
//!
//! `CombatChecksPlugin` cancels a `PlayerAttackEntity` that is too far or too fast, and fires
//! `CombatCheckFailed` first, so a plugin can log it, count it, or allow the attack (cancel the
//! `CombatCheckFailed` event).
//!
//! The reach check can go back in time: a player target is also checked at its positions from
//! the last ticks (`Player::movement_samples`), so latency does not make a fair hit fail.

use super::projectile;
use scaffolding_core::entity::Aabb;
use scaffolding_core::event::{Event, PlayerAttackEntity};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{Cancellable, EntityRef, GameContext, InstanceId, PlayerId, Plugin, Priority, Vec3};
use std::collections::VecDeque;

/// The vanilla entity interaction range of a player in survival and adventure mode.
pub const SURVIVAL_REACH: f64 = 3.0;
/// The vanilla entity interaction range of a player in creative mode.
pub const CREATIVE_REACH: f64 = 5.0;
/// The extra distance that the vanilla server allows for an attack (latency and movement).
pub const VANILLA_REACH_BUFFER: f64 = 3.0;

/// The vanilla entity interaction range of a player (3, or 5 in creative mode).
pub fn interaction_range(ctx: &GameContext, player: PlayerId) -> f64 {
	match ctx.players.get(player).map(|p| p.game_mode) {
		Some(GameMode::Creative) => CREATIVE_REACH,
		_ => SURVIVAL_REACH,
	}
}

fn box_distance(eye: Vec3, b: Aabb) -> f64 {
	projectile::distance_squared(eye, b).sqrt()
}

/// The distance from the eyes of `player` to the bounding box of `target` now. `None` if one of
/// them is gone or they are in different instances.
pub fn reach_distance(ctx: &GameContext, player: PlayerId, target: EntityRef) -> Option<f64> {
	reach_distance_rewind(ctx, player, target, 0)
}

/// The smallest distance from the eyes of `player` to the bounding box of `target`, now and at
/// the positions of a player target in the last `rewind_ticks` ticks (its movement samples).
pub fn reach_distance_rewind(ctx: &GameContext, player: PlayerId, target: EntityRef, rewind_ticks: u64) -> Option<f64> {
	let p = ctx.players.get(player)?;
	let (instance, _) = ctx.position_of(target)?;
	if instance != p.instance() {
		return None;
	}
	let eye = p.eye_position();
	let now = projectile::bounds(ctx, target)?;
	let mut best = box_distance(eye, now);
	if let EntityRef::Player(id) = target
		&& rewind_ticks > 0
		&& let Some(t) = ctx.players.get(id)
	{
		let (width, height) = (now.max.x - now.min.x, now.max.y - now.min.y);
		let since = ctx.tick.saturating_sub(rewind_ticks);
		for sample in t.movement_samples().rev().take_while(|s| s.tick >= since) {
			best = best.min(box_distance(eye, Aabb::of_entity(sample.position, width, height)));
		}
	}
	Some(best)
}

/// True if `target` is within `reach` of the eyes of `player` (see `reach_distance`).
pub fn within_reach(ctx: &GameContext, player: PlayerId, target: EntityRef, reach: f64) -> bool {
	reach_distance(ctx, player, target).is_some_and(|d| d <= reach)
}

/// The vanilla server rule for an attack: the interaction range plus `VANILLA_REACH_BUFFER`.
pub fn within_vanilla_reach(ctx: &GameContext, player: PlayerId, target: EntityRef) -> bool {
	within_reach(ctx, player, target, interaction_range(ctx, player) + VANILLA_REACH_BUFFER)
}

/// The ticks of the recent attacks of a player (an attachment), oldest first. `CombatChecksPlugin`
/// records them; another plugin can call `record_attack`.
#[derive(Debug, Default, Clone)]
pub struct AttackHistory {
	ticks: VecDeque<u64>,
}

impl AttackHistory {
	/// The number of attacks in the last `ticks` ticks (with the current tick).
	pub fn count_since(&self, now: u64, ticks: u64) -> usize {
		let since = now.saturating_sub(ticks.saturating_sub(1));
		self.ticks.iter().rev().take_while(|t| **t >= since).count()
	}

	/// The ticks of the recent attacks, oldest first.
	pub fn ticks(&self) -> impl Iterator<Item = u64> + '_ {
		self.ticks.iter().copied()
	}
}

/// The most attacks that `AttackHistory` keeps.
const HISTORY: usize = 64;

/// Record an attack of a player now.
pub fn record_attack(ctx: &mut GameContext, player: PlayerId) {
	let tick = ctx.tick;
	let Some(p) = ctx.players.get_mut(player) else { return };
	let history = p.attachments_mut().get_or_insert_with(AttackHistory::default);
	if history.ticks.len() >= HISTORY {
		history.ticks.pop_front();
	}
	history.ticks.push_back(tick);
}

/// The attacks of a player in the last second (20 ticks).
pub fn attacks_per_second(ctx: &GameContext, player: PlayerId) -> usize {
	ctx.players.get(player).and_then(|p| p.get::<AttackHistory>()).map_or(0, |h| h.count_since(ctx.tick, 20))
}

/// Which check failed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CombatCheck {
	/// The target was too far: the distance (with the rewind) and the limit.
	Reach { distance: f64, max: f64 },
	/// Too many attacks: the attacks in the last second (with this one) and the limit.
	AttackRate { per_second: usize, max: usize },
}

/// A `CombatChecksPlugin` check failed for an attack. The plugin cancels the attack after this
/// event; cancel this event to allow the attack.
#[derive(Debug, Clone)]
pub struct CombatCheckFailed {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub target: EntityRef,
	pub check: CombatCheck,
	cancelled: bool,
}

impl Event for CombatCheckFailed {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}

impl Cancellable for CombatCheckFailed {
	fn set_cancelled(&mut self, cancelled: bool) {
		self.cancelled = cancelled;
	}
}

/// Optional reach and attack rate checks for `PlayerAttackEntity` (see the module documentation).
#[derive(Debug, Clone, Copy)]
pub struct CombatChecksPlugin {
	/// The most reach in survival and adventure mode, from the eyes to the bounding box. `None`
	/// turns the check off. Creative mode players get 2 blocks more, like vanilla.
	pub max_reach: Option<f64>,
	/// The positions of a player target from this many ticks ago also count (latency). The
	/// plugin adds the latency of the attacker (in ticks) to it.
	pub rewind_ticks: u64,
	/// The most attacks in one second. `None` turns the check off. A vanilla client cannot send
	/// more than 20 (one each tick).
	pub max_attacks_per_second: Option<usize>,
}

impl Default for CombatChecksPlugin {
	/// A reach of 3.4 blocks with 2 ticks of rewind, and 20 attacks each second.
	fn default() -> Self {
		Self {
			max_reach: Some(3.4),
			rewind_ticks: 2,
			max_attacks_per_second: Some(20),
		}
	}
}

impl Plugin for CombatChecksPlugin {
	fn name(&self) -> &str {
		"vanilla-combat-checks"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let rules = *self;
		// Before `PvpPlugin` (MONITOR), so a cancelled attack does no damage.
		ctx.events.listen::<PlayerAttackEntity>().priority(Priority::HIGH).ignore_cancelled().handle(move |ctx, e| {
			record_attack(ctx, e.player);
			let mut failed = Vec::new();
			if let Some(max) = rules.max_reach {
				let max = max + interaction_range(ctx, e.player) - SURVIVAL_REACH;
				let latency = ctx.players.get(e.player).map_or(0, |p| p.latency().max(0) as u64 / 50);
				if let Some(distance) = reach_distance_rewind(ctx, e.player, e.target, rules.rewind_ticks + latency)
					&& distance > max
				{
					failed.push(CombatCheck::Reach {
						distance,
						max,
					});
				}
			}
			if let Some(max) = rules.max_attacks_per_second {
				let per_second = attacks_per_second(ctx, e.player);
				if per_second > max {
					failed.push(CombatCheck::AttackRate {
						per_second,
						max,
					});
				}
			}
			for check in failed {
				let mut event = CombatCheckFailed {
					player: e.player,
					instance: e.instance,
					target: e.target,
					check,
					cancelled: false,
				};
				ctx.fire(&mut event);
				if !event.is_cancelled() {
					e.cancel();
				}
			}
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn history_counts_the_last_ticks() {
		let mut history = AttackHistory::default();
		history.ticks.extend([1, 5, 10, 21, 25]);
		assert_eq!(history.count_since(25, 20), 3, "ticks 6 to 25");
		assert_eq!(history.count_since(25, 1), 1);
		assert_eq!(history.count_since(100, 20), 0);
	}
}
