//! The time of an instance: the world age and the clock of the sky (the time of day).
//!
//! The clock counts ticks. One full day is `DAY_LENGTH` (24000) clock ticks: 0 is sunrise, 6000
//! is noon, 12000 is sunset and 18000 is midnight. Each server tick, the clock moves `rate` clock
//! ticks. The sync pass sends the clock and the rate to the players in the instance, and the
//! client moves its sky at the same rate between two updates.
//!
//! The core has no daylight cycle: the default rate is 0, so the time stays at the same value.
//! A plugin sets the rate or the time (for example `scaffolding-daylight`).
//!
//! ```ignore
//! let time = ctx.instances.get_mut(id).unwrap().time_mut();
//! time.set_time_of_day(time::NOON);
//! time.set_rate(1.0);
//! ```

/// The clock ticks of one full day (vanilla: 24000).
pub const DAY_LENGTH: i64 = 24000;
/// The time of day at sunrise.
pub const SUNRISE: i64 = 0;
/// The time of day at noon.
pub const NOON: i64 = 6000;
/// The time of day at sunset.
pub const SUNSET: i64 = 12000;
/// The time of day at midnight.
pub const MIDNIGHT: i64 = 18000;

/// The world age and the clock of the sky. The default time is noon, with a rate of 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldTime {
	/// The ticks since the instance was made.
	age: i64,
	/// The clock, in whole ticks. It counts all days, so it can be more than `DAY_LENGTH`.
	time: i64,
	/// The part of a clock tick, from 0 (inclusive) to 1 (exclusive).
	fraction: f32,
	/// The clock ticks for each server tick.
	rate: f32,
	/// This number changes when a plugin sets the time or the rate, so that the sync pass sends
	/// the change at once.
	revision: u64,
}

impl Default for WorldTime {
	fn default() -> Self {
		Self {
			age: 0,
			time: NOON,
			fraction: 0.0,
			rate: 0.0,
			revision: 0,
		}
	}
}

impl WorldTime {
	/// The ticks since the instance was made (the vanilla game time). Commands do not change it.
	pub fn age(&self) -> i64 {
		self.age
	}

	/// The clock, in ticks, with all days.
	pub fn time(&self) -> i64 {
		self.time
	}

	/// The part of a clock tick, from 0 (inclusive) to 1 (exclusive).
	pub fn fraction(&self) -> f32 {
		self.fraction
	}

	/// The time of day, from 0 (inclusive) to `DAY_LENGTH` (exclusive).
	pub fn time_of_day(&self) -> i64 {
		self.time.rem_euclid(DAY_LENGTH)
	}

	/// The number of full days.
	pub fn day(&self) -> i64 {
		self.time.div_euclid(DAY_LENGTH)
	}

	/// True from sunrise (0) to sunset (12000). See `is_night`.
	pub fn is_day(&self) -> bool {
		self.time_of_day() < SUNSET
	}

	/// True from sunset (12000) to the next sunrise.
	pub fn is_night(&self) -> bool {
		!self.is_day()
	}

	/// The clock ticks for each server tick. 0 stops the clock, 1 is the vanilla speed.
	pub fn rate(&self) -> f32 {
		self.rate
	}

	/// Set the clock, with all days. The players in the instance see the change.
	pub fn set_time(&mut self, time: i64) {
		self.time = time;
		self.fraction = 0.0;
		self.revision = self.revision.wrapping_add(1);
	}

	/// Set the time of day and keep the day count. The players in the instance see the change.
	pub fn set_time_of_day(&mut self, time_of_day: i64) {
		self.set_time(self.day().saturating_mul(DAY_LENGTH).saturating_add(time_of_day.rem_euclid(DAY_LENGTH)));
	}

	/// Set the clock ticks for each server tick. A value that is not finite or is less than 0
	/// becomes 0. The players in the instance see the change.
	pub fn set_rate(&mut self, rate: f32) {
		let rate = if rate.is_finite() {
			rate.max(0.0)
		} else {
			0.0
		};
		if rate != self.rate {
			self.rate = rate;
			self.revision = self.revision.wrapping_add(1);
		}
	}

	/// The vanilla celestial angle (the position of the sun), from 0 to 1: 0 at noon, 0.5 at
	/// midnight.
	pub fn celestial_angle(&self) -> f32 {
		let day = (self.time_of_day() as f64 + self.fraction as f64) / DAY_LENGTH as f64 - 0.25;
		let d = day - day.floor();
		let e = 0.5 - (d * std::f64::consts::PI).cos() / 2.0;
		((d * 2.0 + e) / 3.0) as f32
	}

	/// The vanilla "sky darken" value, from 0 (noon, no rain) to 11 (midnight). Rain and thunder
	/// make the sky darker. The light level of a block with sky light is the sky light minus this
	/// value. Monsters spawn in the dark, and undead mobs burn while the value is less than 4.
	pub fn sky_darken(&self, weather: &super::weather::Weather) -> u8 {
		let angle = self.celestial_angle();
		let mut light = 1.0 - ((angle * std::f32::consts::TAU).cos() * 2.0 + 0.5).clamp(0.0, 1.0);
		light = 1.0 - light;
		light *= 1.0 - weather.rain_level() * 5.0 / 16.0;
		light *= 1.0 - weather.thunder_level() * 5.0 / 16.0;
		((1.0 - light) * 11.0) as u8
	}

	/// A number that changes when a plugin sets the time or the rate.
	pub(crate) fn revision(&self) -> u64 {
		self.revision
	}

	/// Move the age one tick, and the clock `rate` ticks.
	pub(crate) fn tick(&mut self) {
		self.age = self.age.saturating_add(1);
		let total = self.fraction + self.rate;
		let whole = total.floor();
		self.time = self.time.saturating_add(whole as i64);
		self.fraction = (total - whole).clamp(0.0, 1.0 - f32::EPSILON);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn default_is_stopped_at_noon() {
		let mut time = WorldTime::default();
		for _ in 0..100 {
			time.tick();
		}
		assert_eq!(time.time(), NOON);
		assert_eq!(time.age(), 100);
	}

	#[test]
	fn rate_moves_the_clock() {
		let mut time = WorldTime::default();
		time.set_rate(0.5);
		for _ in 0..10 {
			time.tick();
		}
		assert_eq!(time.time(), NOON + 5);
		time.set_rate(3.0);
		time.tick();
		assert_eq!(time.time(), NOON + 8);
	}

	#[test]
	fn time_of_day_and_day() {
		let mut time = WorldTime::default();
		time.set_time(2 * DAY_LENGTH + MIDNIGHT);
		assert_eq!(time.day(), 2);
		assert_eq!(time.time_of_day(), MIDNIGHT);
		assert!(time.is_night());
		time.set_time_of_day(SUNRISE + 100);
		assert_eq!(time.time(), 2 * DAY_LENGTH + 100);
		assert!(time.is_day());
	}

	#[test]
	fn sky_darken_follows_the_sun_and_the_rain() {
		use super::super::weather::Weather;
		let mut time = WorldTime::default();
		let clear = Weather::default();
		assert_eq!(time.sky_darken(&clear), 0, "noon");
		time.set_time_of_day(MIDNIGHT);
		assert_eq!(time.sky_darken(&clear), 11, "midnight");
		time.set_time_of_day(1000);
		assert!(time.sky_darken(&clear) < 4, "the vanilla day (time set day)");
		time.set_time_of_day(13000);
		assert!(time.sky_darken(&clear) >= 4, "the vanilla night (time set night)");
		time.set_time_of_day(NOON);
		let mut storm = Weather::default();
		storm.set_now(true, true);
		assert_eq!(time.sky_darken(&storm), 5, "a thunderstorm at noon");
	}

	#[test]
	fn bad_rate_is_zero() {
		let mut time = WorldTime::default();
		time.set_rate(f32::NAN);
		assert_eq!(time.rate(), 0.0);
		time.set_rate(-2.0);
		assert_eq!(time.rate(), 0.0);
	}

	#[test]
	fn changes_set_a_new_revision() {
		let mut time = WorldTime::default();
		let start = time.revision();
		time.set_rate(0.0);
		assert_eq!(time.revision(), start, "the same rate is no change");
		time.set_rate(1.0);
		assert_ne!(time.revision(), start);
	}
}
