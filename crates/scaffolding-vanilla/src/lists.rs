//! The operator, ban, IP ban and whitelist lists. The files have the vanilla names and the
//! vanilla JSON format (`ops.json`, `banned-players.json`, `banned-ips.json`, `whitelist.json`),
//! so the files of a vanilla server work.
//!
//! In vanilla, each entry has a UUID. Here the UUID is optional: an entry for a player who was
//! never online has only the name. The name is compared with no case. `VanillaCommandsPlugin`
//! adds the UUID when the player joins, and puts the lists in `ctx.resources` as `ServerLists`.

use chrono::{DateTime, FixedOffset, Local};
use log::warn;
use scaffolding_core::GameContext;
use scaffolding_core::network::login::GameProfile;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use uuid::Uuid;

/// The lists of the server, in `ctx.resources` while `VanillaCommandsPlugin` is enabled. The login
/// check (on the connection tasks) and the commands share them, so other plugins can read them
/// (for example, to show the ban reason on a web page).
#[derive(Clone, Debug, Default)]
pub struct ServerLists(pub Arc<RwLock<Lists>>);

impl ServerLists {
	pub fn new(lists: Lists) -> Self {
		Self(Arc::new(RwLock::new(lists)))
	}

	/// The lists of the server, if `VanillaCommandsPlugin` is enabled.
	pub fn get(ctx: &GameContext) -> Option<&ServerLists> {
		ctx.resources.get()
	}

	/// Read the lists. A panic of another thread with the lock does not stop the lists.
	pub fn read(&self) -> RwLockReadGuard<'_, Lists> {
		self.0.read().unwrap_or_else(PoisonError::into_inner)
	}

	/// Change the lists. Call `Lists::save` for each list that changed.
	pub fn write(&self) -> RwLockWriteGuard<'_, Lists> {
		self.0.write().unwrap_or_else(PoisonError::into_inner)
	}
}

/// The vanilla text of the disconnect screen for a player who is not on the whitelist.
pub const NOT_WHITELISTED: &str = "You are not white-listed on this server!";

/// The reason to refuse a login, or `None`: a ban of the player or of the address, or the
/// whitelist (an operator can always join).
pub fn refusal(lists: &Lists, profile: &GameProfile, address: Option<SocketAddr>) -> Option<String> {
	if let Some(ban) = lists.ban(profile) {
		return Some(ban.message());
	}
	if let Some(ban) = address.and_then(|a| lists.ip_ban(a.ip())) {
		return Some(ban.message());
	}
	if !lists.whitelist_allows(profile.uuid, &profile.name) {
		return Some(NOT_WHITELISTED.to_string());
	}
	None
}

/// The vanilla date format of the lists: `2026-11-27 13:45:00 +0000`.
const DATE_FORMAT: &str = "%Y-%m-%d %H:%M:%S %z";
/// The `expires` value of a ban with no end.
pub const FOREVER: &str = "forever";

pub fn now() -> DateTime<FixedOffset> {
	Local::now().fixed_offset()
}

pub fn format_date(date: DateTime<FixedOffset>) -> String {
	date.format(DATE_FORMAT).to_string()
}

fn parse_date(text: &str) -> Option<DateTime<FixedOffset>> {
	DateTime::parse_from_str(text, DATE_FORMAT).ok()
}

fn matches(uuid: Option<Uuid>, name: &str, profile: &GameProfile) -> bool {
	matches_player(uuid, name, profile.uuid, &profile.name)
}

/// True if the entry with `uuid` and `name` is for the player with `player_uuid` and `player_name`.
fn matches_player(uuid: Option<Uuid>, name: &str, player_uuid: Uuid, player_name: &str) -> bool {
	match uuid {
		Some(uuid) => uuid == player_uuid,
		None => name.eq_ignore_ascii_case(player_name),
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpEntry {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub uuid: Option<Uuid>,
	pub name: String,
	pub level: u8,
	#[serde(rename = "bypassesPlayerLimit", default)]
	pub bypasses_player_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanEntry {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub uuid: Option<Uuid>,
	pub name: String,
	pub created: String,
	pub source: String,
	pub expires: String,
	pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpBanEntry {
	pub ip: String,
	pub created: String,
	pub source: String,
	pub expires: String,
	pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhitelistEntry {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub uuid: Option<Uuid>,
	pub name: String,
}

/// The settings that are not a vanilla list (vanilla has them in `server.properties`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
	pub whitelist_enabled: bool,
	/// The vanilla `enforce-whitelist`. If true, the server kicks the online players who are not on
	/// the whitelist (and are not operators) when `/whitelist on`, `/whitelist remove` or
	/// `/whitelist reload` changes the whitelist.
	pub enforce_whitelist: bool,
}

/// A ban of a player or an address.
pub trait Ban {
	fn expires(&self) -> &str;
	fn reason(&self) -> &str;

	/// True if the ban has an end that is in the past.
	fn is_expired(&self, now: DateTime<FixedOffset>) -> bool {
		self.expires() != FOREVER && parse_date(self.expires()).is_some_and(|end| end <= now)
	}

	/// The first line of the disconnect screen.
	fn header(&self) -> &'static str;

	/// The vanilla text of the disconnect screen.
	fn message(&self) -> String {
		let mut text = format!("{}\nReason: {}", self.header(), self.reason());
		if self.expires() != FOREVER {
			text.push_str(&format!("\nYour ban will be removed on {}", self.expires()));
		}
		text
	}
}

impl Ban for BanEntry {
	fn header(&self) -> &'static str {
		"You are banned from this server."
	}

	fn expires(&self) -> &str {
		&self.expires
	}

	fn reason(&self) -> &str {
		&self.reason
	}
}

impl Ban for IpBanEntry {
	fn header(&self) -> &'static str {
		"Your IP address is banned from this server."
	}

	fn expires(&self) -> &str {
		&self.expires
	}

	fn reason(&self) -> &str {
		&self.reason
	}
}

/// All lists, and the folder of their files.
#[derive(Debug, Default)]
pub struct Lists {
	dir: PathBuf,
	pub ops: Vec<OpEntry>,
	pub bans: Vec<BanEntry>,
	pub ip_bans: Vec<IpBanEntry>,
	pub whitelist: Vec<WhitelistEntry>,
	pub settings: Settings,
}

const OPS: &str = "ops.json";
const BANS: &str = "banned-players.json";
const IP_BANS: &str = "banned-ips.json";
const WHITELIST: &str = "whitelist.json";
const SETTINGS: &str = "admin.json";

fn read<T: DeserializeOwned + Default>(dir: &Path, file: &str) -> T {
	let path = dir.join(file);
	match std::fs::read_to_string(&path) {
		Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
			warn!("Cannot read {}: {e}. It is used as empty, and the next change writes over it.", path.display());
			T::default()
		}),
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => T::default(),
		Err(e) => {
			warn!("Cannot read {}: {e}", path.display());
			T::default()
		}
	}
}

fn write<T: Serialize>(dir: &Path, file: &str, value: &T) {
	let path = dir.join(file);
	let result = serde_json::to_string_pretty(value).map_err(anyhow::Error::from).and_then(|text| {
		std::fs::create_dir_all(dir)?;
		// Write a new file, then rename it, so a crash cannot leave half a file.
		let tmp = path.with_extension("json.tmp");
		std::fs::write(&tmp, text)?;
		std::fs::rename(&tmp, &path)?;
		Ok(())
	});
	if let Err(e) = result {
		warn!("Cannot write {}: {e}", path.display());
	}
}

/// Which file to write after a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
	Ops,
	Bans,
	IpBans,
	Whitelist,
	Settings,
}

impl Lists {
	/// Read the files in `dir`. A file that is not there is an empty list.
	pub fn load(dir: impl Into<PathBuf>) -> Self {
		let dir = dir.into();
		Self {
			ops: read(&dir, OPS),
			bans: read(&dir, BANS),
			ip_bans: read(&dir, IP_BANS),
			whitelist: read(&dir, WHITELIST),
			settings: read(&dir, SETTINGS),
			dir,
		}
	}

	/// The folder of the files.
	pub fn dir(&self) -> &Path {
		&self.dir
	}

	/// Write one list to its file.
	pub fn save(&self, list: List) {
		match list {
			List::Ops => write(&self.dir, OPS, &self.ops),
			List::Bans => write(&self.dir, BANS, &self.bans),
			List::IpBans => write(&self.dir, IP_BANS, &self.ip_bans),
			List::Whitelist => write(&self.dir, WHITELIST, &self.whitelist),
			List::Settings => write(&self.dir, SETTINGS, &self.settings),
		}
	}

	pub fn op(&self, profile: &GameProfile) -> Option<&OpEntry> {
		self.ops.iter().find(|o| matches(o.uuid, &o.name, profile))
	}

	/// The ban of the player that is not expired.
	pub fn ban(&self, profile: &GameProfile) -> Option<&BanEntry> {
		let now = now();
		self.bans.iter().find(|b| matches(b.uuid, &b.name, profile) && !b.is_expired(now))
	}

	/// The ban of the address that is not expired.
	pub fn ip_ban(&self, ip: IpAddr) -> Option<&IpBanEntry> {
		let now = now();
		self.ip_bans.iter().find(|b| b.ip.parse::<IpAddr>().is_ok_and(|i| i == ip) && !b.is_expired(now))
	}

	pub fn is_whitelisted(&self, profile: &GameProfile) -> bool {
		self.whitelist.iter().any(|w| matches(w.uuid, &w.name, profile))
	}

	/// True if the whitelist lets the player join: the whitelist is off, the player is on it, or
	/// the player is an operator.
	pub fn whitelist_allows(&self, uuid: Uuid, name: &str) -> bool {
		!self.settings.whitelist_enabled
			|| self.whitelist.iter().any(|w| matches_player(w.uuid, &w.name, uuid, name))
			|| self.ops.iter().any(|o| matches_player(o.uuid, &o.name, uuid, name))
	}

	/// Remove the expired bans. Returns the lists that changed.
	pub fn remove_expired(&mut self) -> Vec<List> {
		let now = now();
		let mut changed = Vec::new();
		let before = self.bans.len();
		self.bans.retain(|b| !b.is_expired(now));
		if self.bans.len() != before {
			changed.push(List::Bans);
		}
		let before = self.ip_bans.len();
		self.ip_bans.retain(|b| !b.is_expired(now));
		if self.ip_bans.len() != before {
			changed.push(List::IpBans);
		}
		changed
	}

	/// Add the UUID and the current name to the entries of a player that joined. Returns the
	/// lists that changed.
	pub fn learn_profile(&mut self, profile: &GameProfile) -> Vec<List> {
		let mut changed = Vec::new();
		for op in self.ops.iter_mut().filter(|o| matches(o.uuid, &o.name, profile)) {
			if op.uuid != Some(profile.uuid) || op.name != profile.name {
				op.uuid = Some(profile.uuid);
				op.name = profile.name.clone();
				changed.push(List::Ops);
			}
		}
		for entry in self.whitelist.iter_mut().filter(|w| matches(w.uuid, &w.name, profile)) {
			if entry.uuid != Some(profile.uuid) || entry.name != profile.name {
				entry.uuid = Some(profile.uuid);
				entry.name = profile.name.clone();
				changed.push(List::Whitelist);
			}
		}
		changed.dedup();
		changed
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn profile(name: &str, uuid: u128) -> GameProfile {
		GameProfile {
			name: name.into(),
			uuid: Uuid::from_u128(uuid),
			properties: Vec::new(),
		}
	}

	fn ban(name: &str, uuid: Option<Uuid>, expires: &str) -> BanEntry {
		BanEntry {
			uuid,
			name: name.into(),
			created: format_date(now()),
			source: "Server".into(),
			expires: expires.into(),
			reason: "Test".into(),
		}
	}

	#[test]
	fn ban_by_uuid_or_by_name() {
		let mut lists = Lists::default();
		lists.bans.push(ban("alice", None, FOREVER));
		lists.bans.push(ban("OldName", Some(Uuid::from_u128(2)), FOREVER));
		assert!(lists.ban(&profile("Alice", 1)).is_some(), "a name entry ignores case");
		assert!(lists.ban(&profile("NewName", 2)).is_some(), "a UUID entry ignores the name");
		assert!(lists.ban(&profile("Carol", 3)).is_none());
	}

	#[test]
	fn expired_bans_do_not_count() {
		let mut lists = Lists::default();
		let past = format_date(now() - chrono::Duration::hours(1));
		let future = format_date(now() + chrono::Duration::hours(1));
		lists.bans.push(ban("Old", None, &past));
		lists.bans.push(ban("New", None, &future));
		assert!(lists.ban(&profile("Old", 1)).is_none());
		assert!(lists.ban(&profile("New", 2)).is_some());
		assert_eq!(lists.remove_expired(), vec![List::Bans]);
		assert_eq!(lists.bans.len(), 1);
	}

	#[test]
	fn ip_bans() {
		let mut lists = Lists::default();
		lists.ip_bans.push(IpBanEntry {
			ip: "10.0.0.1".into(),
			created: format_date(now()),
			source: "Server".into(),
			expires: FOREVER.into(),
			reason: "Test".into(),
		});
		assert!(lists.ip_ban("10.0.0.1".parse().unwrap()).is_some());
		assert!(lists.ip_ban("10.0.0.2".parse().unwrap()).is_none());
	}

	#[test]
	fn learn_profile_adds_the_uuid() {
		let mut lists = Lists::default();
		lists.ops.push(OpEntry {
			uuid: None,
			name: "alice".into(),
			level: 4,
			bypasses_player_limit: false,
		});
		assert_eq!(lists.learn_profile(&profile("Alice", 1)), vec![List::Ops]);
		assert_eq!(lists.ops[0].uuid, Some(Uuid::from_u128(1)));
		assert_eq!(lists.ops[0].name, "Alice");
		assert!(lists.learn_profile(&profile("Alice", 1)).is_empty());
	}

	#[test]
	fn vanilla_files_parse() {
		let ops: Vec<OpEntry> = serde_json::from_str(r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","level":4,"bypassesPlayerLimit":false}]"#).unwrap();
		assert_eq!(ops[0].level, 4);
		let bans: Vec<BanEntry> = serde_json::from_str(
			r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","created":"2026-01-01 10:00:00 +0000","source":"Server","expires":"forever","reason":"Banned by an operator."}]"#,
		)
		.unwrap();
		assert!(!bans[0].is_expired(now()));
	}

	#[test]
	fn save_and_load() {
		let dir = std::env::temp_dir().join(format!("scaffolding-lists-test-{}", std::process::id()));
		let mut lists = Lists::load(&dir);
		lists.whitelist.push(WhitelistEntry {
			uuid: None,
			name: "Bob".into(),
		});
		lists.settings.whitelist_enabled = true;
		lists.save(List::Whitelist);
		lists.save(List::Settings);
		let loaded = Lists::load(&dir);
		assert_eq!(loaded.whitelist, lists.whitelist);
		assert!(loaded.settings.whitelist_enabled);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn banned_players_and_addresses_are_refused() {
		let mut lists = Lists::default();
		lists.bans.push(ban("Griefer", None, FOREVER));
		let refused = refusal(&lists, &profile("griefer", 1), None).unwrap();
		assert!(refused.contains("banned") && refused.contains("Test"));
		assert!(refusal(&lists, &profile("Builder", 2), None).is_none());
	}

	#[test]
	fn whitelist_lets_operators_in() {
		let mut lists = Lists::default();
		lists.settings.whitelist_enabled = true;
		lists.whitelist.push(WhitelistEntry {
			uuid: None,
			name: "Friend".into(),
		});
		lists.ops.push(OpEntry {
			uuid: Some(Uuid::from_u128(1)),
			name: "Admin".into(),
			level: 4,
			bypasses_player_limit: false,
		});
		assert!(refusal(&lists, &profile("Friend", 2), None).is_none());
		assert!(refusal(&lists, &profile("Stranger", 3), None).is_some());
		assert!(refusal(&lists, &profile("Admin", 1), None).is_none());
	}

	#[test]
	fn settings_without_enforce_whitelist_parse() {
		let settings: Settings = serde_json::from_str(r#"{"whitelist_enabled":true}"#).unwrap();
		assert!(settings.whitelist_enabled);
		assert!(!settings.enforce_whitelist);
	}
}
