//! The vanilla commands of the server lists: `/ban`, `/ban-ip`, `/pardon`, `/pardon-ip`,
//! `/banlist`, `/op`, `/deop` and `/whitelist`.

use super::target::select;
use super::tell;
use crate::lists::{Ban, BanEntry, FOREVER, IpBanEntry, List, Lists, NOT_WHITELISTED, OpEntry, ServerLists, WhitelistEntry, format_date, now};
use scaffolding_core::command::{ArgumentType, CommandContext, CommandError, CommandNode, CommandResult, argument, literal};
use scaffolding_core::sandstone::game::command::EntitySelector;
use scaffolding_core::{EntityRef, GameContext, TextColor, TextComponent};
use std::net::IpAddr;
use uuid::Uuid;

/// The reason of a ban with no reason, as in vanilla.
pub const DEFAULT_BAN_REASON: &str = "Banned by an operator.";

/// One player of a `GameProfile` argument: the UUID (if the player is online) and the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
	pub uuid: Option<Uuid>,
	pub name: String,
}

impl Profile {
	/// True if a list entry with this UUID or name is for the player.
	pub fn matches(&self, uuid: Option<Uuid>, name: &str) -> bool {
		(self.uuid.is_some() && uuid == self.uuid) || name.eq_ignore_ascii_case(&self.name)
	}
}

/// The players of the `ArgumentType::GameProfile` argument `name`. A name of a player who is not
/// online gives a profile with no UUID. A selector matches online players only.
pub fn game_profiles(ctx: &GameContext, cmd: &CommandContext, name: &str) -> Result<Vec<Profile>, CommandError> {
	let selector = cmd.args.entity(name).ok_or("Specify a player")?;
	if let EntitySelector::Name(name) = selector {
		return Ok(vec![match ctx.players.by_name(name) {
			Some(p) => Profile {
				uuid: Some(p.uuid),
				name: p.name.clone(),
			},
			None => Profile {
				uuid: None,
				name: name.clone(),
			},
		}]);
	}
	let profiles: Vec<Profile> = select(ctx, cmd.sender, selector)?
		.into_iter()
		.filter_map(|target| match target {
			EntityRef::Player(id) => ctx.players.get(id).map(|p| Profile {
				uuid: Some(p.uuid),
				name: p.name.clone(),
			}),
			EntityRef::Entity(_) => None,
		})
		.collect();
	if profiles.is_empty() {
		return Err("No player was found".into());
	}
	Ok(profiles)
}

/// Add a ban of a player, and kick the player if it is online. A new ban replaces an old ban of
/// the same player, so it can change the reason or the end of a ban.
pub fn add_ban(ctx: &GameContext, lists: &ServerLists, entry: BanEntry) {
	let profile = Profile {
		uuid: entry.uuid,
		name: entry.name.clone(),
	};
	let message = entry.message();
	{
		let mut lists = lists.write();
		lists.bans.retain(|b| !profile.matches(b.uuid, &b.name));
		lists.bans.push(entry);
		lists.save(List::Bans);
	}
	for player in ctx.players.values().filter(|p| profile.matches(Some(p.uuid), &p.name)) {
		player.kick(message.clone());
	}
}

/// Kick the online players that the whitelist does not let join, if the whitelist is on and
/// `enforce_whitelist` is true (the vanilla `kickUnlistedPlayers`).
pub fn kick_unlisted_players(ctx: &GameContext, lists: &ServerLists) {
	let lists = lists.read();
	if !lists.settings.whitelist_enabled || !lists.settings.enforce_whitelist {
		return;
	}
	for player in ctx.players.values().filter(|p| !lists.whitelist_allows(p.uuid, &p.name)) {
		player.kick(NOT_WHITELISTED);
	}
}

/// An argument for the players of a list command, with suggestions from `names`.
fn profile_argument(names: impl Fn(&Lists) -> Vec<String> + Send + Sync + 'static, lists: &ServerLists) -> CommandNode {
	let lists = lists.clone();
	argument("targets", ArgumentType::GameProfile).suggests(move |_, _, _| names(&lists.read()))
}

/// An argument for online players.
fn online_argument() -> CommandNode {
	argument("targets", ArgumentType::GameProfile).suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
}

pub(super) fn register(ctx: &mut GameContext, lists: &ServerLists) {
	register_bans(ctx, lists);
	register_ops(ctx, lists);
	register_whitelist(ctx, lists);
}

fn ban(ctx: &mut GameContext, cmd: &CommandContext, lists: &ServerLists) -> CommandResult {
	let reason = cmd.args.string("reason").unwrap_or(DEFAULT_BAN_REASON).to_string();
	let mut banned = 0;
	for profile in game_profiles(ctx, cmd, "targets")? {
		if lists.read().bans.iter().any(|b| profile.matches(b.uuid, &b.name)) {
			continue;
		}
		let entry = BanEntry {
			uuid: profile.uuid,
			name: profile.name.clone(),
			created: format_date(now()),
			source: cmd.sender.name(ctx),
			expires: FOREVER.to_string(),
			reason: reason.clone(),
		};
		add_ban(ctx, lists, entry);
		banned += 1;
		tell(ctx, cmd, format!("Banned {}: {reason}", profile.name));
	}
	if banned == 0 {
		return Err("Nothing changed. The player is already banned".into());
	}
	Ok(())
}

fn ban_ip(ctx: &mut GameContext, cmd: &CommandContext, lists: &ServerLists) -> CommandResult {
	let target = cmd.args.string("target").ok_or("Specify an IP address or a player")?;
	let ip: IpAddr = match target.parse() {
		Ok(ip) => ip,
		Err(_) => ctx.players.by_name(target).and_then(|p| p.address()).map(|a| a.ip()).ok_or("Invalid IP address or unknown player")?,
	};
	let reason = cmd.args.string("reason").unwrap_or(DEFAULT_BAN_REASON).to_string();
	let entry = IpBanEntry {
		ip: ip.to_string(),
		created: format_date(now()),
		source: cmd.sender.name(ctx),
		expires: FOREVER.to_string(),
		reason: reason.clone(),
	};
	let message = entry.message();
	{
		let mut lists = lists.write();
		if lists.ip_ban(ip).is_some() {
			return Err("Nothing changed. That IP is already banned".into());
		}
		lists.ip_bans.push(entry);
		lists.save(List::IpBans);
	}
	let mut kicked = Vec::new();
	for p in ctx.players.values().filter(|p| p.address().is_some_and(|a| a.ip() == ip)) {
		p.kick(message.clone());
		kicked.push(p.name.clone());
	}
	tell(ctx, cmd, format!("Banned IP {ip}: {reason}"));
	if !kicked.is_empty() {
		tell(ctx, cmd, format!("This ban affects {} player(s): {}", kicked.len(), kicked.join(", ")));
	}
	Ok(())
}

fn register_bans(ctx: &mut GameContext, lists: &ServerLists) {
	let l = lists.clone();
	let ban = move |ctx: &mut GameContext, cmd: &CommandContext| ban(ctx, cmd, &l);
	ctx.commands.register(
		literal("ban")
			.permission(3)
			.then(online_argument().executes(ban.clone()).then(argument("reason", ArgumentType::Greedy).executes(ban))),
	);

	let l = lists.clone();
	let ban_ip = move |ctx: &mut GameContext, cmd: &CommandContext| ban_ip(ctx, cmd, &l);
	ctx.commands.register(
		literal("ban-ip").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
				.executes(ban_ip.clone())
				.then(argument("reason", ArgumentType::Greedy).executes(ban_ip)),
		),
	);

	let l = lists.clone();
	ctx.commands.register(
		literal("pardon")
			.permission(3)
			.then(profile_argument(|lists| lists.bans.iter().map(|b| b.name.clone()).collect(), lists).executes(move |ctx, cmd| {
				let mut pardoned = 0;
				for profile in game_profiles(ctx, cmd, "targets")? {
					{
						let mut lists = l.write();
						let before = lists.bans.len();
						lists.bans.retain(|b| !profile.matches(b.uuid, &b.name));
						if lists.bans.len() == before {
							continue;
						}
						lists.save(List::Bans);
					}
					pardoned += 1;
					tell(ctx, cmd, format!("Unbanned {}", profile.name));
				}
				if pardoned == 0 {
					return Err("Nothing changed. The player isn't banned".into());
				}
				Ok(())
			})),
	);

	let l = lists.clone();
	let suggest = lists.clone();
	ctx.commands.register(
		literal("pardon-ip").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(move |_, _, _| suggest.read().ip_bans.iter().map(|b| b.ip.clone()).collect())
				.executes(move |ctx, cmd| {
					let target = cmd.args.string("target").ok_or("Specify an IP address")?;
					let ip: IpAddr = target.parse().map_err(|_| "Invalid IP address")?;
					{
						let mut lists = l.write();
						let before = lists.ip_bans.len();
						lists.ip_bans.retain(|b| b.ip.parse::<IpAddr>().ok() != Some(ip));
						if lists.ip_bans.len() == before {
							return Err("Nothing changed. That IP isn't banned".into());
						}
						lists.save(List::IpBans);
					}
					tell(ctx, cmd, format!("Unbanned IP {ip}"));
					Ok(())
				}),
		),
	);

	let show = |ctx: &GameContext, cmd: &CommandContext, lists: &ServerLists, players: bool, ips: bool| {
		let mut lists = lists.write();
		for list in lists.remove_expired() {
			lists.save(list);
		}
		// Vanilla bans have no end. A ban with an end (from another plugin) shows the end.
		let line = |target: &str, source: &str, reason: &str, expires: &str| {
			let mut line = format!("{target} was banned by {source}: {reason}");
			if expires != FOREVER {
				line.push_str(&format!(" (until {expires})"));
			}
			line
		};
		let mut lines = Vec::new();
		if players {
			lines.extend(lists.bans.iter().map(|b| line(&b.name, &b.source, &b.reason, &b.expires)));
		}
		if ips {
			lines.extend(lists.ip_bans.iter().map(|b| line(&b.ip, &b.source, &b.reason, &b.expires)));
		}
		drop(lists);
		if lines.is_empty() {
			cmd.reply(ctx, "There are no bans");
		} else {
			cmd.reply(ctx, format!("There are {} ban(s):", lines.len()));
			for line in lines {
				cmd.reply(ctx, line);
			}
		}
	};
	let (all, players, ips) = (lists.clone(), lists.clone(), lists.clone());
	ctx.commands.register(
		literal("banlist")
			.permission(3)
			.executes(move |ctx, cmd| {
				show(ctx, cmd, &all, true, true);
				Ok(())
			})
			.then(literal("players").executes(move |ctx, cmd| {
				show(ctx, cmd, &players, true, false);
				Ok(())
			}))
			.then(literal("ips").executes(move |ctx, cmd| {
				show(ctx, cmd, &ips, false, true);
				Ok(())
			})),
	);
}

fn register_ops(ctx: &mut GameContext, lists: &ServerLists) {
	let l = lists.clone();
	ctx.commands.register(literal("op").permission(3).then(online_argument().executes(move |ctx, cmd| {
		let level = ctx.config.op_permission_level.clamp(1, 4);
		let mut added = 0;
		for profile in game_profiles(ctx, cmd, "targets")? {
			{
				let mut lists = l.write();
				if lists.ops.iter().any(|o| profile.matches(o.uuid, &o.name)) {
					continue;
				}
				lists.ops.push(OpEntry {
					uuid: profile.uuid,
					name: profile.name.clone(),
					level,
					bypasses_player_limit: false,
				});
				lists.save(List::Ops);
			}
			if let Some(id) = ctx.players.by_name(&profile.name).map(|p| p.id) {
				ctx.set_permission_level(id, level);
				if let Some(p) = ctx.players.get(id) {
					p.send_message(TextComponent::new("You are now an operator").color(TextColor::Gray));
				}
			}
			added += 1;
			tell(ctx, cmd, format!("Made {} a server operator", profile.name));
		}
		if added == 0 {
			return Err("Nothing changed. The player already is an operator".into());
		}
		Ok(())
	})));

	let l = lists.clone();
	ctx.commands.register(
		literal("deop")
			.permission(3)
			.then(profile_argument(|lists| lists.ops.iter().map(|o| o.name.clone()).collect(), lists).executes(move |ctx, cmd| {
				let mut removed = 0;
				for profile in game_profiles(ctx, cmd, "targets")? {
					{
						let mut lists = l.write();
						let before = lists.ops.len();
						lists.ops.retain(|o| !profile.matches(o.uuid, &o.name));
						if lists.ops.len() == before {
							continue;
						}
						lists.save(List::Ops);
					}
					if let Some(id) = ctx.players.by_name(&profile.name).map(|p| p.id) {
						ctx.set_permission_level(id, 0);
						if let Some(p) = ctx.players.get(id) {
							p.send_message(TextComponent::new("You are no longer an operator").color(TextColor::Gray));
						}
					}
					removed += 1;
					tell(ctx, cmd, format!("Made {} no longer a server operator", profile.name));
				}
				if removed == 0 {
					return Err("Nothing changed. The player is not an operator".into());
				}
				Ok(())
			})),
	);
}

fn register_whitelist(ctx: &mut GameContext, lists: &ServerLists) {
	fn switch(ctx: &mut GameContext, cmd: &CommandContext, lists: &ServerLists, on: bool) -> CommandResult {
		let state = if on {
			"on"
		} else {
			"off"
		};
		{
			let mut lists = lists.write();
			if lists.settings.whitelist_enabled == on {
				return Err(format!("Whitelist is already turned {state}").into());
			}
			lists.settings.whitelist_enabled = on;
			lists.save(List::Settings);
		}
		tell(ctx, cmd, format!("Whitelist is now turned {state}"));
		kick_unlisted_players(ctx, lists);
		Ok(())
	}
	let (on, off) = (lists.clone(), lists.clone());
	let on = move |ctx: &mut GameContext, cmd: &CommandContext| switch(ctx, cmd, &on, true);
	let off = move |ctx: &mut GameContext, cmd: &CommandContext| switch(ctx, cmd, &off, false);

	let list = lists.clone();
	let add = lists.clone();
	let remove = lists.clone();
	let reload = lists.clone();
	ctx.commands.register(
		literal("whitelist")
			.permission(3)
			.then(literal("on").executes(on))
			.then(literal("off").executes(off))
			.then(literal("list").executes(move |ctx, cmd| {
				let names: Vec<String> = list.read().whitelist.iter().map(|w| w.name.clone()).collect();
				if names.is_empty() {
					cmd.reply(ctx, "There are no whitelisted players");
				} else {
					cmd.reply(ctx, format!("There are {} whitelisted player(s): {}", names.len(), names.join(", ")));
				}
				Ok(())
			}))
			.then(literal("add").then(online_argument().executes(move |ctx, cmd| {
				let mut added = 0;
				for profile in game_profiles(ctx, cmd, "targets")? {
					{
						let mut lists = add.write();
						if lists.whitelist.iter().any(|w| profile.matches(w.uuid, &w.name)) {
							continue;
						}
						lists.whitelist.push(WhitelistEntry {
							uuid: profile.uuid,
							name: profile.name.clone(),
						});
						lists.save(List::Whitelist);
					}
					added += 1;
					tell(ctx, cmd, format!("Added {} to the whitelist", profile.name));
				}
				if added == 0 {
					return Err("Player is already whitelisted".into());
				}
				Ok(())
			})))
			.then(
				literal("remove").then(profile_argument(|lists| lists.whitelist.iter().map(|w| w.name.clone()).collect(), lists).executes(move |ctx, cmd| {
					let mut removed = 0;
					for profile in game_profiles(ctx, cmd, "targets")? {
						{
							let mut lists = remove.write();
							let before = lists.whitelist.len();
							lists.whitelist.retain(|w| !profile.matches(w.uuid, &w.name));
							if lists.whitelist.len() == before {
								continue;
							}
							lists.save(List::Whitelist);
						}
						removed += 1;
						tell(ctx, cmd, format!("Removed {} from the whitelist", profile.name));
					}
					if removed == 0 {
						return Err("Player is not whitelisted".into());
					}
					kick_unlisted_players(ctx, &remove);
					Ok(())
				})),
			)
			.then(literal("reload").executes(move |ctx, cmd| {
				{
					let mut lists = reload.write();
					let fresh = Lists::load(lists.dir().to_path_buf());
					lists.whitelist = fresh.whitelist;
				}
				tell(ctx, cmd, "Reloaded the whitelist".to_string());
				kick_unlisted_players(ctx, &reload);
				Ok(())
			})),
	);
}
