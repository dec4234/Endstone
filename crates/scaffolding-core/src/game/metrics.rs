//! Tick metrics (`ctx.metrics()`): the tick times, the TPS, the slow ticks and the received
//! packets. The game loop logs a warning when ticks are slow.

use crate::network::stats::{PacketTypeCounters, PacketTypeCounts};
use log::warn;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// The network counters of the whole server since the start. `ServerStats::counters` copies
/// them, and `NetCounters::since` gives the change in an interval.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct NetCounters {
	/// The PLAY packets from clients that passed the packet guard.
	pub packets_in: u64,
	/// The PLAY packets to clients.
	pub packets_out: u64,
	/// The bytes of the PLAY packets to clients, after compression.
	pub bytes_out: u64,
	/// The socket writes of PLAY packets. With packet batching, one write has many packets.
	pub writes: u64,
	/// The time that the connection tasks used to serialize and compress packets, in
	/// nanoseconds. Frames that the game loop or the chunk workers encoded are not included.
	pub encode_nanos: u64,
	/// The time in socket writes (encryption, and the wait for a slow client), in nanoseconds.
	pub write_nanos: u64,
	/// The connections that went to the PLAY state.
	pub connections: u64,
}

impl NetCounters {
	/// The change since `earlier`.
	pub fn since(&self, earlier: &Self) -> Self {
		Self {
			packets_in: self.packets_in.saturating_sub(earlier.packets_in),
			packets_out: self.packets_out.saturating_sub(earlier.packets_out),
			bytes_out: self.bytes_out.saturating_sub(earlier.bytes_out),
			writes: self.writes.saturating_sub(earlier.writes),
			encode_nanos: self.encode_nanos.saturating_sub(earlier.encode_nanos),
			write_nanos: self.write_nanos.saturating_sub(earlier.write_nanos),
			connections: self.connections.saturating_sub(earlier.connections),
		}
	}
}

/// Counters that the connection tasks and the game loop share. The connection tasks count the
/// packets and the bytes. `GameContext::server_stats` gives them.
#[derive(Debug, Default)]
pub struct ServerStats {
	packets_received: AtomicU64,
	packets_sent: AtomicU64,
	bytes_sent: AtomicU64,
	/// The socket writes. With packet batching, one write has many packets.
	writes: AtomicU64,
	encode_nanos: AtomicU64,
	write_nanos: AtomicU64,
	connections: AtomicU64,
	/// The packets and the bytes to clients, by packet type.
	sent_types: PacketTypeCounters,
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

	/// A copy of all network counters.
	pub fn counters(&self) -> NetCounters {
		NetCounters {
			packets_in: self.packets_received(),
			packets_out: self.packets_sent(),
			bytes_out: self.bytes_sent(),
			writes: self.writes(),
			encode_nanos: self.encode_nanos.load(Ordering::Relaxed),
			write_nanos: self.write_nanos.load(Ordering::Relaxed),
			connections: self.connections.load(Ordering::Relaxed),
		}
	}

	/// The packets and the bytes to clients, by packet type, since the start.
	pub fn sent_types(&self) -> PacketTypeCounts {
		self.sent_types.snapshot()
	}

	pub(crate) fn count_received(&self) {
		self.packets_received.fetch_add(1, Ordering::Relaxed);
	}

	pub(crate) fn count_write(&self, packets: u64, bytes: u64) {
		self.packets_sent.fetch_add(packets, Ordering::Relaxed);
		self.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
		self.writes.fetch_add(1, Ordering::Relaxed);
	}

	/// Add the time of one socket write and of the packet encodes of its batch.
	pub(crate) fn count_times(&self, encode: Duration, write: Duration) {
		self.encode_nanos.fetch_add(encode.as_nanos() as u64, Ordering::Relaxed);
		self.write_nanos.fetch_add(write.as_nanos() as u64, Ordering::Relaxed);
	}

	pub(crate) fn count_connection(&self) {
		self.connections.fetch_add(1, Ordering::Relaxed);
	}

	pub(crate) fn sent_type_counters(&self) -> &PacketTypeCounters {
		&self.sent_types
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
