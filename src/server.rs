//! The server: accepts connections and runs the game loop.

use crate::config::ServerConfig;
use crate::game::Game;
use crate::network::ConnectionId;
use crate::network::connection::{SharedState, handle_connection};
use crate::plugin::Plugin;
use log::{info, warn};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

pub struct ServerBuilder {
	config: ServerConfig,
	plugins: Vec<Box<dyn Plugin>>,
}

impl ServerBuilder {
	/// Add a plugin. Plugins get events in the order that you add them.
	pub fn plugin(mut self, plugin: impl Plugin + 'static) -> Self {
		self.plugins.push(Box::new(plugin));
		self
	}

	pub fn build(self) -> Server {
		Server { config: self.config, plugins: self.plugins }
	}
}

pub struct Server {
	config: ServerConfig,
	plugins: Vec<Box<dyn Plugin>>,
}

impl Server {
	pub fn builder(config: ServerConfig) -> ServerBuilder {
		ServerBuilder { config, plugins: Vec::new() }
	}

	pub async fn run(self) -> anyhow::Result<()> {
		let listener = TcpListener::bind(&self.config.bind_address).await?;
		info!("Endstone listening on {}", self.config.bind_address);

		let shared = Arc::new(SharedState { config: self.config.clone(), online_players: AtomicUsize::new(0) });
		let (game_tx, game_rx) = mpsc::unbounded_channel();

		let game = Game::new(self.config, shared.clone(), self.plugins);
		let game_task = tokio::spawn(game.run(game_rx));

		let mut next_id = 0u64;
		loop {
			tokio::select! {
				accepted = listener.accept() => {
					let (socket, addr) = accepted?;
					let id = ConnectionId(next_id);
					next_id += 1;

					let shared = shared.clone();
					let game_tx = game_tx.clone();
					tokio::spawn(async move {
						if let Err(e) = handle_connection(socket, id, shared, game_tx).await {
							warn!("Connection {id} ({addr}) ended with an error: {e}");
						}
					});
				}
				_ = tokio::signal::ctrl_c() => {
					info!("Stopping server");
					break;
				}
			}
		}

		// TODO(plan step 8): save the world and kick players with a message before exit.
		game_task.abort();
		Ok(())
	}
}
