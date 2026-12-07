//! Blocks with more than one part: beds, tall plants and double chests.

use super::{facing, get, is_replaceable, same_block, set, set_facing, waterlog};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, horizontal_facing, opposite, property, rotate_clockwise, rotate_counter_clockwise};
use scaffolding_core::instance::placement::{BlockPlacementRule, PlacementState, UpdateState, UseState};

/// Beds: the foot at the clicked position and the head one block in the direction that the
/// player looks. A part with no other part breaks.
pub struct BedRule;

impl BedRule {
	/// The direction from a part to the other part.
	fn to_other(state: i32) -> Option<BlockFace> {
		let face = facing(state)?;
		Some(if property(state, "part") == Some("head") {
			opposite(face)
		} else {
			face
		})
	}
}

impl BlockPlacementRule for BedRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(set(set_facing(state.block, horizontal_facing(state.yaw)), "part", "foot"))
	}

	fn other_parts(&self, state: &PlacementState, block: i32) -> Vec<(BlockPos, i32)> {
		let Some(face) = facing(block) else { return Vec::new() };
		vec![(state.position.relative(face), set(block, "part", "head"))]
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let Some(toward) = Self::to_other(state.block) else { return state.block };
		let other = get(state.instance, state.position.relative(toward));
		let paired = same_block(other, state.block) && property(other, "part") != property(state.block, "part") && facing(other) == facing(state.block);
		if paired {
			state.block
		} else {
			AIR
		}
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		// TODO: sleep. Like vanilla, a click on a bed does not place the item in the hand.
		Some(state.block)
	}
}

/// Tall plants (tall grass, sunflowers, pitcher plants): two blocks, the lower half at the
/// clicked position. A half with no other half breaks, and the plant breaks with the block under
/// it.
pub struct DoublePlantRule;

impl BlockPlacementRule for DoublePlantRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		if is_replaceable(get(state.instance, state.position.offset(0, -1, 0))) {
			return None;
		}
		// Small dripleaf faces the player.
		let block = set_facing(state.block, opposite(horizontal_facing(state.yaw)));
		Some(waterlog(state, set(block, "half", "lower")))
	}

	fn other_parts(&self, state: &PlacementState, block: i32) -> Vec<(BlockPos, i32)> {
		// The upper half is in water only if its own position has water.
		let upper = set(block, "half", "upper");
		let upper = super::set_bool(upper, "waterlogged", false);
		vec![(state.position.offset(0, 1, 0), upper)]
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let lower = property(state.block, "half") == Some("lower");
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
		if !same_block(other, state.block) || property(other, "half") == property(state.block, "half") {
			return AIR;
		}
		if lower && is_replaceable(get(state.instance, state.position.offset(0, -1, 0))) {
			return AIR;
		}
		state.block
	}
}

fn chest_type(state: i32) -> &'static str {
	property(state, "type").unwrap_or("single")
}

/// The direction from a chest half to its other half (vanilla `getConnectedDirection`).
fn connected_direction(state: i32) -> Option<BlockFace> {
	let face = facing(state)?;
	match chest_type(state) {
		"left" => Some(rotate_clockwise(face)),
		"right" => Some(rotate_counter_clockwise(face)),
		_ => None,
	}
}

/// A single chest next to `pos` on `side` that faces `face` and can join a chest at `pos`.
fn partner(state: &PlacementState, side: BlockFace, face: BlockFace) -> bool {
	let n = get(state.instance, state.position.relative(side));
	same_block(n, state.block) && chest_type(n) == "single" && facing(n) == Some(face)
}

/// Chests face the player and join a single chest next to them with the same facing. A sneaking
/// player places a single chest, or joins the clicked chest.
pub struct ChestRule;

impl BlockPlacementRule for ChestRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let mut face = opposite(horizontal_facing(state.yaw));
		let mut kind = "single";
		let side_click = !matches!(state.face, BlockFace::Top | BlockFace::Bottom);
		if side_click && state.sneaking {
			// Join the clicked chest, if it is single and not in a line with the click.
			let toward = opposite(state.face);
			let clicked = get(state.instance, state.position.relative(toward));
			if same_block(clicked, state.block)
				&& chest_type(clicked) == "single"
				&& let Some(clicked_face) = facing(clicked)
				&& clicked_face != state.face
				&& clicked_face != toward
			{
				face = clicked_face;
				kind = if rotate_counter_clockwise(clicked_face) == toward {
					"right"
				} else {
					"left"
				};
			}
		}
		if kind == "single" && !state.sneaking {
			if partner(state, rotate_clockwise(face), face) {
				kind = "left";
			} else if partner(state, rotate_counter_clockwise(face), face) {
				kind = "right";
			}
		}
		let block = set(set_facing(state.block, face), "type", kind);
		Some(waterlog(state, block))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let block = state.block;
		let Some(face) = facing(block) else { return block };
		if let Some(toward) = connected_direction(block) {
			// Stay double only while the other half is there.
			let other = get(state.instance, state.position.relative(toward));
			let paired = same_block(other, block) && facing(other) == Some(face) && connected_direction(other) == Some(opposite(toward));
			return if paired {
				block
			} else {
				set(block, "type", "single")
			};
		}
		// A single chest joins a new half that points at it.
		for (side, kind) in [(rotate_clockwise(face), "left"), (rotate_counter_clockwise(face), "right")] {
			let other = get(state.instance, state.position.relative(side));
			if same_block(other, block) && facing(other) == Some(face) && connected_direction(other) == Some(opposite(side)) {
				return set(block, "type", kind);
			}
		}
		block
	}
}
