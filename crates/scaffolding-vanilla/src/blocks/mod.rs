//! Vanilla placement rules: the states of blocks that depend on the player or on the blocks
//! next to them.
//!
//! - `connect`: fences, walls, glass panes and bars connect to their neighbors, and stairs make
//!   corners.
//! - `openable`: doors (two blocks), trapdoors and fence gates. A player opens and closes them.
//! - `attached`: torches, signs, banners, heads, coral fans, ladders, buttons, levers and
//!   lanterns hang on the block that the player clicked. They break when that block goes.
//! - `multi`: beds, tall plants (two blocks) and double chests.
//! - `facing`: furnaces, pistons, observers, hoppers, rods, repeaters, bells, logs and other
//!   blocks that turn when the player places them.
//! - `item_frame`: item frames and glow item frames. They are entities, not blocks: a player
//!   hangs them on blocks and puts items in them.
//! - `pick`: the pick block key (the middle mouse button) selects the item of a block in the
//!   inventory. In creative mode, the player gets the item if the inventory does not have it.
//!
//! `BlocksPlugin` registers all of them, and the item frame and pick block listeners. Use
//! `register` to add the rules without the plugin. Item frames and pick block need the plugin.

pub mod attached;
pub mod connect;
pub mod facing;
pub mod item_frame;
pub mod multi;
pub mod openable;
pub mod pick;

#[cfg(test)]
mod tests;

use log::debug;
use sandstone::protocol::game::world::block_physics::collision_shape;
use sandstone::protocol::game::world::block_state_table::BLOCKS;
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, block_index, block_name, face_by_name, face_name, nearest_looking, opposite, property, with_property};
use scaffolding_core::instance::placement::{PlacementRules, PlacementState};
use scaffolding_core::{GameContext, Instance, Plugin};

/// Registers the vanilla placement rules when it is enabled.
pub struct BlocksPlugin;

impl Plugin for BlocksPlugin {
	fn name(&self) -> &str {
		"vanilla-blocks"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let count = register(&mut ctx.placement_rules);
		debug!("Registered placement rules for {count} blocks");
		item_frame::register_events(ctx);
		pick::register_events(ctx);
	}
}

/// Add the vanilla rules to `rules`. A rule replaces an earlier rule for the same block. Returns
/// the number of blocks that got a rule.
pub fn register(rules: &mut PlacementRules) -> usize {
	let mut count = 0;
	for info in BLOCKS {
		let name = info.name.strip_prefix("minecraft:").unwrap_or(info.name);
		let has = |p: &str| info.properties.iter().any(|(n, _)| *n == p);
		let values = |p: &str| info.properties.iter().find(|(n, _)| *n == p).map_or(&[][..], |(_, v)| *v);
		let registered = if name.ends_with("_fence") && has("north") {
			rules.register(name, connect::FenceRule) as usize
		} else if name.ends_with("_fence_gate") {
			rules.register(name, openable::FenceGateRule) as usize
		} else if values("north").contains(&"low") {
			rules.register(name, connect::WallRule) as usize
		} else if (name.ends_with("_pane") || name.ends_with("_bars")) && has("north") {
			rules.register(name, connect::PaneRule) as usize
		} else if name.ends_with("_stairs") && has("shape") {
			rules.register(name, connect::StairsRule) as usize
		} else if name.ends_with("_door") && has("hinge") {
			rules.register(name, openable::DoorRule) as usize
		} else if name.ends_with("_trapdoor") && has("open") {
			rules.register(name, openable::TrapdoorRule) as usize
		} else if name.ends_with("_bed") && has("part") {
			rules.register(name, multi::BedRule) as usize
		} else if values("half").contains(&"lower") {
			rules.register(name, multi::DoublePlantRule) as usize
		} else if name.ends_with("chest") && values("type").contains(&"single") {
			rules.register(name, multi::ChestRule) as usize
		} else if name.ends_with("_button") || name == "lever" {
			rules.register(name, attached::FaceAttachedRule) as usize
		} else if name == "ladder" || name == "tripwire_hook" {
			rules.register(name, attached::LadderRule) as usize
		} else if name.ends_with("lantern") && has("hanging") {
			rules.register(name, attached::LanternRule) as usize
		} else if let Some((standing, wall_name, wall)) = attached::standing_and_wall(name) {
			rules.register(name, standing) as usize + rules.register(&wall_name, wall) as usize
		} else {
			facing::register(rules, name, info) as usize
		};
		count += registered;
	}
	count
}

/// Where the rules read the blocks next to a block: an instance, or a region of the world
/// generation (the shape updates of generated blocks use the same rules).
pub trait BlockReader {
	/// The block at `pos`, or air if it is not loaded.
	fn block_at(&self, pos: BlockPos) -> i32;
}

impl BlockReader for Instance {
	fn block_at(&self, pos: BlockPos) -> i32 {
		self.get_block(pos).unwrap_or(AIR)
	}
}

/// The state of a block after a change of its neighbors, for the blocks that connect to their
/// neighbors (fences, walls, panes, bars, stairs) or hang on another block (torches, signs,
/// banners, ladders, buttons, levers, lanterns): vanilla `Block.updateFromNeighbourShapes` for
/// these blocks. `None` for another block. Air means that the block breaks.
pub fn neighbor_update(reader: &dyn BlockReader, pos: BlockPos, state: i32) -> Option<i32> {
	connect::neighbor_update(reader, pos, state).or_else(|| attached::neighbor_update(reader, pos, state))
}

/// The block at `pos`, or air if the chunk is not loaded.
pub(crate) fn get(reader: &dyn BlockReader, pos: BlockPos) -> i32 {
	reader.block_at(pos)
}

/// The block name with no namespace, for example `oak_fence`.
pub(crate) fn short_name(state: i32) -> &'static str {
	let name = block_name(state).unwrap_or("");
	name.strip_prefix("minecraft:").unwrap_or(name)
}

/// True if two states are of the same block.
pub(crate) fn same_block(a: i32, b: i32) -> bool {
	block_index(a).is_some() && block_index(a) == block_index(b)
}

/// The state with one property changed, or the same state if the block has no such property.
pub(crate) fn set(state: i32, name: &str, value: &str) -> i32 {
	with_property(state, name, value).unwrap_or(state)
}

pub(crate) fn set_bool(state: i32, name: &str, value: bool) -> i32 {
	set(
		state,
		name,
		if value {
			"true"
		} else {
			"false"
		},
	)
}

pub(crate) fn is_true(state: i32, name: &str) -> bool {
	property(state, name) == Some("true")
}

/// The `facing` property as a face.
pub(crate) fn facing(state: i32) -> Option<BlockFace> {
	property(state, "facing").and_then(face_by_name)
}

pub(crate) fn set_facing(state: i32, face: BlockFace) -> i32 {
	set(state, "facing", face_name(face))
}

/// True for air, water and lava: a block that a placed block replaces.
pub(crate) fn is_replaceable(state: i32) -> bool {
	scaffolding_core::instance::block::is_air(state) || matches!(short_name(state), "water" | "lava")
}

/// True if the state has a collision shape (vanilla `isSolid`, near enough). A sign or a banner
/// stands on such a block.
pub(crate) fn is_solid(state: i32) -> bool {
	collision_shape(state).is_none_or(|s| !s.is_empty())
}

/// Set `waterlogged=true` if the block goes in a water source.
pub(crate) fn waterlog(state: &PlacementState, block: i32) -> i32 {
	let water = get(state.instance, state.position);
	if short_name(water) == "water" && property(water, "level") == Some("0") {
		set_bool(block, "waterlogged", true)
	} else {
		block
	}
}

/// The directions to try for a block that hangs on another block, best first (vanilla
/// `getNearestLookingDirections`): the direction to the clicked block, then the directions
/// nearest to the look of the player.
pub(crate) fn looking_directions(state: &PlacementState) -> Vec<BlockFace> {
	let first = opposite(state.face);
	let mut faces = vec![first];
	faces.extend(nearest_looking(state.yaw, state.pitch).into_iter().filter(|f| *f != first));
	faces
}
