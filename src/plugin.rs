//! The plugin API. A plugin gets game events and can change the game through `GameContext`.

use crate::game::GameContext;
use crate::game::player::Player;
use crate::network::ConnectionId;
use log::info;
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

	fn on_tick(&mut self, _ctx: &mut GameContext) {}

	fn on_player_join(&mut self, _ctx: &mut GameContext, _player: ConnectionId) {}

	/// The player is already removed from `ctx.players`, so it is given here.
	fn on_player_leave(&mut self, _ctx: &mut GameContext, _id: ConnectionId, _player: &Player) {}

	/// Called for every PLAY packet before the game handles it.
	fn on_packet(&mut self, _ctx: &mut GameContext, _player: ConnectionId, _packet: &Packet) -> EventResult {
		EventResult::Continue
	}
}

/// An example plugin that logs joins and leaves.
pub struct LoggingPlugin;

impl Plugin for LoggingPlugin {
	fn name(&self) -> &str {
		"logging"
	}

	fn on_player_join(&mut self, ctx: &mut GameContext, player: ConnectionId) {
		if let Some(p) = ctx.players.get(&player) {
			info!("Player {} ({}) joined on connection {player} ({} online)", p.name, p.uuid, ctx.players.len());
		}
	}

	fn on_player_leave(&mut self, ctx: &mut GameContext, id: ConnectionId, player: &Player) {
		info!("Player {} ({}) left connection {id} ({} online)", player.name, player.uuid, ctx.players.len());
	}
}
