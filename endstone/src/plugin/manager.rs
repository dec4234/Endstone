//! Holds the plugins and sends each event to them in order.

use crate::game::GameContext;
use crate::player::{Player, PlayerId, PlayerPreJoin};
use crate::plugin::{EventResult, Plugin};
use log::info;
use sandstone::protocol::packets::Packet;

#[derive(Default)]
pub struct PluginManager {
	plugins: Vec<Box<dyn Plugin>>,
}

impl PluginManager {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a plugin. Plugins get events in the order that you add them.
	pub fn add(&mut self, plugin: Box<dyn Plugin>) {
		self.plugins.push(plugin);
	}

	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.plugins.iter().map(|p| p.name())
	}

	pub fn enable(&mut self, ctx: &mut GameContext) {
		for plugin in &mut self.plugins {
			plugin.on_enable(ctx);
			info!("Enabled plugin {}", plugin.name());
		}
	}

	/// Disable in the opposite order, so a plugin stops before the plugins that it uses.
	pub fn disable(&mut self, ctx: &mut GameContext) {
		for plugin in self.plugins.iter_mut().rev() {
			plugin.on_disable(ctx);
			info!("Disabled plugin {}", plugin.name());
		}
	}

	pub fn tick(&mut self, ctx: &mut GameContext) {
		for plugin in &mut self.plugins {
			plugin.on_tick(ctx);
		}
	}

	pub fn player_pre_join(&mut self, ctx: &mut GameContext, join: &mut PlayerPreJoin) {
		for plugin in &mut self.plugins {
			plugin.on_player_pre_join(ctx, join);
		}
	}

	pub fn player_join(&mut self, ctx: &mut GameContext, id: PlayerId) {
		for plugin in &mut self.plugins {
			plugin.on_player_join(ctx, id);
		}
	}

	pub fn player_leave(&mut self, ctx: &mut GameContext, player: &Player) {
		for plugin in &mut self.plugins {
			plugin.on_player_leave(ctx, player);
		}
	}

	/// Returns `Cancel` as soon as one plugin cancels the packet.
	pub fn packet(&mut self, ctx: &mut GameContext, id: PlayerId, packet: &Packet) -> EventResult {
		for plugin in &mut self.plugins {
			if plugin.on_packet(ctx, id, packet) == EventResult::Cancel {
				return EventResult::Cancel;
			}
		}
		EventResult::Continue
	}
}
