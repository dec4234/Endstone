//! The plugin API. A plugin gets game events and can change the game through `GameContext`.
//!
//! The core calls plugins only through `PluginManager`. This keeps one seam between the core and
//! all plugin types: compiled-in Rust plugins now, and script or WASM hosts later. Each future
//! host is one `Plugin` that loads and runs its own scripts. See `docs/plugins.md`.

pub mod builtin;
pub mod manager;

pub use manager::PluginManager;

use crate::game::GameContext;
use crate::game::player::Player;
use crate::network::ConnectionId;
use sandstone::protocol::packets::Packet;

/// Return value for events that a plugin can cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResult {
	Continue,
	/// Stop the event. Later plugins and the default handler do not see it.
	Cancel,
}

/// All methods have empty default bodies, so a plugin implements only the events it needs.
pub trait Plugin: Send {
	fn name(&self) -> &str;

	fn on_enable(&mut self, _ctx: &mut GameContext) {}

	/// The server is stopping. The players are still in `ctx.players`.
	fn on_disable(&mut self, _ctx: &mut GameContext) {}

	fn on_tick(&mut self, _ctx: &mut GameContext) {}

	fn on_player_join(&mut self, _ctx: &mut GameContext, _player: ConnectionId) {}

	/// The player is already removed from `ctx.players`, so it is given here.
	fn on_player_leave(&mut self, _ctx: &mut GameContext, _id: ConnectionId, _player: &Player) {}

	/// Called for every PLAY packet before the game handles it.
	/// TODO(plan step 9): replace raw packets with typed, cancellable events.
	fn on_packet(&mut self, _ctx: &mut GameContext, _player: ConnectionId, _packet: &Packet) -> EventResult {
		EventResult::Continue
	}
}
