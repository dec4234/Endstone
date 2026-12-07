//! Teams: the name tag color, prefix and suffix of players, collision rules and friendly fire.
//!
//! All players see the same teams. A member is a player name (or the UUID text of an entity).
//! A member is in at most one team.
//!
//! ```ignore
//! ctx.teams.add("red", Team::new().color(TextColor::Red).prefix("[Red] ").friendly_fire(false));
//! ctx.teams.add_member("red", "Steve");
//! ```
//!
//! The core uses `friendly_fire`: a player cannot damage a player in the same team when it is
//! false. The client uses the other values.

use crate::text::{TextColor, TextComponent};
use sandstone::protocol::packets::packet_parts::scoreboard::{CreateTeam, FriendlyFlags, TeamColor, UpdateTeamInfo, UpdateTeamOptions};
use sandstone::protocol::packets::{Packet, UpdateTeamsPacket};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Which entities push the members. The sandstone type.
pub use sandstone::protocol::packets::packet_parts::scoreboard::CollisionRule;
/// Who sees the name tags of the members. The sandstone type.
pub use sandstone::protocol::packets::packet_parts::scoreboard::NameTagVisibility;

/// The values of a team. The members are in `Teams`.
#[derive(Debug, Clone, PartialEq)]
pub struct Team {
	pub display_name: TextComponent,
	/// The text before the name of each member.
	pub prefix: TextComponent,
	/// The text after the name of each member.
	pub suffix: TextComponent,
	/// The color of the member names. Only the 16 named colors work. `None` is white.
	pub color: Option<TextColor>,
	pub name_tags: NameTagVisibility,
	pub collision: CollisionRule,
	/// If false, members cannot damage other members.
	pub friendly_fire: bool,
	/// If true, members see other members that are invisible as transparent.
	pub see_invisible_members: bool,
}

impl Default for Team {
	fn default() -> Self {
		Self {
			display_name: TextComponent::new(""),
			prefix: TextComponent::new(""),
			suffix: TextComponent::new(""),
			color: None,
			name_tags: NameTagVisibility::Always,
			collision: CollisionRule::Always,
			friendly_fire: true,
			see_invisible_members: false,
		}
	}
}

impl Team {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn display_name(mut self, name: impl Into<TextComponent>) -> Self {
		self.display_name = name.into();
		self
	}

	pub fn prefix(mut self, prefix: impl Into<TextComponent>) -> Self {
		self.prefix = prefix.into();
		self
	}

	pub fn suffix(mut self, suffix: impl Into<TextComponent>) -> Self {
		self.suffix = suffix.into();
		self
	}

	pub fn color(mut self, color: TextColor) -> Self {
		self.color = Some(color);
		self
	}

	pub fn name_tags(mut self, visibility: NameTagVisibility) -> Self {
		self.name_tags = visibility;
		self
	}

	pub fn collision(mut self, rule: CollisionRule) -> Self {
		self.collision = rule;
		self
	}

	pub fn friendly_fire(mut self, allow: bool) -> Self {
		self.friendly_fire = allow;
		self
	}

	pub fn see_invisible_members(mut self, see: bool) -> Self {
		self.see_invisible_members = see;
		self
	}

	fn team_color(&self) -> PrefixedOptional<TeamColor> {
		let color = match self.color {
			Some(TextColor::Black) => Some(TeamColor::Black),
			Some(TextColor::DarkBlue) => Some(TeamColor::DarkBlue),
			Some(TextColor::DarkGreen) => Some(TeamColor::DarkGreen),
			Some(TextColor::DarkAqua) => Some(TeamColor::DarkAqua),
			Some(TextColor::DarkRed) => Some(TeamColor::DarkRed),
			Some(TextColor::DarkPurple) => Some(TeamColor::DarkPurple),
			Some(TextColor::Gold) => Some(TeamColor::Gold),
			Some(TextColor::Gray) => Some(TeamColor::Gray),
			Some(TextColor::DarkGray) => Some(TeamColor::DarkGray),
			Some(TextColor::Blue) => Some(TeamColor::Blue),
			Some(TextColor::Green) => Some(TeamColor::Green),
			Some(TextColor::Aqua) => Some(TeamColor::Aqua),
			Some(TextColor::Red) => Some(TeamColor::Red),
			Some(TextColor::LightPurple) => Some(TeamColor::LightPurple),
			Some(TextColor::Yellow) => Some(TeamColor::Yellow),
			Some(TextColor::White) => Some(TeamColor::White),
			Some(TextColor::Rgb(..)) | None => None,
		};
		PrefixedOptional::new(color)
	}

	fn info(&self) -> UpdateTeamInfo {
		UpdateTeamInfo {
			team_display_name: self.display_name.clone(),
			team_prefix: self.prefix.clone(),
			team_suffix: self.suffix.clone(),
			name_tag_visibility: self.name_tags,
			collision_rule: self.collision,
			team_color: self.team_color(),
			friendly_flags: FriendlyFlags::new(self.friendly_fire, self.see_invisible_members),
		}
	}

	fn create_packet(&self, name: &str, members: &BTreeSet<String>) -> Packet {
		let info = self.info();
		let create = CreateTeam {
			team_display_name: info.team_display_name,
			team_prefix: info.team_prefix,
			team_suffix: info.team_suffix,
			name_tag_visibility: info.name_tag_visibility,
			collision_rule: info.collision_rule,
			team_color: info.team_color,
			friendly_flags: info.friendly_flags,
			entities: PrefixedArray::new(members.iter().cloned().collect()),
		};
		UpdateTeamsPacket::new(name.to_string(), UpdateTeamOptions::CreateTeam(create)).into()
	}
}

#[derive(Debug)]
struct Entry {
	team: Team,
	members: BTreeSet<String>,
	/// What the clients have. `None` before the first sync.
	sent: Option<(Team, BTreeSet<String>)>,
}

/// All teams. Use `ctx.teams`.
#[derive(Debug, Default)]
pub struct Teams {
	teams: BTreeMap<String, Entry>,
	/// The team of each member.
	member_of: HashMap<String, String>,
	/// The teams that the clients have and must remove.
	removed: Vec<String>,
}

impl Teams {
	/// Add a team, or replace the values of the team with the same name (the members stay).
	pub fn add(&mut self, name: impl Into<String>, team: Team) -> &mut Team {
		let entry = self.teams.entry(name.into()).or_insert_with(|| Entry {
			team: Team::default(),
			members: BTreeSet::new(),
			sent: None,
		});
		entry.team = team;
		&mut entry.team
	}

	pub fn get(&self, name: &str) -> Option<&Team> {
		self.teams.get(name).map(|e| &e.team)
	}

	/// Change a team. The clients get the changes at the end of the tick.
	pub fn get_mut(&mut self, name: &str) -> Option<&mut Team> {
		self.teams.get_mut(name).map(|e| &mut e.team)
	}

	/// Remove a team. Its members are then in no team.
	pub fn remove(&mut self, name: &str) -> Option<Team> {
		let entry = self.teams.remove(name)?;
		for member in &entry.members {
			self.member_of.remove(member);
		}
		if entry.sent.is_some() {
			self.removed.push(name.to_string());
		}
		Some(entry.team)
	}

	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.teams.keys().map(String::as_str)
	}

	/// Put a member in a team. It leaves its old team. Returns false if the team does not exist.
	pub fn add_member(&mut self, team: &str, member: impl Into<String>) -> bool {
		if !self.teams.contains_key(team) {
			return false;
		}
		let member = member.into();
		self.remove_member(&member);
		self.teams.get_mut(team).expect("checked").members.insert(member.clone());
		self.member_of.insert(member, team.to_string());
		true
	}

	/// Take a member out of its team. Returns the name of the old team.
	pub fn remove_member(&mut self, member: &str) -> Option<String> {
		let team = self.member_of.remove(member)?;
		if let Some(entry) = self.teams.get_mut(&team) {
			entry.members.remove(member);
		}
		Some(team)
	}

	/// The name of the team of a member.
	pub fn team_of(&self, member: &str) -> Option<&str> {
		self.member_of.get(member).map(String::as_str)
	}

	pub fn members(&self, team: &str) -> impl Iterator<Item = &str> {
		self.teams.get(team).into_iter().flat_map(|e| e.members.iter().map(String::as_str))
	}

	/// True if both members are in the same team.
	pub fn same_team(&self, a: &str, b: &str) -> bool {
		self.team_of(a).is_some_and(|t| self.team_of(b) == Some(t))
	}

	/// False if both members are in the same team and the team does not allow friendly fire.
	pub fn can_damage(&self, attacker: &str, target: &str) -> bool {
		if !self.same_team(attacker, target) {
			return true;
		}
		self.team_of(attacker).and_then(|t| self.get(t)).is_none_or(|t| t.friendly_fire)
	}

	/// The packets for all clients: the changes since the last sync. All removals come first:
	/// the client disconnects if the server removes a member from a team that the member already
	/// left on the client.
	pub(crate) fn sync(&mut self) -> Vec<Packet> {
		let mut removals = Vec::new();
		let mut additions = Vec::new();
		for name in self.removed.drain(..) {
			removals.push(UpdateTeamsPacket::new(name, UpdateTeamOptions::RemoveTeam).into());
		}
		for (name, entry) in &mut self.teams {
			match &entry.sent {
				Some((team, members)) => {
					if *team != entry.team {
						additions.push(UpdateTeamsPacket::new(name.clone(), UpdateTeamOptions::UpdateTeamInfo(entry.team.info())).into());
					}
					let left: Vec<String> = members.difference(&entry.members).cloned().collect();
					if !left.is_empty() {
						removals.push(UpdateTeamsPacket::new(name.clone(), UpdateTeamOptions::RemoveEntitiesFromTeam(PrefixedArray::new(left))).into());
					}
					let joined: Vec<String> = entry.members.difference(members).cloned().collect();
					if !joined.is_empty() {
						additions.push(UpdateTeamsPacket::new(name.clone(), UpdateTeamOptions::AddEntitiesToTeam(PrefixedArray::new(joined))).into());
					}
					if *team == entry.team && *members == entry.members {
						continue;
					}
				}
				None => additions.push(entry.team.create_packet(name, &entry.members)),
			}
			entry.sent = Some((entry.team.clone(), entry.members.clone()));
		}
		removals.extend(additions);
		removals
	}

	/// The packets for a new player: what the other clients have.
	pub(crate) fn full(&self) -> Vec<Packet> {
		self.teams
			.iter()
			.filter_map(|(name, entry)| entry.sent.as_ref().map(|(team, members)| team.create_packet(name, members)))
			.collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn option(p: &Packet) -> &UpdateTeamOptions {
		match p {
			Packet::UpdateTeams(p) => &p.team_details,
			other => panic!("not a team packet: {other:?}"),
		}
	}

	#[test]
	fn members_are_in_one_team() {
		let mut teams = Teams::default();
		teams.add("red", Team::new());
		teams.add("blue", Team::new());
		assert!(teams.add_member("red", "Steve"));
		assert!(!teams.add_member("green", "Steve"));
		teams.add_member("blue", "Steve");
		assert_eq!(teams.team_of("Steve"), Some("blue"));
		assert_eq!(teams.members("red").count(), 0);
	}

	#[test]
	fn friendly_fire() {
		let mut teams = Teams::default();
		teams.add("red", Team::new().friendly_fire(false));
		teams.add_member("red", "a");
		teams.add_member("red", "b");
		assert!(!teams.can_damage("a", "b"));
		assert!(teams.can_damage("a", "c"));
		teams.get_mut("red").unwrap().friendly_fire = true;
		assert!(teams.can_damage("a", "b"));
	}

	#[test]
	fn removals_come_before_additions() {
		let mut teams = Teams::default();
		teams.add("red", Team::new());
		teams.add("blue", Team::new());
		teams.add_member("blue", "Steve");
		let out = teams.sync();
		assert_eq!(out.len(), 2);
		assert!(out.iter().all(|p| matches!(option(p), UpdateTeamOptions::CreateTeam(_))));
		assert!(teams.sync().is_empty());

		teams.add_member("red", "Steve");
		let out = teams.sync();
		assert!(matches!(option(&out[0]), UpdateTeamOptions::RemoveEntitiesFromTeam(_)));
		assert!(matches!(option(&out[1]), UpdateTeamOptions::AddEntitiesToTeam(_)));

		teams.get_mut("red").unwrap().prefix = TextComponent::new("[R] ");
		assert!(matches!(option(&teams.sync()[0]), UpdateTeamOptions::UpdateTeamInfo(_)));

		teams.remove("red");
		assert!(teams.team_of("Steve").is_none());
		assert!(matches!(option(&teams.sync()[0]), UpdateTeamOptions::RemoveTeam));
		assert_eq!(teams.full().len(), 1);
	}
}
