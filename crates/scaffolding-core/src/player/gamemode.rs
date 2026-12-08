//! Game modes.

use sandstone::game::player::{PlayerGamemode, PreviousGamemode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameMode {
	#[default]
	Survival,
	Creative,
	Adventure,
	Spectator,
}

impl GameMode {
	/// The vanilla ID (`playerGameType` in player data, and the protocol value).
	pub fn id(self) -> i32 {
		match self {
			GameMode::Survival => 0,
			GameMode::Creative => 1,
			GameMode::Adventure => 2,
			GameMode::Spectator => 3,
		}
	}

	/// The vanilla name in messages, for example `Creative Mode`.
	pub fn display_name(self) -> &'static str {
		match self {
			GameMode::Survival => "Survival Mode",
			GameMode::Creative => "Creative Mode",
			GameMode::Adventure => "Adventure Mode",
			GameMode::Spectator => "Spectator Mode",
		}
	}

	pub fn from_id(id: i32) -> Option<Self> {
		match id {
			0 => Some(GameMode::Survival),
			1 => Some(GameMode::Creative),
			2 => Some(GameMode::Adventure),
			3 => Some(GameMode::Spectator),
			_ => None,
		}
	}

	pub fn to_protocol(self) -> PlayerGamemode {
		match self {
			GameMode::Survival => PlayerGamemode::SURVIVAL,
			GameMode::Creative => PlayerGamemode::CREATIVE,
			GameMode::Adventure => PlayerGamemode::ADVENTURE,
			GameMode::Spectator => PlayerGamemode::SPECTATOR,
		}
	}

	pub fn previous_to_protocol(previous: Option<Self>) -> PreviousGamemode {
		PreviousGamemode(previous.map_or(PlayerGamemode::UNDEFINED, Self::to_protocol))
	}
}
