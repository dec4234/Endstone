//! Vanilla commands registered by `VanillaPlugin`. Other plugins can opt in with `register`.

mod gamemode;
#[cfg(feature = "world-generation")]
mod locate;
mod teleport;

#[cfg(feature = "world-generation")]
pub use locate::locate_command;
pub use teleport::teleport_command;

use scaffolding_core::command::Commands;

/// Register `/tp`, `/gamemode` and `/locate` with permission level 2. `/locate` needs the
/// `world-generation` feature.
pub fn register(commands: &mut Commands) {
	teleport::register(commands);
	gamemode::register(commands);
	#[cfg(feature = "world-generation")]
	commands.register(locate_command().permission(2));
}
