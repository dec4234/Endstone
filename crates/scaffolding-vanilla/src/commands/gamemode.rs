use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, Commands, argument, literal};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{GameContext, PlayerId};

pub(super) fn register(commands: &mut Commands) {
	let modes = ArgumentType::enumeration(["survival", "creative", "adventure", "spectator"]);
	commands.register(
		literal("gamemode").permission(2).then(
			argument("gamemode", modes)
				.executes(|ctx, cmd| {
					let target = cmd.player()?;
					set_game_mode(ctx, cmd, target)
				})
				.then(argument("target", ArgumentType::Player).executes(|ctx, cmd| {
					let target = cmd.args.player("target").ok_or("Missing game mode target")?;
					set_game_mode(ctx, cmd, target)
				})),
		),
	);
}

fn set_game_mode(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
	let mode = match cmd.args.string("gamemode") {
		Some("creative") => GameMode::Creative,
		Some("adventure") => GameMode::Adventure,
		Some("spectator") => GameMode::Spectator,
		_ => GameMode::Survival,
	};
	let player = ctx.players.get_mut(target).ok_or("The player is not online")?;
	player.set_game_mode(mode);
	let name = player.name.clone();
	cmd.reply(ctx, format!("Set the game mode of {name} to {mode:?}"));
	Ok(())
}
