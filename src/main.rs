//! The default Endstone server binary.

use endstone::ServerConfig;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::server::Server;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;

	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	Server::builder(config).plugin(LoggingPlugin).build().run().await
}
