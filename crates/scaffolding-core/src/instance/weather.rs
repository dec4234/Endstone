//! The weather of an instance: rain and thunder.
//!
//! The levels go up or down by `LEVEL_STEP` in each tick, like vanilla, so the rain starts and
//! stops slowly on the clients. The sync pass sends the changes to the players in the instance.
//! The core has no weather cycle: a plugin starts and stops the rain (for example the vanilla
//! weather cycle of `scaffolding-vanilla`).
//!
//! ```ignore
//! ctx.instances.get_mut(id).unwrap().weather_mut().set_raining(true);
//! ```

/// The change of the rain and the thunder level in one tick (vanilla: 0.01).
pub const LEVEL_STEP: f32 = 0.01;

/// Rain and thunder. The default has no rain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weather {
	raining: bool,
	thundering: bool,
	rain_level: f32,
	thunder_level: f32,
}

impl Weather {
	/// Start or stop the rain. The rain level changes slowly.
	pub fn set_raining(&mut self, raining: bool) {
		self.raining = raining;
	}

	/// Start or stop the thunder. A thunderstorm also needs rain.
	pub fn set_thundering(&mut self, thundering: bool) {
		self.thundering = thundering;
	}

	/// Set the weather and the levels now, with no slow change.
	pub fn set_now(&mut self, raining: bool, thundering: bool) {
		self.raining = raining;
		self.thundering = thundering;
		self.rain_level = if raining {
			1.0
		} else {
			0.0
		};
		self.thunder_level = if thundering {
			1.0
		} else {
			0.0
		};
	}

	/// The rain that a plugin asked for (the level can still go up or down).
	pub fn rain_target(&self) -> bool {
		self.raining
	}

	/// The thunder that a plugin asked for.
	pub fn thunder_target(&self) -> bool {
		self.thundering
	}

	/// The rain level, 0 to 1.
	pub fn rain_level(&self) -> f32 {
		self.rain_level
	}

	/// The thunder level, 0 to 1.
	pub fn thunder_level(&self) -> f32 {
		self.thunder_level
	}

	/// The vanilla `isRaining`: the rain level is more than 0.2.
	pub fn is_raining(&self) -> bool {
		self.rain_level > 0.2
	}

	/// The vanilla `isThundering`: the thunder level times the rain level is more than 0.9.
	pub fn is_thundering(&self) -> bool {
		self.thunder_level * self.rain_level > 0.9
	}

	/// Move the levels one step to the targets.
	pub(crate) fn tick(&mut self) {
		let step = |level: f32, on: bool| {
			if on {
				(level + LEVEL_STEP).min(1.0)
			} else {
				(level - LEVEL_STEP).max(0.0)
			}
		};
		self.rain_level = step(self.rain_level, self.raining);
		self.thunder_level = step(self.thunder_level, self.thundering);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn levels_change_slowly() {
		let mut weather = Weather::default();
		weather.set_raining(true);
		for _ in 0..19 {
			weather.tick();
		}
		assert!(!weather.is_raining(), "0.19 is not rain yet");
		for _ in 0..3 {
			weather.tick();
		}
		assert!(weather.is_raining());
		for _ in 0..200 {
			weather.tick();
		}
		assert_eq!(weather.rain_level(), 1.0);
		assert!(!weather.is_thundering());
		weather.set_now(true, true);
		assert!(weather.is_thundering());
		weather.set_raining(false);
		weather.tick();
		assert!((weather.rain_level() - 0.99).abs() < 1e-6);
	}
}
