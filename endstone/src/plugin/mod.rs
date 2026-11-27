//! The plugin API. A plugin gets game events and can change the game through `GameContext`.
//!
//! The core calls plugins only through `PluginManager`. This keeps one seam between the core and
//! all plugin types: compiled-in Rust plugins now, and script or WASM hosts later. Each future
//! host is one `Plugin` that loads and runs its own scripts.

pub mod builtin;
pub mod manager;

pub use manager::PluginManager;

use crate::game::GameContext;
use crate::player::{Player, PlayerId, PlayerPreJoin};
use sandstone::protocol::packets::Packet;

/// Return value for events that a plugin can cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResult {
	Continue,
	/// Stop the event. Later plugins and the default handler do not see it.
	Cancel,
}

/// All methods have empty default bodies, so a plugin implements only the events it needs.
///
/// TODO(plan milestone 2): replace these methods with the event bus.
pub trait Plugin: Send {
	fn name(&self) -> &str;

	/// The server starts. Add instances here (`ctx.instances.add`).
	fn on_enable(&mut self, _ctx: &mut GameContext) {}

	/// The server is stopping. The players are still in `ctx.players`.
	fn on_disable(&mut self, _ctx: &mut GameContext) {}

	fn on_tick(&mut self, _ctx: &mut GameContext) {}

	/// A player finished login. Select the instance and the spawn position of the player here.
	/// All plugins get this call in order, so a later plugin can change the choice of an earlier
	/// plugin. If no plugin selects an instance, the server kicks the player.
	fn on_player_pre_join(&mut self, _ctx: &mut GameContext, _join: &mut PlayerPreJoin) {}

	/// The player is in its instance and has the chunks.
	fn on_player_join(&mut self, _ctx: &mut GameContext, _player: PlayerId) {}

	/// The player is already removed from `ctx.players`, so it is given here.
	fn on_player_leave(&mut self, _ctx: &mut GameContext, _player: &Player) {}

	/// Called for every PLAY packet before the game handles it.
	/// TODO(plan milestone 2): replace raw packets with typed, cancelable events.
	fn on_packet(&mut self, _ctx: &mut GameContext, _player: PlayerId, _packet: &Packet) -> EventResult {
		EventResult::Continue
	}
}
