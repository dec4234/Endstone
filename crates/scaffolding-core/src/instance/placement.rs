//! Placement rules: the state of some blocks depends on their neighbors (walls, fences, stairs)
//! or on how the player placed them (the facing of a furnace). The core has only the trait, the
//! registry and some shape helpers. `scaffolding-vanilla` has the vanilla rules.

use crate::instance::Instance;
use crate::instance::block::{BlockPos, block_by_name, block_index};
use crate::player::{Hand, Vec3};
use sandstone::protocol::game::world::block_physics::collision_shape;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use std::collections::HashMap;

/// What a placement rule knows about a block that a player places.
pub struct PlacementState<'a> {
	pub instance: &'a Instance,
	/// The position of the new block.
	pub position: BlockPos,
	/// The state from the item (the default state of the block).
	pub block: i32,
	/// The face of the block that the player clicked.
	pub face: BlockFace,
	/// The position of the crosshair on the clicked face, from 0 to 1 on each axis. It is
	/// relative to the clicked block (`position.relative(opposite(face))`), not to `position`.
	pub cursor: Vec3,
	/// The position of the feet of the player.
	pub player_position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	/// True if the player sneaks. For example, a sneaking player places a chest that does not
	/// join the chest next to it.
	pub sneaking: bool,
}

impl PlacementState<'_> {
	/// The block that the player clicked.
	pub fn against(&self) -> BlockPos {
		self.position.relative(crate::instance::block::opposite(self.face))
	}

	/// The crosshair position relative to the new block (vanilla `clickLocation - pos`). Each
	/// axis is from -1 to 2.
	pub fn click_in_block(&self) -> Vec3 {
		let against = self.against();
		Vec3::new(
			self.cursor.x + (against.x - self.position.x) as f64,
			self.cursor.y + (against.y - self.position.y) as f64,
			self.cursor.z + (against.z - self.position.z) as f64,
		)
	}
}

/// What a placement rule knows about a block when a neighbor changes.
pub struct UpdateState<'a> {
	pub instance: &'a Instance,
	pub position: BlockPos,
	/// The current state of the block.
	pub block: i32,
	/// The face of this block that touches the neighbor that changed.
	pub from_face: BlockFace,
}

/// What a placement rule knows about a block that a player uses (right clicks).
pub struct UseState<'a> {
	pub instance: &'a Instance,
	pub position: BlockPos,
	/// The current state of the block.
	pub block: i32,
	/// The face that the player clicked.
	pub face: BlockFace,
	/// The position of the crosshair on the clicked face, from 0 to 1 on each axis.
	pub cursor: Vec3,
	pub hand: Hand,
	/// The position of the feet of the player.
	pub player_position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
}

/// The rule for one block. Register it with `ctx.placement_rules.register`.
pub trait BlockPlacementRule: Send {
	/// The state to place, or `None` to refuse the placement. The default keeps the state.
	///
	/// The state can be of another block. For example, a torch placed on a wall becomes a wall
	/// torch. Register a rule for the other block too if it must change with its neighbors.
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(state.block)
	}

	/// The other blocks that go with the new block `block` (the result of `block_place`), for
	/// example the upper half of a door or the head of a bed. The server places all of them, or
	/// none of them if one position does not have air, water or lava. The default has none.
	fn other_parts(&self, _state: &PlacementState, _block: i32) -> Vec<(BlockPos, i32)> {
		Vec::new()
	}

	/// The new state after a neighbor changed. The default keeps the state. Return air to remove
	/// the block, for example a torch with no block behind it, or the other half of a door.
	fn block_update(&self, state: &UpdateState) -> i32 {
		state.block
	}

	/// A player uses the block (a right click). Return the new state (it can be the same state)
	/// if the block uses the click, for example a door that opens. Then the player does not place
	/// the item in the hand. The default returns `None`: the click places the item.
	fn block_use(&self, _state: &UseState) -> Option<i32> {
		None
	}
}

/// The placement rules by block.
#[derive(Default)]
pub struct PlacementRules {
	rules: HashMap<usize, Box<dyn BlockPlacementRule>>,
}

impl PlacementRules {
	pub fn new() -> Self {
		Self::default()
	}

	/// Use `rule` for all states of the block `name` (`minecraft:oak_fence` or `oak_fence`).
	/// A second rule for the same block replaces the first. Returns false if the block is unknown.
	pub fn register(&mut self, name: &str, rule: impl BlockPlacementRule + 'static) -> bool {
		let Some(info) = block_by_name(name) else { return false };
		let index = block_index(info.first_id).expect("a block owns its first state");
		self.rules.insert(index, Box::new(rule));
		true
	}

	/// The rule for the block that owns a state.
	pub fn get(&self, state: i32) -> Option<&dyn BlockPlacementRule> {
		block_index(state).and_then(|i| self.rules.get(&i)).map(|r| r.as_ref())
	}

	/// True if the block that owns `state` has a rule.
	pub fn contains(&self, state: i32) -> bool {
		self.get(state).is_some()
	}

	pub fn is_empty(&self) -> bool {
		self.rules.is_empty()
	}

	/// The number of blocks with a rule.
	pub fn len(&self) -> usize {
		self.rules.len()
	}
}

const FULL: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];

/// The collision boxes of a state. A state that sandstone does not know is a full block.
fn shape(state: i32) -> &'static [[f64; 6]] {
	collision_shape(state).unwrap_or(FULL)
}

/// True if the collision shape of `state` is one full block (vanilla
/// `isCollisionShapeFullBlock`).
pub fn is_full_block(state: i32) -> bool {
	shape(state) == FULL
}

/// True if the collision shape of `state` touches the whole `face` (vanilla `isFaceSturdy`). A
/// torch, a sign or a button can hang on a sturdy face, and a fence connects to it.
pub fn is_face_sturdy(state: i32, face: BlockFace) -> bool {
	face_covers(state, face, [0.0, 0.0, 1.0, 1.0])
}

/// True if the collision shape of `state` touches the center of `face` (vanilla
/// `canSupportCenter`). A standing torch or a lantern needs this.
pub fn can_support_center(state: i32, face: BlockFace) -> bool {
	face_covers(state, face, [7.0 / 16.0, 7.0 / 16.0, 9.0 / 16.0, 9.0 / 16.0])
}

/// True if the collision shape of `state` touches all of `region` on `face`. `region` is
/// `[min_a, min_b, max_a, max_b]` from 0 to 1, where `(a, b)` is `(x, z)` for the top and the
/// bottom, `(x, y)` for north and south, and `(z, y)` for west and east. The check uses points
/// 1/16 block apart, the size of one pixel.
pub fn face_covers(state: i32, face: BlockFace, region: [f64; 4]) -> bool {
	let boxes = shape(state);
	if boxes.is_empty() {
		return false;
	}
	// For each box: (touches the face, min a, min b, max a, max b).
	let touching: Vec<[f64; 4]> = boxes
		.iter()
		.filter_map(|&[min_x, min_y, min_z, max_x, max_y, max_z]| {
			let (touches, a, b) = match face {
				BlockFace::Bottom => (min_y <= 0.0 && max_y > 0.0, (min_x, max_x), (min_z, max_z)),
				BlockFace::Top => (max_y >= 1.0 && min_y < 1.0, (min_x, max_x), (min_z, max_z)),
				BlockFace::North => (min_z <= 0.0 && max_z > 0.0, (min_x, max_x), (min_y, max_y)),
				BlockFace::South => (max_z >= 1.0 && min_z < 1.0, (min_x, max_x), (min_y, max_y)),
				BlockFace::West => (min_x <= 0.0 && max_x > 0.0, (min_z, max_z), (min_y, max_y)),
				BlockFace::East => (max_x >= 1.0 && min_x < 1.0, (min_z, max_z), (min_y, max_y)),
			};
			touches.then_some([a.0, b.0, a.1, b.1])
		})
		.collect();
	if touching.is_empty() {
		return false;
	}
	const STEP: f64 = 1.0 / 16.0;
	let points = |min: f64, max: f64| {
		let first = (min / STEP).round() as i32;
		let last = (max / STEP).round() as i32;
		(first..last.max(first + 1)).map(|i| (i as f64 + 0.5) * STEP)
	};
	points(region[0], region[2]).all(|a| points(region[1], region[3]).all(|b| touching.iter().any(|r| a > r[0] && a < r[2] && b > r[1] && b < r[3])))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::block::default_state;
	use sandstone::protocol::game::world::block_states::{AIR, STONE};

	#[test]
	fn shapes() {
		assert!(is_full_block(STONE));
		assert!(!is_full_block(AIR));
		assert!(is_face_sturdy(STONE, BlockFace::North));
		assert!(!is_face_sturdy(AIR, BlockFace::Top));
		let fence = default_state("oak_fence").unwrap();
		assert!(!is_full_block(fence));
		assert!(!is_face_sturdy(fence, BlockFace::North));
		assert!(can_support_center(fence, BlockFace::Top), "a torch stands on a fence");
		let slab = default_state("oak_slab").unwrap();
		assert!(is_face_sturdy(slab, BlockFace::Bottom));
		assert!(!is_face_sturdy(slab, BlockFace::Top), "a bottom slab");
		assert!(!is_face_sturdy(slab, BlockFace::North));
		assert!(!can_support_center(default_state("torch").unwrap(), BlockFace::Top));
	}
}
