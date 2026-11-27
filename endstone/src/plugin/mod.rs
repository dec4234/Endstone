//! The plugin API. A plugin adds its listeners and tasks when the server starts, and can change
//! the game through `GameContext`.
//!
//! The core calls plugins only through `PluginManager`. This keeps one seam between the core and
//! all plugin types: compiled-in Rust plugins now, and script or WASM hosts later. Each future
//! host is one `Plugin` that loads and runs its own scripts.

pub mod builtin;
#[cfg(feature = "debug-scoreboard")]
pub mod debug_scoreboard;
pub mod manager;

#[cfg(feature = "debug-scoreboard")]
pub use debug_scoreboard::DebugScoreboardPlugin;
pub use manager::PluginManager;

use crate::game::GameContext;

/// A plugin. Its code runs in listeners (`ctx.events`) and tasks (`ctx.scheduler`) that it adds
/// in `on_enable`.
///
/// Listeners are closures that cannot borrow the plugin. Keep the state that listeners use in
/// the closure (move it in, or use an `Arc`), in `ctx.resources`, or in the attachments of a
/// player or an instance.
pub trait Plugin: Send {
	fn name(&self) -> &str;

	/// The server starts. Add instances (`ctx.instances.add`), listeners (`ctx.events`) and tasks
	/// (`ctx.scheduler`) here. A listener for `PlayerPreJoin` must select the instance of each new
	/// player.
	fn on_enable(&mut self, ctx: &mut GameContext);

	/// The server is stopping. The players are still in `ctx.players`.
	fn on_disable(&mut self, _ctx: &mut GameContext) {}
}
