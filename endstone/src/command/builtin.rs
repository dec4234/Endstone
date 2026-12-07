//! The commands that the engine has by default. A plugin can remove one with
//! `ctx.commands.unregister`, or replace it with `register`.

use crate::command::{ArgumentType, CommandError, Commands, argument, literal};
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

	let timings = |action: &'static str| {
		move |ctx: &mut crate::GameContext, cmd: &crate::command::CommandContext| {
			match action {
				"on" => {
					ctx.timings_mut().set_enabled(true);
					cmd.reply(ctx, "Timings are on and were reset");
				}
				"off" => {
					ctx.timings_mut().set_enabled(false);
					cmd.reply(ctx, "Timings are off");
				}
				"reset" => {
					ctx.timings_mut().reset();
					cmd.reply(ctx, "Timings were reset");
				}
				_ => {
					for line in ctx.timings().report(&ctx.events, ctx.tick_budget()) {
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
			.executes(timings("report"))
			.then(literal("on").executes(timings("on")))
			.then(literal("off").executes(timings("off")))
			.then(literal("reset").executes(timings("reset"))),
	);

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
