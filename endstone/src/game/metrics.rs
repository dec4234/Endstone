//! Tick metrics (`ctx.metrics()`): the tick times, the TPS, the slow ticks and the received
//! packets. The game loop logs a warning when ticks are slow.

use log::warn;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The number of ticks that the mean, the maximum and the TPS use.
pub const METRICS_WINDOW: usize = 100;
/// The shortest time between two slow tick warnings.
const WARNING_INTERVAL: Duration = Duration::from_secs(15);

/// The metrics of the game loop.
#[derive(Debug)]
pub struct TickMetrics {
	/// The start time and the work time of the last `METRICS_WINDOW` ticks.
	ticks: VecDeque<(Instant, Duration)>,
	slow_ticks: u64,
	packets_received: u64,
	packets_last_tick: u32,
	/// The slow ticks since the last warning, and the slowest of them.
	unreported: u32,
	slowest_unreported: Duration,
	last_warning: Option<Instant>,
}

impl Default for TickMetrics {
	fn default() -> Self {
		Self {
			ticks: VecDeque::with_capacity(METRICS_WINDOW + 1),
			slow_ticks: 0,
			packets_received: 0,
			packets_last_tick: 0,
			unreported: 0,
			slowest_unreported: Duration::ZERO,
			last_warning: None,
		}
	}
}

impl TickMetrics {
	/// The work time of the last tick (no wait). Zero before the first tick.
	pub fn last_tick_time(&self) -> Duration {
		self.ticks.back().map_or(Duration::ZERO, |&(_, work)| work)
	}

	/// The mean work time of the last 100 ticks (MSPT).
	pub fn mean_tick_time(&self) -> Duration {
		if self.ticks.is_empty() {
			return Duration::ZERO;
		}
		self.ticks.iter().map(|&(_, work)| work).sum::<Duration>() / self.ticks.len() as u32
	}

	/// The longest work time of the last 100 ticks.
	pub fn max_tick_time(&self) -> Duration {
		self.ticks.iter().map(|&(_, work)| work).max().unwrap_or_default()
	}

	/// The ticks in one second, from the start times of the last 100 ticks. `None` before the
	/// second tick.
	pub fn tps(&self) -> Option<f64> {
		let (first, _) = self.ticks.front()?;
		let (last, _) = self.ticks.back()?;
		let elapsed = last.duration_since(*first).as_secs_f64();
		(self.ticks.len() > 1 && elapsed > 0.0).then(|| (self.ticks.len() - 1) as f64 / elapsed)
	}

	/// The number of ticks since the start that took longer than the slow tick limit
	/// (`ServerConfig::slow_tick_warning_ms`).
	pub fn slow_ticks(&self) -> u64 {
		self.slow_ticks
	}

	/// The number of PLAY packets from clients since the start. The connections drop invalid
	/// packets before they get here.
	pub fn packets_received(&self) -> u64 {
		self.packets_received
	}

	/// The number of PLAY packets that the last tick handled.
	pub fn packets_last_tick(&self) -> u32 {
		self.packets_last_tick
	}

	pub(crate) fn count_packet(&mut self) {
		self.packets_received += 1;
		self.packets_last_tick += 1;
	}

	/// Record a tick that started at `started` and used `work`. A tick that is longer than `limit`
	/// is slow; the first slow tick logs a warning, then at most one warning in 15 seconds.
	pub(crate) fn record(&mut self, started: Instant, work: Duration, limit: Duration) {
		self.ticks.push_back((started, work));
		if self.ticks.len() > METRICS_WINDOW {
			self.ticks.pop_front();
		}
		if work > limit {
			self.slow_ticks += 1;
			self.unreported += 1;
			self.slowest_unreported = self.slowest_unreported.max(work);
		}
		let now = started + work;
		if self.unreported > 0 && self.last_warning.is_none_or(|at| now.duration_since(at) >= WARNING_INTERVAL) {
			warn!(
				"Can't keep up! {} tick(s) took longer than {} ms (slowest: {:.1} ms). Mean of the last {} ticks: {:.1} ms.",
				self.unreported,
				limit.as_millis(),
				self.slowest_unreported.as_secs_f64() * 1000.0,
				self.ticks.len(),
				self.mean_tick_time().as_secs_f64() * 1000.0
			);
			self.unreported = 0;
			self.slowest_unreported = Duration::ZERO;
			self.last_warning = Some(now);
		}
	}

	/// Start the packet count of a new tick.
	pub(crate) fn start_tick(&mut self) {
		self.packets_last_tick = 0;
	}
}

/// The numbers of the game loop at the end of a tick, for the metrics endpoint.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GameStats {
	pub tick: u64,
	pub last_tick_time: Duration,
	pub mean_tick_time: Duration,
	pub max_tick_time: Duration,
	/// 0 before the second tick.
	pub tps: f64,
	pub slow_ticks: u64,
	pub players: usize,
	pub entities: usize,
	pub instances: usize,
	pub loaded_chunks: usize,
}

/// Counters that the connection tasks and the game loop share. The connection tasks count the
/// packets and the bytes. The game loop copies its numbers here at the end of each tick, but only
/// if a reader asked for them (`want_game_stats`).
#[derive(Debug, Default)]
pub struct ServerStats {
	packets_received: AtomicU64,
	packets_sent: AtomicU64,
	bytes_sent: AtomicU64,
	/// The socket writes. With packet batching, one write has many packets.
	writes: AtomicU64,
	wants_game_stats: AtomicBool,
	game: Mutex<GameStats>,
}

impl ServerStats {
	/// The PLAY packets from clients that passed the packet guard.
	pub fn packets_received(&self) -> u64 {
		self.packets_received.load(Ordering::Relaxed)
	}

	/// The PLAY packets to clients.
	pub fn packets_sent(&self) -> u64 {
		self.packets_sent.load(Ordering::Relaxed)
	}

	/// The bytes of the PLAY packets to clients, after compression.
	pub fn bytes_sent(&self) -> u64 {
		self.bytes_sent.load(Ordering::Relaxed)
	}

	/// The socket writes of PLAY packets.
	pub fn writes(&self) -> u64 {
		self.writes.load(Ordering::Relaxed)
	}

	pub(crate) fn count_received(&self) {
		self.packets_received.fetch_add(1, Ordering::Relaxed);
	}

	pub(crate) fn count_write(&self, packets: u64, bytes: u64) {
		self.packets_sent.fetch_add(packets, Ordering::Relaxed);
		self.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
		self.writes.fetch_add(1, Ordering::Relaxed);
	}

	/// Ask the game loop to copy its numbers here at the end of each tick.
	pub fn want_game_stats(&self) {
		self.wants_game_stats.store(true, Ordering::Relaxed);
	}

	pub(crate) fn wants_game_stats(&self) -> bool {
		self.wants_game_stats.load(Ordering::Relaxed)
	}

	/// The numbers of the last tick. All zero until `want_game_stats` is called and a tick ends.
	pub fn game(&self) -> GameStats {
		*self.game.lock().unwrap_or_else(|e| e.into_inner())
	}

	pub(crate) fn set_game(&self, stats: GameStats) {
		*self.game.lock().unwrap_or_else(|e| e.into_inner()) = stats;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn tps_mean_max_and_slow_ticks() {
		let mut m = TickMetrics::default();
		let start = Instant::now();
		let limit = Duration::from_millis(50);
		for i in 0..200u32 {
			let work = if i == 150 {
				Duration::from_millis(80)
			} else {
				Duration::from_millis(10)
			};
			m.record(start + Duration::from_millis(50) * i, work, limit);
		}
		assert!((m.tps().unwrap() - 20.0).abs() < 0.01);
		assert_eq!(m.max_tick_time(), Duration::from_millis(80));
		assert_eq!(m.slow_ticks(), 1);
		assert!(m.mean_tick_time() > Duration::from_millis(10) && m.mean_tick_time() < Duration::from_millis(11));
		assert_eq!(m.last_tick_time(), Duration::from_millis(10));
		// The warning was logged, so nothing is waiting.
		assert_eq!(m.unreported, 0);
	}

	#[test]
	fn warnings_are_limited() {
		let mut m = TickMetrics::default();
		let start = Instant::now();
		let limit = Duration::from_millis(50);
		for i in 0..10u32 {
			m.record(start + Duration::from_millis(100) * i, Duration::from_millis(60), limit);
		}
		// The first one warned; the next nine are in the same 15 seconds.
		assert_eq!(m.unreported, 9);
		m.record(start + Duration::from_secs(16), Duration::from_millis(60), limit);
		assert_eq!(m.unreported, 0);
		assert_eq!(m.slow_ticks(), 11);
	}
}
