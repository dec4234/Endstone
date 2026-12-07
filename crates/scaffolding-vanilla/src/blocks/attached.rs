//! Blocks that hang on another block: torches, signs, banners, heads, coral fans, ladders,
//! buttons, levers and lanterns. Most of them break when the block that holds them goes.

use super::{BlockReader, facing, get, is_solid, is_true, looking_directions, set, set_bool, set_facing, short_name, waterlog};
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{BlockPos, block_by_name, horizontal_facing, is_horizontal, opposite, property};
use scaffolding_core::instance::placement::{BlockPlacementRule, PlacementState, UpdateState, UseState, can_support_center, is_face_sturdy};

/// What a block needs from the block that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
	/// The center of the face (a standing torch on a fence).
	Center,
	/// The full face (a wall torch, a ladder, a button).
	Sturdy,
	/// A block with collision (a sign or a banner).
	Solid,
	/// Any block that is not air, water or lava, only when the player places it. It does not
	/// break later (a head).
	Present,
}

/// True if the block in the direction `toward` from `pos` holds a block with `support`.
pub(crate) fn supported(instance: &dyn BlockReader, pos: BlockPos, toward: BlockFace, support: Support) -> bool {
	let holder = get(instance, pos.relative(toward));
	let face = opposite(toward);
	match support {
		Support::Center => can_support_center(holder, face),
		Support::Sturdy => is_face_sturdy(holder, face),
		Support::Solid => is_solid(holder),
		Support::Present => !super::is_replaceable(holder),
	}
}

/// True if the block still has its holder after a neighbor changed.
fn survives(instance: &dyn BlockReader, pos: BlockPos, toward: BlockFace, support: Support) -> bool {
	support == Support::Present || supported(instance, pos, toward, support)
}

/// How a standing block turns with the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
	/// No `rotation` property (a torch).
	None,
	/// The front looks at the player (a sign or a banner).
	FacePlayer,
	/// The front looks the way the player looks (a head).
	WithPlayer,
}

/// The 16-step `rotation` from a yaw (vanilla `RotationSegment.convertToSegment`).
fn rotation_segment(yaw: f32) -> i32 {
	((yaw as f64 / 22.5 + 0.5).floor() as i32).rem_euclid(16)
}

/// The standing block of a pair (`torch` and `wall_torch`). The player gets the wall block on a
/// side and the standing block on top of a block. The item is of the standing block.
pub struct StandingRule {
	pub wall: i32,
	pub rotation: Rotation,
	pub support: Support,
	pub wall_support: Support,
}

impl BlockPlacementRule for StandingRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		for toward in looking_directions(state) {
			let block = match toward {
				BlockFace::Top => continue,
				BlockFace::Bottom if supported(state.instance, state.position, toward, self.support) => match self.rotation {
					Rotation::None => state.block,
					Rotation::FacePlayer => set(state.block, "rotation", &rotation_segment(state.yaw + 180.0).to_string()),
					Rotation::WithPlayer => set(state.block, "rotation", &rotation_segment(state.yaw).to_string()),
				},
				BlockFace::Bottom => continue,
				_ if supported(state.instance, state.position, toward, self.wall_support) => set_facing(self.wall, opposite(toward)),
				_ => continue,
			};
			return Some(waterlog(state, block));
		}
		None
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		if survives(state.instance, state.position, BlockFace::Bottom, self.support) {
			state.block
		} else {
			AIR
		}
	}
}

/// The wall block of a pair (`wall_torch`). It breaks when the block behind it goes.
pub struct WallRule {
	pub support: Support,
}

impl BlockPlacementRule for WallRule {
	fn block_update(&self, state: &UpdateState) -> i32 {
		let Some(face) = facing(state.block) else { return state.block };
		if survives(state.instance, state.position, opposite(face), self.support) {
			state.block
		} else {
			AIR
		}
	}
}

/// The rules for a standing block and its wall block, by the name of the standing block (with
/// no namespace). Returns `None` if the block is not one of a pair.
pub fn standing_and_wall(name: &str) -> Option<(StandingRule, String, WallRule)> {
	if name.contains("_wall_") || name.contains("hanging") || name == "piston_head" {
		return None;
	}
	let (wall, rotation, support, wall_support) = if let Some(base) = name.strip_suffix("torch") {
		(format!("{base}wall_torch"), Rotation::None, Support::Center, Support::Sturdy)
	} else if let Some(base) = name.strip_suffix("_coral_fan") {
		(format!("{base}_coral_wall_fan"), Rotation::None, Support::Sturdy, Support::Sturdy)
	} else if let Some(base) = name.strip_suffix("_sign") {
		(format!("{base}_wall_sign"), Rotation::FacePlayer, Support::Solid, Support::Solid)
	} else if let Some(base) = name.strip_suffix("_banner") {
		(format!("{base}_wall_banner"), Rotation::FacePlayer, Support::Solid, Support::Solid)
	} else if let Some(base) = name.strip_suffix("_skull") {
		(format!("{base}_wall_skull"), Rotation::WithPlayer, Support::Present, Support::Present)
	} else {
		let base = name.strip_suffix("_head")?;
		(format!("{base}_wall_head"), Rotation::WithPlayer, Support::Present, Support::Present)
	};
	let wall_block = block_by_name(&wall)?;
	let standing = StandingRule {
		wall: wall_block.default_id,
		rotation,
		support,
		wall_support,
	};
	Some((
		standing,
		wall,
		WallRule {
			support: wall_support,
		},
	))
}

/// Ladders and tripwire hooks hang on the sturdy side of a block and break when it goes.
pub struct LadderRule;

impl BlockPlacementRule for LadderRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let toward = looking_directions(state)
			.into_iter()
			.find(|f| is_horizontal(*f) && supported(state.instance, state.position, *f, Support::Sturdy))?;
		Some(waterlog(state, set_facing(state.block, opposite(toward))))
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

/// The direction from a button or lever to the block that holds it.
fn attached_toward(state: i32) -> Option<BlockFace> {
	match property(state, "face")? {
		"floor" => Some(BlockFace::Bottom),
		"ceiling" => Some(BlockFace::Top),
		_ => facing(state).map(opposite),
	}
}

/// The `face` and `facing` of a block that hangs on the block in the direction `toward` (vanilla
/// `FaceAttachedHorizontalDirectionalBlock`). On the floor or the ceiling, it faces the way the
/// player looks.
pub(crate) fn attach_to(block: i32, toward: BlockFace, yaw: f32) -> i32 {
	match toward {
		BlockFace::Top => set_facing(set(block, "face", "ceiling"), horizontal_facing(yaw)),
		BlockFace::Bottom => set_facing(set(block, "face", "floor"), horizontal_facing(yaw)),
		side => set_facing(set(block, "face", "wall"), opposite(side)),
	}
}

/// Buttons and levers: on the floor, the ceiling or a wall, from the clicked face. Use moves a
/// lever. A button does not stay pressed yet (it needs scheduled block ticks).
pub struct FaceAttachedRule;

impl BlockPlacementRule for FaceAttachedRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let toward = looking_directions(state).into_iter().find(|f| supported(state.instance, state.position, *f, Support::Sturdy))?;
		Some(attach_to(state.block, toward, state.yaw))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let Some(toward) = attached_toward(state.block) else { return state.block };
		if supported(state.instance, state.position, toward, Support::Sturdy) {
			state.block
		} else {
			AIR
		}
	}

	fn block_use(&self, state: &UseState) -> Option<i32> {
		if short_name(state.block) == "lever" {
			Some(set_bool(state.block, "powered", !is_true(state.block, "powered")))
		} else {
			// TODO: press the button and release it after 20 or 30 ticks.
			Some(state.block)
		}
	}
}

/// Lanterns stand on a block or hang under it.
pub struct LanternRule;

impl BlockPlacementRule for LanternRule {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let toward = looking_directions(state)
			.into_iter()
			.find(|f| !is_horizontal(*f) && supported(state.instance, state.position, *f, Support::Center))?;
		Some(waterlog(state, set_bool(state.block, "hanging", toward == BlockFace::Top)))
	}

	fn block_update(&self, state: &UpdateState) -> i32 {
		let toward = if is_true(state.block, "hanging") {
			BlockFace::Top
		} else {
			BlockFace::Bottom
		};
		if supported(state.instance, state.position, toward, Support::Center) {
			state.block
		} else {
			AIR
		}
	}
}

/// The state of a block that hangs on another block after its neighbors changed: the same state,
/// or air if it lost its holder. `None` for another block.
pub(crate) fn neighbor_update(reader: &dyn BlockReader, pos: BlockPos, state: i32) -> Option<i32> {
	let name = short_name(state);
	let keep = |survives: bool| {
		Some(if survives {
			state
		} else {
			AIR
		})
	};
	if name == "ladder" || name == "tripwire_hook" {
		let face = facing(state)?;
		return keep(supported(reader, pos, opposite(face), Support::Sturdy));
	}
	if name.ends_with("_button") || name == "lever" {
		let toward = attached_toward(state)?;
		return keep(supported(reader, pos, toward, Support::Sturdy));
	}
	if name.ends_with("lantern") && property(state, "hanging").is_some() {
		let toward = if is_true(state, "hanging") {
			BlockFace::Top
		} else {
			BlockFace::Bottom
		};
		return keep(supported(reader, pos, toward, Support::Center));
	}
	if name == "wall_torch" || name.contains("_wall_") {
		// The standing block of the pair has the support rule of the wall block.
		let standing = if name == "wall_torch" {
			"torch".to_string()
		} else {
			name.replacen("_wall_", "_", 1)
		};
		let (_, _, wall) = standing_and_wall(&standing)?;
		let face = facing(state)?;
		return keep(survives(reader, pos, opposite(face), wall.support));
	}
	let (standing, _, _) = standing_and_wall(name)?;
	keep(survives(reader, pos, BlockFace::Bottom, standing.support))
}
