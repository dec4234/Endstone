//! A vanilla-style server: the three vanilla dimensions (flat for now) and vanilla player data.
//!
//! Usage: `cargo run --example vanilla`. The config is `endstone.toml` in the current folder.

use endstone::ServerConfig;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::server::Server;
use endstone_vanilla::VanillaPlugin;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;

	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	let vanilla = VanillaPlugin::open(&config.level_name)?;
	Server::builder(config).plugin(vanilla).plugin(LoggingPlugin).build().run().await
}
