//! Blocks that turn when the player places them: furnaces, pistons, observers, hoppers, rods,
//! repeaters, bells, logs and more. The state comes from the look of the player or from the
//! clicked face.

use super::attached::{Support, attach_to, supported};
use super::{BlockReader, facing, get, is_true, looking_directions, same_block, set, set_bool, set_facing, short_name, waterlog};
use sandstone::protocol::game::world::block_state_table::BlockInfo;
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, face_name, horizontal_facing, is_horizontal, nearest_looking, opposite, property, rotate_clockwise};
use scaffolding_core::instance::placement::{BlockPlacementRule, PlacementRules, PlacementState, UpdateState, UseState, can_support_center, is_face_sturdy};

/// How the `facing` of a block comes from the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
	/// The front looks at the player, on a horizontal face (a furnace).
	Player,
	/// The front looks the way the player looks, on a horizontal face (a decorated pot).
	Away,
	/// The horizontal look of the player turned clockwise (an anvil).
	Clockwise,
	/// The front looks at the player, on any face (a piston or a dispenser).
	PlayerAny,
	/// The front looks the way the player looks, on any face (an observer).
	AwayAny,
	/// The clicked face (a shulker box).
	Clicked,
	/// Into the clicked block, or down if the player clicked a top or a bottom face (a hopper).
	Hopper,
}

impl Facing {
	pub fn face(self, state: &PlacementState) -> BlockFace {
		let horizontal = horizontal_facing(state.yaw);
		let nearest = nearest_looking(state.yaw, state.pitch)[0];
		match self {
			Facing::Player => opposite(horizontal),
			Facing::Away => horizontal,
			Facing::Clockwise => rotate_clockwise(horizontal),
			Facing::PlayerAny => opposite(nearest),
			Facing::AwayAny => nearest,
			Facing::Clicked => state.face,
			Facing::Hopper => {
				let into = opposite(state.face);
				if is_horizontal(into) {
					into
				} else {
					BlockFace::Bottom
				}
			}
		}
	}
}

/// A block that gets its `facing` from the player and does not change after.
pub struct FacingRule(pub Facing);

impl BlockPlacementRule for FacingRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(waterlog(state, set_facing(state.block, self.0.face(state))))
	}
}

/// The vanilla `facing` rule of a block by name (with no namespace), for blocks that need only
/// the look of the player.
pub fn facing_for(name: &str) -> Option<Facing> {
	let facing = match name {
		"furnace" | "smoker" | "blast_furnace" | "carved_pumpkin" | "jack_o_lantern" | "loom" | "stonecutter" | "end_portal_frame" | "lectern" | "chiseled_bookshelf" | "ender_chest" | "vault"
		| "beehive" | "bee_nest" | "dried_ghast" => Facing::Player,
		_ if name.ends_with("_glazed_terracotta") || name.ends_with("_shelf") || name.ends_with("copper_golem_statue") => Facing::Player,
		"decorated_pot" | "calibrated_sculk_sensor" => Facing::Away,
		"anvil" | "chipped_anvil" | "damaged_anvil" => Facing::Clockwise,
		"piston" | "sticky_piston" | "dispenser" | "dropper" | "barrel" | "command_block" | "repeating_command_block" | "chain_command_block" => Facing::PlayerAny,
		"observer" => Facing::AwayAny,
		"hopper" => Facing::Hopper,
		_ if name.ends_with("shulker_box") => Facing::Clicked,
		_ => return None,
	};
	Some(facing)
}

/// End rods and lightning rods point out of the clicked face. A rod placed on the end of the same
/// rod points the other way, so the two rods meet.
pub struct RodRule;

impl BlockPlacementRule for RodRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let behind = get(state.instance, state.against());
		let face = if same_block(behind, state.block) && facing(behind) == Some(state.face) {
			opposite(state.face)
		} else {
			state.face
		};
		Some(waterlog(state, set_facing(state.block, face)))
	}
}

/// Amethyst clusters and buds grow out of the clicked face. They break when the block behind
/// them goes.
pub struct ClusterRule;

impl BlockPlacementRule for ClusterRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		if !supported(state.instance, state.position, opposite(state.face), Support::Sturdy) {
			return None;
		}
		Some(waterlog(state, set_facing(state.block, state.face)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let Some(face) = facing(state.block) else { return state.block };
		if supported(state.instance, state.position, opposite(face), Support::Sturdy) {
			state.block
		} else {
			AIR
		}
	}
}

/// Repeaters and comparators: the output looks away from the player. They stand on a sturdy top
/// face and break when it goes. Use changes the delay of a repeater or the mode of a comparator.
pub struct DiodeRule;

impl BlockPlacementRule for DiodeRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		if !supported(state.instance, state.position, BlockFace::Bottom, Support::Sturdy) {
			return None;
		}
		Some(set_facing(state.block, opposite(horizontal_facing(state.yaw))))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		if supported(state.instance, state.position, BlockFace::Bottom, Support::Sturdy) {
			state.block
		} else {
			AIR
		}
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		if let Some(delay) = property(state.block, "delay").and_then(|d| d.parse::<u8>().ok()) {
			return Some(set(state.block, "delay", &(delay % 4 + 1).to_string()));
		}
		let mode = match property(state.block, "mode")? {
			"compare" => "subtract",
			_ => "compare",
		};
		Some(set(state.block, "mode", mode))
	}
}

/// Campfires face the way the player looks. A campfire in water is not lit, and a campfire on a
/// hay bale makes a signal fire.
pub struct CampfireRule;

fn is_smoke_source(state: i32) -> bool {
	short_name(state) == "hay_block"
}

impl BlockPlacementRule for CampfireRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let block = waterlog(state, set_facing(state.block, horizontal_facing(state.yaw)));
		let block = set_bool(block, "lit", !is_true(block, "waterlogged"));
		let below = get(state.instance, state.position.relative(BlockFace::Bottom));
		Some(set_bool(block, "signal_fire", is_smoke_source(below)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		if state.from_face != BlockFace::Bottom {
			return state.block;
		}
		let below = get(state.instance, state.position.relative(BlockFace::Bottom));
		set_bool(state.block, "signal_fire", is_smoke_source(below))
	}
}

/// Grindstones go on the floor, the ceiling or a wall, from the clicked face. They do not need a
/// block to hold them.
pub struct GrindstoneRule;

impl BlockPlacementRule for GrindstoneRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		Some(attach_to(state.block, looking_directions(state)[0], state.yaw))
	}
}

/// Bells stand on a block, hang under a block, or hang on one wall or between two walls.
pub struct BellRule;

/// The direction from a bell to the block that holds it.
fn bell_toward(state: i32) -> Option<BlockFace> {
	match property(state, "attachment")? {
		"floor" => Some(BlockFace::Bottom),
		"ceiling" => Some(BlockFace::Top),
		_ => facing(state),
	}
}

/// True if the block in the direction `toward` from `pos` holds a bell.
fn holds_bell(instance: &dyn BlockReader, pos: BlockPos, toward: BlockFace) -> bool {
	if toward == BlockFace::Top {
		can_support_center(get(instance, pos.relative(toward)), BlockFace::Bottom)
	} else {
		is_face_sturdy(get(instance, pos.relative(toward)), opposite(toward))
	}
}

impl BlockPlacementRule for BellRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let (instance, pos) = (state.instance, state.position);
		if !is_horizontal(state.face) {
			let attachment = if state.face == BlockFace::Bottom {
				"ceiling"
			} else {
				"floor"
			};
			let block = set_facing(set(state.block, "attachment", attachment), horizontal_facing(state.yaw));
			return bell_toward(block).filter(|t| holds_bell(instance, pos, *t)).map(|_| block);
		}
		let toward = opposite(state.face);
		let both = holds_bell(instance, pos, toward) && holds_bell(instance, pos, state.face);
		let block = set_facing(state.block, toward);
		let block = set(
			block,
			"attachment",
			if both {
				"double_wall"
			} else {
				"single_wall"
			},
		);
		if holds_bell(instance, pos, toward) {
			return Some(block);
		}
		// The clicked wall does not hold it: try the floor, then the ceiling.
		let attachment = if holds_bell(instance, pos, BlockFace::Bottom) {
			"floor"
		} else {
			"ceiling"
		};
		let block = set(block, "attachment", attachment);
		bell_toward(block).filter(|t| holds_bell(instance, pos, *t)).map(|_| block)
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let (instance, pos, block) = (state.instance, state.position, state.block);
		let Some(toward) = bell_toward(block) else { return block };
		match property(block, "attachment") {
			Some("double_wall") => match (holds_bell(instance, pos, toward), holds_bell(instance, pos, opposite(toward))) {
				(true, true) => block,
				(true, false) => set(block, "attachment", "single_wall"),
				(false, true) => set_facing(set(block, "attachment", "single_wall"), opposite(toward)),
				(false, false) => AIR,
			},
			Some("single_wall") if holds_bell(instance, pos, toward) => {
				if holds_bell(instance, pos, opposite(toward)) {
					set(block, "attachment", "double_wall")
				} else {
					block
				}
			}
			_ if holds_bell(instance, pos, toward) => block,
			_ => AIR,
		}
	}
}

/// Crafters and jigsaw blocks have an `orientation`: a front face and a top face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrientationRule {
	/// The front looks at the player (a crafter).
	Crafter,
	/// The front is the clicked face (a jigsaw block).
	Jigsaw,
}

impl BlockPlacementRule for OrientationRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let horizontal = horizontal_facing(state.yaw);
		let (front, top) = match self {
			OrientationRule::Crafter => {
				let front = opposite(nearest_looking(state.yaw, state.pitch)[0]);
				let top = match front {
					BlockFace::Bottom => opposite(horizontal),
					BlockFace::Top => horizontal,
					_ => BlockFace::Top,
				};
				(front, top)
			}
			OrientationRule::Jigsaw => {
				let top = if is_horizontal(state.face) {
					BlockFace::Top
				} else {
					opposite(horizontal)
				};
				(state.face, top)
			}
		};
		Some(set(state.block, "orientation", &format!("{}_{}", face_name(front), face_name(top))))
	}
}

/// Logs, pillars, basalt, hay bales, chains and other blocks with an `axis`: the axis of the
/// clicked face.
pub struct AxisRule;

impl BlockPlacementRule for AxisRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let axis = match state.face {
			BlockFace::West | BlockFace::East => "x",
			BlockFace::Top | BlockFace::Bottom => "y",
			BlockFace::North | BlockFace::South => "z",
		};
		Some(waterlog(state, set(state.block, "axis", axis)))
	}
}

/// Register the rule of one block from this module, if it has one. Returns true if it registered
/// a rule.
pub(crate) fn register(rules: &mut PlacementRules, name: &str, info: &BlockInfo) -> bool {
	let values = |p: &str| info.properties.iter().find(|(n, _)| *n == p).map_or(&[][..], |(_, v)| *v);
	if !values("facing").is_empty() {
		if let Some(facing) = facing_for(name) {
			return rules.register(name, FacingRule(facing));
		}
		return match name {
			"end_rod" => rules.register(name, RodRule),
			_ if name.ends_with("lightning_rod") => rules.register(name, RodRule),
			"amethyst_cluster" => rules.register(name, ClusterRule),
			_ if name.ends_with("_amethyst_bud") => rules.register(name, ClusterRule),
			"repeater" | "comparator" => rules.register(name, DiodeRule),
			"campfire" | "soul_campfire" => rules.register(name, CampfireRule),
			"grindstone" => rules.register(name, GrindstoneRule),
			"bell" => rules.register(name, BellRule),
			_ => false,
		};
	}
	match name {
		"crafter" => rules.register(name, OrientationRule::Crafter),
		"jigsaw" => rules.register(name, OrientationRule::Jigsaw),
		_ if values("axis").contains(&"y") => rules.register(name, AxisRule),
		_ => false,
	}
}
