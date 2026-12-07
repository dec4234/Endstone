//! The commands that the engine has by default. A plugin can remove one with
//! `ctx.commands.unregister`, or replace it with `register`.

use crate::command::{ArgumentType, CommandError, Commands, argument, literal};
#[cfg(feature = "timings")]
use crate::command::{CommandContext, CommandSender};
#[cfg(feature = "timings")]
use crate::game::GameContext;
#[cfg(feature = "timings")]
use crate::text::ClickEvent;
use crate::text::{TextColor, TextComponent};

pub(crate) fn register(commands: &mut Commands) {
	commands.register(literal("list").executes(|ctx, cmd| {
		let mut names: Vec<&str> = ctx.players.values().map(|p| p.name.as_str()).collect();
		names.sort_unstable_by_key(|n| n.to_lowercase());
		cmd.reply(ctx, format!("There are {} of a max of {} players online: {}", names.len(), ctx.config.max_players, names.join(", ")));
		Ok(())
	}));

	let kick = |ctx: &mut crate::GameContext, cmd: &crate::command::CommandContext| {
		let target = cmd.args.player("player").expect("the parse checks the argument");
		let reason = cmd.args.string("reason").unwrap_or("Kicked by an operator").to_string();
		let p = ctx.players.get(target).ok_or_else(|| CommandError::new("The player is not online"))?;
		p.kick(reason.clone());
		cmd.reply(ctx, format!("Kicked {}: {reason}", p.name));
		Ok(())
	};
	commands.register(
		literal("kick")
			.permission(3)
			.then(argument("player", ArgumentType::Player).executes(kick).then(argument("reason", ArgumentType::Greedy).executes(kick))),
	);

	commands.register(literal("tps").permission(2).executes(|ctx, cmd| {
		let m = ctx.metrics();
		let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
		let tps = m.tps().map_or("-".to_string(), |t| format!("{:.1}", t.min(ctx.config.tps as f64)));
		let text = format!(
			"TPS: {tps} of {}. Tick time (last {} ticks): mean {:.1} ms, max {:.1} ms. Slow ticks since start: {}. Packets received: {}.",
			ctx.config.tps,
			crate::game::metrics::METRICS_WINDOW,
			ms(m.mean_tick_time()),
			ms(m.max_tick_time()),
			m.slow_ticks(),
			m.packets_received()
		);
		cmd.reply(ctx, text);
		Ok(())
	}));

	#[cfg(feature = "timings")]
	register_timings(commands);

	commands.register(literal("stop").permission(4).executes(|ctx, cmd| {
		cmd.reply(ctx, TextComponent::new("Stopping the server").color(TextColor::Yellow));
		ctx.shutdown();
		Ok(())
	}));
	commands.register(
		literal("pregen")
			.permission(4)
			.then(argument("radius", ArgumentType::integer_range(0, 512)).executes(|ctx, cmd| ctx.start_pregen(cmd.sender, cmd.args.integer("radius").ok_or("Specify a radius in chunks")?))),
	);
}

/// `/timings`: like the Paper command. `on`, `off` (also writes the report), `reset`, `report`
/// (writes the report and keeps measuring), `verbon`, `verboff`, and no argument for a short
/// report in the chat.
#[cfg(feature = "timings")]
fn register_timings(commands: &mut Commands) {
	let timings = |action: &'static str| {
		move |ctx: &mut GameContext, cmd: &CommandContext| {
			match action {
				"on" => {
					ctx.timings_mut().set_enabled(true);
					cmd.reply(ctx, "Timings are on and were reset");
				}
				"off" => {
					if !ctx.timings().is_enabled() {
						return Err("Timings are already off".into());
					}
					ctx.timings_mut().set_enabled(false);
					cmd.reply(ctx, "Timings are off");
					write_timings_report(ctx, cmd.sender);
				}
				"reset" => {
					ctx.timings_mut().reset();
					cmd.reply(ctx, "Timings were reset");
				}
				"report" => write_timings_report(ctx, cmd.sender),
				"verbon" => {
					ctx.timings_mut().set_verbose(true);
					cmd.reply(ctx, "Verbose timings are on: each packet type and each entity type is measured");
				}
				"verboff" => {
					ctx.timings_mut().set_verbose(false);
					cmd.reply(ctx, "Verbose timings are off");
				}
				_ => {
					for line in ctx.timings().summary(&ctx.events, ctx.tick_budget()) {
						cmd.reply(ctx, line);
					}
				}
			}
			Ok(())
		}
	};
	commands.register(
		literal("timings")
			.permission(3)
			.executes(timings("summary"))
			.then(literal("on").executes(timings("on")))
			.then(literal("off").executes(timings("off")))
			.then(literal("reset").executes(timings("reset")))
			.then(literal("report").executes(timings("report")))
			.then(literal("paste").executes(timings("report")))
			.then(literal("verbon").executes(timings("verbon")))
			.then(literal("verboff").executes(timings("verboff"))),
	);
}

/// Copy the timings on the game loop, then write the HTML report on the blocking thread pool,
/// and tell `sender` where it is. A remote sender (RCON) gets the answer in its response, so its
/// report is written at once.
#[cfg(feature = "timings")]
fn write_timings_report(ctx: &mut GameContext, sender: CommandSender) {
	if ctx.timings().ticks() == 0 {
		ctx.send_to(sender, TextComponent::new("No tick was measured, so there is no timings report").color(TextColor::Red));
		return;
	}
	let mut report = ctx.timings_report();
	let folder = std::path::PathBuf::from(&ctx.config.timings.folder);
	report.file_name = crate::game::timings::report::free_name(&folder, &report.file_name);
	let url = ctx.config.timings.report_url(&report.file_name);
	let write = move || report.write(&folder);
	let in_runtime = tokio::runtime::Handle::try_current().is_ok();
	if !in_runtime || matches!(sender, CommandSender::Remote(_)) {
		report_written(ctx, sender, write(), url);
		return;
	}
	ctx.send_to(sender, TextComponent::new("Writing the timings report...").color(TextColor::Gray));
	ctx.scheduler.spawn_async_then(tokio::task::spawn_blocking(write), move |ctx, result| {
		let result = result.map_err(anyhow::Error::from).and_then(|written| written);
		report_written(ctx, sender, result, url);
	});
}

#[cfg(feature = "timings")]
fn report_written(ctx: &mut GameContext, sender: CommandSender, result: anyhow::Result<std::path::PathBuf>, url: Option<String>) {
	match result {
		Ok(path) => {
			let path = std::path::absolute(&path).unwrap_or(path);
			log::info!("Wrote the timings report to {}", path.display());
			if !matches!(sender, CommandSender::Console) {
				ctx.send_to(sender, format!("Timings report: {}", path.display()));
			}
			if let Some(url) = url {
				let link = TextComponent::new(url.clone())
					.color(TextColor::Aqua)
					.underlined(true)
					.click(ClickEvent::open_url(url.clone()))
					.hover("Open the timings report");
				ctx.send_to(sender, TextComponent::new("View the timings report at ").color(TextColor::Green).append(link));
			}
		}
		Err(e) => {
			log::warn!("Cannot write the timings report: {e}");
			if !matches!(sender, CommandSender::Console) {
				ctx.send_to(sender, TextComponent::new(format!("Cannot write the timings report: {e}")).color(TextColor::Red));
			}
		}
	}
}
