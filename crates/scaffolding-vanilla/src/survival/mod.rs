//! The vanilla survival rules: fall damage, hunger, eating, the damage of the world (drowning,
//! fire, lava, suffocation, the void, cactus, sweet berry bushes, magma and campfires), the
//! hurt cooldown, and the status effects (see `effects`).
//!
//! `SurvivalPlugin` adds all of them. Each part has a flag, so a minigame can keep only the parts
//! that it needs (for example fall damage and no hunger).
//!
//! The rules apply to players in survival and adventure mode (the core gives no damage to players
//! in creative and spectator mode), and to the living entities with physics
//! (`Entity::with_physics`). An entity with no physics (for example an NPC that stands still) is
//! not checked, so it costs no time.

pub mod environment;
pub mod fall;
pub mod food;
pub mod frost;
pub mod hunger;
pub mod hurt;

use crate::effects;
use scaffolding_core::event::{EntityDeath, ServerTick};
use scaffolding_core::{EntityRef, GameContext, Plugin, Priority};

/// The difficulty of the game. Hunger uses it: in peaceful, the food does not go down and the
/// health and the food come back; the starvation damage stops at 10 health in easy and at 1
/// health in normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
	Peaceful,
	Easy,
	#[default]
	Normal,
	Hard,
}

/// The vanilla survival rules. All parts are on by default.
///
/// - `fall_damage` (vanilla game rule `fall_damage`): damage after a fall of more than 3 blocks.
/// - `hunger`: exhaustion from movement, attacks, block breaks and damage takes the saturation
///   and then the food. No food gives starvation damage.
/// - `natural_regeneration` (game rule `natural_regeneration`): health comes back with high food.
/// - `eating`: food, milk and honey bottles (the item use time, the food values, the effects of
///   the food and the bowl or the bottle after it).
/// - `drowning` (game rule `drowning_damage`): the air goes down under water.
/// - `fire_damage` (game rule `fire_damage`): fire, lava and burning.
/// - `suffocation`: damage in a solid block.
/// - `void_damage`: damage below the world. Entities with no health fall out of the world and
///   are removed.
/// - `contact_damage`: cactus, sweet berry bushes, magma blocks and campfires.
/// - `freezing`: powder snow freezes players and mobs (see `environment`).
/// - `frost_walker`: Frost Walker boots freeze water into frosted ice, which melts later (see
///   `frost`).
/// - `effects`: the status effects tick, with the vanilla rules (see `effects`).
/// - `hurt_cooldown`: the vanilla invulnerability time after damage (see `hurt`). The other
///   damage rules need it: without it, lava gives damage in each tick.
#[derive(Debug, Clone)]
pub struct SurvivalPlugin {
	pub difficulty: Difficulty,
	pub fall_damage: bool,
	pub hunger: bool,
	pub natural_regeneration: bool,
	pub eating: bool,
	pub drowning: bool,
	pub fire_damage: bool,
	pub suffocation: bool,
	pub void_damage: bool,
	pub contact_damage: bool,
	pub freezing: bool,
	pub frost_walker: bool,
	pub effects: bool,
	pub hurt_cooldown: bool,
}

impl Default for SurvivalPlugin {
	fn default() -> Self {
		Self {
			difficulty: Difficulty::Normal,
			fall_damage: true,
			hunger: true,
			natural_regeneration: true,
			eating: true,
			drowning: true,
			fire_damage: true,
			suffocation: true,
			void_damage: true,
			contact_damage: true,
			freezing: true,
			frost_walker: true,
			effects: true,
			hurt_cooldown: true,
		}
	}
}

impl SurvivalPlugin {
	pub fn new() -> Self {
		Self::default()
	}

	/// All parts off. Turn on the parts that a minigame needs.
	pub fn none() -> Self {
		Self {
			difficulty: Difficulty::Normal,
			fall_damage: false,
			hunger: false,
			natural_regeneration: false,
			eating: false,
			drowning: false,
			fire_damage: false,
			suffocation: false,
			void_damage: false,
			contact_damage: false,
			freezing: false,
			frost_walker: false,
			effects: false,
			hurt_cooldown: false,
		}
	}

	pub fn difficulty(mut self, difficulty: Difficulty) -> Self {
		self.difficulty = difficulty;
		self
	}

	pub fn fall_damage(mut self, on: bool) -> Self {
		self.fall_damage = on;
		self
	}

	pub fn hunger(mut self, on: bool) -> Self {
		self.hunger = on;
		self
	}

	pub fn natural_regeneration(mut self, on: bool) -> Self {
		self.natural_regeneration = on;
		self
	}

	pub fn eating(mut self, on: bool) -> Self {
		self.eating = on;
		self
	}

	pub fn drowning(mut self, on: bool) -> Self {
		self.drowning = on;
		self
	}

	pub fn fire_damage(mut self, on: bool) -> Self {
		self.fire_damage = on;
		self
	}

	pub fn suffocation(mut self, on: bool) -> Self {
		self.suffocation = on;
		self
	}

	pub fn void_damage(mut self, on: bool) -> Self {
		self.void_damage = on;
		self
	}

	pub fn contact_damage(mut self, on: bool) -> Self {
		self.contact_damage = on;
		self
	}

	pub fn freezing(mut self, on: bool) -> Self {
		self.freezing = on;
		self
	}

	pub fn frost_walker(mut self, on: bool) -> Self {
		self.frost_walker = on;
		self
	}

	pub fn effects(mut self, on: bool) -> Self {
		self.effects = on;
		self
	}

	pub fn hurt_cooldown(mut self, on: bool) -> Self {
		self.hurt_cooldown = on;
		self
	}

	fn environment_on(&self) -> bool {
		self.drowning || self.fire_damage || self.suffocation || self.void_damage || self.contact_damage || self.fall_damage || self.freezing
	}
}

/// The rules of the enabled `SurvivalPlugin`, in `ctx.resources`. A plugin can change them while
/// the server runs (for example the difficulty).
#[derive(Debug, Clone)]
pub struct SurvivalRules(pub SurvivalPlugin);

impl SurvivalRules {
	pub fn get(ctx: &GameContext) -> Option<&SurvivalPlugin> {
		ctx.resources.get::<SurvivalRules>().map(|r| &r.0)
	}

	pub fn get_mut(ctx: &mut GameContext) -> Option<&mut SurvivalPlugin> {
		ctx.resources.get_mut::<SurvivalRules>().map(|r| &mut r.0)
	}
}

impl Plugin for SurvivalPlugin {
	fn name(&self) -> &str {
		"vanilla-survival"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.resources.insert(SurvivalRules(self.clone()));
		if self.hurt_cooldown {
			hurt::listen(ctx);
		}
		if self.effects {
			effects::listen(ctx);
		}
		if self.fall_damage {
			fall::listen(ctx);
		}
		if self.hunger {
			hunger::listen(ctx);
		}
		if self.eating {
			food::listen(ctx);
		}

		ctx.events.on(|ctx: &mut GameContext, _: &mut ServerTick| {
			let Some(rules) = SurvivalRules::get(ctx).cloned() else { return };
			if rules.effects {
				effects::tick_effects(ctx);
			}
			if rules.environment_on() {
				environment::tick(ctx, &rules);
			}
			if rules.hunger || rules.natural_regeneration {
				hunger::tick(ctx, &rules);
			}
			if rules.eating {
				food::tick(ctx);
			}
			if rules.frost_walker {
				frost::tick(ctx);
			}
		});

		// A dead player loses its effects, its fire, its exhaustion and its hurt cooldown, and it
		// gets its air back.
		ctx.events.listen::<EntityDeath>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
			effects::forget_effects(ctx, e.target);
			environment::reset(ctx, e.target);
			hurt::reset(ctx, e.target);
			if let EntityRef::Player(id) = e.target {
				hunger::reset(ctx, id);
				food::stop_eating(ctx, id);
			}
		});
	}
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod world_tests;
