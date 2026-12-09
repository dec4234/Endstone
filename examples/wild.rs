//! A superflat world with the wild parts of Scaffolding: features that vanilla does not have.
//!
//! Run with `cargo run --example wild`, then connect to `localhost`.
//!
//! - `/picture`: a map with an image that the server draws (`PictureMapsPlugin`).
//! - `/picture wall`: the same image on 2 x 2 maps, for item frames.
//! - `/picture live`: a map that the server changes each tick.
//! - `/picture url <url> [width]`: download an image and make it `width` maps wide. Operators
//!   only, because the server downloads the URL.
//!
//! Add more plugins here for other features that are not vanilla.

use scaffolding::event::PlayerPreJoin;
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::pictures::PictureMapsPlugin;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};
use scaffolding::{GameContext, Instance, Plugin, Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;

/// The superflat world: one layer of bedrock, two layers of dirt and one layer of grass.
struct Superflat;

impl Plugin for Superflat {
	fn name(&self) -> &str {
		"superflat"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config)
		.plugin(Superflat)
		.plugin(PictureMapsPlugin::new())
		.plugin(LoggingPlugin)
		.plugin(ExampleTools::new().operator_by_default())
		.build()
		.run()
		.await
}
