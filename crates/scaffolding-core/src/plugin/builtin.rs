//! Plugins that come with Scaffolding. They use only the public plugin API, so they are also examples.

use crate::event::{PlayerJoin, PlayerLeave, Priority};
use crate::game::GameContext;
use crate::plugin::Plugin;
use log::info;

/// Logs joins and leaves.
pub struct LoggingPlugin;

impl Plugin for LoggingPlugin {
	fn name(&self) -> &str {
		"logging"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.events.listen::<PlayerJoin>().priority(Priority::MONITOR).handle(|ctx, e| {
			let Some(p) = ctx.players.get(e.player) else { return };
			let dimension = ctx.instances.get(e.instance).map_or("?", |i| i.dimension_key.as_str());
			info!(
				"Player {} ({}) joined on connection {} in {} ({} online)",
				p.name,
				p.uuid,
				p.connection.id,
				dimension,
				ctx.players.len()
			);
		});
		ctx.events.listen::<PlayerLeave>().priority(Priority::MONITOR).handle(|ctx, e| {
			let p = &e.player;
			info!("Player {} ({}) left connection {} ({} online)", p.name, p.uuid, p.connection.id, ctx.players.len());
		});
	}
}
