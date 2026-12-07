//! Blocks that connect to their neighbors: fences, walls, glass panes, bars and stairs.

use super::{BlockReader, facing, get, is_true, set, set_bool, set_facing, short_name, waterlog};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, HORIZONTAL_FACES, block_info, face_name, horizontal_facing, opposite, property, rotate_clockwise, rotate_counter_clockwise};
use scaffolding_core::instance::placement::{BlockPlacementRule, PlacementState, UpdateState, face_covers, is_face_sturdy};

/// Blocks that do not connect to fences, walls and panes, also with a full face (vanilla
/// `isExceptionForConnection`).
fn is_exception(state: i32) -> bool {
	let name = short_name(state);
	name.ends_with("_leaves") || name.ends_with("shulker_box") || matches!(name, "barrier" | "carved_pumpkin" | "jack_o_lantern" | "melon" | "pumpkin")
}

pub(crate) fn is_fence(state: i32) -> bool {
	short_name(state).ends_with("_fence") && property(state, "north").is_some()
}

pub(crate) fn is_fence_gate(state: i32) -> bool {
	short_name(state).ends_with("_fence_gate")
}

/// True for walls: the sides are `none`, `low` or `tall`.
pub(crate) fn is_wall(state: i32) -> bool {
	block_info(state).is_some_and(|b| b.properties.iter().any(|(name, values)| *name == "north" && values.contains(&"low")))
}

/// True for glass panes and bars (vanilla `IronBarsBlock`).
fn is_pane(state: i32) -> bool {
	let name = short_name(state);
	(name.ends_with("_pane") || name.ends_with("_bars")) && property(state, "north").is_some()
}

fn is_x_axis(face: BlockFace) -> bool {
	matches!(face, BlockFace::West | BlockFace::East)
}

/// True if a fence gate connects to a block on its `side` (the gate is across that side).
fn gate_connects(gate: i32, side: BlockFace) -> bool {
	facing(gate).is_some_and(|f| is_x_axis(f) == is_x_axis(rotate_clockwise(side)))
}

/// The neighbor on `side` and true if its face to this block is sturdy and connects.
fn neighbor(instance: &dyn BlockReader, pos: BlockPos, side: BlockFace) -> (i32, bool) {
	let state = get(instance, pos.relative(side));
	(state, !is_exception(state) && is_face_sturdy(state, opposite(side)))
}

fn fence_state(instance: &dyn BlockReader, pos: BlockPos, mut state: i32) -> i32 {
	let wooden = short_name(state) != "nether_brick_fence";
	for side in HORIZONTAL_FACES {
		let (n, sturdy) = neighbor(instance, pos, side);
		let connects = sturdy || (is_fence(n) && (short_name(n) != "nether_brick_fence") == wooden) || (is_fence_gate(n) && gate_connects(n, side));
		state = set_bool(state, face_name(side), connects);
	}
	state
}

/// Fences connect to fences of the same kind (wood or nether brick), to fence gates and to full
/// faces.
pub struct FenceRule;

impl BlockPlacementRule for FenceRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(waterlog(state, fence_state(state.instance, state.position, state.block)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		fence_state(state.instance, state.position, state.block)
	}
}

fn pane_state(instance: &dyn BlockReader, pos: BlockPos, mut state: i32) -> i32 {
	for side in HORIZONTAL_FACES {
		let (n, sturdy) = neighbor(instance, pos, side);
		state = set_bool(state, face_name(side), sturdy || is_pane(n) || is_wall(n));
	}
	state
}

/// Glass panes and bars connect to panes, bars, walls and full faces.
pub struct PaneRule;

impl BlockPlacementRule for PaneRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(waterlog(state, pane_state(state.instance, state.position, state.block)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		pane_state(state.instance, state.position, state.block)
	}
}

/// The part of the bottom face of the block above that makes a wall side tall, as
/// `[min_x, min_z, max_x, max_z]` (vanilla `TEST_SHAPE_*`).
fn side_test(side: BlockFace) -> [f64; 4] {
	let p = |v: f64| v / 16.0;
	match side {
		BlockFace::North => [p(7.0), p(0.0), p(9.0), p(9.0)],
		BlockFace::South => [p(7.0), p(7.0), p(9.0), p(16.0)],
		BlockFace::West => [p(0.0), p(7.0), p(9.0), p(9.0)],
		BlockFace::East => [p(7.0), p(7.0), p(16.0), p(9.0)],
		_ => [p(7.0), p(7.0), p(9.0), p(9.0)],
	}
}

/// Blocks on top of a wall that need its post (vanilla tag `wall_post_override`).
fn is_post_override(state: i32) -> bool {
	let name = short_name(state);
	let wall = name.contains("_wall_");
	!wall && (name.ends_with("torch") || name.ends_with("_sign") || name.ends_with("_banner") || name.ends_with("_pressure_plate") || name == "tripwire")
}

fn wall_state(instance: &dyn BlockReader, pos: BlockPos, mut state: i32) -> i32 {
	let above = get(instance, pos.offset(0, 1, 0));
	let mut sides = ["none"; 4];
	for (i, side) in HORIZONTAL_FACES.into_iter().enumerate() {
		let (n, sturdy) = neighbor(instance, pos, side);
		let connects = is_wall(n) || sturdy || is_pane(n) || (is_fence_gate(n) && gate_connects(n, side));
		let height = if !connects {
			"none"
		} else if face_covers(above, BlockFace::Bottom, side_test(side)) {
			"tall"
		} else {
			"low"
		};
		sides[i] = height;
		state = set(state, face_name(side), height);
	}
	let [north, east, south, west] = sides;
	state = set_bool(state, "up", raise_post(above, north, east, south, west));
	state
}

/// Vanilla `WallBlock.shouldRaisePost`.
fn raise_post(above: i32, north: &str, east: &str, south: &str, west: &str) -> bool {
	if is_wall(above) && is_true(above, "up") {
		return true;
	}
	let none = |s: &str| s == "none";
	let corner = (none(north) && none(south) && none(west) && none(east)) || none(north) != none(south) || none(west) != none(east);
	if corner {
		return true;
	}
	if (north == "tall" && south == "tall") || (east == "tall" && west == "tall") {
		return false;
	}
	is_post_override(above) || face_covers(above, BlockFace::Bottom, side_test(BlockFace::Top))
}

/// Walls connect to walls, panes, bars, fence gates and full faces. A side is tall under a block,
/// and the post goes up at a corner or an end.
pub struct WallRule;

impl BlockPlacementRule for WallRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(waterlog(state, wall_state(state.instance, state.position, state.block)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		wall_state(state.instance, state.position, state.block)
	}
}

fn is_stairs(state: i32) -> bool {
	short_name(state).ends_with("_stairs") && property(state, "shape").is_some()
}

/// True if the stairs at `pos.relative(side)` do not stop a corner (vanilla `canTakeShape`).
fn can_take_shape(instance: &dyn BlockReader, pos: BlockPos, state: i32, side: BlockFace) -> bool {
	let n = get(instance, pos.relative(side));
	!is_stairs(n) || facing(n) != facing(state) || property(n, "half") != property(state, "half")
}

/// Vanilla `StairBlock.getStairsShape`.
fn stairs_shape(instance: &dyn BlockReader, pos: BlockPos, state: i32) -> &'static str {
	let Some(face) = facing(state) else { return "straight" };
	let half = property(state, "half");
	let behind = get(instance, pos.relative(face));
	if is_stairs(behind)
		&& property(behind, "half") == half
		&& let Some(behind_face) = facing(behind)
		&& is_x_axis(behind_face) != is_x_axis(face)
		&& can_take_shape(instance, pos, state, opposite(behind_face))
	{
		return if behind_face == rotate_counter_clockwise(face) {
			"outer_left"
		} else {
			"outer_right"
		};
	}
	let front = get(instance, pos.relative(opposite(face)));
	if is_stairs(front)
		&& property(front, "half") == half
		&& let Some(front_face) = facing(front)
		&& is_x_axis(front_face) != is_x_axis(face)
		&& can_take_shape(instance, pos, state, front_face)
	{
		return if front_face == rotate_counter_clockwise(face) {
			"inner_left"
		} else {
			"inner_right"
		};
	}
	"straight"
}

/// Stairs face the way the player looks, go to the top or bottom half of the block from the
/// crosshair, and make corners with other stairs.
pub struct StairsRule;

impl BlockPlacementRule for StairsRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let top = state.face == BlockFace::Bottom || (state.face != BlockFace::Top && state.click_in_block().y > 0.5);
		let block = set_facing(state.block, horizontal_facing(state.yaw));
		let block = set(
			block,
			"half",
			if top {
				"top"
			} else {
				"bottom"
			},
		);
		let block = set(block, "shape", stairs_shape(state.instance, state.position, block));
		Some(waterlog(state, block))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		set(state.block, "shape", stairs_shape(state.instance, state.position, state.block))
	}
}

/// The state of a fence, pane, bar, wall or stairs block after its neighbors changed (vanilla
/// `updateShape` for each side), or `None` for another block.
pub(crate) fn neighbor_update(reader: &dyn BlockReader, pos: BlockPos, state: i32) -> Option<i32> {
	if is_fence(state) {
		Some(fence_state(reader, pos, state))
	} else if is_pane(state) {
		Some(pane_state(reader, pos, state))
	} else if is_wall(state) {
		Some(wall_state(reader, pos, state))
	} else if is_stairs(state) {
		Some(set(state, "shape", stairs_shape(reader, pos, state)))
	} else {
		None
	}
}
