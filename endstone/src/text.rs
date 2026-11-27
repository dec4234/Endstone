//! The text API: messages with color, style, click actions and hover text.
//!
//! ```ignore
//! let text = Text::new("Click here")
//!     .color(Color::Gold)
//!     .bold()
//!     .click(ClickAction::RunCommand("/list".into()))
//!     .hover("Show the online players")
//!     .append(Text::new(" to see the players").color(Color::Gray));
//! player.send_message(text);
//! ```
//!
//! A child (`append`) gets the style of its parent, unless the child sets its own value.
//!
//! Click actions work in the chat (and `ChangePage` in books). Hover text shows as a tooltip; a
//! click or a hover inside a hover tooltip does nothing (a client rule).

use sandstone::protocol_types::datatypes::chat::{ClickEvent, ComponentType, HoverEvent, TextComponent, TranslatableContent};
use std::fmt::{Display, Formatter};
use uuid::Uuid;

/// A text color: one of the 16 named colors, or an RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
	Black,
	DarkBlue,
	DarkGreen,
	DarkAqua,
	DarkRed,
	DarkPurple,
	Gold,
	Gray,
	DarkGray,
	Blue,
	Green,
	Aqua,
	Red,
	LightPurple,
	Yellow,
	White,
	Rgb(u8, u8, u8),
}

impl Color {
	/// The name in the text component format, for example `dark_red` or `#FF8800`.
	pub fn protocol_name(&self) -> String {
		let name = match self {
			Color::Black => "black",
			Color::DarkBlue => "dark_blue",
			Color::DarkGreen => "dark_green",
			Color::DarkAqua => "dark_aqua",
			Color::DarkRed => "dark_red",
			Color::DarkPurple => "dark_purple",
			Color::Gold => "gold",
			Color::Gray => "gray",
			Color::DarkGray => "dark_gray",
			Color::Blue => "blue",
			Color::Green => "green",
			Color::Aqua => "aqua",
			Color::Red => "red",
			Color::LightPurple => "light_purple",
			Color::Yellow => "yellow",
			Color::White => "white",
			Color::Rgb(r, g, b) => return format!("#{r:02X}{g:02X}{b:02X}"),
		};
		name.to_string()
	}
}

/// What happens when a player clicks the text in the chat.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClickAction {
	/// Ask the player to open a URL (`http` or `https`).
	OpenUrl(String),
	/// Run a command as the player. Include the `/`.
	RunCommand(String),
	/// Put the text in the chat input of the player.
	SuggestCommand(String),
	CopyToClipboard(String),
	/// Go to a page of a book (1 or more). Works only in books.
	ChangePage(u32),
	/// Open a dialog by its registry id, for example `minecraft:server_links`.
	ShowDialog(String),
}

impl ClickAction {
	fn to_event(&self) -> ClickEvent {
		match self {
			ClickAction::OpenUrl(url) => ClickEvent::open_url(url.clone()),
			ClickAction::RunCommand(command) => ClickEvent::run_command(command.clone()),
			ClickAction::SuggestCommand(command) => ClickEvent::suggest_command(command.clone()),
			ClickAction::CopyToClipboard(value) => ClickEvent::copy_to_clipboard(value.clone()),
			ClickAction::ChangePage(page) => ClickEvent::change_page(i32::try_from(*page).unwrap_or(i32::MAX)),
			ClickAction::ShowDialog(id) => ClickEvent::show_dialog_id(id.clone()),
		}
	}
}

/// What the client shows when a player puts the mouse on the text.
#[derive(Debug, Clone, PartialEq)]
pub enum HoverAction {
	/// A tooltip with text.
	Text(Box<Text>),
	/// The tooltip of an item, for example `minecraft:diamond_sword`, with no data components.
	Item { id: String, count: i32 },
	/// The type, UUID and name of an entity. The type is an id, for example `minecraft:pig`.
	Entity { id: String, uuid: Uuid, name: Option<Box<Text>> },
}

impl HoverAction {
	fn to_event(&self) -> HoverEvent {
		match self {
			HoverAction::Text(text) => HoverEvent::show_text_component(text.to_component()),
			HoverAction::Item {
				id,
				count,
			} => HoverEvent::show_item(id.clone(), *count),
			HoverAction::Entity {
				id,
				uuid,
				name,
			} => HoverEvent::show_entity(id.clone(), *uuid, name.as_ref().map(|n| n.to_component())),
		}
	}
}

/// The content of a text: literal text, or a translation key that the client fills in.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
	Literal(String),
	/// A key from the language file of the client, for example `chat.type.text`. Each `%s` in the
	/// translation is replaced with the next argument.
	Translate {
		key: String,
		args: Vec<Text>,
	},
}

impl Default for Content {
	fn default() -> Self {
		Content::Literal(String::new())
	}
}

/// The style of a text. `None` means "the same as the parent".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Style {
	pub color: Option<Color>,
	pub bold: Option<bool>,
	pub italic: Option<bool>,
	pub underlined: Option<bool>,
	pub strikethrough: Option<bool>,
	pub obfuscated: Option<bool>,
	pub click: Option<ClickAction>,
	pub hover: Option<HoverAction>,
	/// Text that the client puts in the chat input when the player shift-clicks the text.
	pub insertion: Option<String>,
}

/// A message with style. Make it with `Text::new`, then add style with the builder methods.
/// `&str` and `String` change into `Text` with no style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Text {
	pub content: Content,
	pub style: Style,
	pub children: Vec<Text>,
}

impl Text {
	/// Literal text with no style.
	pub fn new(text: impl Into<String>) -> Self {
		Self {
			content: Content::Literal(text.into()),
			..Default::default()
		}
	}

	/// An empty text. Use it as a parent for children with different styles.
	pub fn empty() -> Self {
		Self::default()
	}

	/// A translated text. See `Content::Translate`.
	pub fn translate(key: impl Into<String>, args: impl IntoIterator<Item = Text>) -> Self {
		Self {
			content: Content::Translate {
				key: key.into(),
				args: args.into_iter().collect(),
			},
			..Default::default()
		}
	}

	pub fn color(mut self, color: Color) -> Self {
		self.style.color = Some(color);
		self
	}

	pub fn bold(mut self) -> Self {
		self.style.bold = Some(true);
		self
	}

	pub fn italic(mut self) -> Self {
		self.style.italic = Some(true);
		self
	}

	pub fn underlined(mut self) -> Self {
		self.style.underlined = Some(true);
		self
	}

	pub fn strikethrough(mut self) -> Self {
		self.style.strikethrough = Some(true);
		self
	}

	pub fn obfuscated(mut self) -> Self {
		self.style.obfuscated = Some(true);
		self
	}

	pub fn click(mut self, action: ClickAction) -> Self {
		self.style.click = Some(action);
		self
	}

	/// Show `text` in a tooltip when the player puts the mouse on this text.
	pub fn hover(self, text: impl Into<Text>) -> Self {
		self.hover_action(HoverAction::Text(Box::new(text.into())))
	}

	/// Show an item or an entity in a tooltip. For text, `hover` is shorter.
	pub fn hover_action(mut self, action: HoverAction) -> Self {
		self.style.hover = Some(action);
		self
	}

	pub fn insertion(mut self, text: impl Into<String>) -> Self {
		self.style.insertion = Some(text.into());
		self
	}

	/// Add a child after this text. The child gets the style of this text, unless it sets its
	/// own value.
	pub fn append(mut self, child: impl Into<Text>) -> Self {
		self.children.push(child.into());
		self
	}

	/// The text with no style, for logs and the console. A translated text shows its key and
	/// arguments, because the server has no language files.
	pub fn to_plain(&self) -> String {
		let mut out = String::new();
		self.write_plain(&mut out);
		out
	}

	fn write_plain(&self, out: &mut String) {
		match &self.content {
			Content::Literal(text) => out.push_str(text),
			// The vanilla chat formats, so that the console shows chat in the usual form.
			Content::Translate {
				key,
				args,
			} if key == "chat.type.text" && args.len() == 2 => {
				out.push('<');
				args[0].write_plain(out);
				out.push_str("> ");
				args[1].write_plain(out);
			}
			Content::Translate {
				key,
				args,
			} => {
				out.push_str(key);
				for (i, arg) in args.iter().enumerate() {
					out.push_str(if i == 0 {
						" ["
					} else {
						", "
					});
					arg.write_plain(out);
					if i + 1 == args.len() {
						out.push(']');
					}
				}
			}
		}
		for child in &self.children {
			child.write_plain(out);
		}
	}

	/// The sandstone text component that packets use.
	pub fn to_component(&self) -> TextComponent {
		let content = match &self.content {
			Content::Literal(text) => ComponentType::Text {
				text: text.clone(),
			},
			Content::Translate {
				key,
				args,
			} => ComponentType::Translatable(Box::new(TranslatableContent {
				translate: key.clone(),
				fallback: None,
				with: (!args.is_empty()).then(|| args.iter().map(Text::to_component).collect()),
			})),
		};
		let mut component = TextComponent::from_content(content);
		let style = &self.style;
		component.color = style.color.map(|c| c.protocol_name());
		component.bold = style.bold;
		component.italic = style.italic;
		component.underlined = style.underlined;
		component.strikethrough = style.strikethrough;
		component.obfuscated = style.obfuscated;
		component.insertion = style.insertion.clone();
		if let Some(click) = &style.click {
			component.set_click_event(click.to_event());
		}
		if let Some(hover) = &style.hover {
			component.set_hover_event(hover.to_event());
		}
		if !self.children.is_empty() {
			component.set_extra(self.children.iter().map(Text::to_component).collect());
		}
		component
	}
}

impl From<&str> for Text {
	fn from(text: &str) -> Self {
		Text::new(text)
	}
}

impl From<String> for Text {
	fn from(text: String) -> Self {
		Text::new(text)
	}
}

impl From<&String> for Text {
	fn from(text: &String) -> Self {
		Text::new(text.clone())
	}
}

impl From<Text> for TextComponent {
	fn from(text: Text) -> Self {
		text.to_component()
	}
}

impl Display for Text {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.to_plain())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn plain_text_is_plain_component() {
		assert!(Text::new("hi").to_component().is_plain());
	}

	#[test]
	fn style_goes_to_the_component() {
		let c = Text::new("a")
			.color(Color::Rgb(255, 136, 0))
			.bold()
			.insertion("x")
			.append(Text::new("b").color(Color::Red))
			.to_component();
		assert_eq!(c.color.as_deref(), Some("#FF8800"));
		assert_eq!(c.bold, Some(true));
		assert_eq!(c.italic, None);
		assert_eq!(c.insertion.as_deref(), Some("x"));
		let extra = c.extra.unwrap();
		assert_eq!(extra[0].color.as_deref(), Some("red"));
	}

	#[test]
	fn click_and_hover_go_to_the_component() {
		let c = Text::new("a").click(ClickAction::RunCommand("/list".into())).hover(Text::new("tip").color(Color::Gold)).to_component();
		assert_eq!(c.click_event.as_deref(), Some(&ClickEvent::run_command("/list")));
		let Some(HoverEvent::ShowText {
			value,
		}) = c.hover_event.as_deref()
		else {
			panic!("expected a text hover, got {:?}", c.hover_event)
		};
		assert_eq!(value.color.as_deref(), Some("gold"));

		let uuid = Uuid::from_u128(7);
		let c = Text::new("b")
			.click(ClickAction::ChangePage(u32::MAX))
			.hover_action(HoverAction::Entity {
				id: "minecraft:pig".into(),
				uuid,
				name: Some(Box::new(Text::new("Bob"))),
			})
			.to_component();
		assert_eq!(c.click_event.as_deref(), Some(&ClickEvent::change_page(i32::MAX)));
		assert_eq!(c.hover_event.as_deref(), Some(&HoverEvent::show_entity("minecraft:pig", uuid, Some(TextComponent::new("Bob")))));
		assert!(!c.is_plain());
	}

	#[test]
	fn plain_text_of_children_and_chat() {
		let t = Text::new("a").append(Text::new("b").bold()).append("c");
		assert_eq!(t.to_plain(), "abc");
		let chat = Text::translate("chat.type.text", [Text::new("Steve"), Text::new("hello")]);
		assert_eq!(chat.to_plain(), "<Steve> hello");
		assert_eq!(Text::translate("x.y", [Text::new("1"), Text::new("2")]).to_plain(), "x.y [1, 2]");
	}
}
