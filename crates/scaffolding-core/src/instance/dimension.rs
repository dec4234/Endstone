//! Dimension names and dimension types.
//!
//! Vanilla uses two different IDs:
//! - The dimension key (`minecraft:the_nether`) names one level. The server sends all keys in
//!   Login (play), and the save folder for a level comes from its key.
//! - The dimension type (`minecraft:the_nether` in the `minecraft:dimension_type` registry) gives
//!   the height, the sky light and other rules. More than one level can use the same type.

use sandstone::protocol::game::info::registry::vanilla_registries::SYNCED_REGISTRIES;
use sandstone::protocol::serialization::serializer_error::SerializingErr;
use sandstone::protocol_types::datatypes::internal_types::Identifier;
use std::fmt::{Display, Formatter};

/// The namespaced name of a dimension, for example `minecraft:overworld`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DimensionKey(String);

impl DimensionKey {
	pub const OVERWORLD: &'static str = "minecraft:overworld";
	pub const THE_NETHER: &'static str = "minecraft:the_nether";
	pub const THE_END: &'static str = "minecraft:the_end";

	/// Make a key. A name with no namespace gets `minecraft:`, the same as vanilla.
	pub fn new(name: impl Into<String>) -> Self {
		let name = name.into();
		if name.contains(':') {
			Self(name)
		} else {
			Self(format!("minecraft:{name}"))
		}
	}

	pub fn overworld() -> Self {
		Self::new(Self::OVERWORLD)
	}

	pub fn the_nether() -> Self {
		Self::new(Self::THE_NETHER)
	}

	pub fn the_end() -> Self {
		Self::new(Self::THE_END)
	}

	pub fn as_str(&self) -> &str {
		&self.0
	}

	pub fn namespace(&self) -> &str {
		self.0.split_once(':').map_or("minecraft", |(ns, _)| ns)
	}

	pub fn path(&self) -> &str {
		self.0.split_once(':').map_or(&self.0, |(_, path)| path)
	}

	pub fn identifier(&self) -> Result<Identifier, SerializingErr> {
		self.0.parse()
	}
}

impl Display for DimensionKey {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.0)
	}
}

/// The rules of a dimension. These values must match the `minecraft:dimension_type` registry entry
/// that the client has, or the client reads the chunk data wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimensionType {
	/// The entry in the `minecraft:dimension_type` registry.
	pub name: &'static str,
	/// The lowest block Y. It is a multiple of 16.
	pub min_y: i32,
	/// The number of blocks from `min_y` to the top. It is a multiple of 16.
	pub height: i32,
	pub sea_level: i32,
	pub has_skylight: bool,
}

impl DimensionType {
	pub const OVERWORLD: Self = Self {
		name: "minecraft:overworld",
		min_y: -64,
		height: 384,
		sea_level: 63,
		has_skylight: true,
	};
	pub const THE_NETHER: Self = Self {
		name: "minecraft:the_nether",
		min_y: 0,
		height: 256,
		sea_level: 32,
		has_skylight: false,
	};
	pub const THE_END: Self = Self {
		name: "minecraft:the_end",
		min_y: 0,
		height: 256,
		sea_level: 0,
		has_skylight: false,
	};

	/// The number of 16 block chunk sections from the bottom to the top.
	pub fn section_count(&self) -> usize {
		(self.height / 16) as usize
	}

	/// The index of this type in the vanilla `minecraft:dimension_type` registry. The login handler
	/// sends that registry when the client has the `minecraft:core` pack.
	///
	/// TODO: the fallback registry (`registry_generator::default()`) has only one dimension type.
	/// A client without the core pack gets index 0 for every dimension.
	pub fn registry_id(&self) -> i32 {
		SYNCED_REGISTRIES
			.iter()
			.find(|(registry, _)| *registry == "minecraft:dimension_type")
			.and_then(|(_, entries)| entries.iter().position(|e| *e == self.name))
			.unwrap_or(0) as i32
	}

	/// The index of the clock of this type in the vanilla `minecraft:world_clock` registry, or
	/// `None` for a type with no clock (the nether has a fixed time). The end has its own clock,
	/// and the other types use the overworld clock.
	pub fn clock_id(&self) -> Option<i32> {
		let clock = match self.name {
			DimensionKey::THE_NETHER => return None,
			DimensionKey::THE_END => DimensionKey::THE_END,
			_ => DimensionKey::OVERWORLD,
		};
		SYNCED_REGISTRIES
			.iter()
			.find(|(registry, _)| *registry == "minecraft:world_clock")
			.and_then(|(_, entries)| entries.iter().position(|e| *e == clock))
			.and_then(|i| i32::try_from(i).ok())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn key_parts() {
		let key = DimensionKey::new("the_nether");
		assert_eq!(key.as_str(), "minecraft:the_nether");
		assert_eq!(key.namespace(), "minecraft");
		assert_eq!(key.path(), "the_nether");
		assert_eq!(DimensionKey::new("myplugin:arena").namespace(), "myplugin");
	}

	#[test]
	fn vanilla_registry_ids() {
		assert_eq!(DimensionType::OVERWORLD.registry_id(), 0);
		assert_eq!(DimensionType::THE_END.registry_id(), 2);
		assert_eq!(DimensionType::THE_NETHER.registry_id(), 3);
	}

	#[test]
	fn vanilla_clock_ids() {
		assert_eq!(DimensionType::OVERWORLD.clock_id(), Some(0));
		assert_eq!(DimensionType::THE_END.clock_id(), Some(1));
		assert_eq!(DimensionType::THE_NETHER.clock_id(), None);
	}

	#[test]
	fn heights_are_section_aligned() {
		for t in [DimensionType::OVERWORLD, DimensionType::THE_NETHER, DimensionType::THE_END] {
			assert_eq!(t.min_y % 16, 0);
			assert_eq!(t.height % 16, 0);
		}
	}
}
