//! The player UI: the things that a server shows on the screen of a player, other than the world.
//!
//! - Sidebars (`Player::sidebars_mut`): the scoreboard at the right side of the screen. Each
//!   player has its own sidebars. Only the lines that changed go to the client, so a sidebar can
//!   change each tick with no flicker.
//! - Objectives (`ctx.scoreboard`): the scores in the tab list and below the names.
//! - Teams (`ctx.teams`): name colors, prefixes, suffixes, collision and friendly fire.
//! - Boss bars (`ctx.boss_bars`): bars at the top of the screen, for a set of players.
//! - Titles (`Player::show_title`) and the action bar (`Player::send_action_bar`).
//! - The tab list: the header and the footer (`Player::set_tab_list`), the order and the
//!   latency icon of each player, and custom entries (`ctx.tab_list`).
//! - Sounds (`Sound`) and particles (`ParticleEffect`).
//! - Dialogs (`Dialog`, `GameContext::show_dialog`): screens with text, buttons and inputs.
//! - Maps (`ctx.maps`): the pictures of filled map items, for example custom images. With the
//!   `images` feature, `MapPicture` makes maps from an image file, image bytes or a URL.
//!
//! The display entities (text, block and item displays) for holograms are in
//! `entity::display`.
//!
//! Changes to the sidebars, the objectives, the teams, the boss bars, the custom tab list
//! entries and the maps go to the clients at the end of the tick. Titles, sounds, particles and dialogs go to
//! the client at once.

pub mod bossbar;
pub mod dialog;
pub mod map;
pub mod particle;
#[cfg(feature = "images")]
pub mod picture;
pub mod scoreboard;
pub mod sidebar;
pub mod sound;
pub mod tablist;
pub mod team;
pub mod title;

pub use bossbar::{BossBar, BossBarColor, BossBarId, BossBarStyle, BossBars};
pub use dialog::{Button, ButtonAction, Dialog, DialogResponse, Input};
pub use map::{Dither, MapCanvas, MapColor, MapData, MapIcon, MapIconType, MapId, MapImageError, MapShade, Maps};
pub use particle::{Particle, ParticleEffect};
#[cfg(feature = "images")]
pub use picture::{MAX_PICTURE_SIDE, MapPicture, PictureError};
pub use scoreboard::{DisplaySlot, NumberFormat, Objective, RenderType, Score, Scoreboard};
pub use sidebar::{Sidebar, SidebarLine, Sidebars};
pub use sound::{Sound, SoundCategory};
pub use tablist::{TabEntry, TabEntryId, TabList};
pub use team::{CollisionRule, NameTagVisibility, Team, Teams};
pub use title::{Title, TitleTimes};
