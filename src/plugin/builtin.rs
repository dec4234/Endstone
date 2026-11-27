//! Plugins that come with Endstone. They use only the public plugin API, so they are also examples.

use crate::game::GameContext;
use crate::game::player::Player;
use crate::network::ConnectionId;
use crate::plugin::Plugin;
use log::info;

/// Logs joins and leaves.
pub struct LoggingPlugin;

impl Plugin for LoggingPlugin {
	fn name(&self) -> &str {
		"logging"
	}

	fn on_player_join(&mut self, ctx: &mut GameContext, player: ConnectionId) {
		if let Some(p) = ctx.players.get(&player) {
			info!("Player {} ({}) joined on connection {player} in {} ({} online)", p.name, p.uuid, p.dimension, ctx.players.len());
		}
	}

	fn on_player_leave(&mut self, ctx: &mut GameContext, id: ConnectionId, player: &Player) {
		info!("Player {} ({}) left connection {id} ({} online)", player.name, player.uuid, ctx.players.len());
	}
}
