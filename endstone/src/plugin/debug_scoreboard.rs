//! A sidebar scoreboard with server debug data: the date and time, the player count, the TPS,
//! the tick time, the memory and the CPU usage of the server process.
//!
//! Add it with `Server::builder(config).plugin(DebugScoreboardPlugin)`. Each player sees the
//! scoreboard when they join. `/debugscoreboard` hides it or shows it again for that player.
//!
//! Needs the `debug-scoreboard` feature (on by default).

use crate::command::literal;
use crate::event::{PlayerJoin, Priority, ServerTick};
use crate::game::GameContext;
use crate::player::Player;
use crate::plugin::Plugin;
use crate::text::{TextColor, TextComponent};
use log::warn;
use sandstone::protocol::packets::packet_parts::scoreboard::{ObjectiveNumberFormat, ObjectiveType, UpdateScoreFormat};
use sandstone::protocol::packets::{DisplayObjectivePacket, UpdateObjectivesPacket, UpdateScorePacket};
use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// The objective name. The client does not show it.
const OBJECTIVE: &str = "endstone_debug";
/// The scoreboard display slot of the sidebar.
const SIDEBAR_SLOT: i32 = 1;
/// The number of ticks between two updates of the scoreboard and of the process data.
const UPDATE_INTERVAL: u64 = 20;
/// The current TPS uses the ticks of this period.
const TPS_NOW_WINDOW: Duration = Duration::from_secs(1);
const TPS_5M_WINDOW: Duration = Duration::from_secs(5 * 60);
const TPS_15M_WINDOW: Duration = Duration::from_secs(15 * 60);
/// The 1% low and 0.1% low tick times use the ticks of this period.
const LOW_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Shows the debug scoreboard and adds `/debugscoreboard`.
pub struct DebugScoreboardPlugin;

impl Plugin for DebugScoreboardPlugin {
	fn name(&self) -> &str {
		"debug_scoreboard"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.resources.insert(TickHistory::default());
		ctx.resources.insert(ProcessStats::new());

		// Record each tick. `last_tick_time` is the work time of the previous tick.
		ctx.events.listen::<ServerTick>().priority(Priority::MONITOR).handle(|ctx, e| {
			let work = ctx.last_tick_time();
			if let Some(history) = ctx.resources.get_mut::<TickHistory>() {
				history.record(Instant::now(), work);
			}
			if e.tick.is_multiple_of(UPDATE_INTERVAL) {
				refresh_process_stats(ctx);
				update_all(ctx);
			}
		});

		ctx.events.listen::<PlayerJoin>().priority(Priority::MONITOR).handle(|ctx, e| {
			let lines = lines(ctx);
			if let Some(player) = ctx.players.get_mut(e.player) {
				let mut board = DebugBoard::default();
				board.show(player, lines);
				player.attach(board);
			}
		});

		ctx.commands.register(literal("debugscoreboard").executes(|ctx, cmd| {
			let id = cmd.player()?;
			let lines = lines(ctx);
			let player = ctx.players.get_mut(id).ok_or("You are not online")?;
			let mut board = player.detach::<DebugBoard>().unwrap_or_default();
			let shown = if board.is_shown() {
				board.hide(player);
				false
			} else {
				board.show(player, lines);
				true
			};
			player.attach(board);
			let text = if shown {
				"on"
			} else {
				"off"
			};
			cmd.reply(ctx, TextComponent::new(format!("Debug scoreboard: {text}")).color(TextColor::Gray));
			Ok(())
		}));
	}
}

/// The scoreboard of one player. A player attachment.
#[derive(Default)]
struct DebugBoard {
	/// The lines that the client has, from the top. `None` if the scoreboard is hidden.
	sent: Option<Vec<TextComponent>>,
}

impl DebugBoard {
	fn is_shown(&self) -> bool {
		self.sent.is_some()
	}

	/// Make the objective, put it in the sidebar and send all lines.
	fn show(&mut self, player: &Player, lines: Vec<TextComponent>) {
		let title = TextComponent::new("Endstone Debug").color(TextColor::Gold).bold(true);
		player.connection.send(UpdateObjectivesPacket::new(
			OBJECTIVE.to_string(),
			0,
			Some(title),
			Some(ObjectiveType::Integer),
			Some(true),
			Some(ObjectiveNumberFormat::Blank),
		));
		player.connection.send(DisplayObjectivePacket::new(VarInt(SIDEBAR_SLOT), OBJECTIVE.to_string()));
		self.sent = Some(Vec::new());
		self.update(player, lines);
	}

	/// Remove the objective. The client removes it from the sidebar.
	fn hide(&mut self, player: &Player) {
		if self.sent.take().is_some() {
			player.connection.send(UpdateObjectivesPacket::new(OBJECTIVE.to_string(), 1, None, None, None, None));
		}
	}

	/// Send only the lines that changed. Each line is a score holder with a fixed text. The
	/// sidebar puts the highest score at the top, so the first line gets the highest score.
	fn update(&mut self, player: &Player, lines: Vec<TextComponent>) {
		let Some(sent) = &mut self.sent else { return };
		let count = lines.len();
		for (i, line) in lines.iter().enumerate() {
			if sent.get(i) == Some(line) {
				continue;
			}
			player.connection.send(UpdateScorePacket::new(
				format!("line{i}"),
				OBJECTIVE.to_string(),
				VarInt((count - i) as i32),
				PrefixedOptional::new(Some(line.clone())),
				PrefixedOptional::new(Some(UpdateScoreFormat::Blank)),
			));
		}
		*sent = lines;
	}
}

fn update_all(ctx: &mut GameContext) {
	if !ctx.players.iter().any(|(_, p)| p.get::<DebugBoard>().is_some_and(DebugBoard::is_shown)) {
		return;
	}
	let lines = lines(ctx);
	for (_, player) in ctx.players.iter_mut() {
		let Some(mut board) = player.detach::<DebugBoard>() else { continue };
		board.update(player, lines.clone());
		player.attach(board);
	}
}

/// The lines of the scoreboard, from the top.
fn lines(ctx: &GameContext) -> Vec<TextComponent> {
	let now = Instant::now();
	let target_tps = ctx.config.tps.max(1) as f64;
	let history = ctx.resources.get::<TickHistory>();
	let tps = |window| history.and_then(|h| h.tps(now, window)).map(|t| t.min(target_tps));
	let lows = history.and_then(|h| h.lows(now, LOW_WINDOW));
	let stats = ctx.resources.get::<ProcessStats>();
	let budget_ms = 1000.0 / target_tps;

	let tps_value = |tps: Option<f64>| match tps {
		Some(tps) => TextComponent::new(format!("{tps:.1}")).color(tps_color(tps / target_tps)),
		None => TextComponent::new("-").color(TextColor::DarkGray),
	};
	let ms_value = |ms: Option<f64>| match ms {
		Some(ms) => TextComponent::new(format!("{ms:.1} ms")).color(ms_color(ms / budget_ms)),
		None => TextComponent::new("-").color(TextColor::DarkGray),
	};

	vec![
		TextComponent::new(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()).color(TextColor::Gray),
		TextComponent::new(""),
		label("Players").append(TextComponent::new(format!("{}/{}", ctx.players.len(), ctx.config.max_players)).color(TextColor::White)),
		TextComponent::new(""),
		label("TPS")
			.append(tps_value(tps(TPS_NOW_WINDOW)))
			.append(TextComponent::new(", ").color(TextColor::DarkGray))
			.append(tps_value(tps(TPS_5M_WINDOW)))
			.append(TextComponent::new(", ").color(TextColor::DarkGray))
			.append(tps_value(tps(TPS_15M_WINDOW))),
		label("Tick").append(ms_value(Some(ctx.last_tick_time().as_secs_f64() * 1000.0))),
		label(" 1% low").append(ms_value(lows.map(|l| l.one_percent))),
		label(" 0.1% low").append(ms_value(lows.map(|l| l.tenth_percent))),
		TextComponent::new(""),
		label("RAM").append(match stats.and_then(|s| s.memory) {
			Some(bytes) => TextComponent::new(format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))).color(TextColor::White),
			None => TextComponent::new("-").color(TextColor::DarkGray),
		}),
		label("CPU").append(match stats.and_then(|s| s.cpu) {
			Some(cpu) => TextComponent::new(format!("{cpu:.1}%")).color(TextColor::White),
			None => TextComponent::new("-").color(TextColor::DarkGray),
		}),
	]
}

fn label(name: &str) -> TextComponent {
	TextComponent::new(format!("{name}: ")).color(TextColor::Gray)
}

/// `ratio` is the TPS divided by the target TPS.
fn tps_color(ratio: f64) -> TextColor {
	if ratio >= 0.95 {
		TextColor::Green
	} else if ratio >= 0.75 {
		TextColor::Yellow
	} else {
		TextColor::Red
	}
}

/// `ratio` is the tick time divided by the time of one tick at the target TPS.
fn ms_color(ratio: f64) -> TextColor {
	if ratio <= 0.5 {
		TextColor::Green
	} else if ratio <= 1.0 {
		TextColor::Yellow
	} else {
		TextColor::Red
	}
}

/// The start time and the work time of each tick in the last 15 minutes.
#[derive(Default)]
struct TickHistory {
	ticks: VecDeque<(Instant, Duration)>,
}

/// The mean of the slowest 1% and the slowest 0.1% of the ticks, in milliseconds.
#[derive(Clone, Copy)]
struct TickLows {
	one_percent: f64,
	tenth_percent: f64,
}

impl TickHistory {
	fn record(&mut self, now: Instant, work: Duration) {
		self.ticks.push_back((now, work));
		while self.ticks.front().is_some_and(|&(at, _)| now.duration_since(at) > TPS_15M_WINDOW) {
			self.ticks.pop_front();
		}
	}

	/// The ticks in the last `window`. If the server started less than `window` ago, all ticks.
	fn window(&self, now: Instant, window: Duration) -> impl Iterator<Item = &(Instant, Duration)> {
		let start = self.ticks.partition_point(|&(at, _)| now.duration_since(at) > window);
		self.ticks.range(start..)
	}

	/// The ticks in one second, from the time between the first and the last tick in `window`.
	fn tps(&self, now: Instant, window: Duration) -> Option<f64> {
		let mut ticks = self.window(now, window);
		let first = ticks.next()?.0;
		let (count, last) = ticks.fold((0usize, first), |(n, _), &(at, _)| (n + 1, at));
		let span = last.duration_since(first).as_secs_f64();
		(count > 0 && span > 0.0).then(|| count as f64 / span)
	}

	/// The slowest ticks in `window`. The "low" name comes from frame rates: a slow tick is a
	/// low tick rate.
	fn lows(&self, now: Instant, window: Duration) -> Option<TickLows> {
		let mut ms: Vec<f64> = self.window(now, window).map(|&(_, work)| work.as_secs_f64() * 1000.0).collect();
		if ms.is_empty() {
			return None;
		}
		ms.sort_unstable_by(|a, b| b.total_cmp(a));
		let mean_of_slowest = |fraction: f64| {
			let n = ((ms.len() as f64 * fraction).ceil() as usize).clamp(1, ms.len());
			ms[..n].iter().sum::<f64>() / n as f64
		};
		Some(TickLows {
			one_percent: mean_of_slowest(0.01),
			tenth_percent: mean_of_slowest(0.001),
		})
	}
}

/// The memory and CPU usage of the server process. sysinfo reads them on a blocking thread,
/// because on some systems it reads the data of all processes, which can take some
/// milliseconds.
struct ProcessStats {
	/// `None` while a refresh runs (the refresh has the `System`), or if sysinfo cannot read
	/// this system.
	system: Option<System>,
	pid: Option<Pid>,
	cpu_count: usize,
	/// The resident memory, in bytes.
	memory: Option<u64>,
	/// The CPU usage, in percent of all CPUs.
	cpu: Option<f32>,
}

impl ProcessStats {
	fn new() -> Self {
		let pid = sysinfo::get_current_pid().inspect_err(|e| warn!("Debug scoreboard: cannot get the process ID: {e}")).ok();
		let system = System::new().inspect_err(|e| warn!("Debug scoreboard: cannot read the system data: {e}")).ok();
		Self {
			system: system.filter(|_| pid.is_some()),
			pid,
			cpu_count: std::thread::available_parallelism().map_or(1, |n| n.get()),
			memory: None,
			cpu: None,
		}
	}
}

/// Start a refresh of the process data, if no refresh runs. The values come at a later tick.
fn refresh_process_stats(ctx: &mut GameContext) {
	let Some(stats) = ctx.resources.get_mut::<ProcessStats>() else { return };
	let (Some(mut system), Some(pid)) = (stats.system.take(), stats.pid) else { return };
	let cpu_count = stats.cpu_count as f32;
	let refresh = tokio::task::spawn_blocking(move || {
		system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_memory().with_cpu());
		let process = system.process(pid);
		// sysinfo gives the CPU usage in percent of one CPU.
		let values = process.map(|p| (p.memory(), p.cpu_usage() / cpu_count));
		(system, values)
	});
	ctx.scheduler.spawn_async_then(refresh, |ctx, result| {
		let Some(stats) = ctx.resources.get_mut::<ProcessStats>() else { return };
		match result {
			Ok((system, values)) => {
				stats.system = Some(system);
				stats.memory = values.map(|v| v.0);
				stats.cpu = values.map(|v| v.1);
			}
			Err(e) => warn!("Debug scoreboard: the process data refresh failed: {e}"),
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	fn history(interval_ms: u64, works_ms: &[u64]) -> (TickHistory, Instant) {
		let start = Instant::now();
		let mut h = TickHistory::default();
		let mut at = start;
		for &w in works_ms {
			h.record(at, Duration::from_millis(w));
			at += Duration::from_millis(interval_ms);
		}
		(h, at - Duration::from_millis(interval_ms))
	}

	#[test]
	fn tps_from_tick_interval() {
		let (h, now) = history(50, &[1; 100]);
		assert!((h.tps(now, TPS_NOW_WINDOW).unwrap() - 20.0).abs() < 1e-9);
		assert!((h.tps(now, TPS_5M_WINDOW).unwrap() - 20.0).abs() < 1e-9);
		let (h, now) = history(100, &[1; 100]);
		assert!((h.tps(now, TPS_15M_WINDOW).unwrap() - 10.0).abs() < 1e-9);
	}

	#[test]
	fn tps_needs_two_ticks() {
		let (h, now) = history(50, &[1]);
		assert!(h.tps(now, TPS_NOW_WINDOW).is_none());
	}

	#[test]
	fn lows_are_the_mean_of_the_slowest_ticks() {
		// 2000 ticks: 1% is 20 ticks, 0.1% is 2 ticks.
		let mut works = vec![1u64; 2000];
		works[10] = 100;
		works[20] = 50;
		for w in &mut works[100..118] {
			*w = 10;
		}
		let (h, now) = history(50, &works);
		let lows = h.lows(now, LOW_WINDOW).unwrap();
		assert!((lows.tenth_percent - 75.0).abs() < 1e-9);
		assert!((lows.one_percent - (100.0 + 50.0 + 18.0 * 10.0) / 20.0).abs() < 1e-9);
	}

	#[test]
	fn old_ticks_are_removed() {
		let mut h = TickHistory::default();
		let start = Instant::now();
		h.record(start, Duration::ZERO);
		h.record(start + TPS_15M_WINDOW + Duration::from_secs(1), Duration::ZERO);
		assert_eq!(h.ticks.len(), 1);
	}
}
