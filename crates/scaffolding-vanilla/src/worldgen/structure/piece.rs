//! `StructurePiece` of vanilla 26.3: the box, the orientation of a piece, and the block helpers
//! that the pieces built in code use (`placeBlock`, `generateBox`, `fillColumnDown`, and others).
//!
//! A piece changes when it is placed: some pieces move to the ground height of the first chunk
//! that places them, and some keep flags (a chest or a spawner is placed once). Vanilla keeps
//! these changes in the structure start of the chunk, so the result depends on the order of the
//! chunks, as in vanilla.

use super::blockstate::{mirror_state, rotate_state};
use super::{BoundingBox, Direction, Mirror, Rotation};
use crate::worldgen::feature::{HeightmapType, Region};
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{AIR, LAVA, WATER};
use scaffolding_core::instance::block::{block_name, is_air, parse_state, with_property};
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// The state of a state string (`minecraft:oak_stairs[facing=north]`), or air if the string is
/// not valid. The states are parsed once.
pub fn st(text: &'static str) -> i32 {
	static CACHE: OnceLock<RwLock<HashMap<&'static str, i32>>> = OnceLock::new();
	let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
	if let Some(state) = cache.read().unwrap_or_else(|e| e.into_inner()).get(text) {
		return *state;
	}
	let state = parse_state(text).unwrap_or_else(|| {
		log::warn!("unknown structure block state {text}");
		AIR
	});
	cache.write().unwrap_or_else(|e| e.into_inner()).insert(text, state);
	state
}

/// `state.setValue(name, value)`, or the state if it has no such property.
pub fn with(state: i32, name: &str, value: &str) -> i32 {
	with_property(state, name, value).unwrap_or(state)
}

/// `Direction` as a property value.
pub fn dir_name(direction: Direction) -> &'static str {
	match direction {
		Direction::North => "north",
		Direction::East => "east",
		Direction::South => "south",
		Direction::West => "west",
	}
}

impl Direction {
	/// `getOpposite`.
	pub fn opposite(self) -> Self {
		match self {
			Self::North => Self::South,
			Self::South => Self::North,
			Self::East => Self::West,
			Self::West => Self::East,
		}
	}

	/// `getClockWise`.
	pub fn clockwise(self) -> Self {
		match self {
			Self::North => Self::East,
			Self::East => Self::South,
			Self::South => Self::West,
			Self::West => Self::North,
		}
	}

	/// `getCounterClockWise`.
	pub fn counter_clockwise(self) -> Self {
		self.clockwise().opposite()
	}

	/// `getStepX` and `getStepZ`.
	pub fn step(self) -> (i32, i32) {
		match self {
			Self::North => (0, -1),
			Self::South => (0, 1),
			Self::West => (-1, 0),
			Self::East => (1, 0),
		}
	}

	/// `get2DDataValue`: south 0, west 1, north 2, east 3.
	pub fn data_2d(self) -> usize {
		match self {
			Self::South => 0,
			Self::West => 1,
			Self::North => 2,
			Self::East => 3,
		}
	}

	/// `from2DDataValue`.
	pub fn from_data_2d(value: i32) -> Self {
		[Self::South, Self::West, Self::North, Self::East][value.rem_euclid(4) as usize]
	}
}

impl Rotation {
	/// `Rotation.rotate(Direction)`.
	pub fn rotate(self, direction: Direction) -> Direction {
		match self {
			Self::None => direction,
			Self::Clockwise90 => direction.clockwise(),
			Self::Clockwise180 => direction.opposite(),
			Self::Counterclockwise90 => direction.counter_clockwise(),
		}
	}

	/// `getRotated`: this rotation and then `other`.
	pub fn then(self, other: Self) -> Self {
		let index = |r: Self| Self::ALL.iter().position(|x| *x == r).unwrap_or(0);
		Self::ALL[(index(self) + index(other)) % 4]
	}
}

impl BoundingBox {
	/// `isInside(x, y, z)`.
	pub fn is_inside(&self, x: i32, y: i32, z: i32) -> bool {
		x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z && y >= self.min_y && y <= self.max_y
	}

	/// `makeBoundingBox`: the box of a piece of `width` x `height` x `depth` in a direction.
	pub fn oriented(x: i32, y: i32, z: i32, direction: Direction, width: i32, height: i32, depth: i32) -> Self {
		if direction.is_z_axis() {
			Self::new(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
		} else {
			Self::new(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
		}
	}

	/// `orientBox`: a box of a piece from its offset and size in the local frame of a direction.
	#[allow(clippy::too_many_arguments)]
	pub fn orient(footx: i32, footy: i32, footz: i32, offx: i32, offy: i32, offz: i32, width: i32, height: i32, depth: i32, direction: Direction) -> Self {
		match direction {
			Direction::North => Self::new(footx + offx, footy + offy, footz - depth + 1 + offz, footx + width - 1 + offx, footy + height - 1 + offy, footz + offz),
			Direction::South => Self::new(footx + offx, footy + offy, footz + offz, footx + width - 1 + offx, footy + height - 1 + offy, footz + depth - 1 + offz),
			Direction::West => Self::new(footx - depth + 1 + offz, footy + offy, footz + offx, footx + offz, footy + height - 1 + offy, footz + width - 1 + offx),
			Direction::East => Self::new(footx + offz, footy + offy, footz + offx, footx + depth - 1 + offz, footy + height - 1 + offy, footz + width - 1 + offx),
		}
	}

	/// `isCloseToChunk` of a piece box.
	pub fn is_close_to_chunk(&self, chunk_x: i32, chunk_z: i32, distance: i32) -> bool {
		let (x, z) = (chunk_x * 16, chunk_z * 16);
		self.intersects_xz(x - distance, z - distance, x + 15 + distance, z + 15 + distance)
	}
}

/// The common state of a piece: the box, the orientation, the mirror and rotation of the
/// orientation, and the generation depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceBase {
	pub bounding_box: BoundingBox,
	pub orientation: Option<Direction>,
	pub mirror: Mirror,
	pub rotation: Rotation,
	pub gen_depth: i32,
}

impl PieceBase {
	pub fn new(gen_depth: i32, bounding_box: BoundingBox, orientation: Option<Direction>) -> Self {
		let mut base = Self {
			bounding_box,
			orientation: None,
			mirror: Mirror::None,
			rotation: Rotation::None,
			gen_depth,
		};
		base.set_orientation(orientation);
		base
	}

	/// `setOrientation`.
	pub fn set_orientation(&mut self, orientation: Option<Direction>) {
		self.orientation = orientation;
		(self.mirror, self.rotation) = match orientation {
			Some(Direction::South) => (Mirror::LeftRight, Rotation::None),
			Some(Direction::West) => (Mirror::LeftRight, Rotation::Clockwise90),
			Some(Direction::East) => (Mirror::None, Rotation::Clockwise90),
			_ => (Mirror::None, Rotation::None),
		};
	}

	/// `getWorldX`.
	pub fn world_x(&self, x: i32, z: i32) -> i32 {
		let b = &self.bounding_box;
		match self.orientation {
			None => x,
			Some(Direction::North | Direction::South) => b.min_x + x,
			Some(Direction::West) => b.max_x - z,
			Some(Direction::East) => b.min_x + z,
		}
	}

	/// `getWorldY`.
	pub fn world_y(&self, y: i32) -> i32 {
		match self.orientation {
			None => y,
			Some(_) => y + self.bounding_box.min_y,
		}
	}

	/// `getWorldZ`.
	pub fn world_z(&self, x: i32, z: i32) -> i32 {
		let b = &self.bounding_box;
		match self.orientation {
			None => z,
			Some(Direction::North) => b.max_z - z,
			Some(Direction::South) => b.min_z + z,
			Some(Direction::West | Direction::East) => b.min_z + x,
		}
	}

	/// `getWorldPos`.
	pub fn world_pos(&self, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
		(self.world_x(x, z), self.world_y(y), self.world_z(x, z))
	}
}

/// `isReplaceableByStructures`.
pub fn is_replaceable_by_structures(state: i32) -> bool {
	is_air(state) || is_liquid(state) || matches!(block_name(state), Some("minecraft:glow_lichen" | "minecraft:seagrass" | "minecraft:tall_seagrass"))
}

/// `BlockState.liquid()`: a water or lava block (not a waterlogged block).
pub fn is_liquid(state: i32) -> bool {
	matches!(block_name(state), Some("minecraft:water" | "minecraft:lava"))
}

/// `isSolidRender`, as the feature code checks it: each face of the block is sturdy.
pub fn is_solid_render(state: i32) -> bool {
	use sandstone::protocol::packets::packet_parts::block::BlockFace;
	if matches!(block_name(state), Some(name) if name.ends_with("_leaves") || name.ends_with("glass") || name == "minecraft:spawner") {
		return false;
	}
	[BlockFace::Bottom, BlockFace::Top, BlockFace::North, BlockFace::South, BlockFace::West, BlockFace::East]
		.into_iter()
		.all(|face| scaffolding_core::instance::placement::is_face_sturdy(state, face))
}

/// The block helpers of `StructurePiece`. `can_be_replaced` is the hook that some pieces
/// override.
pub trait PieceOps {
	fn base(&self) -> &PieceBase;

	/// `canBeReplaced`.
	fn can_be_replaced(&self, _region: &Region, _x: i32, _y: i32, _z: i32, _chunk_box: &BoundingBox) -> bool {
		true
	}

	/// `placeBlock`: set a block at a local position, after the mirror and the rotation of the
	/// piece, if it is in the chunk box.
	fn place_block(&self, region: &mut Region, state: i32, x: i32, y: i32, z: i32, chunk_box: &BoundingBox) {
		let base = self.base();
		let (wx, wy, wz) = base.world_pos(x, y, z);
		if !chunk_box.is_inside(wx, wy, wz) || !self.can_be_replaced(region, x, y, z, chunk_box) {
			return;
		}
		let state = rotate_state(mirror_state(state, base.mirror), base.rotation);
		region.set_block(wx, wy, wz, state);
		if crate::worldgen::reference::has_fluid(region.block(wx, wy, wz)) {
			region.schedule_fluid_tick(wx, wy, wz);
		}
		if is_shape_check_block(state) {
			region.mark_post_processing(wx, wy, wz);
		}
	}

	/// `getBlock`: air outside the chunk box.
	fn get_block(&self, region: &Region, x: i32, y: i32, z: i32, chunk_box: &BoundingBox) -> i32 {
		let (wx, wy, wz) = self.base().world_pos(x, y, z);
		if chunk_box.is_inside(wx, wy, wz) {
			region.block(wx, wy, wz)
		} else {
			AIR
		}
	}

	/// `isInterior`: the block above is under the `OCEAN_FLOOR_WG` height.
	fn is_interior(&self, region: &mut Region, x: i32, y: i32, z: i32, chunk_box: &BoundingBox) -> bool {
		let (wx, wy, wz) = self.base().world_pos(x, y + 1, z);
		chunk_box.is_inside(wx, wy, wz) && wy < region.height_at(HeightmapType::OceanFloorWg, wx, wz)
	}

	/// `generateAirBox`.
	#[allow(clippy::too_many_arguments)]
	fn generate_air_box(&self, region: &mut Region, chunk_box: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					self.place_block(region, AIR, x, y, z, chunk_box);
				}
			}
		}
	}

	/// `generateBox` with an edge and a fill state.
	#[allow(clippy::too_many_arguments)]
	fn generate_box(&self, region: &mut Region, chunk_box: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, edge: i32, fill: i32, skip_air: bool) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					if skip_air && is_air(self.get_block(region, x, y, z, chunk_box)) {
						continue;
					}
					let state = if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
						fill
					} else {
						edge
					};
					self.place_block(region, state, x, y, z, chunk_box);
				}
			}
		}
	}

	/// `generateBox` of a box.
	fn generate_box_of(&self, region: &mut Region, chunk_box: &BoundingBox, b: &BoundingBox, edge: i32, fill: i32, skip_air: bool) {
		self.generate_box(region, chunk_box, b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z, edge, fill, skip_air);
	}

	/// `generateBox` with a `BlockSelector`: `select(random, edge)` gives the state of each block.
	#[allow(clippy::too_many_arguments)]
	fn generate_box_with<R: RandomSource>(
		&self,
		region: &mut Region,
		chunk_box: &BoundingBox,
		x0: i32,
		y0: i32,
		z0: i32,
		x1: i32,
		y1: i32,
		z1: i32,
		skip_air: bool,
		random: &mut R,
		select: &dyn Fn(&mut R, bool) -> i32,
	) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					if skip_air && is_air(self.get_block(region, x, y, z, chunk_box)) {
						continue;
					}
					let edge = y == y0 || y == y1 || x == x0 || x == x1 || z == z0 || z == z1;
					let state = select(random, edge);
					self.place_block(region, state, x, y, z, chunk_box);
				}
			}
		}
	}

	/// `generateMaybeBox`.
	#[allow(clippy::too_many_arguments)]
	fn generate_maybe_box(
		&self,
		region: &mut Region,
		chunk_box: &BoundingBox,
		random: &mut impl RandomSource,
		probability: f32,
		x0: i32,
		y0: i32,
		z0: i32,
		x1: i32,
		y1: i32,
		z1: i32,
		edge: i32,
		fill: i32,
		skip_air: bool,
		has_to_be_inside: bool,
	) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					if random.next_float() > probability {
						continue;
					}
					if skip_air && is_air(self.get_block(region, x, y, z, chunk_box)) {
						continue;
					}
					if has_to_be_inside && !self.is_interior(region, x, y, z, chunk_box) {
						continue;
					}
					let state = if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
						fill
					} else {
						edge
					};
					self.place_block(region, state, x, y, z, chunk_box);
				}
			}
		}
	}

	/// `maybeGenerateBlock`.
	#[allow(clippy::too_many_arguments)]
	fn maybe_generate_block(&self, region: &mut Region, chunk_box: &BoundingBox, random: &mut impl RandomSource, probability: f32, x: i32, y: i32, z: i32, state: i32) {
		if random.next_float() < probability {
			self.place_block(region, state, x, y, z, chunk_box);
		}
	}

	/// `generateUpperHalfSphere`.
	#[allow(clippy::too_many_arguments)]
	fn generate_upper_half_sphere(&self, region: &mut Region, chunk_box: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, fill: i32, skip_air: bool) {
		let diag_x = (x1 - x0 + 1) as f32;
		let diag_y = (y1 - y0 + 1) as f32;
		let diag_z = (z1 - z0 + 1) as f32;
		let cx = x0 as f32 + diag_x / 2.0;
		let cz = z0 as f32 + diag_z / 2.0;
		for y in y0..=y1 {
			let ny = (y - y0) as f32 / diag_y;
			for x in x0..=x1 {
				let nx = (x as f32 - cx) / (diag_x * 0.5);
				for z in z0..=z1 {
					let nz = (z as f32 - cz) / (diag_z * 0.5);
					if skip_air && is_air(self.get_block(region, x, y, z, chunk_box)) {
						continue;
					}
					let dist = nx * nx + ny * ny + nz * nz;
					if dist <= 1.05 {
						self.place_block(region, fill, x, y, z, chunk_box);
					}
				}
			}
		}
	}

	/// `fillColumnDown`: from a local position down, while the block is replaceable.
	fn fill_column_down(&self, region: &mut Region, state: i32, x: i32, start_y: i32, z: i32, chunk_box: &BoundingBox) {
		let (wx, mut wy, wz) = self.base().world_pos(x, start_y, z);
		if !chunk_box.is_inside(wx, wy, wz) {
			return;
		}
		while is_replaceable_by_structures(region.block(wx, wy, wz)) && wy > region.min_y() + 1 {
			region.set_block(wx, wy, wz, state);
			wy -= 1;
		}
	}

	/// `createChest` at a local position, with a loot table.
	#[allow(clippy::too_many_arguments)]
	fn create_chest(&self, region: &mut Region, chunk_box: &BoundingBox, random: &mut impl RandomSource, x: i32, y: i32, z: i32, table: &str) -> bool {
		let pos = self.base().world_pos(x, y, z);
		create_chest_at(region, chunk_box, random, pos, None, table)
	}

	/// `createDispenser`.
	#[allow(clippy::too_many_arguments)]
	fn create_dispenser(&self, region: &mut Region, chunk_box: &BoundingBox, random: &mut impl RandomSource, x: i32, y: i32, z: i32, facing: Direction, table: &str) -> bool {
		let (wx, wy, wz) = self.base().world_pos(x, y, z);
		if !chunk_box.is_inside(wx, wy, wz) || block_name(region.block(wx, wy, wz)) == Some("minecraft:dispenser") {
			return false;
		}
		self.place_block(region, with(st("minecraft:dispenser"), "facing", dir_name(facing)), x, y, z, chunk_box);
		if block_name(region.block(wx, wy, wz)) == Some("minecraft:dispenser") {
			region.set_loot_table(wx, wy, wz, random, table);
		}
		true
	}
}

/// `createChest` at a world position: a chest facing away from its one solid neighbor
/// (`reorient`), or `state` if it is given, with a loot table and a seed from the random.
pub fn create_chest_at(region: &mut Region, chunk_box: &BoundingBox, random: &mut impl RandomSource, pos: (i32, i32, i32), state: Option<i32>, table: &str) -> bool {
	let (x, y, z) = pos;
	if !chunk_box.is_inside(x, y, z) || block_name(region.block(x, y, z)) == Some("minecraft:chest") {
		return false;
	}
	let state = state.unwrap_or_else(|| {
		let facing = crate::worldgen::feature::cave::chest_facing(region, pos);
		with(st("minecraft:chest"), "facing", scaffolding_core::instance::block::face_name(facing))
	});
	if region.set_block(x, y, z, state) && block_name(state) == Some("minecraft:chest") {
		region.set_loot_table(x, y, z, random, table);
	}
	true
}

/// True for water and lava blocks (`BuriedTreasurePiece.isLiquid`).
pub fn is_water_or_lava(state: i32) -> bool {
	let first = scaffolding_core::instance::block::block_info(state).map(|b| b.first_id);
	first == Some(WATER) || first == Some(LAVA)
}

/// Vanilla `StructurePiece.SHAPE_CHECK_BLOCKS`: the blocks that a piece marks for the shape
/// updates of the postprocessing.
fn is_shape_check_block(state: i32) -> bool {
	matches!(
		block_name(state),
		Some(
			"minecraft:nether_brick_fence"
				| "minecraft:torch"
				| "minecraft:wall_torch"
				| "minecraft:oak_fence"
				| "minecraft:spruce_fence"
				| "minecraft:dark_oak_fence"
				| "minecraft:pale_oak_fence"
				| "minecraft:acacia_fence"
				| "minecraft:birch_fence"
				| "minecraft:jungle_fence"
				| "minecraft:ladder"
				| "minecraft:iron_bars"
		)
	)
}
