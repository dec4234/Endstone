//! Vanilla commands. Enable `VanillaCommandsPlugin` to add all of them, with the vanilla
//! permission levels:
//!
//! | Command | Level | What it does |
//! |---|---|---|
//! | `/gamemode <gamemode> [<target>]` | 2 | Change the game mode. |
//! | `/tp`, `/teleport` | 2 | Teleport (the vanilla forms with entities, positions and facing). |
//! | `/give <targets> <item> [<count>]` | 2 | Give items. |
//! | `/clear [<targets>] [<item>] [<maxCount>]` | 2 | Remove items. |
//! | `/locate` | 2 | Find a structure or a biome (the `world-generation` feature). |
//! | `/say <message>` | 2 | Send `[name] message` to all players. |
//! | `/time set\|add\|query` | 2 | Set, add to or show the clock of the sky (see `time`). |
//! | `/ban <targets> [<reason>]` | 3 | Ban players (also a player who is not online, by name). |
//! | `/ban-ip <target> [<reason>]` | 3 | Ban an address, or the address of an online player. |
//! | `/pardon <targets>`, `/pardon-ip <target>` | 3 | Remove a ban. |
//! | `/banlist [ips\|players]` | 3 | Show the bans. |
//! | `/op <targets>`, `/deop <targets>` | 3 | Add or remove operators. |
//! | `/whitelist on\|off\|list\|add\|remove\|reload` | 3 | The whitelist. |
//!
//! The core has `/kick`, `/list` and `/stop`.
//!
//! The lists are in the vanilla files (`ops.json`, `banned-players.json`, `banned-ips.json`,
//! `whitelist.json`) in the data folder, so the files of a vanilla server work (see `lists`). The
//! whitelist switch (`whitelist_enabled`) and the vanilla `enforce-whitelist` (`enforce_whitelist`)
//! are in `admin.json`. The plugin refuses banned players with a `LoginCheck`
//! (`ctx.login`), before Login Success.
//!
//! Call `register` to add only the commands that need no lists.

mod clear;
mod gamemode;
mod give;
#[cfg(feature = "world-generation")]
mod locate;
mod moderation;
mod say;
mod target;
mod teleport;
pub mod time;

pub use clear::clear_items;
pub use gamemode::game_mode_command;
pub use give::give_to;
pub use moderation::{DEFAULT_BAN_REASON, Profile, add_ban, game_profiles, kick_unlisted_players};

#[cfg(feature = "world-generation")]
pub use locate::locate_command;
pub use teleport::teleport_command;

use crate::lists::{Lists, ServerLists, refusal};
use log::info;
use scaffolding_core::command::{CommandContext, Commands};
use scaffolding_core::event::PlayerPreJoin;
use scaffolding_core::network::login::GameProfile;
use scaffolding_core::{CommandSender, GameContext, Plugin};
use std::net::SocketAddr;
use std::path::PathBuf;

/// Register the commands that need no lists: `/tp`, `/teleport`, `/gamemode`, `/give`, `/clear`,
/// `/say`, `/time` and `/locate`, with permission level 2. `/locate` needs the
/// `world-generation` feature.
pub fn register(commands: &mut Commands) {
	teleport::register(commands);
	gamemode::register(commands);
	give::register(commands);
	clear::register(commands);
	say::register(commands);
	time::register(commands);
	#[cfg(feature = "world-generation")]
	commands.register(locate_command().permission(2));
}

/// Tell the sender, and write it in the log if a player sent it (the console sees its reply).
pub(crate) fn tell(ctx: &GameContext, cmd: &CommandContext, text: String) {
	if cmd.sender != CommandSender::Console {
		info!("[{}: {text}]", cmd.sender.name(ctx));
	}
	cmd.reply(ctx, text);
}

/// Adds all vanilla commands (see the module docs), the bans, the operators and the whitelist. It
/// does not need `LevelPlugin`. Without `LevelPlugin`, `/locate` from the console searches the
/// first instance.
///
/// When it is enabled, the plugin puts the lists in `ctx.resources` as `ServerLists`.
///
/// ```ignore
/// Server::builder(config).plugin(VanillaCommandsPlugin::new().data_dir("server")).build().run().await
/// ```
pub struct VanillaCommandsPlugin {
	dir: PathBuf,
}

impl Default for VanillaCommandsPlugin {
	fn default() -> Self {
		Self::new()
	}
}

impl VanillaCommandsPlugin {
	/// The list files are in the working folder, as in vanilla.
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

impl Plugin for VanillaCommandsPlugin {
	fn name(&self) -> &str {
		"vanilla-commands"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let mut lists = Lists::load(&self.dir);
		for list in lists.remove_expired() {
			lists.save(list);
		}
		let lists = ServerLists::new(lists);

		let check = lists.clone();
		ctx.login
			.add_check(move |profile: &GameProfile, address: SocketAddr| match refusal(&check.read(), profile, Some(address)) {
				Some(reason) => Err(reason),
				None => Ok(()),
			});

		// Operators get their level, and the entries that have only a name get the UUID.
		let join = lists.clone();
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			let mut lists = join.write();
			for list in lists.learn_profile(&e.profile) {
				lists.save(list);
			}
			if let Some(op) = lists.op(&e.profile) {
				e.permission_level = e.permission_level.max(op.level.min(4));
			}
		});

		register(&mut ctx.commands);
		moderation::register(ctx, &lists);
		ctx.resources.insert(lists);
	}
}

#[cfg(test)]
mod tests;
