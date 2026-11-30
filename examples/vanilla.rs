//! A vanilla-style server: the three vanilla dimensions (flat for now), vanilla player data and
//! vanilla commands, and the vanilla placement rules (fences connect, doors open, torches hang on
//! walls). All of it comes from the optional `endstone-vanilla` crate.
//!
//! Run: `cargo run --example vanilla`. The world folder is `level-name` in `endstone.toml`.

use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::{Server, ServerConfig};
use endstone_vanilla::{BlocksPlugin, VanillaPlugin};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	// `VanillaPlugin` opens (or makes) the world folder. `BlocksPlugin` adds the placement rules.
	// `LoggingPlugin` logs joins and leaves.
	let vanilla = VanillaPlugin::open(&config.level_name)?;
	Server::builder(config)
		.plugin(vanilla)
		.plugin(BlocksPlugin)
		.plugin(LoggingPlugin)
		.plugin(DebugScoreboardPlugin)
		.build()
		.run()
		.await
}
