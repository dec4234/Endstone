//! The vanilla hurt cooldown (the invulnerability time after damage).
//!
//! After damage, a player or an entity takes no more damage for `HURT_COOLDOWN_TICKS` ticks,
//! except damage that is more than the last damage: then it takes only the difference. The damage
//! types in the vanilla tag `bypasses_cooldown` ignore the cooldown.
//!
//! The cooldown uses the damage before armor and resistance, like vanilla: it runs at
//! `Priority::LOW`, after the attack damage rules (`LOWEST`) and before armor (`NORMAL`).

use crate::effects::{attachments, attachments_mut};
use scaffolding_core::event::EntityDamage;
use scaffolding_core::{Cancellable, EntityRef, GameContext, Priority};

/// The ticks after damage when the target takes only damage that is higher (vanilla: the
/// invulnerable time of 20 ticks, with damage when it is 10 or less).
pub const HURT_COOLDOWN_TICKS: u64 = 10;

/// The last damage of a player or an entity (an attachment).
#[derive(Debug, Default, Clone, Copy)]
pub struct HurtTime {
	/// The tick of the last damage that started a cooldown.
	pub last_tick: Option<u64>,
	/// The last damage (before armor), for the "only more damage" rule.
	pub last_amount: f32,
	/// The damage of the current event, before the change of this rule, and whether the event
	/// is in a cooldown. The `MONITOR` listener keeps it if no listener cancels the event.
	pending: Option<(f32, bool)>,
}

impl HurtTime {
	/// True if the target is in the cooldown at `tick`.
	pub fn in_cooldown(&self, tick: u64) -> bool {
		self.last_tick.is_some_and(|last| tick.saturating_sub(last) < HURT_COOLDOWN_TICKS)
	}
}

/// The hurt time of a player or an entity.
pub fn hurt_time(ctx: &GameContext, target: impl Into<EntityRef>) -> Option<HurtTime> {
	attachments(ctx, target.into())?.get::<HurtTime>().copied()
}

/// Start no cooldown for the next damage (for example after a respawn).
pub fn reset(ctx: &mut GameContext, target: impl Into<EntityRef>) {
	if let Some(a) = attachments_mut(ctx, target.into()) {
		a.remove::<HurtTime>();
	}
}

pub(crate) fn listen(ctx: &mut GameContext) {
	ctx.events.listen::<EntityDamage>().priority(Priority::LOW).ignore_cancelled().handle(|ctx, e| {
		if e.source.damage_type.is_in_tag("minecraft:bypasses_cooldown") {
			return;
		}
		let tick = ctx.tick;
		let Some(a) = attachments_mut(ctx, e.target) else { return };
		let state = a.get_or_insert_with(HurtTime::default);
		if state.in_cooldown(tick) {
			if e.amount <= state.last_amount {
				state.pending = None;
				e.cancel();
				return;
			}
			state.pending = Some((e.amount, true));
			e.amount -= state.last_amount;
		} else {
			state.pending = Some((e.amount, false));
		}
	});
	ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		let tick = ctx.tick;
		let Some(state) = attachments_mut(ctx, e.target).and_then(|a| a.get_mut::<HurtTime>()) else {
			return;
		};
		if let Some((amount, in_cooldown)) = state.pending.take() {
			state.last_amount = amount;
			if !in_cooldown {
				state.last_tick = Some(tick);
			}
		}
	});
}
