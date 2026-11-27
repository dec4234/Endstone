//! The server: accepts connections and runs the game loop.

use crate::config::ServerConfig;
use crate::game::Game;
use crate::network::ConnectionId;
use crate::network::connection::{SharedState, handle_connection};
use crate::plugin::{Plugin, PluginManager};
use crate::world::{World, Worlds};
use log::{info, warn};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;

/// How long to wait for connections to send their last packets (the kick message) at shutdown.
const CONNECTION_CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

pub struct ServerBuilder {
	config: ServerConfig,
	worlds: Worlds,
	plugins: PluginManager,
}

impl ServerBuilder {
	/// Add a plugin. Plugins get events in the order that you add them.
	pub fn plugin(mut self, plugin: impl Plugin + 'static) -> Self {
		self.plugins.add(Box::new(plugin));
		self
	}

	/// Add a world, or replace the world with the same key. The server starts with the overworld,
	/// the nether and the end.
	pub fn world(mut self, world: World) -> Self {
		self.worlds.add(world);
		self
	}

	/// Replace all worlds.
	pub fn worlds(mut self, worlds: Worlds) -> Self {
		self.worlds = worlds;
		self
	}

	pub fn build(self) -> Server {
		Server {
			config: self.config,
			worlds: self.worlds,
			plugins: self.plugins,
		}
	}
}

pub struct Server {
	config: ServerConfig,
	worlds: Worlds,
	plugins: PluginManager,
}

impl Server {
	pub fn builder(config: ServerConfig) -> ServerBuilder {
		ServerBuilder {
			config,
			worlds: Worlds::vanilla(),
			plugins: PluginManager::new(),
		}
	}

	pub async fn run(self) -> anyhow::Result<()> {
		let listener = TcpListener::bind(&self.config.bind_address).await?;
		info!("Endstone listening on {}", self.config.bind_address);

		let shared = Arc::new(SharedState::new(self.config.clone()));
		let (game_tx, game_rx) = mpsc::unbounded_channel();
		let (shutdown_tx, shutdown_rx) = oneshot::channel();

		let game = Game::new(self.config, shared.clone(), self.worlds, self.plugins);
		let mut game_task = tokio::spawn(game.run(game_rx, shutdown_rx));

		let mut connections = JoinSet::new();
		let mut next_id = 0u64;
		loop {
			tokio::select! {
				accepted = listener.accept() => {
					let (socket, addr) = accepted?;
					let id = ConnectionId(next_id);
					next_id += 1;

					let shared = shared.clone();
					let game_tx = game_tx.clone();
					connections.spawn(async move {
						if let Err(e) = handle_connection(socket, id, shared, game_tx).await {
							warn!("Connection {id} ({addr}) ended with an error: {e}");
						}
					});
				}
				// Remove tasks that ended, so the set does not grow.
				Some(_) = connections.join_next(), if !connections.is_empty() => {}
				result = &mut game_task => {
					result?;
					warn!("The game loop stopped");
					return Ok(());
				}
				_ = tokio::signal::ctrl_c() => {
					info!("Stopping server");
					break;
				}
			}
		}

		// The game loop saves, kicks the players and disables the plugins.
		drop(listener);
		let _ = shutdown_tx.send(());
		game_task.await?;

		// Give the connections time to send the kick message.
		let closed = tokio::time::timeout(CONNECTION_CLOSE_TIMEOUT, async { while connections.join_next().await.is_some() {} }).await;
		if closed.is_err() {
			connections.abort_all();
		}
		info!("Server stopped");
		Ok(())
	}
}
