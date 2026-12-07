//! Operator commands for Scaffolding.
//!
//! `AdminPlugin` adds the typical operator commands, with the vanilla permission levels:
//!
//! | Command | Level | What it does |
//! |---|---|---|
//! | `/gamemode <mode> [player]` | 2 | Change the game mode. |
//! | `/tp ...` | 2 | Teleport (the vanilla forms with players and positions). |
//! | `/say <message>` | 2 | Send `[name] message` to all players. |
//! | `/broadcast <message>` | 2 | Send an announcement to all players. |
//! | `/ban <player> [reason]` | 3 | Ban a player (also a player who is not online, by name). |
//! | `/tempban <player> <duration> [reason]` | 3 | Ban for a time, for example `30m`, `12h`, `7d`, `1d12h`. |
//! | `/ban-ip <address\|player> [reason]` | 3 | Ban an address. |
//! | `/pardon <player>`, `/pardon-ip <address>` | 3 | Remove a ban. |
//! | `/banlist [players\|ips]` | 3 | Show the bans. |
//! | `/op <player>`, `/deop <player>` | 3 | Add or remove an operator. |
//! | `/whitelist on\|off\|list\|add\|remove\|reload` | 3 | The whitelist. |
//!
//! The core has `/kick`, `/list` and `/stop`.
//!
//! The lists are in the vanilla files (`ops.json`, `banned-players.json`, `banned-ips.json`,
//! `whitelist.json`) in the data folder, so the files of a vanilla server work. The whitelist
//! switch is in `admin.json`. The plugin refuses banned players with a `LoginCheck`
//! (`ctx.login`), before Login Success.
//!
//! ```ignore
//! Server::builder(config).plugin(AdminPlugin::new().data_dir("world")).build().run().await
//! ```

mod commands;
pub mod lists;

pub use commands::game_mode_command;
pub use scaffolding_vanilla::commands::teleport_command;

use lists::{Ban, Lists};
use scaffolding_core::event::PlayerPreJoin;
use scaffolding_core::network::login::GameProfile;
use scaffolding_core::{GameContext, Plugin};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// The lists, shared by the login check (on the connection tasks) and the commands.
pub(crate) type Shared = Arc<RwLock<Lists>>;

/// The lists of the admin plugin, in `ctx.resources`, so other plugins can read them (for
/// example, to show the ban reason on a web page).
#[derive(Clone)]
pub struct AdminLists(pub Arc<RwLock<Lists>>);

/// The operator commands, the bans, the operators and the whitelist. See the crate docs.
pub struct AdminPlugin {
	dir: PathBuf,
}

impl Default for AdminPlugin {
	fn default() -> Self {
		Self::new()
	}
}

impl AdminPlugin {
	/// The lists are in the working folder.
	pub fn new() -> Self {
		Self {
			dir: PathBuf::from("."),
		}
	}

	/// The folder of the list files.
	pub fn data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
		self.dir = dir.into();
		self
	}
}

/// The reason to refuse a login, or `None`.
pub(crate) fn refusal(lists: &Lists, profile: &GameProfile, address: Option<SocketAddr>) -> Option<String> {
	if let Some(ban) = lists.ban(profile) {
		return Some(ban.message());
	}
	if let Some(ban) = address.and_then(|a| lists.ip_ban(a.ip())) {
		return Some(ban.message());
	}
	if lists.settings.whitelist_enabled && !lists.is_whitelisted(profile) && lists.op(profile).is_none() {
		return Some("You are not whitelisted on this server!".to_string());
	}
	None
}

impl Plugin for AdminPlugin {
	fn name(&self) -> &str {
		"admin"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let mut lists = Lists::load(&self.dir);
		for list in lists.remove_expired() {
			lists.save(list);
		}
		let lists: Shared = Arc::new(RwLock::new(lists));

		let check = lists.clone();
		ctx.login
			.add_check(move |profile: &GameProfile, address: SocketAddr| match refusal(&check.read().unwrap(), profile, Some(address)) {
				Some(reason) => Err(reason),
				None => Ok(()),
			});

		// Operators get their level, and the entries that have only a name get the UUID.
		let join = lists.clone();
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			let mut lists = join.write().unwrap();
			for list in lists.learn_profile(&e.profile) {
				lists.save(list);
			}
			if let Some(op) = lists.op(&e.profile) {
				e.permission_level = e.permission_level.max(op.level.min(4));
			}
		});

		commands::register(ctx, &lists);
		ctx.resources.insert(AdminLists(lists));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use lists::{BanEntry, FOREVER, OpEntry, WhitelistEntry, format_date, now};
	use uuid::Uuid;

	fn profile(name: &str) -> GameProfile {
		GameProfile::offline(name)
	}

	#[test]
	fn banned_players_and_addresses_are_refused() {
		let mut lists = Lists::default();
		lists.bans.push(BanEntry {
			uuid: None,
			name: "Griefer".into(),
			created: format_date(now()),
			source: "Server".into(),
			expires: FOREVER.into(),
			reason: "Griefing".into(),
		});
		let refused = refusal(&lists, &profile("griefer"), None).unwrap();
		assert!(refused.contains("banned") && refused.contains("Griefing"));
		assert!(refusal(&lists, &profile("Builder"), None).is_none());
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
		assert!(refusal(&lists, &profile("Friend"), None).is_none());
		assert!(refusal(&lists, &profile("Stranger"), None).is_some());
		let admin = GameProfile {
			uuid: Uuid::from_u128(1),
			..profile("Admin")
		};
		assert!(refusal(&lists, &admin, None).is_none());
	}
}
