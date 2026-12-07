//! Server configuration, read from a TOML file.

use crate::player::gamemode::GameMode;
use log::LevelFilter;
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
	/// The address and port to listen on.
	pub bind_address: String,
	/// The text in the server list.
	pub motd: String,
	pub max_players: i32,
	/// Packets larger than this many bytes are compressed. `None` turns compression off.
	pub compression_threshold: Option<i32>,
	pub view_distance: i32,
	pub simulation_distance: i32,
	/// The save folder (vanilla: `level-name`). Only `scaffolding-vanilla` uses it.
	pub level_name: String,
	/// The game mode of new players (vanilla: `gamemode`).
	pub default_gamemode: GameMode,
	/// Server ticks per second. Vanilla uses 20.
	pub tps: u32,
	/// One of: error, warn, info, debug, trace.
	pub log_level: String,
	/// If true, only the players in `whitelist` can join.
	pub whitelist_enabled: bool,
	/// Player names or UUIDs that can join when `whitelist_enabled` is true.
	pub whitelist: Vec<String>,
	/// Player names or UUIDs that cannot join.
	pub banned_players: Vec<String>,
	/// Player names or UUIDs that get `op_permission_level` when they join.
	pub operators: Vec<String>,
	/// The permission level of operators (1 to 4). The console has level 4.
	pub op_permission_level: u8,
	/// If true, players that a Transfer packet sent from another server can join (vanilla:
	/// `accepts-transfers`). If false, they get "Transfers are disabled".
	pub accepts_transfers: bool,
	/// A warning is logged when a tick takes longer than this many milliseconds. 0 uses the time
	/// of one tick at `tps` (50 ms at 20 TPS).
	pub slow_tick_warning_ms: u64,
	/// The proxy in front of this server (`[proxy]`).
	pub proxy: ProxyConfig,
	/// The network limits (`[limits]`).
	pub limits: NetworkLimits,
	/// The compression level and packet batching (`[network]`).
	pub network: NetworkConfig,
	/// The Prometheus metrics endpoint (`[metrics]`). It needs the `prometheus` feature of the
	/// crate.
	pub metrics: MetricsConfig,
	/// The chunk send limits (`[chunks]`).
	pub chunks: ChunkSendConfig,
	/// Remote administration with the Source RCON protocol (`[rcon]`). It needs the `rcon`
	/// feature of the crate.
	pub rcon: RconConfig,
	/// The GameSpy 4 query protocol for server lists (`[query]`). It needs the `rcon` feature of
	/// the crate.
	pub query: QueryConfig,
	/// The timings and their HTML reports (`[timings]`). It needs the `timings` feature of the
	/// crate.
	pub timings: TimingsConfig,
}

/// How the server writes packets to the clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
	/// The zlib level of compressed packets, from 0 (no compression, fastest) to 9 (smallest,
	/// slowest). The default 6 is the zlib default. A low level uses less CPU and more bandwidth.
	/// `compression_threshold` selects which packets are compressed.
	pub compression_level: u32,
	/// If true, a connection writes all the packets that are ready in one socket write. This
	/// uses fewer system calls and fewer TCP segments when many packets go out in one tick.
	pub batch_packets: bool,
	/// The most bytes in one batched write. A batch is at least one packet.
	pub max_batch_bytes: usize,
}

impl Default for NetworkConfig {
	fn default() -> Self {
		Self {
			compression_level: 6,
			batch_packets: true,
			max_batch_bytes: 64 * 1024,
		}
	}
}

/// A Prometheus endpoint (`GET /metrics`) with the tick time, the TPS, the players, the entities,
/// the loaded chunks and the packets in and out. It is off by default.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricsConfig {
	pub enabled: bool,
	/// The TCP address and port. The default is localhost only.
	pub bind_address: String,
}

impl Default for MetricsConfig {
	fn default() -> Self {
		Self {
			enabled: false,
			bind_address: "127.0.0.1:9225".to_string(),
		}
	}
}

/// The RCON server. It is off by default. Hosting panels and tools such as `mcrcon` use it to
/// run commands. The commands run as `CommandSender::Remote` with permission level 4.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RconConfig {
	pub enabled: bool,
	/// The TCP address and port. The default is localhost only. Use another address only behind
	/// a firewall: RCON sends the password and the commands without encryption.
	pub bind_address: String,
	/// The password. The server does not start with RCON enabled and an empty password.
	pub password: String,
	/// After this many wrong passwords from one IP address, the server blocks the address. 0
	/// turns the limit off.
	pub max_failed_logins: u32,
	/// How long a blocked IP address stays blocked, in seconds. The count of wrong passwords
	/// also goes back to 0 after this time with no wrong password.
	pub block_secs: u64,
	/// The most RCON connections at the same time.
	pub max_connections: usize,
}

impl Default for RconConfig {
	fn default() -> Self {
		Self {
			enabled: false,
			bind_address: "127.0.0.1:25575".to_string(),
			password: String::new(),
			max_failed_logins: 5,
			block_secs: 300,
			max_connections: 8,
		}
	}
}

/// The timings (`/timings`) and their HTML reports. `/timings off` and `/timings report` write a
/// report to `folder`. If `port` is set, the server also shows the reports on that HTTP port.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TimingsConfig {
	/// If true, the timings measure from the start of the server. `/timings on` and
	/// `/timings off` change this while the server runs.
	pub enabled: bool,
	/// If true, the timings also measure each packet type and each entity type.
	/// `/timings verbon` and `/timings verboff` change this while the server runs.
	pub verbose: bool,
	/// The folder of the HTML reports.
	pub folder: String,
	/// The TCP port of the web viewer for the reports. Empty (the default): no web viewer, and
	/// the reports are only local files. The viewer has no authentication, and the reports show
	/// the player names and the config (without passwords and secrets).
	pub port: String,
	/// The address that the web viewer binds to. The default is all addresses.
	pub bind_host: String,
	/// The host name or address in the report links. Empty: `bind_host`, or `localhost` if
	/// `bind_host` is all addresses. Set it to the address that players use.
	pub public_host: String,
	/// The time of one history entry (TPS, tick time, players, entities, chunks, memory), in
	/// seconds.
	pub history_interval_secs: u64,
	/// The most history entries. Older entries are removed.
	pub history_length: usize,
}

impl Default for TimingsConfig {
	fn default() -> Self {
		Self {
			enabled: true,
			verbose: true,
			folder: "timings".to_string(),
			port: String::new(),
			bind_host: "0.0.0.0".to_string(),
			public_host: String::new(),
			history_interval_secs: 60,
			history_length: 240,
		}
	}
}

impl TimingsConfig {
	/// The port of the web viewer, or `None` if `port` is empty.
	///
	/// # Errors
	/// If `port` is not a port number from 1 to 65535.
	pub fn web_port(&self) -> anyhow::Result<Option<u16>> {
		let port = self.port.trim();
		if port.is_empty() {
			return Ok(None);
		}
		match port.parse::<u16>() {
			Ok(0) | Err(_) => anyhow::bail!("timings.port must be empty or a port number from 1 to 65535, not {port:?}"),
			Ok(p) => Ok(Some(p)),
		}
	}

	/// The URL of a report file on the web viewer, or `None` if there is no web viewer.
	pub fn report_url(&self, file_name: &str) -> Option<String> {
		let port = self.web_port().ok()??;
		let host = match self.public_host.trim() {
			"" => match self.bind_host.trim() {
				"" | "0.0.0.0" | "::" | "[::]" => "localhost",
				host => host,
			},
			host => host,
		};
		let host = if host.contains(':') && !host.starts_with('[') {
			format!("[{host}]")
		} else {
			host.to_string()
		};
		Some(format!("http://{host}:{port}/{file_name}"))
	}
}

/// The query server (GameSpy 4 over UDP), for server lists. It is off by default. It shows the
/// MOTD, the player count, the player names and the plugin names.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QueryConfig {
	pub enabled: bool,
	/// The UDP address and port. Vanilla uses the port of the game.
	pub bind_address: String,
}

impl Default for QueryConfig {
	fn default() -> Self {
		Self {
			enabled: false,
			bind_address: "0.0.0.0:25565".to_string(),
		}
	}
}

/// How fast the server prepares and sends chunks. The limits are for the whole server, so many
/// players that join at the same time do not make the ticks slow.
///
/// A new player gets ready spawn chunks at once. The other chunks of the view go out
/// over the next ticks, nearest first, at the speed that the client asks for.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ChunkSendConfig {
	/// The radius in chunks of the square around a joining (or respawning) player that the
	/// client gets at once if ready. With workers disabled, this area is prepared inline.
	/// 0 selects only the chunk of the player.
	pub spawn_radius: i32,
	/// The most chunk preparation steps on the game thread in each tick: a chunk that the
	/// generator makes, a chunk that is lit, or a chunk packet that is made. 0 has no limit.
	pub prepare_per_tick: usize,
	/// The most bytes of chunk packets that go to the connections in each tick, after
	/// compression. At least one chunk goes out in each tick. 0 has no limit.
	pub bytes_per_tick: usize,
	/// The most chunk loads or generations that run on worker threads at the same time. Player
	/// requests go before pre-generation. 0 runs all chunk work on the game thread.
	pub workers: usize,
	/// The most chunk packet encodes (serialize and compress) that run on worker threads at the
	/// same time. 0 encodes on the game thread.
	pub encode_workers: usize,
}

impl ChunkSendConfig {
	pub(crate) fn use_workers(&self) -> bool {
		self.workers > 0 && tokio::runtime::Handle::try_current().is_ok()
	}
}

impl Default for ChunkSendConfig {
	fn default() -> Self {
		Self {
			spawn_radius: 2,
			prepare_per_tick: 64,
			bytes_per_tick: 2 * 1024 * 1024,
			workers: 4,
			encode_workers: 2,
		}
	}
}

/// How a proxy tells this server the real address and profile of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ForwardingMode {
	/// No proxy. Players connect to this server directly.
	#[default]
	None,
	/// The BungeeCord format (also Velocity `legacy`): the data is in the server address of the
	/// handshake. It has no signature, so the server must not be reachable except through the
	/// proxy (use a firewall).
	Legacy,
	/// Velocity modern forwarding: the data comes in a login plugin message, signed with
	/// `velocity_secret`.
	Velocity,
}

/// The proxy settings. With forwarding, the proxy checks the accounts, so the server does not use
/// its authenticator (online mode).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyConfig {
	pub forwarding: ForwardingMode,
	/// The forwarding secret of Velocity (`forwarding.secret` in the Velocity folder). Only for
	/// `velocity` forwarding.
	pub velocity_secret: String,
}

/// Limits for incoming connections and packets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkLimits {
	/// The most concurrent connections from one TCP peer IP, including status and login.
	/// Players connecting through the same proxy share this limit.
	pub max_connections_per_ip: NonZeroUsize,
	/// The most packets that a client can send in one second. 0 turns the limit off.
	pub max_packets_per_second: u32,
	/// The largest packet that a client can send, in bytes, after decompression. The vanilla
	/// limit is 8388608. A frame is never larger than 2097151 bytes.
	pub max_packet_size: usize,
	/// The most packets in one second that the server cannot read or that have bad values. The
	/// server drops these packets. If a client sends more, it is kicked. The server cannot read
	/// some packets of a real client (for example, some item components), so do not use 0.
	pub max_invalid_packets_per_second: u32,
	/// The time for the handshake, the status and the login, in seconds. A client that is slower
	/// is disconnected (vanilla: 30).
	pub login_timeout_secs: u64,
}

impl Default for NetworkLimits {
	fn default() -> Self {
		Self {
			max_connections_per_ip: NonZeroUsize::new(64).unwrap(),
			max_packets_per_second: 500,
			max_packet_size: 8_388_608,
			max_invalid_packets_per_second: 10,
			login_timeout_secs: 30,
		}
	}
}

impl Default for ServerConfig {
	fn default() -> Self {
		Self {
			bind_address: "0.0.0.0:25565".to_string(),
			motd: "&aAn Scaffolding server".to_string(),
			max_players: 20,
			compression_threshold: Some(256),
			view_distance: 10,
			simulation_distance: 10,
			level_name: "world".to_string(),
			default_gamemode: GameMode::Survival,
			tps: 20,
			log_level: "info".to_string(),
			whitelist_enabled: false,
			whitelist: Vec::new(),
			banned_players: Vec::new(),
			operators: Vec::new(),
			op_permission_level: 4,
			accepts_transfers: false,
			slow_tick_warning_ms: 0,
			proxy: ProxyConfig::default(),
			limits: NetworkLimits::default(),
			network: NetworkConfig::default(),
			metrics: MetricsConfig::default(),
			chunks: ChunkSendConfig::default(),
			rcon: RconConfig::default(),
			query: QueryConfig::default(),
			timings: TimingsConfig::default(),
		}
	}
}

impl ServerConfig {
	/// Read the config file. If it does not exist, write the default config to it.
	pub fn load_or_create(path: impl AsRef<Path>) -> anyhow::Result<Self> {
		let path = path.as_ref();
		if path.exists() {
			Ok(toml::from_str(&std::fs::read_to_string(path)?)?)
		} else {
			let config = Self::default();
			std::fs::write(path, toml::to_string_pretty(&config)?)?;
			Ok(config)
		}
	}

	/// True if `entries` has the player's name (case is ignored) or UUID.
	pub fn list_contains(entries: &[String], name: &str, uuid: &uuid::Uuid) -> bool {
		entries.iter().any(|e| e.eq_ignore_ascii_case(name) || uuid::Uuid::parse_str(e).is_ok_and(|u| u == *uuid))
	}

	pub fn log_level(&self) -> LevelFilter {
		self.log_level.parse().unwrap_or(LevelFilter::Info)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn default_config_round_trips_and_old_files_get_the_new_defaults() {
		let text = toml::to_string_pretty(&ServerConfig::default()).unwrap();
		let config: ServerConfig = toml::from_str(&text).unwrap();
		assert_eq!(config.limits.max_packets_per_second, 500);
		assert_eq!(config.limits.max_connections_per_ip.get(), 64);

		let old: ServerConfig = toml::from_str(
			"motd = \"x\"
[proxy]
forwarding = \"velocity\"
velocity_secret = \"s\"
",
		)
		.unwrap();
		assert_eq!(old.proxy.forwarding, ForwardingMode::Velocity);
		assert_eq!(old.limits.login_timeout_secs, 30);
		assert_eq!(old.limits.max_connections_per_ip.get(), 64);
		assert!(!old.accepts_transfers);
		assert_eq!(old.network.compression_level, 6);
		assert!(old.network.batch_packets);
		assert!(!old.metrics.enabled);
		assert!(old.timings.enabled);
		assert_eq!(old.timings.web_port().unwrap(), None);
	}

	#[test]
	fn timings_port_and_report_url() {
		let mut t = TimingsConfig::default();
		assert_eq!(t.report_url("a.html"), None, "an empty port gives local files only");
		t.port = "8080".to_string();
		assert_eq!(t.web_port().unwrap(), Some(8080));
		assert_eq!(t.report_url("a.html").as_deref(), Some("http://localhost:8080/a.html"));
		t.public_host = "play.example.com".to_string();
		assert_eq!(t.report_url("a.html").as_deref(), Some("http://play.example.com:8080/a.html"));
		t.public_host = "::1".to_string();
		assert_eq!(t.report_url("a.html").as_deref(), Some("http://[::1]:8080/a.html"));
		for bad in ["0", "70000", "http"] {
			t.port = bad.to_string();
			assert!(t.web_port().is_err(), "{bad}");
		}
	}
}
