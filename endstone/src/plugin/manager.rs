//! Holds the plugins, and enables and disables them in order.

use crate::game::GameContext;
use crate::plugin::Plugin;
use log::info;

#[derive(Default)]
pub struct PluginManager {
	plugins: Vec<Box<dyn Plugin>>,
}

impl PluginManager {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a plugin. Plugins are enabled in the order that you add them, so with the same
	/// priority, the listeners of an earlier plugin run first.
	pub fn add(&mut self, plugin: Box<dyn Plugin>) {
		self.plugins.push(plugin);
	}

	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.plugins.iter().map(|p| p.name())
	}

	pub fn enable(&mut self, ctx: &mut GameContext) {
		for plugin in &mut self.plugins {
			// The listeners that the plugin adds belong to it in `/timings`.
			ctx.events.set_owner(Some(plugin.name()));
			plugin.on_enable(ctx);
			ctx.events.set_owner(None);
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
}
