//! Remote administration: the RCON server (the Source RCON protocol over TCP) and the query server
//! (GameSpy 4 over UDP). This module needs the `rcon` feature of the crate.
//!
//! Turn them on in the config:
//!
//! ```toml
//! [rcon]
//! enabled = true
//! password = "a long password"
//!
//! [query]
//! enabled = true
//! ```
//!
//! An RCON command goes to the game loop and runs as `CommandSender::Remote`, with the same
//! command tree as the console and permission level 4. The messages that the command sends to
//! its sender go back to the client in the response.

mod limiter;
mod protocol;
pub(crate) mod query;
mod server;

pub(crate) use query::QueryInfo;

use crate::network::Inbound;
use crate::network::connection::SharedState;
use log::info;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The tasks of the RCON and query servers. Dropping this value stops them.
pub(crate) struct RemoteServers {
	tasks: Vec<JoinHandle<()>>,
}

impl Drop for RemoteServers {
	fn drop(&mut self) {
		for task in &self.tasks {
			task.abort();
		}
	}
}

/// Bind and start the servers that the config turns on.
///
/// # Errors
/// If RCON is on and the password is empty, or if a socket cannot bind.
pub(crate) async fn start(shared: &Arc<SharedState>, game_tx: &mpsc::UnboundedSender<Inbound>) -> anyhow::Result<RemoteServers> {
	let mut servers = RemoteServers {
		tasks: Vec::new(),
	};
	let config = &shared.config;
	if config.rcon.enabled {
		let task = server::start(config.rcon.clone(), game_tx.clone()).await?;
		info!("RCON listening on {}", config.rcon.bind_address);
		servers.tasks.push(task);
	}
	if config.query.enabled {
		let task = query::start(shared.clone()).await?;
		info!("Query listening on {}", config.query.bind_address);
		servers.tasks.push(task);
	}
	Ok(servers)
}
