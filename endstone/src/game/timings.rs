//! Timings (`ctx.timings()` and the `/timings` command): the time of each game-loop system and
//! each event listener, since the last reset.
//!
//! A system time includes the listeners that the system fires. A listener time does not include
//! the listeners of the events that it fires (its own time only), so the listener times do not
//! count the same work twice.
//!
//! The timings are on by default. Each measurement reads the clock two times, so the cost is
//! small. `/timings off` stops the measurements.

use crate::event::{EventBus, ListenerId};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The most listeners in a report.
const REPORT_LISTENERS: usize = 15;

/// The measurements of one system or one listener.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stat {
	/// The time of all calls.
	pub total: Duration,
	pub calls: u64,
	/// The longest call.
	pub max: Duration,
}

impl Stat {
	fn add(&mut self, time: Duration) {
		self.total += time;
		self.calls += 1;
		self.max = self.max.max(time);
	}
}

/// The measurements of one listener.
#[derive(Debug, Clone)]
pub struct ListenerTiming {
	/// The plugin that added the listener (see `EventBus::owner_name`), or `None` if no plugin
	/// was enabling or running when it was added.
	pub owner: Option<usize>,
	/// The short type name of the event.
	pub event: &'static str,
	pub stat: Stat,
}

/// The timings of the game loop.
#[derive(Debug)]
pub struct Timings {
	enabled: bool,
	started: Instant,
	ticks: u64,
	/// The work time of the ticks (no wait).
	tick_total: Duration,
	/// The systems in the order that they first ran. There are few, so a list is fast.
	systems: Vec<(&'static str, Stat)>,
	listeners: HashMap<ListenerId, ListenerTiming>,
	/// The time of the listeners that ran inside the current listener.
	pub(crate) nested: Duration,
}

impl Default for Timings {
	fn default() -> Self {
		Self {
			enabled: true,
			started: Instant::now(),
			ticks: 0,
			tick_total: Duration::ZERO,
			systems: Vec::new(),
			listeners: HashMap::new(),
			nested: Duration::ZERO,
		}
	}
}

impl Timings {
	pub fn is_enabled(&self) -> bool {
		self.enabled
	}

	/// Start or stop the measurements. Starting also resets the timings.
	pub fn set_enabled(&mut self, enabled: bool) {
		if enabled && !self.enabled {
			self.reset();
		}
		self.enabled = enabled;
	}

	/// Remove all measurements.
	pub fn reset(&mut self) {
		*self = Self {
			enabled: self.enabled,
			..Self::default()
		};
	}

	/// The ticks since the last reset.
	pub fn ticks(&self) -> u64 {
		self.ticks
	}

	/// The time since the last reset.
	pub fn elapsed(&self) -> Duration {
		self.started.elapsed()
	}

	/// The systems and their measurements, in the order that they first ran.
	pub fn systems(&self) -> impl Iterator<Item = (&'static str, &Stat)> {
		self.systems.iter().map(|(name, stat)| (*name, stat))
	}

	/// The listeners that ran since the last reset.
	pub fn listeners(&self) -> impl Iterator<Item = (ListenerId, &ListenerTiming)> {
		self.listeners.iter().map(|(id, timing)| (*id, timing))
	}

	pub(crate) fn record_system(&mut self, name: &'static str, time: Duration) {
		match self.systems.iter_mut().find(|(n, _)| *n == name) {
			Some((_, stat)) => stat.add(time),
			None => {
				let mut stat = Stat::default();
				stat.add(time);
				self.systems.push((name, stat));
			}
		}
	}

	pub(crate) fn record_listener(&mut self, id: ListenerId, owner: Option<usize>, event: &'static str, time: Duration) {
		self.listeners
			.entry(id)
			.or_insert_with(|| ListenerTiming {
				owner,
				event: short_type_name(event),
				stat: Stat::default(),
			})
			.stat
			.add(time);
	}

	/// Count one tick that used `work`.
	pub(crate) fn end_tick(&mut self, work: Duration) {
		if self.enabled {
			self.ticks += 1;
			self.tick_total += work;
		}
		self.nested = Duration::ZERO;
	}

	/// The report of the `/timings` command: one line for each entry.
	pub fn report(&self, events: &EventBus, tick_budget: Duration) -> Vec<String> {
		if self.ticks == 0 {
			return vec![if self.enabled {
				"Timings: no tick was measured yet".to_string()
			} else {
				"Timings are off. Use /timings on to start them".to_string()
			}];
		}
		let ticks = self.ticks as f64;
		let ms = |d: Duration| d.as_secs_f64() * 1000.0;
		let per_tick = |d: Duration| ms(d) / ticks;
		let mean_tick = per_tick(self.tick_total);
		let mut lines = vec![format!(
			"Timings: {} ticks in {:.1} s. Mean tick {:.2} ms ({:.0}% of {:.0} ms).{}",
			self.ticks,
			self.elapsed().as_secs_f64(),
			mean_tick,
			100.0 * mean_tick / ms(tick_budget).max(f64::EPSILON),
			ms(tick_budget),
			if self.enabled {
				""
			} else {
				" Timings are off."
			}
		)];

		lines.push("Systems (ms per tick, longest call, % of tick work; listeners included):".to_string());
		let mut systems: Vec<_> = self.systems.iter().collect();
		systems.sort_by_key(|(_, stat)| std::cmp::Reverse(stat.total));
		for (name, stat) in systems {
			lines.push(format!(
				"  {name}: {:.3} ms, max {:.2} ms, {:.1}%",
				per_tick(stat.total),
				ms(stat.max),
				100.0 * ms(stat.total) / ms(self.tick_total).max(f64::EPSILON)
			));
		}

		let mut listeners: Vec<_> = self.listeners.iter().collect();
		listeners.sort_by(|a, b| b.1.stat.total.cmp(&a.1.stat.total).then(a.0.cmp(b.0)));
		lines.push(format!(
			"Listeners ({} of {}; own time, nested events not included):",
			listeners.len().min(REPORT_LISTENERS),
			listeners.len()
		));
		for (id, timing) in listeners.into_iter().take(REPORT_LISTENERS) {
			let owner = timing.owner.and_then(|o| events.owner_name(o)).unwrap_or("(no plugin)");
			lines.push(format!(
				"  {owner} {} #{}: {:.3} ms per tick, {} calls, max {:.2} ms",
				timing.event,
				id.0,
				per_tick(timing.stat.total),
				timing.stat.calls,
				ms(timing.stat.max)
			));
		}
		lines
	}
}

/// The last path segment of a type name, with the generic arguments: `a::b::C<d::E>` gives
/// `C<d::E>`.
fn short_type_name(name: &'static str) -> &'static str {
	let base_end = name.find('<').unwrap_or(name.len());
	match name[..base_end].rfind("::") {
		Some(i) => &name[i + 2..],
		None => name,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn short_type_names() {
		assert_eq!(short_type_name("endstone::event::types::PlayerMove"), "PlayerMove");
		assert_eq!(short_type_name("endstone::event::AsyncComplete<alloc::string::String>"), "AsyncComplete<alloc::string::String>");
		assert_eq!(short_type_name("Plain"), "Plain");
	}

	#[test]
	fn systems_add_up_and_reset_clears() {
		let mut t = Timings::default();
		t.record_system("a", Duration::from_millis(2));
		t.record_system("b", Duration::from_millis(1));
		t.record_system("a", Duration::from_millis(4));
		t.end_tick(Duration::from_millis(10));
		let a = t.systems().find(|(n, _)| *n == "a").unwrap().1;
		assert_eq!((a.total, a.calls, a.max), (Duration::from_millis(6), 2, Duration::from_millis(4)));
		assert_eq!(t.ticks(), 1);

		let lines = t.report(&EventBus::new(), Duration::from_millis(50));
		assert!(lines[0].contains("1 ticks"), "{lines:?}");
		let a_line = lines.iter().position(|l| l.starts_with("  a:")).unwrap();
		let b_line = lines.iter().position(|l| l.starts_with("  b:")).unwrap();
		assert!(a_line < b_line, "the slowest system is first: {lines:?}");

		t.reset();
		assert_eq!(t.ticks(), 0);
		assert_eq!(t.systems().count(), 0);
	}

	#[test]
	fn turned_off_timings_count_no_ticks() {
		let mut t = Timings::default();
		t.set_enabled(false);
		t.end_tick(Duration::from_millis(10));
		assert_eq!(t.ticks(), 0);
		assert!(t.report(&EventBus::new(), Duration::from_millis(50))[0].contains("off"));
	}
}
