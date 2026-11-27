//! Plugins that come with Endstone. They use only the public plugin API, so they are also examples.

use crate::game::GameContext;
use crate::player::{Player, PlayerId};
use crate::plugin::Plugin;
use log::info;

/// Logs joins and leaves.
pub struct LoggingPlugin;

impl Plugin for LoggingPlugin {
	fn name(&self) -> &str {
		"logging"
	}

	fn on_player_join(&mut self, ctx: &mut GameContext, player: PlayerId) {
		if let Some(p) = ctx.players.get(player) {
			let dimension = ctx.instances.get(p.instance()).map_or("?", |i| i.dimension_key.as_str());
			info!(
				"Player {} ({}) joined on connection {} in {} ({} online)",
				p.name,
				p.uuid,
				p.connection.id,
				dimension,
				ctx.players.len()
			);
		}
	}

	fn on_player_leave(&mut self, ctx: &mut GameContext, player: &Player) {
		info!("Player {} ({}) left connection {} ({} online)", player.name, player.uuid, player.connection.id, ctx.players.len());
	}
}
