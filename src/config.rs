//! Server configuration, read from a TOML file.

use log::LevelFilter;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
	/// The address and port to listen on.
	pub bind_address: String,
	/// The text in the server list.
	pub motd: String,
	pub max_players: i32,
	/// If true, players must have a Mojang account (online mode).
	pub online_mode: bool,
	/// Packets larger than this many bytes are compressed. `None` turns compression off.
	pub compression_threshold: Option<i32>,
	pub view_distance: i32,
	pub simulation_distance: i32,
	/// Server ticks per second. Vanilla uses 20.
	pub tps: u32,
	/// One of: error, warn, info, debug, trace.
	pub log_level: String,
}

impl Default for ServerConfig {
	fn default() -> Self {
		Self {
			bind_address: "0.0.0.0:25565".to_string(),
			motd: "&aAn Endstone server".to_string(),
			max_players: 20,
			online_mode: true,
			compression_threshold: Some(256),
			view_distance: 10,
			simulation_distance: 10,
			tps: 20,
			log_level: "info".to_string(),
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

	pub fn log_level(&self) -> LevelFilter {
		self.log_level.parse().unwrap_or(LevelFilter::Info)
	}
}
