//! A vanilla-style server: the three vanilla dimensions, vanilla player data and
//! vanilla commands, and the vanilla placement rules (fences connect, doors open, torches hang on
//! walls). All of it comes from the optional `scaffolding-vanilla` crate.
//!
//! Run with `cargo run --release --features full --example vanilla`. The world folder is `level-name` in
//! `scaffolding.toml`. The structures (villages, mansions, and others) use the vanilla templates that
//! Scaffolding includes. To use other templates, pass a server jar after `--`. Add your player name
//! to `operators` in `scaffolding.toml` to try `/locate structure #village`.

use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::vanilla::worldgen::structure::template::StructureTemplates;
use scaffolding::vanilla::{BlocksPlugin, VanillaPlugin};
use scaffolding::{Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;
use std::path::Path;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	// `VanillaPlugin` opens (or makes) the world folder. `BlocksPlugin` adds the placement rules.
	// `LoggingPlugin` logs joins and leaves.
	let vanilla = match std::env::args_os().nth(1) {
		Some(jar) => VanillaPlugin::open_with_structure_templates(&config.level_name, StructureTemplates::from_jar(Path::new(&jar))?)?,
		None => VanillaPlugin::open(&config.level_name)?,
	};
	Server::builder(config)
		.plugin(vanilla)
		.plugin(BlocksPlugin)
		.plugin(LoggingPlugin)
		.plugin(ExampleTools)
		.build()
		.run()
		.await
}
