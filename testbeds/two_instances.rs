//! Milestone 1 and 3 test: two flat instances with the same dimension type, and a command that moves a player between
//! them. A third instance with the end dimension type shows a move that needs a Respawn packet.
//!
//! Usage: `cargo run -p endstone-testbeds --bin two_instances`, then in the game:
//! - `/go a` and `/go b`: the two overworld-type instances (grass and stone).
//! - `/go end`: the end-type instance.
//! - `/where`: show the instance and the visit count (plugin data in `Attachments`).
//!
//! The client shows tab-completion for `/go` (the server sends the instance names), and shows
//! an error in red for an unknown name.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::event::{PlayerJoin, PlayerPreJoin};
use endstone::instance::dimension::{DimensionKey, DimensionType};
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, END_STONE, GRASS_BLOCK, STONE};
use endstone::{ClickEvent, GameContext, Instance, InstanceId, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};

/// The name of an instance, kept in the instance attachments.
struct InstanceName(&'static str);

/// The number of moves of a player, kept in the player attachments.
#[derive(Default)]
struct Visits(u32);

/// The instances of the example by name, kept in the context resources.
struct Names(Vec<(&'static str, InstanceId)>);

struct TwoInstances;

fn flat(name: &'static str, dimension_type: DimensionType, top: i32, biome: &str) -> Instance {
	let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(top, 3)];
	let mut instance = Instance::new(dimension_type, FlatGenerator::new(&dimension_type, &layers, biome));
	instance.attach(InstanceName(name));
	instance
}

/// The parse already checked that `target` is one of the names.
fn go(ctx: &mut GameContext, player: PlayerId, target: &str) -> CommandResult {
	let names = &ctx.resources.get::<Names>().expect("added in on_enable").0;
	let &(_, instance) = names.iter().find(|(n, _)| *n == target).ok_or("Unknown instance")?;
	let spawn = ctx.instances.get(instance).expect("the plugin made it").spawn.position();
	let p = ctx.players.get_mut(player).ok_or("You are not online")?;
	p.attachments_mut().get_or_insert_with(Visits::default).0 += 1;
	p.send_message(
		TextComponent::new("Moving to ")
			.color(TextColor::Gray)
			.append(TextComponent::new(target).color(TextColor::Gold).bold(true)),
	);
	ctx.transfer(player, instance, spawn);
	Ok(())
}

fn where_am_i(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let name = ctx.instances.get(p.instance()).and_then(|i| i.get::<InstanceName>()).map_or("?", |n| n.0);
	let visits = p.get::<Visits>().map_or(0, |v| v.0);
	let here = ctx.players.in_instance(p.instance()).count();
	p.send_message(format!("You are in {name} with {here} player(s). You moved {visits} time(s)."));
	Ok(())
}

impl Plugin for TwoInstances {
	fn name(&self) -> &str {
		"two_instances"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let a = flat("a", DimensionType::OVERWORLD, GRASS_BLOCK, "minecraft:plains");
		let b = flat("b", DimensionType::OVERWORLD, STONE, "minecraft:desert");
		let end = flat("end", DimensionType::THE_END, END_STONE, "minecraft:the_end").with_key(DimensionKey::new("example:end"));
		let first = ctx.instances.add(a);
		let names = vec![("a", first), ("b", ctx.instances.add(b)), ("end", ctx.instances.add(end))];
		let target = ArgumentType::enumeration(names.iter().map(|(n, _)| *n));
		ctx.resources.insert(Names(names));

		ctx.commands.register(literal("go").then(argument("instance", target).executes(|ctx, cmd| {
			let target = cmd.args.string("instance").expect("checked by the parse");
			go(ctx, cmd.player()?, target)
		})));
		ctx.commands.register(literal("where").executes(|ctx, cmd| where_am_i(ctx, cmd.player()?)));

		ctx.events.on(move |_, join: &mut PlayerPreJoin| join.set_instance(first));
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				let command = |c: &str| {
					TextComponent::new(c)
						.color(TextColor::Aqua)
						.click(ClickEvent::suggest_command(c.to_string()))
						.hover(format!("Put {c} in the chat"))
				};
				p.send_message(TextComponent::new("Use ").append(command("/go <a|b|end>")).append(" and ").append(command("/where")));
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(TwoInstances).plugin(LoggingPlugin).build().run().await
}
