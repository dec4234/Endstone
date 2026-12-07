//! Dialogs: screens with a title, text, inputs and buttons (Minecraft 1.21.6 and later). They
//! replace many uses of signs and anvils for text input.
//!
//! ```ignore
//! let dialog = Dialog::notice(
//! 	"Join the game",
//! 	Button::new("Join").on_click(|ctx, response| {
//! 		let name = response.text("name").unwrap_or_default().to_string();
//! 		if let Some(player) = ctx.players.get(response.player) {
//! 			player.send_message(format!("Hello, {name}"));
//! 		}
//! 	}),
//! )
//! .body("Type a team name.")
//! .input(Input::text("name", "Team name").max_length(16));
//! ctx.show_dialog(player, dialog);
//! ```
//!
//! A button with `on_click` sends the values of all inputs to the server. The handler runs once,
//! on the game loop. A new dialog, `GameContext::close_dialog` or a click on another button of
//! the dialog removes the handlers of the old dialog.
//!
//! The client sends a `minecraft:custom` click for each `on_click` button. Other plugins see it
//! as the `CustomClick` event.

use crate::game::GameContext;
use crate::player::PlayerId;
use crate::text::TextComponent;
use sandstone::protocol::game::player::interface::dialog as proto;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::collections::HashMap;
use std::fmt;

/// The code that runs when a player clicks a button.
pub type DialogHandler = Box<dyn FnOnce(&mut GameContext, DialogResponse) + Send>;

/// The click of a button with `on_click`: the player and the values of the inputs.
#[derive(Debug, Clone)]
pub struct DialogResponse {
	pub player: PlayerId,
	/// The values of the inputs, with the input keys. Text inputs and option inputs give strings,
	/// checkboxes give bytes (1 or 0) and sliders give floats.
	pub values: NbtCompound,
}

impl DialogResponse {
	/// The value of a text input or an option input.
	pub fn text(&self, key: &str) -> Option<&str> {
		match self.values.get(key)? {
			NbtTag::String(s) => Some(s),
			_ => None,
		}
	}

	/// The value of a checkbox.
	pub fn bool(&self, key: &str) -> Option<bool> {
		match self.values.get(key)? {
			NbtTag::Byte(b) => Some(*b != 0),
			NbtTag::String(s) => s.parse().ok(),
			_ => None,
		}
	}

	/// The value of a slider.
	pub fn number(&self, key: &str) -> Option<f32> {
		match self.values.get(key)? {
			NbtTag::Float(f) => Some(*f),
			NbtTag::Double(d) => Some(*d as f32),
			NbtTag::Int(i) => Some(*i as f32),
			NbtTag::String(s) => s.parse().ok(),
			_ => None,
		}
	}
}

/// A button action that the client does without the server.
#[derive(Debug, Clone, PartialEq)]
pub enum ButtonAction {
	/// Open a URL in the browser (the client asks the player first).
	OpenUrl(String),
	/// Run a command as the player, with no `/` at the start.
	RunCommand(String),
	/// Put a text in the chat input.
	SuggestCommand(String),
	CopyToClipboard(String),
}

enum Click {
	/// Close the dialog.
	None,
	Action(ButtonAction),
	Handler(DialogHandler),
}

/// A button of a dialog.
pub struct Button {
	label: TextComponent,
	tooltip: Option<TextComponent>,
	width: Option<i32>,
	click: Click,
}

impl fmt::Debug for Button {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Button").field("label", &self.label).finish_non_exhaustive()
	}
}

impl Button {
	/// A button that closes the dialog.
	pub fn new(label: impl Into<TextComponent>) -> Self {
		Self {
			label: label.into(),
			tooltip: None,
			width: None,
			click: Click::None,
		}
	}

	/// The text when the mouse is on the button.
	pub fn tooltip(mut self, tooltip: impl Into<TextComponent>) -> Self {
		self.tooltip = Some(tooltip.into());
		self
	}

	/// The width, from 1 to 1024 (150 by default).
	pub fn width(mut self, width: i32) -> Self {
		self.width = Some(width.clamp(1, 1024));
		self
	}

	/// Run `handler` on the server when the player clicks the button. It gets the values of the
	/// inputs.
	pub fn on_click(mut self, handler: impl FnOnce(&mut GameContext, DialogResponse) + Send + 'static) -> Self {
		self.click = Click::Handler(Box::new(handler));
		self
	}

	/// An action that the client does.
	pub fn action(mut self, action: ButtonAction) -> Self {
		self.click = Click::Action(action);
		self
	}

	fn build(self, handlers: &mut HashMap<String, DialogHandler>, prefix: &str) -> proto::ActionButton {
		let action = match self.click {
			Click::None => None,
			Click::Action(ButtonAction::OpenUrl(url)) => Some(proto::Action::OpenUrl(proto::OpenUrlAction {
				url,
			})),
			Click::Action(ButtonAction::RunCommand(command)) => Some(proto::Action::RunCommand(proto::RunCommandAction {
				command,
			})),
			Click::Action(ButtonAction::SuggestCommand(command)) => Some(proto::Action::SuggestCommand(proto::SuggestCommandAction {
				command,
			})),
			Click::Action(ButtonAction::CopyToClipboard(value)) => Some(proto::Action::CopyToClipboard(proto::CopyToClipboardAction {
				value,
			})),
			Click::Handler(handler) => {
				let id = format!("{prefix}/{}", handlers.len());
				handlers.insert(id.clone(), handler);
				Some(proto::Action::DynamicCustom(proto::DynamicCustomAction {
					additions: None,
					id,
				}))
			}
		};
		proto::ActionButton {
			label: self.label,
			tooltip: self.tooltip,
			width: self.width,
			action,
		}
	}
}

/// An input of a dialog. The key is the name of the value in `DialogResponse`.
#[derive(Debug, Clone, PartialEq)]
pub struct Input(proto::InputControl);

impl Input {
	/// A text box. The value is a string.
	pub fn text(key: impl Into<String>, label: impl Into<TextComponent>) -> Self {
		Self(proto::InputControl::Text(proto::TextInput {
			key: key.into(),
			label: label.into(),
			width: None,
			label_visible: None,
			initial: None,
			max_length: None,
			multiline: None,
		}))
	}

	/// A checkbox. The value is a byte (1 or 0); use `DialogResponse::bool`.
	pub fn checkbox(key: impl Into<String>, label: impl Into<TextComponent>) -> Self {
		Self(proto::InputControl::Boolean(proto::BooleanInput {
			key: key.into(),
			label: label.into(),
			initial: None,
			on_true: None,
			on_false: None,
		}))
	}

	/// A button that cycles through options: (value, text) pairs. The value is the string of
	/// the selected option. The first option is selected at first.
	pub fn options<V: Into<String>, T: Into<TextComponent>>(key: impl Into<String>, label: impl Into<TextComponent>, options: impl IntoIterator<Item = (V, T)>) -> Self {
		Self(proto::InputControl::SingleOption(proto::SingleOptionInput {
			key: key.into(),
			label: label.into(),
			label_visible: None,
			width: None,
			options: options
				.into_iter()
				.map(|(id, display)| proto::SingleOption {
					id: id.into(),
					display: Some(display.into()),
					initial: None,
				})
				.collect(),
		}))
	}

	/// A slider from `start` to `end`. The value is a float.
	pub fn slider(key: impl Into<String>, label: impl Into<TextComponent>, start: f32, end: f32) -> Self {
		Self(proto::InputControl::NumberRange(proto::NumberRangeInput {
			key: key.into(),
			label: label.into(),
			label_format: None,
			width: None,
			start,
			end,
			step: None,
			initial: None,
		}))
	}

	/// The width, from 1 to 1024 (200 by default). Checkboxes have no width.
	pub fn width(mut self, width: i32) -> Self {
		let width = Some(width.clamp(1, 1024));
		match &mut self.0 {
			proto::InputControl::Text(t) => t.width = width,
			proto::InputControl::SingleOption(o) => o.width = width,
			proto::InputControl::NumberRange(n) => n.width = width,
			proto::InputControl::Boolean(_) => {}
		}
		self
	}

	/// The text at the start (text box), or the value of the option that is selected at first.
	pub fn initial_text(mut self, value: impl Into<String>) -> Self {
		let value = value.into();
		match &mut self.0 {
			proto::InputControl::Text(t) => t.initial = Some(value),
			proto::InputControl::SingleOption(o) => {
				for option in &mut o.options {
					option.initial = (option.id == value).then_some(true);
				}
			}
			_ => {}
		}
		self
	}

	/// The value at the start of a checkbox.
	pub fn initial_bool(mut self, value: bool) -> Self {
		if let proto::InputControl::Boolean(b) = &mut self.0 {
			b.initial = Some(value);
		}
		self
	}

	/// The value at the start of a slider (the middle by default).
	pub fn initial_number(mut self, value: f32) -> Self {
		if let proto::InputControl::NumberRange(n) = &mut self.0 {
			n.initial = Some(value);
		}
		self
	}

	/// The step of a slider. With no step, all values are possible.
	pub fn step(mut self, step: f32) -> Self {
		if let proto::InputControl::NumberRange(n) = &mut self.0 {
			n.step = Some(step);
		}
		self
	}

	/// The maximum length of a text box (32 by default).
	pub fn max_length(mut self, length: i32) -> Self {
		if let proto::InputControl::Text(t) = &mut self.0 {
			t.max_length = Some(length.max(1));
		}
		self
	}

	/// Let a text box have more than one line. `height` is from 1 to 512.
	pub fn multiline(mut self, max_lines: Option<i32>, height: Option<i32>) -> Self {
		if let proto::InputControl::Text(t) = &mut self.0 {
			t.multiline = Some(proto::TextInputMultiline {
				max_lines,
				height: height.map(|h| h.clamp(1, 512)),
			});
		}
		self
	}

	/// Hide the label (text boxes and option inputs).
	pub fn hide_label(mut self) -> Self {
		match &mut self.0 {
			proto::InputControl::Text(t) => t.label_visible = Some(false),
			proto::InputControl::SingleOption(o) => o.label_visible = Some(false),
			_ => {}
		}
		self
	}
}

#[derive(Debug)]
enum Kind {
	Notice(Button),
	Confirmation { yes: Button, no: Button },
	MultiAction { buttons: Vec<Button>, columns: Option<i32>, exit: Option<Button> },
}

/// A dialog. Show it with `GameContext::show_dialog`.
#[derive(Debug)]
pub struct Dialog {
	title: TextComponent,
	body: Vec<TextComponent>,
	inputs: Vec<Input>,
	can_close_with_escape: bool,
	kind: Kind,
}

impl Dialog {
	fn with_kind(title: impl Into<TextComponent>, kind: Kind) -> Self {
		Self {
			title: title.into(),
			body: Vec::new(),
			inputs: Vec::new(),
			can_close_with_escape: true,
			kind,
		}
	}

	/// A dialog with one button.
	pub fn notice(title: impl Into<TextComponent>, button: Button) -> Self {
		Self::with_kind(title, Kind::Notice(button))
	}

	/// A dialog with two buttons. Escape does the `no` action.
	pub fn confirmation(title: impl Into<TextComponent>, yes: Button, no: Button) -> Self {
		Self::with_kind(
			title,
			Kind::Confirmation {
				yes,
				no,
			},
		)
	}

	/// A dialog with a grid of buttons (2 columns by default).
	pub fn multi_action(title: impl Into<TextComponent>, buttons: impl IntoIterator<Item = Button>) -> Self {
		Self::with_kind(
			title,
			Kind::MultiAction {
				buttons: buttons.into_iter().collect(),
				columns: None,
				exit: None,
			},
		)
	}

	/// Add a text below the title.
	pub fn body(mut self, text: impl Into<TextComponent>) -> Self {
		self.body.push(text.into());
		self
	}

	pub fn input(mut self, input: Input) -> Self {
		self.inputs.push(input);
		self
	}

	/// If false, Escape does not close the dialog (true by default).
	pub fn can_close_with_escape(mut self, can_close: bool) -> Self {
		self.can_close_with_escape = can_close;
		self
	}

	/// The number of columns of a multi action dialog.
	pub fn columns(mut self, n: i32) -> Self {
		if let Kind::MultiAction {
			columns,
			..
		} = &mut self.kind
		{
			*columns = Some(n.max(1));
		}
		self
	}

	/// The button at the bottom of a multi action dialog. Escape does its action.
	pub fn exit_button(mut self, button: Button) -> Self {
		if let Kind::MultiAction {
			exit,
			..
		} = &mut self.kind
		{
			*exit = Some(button);
		}
		self
	}

	/// The sandstone dialog and the handlers of its buttons. The custom click IDs start with
	/// `prefix`.
	pub(crate) fn build(self, prefix: &str) -> (proto::Dialog, HashMap<String, DialogHandler>) {
		let mut handlers = HashMap::new();
		let dialog_type = match self.kind {
			Kind::Notice(button) => proto::DialogType::Notice(proto::NoticeDialog {
				action: Some(button.build(&mut handlers, prefix)),
			}),
			Kind::Confirmation {
				yes,
				no,
			} => proto::DialogType::Confirmation(Box::new(proto::ConfirmationDialog {
				yes: yes.build(&mut handlers, prefix),
				no: no.build(&mut handlers, prefix),
			})),
			Kind::MultiAction {
				buttons,
				columns,
				exit,
			} => proto::DialogType::MultiAction(proto::MultiActionDialog {
				actions: buttons.into_iter().map(|b| b.build(&mut handlers, prefix)).collect(),
				columns,
				exit_action: exit.map(|b| b.build(&mut handlers, prefix)),
			}),
		};
		let body = (!self.body.is_empty()).then(|| {
			proto::DialogBody::Multiple(
				self.body
					.into_iter()
					.map(|contents| {
						proto::BodyElement::PlainMessage(proto::PlainMessageBody {
							contents,
							width: None,
						})
					})
					.collect(),
			)
		});
		let dialog = proto::Dialog {
			title: self.title,
			external_title: None,
			body,
			inputs: (!self.inputs.is_empty()).then(|| self.inputs.into_iter().map(|i| i.0).collect()),
			can_close_with_escape: Some(self.can_close_with_escape),
			pause: Some(false),
			after_action: None,
			dialog_type,
		};
		(dialog, handlers)
	}
}

/// The handlers of the dialog that a player has open.
#[derive(Default)]
pub(crate) struct OpenDialog {
	pub handlers: HashMap<String, DialogHandler>,
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn handler_buttons_get_custom_ids() {
		let dialog = Dialog::multi_action("T", [Button::new("A").on_click(|_, _| {}), Button::new("B"), Button::new("C").on_click(|_, _| {})])
			.exit_button(Button::new("Back").action(ButtonAction::RunCommand("spawn".into())))
			.input(Input::text("name", "Name"));
		let (dialog, handlers) = dialog.build("scaffolding:dialog/7");
		assert_eq!(handlers.len(), 2);
		assert!(handlers.contains_key("scaffolding:dialog/7/0") && handlers.contains_key("scaffolding:dialog/7/1"));
		let proto::DialogType::MultiAction(multi) = dialog.dialog_type else { panic!() };
		assert!(matches!(&multi.actions[1].action, None));
		assert!(matches!(&multi.actions[2].action, Some(proto::Action::DynamicCustom(a)) if a.id == "scaffolding:dialog/7/1"));
		assert_eq!(dialog.inputs.unwrap().len(), 1);
	}

	#[test]
	fn response_values() {
		let mut values = NbtCompound::new_no_name();
		values.add("name", "Red");
		values.add("ready", NbtTag::Byte(1));
		values.add("amount", NbtTag::Float(2.5));
		let response = DialogResponse {
			player: PlayerId::default(),
			values,
		};
		assert_eq!(response.text("name"), Some("Red"));
		assert_eq!(response.bool("ready"), Some(true));
		assert_eq!(response.number("amount"), Some(2.5));
		assert_eq!(response.text("missing"), None);
	}

	#[test]
	fn initial_option() {
		let input = Input::options("team", "Team", [("red", "Red"), ("blue", "Blue")]).initial_text("blue");
		let proto::InputControl::SingleOption(o) = input.0 else { panic!() };
		assert_eq!(o.options[0].initial, None);
		assert_eq!(o.options[1].initial, Some(true));
	}
}
