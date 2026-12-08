//! The smallest Scaffolding server: one flat world and a welcome message.
//!
//! Run: `cargo run --example hello_world`, then connect to `localhost` with a 26.3 client.
//!
//! The steps of each Scaffolding server are the same:
//! 1. Make a struct and implement `Plugin` for it.
//! 2. In `on_enable`, add instances (worlds), listeners and commands to the `GameContext`.
//! 3. In `main`, load the config, start the logger, and give the plugin to the `Server` builder.

use scaffolding::event::{PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};
use scaffolding::{GameContext, Instance, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;

struct HelloWorld;

impl Plugin for HelloWorld {
	fn name(&self) -> &str {
		"hello_world"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		// A flat world: one layer of bedrock, two layers of dirt and one layer of grass, from the
		// bottom up. The core has no default world, so a server must add at least one instance.
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));

		// `PlayerPreJoin` comes before the player is in a world. Use it to select the instance.
		// The listener is a `move` closure, because it keeps a copy of the instance ID.
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));

		// `PlayerJoin` comes when the player is in the world. Listeners get IDs, not references,
		// so get the player from `ctx.players`. A player that left gives `None`.
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(player) = ctx.players.get(e.player) {
				player.send_message(TextComponent::new(format!("Hello, {}!", player.name)).color(TextColor::Gold));
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	// `scaffolding.toml` in the current folder. If the file is missing, Scaffolding writes the defaults.
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(HelloWorld).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
