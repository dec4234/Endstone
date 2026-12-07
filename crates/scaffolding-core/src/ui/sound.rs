//! Sounds. A sound has a name (for example `minecraft:entity.experience_orb.pickup`) or an ID in
//! the sound event registry, a category (the volume slider in the client options), a volume and a
//! pitch.
//!
//! - `GameContext::play_sound`: at a position, for the players near it.
//! - `GameContext::play_sound_from`: from a player or an entity. The sound moves with it.
//! - `Player::play_sound` and `Player::play_sound_at`: for one player only.
//! - `Player::stop_sound`: stop sounds that play now.
//!
//! The names of the vanilla sounds are on <https://minecraft.wiki/w/Sounds.json>. A resource pack
//! can add sounds with other names.

use crate::player::Vec3;
use log::warn;
use sandstone::protocol::game::effects::sound::SoundEvent;
use sandstone::protocol::packets::packet_parts::sound::{SoundSource, StopSoundDetails};
use sandstone::protocol::packets::{EntitySoundEffectPacket, Packet, SoundEffectPacket, StopSoundPacket};
use sandstone::protocol_types::datatypes::internal_types::{IDorX, Identifier};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use uuid::Uuid;

/// The category of a sound: the volume slider in the client options. The sandstone type.
pub use sandstone::protocol::game::effects::sound::SoundCategory;

#[derive(Debug, Clone, PartialEq)]
enum SoundId {
	Named {
		name: String,
		/// The distance at which the sound cannot be heard. `None` uses the volume.
		range: Option<f32>,
	},
	Registry(i32),
}

/// A sound to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
	id: SoundId,
	category: SoundCategory,
	volume: f32,
	pitch: f32,
	seed: Option<i64>,
}

impl Sound {
	/// A sound with a name, for example `minecraft:block.note_block.pling`. The category is
	/// `Master`, the volume and the pitch are 1.
	pub fn new(name: impl Into<String>) -> Self {
		Self {
			id: SoundId::Named {
				name: name.into(),
				range: None,
			},
			category: SoundCategory::Master,
			volume: 1.0,
			pitch: 1.0,
			seed: None,
		}
	}

	/// A sound with an ID in the sound event registry.
	pub fn registry(id: i32) -> Self {
		Self {
			id: SoundId::Registry(id),
			..Self::new("")
		}
	}

	pub fn category(mut self, category: SoundCategory) -> Self {
		self.category = category;
		self
	}

	/// The volume. Above 1, the sound does not get louder, but it can be heard from farther
	/// away (16 blocks for each 1 of volume).
	pub fn volume(mut self, volume: f32) -> Self {
		if volume.is_finite() {
			self.volume = volume.max(0.0);
		}
		self
	}

	/// The pitch, from 0.5 (low) to 2 (high).
	pub fn pitch(mut self, pitch: f32) -> Self {
		if pitch.is_finite() {
			self.pitch = pitch.clamp(0.5, 2.0);
		}
		self
	}

	/// The seed for the sounds that select a random variant. By default, each play gets a random
	/// seed.
	pub fn seed(mut self, seed: i64) -> Self {
		self.seed = Some(seed);
		self
	}

	/// A fixed distance at which the sound cannot be heard, for a named sound. By default, the
	/// distance comes from the volume.
	pub fn range(mut self, range: f32) -> Self {
		if let SoundId::Named {
			range: r,
			..
		} = &mut self.id
		{
			*r = Some(range);
		}
		self
	}

	/// The distance at which the sound cannot be heard, in blocks.
	pub fn audible_distance(&self) -> f64 {
		match &self.id {
			SoundId::Named {
				range: Some(range),
				..
			} => *range as f64,
			_ => 16.0 * (self.volume.max(1.0) as f64),
		}
	}

	fn event(&self) -> Option<IDorX<SoundEvent>> {
		match &self.id {
			SoundId::Registry(id) => Some(IDorX::Registry(VarInt(*id))),
			SoundId::Named {
				name,
				range,
			} => match name.parse::<Identifier>() {
				Ok(name) => Some(IDorX::Inline(SoundEvent {
					name,
					has_fixed_range: range.is_some(),
					fixed_range: *range,
				})),
				Err(_) => {
					warn!("The sound name {name:?} is not a valid identifier");
					None
				}
			},
		}
	}

	fn seed_value(&self) -> i64 {
		self.seed.unwrap_or_else(|| Uuid::new_v4().as_u64_pair().0 as i64)
	}

	/// The Sound Effect packet at a position. `None` if the name is not valid.
	pub(crate) fn at(&self, position: Vec3) -> Option<Packet> {
		let fixed = |v: f64| (v * 8.0).clamp(i32::MIN as f64, i32::MAX as f64) as i32;
		Some(
			SoundEffectPacket::new(
				self.event()?,
				self.category,
				fixed(position.x),
				fixed(position.y),
				fixed(position.z),
				self.volume,
				self.pitch,
				self.seed_value(),
			)
			.into(),
		)
	}

	/// The Entity Sound Effect packet for the entity with a protocol entity ID.
	pub(crate) fn from_entity(&self, network_id: i32) -> Option<Packet> {
		Some(EntitySoundEffectPacket::new(self.event()?, self.category, VarInt(network_id), self.volume, self.pitch, self.seed_value()).into())
	}
}

/// The Stop Sound packet: the sounds of `category` (all if `None`) with the name `name` (all if
/// `None`).
pub(crate) fn stop_packet(category: Option<SoundCategory>, name: Option<&str>) -> Option<Packet> {
	let source = category.map(|c| match c {
		SoundCategory::Master => SoundSource::Master,
		SoundCategory::Music => SoundSource::Music,
		SoundCategory::Records => SoundSource::Record,
		SoundCategory::Weather => SoundSource::Weather,
		SoundCategory::Blocks => SoundSource::Block,
		SoundCategory::Hostile => SoundSource::Hostile,
		SoundCategory::Neutral => SoundSource::Neutral,
		SoundCategory::Player => SoundSource::Player,
		SoundCategory::Ambient => SoundSource::Ambient,
		SoundCategory::Voice => SoundSource::Voice,
	});
	let sound = match name {
		Some(name) => match name.parse::<Identifier>() {
			Ok(id) => Some(id),
			Err(_) => {
				warn!("The sound name {name:?} is not a valid identifier");
				return None;
			}
		},
		None => None,
	};
	Some(StopSoundPacket::new(StopSoundDetails::new(source, sound)).into())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn position_is_fixed_point() {
		let Some(Packet::SoundEffect(p)) = Sound::new("minecraft:block.note_block.pling").seed(1).at(Vec3::new(1.5, -2.0, 0.125)) else {
			panic!()
		};
		assert_eq!((p.x, p.y, p.z), (12, -16, 1));
		assert_eq!(p.seed, 1);
	}

	#[test]
	fn distance_comes_from_volume_or_range() {
		assert_eq!(Sound::new("a:b").audible_distance(), 16.0);
		assert_eq!(Sound::new("a:b").volume(4.0).audible_distance(), 64.0);
		assert_eq!(Sound::new("a:b").range(8.0).audible_distance(), 8.0);
	}

	#[test]
	fn bad_names_send_nothing() {
		assert!(Sound::new("Not Valid!").at(Vec3::default()).is_none());
		assert!(stop_packet(None, Some("Not Valid!")).is_none());
		assert!(stop_packet(Some(SoundCategory::Music), None).is_some());
	}
}
