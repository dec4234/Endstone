//! Blocks that a player opens and closes: doors, trapdoors and fence gates.

use super::connect::is_wall;
use super::{facing, get, is_true, same_block, set, set_bool, set_facing, short_name, waterlog};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, face_offset, horizontal_facing, is_horizontal, opposite, property, rotate_clockwise, rotate_counter_clockwise};
use scaffolding_core::instance::placement::{BlockPlacementRule, PlacementState, UpdateState, UseState, is_face_sturdy, is_full_block};

fn toggle(state: i32, name: &str) -> i32 {
	set_bool(state, name, !is_true(state, name))
}

fn is_lower(state: i32) -> bool {
	property(state, "half") == Some("lower")
}

/// Vanilla `DoorBlock.getHinge`: the hinge goes on the side with full blocks, next to another
/// door so that the two doors open as a pair, or else on the side of the crosshair.
fn door_hinge(state: &PlacementState, face: BlockFace) -> &'static str {
	let instance = state.instance;
	let pos = state.position;
	let above = pos.offset(0, 1, 0);
	let (left, right) = (rotate_counter_clockwise(face), rotate_clockwise(face));
	let full = |p: BlockPos| is_full_block(get(instance, p)) as i32;
	let solid = full(pos.relative(right)) + full(above.relative(right)) - full(pos.relative(left)) - full(above.relative(left));
	let door = |side: BlockFace| {
		let n = get(instance, pos.relative(side));
		same_block(n, state.block) && is_lower(n)
	};
	let (door_left, door_right) = (door(left), door(right));
	if (door_left && !door_right) || solid > 0 {
		return "right";
	}
	if (door_right && !door_left) || solid < 0 {
		return "left";
	}
	let (step_x, _, step_z) = face_offset(face);
	let click = state.click_in_block();
	let left_side = (step_x >= 0 || click.z >= 0.5) && (step_x <= 0 || click.z <= 0.5) && (step_z >= 0 || click.x <= 0.5) && (step_z <= 0 || click.x >= 0.5);
	if left_side {
		"left"
	} else {
		"right"
	}
}

/// Doors: two blocks, the lower half at the clicked position. They face the way the player
/// looks. Use opens and closes both halves (not iron doors). A half with no other half, or a
/// door with no sturdy block under it, breaks.
pub struct DoorRule;

impl BlockPlacementRule for DoorRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let below = get(state.instance, state.position.offset(0, -1, 0));
		if !is_face_sturdy(below, BlockFace::Top) {
			return None;
		}
		let face = horizontal_facing(state.yaw);
		let block = set_facing(state.block, face);
		let block = set(block, "hinge", door_hinge(state, face));
		let block = set_bool(set_bool(block, "open", false), "powered", false);
		Some(set(block, "half", "lower"))
	}

	fn other_parts(&self, state: &PlacementState, block: i32) -> Vec<(BlockPos, i32)> {
		vec![(state.position.offset(0, 1, 0), set(block, "half", "upper"))]
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let lower = is_lower(state.block);
		// The other half: a door of the same kind with the other half. Copy its facing, hinge
		// and open state, so that both halves open together.
		let other = get(
			state.instance,
			state.position.offset(
				0,
				if lower {
					1
				} else {
					-1
				},
				0,
			),
		);
		if !same_block(other, state.block) || is_lower(other) == lower {
			return AIR;
		}
		if lower && !is_face_sturdy(get(state.instance, state.position.offset(0, -1, 0)), BlockFace::Top) {
			return AIR;
		}
		set(
			other,
			"half",
			if lower {
				"lower"
			} else {
				"upper"
			},
		)
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		(short_name(state.block) != "iron_door").then(|| toggle(state.block, "open"))
	}
}

/// Trapdoors: a click on a side puts the trapdoor at the top or bottom of the block from the
/// crosshair. A click on the top or bottom face uses the other half. Use opens and closes it
/// (not iron trapdoors).
pub struct TrapdoorRule;

impl BlockPlacementRule for TrapdoorRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let (face, top) = if is_horizontal(state.face) {
			(state.face, state.click_in_block().y > 0.5)
		} else {
			(opposite(horizontal_facing(state.yaw)), state.face == BlockFace::Bottom)
		};
		let block = set_facing(state.block, face);
		let block = set(
			block,
			"half",
			if top {
				"top"
			} else {
				"bottom"
			},
		);
		let block = set_bool(set_bool(block, "open", false), "powered", false);
		Some(waterlog(state, block))
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		(short_name(state.block) != "iron_trapdoor").then(|| toggle(state.block, "open"))
	}
}

/// True if the gate is between two walls (vanilla `in_wall`): its hinges are lower.
fn gate_in_wall(state: &UpdateState) -> bool {
	let Some(face) = facing(state.block) else { return false };
	let side = rotate_clockwise(face);
	is_wall(get(state.instance, state.position.relative(side))) || is_wall(get(state.instance, state.position.relative(opposite(side))))
}

/// Fence gates face the way the player looks. Use opens the gate away from the player.
pub struct FenceGateRule;

impl BlockPlacementRule for FenceGateRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let block = set_facing(state.block, horizontal_facing(state.yaw));
		let block = set_bool(set_bool(block, "open", false), "powered", false);
		let update = UpdateState {
			instance: state.instance,
			position: state.position,
			block,
			from_face: BlockFace::Top,
		};
		Some(set_bool(block, "in_wall", gate_in_wall(&update)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		set_bool(state.block, "in_wall", gate_in_wall(state))
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		if is_true(state.block, "open") {
			return Some(set_bool(state.block, "open", false));
		}
		let look = horizontal_facing(state.yaw);
		let block = if facing(state.block) == Some(opposite(look)) {
			set_facing(state.block, look)
		} else {
			state.block
		};
		Some(set_bool(block, "open", true))
	}
}
