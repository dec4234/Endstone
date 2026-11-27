//! Entity metadata: the values that the client uses to show an entity (flags, custom name, pose
//! and the values of each entity type). Each value has an index. The indexes of each entity type
//! are on <https://minecraft.wiki/w/Java_Edition_protocol/Entity_metadata>.

use crate::text::Text;
use sandstone::protocol::game::entity::{EntityMetadata, EntityMetadataEntry};
use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::{BTreeMap, BTreeSet};

/// One metadata value. This is the sandstone type.
pub use sandstone::protocol::game::entity::EntityMetadataValue as MetadataValue;

/// The indexes of the base `Entity` class. All entity types have them.
pub mod index {
	/// Byte: the bits in `EntityFlags`.
	pub const FLAGS: u8 = 0;
	/// VarInt: air ticks (default 300).
	pub const AIR_TICKS: u8 = 1;
	/// Optional text component.
	pub const CUSTOM_NAME: u8 = 2;
	/// Boolean.
	pub const CUSTOM_NAME_VISIBLE: u8 = 3;
	/// Boolean.
	pub const SILENT: u8 = 4;
	/// Boolean.
	pub const NO_GRAVITY: u8 = 5;
	/// Pose.
	pub const POSE: u8 = 6;
	/// VarInt: ticks frozen in powder snow.
	pub const TICKS_FROZEN: u8 = 7;
	/// Living entity, Float: health.
	pub const HEALTH: u8 = 9;
	/// Avatar (players and mannequins), Byte: the displayed skin parts.
	pub const SKIN_PARTS: u8 = 16;
}

/// The bits of metadata index 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityFlag(pub u8);

impl EntityFlag {
	pub const ON_FIRE: EntityFlag = EntityFlag(0x01);
	/// The sneak key is down. It hides the name tag. To show a sneaking body, also set
	/// `Pose::Sneaking`.
	pub const SNEAKING: EntityFlag = EntityFlag(0x02);
	pub const SPRINTING: EntityFlag = EntityFlag(0x08);
	pub const SWIMMING: EntityFlag = EntityFlag(0x10);
	pub const INVISIBLE: EntityFlag = EntityFlag(0x20);
	pub const GLOWING: EntityFlag = EntityFlag(0x40);
	pub const FLYING_WITH_ELYTRA: EntityFlag = EntityFlag(0x80);
}

/// The body position of an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum Pose {
	#[default]
	Standing = 0,
	FallFlying = 1,
	Sleeping = 2,
	Swimming = 3,
	SpinAttack = 4,
	Sneaking = 5,
	LongJumping = 6,
	Dying = 7,
	Croaking = 8,
	UsingTongue = 9,
	Sitting = 10,
	Roaring = 11,
	Sniffing = 12,
	Emerging = 13,
	Digging = 14,
	Sliding = 15,
	Shooting = 16,
	Inhaling = 17,
}

/// The metadata values of one entity, and the values that changed since the last sync.
///
/// Only the values that are set go to the client. The client uses its defaults for the others.
#[derive(Debug, Clone, Default)]
pub struct Metadata {
	values: BTreeMap<u8, MetadataValue>,
	dirty: BTreeSet<u8>,
}

impl Metadata {
	pub fn new() -> Self {
		Self::default()
	}

	/// Set a value. The viewers get it at the end of the tick. The value type must be the type
	/// that the client expects at this index, or the client disconnects.
	pub fn set(&mut self, index: u8, value: MetadataValue) {
		if self.values.get(&index) != Some(&value) {
			self.values.insert(index, value);
			self.dirty.insert(index);
		}
	}

	pub fn get(&self, index: u8) -> Option<&MetadataValue> {
		self.values.get(&index)
	}

	/// The bits of index 0.
	pub fn flags(&self) -> u8 {
		match self.values.get(&index::FLAGS) {
			Some(MetadataValue::Byte(b)) => *b,
			_ => 0,
		}
	}

	pub fn has_flag(&self, flag: EntityFlag) -> bool {
		self.flags() & flag.0 != 0
	}

	pub fn set_flag(&mut self, flag: EntityFlag, on: bool) {
		let flags = if on {
			self.flags() | flag.0
		} else {
			self.flags() & !flag.0
		};
		self.set(index::FLAGS, MetadataValue::Byte(flags));
	}

	/// The name above the entity. The client shows it when the player looks at the entity, or
	/// always if `set_custom_name_visible(true)`.
	pub fn set_custom_name(&mut self, name: Option<Text>) {
		self.set(index::CUSTOM_NAME, MetadataValue::OptionalTextComponent(PrefixedOptional::new(name.map(|n| n.to_component()))));
	}

	pub fn set_custom_name_visible(&mut self, visible: bool) {
		self.set(index::CUSTOM_NAME_VISIBLE, MetadataValue::Boolean(visible));
	}

	pub fn set_silent(&mut self, silent: bool) {
		self.set(index::SILENT, MetadataValue::Boolean(silent));
	}

	pub fn set_no_gravity(&mut self, no_gravity: bool) {
		self.set(index::NO_GRAVITY, MetadataValue::Boolean(no_gravity));
	}

	pub fn pose(&self) -> Pose {
		match self.values.get(&index::POSE) {
			Some(MetadataValue::Pose(VarInt(p))) => POSES.get(*p as usize).copied().unwrap_or_default(),
			_ => Pose::Standing,
		}
	}

	pub fn set_pose(&mut self, pose: Pose) {
		self.set(index::POSE, MetadataValue::Pose(VarInt(pose as i32)));
	}

	/// All set values, for a new viewer. `None` if no value is set.
	pub(crate) fn full(&self) -> Option<EntityMetadata> {
		if self.values.is_empty() {
			return None;
		}
		Some(EntityMetadata {
			entries: self
				.values
				.iter()
				.map(|(index, value)| EntityMetadataEntry {
					index: *index,
					value: value.clone(),
				})
				.collect(),
		})
	}

	/// The values that changed since the last call.
	pub(crate) fn take_changes(&mut self) -> Option<EntityMetadata> {
		if self.dirty.is_empty() {
			return None;
		}
		let entries = std::mem::take(&mut self.dirty)
			.into_iter()
			.filter_map(|index| {
				self.values.get(&index).map(|value| EntityMetadataEntry {
					index,
					value: value.clone(),
				})
			})
			.collect();
		Some(EntityMetadata {
			entries,
		})
	}
}

const POSES: [Pose; 18] = [
	Pose::Standing,
	Pose::FallFlying,
	Pose::Sleeping,
	Pose::Swimming,
	Pose::SpinAttack,
	Pose::Sneaking,
	Pose::LongJumping,
	Pose::Dying,
	Pose::Croaking,
	Pose::UsingTongue,
	Pose::Sitting,
	Pose::Roaring,
	Pose::Sniffing,
	Pose::Emerging,
	Pose::Digging,
	Pose::Sliding,
	Pose::Shooting,
	Pose::Inhaling,
];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn flags_and_changes() {
		let mut m = Metadata::new();
		assert!(m.full().is_none() && m.take_changes().is_none());
		m.set_flag(EntityFlag::GLOWING, true);
		m.set_flag(EntityFlag::SNEAKING, true);
		m.set_pose(Pose::Sneaking);
		assert!(m.has_flag(EntityFlag::GLOWING));
		assert_eq!(m.pose(), Pose::Sneaking);
		let changes = m.take_changes().unwrap();
		assert_eq!(changes.entries.len(), 2, "one entry for each index");
		assert_eq!(changes.entries[0].value, MetadataValue::Byte(0x42));

		m.set_pose(Pose::Sneaking);
		assert!(m.take_changes().is_none(), "the same value is not a change");
		m.set_flag(EntityFlag::GLOWING, false);
		assert_eq!(m.take_changes().unwrap().entries[0].value, MetadataValue::Byte(0x02));
		assert_eq!(m.full().unwrap().entries.len(), 2);
	}
}
