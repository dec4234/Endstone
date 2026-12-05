//! A vanilla-style server: the three vanilla dimensions, vanilla player data and
//! vanilla commands, and the vanilla placement rules (fences connect, doors open, torches hang on
//! walls). All of it comes from the optional `endstone-vanilla` crate.
//!
//! Run with `cargo run --release --example vanilla`. The world folder is `level-name` in
//! `endstone.toml`. The structures (villages, mansions, and others) use the vanilla templates that
//! Endstone includes. To use other templates, pass a server jar after `--`. Add your player name
//! to `operators` in `endstone.toml` to try `/locate structure #village`.

use endstone::plugin::builtin::LoggingPlugin;
use endstone::{Server, ServerConfig};
use endstone_examples::ExampleTools;
use endstone_vanilla::worldgen::structure::template::StructureTemplates;
use endstone_vanilla::{BlocksPlugin, VanillaPlugin};
use std::path::Path;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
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
