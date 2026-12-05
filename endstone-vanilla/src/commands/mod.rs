//! Vanilla commands registered by `VanillaPlugin`. Other plugins can opt in with `register`.

mod gamemode;
mod locate;
mod teleport;

pub use locate::locate_command;
pub use teleport::teleport_command;

use endstone::command::Commands;

/// Register `/tp`, `/gamemode` and `/locate` with permission level 2.
pub fn register(commands: &mut Commands) {
	teleport::register(commands);
	gamemode::register(commands);
	commands.register(locate_command().permission(2));
}
