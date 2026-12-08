//! Skins of players and of player-type entities (NPCs).
//!
//! A skin is the `textures` property of a game profile: a Base64 JSON value with the texture
//! URLs, and an optional Mojang signature. The client shows an unsigned skin only if its URL is
//! on `textures.minecraft.net`. A signed skin (from Mojang or a skin service) always shows.
//!
//! - `Player::set_skin` changes the skin of a player. All clients see the new skin at the end of
//!   the tick. The player itself gets a Respawn, because the client reads its own skin only when
//!   it makes the player.
//! - `EntityProfile` gives a skin and a name to an entity of the `player` type (an NPC). See
//!   `Entity::with_profile`.
//!
//! The `scaffolding-skins` crate gets skins from Mojang by player name, and has the `/skin` command.

use crate::network::login::ProfileProperty;

/// The name of the profile property that holds the skin.
pub const TEXTURES: &str = "textures";

/// A skin: the value and the signature of a `textures` profile property.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Skin {
	/// Base64 JSON with the texture URLs.
	pub value: String,
	/// The Mojang signature of `value`, Base64.
	pub signature: Option<String>,
}

impl Skin {
	pub fn new(value: impl Into<String>, signature: Option<String>) -> Self {
		Self {
			value: value.into(),
			signature,
		}
	}

	/// The skin in a list of profile properties.
	pub fn from_properties(properties: &[ProfileProperty]) -> Option<Self> {
		properties.iter().find(|p| p.name == TEXTURES).map(|p| Self::new(p.value.clone(), p.signature.clone()))
	}

	pub fn to_property(&self) -> ProfileProperty {
		ProfileProperty {
			name: TEXTURES.to_string(),
			value: self.value.clone(),
			signature: self.signature.clone(),
		}
	}

	pub fn is_signed(&self) -> bool {
		self.signature.is_some()
	}
}

/// Replace the `textures` property in `properties`. `None` removes it, so the client shows a
/// default skin.
pub(crate) fn set_skin_property(properties: &mut Vec<ProfileProperty>, skin: Option<&Skin>) {
	properties.retain(|p| p.name != TEXTURES);
	if let Some(skin) = skin {
		properties.push(skin.to_property());
	}
}

/// The profile of an entity of the `player` type (an NPC): the name above its head, its skin,
/// and if it shows in the player list.
///
/// The client shows a `player` entity only if it has a player list entry with the same UUID,
/// so the server sends one before the entity, and removes it when the entity goes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EntityProfile {
	/// The name above the head. At most 16 characters.
	pub name: String,
	/// The profile properties. `textures` holds the skin.
	pub properties: Vec<ProfileProperty>,
	/// If true, the NPC shows in the player list (tab).
	pub listed: bool,
}

impl EntityProfile {
	pub fn new(name: impl Into<String>) -> Self {
		let mut name: String = name.into();
		if let Some((i, _)) = name.char_indices().nth(16) {
			name.truncate(i);
		}
		Self {
			name,
			properties: Vec::new(),
			listed: false,
		}
	}

	pub fn with_skin(mut self, skin: Skin) -> Self {
		set_skin_property(&mut self.properties, Some(&skin));
		self
	}

	pub fn listed(mut self, listed: bool) -> Self {
		self.listed = listed;
		self
	}

	pub fn skin(&self) -> Option<Skin> {
		Skin::from_properties(&self.properties)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn set_skin_replaces_the_textures_property_only() {
		let mut properties = vec![
			ProfileProperty {
				name: "other".into(),
				value: "x".into(),
				signature: None,
			},
			Skin::new("old", None).to_property(),
		];
		set_skin_property(&mut properties, Some(&Skin::new("new", Some("sig".into()))));
		assert_eq!(properties.len(), 2);
		assert_eq!(Skin::from_properties(&properties), Some(Skin::new("new", Some("sig".into()))));
		set_skin_property(&mut properties, None);
		assert_eq!(Skin::from_properties(&properties), None);
		assert_eq!(properties.len(), 1);
	}

	#[test]
	fn profile_name_is_at_most_16_characters() {
		assert_eq!(EntityProfile::new("abcdefghijklmnopqrstuvwxyz").name, "abcdefghijklmnop");
		assert_eq!(EntityProfile::new("Guide").name, "Guide");
	}
}
