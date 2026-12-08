//! A daylight cycle: the sun and the moon move in each instance that has a clock.
//!
//! The core keeps the time of each instance (`Instance::time`), but its clock does not move.
//! This plugin moves it. The day (sunrise to sunset, time of day 0 to 12000) takes
//! `day_length` server ticks, and the night (sunset to sunrise, 12000 to 24000) takes
//! `night_length` server ticks. The vanilla values are 12000 and 12000 (20 minutes for each full
//! day at 20 TPS).
//!
//! ```ignore
//! Server::builder(config).plugin(DaylightCyclePlugin::new().day_length(18000).night_length(6000))
//! ```
//!
//! The plugin does not change:
//! - Instances with no clock (the nether).
//! - Instances with the `FixedTime` attachment. Their time stays at its value.
//!
//! The mobs of `scaffolding-vanilla` follow the clock: monsters spawn at night, and undead mobs
//! burn in the day (unless `MobRules::sky_darkness` has a fixed value). The vanilla `/time`
//! command of `VanillaCommandsPlugin` sets the clock, and the cycle continues from the new time.
//!
//! The settings are also a resource (`DaylightConfig`), so other plugins can change them while
//! the server runs. `DaylightConfig` can come from a config file with serde.
//!
//! The `scaffolding` crate has it as `scaffolding::daylight` with the `daylight` feature.

use scaffolding_core::event::{Priority, ServerTick};
use scaffolding_core::game::GameContext;
use scaffolding_core::instance::time::{DAY_LENGTH, SUNSET};
use scaffolding_core::plugin::Plugin;
use serde::{Deserialize, Serialize};

/// The vanilla length of the day and of the night, in server ticks.
pub const VANILLA_HALF_DAY: u32 = 12000;

/// The settings of the daylight cycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DaylightConfig {
	/// The server ticks from sunrise to sunset. 0 is the same as 1. The default is 12000.
	pub day_length: u32,
	/// The server ticks from sunset to sunrise. 0 is the same as 1. The default is 12000.
	pub night_length: u32,
	/// The time of day (0 to 23999) that each instance gets when the plugin first sees it. `None`
	/// keeps the time of the instance. The default is `None`.
	pub start_time: Option<i64>,
	/// Stop the clock of an instance while it has no players. The default is false.
	pub pause_when_empty: bool,
	/// Stop all clocks. The default is false.
	pub paused: bool,
}

impl Default for DaylightConfig {
	fn default() -> Self {
		Self {
			day_length: VANILLA_HALF_DAY,
			night_length: VANILLA_HALF_DAY,
			start_time: None,
			pause_when_empty: false,
			paused: false,
		}
	}
}

impl DaylightConfig {
	/// The clock ticks for each server tick, at a time of day.
	pub fn rate_at(&self, time_of_day: i64) -> f32 {
		let length = if time_of_day.rem_euclid(DAY_LENGTH) < SUNSET {
			self.day_length
		} else {
			self.night_length
		};
		SUNSET as f32 / length.max(1) as f32
	}
}

/// Put this on an instance (`instance.attach(FixedTime)`) to keep the daylight cycle away from
/// it. Its clock keeps the rate that it has: set the rate to 0 to stop it.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixedTime;

/// The plugin puts this on each instance that it saw, so that it sets `start_time` only once.
struct Seen;

/// Moves the clock of each instance. See the crate documentation.
#[derive(Debug, Clone, Default)]
pub struct DaylightCyclePlugin {
	pub config: DaylightConfig,
}

impl DaylightCyclePlugin {
	/// Creates the plugin with the default settings.
	pub fn new() -> Self {
		Self::default()
	}

	/// Use the settings from a config file.
	pub fn with_config(config: DaylightConfig) -> Self {
		Self {
			config,
		}
	}

	/// The server ticks from sunrise to sunset.
	pub fn day_length(mut self, ticks: u32) -> Self {
		self.config.day_length = ticks;
		self
	}

	/// The server ticks from sunset to sunrise.
	pub fn night_length(mut self, ticks: u32) -> Self {
		self.config.night_length = ticks;
		self
	}

	/// The time of day that each instance gets when the plugin first sees it.
	pub fn start_time(mut self, time_of_day: i64) -> Self {
		self.config.start_time = Some(time_of_day);
		self
	}

	/// Stop the clock of an instance while it has no players.
	pub fn pause_when_empty(mut self, pause: bool) -> Self {
		self.config.pause_when_empty = pause;
		self
	}
}

impl Plugin for DaylightCyclePlugin {
	fn name(&self) -> &str {
		"daylight_cycle"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.resources.insert(self.config.clone());
		// LOW: other plugins can change the time first in this tick, and the plugin then sets the
		// rate for the new time.
		ctx.events.listen::<ServerTick>().priority(Priority::LOW).handle(|ctx, _| tick(ctx));
	}
}

/// Set the rate of the clock of each instance for the day or the night.
fn tick(ctx: &mut GameContext) {
	let Some(config) = ctx.resources.get::<DaylightConfig>().cloned() else { return };
	let occupied: Vec<_> = if config.pause_when_empty {
		ctx.players.values().map(|p| p.instance()).collect()
	} else {
		Vec::new()
	};
	for (id, instance) in ctx.instances.iter_mut() {
		if instance.dimension_type.clock_id().is_none() || instance.get::<FixedTime>().is_some() {
			continue;
		}
		if instance.attach(Seen).is_none()
			&& let Some(start) = config.start_time
		{
			instance.time_mut().set_time_of_day(start);
		}
		let time = instance.time_mut();
		let stopped = config.paused || (config.pause_when_empty && !occupied.contains(&id));
		let rate = if stopped {
			0.0
		} else {
			config.rate_at(time.time_of_day())
		};
		time.set_rate(rate);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::time::{MIDNIGHT, NOON};

	#[test]
	fn vanilla_rate_is_one() {
		let config = DaylightConfig::default();
		assert_eq!(config.rate_at(NOON), 1.0);
		assert_eq!(config.rate_at(MIDNIGHT), 1.0);
	}

	#[test]
	fn day_and_night_have_their_own_rates() {
		let config = DaylightConfig {
			day_length: 24000,
			night_length: 6000,
			..Default::default()
		};
		assert_eq!(config.rate_at(NOON), 0.5);
		assert_eq!(config.rate_at(MIDNIGHT), 2.0);
		assert_eq!(config.rate_at(DAY_LENGTH + NOON), 0.5, "the next day");
	}

	#[test]
	fn zero_length_is_one_tick() {
		let config = DaylightConfig {
			day_length: 0,
			..Default::default()
		};
		assert_eq!(config.rate_at(NOON), SUNSET as f32);
	}

	#[test]
	fn config_from_toml() {
		let config: DaylightConfig = toml::from_str("day_length = 6000\nstart_time = 0").unwrap();
		assert_eq!(config.day_length, 6000);
		assert_eq!(config.night_length, VANILLA_HALF_DAY);
		assert_eq!(config.start_time, Some(0));
	}
}
