//! A vanilla-style server: the three vanilla dimensions, vanilla player data and
//! vanilla commands, and the vanilla placement rules (fences connect, doors open, torches hang on
//! walls). All of it comes from the optional `scaffolding-vanilla` crate.
//!
//! Run with `cargo run --release --features full --example vanilla`. The world folder is `level-name` in
//! `scaffolding.toml`. The structures (villages, mansions, and others) use the vanilla templates that
//! Scaffolding includes. To use other templates, pass a server jar after `--`. Add your player name
//! to `operators` in `scaffolding.toml` to try `/locate structure #village`.
//!
//! Maps: right click with an empty map to make a vanilla map of the area (`MapsPlugin`). For
//! maps with custom images, see the `wild` example.

use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::vanilla::worldgen::structure::template::StructureTemplates;
use scaffolding::vanilla::{BlocksPlugin, LevelPlugin, MapsPlugin, VanillaCommandsPlugin};
use scaffolding::{Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;
use std::path::Path;
use scaffolding_daylight::DaylightCyclePlugin;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	// `LevelPlugin` opens (or makes) the world folder. `VanillaCommandsPlugin` adds the vanilla
	// commands, such as `/tp`, `/gamemode`, `/give`, `/locate`, `/ban`, `/op` and `/whitelist`. `BlocksPlugin` adds the placement rules. `LoggingPlugin` logs
	// joins and leaves. `MapsPlugin` adds the vanilla maps and saves them in the world folder, so
	// it comes after `LevelPlugin`.
	let level = match std::env::args_os().nth(1) {
		Some(jar) => LevelPlugin::open_with_structure_templates(&config.level_name, StructureTemplates::from_jar(Path::new(&jar))?)?,
		None => LevelPlugin::open(&config.level_name)?,
	};
	Server::builder(config)
		.plugin(level)
		.plugin(VanillaCommandsPlugin::new())
		.plugin(BlocksPlugin)
		.plugin(MapsPlugin)
		.plugin(LoggingPlugin)
		.plugin(ExampleTools::new().operator_by_default())
		.plugin(DaylightCyclePlugin::new())
		.build()
		.run()
		.await
}
