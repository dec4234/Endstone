//! Block positions, block state IDs and item IDs.
//!
//! A block state is a global state ID (`i32`), the same value that chunk packets send. The
//! functions here read the block and the property values of a state from the sandstone tables.

use sandstone::protocol::game::world::block_state_table::{BLOCKS, BlockInfo, ITEMS};
use sandstone::protocol::game::world::block_states::{AIR, CAVE_AIR, LAVA, VOID_AIR, WATER};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use sandstone::protocol_types::datatypes::game_types::Position;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The position of one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct BlockPos {
	pub x: i32,
	pub y: i32,
	pub z: i32,
}

impl BlockPos {
	pub const fn new(x: i32, y: i32, z: i32) -> Self {
		Self {
			x,
			y,
			z,
		}
	}

	/// The block that holds a point.
	pub fn containing(x: f64, y: f64, z: f64) -> Self {
		Self::new(x.floor() as i32, y.floor() as i32, z.floor() as i32)
	}

	pub const fn offset(self, dx: i32, dy: i32, dz: i32) -> Self {
		Self::new(self.x + dx, self.y + dy, self.z + dz)
	}

	/// The next block in the direction of `face`.
	pub fn relative(self, face: BlockFace) -> Self {
		let (dx, dy, dz) = face_offset(face);
		self.offset(dx, dy, dz)
	}

	/// The six blocks that touch this block.
	pub fn neighbors(self) -> [BlockPos; 6] {
		ALL_FACES.map(|face| self.relative(face))
	}

	pub(crate) fn to_position(self) -> Position {
		Position::new(self.x as i64, self.y as i64, self.z as i64)
	}

	pub(crate) fn from_position(position: &Position) -> Self {
		Self::new(position.x() as i32, position.y() as i32, position.z() as i32)
	}
}

/// All six faces, in protocol order.
pub const ALL_FACES: [BlockFace; 6] = [BlockFace::Bottom, BlockFace::Top, BlockFace::North, BlockFace::South, BlockFace::West, BlockFace::East];

/// The step to the next block in the direction of `face`. North is -Z, west is -X.
pub fn face_offset(face: BlockFace) -> (i32, i32, i32) {
	match face {
		BlockFace::Bottom => (0, -1, 0),
		BlockFace::Top => (0, 1, 0),
		BlockFace::North => (0, 0, -1),
		BlockFace::South => (0, 0, 1),
		BlockFace::West => (-1, 0, 0),
		BlockFace::East => (1, 0, 0),
	}
}

/// The face on the other side.
pub fn opposite(face: BlockFace) -> BlockFace {
	match face {
		BlockFace::Bottom => BlockFace::Top,
		BlockFace::Top => BlockFace::Bottom,
		BlockFace::North => BlockFace::South,
		BlockFace::South => BlockFace::North,
		BlockFace::West => BlockFace::East,
		BlockFace::East => BlockFace::West,
	}
}

static BLOCK_BY_NAME: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| BLOCKS.iter().enumerate().map(|(i, b)| (b.name, i)).collect());
static ITEM_BY_NAME: LazyLock<HashMap<&'static str, i32>> = LazyLock::new(|| ITEMS.iter().enumerate().map(|(i, name)| (*name, i as i32)).collect());

fn with_namespace(name: &str) -> std::borrow::Cow<'_, str> {
	if name.contains(':') {
		name.into()
	} else {
		format!("minecraft:{name}").into()
	}
}

/// The index in the sandstone `BLOCKS` table of the block that owns a state.
pub fn block_index(state: i32) -> Option<usize> {
	let index = BLOCKS.partition_point(|b| b.first_id <= state).checked_sub(1)?;
	let block = &BLOCKS[index];
	(state < block.first_id + state_count(block)).then_some(index)
}

/// The block that owns a state, or `None` if the state ID is not valid.
pub fn block_info(state: i32) -> Option<&'static BlockInfo> {
	block_index(state).map(|i| &BLOCKS[i])
}

/// The block by name (`minecraft:stone` or `stone`).
pub fn block_by_name(name: &str) -> Option<&'static BlockInfo> {
	BLOCK_BY_NAME.get(with_namespace(name).as_ref()).map(|i| &BLOCKS[*i])
}

/// The default state of a block by name (`minecraft:stone` or `stone`).
pub fn default_state(name: &str) -> Option<i32> {
	block_by_name(name).map(|b| b.default_id)
}

/// The name of the block that owns a state, for example `minecraft:oak_stairs`.
pub fn block_name(state: i32) -> Option<&'static str> {
	block_info(state).map(|b| b.name)
}

fn state_count(block: &BlockInfo) -> i32 {
	block.properties.iter().map(|(_, values)| values.len() as i32).product()
}

/// True for a valid state ID.
pub fn is_valid_state(state: i32) -> bool {
	block_index(state).is_some()
}

/// True for air, cave air and void air. The client does not count these blocks in a section.
pub fn is_air(state: i32) -> bool {
	state == AIR || state == CAVE_AIR || state == VOID_AIR
}

/// True for water and lava in any state, and for blocks with `waterlogged=true`.
pub fn is_fluid(state: i32) -> bool {
	matches!(block_info(state), Some(b) if b.first_id == WATER || b.first_id == LAVA) || property(state, "waterlogged") == Some("true")
}

/// The value of one property of a state, for example `property(state, "facing")`.
pub fn property(state: i32, name: &str) -> Option<&'static str> {
	let block = block_info(state)?;
	let mut index = (state - block.first_id) as usize;
	// The last property changes fastest.
	for (prop, values) in block.properties.iter().rev() {
		let value = values[index % values.len()];
		if *prop == name {
			return Some(value);
		}
		index /= values.len();
	}
	None
}

/// The same block with one property changed. Returns `None` if the block has no such property or
/// the property has no such value.
pub fn with_property(state: i32, name: &str, value: &str) -> Option<i32> {
	let block = block_info(state)?;
	let mut stride = 1;
	for (prop, values) in block.properties.iter().rev() {
		let len = values.len() as i32;
		if *prop == name {
			let offset = state - block.first_id;
			let current = (offset / stride) % len;
			let new = values.iter().position(|v| *v == value)? as i32;
			return Some(state + (new - current) * stride);
		}
		stride *= len;
	}
	None
}

/// The full name of a state, with all properties in the order of the block, for example
/// `minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]`. A block with
/// no properties gives only its name. Returns `None` if the state ID is not valid.
pub fn state_string(state: i32) -> Option<String> {
	let block = block_info(state)?;
	if block.properties.is_empty() {
		return Some(block.name.to_string());
	}
	let mut values = Vec::with_capacity(block.properties.len());
	let mut index = (state - block.first_id) as usize;
	for (prop, options) in block.properties.iter().rev() {
		values.push(format!("{prop}={}", options[index % options.len()]));
		index /= options.len();
	}
	values.reverse();
	Some(format!("{}[{}]", block.name, values.join(",")))
}

/// The state ID of a state string, for example `minecraft:oak_stairs[facing=east]` or `stone`.
/// A property that is not in the string has its default value. Returns `None` for an unknown
/// block, property or value, or a string with a wrong form.
pub fn parse_state(text: &str) -> Option<i32> {
	let text = text.trim();
	let (name, props) = match text.split_once('[') {
		Some((name, rest)) => (name, Some(rest.strip_suffix(']')?)),
		None => (text, None),
	};
	let mut state = default_state(name)?;
	for pair in props.into_iter().flat_map(|p| p.split(',')).filter(|p| !p.trim().is_empty()) {
		let (key, value) = pair.split_once('=')?;
		state = with_property(state, key.trim(), value.trim())?;
	}
	Some(state)
}

/// The name of an item by its protocol ID, for example `minecraft:stone`.
pub fn item_name(item: i32) -> Option<&'static str> {
	usize::try_from(item).ok().and_then(|i| ITEMS.get(i).copied())
}

/// The protocol ID of an item by name (`minecraft:stone` or `stone`).
pub fn item_by_name(name: &str) -> Option<i32> {
	ITEM_BY_NAME.get(with_namespace(name).as_ref()).copied()
}

/// The default block state that an item places: the block with the same name as the item.
///
/// Most block items have the name of their block. Items with another name (for example
/// `minecraft:redstone` places `minecraft:redstone_wire`) give `None` here, and the server does
/// not fire `BlockPlace` for them. A plugin can place them with a `PacketIn` listener.
pub fn block_for_item(item: i32) -> Option<i32> {
	item_name(item).and_then(default_state).filter(|state| !is_air(*state))
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{GRASS_BLOCK, OAK_STAIRS, STONE};

	#[test]
	fn block_lookup() {
		assert_eq!(block_name(STONE), Some("minecraft:stone"));
		assert_eq!(block_name(GRASS_BLOCK - 1), Some("minecraft:grass_block"));
		assert_eq!(default_state("stone"), Some(STONE));
		assert!(block_info(-1).is_none());
		assert!(!is_valid_state(i32::MAX));
		assert!(is_air(AIR) && is_air(CAVE_AIR) && !is_air(STONE));
	}

	#[test]
	fn properties_read_and_change() {
		assert_eq!(property(GRASS_BLOCK, "snowy"), Some("false"));
		assert_eq!(with_property(GRASS_BLOCK, "snowy", "true"), Some(GRASS_BLOCK - 1));
		let east = with_property(OAK_STAIRS, "facing", "east").unwrap();
		assert_eq!(property(east, "facing"), Some("east"));
		assert_eq!(property(east, "half"), property(OAK_STAIRS, "half"));
		assert_eq!(property(east, "shape"), property(OAK_STAIRS, "shape"));
		assert_eq!(with_property(east, "facing", "north"), Some(OAK_STAIRS));
		assert_eq!(with_property(STONE, "facing", "north"), None);
		assert_eq!(with_property(OAK_STAIRS, "facing", "up"), None);
	}

	#[test]
	fn state_strings_round_trip() {
		assert_eq!(state_string(STONE).as_deref(), Some("minecraft:stone"));
		assert_eq!(parse_state("stone"), Some(STONE));
		assert_eq!(parse_state("minecraft:grass_block[snowy=true]"), Some(GRASS_BLOCK - 1));
		let east = parse_state("minecraft:oak_stairs[facing=east]").unwrap();
		assert_eq!(property(east, "facing"), Some("east"));
		assert_eq!(property(east, "half"), property(OAK_STAIRS, "half"));
		assert_eq!(parse_state("minecraft:oak_stairs[]"), Some(OAK_STAIRS));
		assert_eq!(parse_state("minecraft:oak_stairs[facing=up]"), None);
		assert_eq!(parse_state("minecraft:oak_stairs[facing=east"), None);
		assert_eq!(parse_state("minecraft:not_a_block"), None);
		for state in [AIR, STONE, OAK_STAIRS, east, GRASS_BLOCK - 1] {
			assert_eq!(parse_state(&state_string(state).unwrap()), Some(state));
		}
	}

	#[test]
	fn item_to_block() {
		let stone = item_by_name("stone").unwrap();
		assert_eq!(item_name(stone), Some("minecraft:stone"));
		assert_eq!(block_for_item(stone), Some(STONE));
		assert_eq!(block_for_item(item_by_name("diamond").unwrap()), None);
		assert_eq!(block_for_item(0), None, "air is not a block to place");
		assert_eq!(item_name(-1), None);
	}

	#[test]
	fn faces() {
		let pos = BlockPos::new(0, 0, 0);
		assert_eq!(pos.relative(BlockFace::North), BlockPos::new(0, 0, -1));
		assert_eq!(pos.neighbors().len(), 6);
		for face in ALL_FACES {
			assert_eq!(pos.relative(face).relative(opposite(face)), pos);
		}
		assert_eq!(BlockPos::containing(-0.5, 64.9, 15.99), BlockPos::new(-1, 64, 15));
	}
}
