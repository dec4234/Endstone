//! The server: accepts connections and runs the game loop.

use crate::config::ServerConfig;
use crate::game::Game;
use crate::network::connection::{SharedState, handle_connection};
use crate::network::{ConnectionId, Inbound};
use crate::plugin::{Plugin, PluginManager};
use log::{debug, info, warn};
use sandstone::network::server::CraftListener;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;

/// How long to wait for connections to send their last packets (the kick message) at shutdown.
const CONNECTION_CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

pub struct ServerBuilder {
	config: ServerConfig,
	plugins: PluginManager,
}

impl ServerBuilder {
	/// Add a plugin. Plugins get events in the order that you add them.
	pub fn plugin(mut self, plugin: impl Plugin + 'static) -> Self {
		self.plugins.add(Box::new(plugin));
		self
	}

	pub fn build(self) -> Server {
		Server {
			config: self.config,
			plugins: self.plugins,
		}
	}
}

pub struct Server {
	config: ServerConfig,
	plugins: PluginManager,
}

impl Server {
	pub fn builder(config: ServerConfig) -> ServerBuilder {
		ServerBuilder {
			config,
			plugins: PluginManager::new(),
		}
	}

	pub async fn run(self) -> anyhow::Result<()> {
		let listener = CraftListener::bind(&self.config.bind_address, self.config.limits.max_connections_per_ip).await?;
		info!("Scaffolding listening on {}", self.config.bind_address);

		crate::network::set_compression_level(self.config.network.compression_level);
		let shared = Arc::new(SharedState::new(self.config.clone()));
		let (game_tx, game_rx) = mpsc::unbounded_channel();
		#[cfg(feature = "rcon")]
		let remote = {
			shared.query.set_plugins(self.plugins.names().map(str::to_string).collect());
			crate::rcon::start(&shared, &game_tx).await?
		};
		#[cfg(not(feature = "rcon"))]
		if self.config.rcon.enabled || self.config.query.enabled {
			warn!("RCON or query is enabled in the config, but Scaffolding was built without the `rcon` feature");
		}
		#[cfg(feature = "prometheus")]
		let metrics = crate::prometheus::start(&shared).await?;
		#[cfg(not(feature = "prometheus"))]
		if self.config.metrics.enabled {
			warn!("Metrics are enabled in the config, but Scaffolding was built without the `prometheus` feature");
		}
		#[cfg(feature = "timings")]
		let timings_web = crate::timings_web::start(&self.config.timings).await?;
		#[cfg(not(feature = "timings"))]
		if !self.config.timings.port.trim().is_empty() {
			warn!("The timings port is set in the config, but Scaffolding was built without the `timings` feature");
		}
		let (shutdown_tx, shutdown_rx) = oneshot::channel();

		let mut game = Game::new(self.config, shared.clone(), self.plugins);
		// Before the first accept, so the login hooks of the plugins are ready.
		game.enable_plugins();
		let mut game_task = tokio::spawn(game.run(game_rx, shutdown_rx));
		spawn_console(game_tx.clone());

		let mut connections = JoinSet::new();
		let mut next_id = 0u64;
		loop {
			tokio::select! {
				accepted = listener.accept() => {
					let connection = accepted?;
					let addr = connection.socket_addr;
					let id = ConnectionId(next_id);
					next_id += 1;

					let shared = shared.clone();
					let game_tx = game_tx.clone();
					connections.spawn(async move {
						if let Err(e) = handle_connection(connection, id, shared, game_tx).await {
							warn!("Connection {id} ({addr}) ended with an error: {e}");
						}
					});
				}
				Some(_) = connections.join_next(), if !connections.is_empty() => {}
				// The game loop stopped by itself (the /stop command). It already disabled the
				// plugins and kicked the players.
				result = &mut game_task => {
					result?;
					break;
				}
				_ = tokio::signal::ctrl_c() => {
					info!("Stopping server");
					// The game loop disables the plugins (they save) and kicks the players.
					let _ = shutdown_tx.send(());
					game_task.await?;
					break;
				}
			}
		}
		drop(listener);
		#[cfg(feature = "rcon")]
		drop(remote);
		#[cfg(feature = "prometheus")]
		drop(metrics);
		#[cfg(feature = "timings")]
		drop(timings_web);

		// Give the connections time to send the kick message.
		let closed = tokio::time::timeout(CONNECTION_CLOSE_TIMEOUT, async { while connections.join_next().await.is_some() {} }).await;
		if closed.is_err() {
			connections.abort_all();
		}
		info!("Server stopped");
		Ok(())
	}
}

/// Read console commands from stdin in a thread, and send each line to the game loop.
///
/// This is a normal thread, not a tokio task: a blocking stdin read in the tokio blocking pool
/// would stop the runtime from shutting down. The process does not wait for this thread.
fn spawn_console(game_tx: mpsc::UnboundedSender<Inbound>) {
	let result = std::thread::Builder::new().name("console".into()).spawn(move || {
		for line in std::io::stdin().lock().lines() {
			let Ok(line) = line else { break };
			if game_tx.send(Inbound::Console(line)).is_err() {
				break;
			}
		}
		debug!("The console input closed");
	});
	if let Err(e) = result {
		warn!("Cannot start the console reader: {e}");
	}
}
