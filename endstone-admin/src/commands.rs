//! The commands of `AdminPlugin`.

use crate::Shared;
use crate::lists::{Ban, BanEntry, FOREVER, IpBanEntry, List, OpEntry, WhitelistEntry, format_date, now, parse_duration};
use endstone::command::{ArgumentType, CommandContext, CommandResult, argument, literal};
use endstone::player::gamemode::GameMode;
use endstone::{CommandSender, GameContext, PlayerId, TextColor, TextComponent};
use log::info;
use std::net::IpAddr;
use std::time::Duration;
use uuid::Uuid;

const DEFAULT_BAN_REASON: &str = "Banned by an operator.";

/// The names of the online players, for suggestions.
fn online_names(ctx: &GameContext, _: CommandSender, _: &str) -> Vec<String> {
	ctx.players.values().map(|p| p.name.clone()).collect()
}

/// The UUID and the correct name of a player who is online, or the name with no UUID.
fn resolve(ctx: &GameContext, name: &str) -> (Option<Uuid>, String) {
	match ctx.players.by_name(name) {
		Some(p) => (Some(p.uuid), p.name.clone()),
		None => (None, name.to_string()),
	}
}

/// True if an entry with this UUID or name is for the player.
fn same(entry_uuid: Option<Uuid>, entry_name: &str, uuid: Option<Uuid>, name: &str) -> bool {
	(uuid.is_some() && entry_uuid == uuid) || entry_name.eq_ignore_ascii_case(name)
}

/// Tell the sender, and write it in the log if a player sent it (the console sees its reply).
fn done(ctx: &GameContext, cmd: &CommandContext, text: String) {
	if cmd.sender != CommandSender::Console {
		info!("[{}: {text}]", cmd.sender.name(ctx));
	}
	cmd.reply(ctx, text);
}

pub(crate) fn register(ctx: &mut GameContext, lists: &Shared) {
	register_game_mode(ctx);
	register_tp(ctx);
	register_chat(ctx);
	register_bans(ctx, lists);
	register_ops(ctx, lists);
	register_whitelist(ctx, lists);
}

fn register_game_mode(ctx: &mut GameContext) {
	fn set(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
		let mode = match cmd.args.string("gamemode") {
			Some("creative") => GameMode::Creative,
			Some("adventure") => GameMode::Adventure,
			Some("spectator") => GameMode::Spectator,
			_ => GameMode::Survival,
		};
		let player = ctx.players.get_mut(target).ok_or("The player is not online")?;
		player.set_game_mode(mode);
		let name = player.name.clone();
		if cmd.sender != CommandSender::Player(target) {
			player.send_message(format!("Your game mode has been updated to {mode:?}"));
		}
		done(ctx, cmd, format!("Set the game mode of {name} to {mode:?}"));
		Ok(())
	}

	let modes = ArgumentType::enumeration(["survival", "creative", "adventure", "spectator"]);
	ctx.commands.register(
		literal("gamemode").permission(2).then(
			argument("gamemode", modes)
				.executes(|ctx, cmd| {
					let target = cmd.player()?;
					set(ctx, cmd, target)
				})
				.then(argument("target", ArgumentType::Player).executes(|ctx, cmd| {
					let target = cmd.args.player("target").expect("checked by the parse");
					set(ctx, cmd, target)
				})),
		),
	);
}

fn register_tp(ctx: &mut GameContext) {
	fn name(ctx: &GameContext, player: PlayerId) -> Result<String, endstone::CommandError> {
		ctx.players.get(player).map(|p| p.name.clone()).ok_or_else(|| "The player is not online".into())
	}

	fn to_position(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
		let position = cmd.args.position("location").expect("checked by the parse");
		let instance = ctx.players.get(target).ok_or("The player is not online")?.instance();
		ctx.transfer(target, instance, position);
		done(ctx, cmd, format!("Teleported {} to {:.2}, {:.2}, {:.2}", name(ctx, target)?, position.x, position.y, position.z));
		Ok(())
	}

	fn to_player(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId, to: PlayerId) -> CommandResult {
		let destination = ctx.players.get(to).ok_or("The player is not online")?;
		let (instance, position, yaw, pitch) = (destination.instance(), destination.position, destination.yaw, destination.pitch);
		ctx.transfer_with_rotation(target, instance, position, yaw, pitch);
		done(ctx, cmd, format!("Teleported {} to {}", name(ctx, target)?, name(ctx, to)?));
		Ok(())
	}

	ctx.commands.register(
		literal("tp")
			.permission(2)
			// tp <position>
			.then(argument("location", ArgumentType::Position).executes(|ctx, cmd| {
				let target = cmd.player()?;
				to_position(ctx, cmd, target)
			}))
			// tp <destination>
			.then(
				argument("destination", ArgumentType::Player)
					.executes(|ctx, cmd| {
						let target = cmd.player()?;
						let to = cmd.args.player("destination").expect("checked by the parse");
						to_player(ctx, cmd, target, to)
					})
					// tp <target> <position> and tp <target> <destination>. Brigadier merges the
					// nodes, so the first argument is "destination" here too.
					.then(argument("location", ArgumentType::Position).executes(|ctx, cmd| {
						let target = cmd.args.player("destination").expect("checked by the parse");
						to_position(ctx, cmd, target)
					}))
					.then(argument("to", ArgumentType::Player).executes(|ctx, cmd| {
						let target = cmd.args.player("destination").expect("checked by the parse");
						let to = cmd.args.player("to").expect("checked by the parse");
						to_player(ctx, cmd, target, to)
					})),
			),
	);
}

fn register_chat(ctx: &mut GameContext) {
	ctx.commands.register(literal("say").permission(2).then(argument("message", ArgumentType::Greedy).executes(|ctx, cmd| {
		let message = cmd.args.string("message").expect("checked by the parse");
		let text = format!("[{}] {message}", cmd.sender.name(ctx));
		info!("{text}");
		ctx.players.broadcast(text);
		Ok(())
	})));

	ctx.commands
		.register(literal("broadcast").permission(2).then(argument("message", ArgumentType::Greedy).executes(|ctx, cmd| {
			let message = cmd.args.string("message").expect("checked by the parse");
			info!("[Broadcast] {message}");
			let text = TextComponent::new("[Broadcast] ")
				.color(TextColor::Gold)
				.bold(true)
				.append(TextComponent::new(message.to_string()).color(TextColor::Yellow).bold(false));
			ctx.players.broadcast(text);
			Ok(())
		})));
}

/// Add a ban of a player, and kick the player if it is online.
fn ban_player(ctx: &mut GameContext, cmd: &CommandContext, lists: &Shared, duration: Option<Duration>) -> CommandResult {
	let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
	let reason = cmd.args.string("reason").unwrap_or(DEFAULT_BAN_REASON).to_string();
	let created = now();
	let expires = match duration {
		Some(d) => format_date(created + chrono::Duration::from_std(d).map_err(|_| "The duration is too long")?),
		None => FOREVER.to_string(),
	};
	let entry = BanEntry {
		uuid,
		name: name.clone(),
		created: format_date(created),
		source: cmd.sender.name(ctx),
		expires,
		reason: reason.clone(),
	};
	let message = entry.message();
	{
		let mut lists = lists.write().unwrap();
		// A new ban replaces an old one, so /tempban can change a ban.
		lists.bans.retain(|b| !same(b.uuid, &b.name, uuid, &name));
		lists.bans.push(entry);
		lists.save(List::Bans);
	}
	if let Some(p) = ctx.players.by_name(&name) {
		p.kick(message);
	}
	let until = duration.map(|_| " (for a time)").unwrap_or_default();
	done(ctx, cmd, format!("Banned {name}{until}: {reason}"));
	Ok(())
}

fn ban_ip(ctx: &mut GameContext, cmd: &CommandContext, lists: &Shared) -> CommandResult {
	let target = cmd.args.string("target").expect("checked by the parse");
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
		let mut lists = lists.write().unwrap();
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
	let names = if kicked.is_empty() {
		String::new()
	} else {
		format!(" ({})", kicked.join(", "))
	};
	done(ctx, cmd, format!("Banned IP {ip}{names}: {reason}"));
	Ok(())
}

fn register_bans(ctx: &mut GameContext, lists: &Shared) {
	let l = lists.clone();
	let ban = move |ctx: &mut GameContext, cmd: &CommandContext| ban_player(ctx, cmd, &l, None);
	ctx.commands.register(
		literal("ban").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(online_names)
				.executes(ban.clone())
				.then(argument("reason", ArgumentType::Greedy).executes(ban)),
		),
	);

	let l = lists.clone();
	let tempban = move |ctx: &mut GameContext, cmd: &CommandContext| {
		let text = cmd.args.string("duration").expect("checked by the parse");
		let duration = parse_duration(text).ok_or("Invalid duration. Use for example 30m, 12h, 7d or 1d12h")?;
		ban_player(ctx, cmd, &l, Some(duration))
	};
	ctx.commands.register(
		literal("tempban").permission(3).then(
			argument("target", ArgumentType::Word).suggests(online_names).then(
				argument("duration", ArgumentType::Word)
					.suggests(|_, _, _| ["30m", "1h", "12h", "1d", "7d", "30d"].map(String::from).to_vec())
					.executes(tempban.clone())
					.then(argument("reason", ArgumentType::Greedy).executes(tempban)),
			),
		),
	);

	let l = lists.clone();
	let ban_ip = move |ctx: &mut GameContext, cmd: &CommandContext| ban_ip(ctx, cmd, &l);
	ctx.commands.register(
		literal("ban-ip").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(online_names)
				.executes(ban_ip.clone())
				.then(argument("reason", ArgumentType::Greedy).executes(ban_ip)),
		),
	);

	let l = lists.clone();
	let suggest = lists.clone();
	ctx.commands.register(
		literal("pardon").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(move |_, _, _| suggest.read().unwrap().bans.iter().map(|b| b.name.clone()).collect())
				.executes(move |ctx, cmd| {
					let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
					let mut lists = l.write().unwrap();
					let before = lists.bans.len();
					lists.bans.retain(|b| !same(b.uuid, &b.name, uuid, &name));
					if lists.bans.len() == before {
						return Err("Nothing changed. The player isn't banned".into());
					}
					lists.save(List::Bans);
					drop(lists);
					done(ctx, cmd, format!("Unbanned {name}"));
					Ok(())
				}),
		),
	);

	let l = lists.clone();
	let suggest = lists.clone();
	ctx.commands.register(
		literal("pardon-ip").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(move |_, _, _| suggest.read().unwrap().ip_bans.iter().map(|b| b.ip.clone()).collect())
				.executes(move |ctx, cmd| {
					let target = cmd.args.string("target").expect("checked by the parse");
					let ip: IpAddr = target.parse().map_err(|_| "Invalid IP address")?;
					let mut lists = l.write().unwrap();
					let before = lists.ip_bans.len();
					lists.ip_bans.retain(|b| b.ip.parse::<IpAddr>().ok() != Some(ip));
					if lists.ip_bans.len() == before {
						return Err("Nothing changed. That IP isn't banned".into());
					}
					lists.save(List::IpBans);
					drop(lists);
					done(ctx, cmd, format!("Unbanned IP {ip}"));
					Ok(())
				}),
		),
	);

	let show = |ctx: &GameContext, cmd: &CommandContext, lists: &Shared, players: bool, ips: bool| {
		let mut lists = lists.write().unwrap();
		for list in lists.remove_expired() {
			lists.save(list);
		}
		let mut lines = Vec::new();
		if players {
			lines.extend(lists.bans.iter().map(|b| format!("{} was banned by {}: {} (until {})", b.name, b.source, b.reason, b.expires)));
		}
		if ips {
			lines.extend(lists.ip_bans.iter().map(|b| format!("{} was banned by {}: {} (until {})", b.ip, b.source, b.reason, b.expires)));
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

fn register_ops(ctx: &mut GameContext, lists: &Shared) {
	let l = lists.clone();
	ctx.commands.register(
		literal("op")
			.permission(3)
			.then(argument("target", ArgumentType::Word).suggests(online_names).executes(move |ctx, cmd| {
				let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
				let level = ctx.config.op_permission_level.clamp(1, 4);
				{
					let mut lists = l.write().unwrap();
					if lists.ops.iter().any(|o| same(o.uuid, &o.name, uuid, &name)) {
						return Err("Nothing changed. The player already is an operator".into());
					}
					lists.ops.push(OpEntry {
						uuid,
						name: name.clone(),
						level,
						bypasses_player_limit: false,
					});
					lists.save(List::Ops);
				}
				if let Some(id) = ctx.players.by_name(&name).map(|p| p.id) {
					ctx.set_permission_level(id, level);
					if let Some(p) = ctx.players.get(id) {
						p.send_message(TextComponent::new("You are now an operator").color(TextColor::Gray));
					}
				}
				done(ctx, cmd, format!("Made {name} a server operator"));
				Ok(())
			})),
	);

	let l = lists.clone();
	let suggest = lists.clone();
	ctx.commands.register(
		literal("deop").permission(3).then(
			argument("target", ArgumentType::Word)
				.suggests(move |_, _, _| suggest.read().unwrap().ops.iter().map(|o| o.name.clone()).collect())
				.executes(move |ctx, cmd| {
					let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
					{
						let mut lists = l.write().unwrap();
						let before = lists.ops.len();
						lists.ops.retain(|o| !same(o.uuid, &o.name, uuid, &name));
						if lists.ops.len() == before {
							return Err("Nothing changed. The player is not an operator".into());
						}
						lists.save(List::Ops);
					}
					if let Some(id) = ctx.players.by_name(&name).map(|p| p.id) {
						ctx.set_permission_level(id, 0);
						if let Some(p) = ctx.players.get(id) {
							p.send_message(TextComponent::new("You are no longer an operator").color(TextColor::Gray));
						}
					}
					done(ctx, cmd, format!("Made {name} no longer a server operator"));
					Ok(())
				}),
		),
	);
}

fn register_whitelist(ctx: &mut GameContext, lists: &Shared) {
	fn switch(ctx: &mut GameContext, cmd: &CommandContext, lists: &Shared, on: bool) -> CommandResult {
		let state = if on {
			"on"
		} else {
			"off"
		};
		let mut l = lists.write().unwrap();
		if l.settings.whitelist_enabled == on {
			return Err(format!("Whitelist is already turned {state}").into());
		}
		l.settings.whitelist_enabled = on;
		l.save(List::Settings);
		drop(l);
		done(ctx, cmd, format!("Whitelist is now turned {state}"));
		Ok(())
	}
	let (on, off) = (lists.clone(), lists.clone());
	let on = move |ctx: &mut GameContext, cmd: &CommandContext| switch(ctx, cmd, &on, true);
	let off = move |ctx: &mut GameContext, cmd: &CommandContext| switch(ctx, cmd, &off, false);

	let list = lists.clone();
	let add = lists.clone();
	let remove = lists.clone();
	let suggest = lists.clone();
	let reload = lists.clone();
	ctx.commands.register(
		literal("whitelist")
			.permission(3)
			.then(literal("on").executes(on))
			.then(literal("off").executes(off))
			.then(literal("list").executes(move |ctx, cmd| {
				let names: Vec<String> = list.read().unwrap().whitelist.iter().map(|w| w.name.clone()).collect();
				if names.is_empty() {
					cmd.reply(ctx, "There are no whitelisted players");
				} else {
					cmd.reply(ctx, format!("There are {} whitelisted player(s): {}", names.len(), names.join(", ")));
				}
				Ok(())
			}))
			.then(literal("add").then(argument("target", ArgumentType::Word).suggests(online_names).executes(move |ctx, cmd| {
				let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
				let mut lists = add.write().unwrap();
				if lists.whitelist.iter().any(|w| same(w.uuid, &w.name, uuid, &name)) {
					return Err("Player is already whitelisted".into());
				}
				lists.whitelist.push(WhitelistEntry {
					uuid,
					name: name.clone(),
				});
				lists.save(List::Whitelist);
				drop(lists);
				done(ctx, cmd, format!("Added {name} to the whitelist"));
				Ok(())
			})))
			.then(
				literal("remove").then(
					argument("target", ArgumentType::Word)
						.suggests(move |_, _, _| suggest.read().unwrap().whitelist.iter().map(|w| w.name.clone()).collect())
						.executes(move |ctx, cmd| {
							let (uuid, name) = resolve(ctx, cmd.args.string("target").expect("checked by the parse"));
							let mut lists = remove.write().unwrap();
							let before = lists.whitelist.len();
							lists.whitelist.retain(|w| !same(w.uuid, &w.name, uuid, &name));
							if lists.whitelist.len() == before {
								return Err("Player is not whitelisted".into());
							}
							lists.save(List::Whitelist);
							drop(lists);
							done(ctx, cmd, format!("Removed {name} from the whitelist"));
							Ok(())
						}),
				),
			)
			.then(literal("reload").executes(move |ctx, cmd| {
				let mut lists = reload.write().unwrap();
				*lists = crate::Lists::load(lists.dir().to_path_buf());
				drop(lists);
				done(ctx, cmd, "Reloaded the lists from the files".to_string());
				Ok(())
			})),
	);
}
