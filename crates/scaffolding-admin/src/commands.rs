//! The commands of `AdminPlugin`.

use log::info;
use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, argument, literal};
use scaffolding_core::{CommandSender, GameContext, TextColor, TextComponent};
use scaffolding_vanilla::commands::{DEFAULT_BAN_REASON, add_ban, game_profiles};
use scaffolding_vanilla::lists::{BanEntry, ServerLists, format_date, now};
use std::time::Duration;

pub(crate) fn register(ctx: &mut GameContext) {
	ctx.commands
		.register(literal("broadcast").permission(2).then(argument("message", ArgumentType::Greedy).executes(|ctx, cmd| {
			let message = cmd.args.string("message").ok_or("Specify a message")?;
			info!("[Broadcast] {message}");
			let text = TextComponent::new("[Broadcast] ")
				.color(TextColor::Gold)
				.bold(true)
				.append(TextComponent::new(message.to_string()).color(TextColor::Yellow).bold(false));
			ctx.players.broadcast(text);
			Ok(())
		})));

	ctx.commands.register(
		literal("tempban").permission(3).then(
			argument("targets", ArgumentType::GameProfile)
				.suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
				.then(
					argument("duration", ArgumentType::Word)
						.suggests(|_, _, _| ["30m", "1h", "12h", "1d", "7d", "30d"].map(String::from).to_vec())
						.executes(tempban)
						.then(argument("reason", ArgumentType::Greedy).executes(tempban)),
				),
		),
	);
}

/// Ban for a time. A new ban replaces an old ban of the player, so `/tempban` can change a ban.
fn tempban(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let lists = ServerLists::get(ctx).cloned().ok_or("The ban list is not loaded. Enable VanillaCommandsPlugin")?;
	let text = cmd.args.string("duration").ok_or("Specify a duration")?;
	let duration = parse_duration(text).ok_or("Invalid duration. Use for example 30m, 12h, 7d or 1d12h")?;
	let duration = chrono::Duration::from_std(duration).map_err(|_| "The duration is too long")?;
	let reason = cmd.args.string("reason").unwrap_or(DEFAULT_BAN_REASON).to_string();
	let created = now();
	let expires = created.checked_add_signed(duration).ok_or("The duration is too long")?;
	for profile in game_profiles(ctx, cmd, "targets")? {
		let entry = BanEntry {
			uuid: profile.uuid,
			name: profile.name.clone(),
			created: format_date(created),
			source: cmd.sender.name(ctx),
			expires: format_date(expires),
			reason: reason.clone(),
		};
		add_ban(ctx, &lists, entry);
		let text = format!("Banned {} until {}: {reason}", profile.name, format_date(expires));
		if cmd.sender != CommandSender::Console {
			info!("[{}: {text}]", cmd.sender.name(ctx));
		}
		cmd.reply(ctx, text);
	}
	Ok(())
}

/// Read a duration such as `30m`, `12h`, `7d`, `1w` or `1d12h`. The units are `s`, `m`, `h`,
/// `d` and `w`.
pub fn parse_duration(text: &str) -> Option<Duration> {
	let mut total: u64 = 0;
	let mut number = String::new();
	for c in text.chars() {
		if c.is_ascii_digit() {
			number.push(c);
			continue;
		}
		let n: u64 = number.parse().ok()?;
		number.clear();
		let seconds = match c.to_ascii_lowercase() {
			's' => 1,
			'm' => 60,
			'h' => 3600,
			'd' => 86_400,
			'w' => 604_800,
			_ => return None,
		};
		total = total.checked_add(n.checked_mul(seconds)?)?;
	}
	(number.is_empty() && total > 0).then(|| Duration::from_secs(total))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::AdminPlugin;
	use scaffolding_core::Plugin;
	use scaffolding_core::testing;
	use scaffolding_vanilla::VanillaCommandsPlugin;

	#[test]
	fn durations() {
		assert_eq!(parse_duration("30m"), Some(Duration::from_secs(1800)));
		assert_eq!(parse_duration("1d12h"), Some(Duration::from_secs(129_600)));
		assert_eq!(parse_duration("2w"), Some(Duration::from_secs(1_209_600)));
		assert_eq!(parse_duration("10"), None, "a number needs a unit");
		assert_eq!(parse_duration("5x"), None);
		assert_eq!(parse_duration(""), None);
	}

	#[test]
	fn tempban_uses_the_vanilla_ban_list() {
		let dir = std::env::temp_dir().join(format!("scaffolding-admin-tempban-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let mut ctx = testing::context();
		AdminPlugin.on_enable(&mut ctx);
		assert_eq!(ctx.execute_remote_command("tempban Griefer 1h")[0], "The ban list is not loaded. Enable VanillaCommandsPlugin");

		VanillaCommandsPlugin::new().data_dir(&dir).on_enable(&mut ctx);
		assert!(ctx.execute_remote_command("tempban Griefer 1h Spam")[0].starts_with("Banned Griefer until "));
		let lists = ServerLists::get(&ctx).unwrap().read();
		assert_eq!(lists.bans.len(), 1);
		assert_ne!(lists.bans[0].expires, scaffolding_vanilla::lists::FOREVER);
		drop(lists);
		// A tempban changes the old ban.
		ctx.execute_remote_command("tempban Griefer 2d");
		assert_eq!(ServerLists::get(&ctx).unwrap().read().bans.len(), 1);
		assert!(ctx.execute_remote_command("tempban Griefer 5x")[0].starts_with("Invalid duration"));
		let _ = std::fs::remove_dir_all(&dir);
	}
}
