use super::target::{players, players_argument};
use super::tell;
use scaffolding_core::command::{ArgumentType, CommandContext, CommandNode, CommandResult, Commands, argument, literal};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{CommandSender, GameContext};

pub(super) fn register(commands: &mut Commands) {
	commands.register(game_mode_command(true).permission(2));
}

/// Build the vanilla `/gamemode <gamemode> [<targets>]` command. With `allow_target` false, the
/// command has no `<targets>` and changes the game mode of the sender only. Set the root
/// permission before registering it on a server that requires operator access.
pub fn game_mode_command(allow_target: bool) -> CommandNode {
	let modes = ArgumentType::enumeration(["survival", "creative", "adventure", "spectator"]);
	let mut mode = argument("gamemode", modes).executes(set_game_mode);
	if allow_target {
		mode = mode.then(players_argument("target").executes(set_game_mode));
	}
	literal("gamemode").then(mode)
}

/// The vanilla name of a game mode in messages, for example `Creative Mode`.
fn mode_name(mode: GameMode) -> &'static str {
	match mode {
		GameMode::Survival => "Survival Mode",
		GameMode::Creative => "Creative Mode",
		GameMode::Adventure => "Adventure Mode",
		GameMode::Spectator => "Spectator Mode",
	}
}

fn set_game_mode(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let mode = match cmd.args.string("gamemode") {
		Some("survival") => GameMode::Survival,
		Some("creative") => GameMode::Creative,
		Some("adventure") => GameMode::Adventure,
		Some("spectator") => GameMode::Spectator,
		_ => return Err("Specify a game mode".into()),
	};
	let targets = players(ctx, cmd, "target")?;
	let name = mode_name(mode);
	for target in targets {
		let Some(player) = ctx.players.get_mut(target) else { continue };
		// As in vanilla, a player who already has the game mode gets no change and no message.
		if player.game_mode == mode {
			continue;
		}
		player.set_game_mode(mode);
		let player_name = player.name.clone();
		if cmd.sender == CommandSender::Player(target) {
			tell(ctx, cmd, format!("Set own game mode to {name}"));
		} else {
			player.send_message(format!("Your game mode has been updated to {name}"));
			tell(ctx, cmd, format!("Set {player_name}'s game mode to {name}"));
		}
	}
	Ok(())
}
