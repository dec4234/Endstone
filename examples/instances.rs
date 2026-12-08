//! Instances: a lobby and an arena, and a command that moves players between them.
//!
//! An instance is a world with its own chunks, entities and players. A server can have many
//! instances, for example one for each game of a minigame.
//!
//! Run: `cargo run --example instances`, then in the game:
//! - `/join arena` and `/join lobby`: move between the instances.
//! - `/join end`: an instance with the end dimension type (other sky and light).
//! - `/where`: show the current instance, its player count, and how many times you used `/join`.

use scaffolding::command::{ArgumentType, CommandResult, argument, literal};
use scaffolding::event::{PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::{DimensionKey, DimensionType};
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, END_STONE, GRASS_BLOCK, STONE};
use scaffolding::{GameContext, Instance, InstanceId, PlayerId, Plugin, Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;

/// Shared plugin data. Listeners and commands are closures that cannot borrow the plugin, so keep
/// shared data in `ctx.resources`.
struct Worlds(Vec<(&'static str, InstanceId)>);

#[derive(Default)]
struct Transfers(u32);

/// A flat instance with a top layer of `top`.
fn flat(dimension: DimensionType, top: i32, biome: &str) -> Instance {
	let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(top, 3)];
	Instance::new(dimension, FlatGenerator::new(&dimension, &layers, biome))
}

fn join(ctx: &mut GameContext, player: PlayerId, name: &str) -> CommandResult {
	let worlds = &ctx.resources.get::<Worlds>().expect("added in on_enable").0;
	let &(_, instance) = worlds.iter().find(|(n, _)| *n == name).ok_or("Unknown world")?;
	let spawn = ctx.instances.get(instance).ok_or("The world was removed")?.spawn.position();
	let p = ctx.players.get_mut(player).ok_or("You are not online")?;
	p.attachments_mut().get_or_insert_with(Transfers::default).0 += 1;
	// `transfer` goes into a queue. The game loop moves the player after the handler returns, and
	// sends the chunks of the new instance.
	ctx.transfer(player, instance, spawn);
	Ok(())
}

fn where_am_i(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let worlds = &ctx.resources.get::<Worlds>().expect("added in on_enable").0;
	let instance = p.instance();
	let name = worlds.iter().find(|(_, id)| *id == instance).map_or("unknown", |(name, _)| *name);
	let players = ctx.players.in_instance(instance).count();
	let transfers = p.get::<Transfers>().map_or(0, |count| count.0);
	p.send_message(format!("You are in {name} with {players} player(s). You used /join {transfers} time(s)."));
	Ok(())
}

struct Instances;

impl Plugin for Instances {
	fn name(&self) -> &str {
		"instances"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let lobby = ctx.instances.add(flat(DimensionType::OVERWORLD, GRASS_BLOCK, "minecraft:plains"));
		let arena = ctx.instances.add(flat(DimensionType::OVERWORLD, STONE, "minecraft:desert"));
		// Two instances with different dimension types need different dimension keys.
		let end = ctx
			.instances
			.add(flat(DimensionType::THE_END, END_STONE, "minecraft:the_end").with_key(DimensionKey::new("example:end")));
		let worlds = vec![("lobby", lobby), ("arena", arena), ("end", end)];
		let names = ArgumentType::enumeration(worlds.iter().map(|(n, _)| *n));
		ctx.resources.insert(Worlds(worlds));

		ctx.commands.register(literal("join").then(argument("world", names).executes(|ctx, cmd| {
			let name = cmd.args.string("world").expect("the parse checked the argument");
			join(ctx, cmd.player()?, name)
		})));
		ctx.commands.register(literal("where").executes(|ctx, cmd| where_am_i(ctx, cmd.player()?)));

		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(lobby));
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message("Use /join <lobby|arena|end> to move between worlds and /where to show your current world");
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Instances).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
