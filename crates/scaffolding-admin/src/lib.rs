//! Operator commands for Scaffolding that vanilla does not have.
//!
//! `AdminPlugin` adds:
//!
//! | Command | Level | What it does |
//! |---|---|---|
//! | `/broadcast <message>` | 2 | Send an announcement to all players. |
//! | `/tempban <targets> <duration> [<reason>]` | 3 | Ban for a time, for example `30m`, `12h`, `7d`, `1d12h`. |
//!
//! The vanilla commands (`/gamemode`, `/tp`, `/say`, `/ban`, `/ban-ip`, `/pardon`, `/pardon-ip`,
//! `/banlist`, `/op`, `/deop` and `/whitelist`) are in `VanillaCommandsPlugin` of
//! `scaffolding-vanilla`. `/tempban` adds to the ban list of that plugin, so enable both:
//!
//! ```ignore
//! Server::builder(config).plugin(VanillaCommandsPlugin::new()).plugin(AdminPlugin::new()).build().run().await
//! ```

mod commands;

pub use commands::parse_duration;

use scaffolding_core::{GameContext, Plugin};

/// The commands that vanilla does not have. See the crate docs.
#[derive(Default)]
pub struct AdminPlugin;

impl AdminPlugin {
	pub fn new() -> Self {
		Self
	}
}

impl Plugin for AdminPlugin {
	fn name(&self) -> &str {
		"admin"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		commands::register(ctx);
	}
}
