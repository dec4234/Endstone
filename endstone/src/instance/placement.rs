//! Placement rules: the state of some blocks depends on their neighbors (walls, fences, stairs)
//! or on how the player placed them (the facing of a furnace). The core has only the trait and
//! the registry. `endstone-vanilla` has the vanilla rules.

use crate::instance::Instance;
use crate::instance::block::{BlockPos, block_by_name, block_index};
use crate::player::Vec3;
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
	/// The position of the crosshair on the clicked face, from 0 to 1 on each axis.
	pub cursor: Vec3,
	/// The position of the feet of the player.
	pub player_position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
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

/// The rule for one block. Register it with `ctx.placement_rules.register`.
pub trait BlockPlacementRule: Send {
	/// The state to place, or `None` to refuse the placement. The default keeps the state.
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(state.block)
	}

	/// The new state after a neighbor changed. The default keeps the state.
	fn block_update(&self, state: &UpdateState) -> i32 {
		state.block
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

	pub fn is_empty(&self) -> bool {
		self.rules.is_empty()
	}
}
