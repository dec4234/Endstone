//! The text API. Scaffolding uses the sandstone `TextComponent` for all text.
//!
//! ```ignore
//! let text = TextComponent::new("Click here")
//!     .color(TextColor::Gold)
//!     .bold(true)
//!     .click(ClickEvent::run_command("/list"))
//!     .hover("Show the online players")
//!     .append(TextComponent::new(" to see the players").color(TextColor::Gray));
//! player.send_message(text);
//! ```
//!
//! A child (`append`) gets the style of its parent, unless the child sets its own value.
//!
//! Click events work in the chat (and `change_page` in books). Hover text shows as a tooltip; a
//! click or a hover inside a hover tooltip does nothing (a client rule).

pub use sandstone::protocol_types::datatypes::chat::{ClickEvent, HoverEvent, TextColor, TextComponent};
