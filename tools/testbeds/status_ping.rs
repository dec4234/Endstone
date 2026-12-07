//! Ping an Scaffolding (or any) server and print the server list status.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin status_ping -- 127.0.0.1:25565`

use sandstone::network::CraftConnection;
use sandstone::network::client::client_handlers::ClientStatusHandler;
use sandstone::network::client::client_status_handler::DefaultClientStatusHandler;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	simple_logger::SimpleLogger::new().with_level(log::LevelFilter::Info).init()?;
	let address = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:25565".to_string());

	let mut client = CraftConnection::connect(&address).await?;
	let response = DefaultClientStatusHandler::handle_status(&mut client).await?;

	println!("Status from {address}: {response:?}");
	println!("Players online: {}", response.players.online);
	Ok(())
}
