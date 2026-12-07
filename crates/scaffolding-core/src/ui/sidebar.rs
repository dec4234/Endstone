//! Sidebars: the scoreboard at the right side of the screen.
//!
//! Each player has its own sidebars, with a key for each. The client shows one sidebar: the
//! sidebar with the highest priority. If two sidebars have the same priority, the client shows the
//! sidebar that was set last. This lets two plugins (for example a minigame and the debug
//! scoreboard) each keep a sidebar.
//!
//! ```ignore
//! let player = ctx.players.get_mut(id).unwrap();
//! player.sidebars_mut().set("game", Sidebar::new("My Game").line("Kills: 0"));
//! // Later, change one line. Only that line goes to the client.
//! player.sidebars_mut().get_mut("game").unwrap().set_line(0, "Kills: 1");
//! ```

use crate::text::TextComponent;
use sandstone::protocol::packets::packet_parts::scoreboard::{ObjectiveNumberFormat, ObjectiveType, UpdateScoreFormat};
use sandstone::protocol::packets::{DisplayObjectivePacket, Packet, ResetScorePacket, UpdateObjectivesPacket, UpdateScorePacket};
use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The display slot of the sidebar in Display Objective.
pub(crate) const SIDEBAR_SLOT: i32 = 1;
/// The client shows at most this number of lines.
pub const MAX_LINES: usize = 15;

/// One line of a sidebar: a text at the left, and an optional value at the right.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarLine {
	pub text: TextComponent,
	/// The text at the right side, in place of the score number. `None` shows nothing.
	pub value: Option<TextComponent>,
}

impl SidebarLine {
	pub fn new(text: impl Into<TextComponent>) -> Self {
		Self {
			text: text.into(),
			value: None,
		}
	}

	/// A line with a text at the right side.
	pub fn with_value(text: impl Into<TextComponent>, value: impl Into<TextComponent>) -> Self {
		Self {
			text: text.into(),
			value: Some(value.into()),
		}
	}
}

impl From<TextComponent> for SidebarLine {
	fn from(text: TextComponent) -> Self {
		Self::new(text)
	}
}

impl From<&str> for SidebarLine {
	fn from(text: &str) -> Self {
		Self::new(text)
	}
}

impl From<String> for SidebarLine {
	fn from(text: String) -> Self {
		Self::new(text)
	}
}

/// A sidebar: a title and lines, from the top. The client shows at most 15 lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Sidebar {
	title: TextComponent,
	lines: Vec<SidebarLine>,
	priority: i32,
}

impl Sidebar {
	pub fn new(title: impl Into<TextComponent>) -> Self {
		Self {
			title: title.into(),
			lines: Vec::new(),
			priority: 0,
		}
	}

	/// Add a line at the bottom.
	pub fn line(mut self, line: impl Into<SidebarLine>) -> Self {
		self.lines.push(line.into());
		self
	}

	/// Set all lines, from the top.
	pub fn lines<L: Into<SidebarLine>>(mut self, lines: impl IntoIterator<Item = L>) -> Self {
		self.set_lines(lines);
		self
	}

	/// The client shows the sidebar with the highest priority (0 by default).
	pub fn priority(mut self, priority: i32) -> Self {
		self.priority = priority;
		self
	}

	pub fn title(&self) -> &TextComponent {
		&self.title
	}

	pub fn set_title(&mut self, title: impl Into<TextComponent>) {
		self.title = title.into();
	}

	pub fn get_priority(&self) -> i32 {
		self.priority
	}

	pub fn set_priority(&mut self, priority: i32) {
		self.priority = priority;
	}

	pub fn get_lines(&self) -> &[SidebarLine] {
		&self.lines
	}

	/// Replace all lines. Only the lines that are different go to the client.
	pub fn set_lines<L: Into<SidebarLine>>(&mut self, lines: impl IntoIterator<Item = L>) {
		self.lines.clear();
		self.lines.extend(lines.into_iter().map(Into::into));
	}

	/// Set one line (0 is the top). If `index` is after the last line, empty lines fill the gap.
	pub fn set_line(&mut self, index: usize, line: impl Into<SidebarLine>) {
		if index >= self.lines.len() {
			self.lines.resize_with(index + 1, || SidebarLine::new(""));
		}
		self.lines[index] = line.into();
	}

	/// Remove the lines from `len` to the end.
	pub fn truncate(&mut self, len: usize) {
		self.lines.truncate(len);
	}
}

/// What the client has of one sidebar.
#[derive(Debug)]
struct Sent {
	title: TextComponent,
	lines: Vec<SidebarLine>,
}

#[derive(Debug)]
struct Entry {
	key: String,
	sidebar: Sidebar,
	/// The objective name on the client.
	objective: String,
	/// The value of `Sidebars::next_order` when the sidebar was set. A higher value wins over
	/// a sidebar with the same priority.
	order: u64,
	sent: Option<Sent>,
}

/// The sidebars of one player. Get it with `Player::sidebars_mut`.
#[derive(Debug, Default)]
pub struct Sidebars {
	entries: Vec<Entry>,
	/// The objectives that the client has and must remove.
	removed: Vec<String>,
	/// The objective in the sidebar slot of the client.
	displayed: Option<String>,
	next_objective: u64,
	next_order: u64,
	dirty: bool,
}

impl Sidebars {
	/// Add a sidebar, or replace the sidebar with the same key.
	pub fn set(&mut self, key: impl Into<String>, sidebar: Sidebar) {
		let key = key.into();
		self.dirty = true;
		self.next_order += 1;
		let order = self.next_order;
		if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
			entry.sidebar = sidebar;
			entry.order = order;
			return;
		}
		self.next_objective += 1;
		self.entries.push(Entry {
			key,
			sidebar,
			objective: format!("scaffolding_sidebar_{}", self.next_objective),
			order,
			sent: None,
		});
	}

	pub fn get(&self, key: &str) -> Option<&Sidebar> {
		self.entries.iter().find(|e| e.key == key).map(|e| &e.sidebar)
	}

	/// Change a sidebar. The client gets the changes at the end of the tick.
	pub fn get_mut(&mut self, key: &str) -> Option<&mut Sidebar> {
		let entry = self.entries.iter_mut().find(|e| e.key == key)?;
		self.dirty = true;
		Some(&mut entry.sidebar)
	}

	/// Remove a sidebar. The client shows the sidebar with the next highest priority.
	pub fn remove(&mut self, key: &str) -> Option<Sidebar> {
		let index = self.entries.iter().position(|e| e.key == key)?;
		let entry = self.entries.remove(index);
		self.dirty = true;
		if entry.sent.is_some() {
			self.removed.push(entry.objective);
		}
		Some(entry.sidebar)
	}

	pub fn contains(&self, key: &str) -> bool {
		self.entries.iter().any(|e| e.key == key)
	}

	/// The key of the sidebar that the client shows (or will show at the end of the tick).
	pub fn shown(&self) -> Option<&str> {
		self.top().map(|e| e.key.as_str())
	}

	/// Move a sidebar in front of the other sidebars with the same priority.
	pub fn bring_to_front(&mut self, key: &str) {
		self.next_order += 1;
		let order = self.next_order;
		if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
			entry.order = order;
			self.dirty = true;
		}
	}

	fn top(&self) -> Option<&Entry> {
		self.entries.iter().max_by_key(|e| (e.sidebar.priority, e.order))
	}

	/// The packets that make the client show the current sidebars. Only the lines that changed
	/// are in the packets.
	pub(crate) fn sync(&mut self) -> Vec<Packet> {
		let mut out = Vec::new();
		if !self.dirty {
			return out;
		}
		self.dirty = false;
		for objective in self.removed.drain(..) {
			if self.displayed.as_ref() == Some(&objective) {
				self.displayed = None;
			}
			out.push(UpdateObjectivesPacket::new(objective, 1, None, None, None, None).into());
		}
		for entry in &mut self.entries {
			sync_entry(entry, &mut out);
		}
		let top = self.top().map(|e| e.objective.clone());
		if top != self.displayed {
			out.push(DisplayObjectivePacket::new(VarInt(SIDEBAR_SLOT), top.clone().unwrap_or_default()).into());
			self.displayed = top;
		}
		out
	}
}

fn sync_entry(entry: &mut Entry, out: &mut Vec<Packet>) {
	let sidebar = &entry.sidebar;
	let objective = &entry.objective;
	let sent = match &mut entry.sent {
		Some(sent) => {
			if sent.title != sidebar.title {
				out.push(objective_packet(objective, 2, &sidebar.title));
				sent.title = sidebar.title.clone();
			}
			sent
		}
		None => {
			out.push(objective_packet(objective, 0, &sidebar.title));
			entry.sent.insert(Sent {
				title: sidebar.title.clone(),
				lines: Vec::new(),
			})
		}
	};
	for (i, line) in sidebar.lines.iter().enumerate() {
		if sent.lines.get(i) == Some(line) {
			continue;
		}
		let format = match &line.value {
			Some(value) => UpdateScoreFormat::Fixed(value.clone()),
			None => UpdateScoreFormat::Blank,
		};
		// The client sorts the lines by score, the highest at the top. A fixed score for each
		// line index means that a new line does not change the scores of the other lines.
		out.push(
			UpdateScorePacket::new(
				holder(i),
				objective.clone(),
				VarInt(-(i as i32)),
				PrefixedOptional::new(Some(line.text.clone())),
				PrefixedOptional::new(Some(format)),
			)
			.into(),
		);
	}
	for i in sidebar.lines.len()..sent.lines.len() {
		out.push(ResetScorePacket::new(holder(i), PrefixedOptional::new(Some(objective.clone()))).into());
	}
	sent.lines.clone_from(&sidebar.lines);
}

fn objective_packet(objective: &str, mode: i8, title: &TextComponent) -> Packet {
	UpdateObjectivesPacket::new(
		objective.to_string(),
		mode,
		Some(title.clone()),
		Some(ObjectiveType::Integer),
		Some(true),
		Some(ObjectiveNumberFormat::Blank),
	)
	.into()
}

/// The score holder of a line. `-` is not allowed in player names, so a holder is never a
/// player. (The client hides holders that start with `#`.)
fn holder(index: usize) -> String {
	format!("-line{index}")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn scores(packets: &[Packet]) -> Vec<(String, i32)> {
		packets
			.iter()
			.filter_map(|p| match p {
				Packet::UpdateScore(p) => Some((p.entity_name.clone(), p.value.0)),
				_ => None,
			})
			.collect()
	}

	#[test]
	fn first_sync_makes_and_shows_the_objective() {
		let mut s = Sidebars::default();
		s.set("game", Sidebar::new("Title").line("a").line("b"));
		let out = s.sync();
		assert!(matches!(&out[0], Packet::UpdateObjectives(p) if p.mode == 0));
		assert_eq!(scores(&out), vec![("-line0".into(), 0), ("-line1".into(), -1)]);
		assert!(matches!(out.last(), Some(Packet::DisplayObjective(p)) if p.position.0 == SIDEBAR_SLOT));
		assert!(s.sync().is_empty(), "no change, no packets");
	}

	#[test]
	fn only_changed_lines_are_sent() {
		let mut s = Sidebars::default();
		s.set("game", Sidebar::new("Title").lines(["a", "b", "c"]));
		s.sync();
		s.get_mut("game").unwrap().set_lines(["a", "x", "c"]);
		let out = s.sync();
		assert_eq!(out.len(), 1);
		assert_eq!(scores(&out), vec![("-line1".into(), -1)]);

		s.get_mut("game").unwrap().truncate(1);
		let out = s.sync();
		assert_eq!(out.len(), 2);
		assert!(out.iter().all(|p| matches!(p, Packet::ResetScore(_))));

		s.get_mut("game").unwrap().set_title("New");
		let out = s.sync();
		assert!(matches!(&out[..], [Packet::UpdateObjectives(p)] if p.mode == 2));
	}

	#[test]
	fn highest_priority_is_shown() {
		let mut s = Sidebars::default();
		s.set("debug", Sidebar::new("Debug").priority(-10));
		s.sync();
		assert_eq!(s.shown(), Some("debug"));
		s.set("game", Sidebar::new("Game"));
		let out = s.sync();
		assert_eq!(s.shown(), Some("game"));
		assert!(matches!(out.last(), Some(Packet::DisplayObjective(p)) if p.score_name == "scaffolding_sidebar_2"));

		// Removing the shown sidebar shows the next one.
		s.remove("game");
		let out = s.sync();
		assert!(matches!(&out[0], Packet::UpdateObjectives(p) if p.mode == 1));
		assert!(matches!(out.last(), Some(Packet::DisplayObjective(p)) if p.score_name == "scaffolding_sidebar_1"));

		// The client clears the slot when it removes the shown objective.
		s.remove("debug");
		let out = s.sync();
		assert!(matches!(&out[..], [Packet::UpdateObjectives(p)] if p.mode == 1));
		assert_eq!(s.shown(), None);
	}

	#[test]
	fn same_priority_last_set_wins() {
		let mut s = Sidebars::default();
		s.set("a", Sidebar::new("A"));
		s.set("b", Sidebar::new("B"));
		assert_eq!(s.shown(), Some("b"));
		s.bring_to_front("a");
		assert_eq!(s.shown(), Some("a"));
	}

	#[test]
	fn line_values_use_a_fixed_number_format() {
		let mut s = Sidebars::default();
		s.set("game", Sidebar::new("T").line(SidebarLine::with_value("Kills", "3")));
		let out = s.sync();
		let format = out
			.iter()
			.find_map(|p| match p {
				Packet::UpdateScore(p) => p.number_format.value().cloned(),
				_ => None,
			})
			.unwrap();
		assert_eq!(format, UpdateScoreFormat::Fixed(TextComponent::new("3")));
	}
}
