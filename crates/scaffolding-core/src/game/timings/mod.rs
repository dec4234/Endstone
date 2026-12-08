//! Timings (`ctx.timings()` and the `/timings` command): the time of each game-loop system, each
//! event listener, each scheduled task, each command and (verbose) each packet type and each
//! entity type, since the last reset. This module needs the `timings` feature of the crate.
//!
//! A system, task, command, packet or entity time includes the listeners that it fires. A
//! listener time does not include the listeners of the events that it fires (its own time
//! only), so the listener times do not count the same work twice.
//!
//! Each entry also has its time in lag ticks: the ticks that took longer than the slow tick
//! limit (`ServerConfig::slow_tick_warning_ms`). These times show what makes the server lag.
//!
//! The timings also have the network numbers since the last reset: the packets and the bytes in
//! and out, the socket writes, the encode and write times of the connection tasks, the packets
//! of each type that the server sends, and the counters of each player.
//!
//! `/timings off` and `/timings report` write an HTML report (see `report`). The report has the
//! measurements, a history of the TPS, the tick time, the players, the entities, the chunks, the
//! network and the memory, the worlds, the plugins, the system and the config.
//! `GameContext::write_timings_report` writes one from code, and the timings web server
//! (`[timings] port`) has an HTTP API for other programs (see `crate::timings_web`).
//!
//! The timings are on by default (`[timings] enabled`). Each measurement reads the clock two
//! times, so the cost is small.

pub mod report;

use crate::config::TimingsConfig;
use crate::event::{EventBus, ListenerId};
use crate::game::metrics::{NetCounters, ServerStats};
use crate::network::stats::PacketTypeCounts;
use crate::scheduler::{TaskId, TaskKind};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// The most listeners in a chat report.
const REPORT_LISTENERS: usize = 15;
/// The number of recent tick times in the report (one minute at 20 TPS).
const RECENT_TICKS: usize = 1200;
/// The upper limits of the tick time histogram buckets, in milliseconds. The last bucket has
/// all longer ticks.
pub const HISTOGRAM_LIMITS_MS: [u64; 12] = [5, 10, 15, 20, 25, 30, 40, 50, 75, 100, 200, 500];

/// The measurements of one system, listener, task, command, packet type or entity type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stat {
	/// The time of all calls.
	pub total: Duration,
	pub calls: u64,
	/// The longest call.
	pub max: Duration,
	/// The time of the calls in lag ticks.
	pub lag_total: Duration,
	/// The calls in lag ticks.
	pub lag_calls: u64,
	/// The longest time in one tick (all calls of the tick).
	pub max_tick: Duration,
	/// The ticks with at least one call.
	pub active_ticks: u64,
	/// The time and the calls of the current tick. `end_tick` moves them to the totals.
	tick: Duration,
	tick_calls: u64,
}

impl Stat {
	/// Add one call. Returns true if it is the first call of this tick.
	fn add(&mut self, time: Duration) -> bool {
		let first = self.tick_calls == 0;
		self.total += time;
		self.calls += 1;
		self.max = self.max.max(time);
		self.tick += time;
		self.tick_calls += 1;
		first
	}

	fn end_tick(&mut self, lag: bool) {
		if self.tick_calls == 0 {
			return;
		}
		self.max_tick = self.max_tick.max(self.tick);
		self.active_ticks += 1;
		if lag {
			self.lag_total += self.tick;
			self.lag_calls += self.tick_calls;
		}
		self.tick = Duration::ZERO;
		self.tick_calls = 0;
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

/// The measurements of one scheduled task, or of the completion of one future.
#[derive(Debug, Clone)]
pub struct TaskTiming {
	/// The plugin that scheduled the task (see `EventBus::owner_name`).
	pub owner: Option<usize>,
	/// The type name of the closure. It shows the module where the task is.
	pub name: &'static str,
	pub kind: TaskKind,
	pub stat: Stat,
}

/// The measurements of one packet type from the clients.
#[derive(Debug, Clone)]
pub struct PacketTiming {
	/// The name of the packet, for example `ChatCommand`.
	pub name: String,
	pub stat: Stat,
}

/// One entry of the history: the numbers of one interval (`[timings] history_interval_secs`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct HistorySample {
	/// The end of the interval, in seconds since the last reset.
	pub at_secs: f64,
	pub ticks: u64,
	pub tps: f64,
	pub mean_tick_ms: f64,
	pub max_tick_ms: f64,
	pub lag_ticks: u64,
	pub players: usize,
	pub entities: usize,
	pub chunks: usize,
	pub instances: usize,
	/// The PLAY packets from clients in the interval.
	pub packets_in: u64,
	/// The PLAY packets to clients in the interval.
	pub packets_out: u64,
	/// The bytes of the PLAY packets to clients in the interval, after compression.
	pub bytes_out: u64,
	/// The resident memory of the process, in bytes, if the system gives it.
	pub memory_bytes: Option<u64>,
	/// The CPU use of the process in the interval, in percent of all CPUs.
	pub cpu_percent: Option<f32>,
}

/// The ticks of the current history interval.
#[derive(Debug, Clone, Copy)]
struct Interval {
	started: Instant,
	ticks: u64,
	work: Duration,
	max: Duration,
	lag_ticks: u64,
	net_at_start: NetCounters,
}

impl Interval {
	fn new(net: NetCounters) -> Self {
		Self {
			started: Instant::now(),
			ticks: 0,
			work: Duration::ZERO,
			max: Duration::ZERO,
			lag_ticks: 0,
			net_at_start: net,
		}
	}
}

/// A reference to one entry, for the entries that ran in the current tick.
#[derive(Debug, Clone, Copy)]
enum Key {
	System(usize),
	Listener(ListenerId),
	Task(TaskId),
	Packet(i32),
	Command(usize),
	Entity(usize),
}

/// The timings of the game loop.
pub struct Timings {
	enabled: bool,
	verbose: bool,
	started: Instant,
	started_at: SystemTime,
	ticks: u64,
	/// The work time of the ticks (no wait).
	tick_total: Duration,
	tick_max: Duration,
	lag_ticks: u64,
	lag_total: Duration,
	histogram: [u64; HISTOGRAM_LIMITS_MS.len() + 1],
	/// The work time of the last `RECENT_TICKS` ticks.
	recent: VecDeque<Duration>,
	/// The systems in the order that they first ran. There are few, so a list is fast.
	systems: Vec<(&'static str, Stat)>,
	listeners: HashMap<ListenerId, ListenerTiming>,
	tasks: HashMap<TaskId, TaskTiming>,
	packets: HashMap<i32, PacketTiming>,
	/// The commands, by the first word.
	commands: Vec<(String, Stat)>,
	/// The entity behaviors, by entity type (verbose).
	entities: Vec<(&'static str, Stat)>,
	/// The entries that ran in the current tick.
	touched: Vec<Key>,
	history: VecDeque<HistorySample>,
	history_interval: Duration,
	history_length: usize,
	interval: Interval,
	process: ProcessProbe,
	/// The names of the plugins, in the order that they were enabled.
	plugins: Vec<String>,
	/// The network counters of the server, and their values at the last reset.
	net: Arc<ServerStats>,
	net_at_reset: NetCounters,
	sent_types_at_reset: PacketTypeCounts,
	/// The time of the listeners that ran inside the current listener.
	pub(crate) nested: Duration,
}

impl std::fmt::Debug for Timings {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Timings")
			.field("enabled", &self.enabled)
			.field("verbose", &self.verbose)
			.field("ticks", &self.ticks)
			.field("systems", &self.systems.len())
			.field("listeners", &self.listeners.len())
			.finish_non_exhaustive()
	}
}

impl Default for Timings {
	fn default() -> Self {
		Self::new(&TimingsConfig::default(), Arc::default())
	}
}

impl Timings {
	pub(crate) fn new(config: &TimingsConfig, net: Arc<ServerStats>) -> Self {
		let interval = Duration::from_secs(config.history_interval_secs.max(1));
		Self::blank(config.enabled, config.verbose, interval, config.history_length, ProcessProbe::new(), Vec::new(), net)
	}

	/// Timings with no measurements.
	fn blank(enabled: bool, verbose: bool, history_interval: Duration, history_length: usize, process: ProcessProbe, plugins: Vec<String>, net: Arc<ServerStats>) -> Self {
		let net_at_reset = net.counters();
		Self {
			enabled,
			verbose,
			started: Instant::now(),
			started_at: SystemTime::now(),
			ticks: 0,
			tick_total: Duration::ZERO,
			tick_max: Duration::ZERO,
			lag_ticks: 0,
			lag_total: Duration::ZERO,
			histogram: [0; HISTOGRAM_LIMITS_MS.len() + 1],
			recent: VecDeque::with_capacity(RECENT_TICKS),
			systems: Vec::new(),
			listeners: HashMap::new(),
			tasks: HashMap::new(),
			packets: HashMap::new(),
			commands: Vec::new(),
			entities: Vec::new(),
			touched: Vec::new(),
			history: VecDeque::new(),
			history_interval,
			history_length,
			interval: Interval::new(net_at_reset),
			process,
			plugins,
			sent_types_at_reset: net.sent_types(),
			net_at_reset,
			net,
			nested: Duration::ZERO,
		}
	}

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

	/// True if the timings also measure each packet type and each entity type.
	pub fn is_verbose(&self) -> bool {
		self.verbose
	}

	pub fn set_verbose(&mut self, verbose: bool) {
		self.verbose = verbose;
	}

	/// Remove all measurements and the history. The settings and the plugin names stay.
	pub fn reset(&mut self) {
		let process = std::mem::replace(&mut self.process, ProcessProbe::empty());
		let plugins = std::mem::take(&mut self.plugins);
		*self = Self::blank(self.enabled, self.verbose, self.history_interval, self.history_length, process, plugins, self.net.clone());
	}

	/// Use other network counters, and reset.
	pub(crate) fn set_server_stats(&mut self, net: Arc<ServerStats>) {
		self.net = net;
		self.reset();
	}

	/// The network counters since the last reset.
	pub fn network(&self) -> NetCounters {
		self.net.counters().since(&self.net_at_reset)
	}

	/// The packets and the bytes to clients, by packet type, since the last reset.
	pub fn sent_types(&self) -> PacketTypeCounts {
		self.net.sent_types().since(&self.sent_types_at_reset)
	}

	/// The ticks since the last reset.
	pub fn ticks(&self) -> u64 {
		self.ticks
	}

	/// The ticks since the last reset that took longer than the slow tick limit.
	pub fn lag_ticks(&self) -> u64 {
		self.lag_ticks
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

	/// The scheduled tasks and the future completions that ran since the last reset.
	pub fn tasks(&self) -> impl Iterator<Item = (TaskId, &TaskTiming)> {
		self.tasks.iter().map(|(id, timing)| (*id, timing))
	}

	/// The packet types from the clients, by packet ID (verbose only).
	pub fn packets(&self) -> impl Iterator<Item = (i32, &PacketTiming)> {
		self.packets.iter().map(|(id, timing)| (*id, timing))
	}

	/// The commands, by their first word.
	pub fn commands(&self) -> impl Iterator<Item = (&str, &Stat)> {
		self.commands.iter().map(|(name, stat)| (name.as_str(), stat))
	}

	/// The entity behaviors, by entity type (verbose only).
	pub fn entity_types(&self) -> impl Iterator<Item = (&'static str, &Stat)> {
		self.entities.iter().map(|(name, stat)| (*name, stat))
	}

	/// The history samples, oldest first.
	pub fn history(&self) -> impl Iterator<Item = &HistorySample> {
		self.history.iter()
	}

	pub(crate) fn set_plugins(&mut self, plugins: Vec<String>) {
		self.plugins = plugins;
	}

	fn touch(&mut self, key: Key, first: bool) {
		if first {
			self.touched.push(key);
		}
	}

	pub(crate) fn record_system(&mut self, name: &'static str, time: Duration) {
		let index = match self.systems.iter().position(|(n, _)| *n == name) {
			Some(i) => i,
			None => {
				self.systems.push((name, Stat::default()));
				self.systems.len() - 1
			}
		};
		let first = self.systems[index].1.add(time);
		self.touch(Key::System(index), first);
	}

	pub(crate) fn record_listener(&mut self, id: ListenerId, owner: Option<usize>, event: &'static str, time: Duration) {
		let first = self
			.listeners
			.entry(id)
			.or_insert_with(|| ListenerTiming {
				owner,
				event: short_type_name(event),
				stat: Stat::default(),
			})
			.stat
			.add(time);
		self.touch(Key::Listener(id), first);
	}

	pub(crate) fn record_task(&mut self, id: TaskId, owner: Option<usize>, name: &'static str, kind: TaskKind, time: Duration) {
		let first = self
			.tasks
			.entry(id)
			.or_insert_with(|| TaskTiming {
				owner,
				name,
				kind,
				stat: Stat::default(),
			})
			.stat
			.add(time);
		self.touch(Key::Task(id), first);
	}

	/// True if the packet type with this ID has a name already, so `record_packet` needs no name.
	pub(crate) fn knows_packet(&self, id: i32) -> bool {
		self.packets.contains_key(&id)
	}

	/// Add the time of one packet. `name` is used only for the first packet of the type.
	pub(crate) fn record_packet(&mut self, id: i32, name: impl FnOnce() -> String, time: Duration) {
		let first = self
			.packets
			.entry(id)
			.or_insert_with(|| PacketTiming {
				name: name(),
				stat: Stat::default(),
			})
			.stat
			.add(time);
		self.touch(Key::Packet(id), first);
	}

	pub(crate) fn record_command(&mut self, name: &str, time: Duration) {
		let index = match self.commands.iter().position(|(n, _)| n == name) {
			Some(i) => i,
			None => {
				self.commands.push((name.to_string(), Stat::default()));
				self.commands.len() - 1
			}
		};
		let first = self.commands[index].1.add(time);
		self.touch(Key::Command(index), first);
	}

	pub(crate) fn record_entity(&mut self, entity_type: &'static str, time: Duration) {
		let index = match self.entities.iter().position(|(n, _)| *n == entity_type) {
			Some(i) => i,
			None => {
				self.entities.push((entity_type, Stat::default()));
				self.entities.len() - 1
			}
		};
		let first = self.entities[index].1.add(time);
		self.touch(Key::Entity(index), first);
	}

	/// Count one tick that used `work`. A tick longer than `lag_limit` is a lag tick.
	pub(crate) fn end_tick(&mut self, work: Duration, lag_limit: Duration) {
		self.nested = Duration::ZERO;
		if !self.enabled {
			self.touched.clear();
			return;
		}
		let lag = work > lag_limit;
		self.ticks += 1;
		self.tick_total += work;
		self.tick_max = self.tick_max.max(work);
		if lag {
			self.lag_ticks += 1;
			self.lag_total += work;
		}
		let ms = work.as_millis() as u64;
		let bucket = HISTOGRAM_LIMITS_MS.iter().position(|&limit| ms < limit).unwrap_or(HISTOGRAM_LIMITS_MS.len());
		self.histogram[bucket] += 1;
		if self.recent.len() == RECENT_TICKS {
			self.recent.pop_front();
		}
		self.recent.push_back(work);

		let interval = &mut self.interval;
		interval.ticks += 1;
		interval.work += work;
		interval.max = interval.max.max(work);
		interval.lag_ticks += u64::from(lag);

		for key in std::mem::take(&mut self.touched) {
			let stat = match key {
				Key::System(i) => self.systems.get_mut(i).map(|(_, s)| s),
				Key::Listener(id) => self.listeners.get_mut(&id).map(|t| &mut t.stat),
				Key::Task(id) => self.tasks.get_mut(&id).map(|t| &mut t.stat),
				Key::Packet(id) => self.packets.get_mut(&id).map(|t| &mut t.stat),
				Key::Command(i) => self.commands.get_mut(i).map(|(_, s)| s),
				Key::Entity(i) => self.entities.get_mut(i).map(|(_, s)| s),
			};
			if let Some(stat) = stat {
				stat.end_tick(lag);
			}
		}
	}

	/// True if the current history interval is complete.
	pub(crate) fn sample_due(&self) -> bool {
		self.enabled && self.interval.started.elapsed() >= self.history_interval
	}

	/// End the current history interval with the world numbers in `sample` (players, entities,
	/// chunks, instances), and start the next one.
	pub(crate) fn push_sample(&mut self, mut sample: HistorySample) {
		let net = self.net.counters();
		let interval = std::mem::replace(&mut self.interval, Interval::new(net));
		let delta = net.since(&interval.net_at_start);
		let seconds = interval.started.elapsed().as_secs_f64();
		sample.at_secs = self.started.elapsed().as_secs_f64();
		sample.ticks = interval.ticks;
		sample.tps = if seconds > 0.0 {
			interval.ticks as f64 / seconds
		} else {
			0.0
		};
		sample.mean_tick_ms = if interval.ticks > 0 {
			ms(interval.work) / interval.ticks as f64
		} else {
			0.0
		};
		sample.max_tick_ms = ms(interval.max);
		sample.lag_ticks = interval.lag_ticks;
		sample.packets_in = delta.packets_in;
		sample.packets_out = delta.packets_out;
		sample.bytes_out = delta.bytes_out;
		let (memory, cpu) = self.process.refresh();
		sample.memory_bytes = memory;
		sample.cpu_percent = cpu;
		if self.history_length == 0 {
			return;
		}
		if self.history.len() >= self.history_length {
			self.history.pop_front();
		}
		self.history.push_back(sample);
	}

	/// The short report of the `/timings` command: one line for each entry.
	pub fn summary(&self, events: &EventBus, tick_budget: Duration) -> Vec<String> {
		if self.ticks == 0 {
			return vec![if self.enabled {
				"Timings: no tick was measured yet".to_string()
			} else {
				"Timings are off. Use /timings on to start them".to_string()
			}];
		}
		let ticks = self.ticks as f64;
		let per_tick = |d: Duration| ms(d) / ticks;
		let mean_tick = per_tick(self.tick_total);
		let mut lines = vec![format!(
			"Timings: {} ticks in {:.1} s. Mean tick {:.2} ms ({:.0}% of {:.0} ms). Lag ticks: {}.{}",
			self.ticks,
			self.elapsed().as_secs_f64(),
			mean_tick,
			100.0 * mean_tick / ms(tick_budget).max(f64::EPSILON),
			ms(tick_budget),
			self.lag_ticks,
			if self.enabled {
				""
			} else {
				" Timings are off."
			}
		)];

		let net = self.network();
		let secs = self.elapsed().as_secs_f64().max(f64::EPSILON);
		lines.push(format!(
			"Network: {} packets in ({:.0}/s), {} packets out ({:.0}/s), {:.2} MiB out ({:.1} KiB/s), {:.1} packets per write, encode {:.2} ms/s.",
			net.packets_in,
			net.packets_in as f64 / secs,
			net.packets_out,
			net.packets_out as f64 / secs,
			net.bytes_out as f64 / 1_048_576.0,
			net.bytes_out as f64 / 1024.0 / secs,
			net.packets_out as f64 / net.writes.max(1) as f64,
			net.encode_nanos as f64 / 1e6 / secs
		));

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
		lines.push("Use /timings report for the full HTML report.".to_string());
		lines
	}
}

fn ms(d: Duration) -> f64 {
	d.as_secs_f64() * 1000.0
}

/// The memory and the CPU use of this process, from sysinfo.
struct ProcessProbe {
	system: Option<sysinfo::System>,
	pid: Option<sysinfo::Pid>,
	cpus: f32,
}

impl ProcessProbe {
	fn new() -> Self {
		let pid = sysinfo::get_current_pid().ok();
		let system = sysinfo::System::new().ok().filter(|_| pid.is_some());
		let mut probe = Self {
			system,
			pid,
			cpus: std::thread::available_parallelism().map_or(1, |n| n.get()) as f32,
		};
		// The first CPU value needs an earlier refresh.
		probe.refresh();
		probe
	}

	fn empty() -> Self {
		Self {
			system: None,
			pid: None,
			cpus: 1.0,
		}
	}

	/// The resident memory in bytes and the CPU use since the last refresh, in percent of all
	/// CPUs.
	fn refresh(&mut self) -> (Option<u64>, Option<f32>) {
		let (Some(system), Some(pid)) = (self.system.as_mut(), self.pid) else { return (None, None) };
		system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]), true, sysinfo::ProcessRefreshKind::nothing().with_memory().with_cpu());
		match system.process(pid) {
			// sysinfo gives the CPU use in percent of one CPU.
			Some(p) => (Some(p.memory()), Some(p.cpu_usage() / self.cpus)),
			None => (None, None),
		}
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

	const LIMIT: Duration = Duration::from_millis(50);

	#[test]
	fn short_type_names() {
		assert_eq!(short_type_name("scaffolding_core::event::types::PlayerMove"), "PlayerMove");
		assert_eq!(short_type_name("scaffolding_core::event::AsyncComplete<alloc::string::String>"), "AsyncComplete<alloc::string::String>");
		assert_eq!(short_type_name("Plain"), "Plain");
	}

	#[test]
	fn systems_add_up_and_reset_clears() {
		let mut t = Timings::default();
		t.record_system("a", Duration::from_millis(2));
		t.record_system("b", Duration::from_millis(1));
		t.record_system("a", Duration::from_millis(4));
		t.end_tick(Duration::from_millis(10), LIMIT);
		let a = *t.systems().find(|(n, _)| *n == "a").unwrap().1;
		assert_eq!((a.total, a.calls, a.max), (Duration::from_millis(6), 2, Duration::from_millis(4)));
		assert_eq!((a.max_tick, a.active_ticks), (Duration::from_millis(6), 1));
		assert_eq!(t.ticks(), 1);

		let lines = t.summary(&EventBus::new(), LIMIT);
		assert!(lines[0].contains("1 ticks"), "{lines:?}");
		let a_line = lines.iter().position(|l| l.starts_with("  a:")).unwrap();
		let b_line = lines.iter().position(|l| l.starts_with("  b:")).unwrap();
		assert!(a_line < b_line, "the slowest system is first: {lines:?}");

		t.reset();
		assert_eq!(t.ticks(), 0);
		assert_eq!(t.systems().count(), 0);
	}

	#[test]
	fn lag_ticks_add_to_the_lag_times() {
		let mut t = Timings::default();
		t.record_system("a", Duration::from_millis(2));
		t.record_command("say", Duration::from_millis(1));
		t.end_tick(Duration::from_millis(10), LIMIT);
		t.record_system("a", Duration::from_millis(60));
		t.record_system("a", Duration::from_millis(5));
		t.end_tick(Duration::from_millis(70), LIMIT);
		assert_eq!(t.lag_ticks(), 1);
		let a = *t.systems().next().unwrap().1;
		assert_eq!((a.lag_total, a.lag_calls), (Duration::from_millis(65), 2));
		assert_eq!((a.max_tick, a.active_ticks), (Duration::from_millis(65), 2));
		let say = *t.commands().next().unwrap().1;
		assert_eq!((say.calls, say.lag_calls), (1, 0));
		assert_eq!(t.histogram[2], 1, "10 ms is in the 10 to 15 ms bucket");
		assert_eq!(t.histogram[8], 1, "70 ms is in the 50 to 75 ms bucket");
	}

	#[test]
	fn turned_off_timings_count_no_ticks() {
		let mut t = Timings::default();
		t.set_enabled(false);
		t.end_tick(Duration::from_millis(10), LIMIT);
		assert_eq!(t.ticks(), 0);
		assert!(t.summary(&EventBus::new(), LIMIT)[0].contains("off"));
	}

	#[test]
	fn history_keeps_the_newest_samples() {
		let net = Arc::new(ServerStats::default());
		let mut t = Timings::new(
			&TimingsConfig {
				history_length: 2,
				..Default::default()
			},
			net.clone(),
		);
		for i in 0..3 {
			t.end_tick(Duration::from_millis(10), LIMIT);
			for _ in 0..10 {
				net.count_received();
			}
			net.count_write(4, 100);
			t.push_sample(HistorySample {
				players: i,
				..Default::default()
			});
		}
		let players: Vec<_> = t.history().map(|s| s.players).collect();
		assert_eq!(players, [1, 2]);
		let last = t.history().last().unwrap();
		assert_eq!((last.ticks, last.packets_in, last.packets_out, last.bytes_out), (1, 10, 4, 100));
		assert!((last.mean_tick_ms - 10.0).abs() < 1e-9);
		assert_eq!(t.network().packets_in, 30);
		t.reset();
		assert_eq!(t.network(), NetCounters::default());
	}
}
