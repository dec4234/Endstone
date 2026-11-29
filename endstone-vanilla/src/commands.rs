//! Vanilla commands that a custom server does not always want: `/tp` and `/gamemode`.
//! `VanillaPlugin` adds them. Another plugin can add them with `register`.

use endstone::command::{ArgumentType, CommandContext, CommandError, CommandResult, Commands, argument, literal};
use endstone::player::gamemode::GameMode;
use endstone::{GameContext, PlayerId};

/// Add `/tp` and `/gamemode`. Both need permission level 2, as in vanilla.
pub fn register(commands: &mut Commands) {
	commands.register(
		literal("tp")
			.permission(2)
			.then(argument("location", ArgumentType::Position).executes(|ctx, cmd| {
				let target = cmd.player()?;
				teleport_to_position(ctx, cmd, target)
			}))
			.then(
				argument("destination", ArgumentType::Player)
					.executes(|ctx, cmd| {
						let target = cmd.player()?;
						teleport_to_player(ctx, cmd, target)
					})
					// tp <targets> <position> and tp <targets> <destination>. Brigadier merges the
					// nodes, so the first argument is "destination" here too.
					.then(argument("location", ArgumentType::Position).executes(|ctx, cmd| {
						let target = cmd.args.player("destination").expect("checked by the parse");
						teleport_to_position(ctx, cmd, target)
					}))
					.then(argument("to", ArgumentType::Player).executes(|ctx, cmd| {
						let target = cmd.args.player("destination").expect("checked by the parse");
						let to = cmd.args.player("to").expect("checked by the parse");
						teleport(ctx, cmd, target, to)
					})),
			),
	);

	let modes = ArgumentType::enumeration(["survival", "creative", "adventure", "spectator"]);
	commands.register(
		literal("gamemode").permission(2).then(
			argument("gamemode", modes)
				.executes(|ctx, cmd| {
					let target = cmd.player()?;
					set_game_mode(ctx, cmd, target)
				})
				.then(argument("target", ArgumentType::Player).executes(|ctx, cmd| {
					let target = cmd.args.player("target").expect("checked by the parse");
					set_game_mode(ctx, cmd, target)
				})),
		),
	);
}

fn name(ctx: &GameContext, player: PlayerId) -> Result<String, CommandError> {
	ctx.players.get(player).map(|p| p.name.clone()).ok_or_else(|| "The player is not online".into())
}

fn teleport_to_position(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
	if crate::pvp::combat_tagged(ctx, target) {
		return Err("That player is in combat".into());
	}
	let position = cmd.args.position("location").expect("checked by the parse");
	let instance = ctx.players.get(target).ok_or("The player is not online")?.instance();
	ctx.transfer(target, instance, position);
	cmd.reply(ctx, format!("Teleported {} to {:.2}, {:.2}, {:.2}", name(ctx, target)?, position.x, position.y, position.z));
	Ok(())
}

fn teleport_to_player(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
	let to = cmd.args.player("destination").expect("checked by the parse");
	teleport(ctx, cmd, target, to)
}

fn teleport(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId, to: PlayerId) -> CommandResult {
	if crate::pvp::combat_tagged(ctx, target) {
		return Err("That player is in combat".into());
	}
	let destination = ctx.players.get(to).ok_or("The player is not online")?;
	let (instance, position, yaw, pitch) = (destination.instance(), destination.position, destination.yaw, destination.pitch);
	ctx.transfer_with_rotation(target, instance, position, yaw, pitch);
	cmd.reply(ctx, format!("Teleported {} to {}", name(ctx, target)?, name(ctx, to)?));
	Ok(())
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
