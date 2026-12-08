//! The HTML timings report. `GameContext::timings_report` copies the measurements and the state
//! of the server on the game loop. `TimingsReport::write` makes one HTML file with the data
//! and a viewer in it (no external files), so it can run on another thread.
//!
//! The file names are `timings-YYYY-MM-DD_HH-MM-SS.html` (UTC), in `[timings] folder`.
//! `GameContext::write_timings_report` does all of this, and `TimingsReport::to_json` gives the
//! same data as JSON for other programs.

use super::{HISTOGRAM_LIMITS_MS, HistorySample, Stat};
use crate::game::GameContext;
use crate::scheduler::TaskKind;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The page. The data goes in place of `DATA_MARKER`.
const TEMPLATE: &str = include_str!("report.html");
const DATA_MARKER: &str = "\"__TIMINGS_DATA__\"";
/// The most chunks with the most entities in each world.
const TOP_CHUNKS: usize = 10;
/// The prefix of the report file names. The web viewer serves only these files.
pub(crate) const FILE_PREFIX: &str = "timings-";

/// A copy of the timings and of the server state, ready to write.
#[derive(Debug, Clone, Serialize)]
pub struct TimingsReport {
	/// The file name of the report, for example `timings-2026-12-07_10-30-00.html`.
	#[serde(skip)]
	pub file_name: String,
	scaffolding_version: &'static str,
	created_ms: u128,
	started_ms: u128,
	duration_secs: f64,
	enabled: bool,
	verbose: bool,
	target_tps: u32,
	tick_budget_ms: f64,
	lag_limit_ms: f64,
	tick: u64,
	ticks: u64,
	tick_total_ms: f64,
	tick_max_ms: f64,
	lag_ticks: u64,
	lag_total_ms: f64,
	histogram: Vec<Bucket>,
	recent_ticks_ms: Vec<f64>,
	systems: Vec<Entry>,
	listeners: Vec<Entry>,
	tasks: Vec<Entry>,
	commands: Vec<Entry>,
	packets: Vec<Entry>,
	entities: Vec<Entry>,
	plugins: Vec<PluginInfo>,
	history: Vec<HistorySample>,
	worlds: Vec<World>,
	players: Vec<PlayerInfo>,
	network: NetworkInfo,
	system: SystemInfo,
	config: String,
}

/// The network numbers since the last reset of the timings.
#[derive(Debug, Clone, Serialize)]
struct NetworkInfo {
	#[serde(flatten)]
	counters: crate::game::metrics::NetCounters,
	compression_threshold: Option<i32>,
	compression_level: u32,
	batch_packets: bool,
	max_batch_bytes: usize,
	/// The packets to clients, by type, most bytes first.
	sent_types: Vec<PacketTypeInfo>,
}

#[derive(Debug, Clone, Serialize)]
struct PacketTypeInfo {
	id: i32,
	name: String,
	packets: u64,
	bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
struct Bucket {
	from_ms: u64,
	/// `None` for the last bucket (no upper limit).
	to_ms: Option<u64>,
	ticks: u64,
}

/// One measured entry (system, listener, task, command, packet or entity type).
#[derive(Debug, Clone, Default, Serialize)]
struct Entry {
	name: String,
	/// The plugin, for listeners and tasks.
	plugin: Option<String>,
	/// More text: the event type of a listener, the closure of a task.
	detail: Option<String>,
	/// The kind of a task.
	kind: Option<TaskKind>,
	id: Option<u64>,
	total_ms: f64,
	calls: u64,
	max_ms: f64,
	lag_ms: f64,
	lag_calls: u64,
	max_tick_ms: f64,
	active_ticks: u64,
}

impl Entry {
	fn new(name: impl Into<String>, stat: &Stat) -> Self {
		Self {
			name: name.into(),
			total_ms: ms(stat.total),
			calls: stat.calls,
			max_ms: ms(stat.max),
			lag_ms: ms(stat.lag_total),
			lag_calls: stat.lag_calls,
			max_tick_ms: ms(stat.max_tick),
			active_ticks: stat.active_ticks,
			..Default::default()
		}
	}
}

#[derive(Debug, Clone, Serialize)]
struct PluginInfo {
	name: String,
	listeners: usize,
}

#[derive(Debug, Clone, Serialize)]
struct World {
	name: String,
	dimension: String,
	chunks: usize,
	players: usize,
	entities: usize,
	/// The entity types and their counts, most first.
	entity_types: Vec<(&'static str, usize)>,
	/// The chunks with the most entities: x, z, entities.
	top_chunks: Vec<(i32, i32, usize)>,
}

#[derive(Debug, Clone, Serialize)]
struct PlayerInfo {
	name: String,
	world: String,
	latency_ms: i32,
	game_mode: String,
	/// The counters of the connection since the player joined.
	connected_secs: f64,
	packets_in: u64,
	packets_out: u64,
	bytes_out: u64,
	writes: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
struct SystemInfo {
	os: Option<String>,
	kernel: Option<String>,
	arch: String,
	cpu: Option<String>,
	physical_cores: Option<usize>,
	threads: usize,
	memory_total_bytes: Option<u64>,
	memory_used_bytes: Option<u64>,
	process_memory_bytes: Option<u64>,
	system_uptime_secs: Option<u64>,
	process_id: u32,
}

impl GameContext {
	/// Copy the timings and the state of the server for an HTML report. Use
	/// `TimingsReport::write` to make the file.
	pub fn timings_report(&self) -> TimingsReport {
		let t = &self.timings;
		let now = SystemTime::now();
		let events = &self.events;
		let owner = |o: Option<usize>| o.and_then(|o| events.owner_name(o)).map(str::to_string);
		let lag_limit = self.slow_tick_limit();

		let systems = t.systems.iter().map(|(name, stat)| Entry::new(*name, stat)).collect();
		let listeners = t
			.listeners
			.iter()
			.map(|(id, l)| Entry {
				plugin: owner(l.owner),
				id: Some(id.0),
				..Entry::new(l.event, &l.stat)
			})
			.collect();
		let tasks = t
			.tasks
			.iter()
			.map(|(id, task)| Entry {
				plugin: owner(task.owner),
				detail: Some(task.name.to_string()),
				kind: Some(task.kind),
				id: Some(id.raw()),
				..Entry::new(task_label(task.name), &task.stat)
			})
			.collect();
		let commands = t.commands.iter().map(|(name, stat)| Entry::new(format!("/{name}"), stat)).collect();
		let packets = t
			.packets
			.iter()
			.map(|(id, p)| Entry {
				id: Some(*id as u64),
				..Entry::new(p.name.clone(), &p.stat)
			})
			.collect();
		let entities = t.entities.iter().map(|(name, stat)| Entry::new(*name, stat)).collect();

		let plugins = t
			.plugins
			.iter()
			.map(|name| PluginInfo {
				name: name.clone(),
				listeners: t.listeners.values().filter(|l| l.owner.and_then(|o| events.owner_name(o)) == Some(name.as_str())).count(),
			})
			.collect();

		let mut buckets = Vec::with_capacity(t.histogram.len());
		for (i, &ticks) in t.histogram.iter().enumerate() {
			buckets.push(Bucket {
				from_ms: if i == 0 {
					0
				} else {
					HISTOGRAM_LIMITS_MS[i - 1]
				},
				to_ms: HISTOGRAM_LIMITS_MS.get(i).copied(),
				ticks,
			});
		}

		let file_name = file_name(now);
		TimingsReport {
			file_name,
			scaffolding_version: env!("CARGO_PKG_VERSION"),
			created_ms: unix_ms(now),
			started_ms: unix_ms(t.started_at),
			duration_secs: t.elapsed().as_secs_f64(),
			enabled: t.enabled,
			verbose: t.verbose,
			target_tps: self.config.tps,
			tick_budget_ms: ms(self.tick_budget()),
			lag_limit_ms: ms(lag_limit),
			tick: self.tick,
			ticks: t.ticks,
			tick_total_ms: ms(t.tick_total),
			tick_max_ms: ms(t.tick_max),
			lag_ticks: t.lag_ticks,
			lag_total_ms: ms(t.lag_total),
			histogram: buckets,
			recent_ticks_ms: t.recent.iter().map(|d| ms(*d)).collect(),
			systems,
			listeners,
			tasks,
			commands,
			packets,
			entities,
			plugins,
			history: t.history.iter().cloned().collect(),
			worlds: self.report_worlds(),
			players: self.report_players(),
			network: self.report_network(),
			system: system_info(),
			config: redacted_config(&self.config),
		}
	}

	fn report_worlds(&self) -> Vec<World> {
		self.instances
			.iter()
			.map(|(id, instance)| {
				let mut types: HashMap<&'static str, usize> = HashMap::new();
				let mut chunks: HashMap<(i32, i32), usize> = HashMap::new();
				let mut entities = 0;
				for (_, e) in self.entities.iter().filter(|(_, e)| e.instance() == id) {
					entities += 1;
					*types.entry(e.entity_type().name()).or_default() += 1;
					let p = e.position();
					*chunks.entry(((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4)).or_default() += 1;
				}
				let mut entity_types: Vec<_> = types.into_iter().collect();
				entity_types.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
				let mut top_chunks: Vec<_> = chunks.into_iter().map(|((x, z), n)| (x, z, n)).collect();
				top_chunks.sort_by(|a, b| b.2.cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
				top_chunks.truncate(TOP_CHUNKS);
				World {
					name: world_name(id, instance),
					dimension: instance.dimension_key.to_string(),
					chunks: instance.loaded_chunk_count(),
					players: self.players.values().filter(|p| p.instance() == id).count(),
					entities,
					entity_types,
					top_chunks,
				}
			})
			.collect()
	}

	fn report_network(&self) -> NetworkInfo {
		let mut sent_types: Vec<_> = self
			.timings
			.sent_types()
			.iter()
			.map(|(id, packets, bytes)| PacketTypeInfo {
				id,
				name: crate::network::stats::outbound_type_name(id),
				packets,
				bytes,
			})
			.collect();
		sent_types.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.id.cmp(&b.id)));
		let network = &self.config.network;
		NetworkInfo {
			counters: self.timings.network(),
			compression_threshold: self.config.compression_threshold,
			compression_level: crate::network::compression_level(),
			batch_packets: network.batch_packets,
			max_batch_bytes: network.max_batch_bytes,
			sent_types,
		}
	}

	/// Copy the timings, then write the HTML report on the blocking thread pool (or at once, if
	/// there is no Tokio runtime), and run `then` on the game loop with the result. The file
	/// name does not replace an older report.
	pub fn write_timings_report(&mut self, then: impl FnOnce(&mut GameContext, anyhow::Result<WrittenReport>) + Send + 'static) {
		self.write_timings_report_in(false, then);
	}

	/// The same as `write_timings_report`, but write the file at once on the game loop if `now`
	/// is true (for an RCON sender, which gets the answer in its response).
	pub(crate) fn write_timings_report_in(&mut self, now: bool, then: impl FnOnce(&mut GameContext, anyhow::Result<WrittenReport>) + Send + 'static) {
		let mut report = self.timings_report();
		let folder = PathBuf::from(&self.config.timings.folder);
		report.file_name = free_name(&folder, &report.file_name);
		let url = self.config.timings.report_url(&report.file_name);
		let write = move || {
			report.write(&folder).map(|path| WrittenReport {
				path: std::path::absolute(&path).unwrap_or(path),
				url,
			})
		};
		if now || tokio::runtime::Handle::try_current().is_err() {
			let result = write();
			then(self, result);
			return;
		}
		self.scheduler.spawn_async_then(tokio::task::spawn_blocking(write), move |ctx, result| {
			let result = result.map_err(anyhow::Error::from).and_then(|written| written);
			then(ctx, result);
		});
	}

	fn report_players(&self) -> Vec<PlayerInfo> {
		let mut players: Vec<_> = self
			.players
			.values()
			.map(|p| PlayerInfo {
				name: p.name.clone(),
				world: self.instances.get(p.instance()).map_or_else(|| "(none)".to_string(), |i| world_name(p.instance(), i)),
				latency_ms: p.latency(),
				game_mode: format!("{:?}", p.game_mode).to_lowercase(),
				connected_secs: p.connection.stats().connected_for().as_secs_f64(),
				packets_in: p.connection.stats().packets_in(),
				packets_out: p.connection.stats().packets_out(),
				bytes_out: p.connection.stats().bytes_out(),
				writes: p.connection.stats().writes(),
			})
			.collect();
		players.sort_by_key(|p| p.name.to_lowercase());
		players
	}
}

/// A report file that `GameContext::write_timings_report` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenReport {
	/// The absolute path of the file.
	pub path: PathBuf,
	/// The link to the report on the timings web server, if it has a port.
	pub url: Option<String>,
}

impl TimingsReport {
	/// The data of the report as JSON: the same data as the HTML page has.
	///
	/// # Errors
	/// If the data cannot be written as JSON.
	pub fn to_json(&self) -> serde_json::Result<String> {
		serde_json::to_string(self)
	}

	/// The whole HTML page.
	///
	/// # Errors
	/// If the data cannot be written as JSON.
	pub fn to_html(&self) -> serde_json::Result<String> {
		let json = serde_json::to_string(self)?;
		// The data is in a <script> element, so "</" must not close it. "\u2028" and "\u2029"
		// are line ends in old JavaScript.
		let json = json.replace("</", "<\\/").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
		Ok(TEMPLATE.replacen(DATA_MARKER, &json, 1))
	}

	/// Write the report to `folder`, and make the folder if it does not exist. Returns the path
	/// of the file. If a file with the same name exists, the name gets a number.
	///
	/// # Errors
	/// If the folder or the file cannot be written.
	pub fn write(&self, folder: impl AsRef<Path>) -> anyhow::Result<PathBuf> {
		let folder = folder.as_ref();
		std::fs::create_dir_all(folder)?;
		let html = self.to_html()?;
		let path = folder.join(&self.file_name);
		std::fs::write(&path, html)?;
		Ok(path)
	}
}

/// A short name for a task: its closure type name without the `{{closure}}` parts.
fn task_label(name: &str) -> String {
	let base: Vec<&str> = name.split("::").filter(|part| !part.starts_with("{{")).collect();
	match base.len() {
		0 => name.to_string(),
		1 => base[0].to_string(),
		n => base[n - 2..].join("::"),
	}
}

fn world_name(id: crate::instance::InstanceId, instance: &crate::instance::Instance) -> String {
	match instance.name() {
		Some(name) => name.to_string(),
		None => format!("{id:?}"),
	}
}

fn ms(d: Duration) -> f64 {
	d.as_secs_f64() * 1000.0
}

fn unix_ms(t: SystemTime) -> u128 {
	t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// The file name of a report made at `time` (UTC).
pub(crate) fn file_name(time: SystemTime) -> String {
	let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
	let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
	let (y, m, d) = civil_from_days(days);
	format!("{FILE_PREFIX}{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}.html", rest / 3600, rest / 60 % 60, rest % 60)
}

/// A date from the days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
	let m = if mp < 10 {
		mp + 3
	} else {
		mp - 9
	} as u32;
	let y = yoe + era * 400 + i64::from(m <= 2);
	(y, m, d)
}

/// The config as TOML, with the values of passwords, secrets and tokens hidden.
fn redacted_config(config: &crate::config::ServerConfig) -> String {
	fn hide(value: &mut toml::Value) {
		match value {
			toml::Value::Table(table) => {
				for (key, value) in table.iter_mut() {
					let key = key.to_lowercase();
					let secret = ["password", "secret", "token", "key"].iter().any(|word| key.contains(word));
					match value {
						toml::Value::String(s) if secret && !s.is_empty() => *s = "(hidden)".to_string(),
						_ => hide(value),
					}
				}
			}
			toml::Value::Array(items) => items.iter_mut().for_each(hide),
			_ => {}
		}
	}
	match toml::Value::try_from(config) {
		Ok(mut value) => {
			hide(&mut value);
			toml::to_string_pretty(&value).unwrap_or_else(|e| format!("# The config cannot be shown: {e}"))
		}
		Err(e) => format!("# The config cannot be shown: {e}"),
	}
}

fn system_info() -> SystemInfo {
	let mut info = SystemInfo {
		os: sysinfo::System::long_os_version().ok(),
		kernel: sysinfo::System::kernel_version().ok(),
		arch: sysinfo::System::cpu_arch(),
		physical_cores: sysinfo::System::physical_core_count().ok(),
		threads: std::thread::available_parallelism().map_or(1, |n| n.get()),
		system_uptime_secs: sysinfo::System::uptime().ok(),
		process_id: std::process::id(),
		..Default::default()
	};
	if let Ok(mut system) = sysinfo::System::new() {
		system.refresh_memory();
		info.memory_total_bytes = Some(system.total_memory());
		info.memory_used_bytes = Some(system.used_memory());
		system.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
		info.cpu = system.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty());
		if let Ok(pid) = sysinfo::get_current_pid() {
			system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::Some(&[pid]), true, sysinfo::ProcessRefreshKind::nothing().with_memory());
			info.process_memory_bytes = system.process(pid).map(|p| p.memory());
		}
	}
	info
}

/// The report files in `folder`, newest first.
pub(crate) fn list_reports(folder: &Path) -> Vec<String> {
	let Ok(dir) = std::fs::read_dir(folder) else { return Vec::new() };
	let mut names: Vec<String> = dir
		.filter_map(|e| e.ok())
		.filter_map(|e| e.file_name().into_string().ok())
		.filter(|name| is_report_name(name))
		.collect();
	// The names have the time in them, so the name order is the time order.
	names.sort_unstable_by(|a, b| b.cmp(a));
	names
}

/// True if `name` is the name of a report file (no folders, only safe characters).
pub(crate) fn is_report_name(name: &str) -> bool {
	name.starts_with(FILE_PREFIX) && name.ends_with(".html") && name.len() <= 96 && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) && !name.contains("..")
}

/// A file name that does not exist in `folder`: `name`, or `name` with `-2`, `-3`, ... before
/// `.html`.
pub(crate) fn free_name(folder: &Path, name: &str) -> String {
	if !folder.join(name).exists() {
		return name.to_string();
	}
	let stem = name.strip_suffix(".html").unwrap_or(name);
	(2..1000).map(|n| format!("{stem}-{n}.html")).find(|n| !folder.join(n).exists()).unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;

	#[test]
	fn file_names_have_the_utc_time() {
		let t = UNIX_EPOCH + Duration::from_secs(1_796_639_405);
		assert_eq!(file_name(t), "timings-2026-12-07_10-30-05.html");
		assert_eq!(file_name(UNIX_EPOCH), "timings-1970-01-01_00-00-00.html");
		assert!(is_report_name(&file_name(t)));
		assert!(is_report_name("timings-2026-12-07_10-30-05-2.html"));
		for bad in ["../timings-a.html", "timings-a.htm", "other.html", "timings-a/b.html", "timings-..html"] {
			assert!(!is_report_name(bad), "{bad}");
		}
	}

	#[test]
	fn task_labels_drop_closures() {
		assert_eq!(task_label("scale::main::{{closure}}::{{closure}}"), "scale::main");
		assert_eq!(task_label("my_plugin::Spawner::enable::{{closure}}"), "Spawner::enable");
		assert_eq!(task_label("f"), "f");
	}

	#[test]
	fn config_hides_secrets() {
		let mut config = ServerConfig::default();
		config.rcon.password = "hunter2".to_string();
		config.proxy.velocity_secret = "s3cret".to_string();
		let text = redacted_config(&config);
		assert!(!text.contains("hunter2") && !text.contains("s3cret"), "{text}");
		assert!(text.contains("(hidden)"));
		assert!(text.contains("motd"));
	}

	#[test]
	fn report_has_the_data_and_cannot_close_its_script() {
		let mut ctx = GameContext::new(ServerConfig::default());
		ctx.timings.record_system("a </script> system", Duration::from_millis(2));
		ctx.timings.record_command("say", Duration::from_millis(1));
		ctx.timings.end_tick(Duration::from_millis(3), Duration::from_millis(50));
		let report = ctx.timings_report();
		assert_eq!(report.ticks, 1);
		let json: serde_json::Value = serde_json::from_str(&report.to_json().unwrap()).unwrap();
		assert_eq!(json["ticks"], 1);
		assert_eq!(json["network"]["packets_out"], 0);
		let html = report.to_html().unwrap();
		assert!(!html.contains(DATA_MARKER));
		assert!(html.contains("\"name\":\"/say\""));
		assert!(html.contains("a <\\/script> system"));
		assert_eq!(html.matches("</script>").count(), TEMPLATE.matches("</script>").count());

		let folder = std::env::temp_dir().join(format!("scaffolding-timings-test-{}", std::process::id()));
		let path = report.write(&folder).unwrap();
		assert_eq!(list_reports(&folder), std::slice::from_ref(&report.file_name));
		assert_eq!(free_name(&folder, &report.file_name), report.file_name.replace(".html", "-2.html"));
		assert!(std::fs::read_to_string(&path).unwrap().starts_with("<!DOCTYPE html>"));
		let _ = std::fs::remove_dir_all(&folder);
	}
}
