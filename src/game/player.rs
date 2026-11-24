//! Server-side player state.

use crate::network::ConnectionHandle;
use std::time::Instant;

pub struct Player {
	pub connection: ConnectionHandle,
	// TODO(plan step 2): name, uuid and profile from login.
	// TODO(plan step 4): position, rotation, gamemode, inventory, loaded chunks.
	pub keep_alive: KeepAliveState,
}

impl Player {
	pub fn new(connection: ConnectionHandle) -> Self {
		Self { connection, keep_alive: KeepAliveState::new() }
	}
}

pub struct KeepAliveState {
	/// The ID that we sent and that the client has not answered yet, and when we sent it.
	pub pending: Option<(i64, Instant)>,
	pub last_sent: Instant,
	pub next_id: i64,
}

impl KeepAliveState {
	fn new() -> Self {
		Self { pending: None, last_sent: Instant::now(), next_id: 1 }
	}
}
