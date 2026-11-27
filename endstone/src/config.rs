//! Server configuration, read from a TOML file.

use crate::player::gamemode::GameMode;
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
	/// The save folder (vanilla: `level-name`). Only `endstone-vanilla` uses it.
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
	/// TODO(plan milestone 8): move bans and the whitelist to data files that commands can change.
	pub banned_players: Vec<String>,
	/// Player names or UUIDs that get `op_permission_level` when they join.
	pub operators: Vec<String>,
	/// The permission level of operators (1 to 4). The console has level 4.
	pub op_permission_level: u8,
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
			level_name: "world".to_string(),
			default_gamemode: GameMode::Survival,
			tps: 20,
			log_level: "info".to_string(),
			whitelist_enabled: false,
			whitelist: Vec::new(),
			banned_players: Vec::new(),
			operators: Vec::new(),
			op_permission_level: 4,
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
