//! Commands: literals, arguments with suggestions, errors and clickable text.
//!
//! Run: `cargo run --example commands`, then in the game:
//! - `/ping`: the server answers "Pong!".
//! - `/color <name>`: tab-completion shows the colors. An unknown color gives a red error.
//! - `/whisper <player> <message>`: send a private message to an online player.
//! - Click the command names in the welcome message to put them in the chat input.

use scaffolding::command::{ArgumentType, CommandResult, argument, literal};
use scaffolding::event::{PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use scaffolding::{ClickEvent, GameContext, Instance, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;

/// The colors that `/color` accepts. The server sends them to the client as suggestions.
const COLORS: [(&str, TextColor); 4] = [("red", TextColor::Red), ("green", TextColor::Green), ("blue", TextColor::Blue), ("gold", TextColor::Gold)];

/// A command handler can be a normal function. Return `Err` with a message, and the player
/// sees the message in red.
fn color(ctx: &GameContext, player: PlayerId, name: &str) -> CommandResult {
	let player = ctx.players.get(player).ok_or("You are not online")?;
	let &(_, color) = COLORS.iter().find(|(n, _)| *n == name).ok_or("Unknown color")?;
	player.send_message(TextComponent::new(format!("This text is {name}")).color(color));
	Ok(())
}

/// Text that puts `command` in the chat input of the player on a click.
fn clickable(command: &str) -> TextComponent {
	TextComponent::new(command)
		.color(TextColor::Aqua)
		.click(ClickEvent::suggest_command(command.to_string()))
		.hover(format!("Click to use {command}"))
}

struct Commands;

impl Plugin for Commands {
	fn name(&self) -> &str {
		"commands"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));

		// `/ping`: a literal with no arguments. `cmd.player()` gives an error if the console
		// sends the command, because the console is not a player.
		ctx.commands.register(literal("ping").executes(|ctx, cmd| {
			let player = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
			player.send_message("Pong!");
			Ok(())
		}));

		// `/color <name>`: an enumeration argument. The client gets the names for tab-completion,
		// and the parse rejects other names before the handler runs.
		let names = ArgumentType::enumeration(COLORS.iter().map(|(n, _)| *n));
		ctx.commands.register(literal("color").then(argument("name", names).executes(|ctx, cmd| {
			let name = cmd.args.string("name").expect("the parse checked the argument");
			color(ctx, cmd.player()?, name)
		})));

		// `/whisper <player> <message>`: two arguments. Each `then` adds one level to the tree.
		// The `Player` argument gives the ID of an online player.
		ctx.commands.register(
			literal("whisper").then(argument("target", ArgumentType::Player).then(argument("message", ArgumentType::Greedy).executes(|ctx, cmd| {
				let from = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
				let target = ctx.players.get(cmd.args.player("target").expect("the parse checked the argument")).ok_or("That player left")?;
				let message = cmd.args.string("message").expect("the parse checked the argument");
				target.send_message(TextComponent::new(format!("{} whispers: {message}", from.name)).color(TextColor::Gray));
				Ok(())
			}))),
		);

		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(player) = ctx.players.get(e.player) {
				player.send_message(
					TextComponent::new("Try ")
						.append(clickable("/ping"))
						.append(", ")
						.append(clickable("/color"))
						.append(" and ")
						.append(clickable("/whisper")),
				);
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Commands).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
