//! Objectives: scores that all players see, in the tab list or below the names of players.
//!
//! For the sidebar, use `Player::sidebars_mut` (each player has its own sidebar).
//!
//! ```ignore
//! ctx.scoreboard.add("kills", Objective::new("Kills"));
//! ctx.scoreboard.set_display(DisplaySlot::List, Some("kills"));
//! ctx.scoreboard.get_mut("kills").unwrap().add_score("Steve", 1);
//! ```
//!
//! A score holder is a player name, or another text (the client shows a score of a player name
//! next to that player).

use crate::text::{TextColor, TextComponent};
use sandstone::protocol::packets::packet_parts::scoreboard::{ObjectiveNumberFormat, ObjectiveType, UpdateScoreFormat};
use sandstone::protocol::packets::{DisplayObjectivePacket, Packet, ResetScorePacket, UpdateObjectivesPacket, UpdateScorePacket};
use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use sandstone::protocol_types::datatypes::nbt::NbtCompound;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::BTreeMap;

/// Where the client shows an objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplaySlot {
	/// The tab list, at the right of each player name.
	List,
	/// Below the name tag of each player.
	BelowName,
}

impl DisplaySlot {
	fn protocol_id(self) -> i32 {
		match self {
			Self::List => 0,
			Self::BelowName => 2,
		}
	}

	fn index(self) -> usize {
		match self {
			Self::List => 0,
			Self::BelowName => 1,
		}
	}

	const ALL: [DisplaySlot; 2] = [DisplaySlot::List, DisplaySlot::BelowName];
}

/// How the tab list shows the scores of an objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderType {
	#[default]
	Integer,
	Hearts,
}

/// How the client shows a score value.
#[derive(Debug, Clone, PartialEq)]
pub enum NumberFormat {
	/// No number.
	Blank,
	/// A text in place of the number.
	Fixed(TextComponent),
	/// The number, in a color.
	Styled(TextColor),
}

impl NumberFormat {
	fn style(color: &TextColor) -> NbtCompound {
		let mut style = NbtCompound::new_no_name();
		style.add("color", color.protocol_name());
		style
	}

	pub(crate) fn objective_format(&self) -> ObjectiveNumberFormat {
		match self {
			Self::Blank => ObjectiveNumberFormat::Blank,
			Self::Fixed(text) => ObjectiveNumberFormat::Fixed(text.clone()),
			Self::Styled(color) => ObjectiveNumberFormat::Styled(Self::style(color)),
		}
	}

	pub(crate) fn score_format(&self) -> UpdateScoreFormat {
		match self {
			Self::Blank => UpdateScoreFormat::Blank,
			Self::Fixed(text) => UpdateScoreFormat::Fixed(text.clone()),
			Self::Styled(color) => UpdateScoreFormat::Styled(Self::style(color)),
		}
	}
}

/// The score of one holder.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Score {
	pub value: i32,
	/// The name that the client shows in place of the holder name.
	pub display: Option<TextComponent>,
	/// The format of this score. `None` uses the format of the objective.
	pub format: Option<NumberFormat>,
}

/// An objective: a title and the scores of the holders.
#[derive(Debug, Clone, PartialEq)]
pub struct Objective {
	title: TextComponent,
	render: RenderType,
	format: Option<NumberFormat>,
	scores: BTreeMap<String, Score>,
}

impl Objective {
	pub fn new(title: impl Into<TextComponent>) -> Self {
		Self {
			title: title.into(),
			render: RenderType::Integer,
			format: None,
			scores: BTreeMap::new(),
		}
	}

	pub fn render_type(mut self, render: RenderType) -> Self {
		self.render = render;
		self
	}

	/// The format of all scores that have no format of their own.
	pub fn number_format(mut self, format: NumberFormat) -> Self {
		self.format = Some(format);
		self
	}

	pub fn title(&self) -> &TextComponent {
		&self.title
	}

	pub fn set_title(&mut self, title: impl Into<TextComponent>) {
		self.title = title.into();
	}

	pub fn set_render_type(&mut self, render: RenderType) {
		self.render = render;
	}

	pub fn set_number_format(&mut self, format: Option<NumberFormat>) {
		self.format = format;
	}

	/// The score value of a holder. `None` if the holder has no score.
	pub fn score(&self, holder: &str) -> Option<i32> {
		self.scores.get(holder).map(|s| s.value)
	}

	pub fn get_score(&self, holder: &str) -> Option<&Score> {
		self.scores.get(holder)
	}

	pub fn scores(&self) -> impl Iterator<Item = (&str, &Score)> {
		self.scores.iter().map(|(k, v)| (k.as_str(), v))
	}

	/// Set the score value of a holder.
	pub fn set_score(&mut self, holder: impl Into<String>, value: i32) {
		self.scores.entry(holder.into()).or_default().value = value;
	}

	/// Add `delta` to the score of a holder (0 if it has no score). Returns the new value.
	pub fn add_score(&mut self, holder: impl Into<String>, delta: i32) -> i32 {
		let score = self.scores.entry(holder.into()).or_default();
		score.value = score.value.saturating_add(delta);
		score.value
	}

	/// Set all values of the score of a holder.
	pub fn set_full_score(&mut self, holder: impl Into<String>, score: Score) {
		self.scores.insert(holder.into(), score);
	}

	pub fn remove_score(&mut self, holder: &str) -> Option<Score> {
		self.scores.remove(holder)
	}

	pub fn clear_scores(&mut self) {
		self.scores.clear();
	}

	fn info_packet(&self, name: &str, mode: i8) -> Packet {
		let render = match self.render {
			RenderType::Integer => ObjectiveType::Integer,
			RenderType::Hearts => ObjectiveType::Hearts,
		};
		UpdateObjectivesPacket::new(
			name.to_string(),
			mode,
			Some(self.title.clone()),
			Some(render),
			Some(self.format.is_some()),
			self.format.as_ref().map(NumberFormat::objective_format),
		)
		.into()
	}

	fn same_info(&self, other: &Objective) -> bool {
		self.title == other.title && self.render == other.render && self.format == other.format
	}
}

fn score_packet(objective: &str, holder: &str, score: &Score) -> Packet {
	UpdateScorePacket::new(
		holder.to_string(),
		objective.to_string(),
		VarInt(score.value),
		PrefixedOptional::new(score.display.clone()),
		PrefixedOptional::new(score.format.as_ref().map(NumberFormat::score_format)),
	)
	.into()
}

#[derive(Debug)]
struct Entry {
	objective: Objective,
	/// What the clients have. `None` before the first sync.
	sent: Option<Objective>,
}

/// All objectives. All players see the same objectives. Use `ctx.scoreboard`.
#[derive(Debug, Default)]
pub struct Scoreboard {
	objectives: BTreeMap<String, Entry>,
	/// The objectives that the clients have and must remove.
	removed: Vec<String>,
	displays: [Option<String>; 2],
	sent_displays: [Option<String>; 2],
}

impl Scoreboard {
	/// Add an objective, or replace the objective with the same name. Returns the objective.
	pub fn add(&mut self, name: impl Into<String>, objective: Objective) -> &mut Objective {
		let name = name.into();
		match self.objectives.entry(name) {
			std::collections::btree_map::Entry::Occupied(mut e) => {
				e.get_mut().objective = objective;
				&mut e.into_mut().objective
			}
			std::collections::btree_map::Entry::Vacant(e) => {
				&mut e
					.insert(Entry {
						objective,
						sent: None,
					})
					.objective
			}
		}
	}

	pub fn get(&self, name: &str) -> Option<&Objective> {
		self.objectives.get(name).map(|e| &e.objective)
	}

	/// Change an objective. The clients get the changes at the end of the tick.
	pub fn get_mut(&mut self, name: &str) -> Option<&mut Objective> {
		self.objectives.get_mut(name).map(|e| &mut e.objective)
	}

	pub fn remove(&mut self, name: &str) -> Option<Objective> {
		let entry = self.objectives.remove(name)?;
		if entry.sent.is_some() {
			self.removed.push(name.to_string());
		}
		for slot in &mut self.displays {
			if slot.as_deref() == Some(name) {
				*slot = None;
			}
		}
		Some(entry.objective)
	}

	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.objectives.keys().map(String::as_str)
	}

	/// Show an objective in a slot, or clear the slot with `None`. An objective that does not
	/// exist clears the slot.
	pub fn set_display(&mut self, slot: DisplaySlot, objective: Option<&str>) {
		self.displays[slot.index()] = objective.map(str::to_string);
	}

	/// The objective in a slot.
	pub fn display(&self, slot: DisplaySlot) -> Option<&str> {
		self.displays[slot.index()].as_deref()
	}

	/// Remove the scores of a holder from all objectives, for example when a player leaves.
	pub fn remove_holder(&mut self, holder: &str) {
		for entry in self.objectives.values_mut() {
			entry.objective.scores.remove(holder);
		}
	}

	/// The packets for all clients: the changes since the last sync.
	pub(crate) fn sync(&mut self) -> Vec<Packet> {
		let mut out = Vec::new();
		for name in self.removed.drain(..) {
			out.push(UpdateObjectivesPacket::new(name, 1, None, None, None, None).into());
		}
		for (name, entry) in &mut self.objectives {
			let objective = &entry.objective;
			match &entry.sent {
				Some(sent) if sent == objective => continue,
				Some(sent) => {
					if !objective.same_info(sent) {
						out.push(objective.info_packet(name, 2));
					}
					for (holder, score) in &objective.scores {
						if sent.scores.get(holder) != Some(score) {
							out.push(score_packet(name, holder, score));
						}
					}
					for holder in sent.scores.keys().filter(|h| !objective.scores.contains_key(*h)) {
						out.push(ResetScorePacket::new(holder.clone(), PrefixedOptional::new(Some(name.clone()))).into());
					}
				}
				None => {
					out.push(objective.info_packet(name, 0));
					out.extend(objective.scores.iter().map(|(holder, score)| score_packet(name, holder, score)));
				}
			}
			entry.sent = Some(objective.clone());
		}
		for slot in DisplaySlot::ALL {
			// A slot with an objective that does not exist is empty.
			let want = self.displays[slot.index()].clone().filter(|n| self.objectives.contains_key(n));
			let sent = &mut self.sent_displays[slot.index()];
			if *sent != want {
				out.push(DisplayObjectivePacket::new(VarInt(slot.protocol_id()), want.clone().unwrap_or_default()).into());
				*sent = want;
			}
		}
		out
	}

	/// The packets for a new player: what the other clients have.
	pub(crate) fn full(&self) -> Vec<Packet> {
		let mut out = Vec::new();
		for (name, entry) in &self.objectives {
			let Some(sent) = &entry.sent else { continue };
			out.push(sent.info_packet(name, 0));
			out.extend(sent.scores.iter().map(|(holder, score)| score_packet(name, holder, score)));
		}
		for slot in DisplaySlot::ALL {
			if let Some(name) = &self.sent_displays[slot.index()] {
				out.push(DisplayObjectivePacket::new(VarInt(slot.protocol_id()), name.clone()).into());
			}
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sync_sends_only_changes() {
		let mut board = Scoreboard::default();
		board.add("kills", Objective::new("Kills")).set_score("Steve", 1);
		board.set_display(DisplaySlot::BelowName, Some("kills"));
		let out = board.sync();
		assert!(matches!(&out[..], [Packet::UpdateObjectives(o), Packet::UpdateScore(_), Packet::DisplayObjective(d)] if o.mode == 0 && d.position.0 == 2));
		assert!(board.sync().is_empty());

		board.get_mut("kills").unwrap().add_score("Steve", 2);
		board.get_mut("kills").unwrap().set_score("Alex", 0);
		let out = board.sync();
		assert_eq!(out.len(), 2);

		board.get_mut("kills").unwrap().remove_score("Alex");
		assert!(matches!(&board.sync()[..], [Packet::ResetScore(_)]));
		assert_eq!(board.get("kills").unwrap().score("Steve"), Some(3));
	}

	#[test]
	fn new_player_gets_what_others_have() {
		let mut board = Scoreboard::default();
		board.add("kills", Objective::new("Kills")).set_score("Steve", 1);
		assert!(board.full().is_empty(), "nothing was sent yet");
		board.set_display(DisplaySlot::List, Some("kills"));
		board.sync();
		assert_eq!(board.full().len(), 3);
	}

	#[test]
	fn removing_an_objective_clears_its_slot() {
		let mut board = Scoreboard::default();
		board.add("kills", Objective::new("Kills"));
		board.set_display(DisplaySlot::List, Some("kills"));
		board.sync();
		board.remove("kills");
		let out = board.sync();
		assert!(matches!(&out[..], [Packet::UpdateObjectives(o), Packet::DisplayObjective(d)] if o.mode == 1 && d.score_name.is_empty()));
	}
}
