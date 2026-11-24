//! Endstone: a Minecraft: Java Edition server framework built on sandstone.

mod config;
mod game;
mod network;
mod plugin;
mod server;
mod world;

use crate::config::ServerConfig;
use crate::plugin::LoggingPlugin;
use crate::server::Server;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;

	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	Server::builder(config).plugin(LoggingPlugin).build().run().await
}
