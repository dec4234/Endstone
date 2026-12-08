//! Respawn points: beds and respawn anchors.
//!
//! `RespawnPlugin` adds the vanilla rules:
//!
//! - A right click on a bed in a dimension with sky light (the overworld) sets the respawn point
//!   of the player, if the player is near the bed (3 blocks, 2 up or down). In the nether and
//!   the end, the bed explodes (power 5).
//! - A right click with glowstone charges a respawn anchor (up to 4). A right click on a charged
//!   anchor in a dimension with no sky light (the nether) sets the respawn point. In other
//!   dimensions the anchor explodes.
//! - A dead player respawns next to the bed or the anchor. The anchor loses one charge. If the
//!   bed or the anchor is gone (or the anchor has no charge), the player respawns at the world
//!   spawn, the client shows "You have no home bed or charged respawn anchor", and the point is
//!   removed.
//!
//! The point is an attachment (`RespawnPoint`) that the player store saves. A plugin can set
//! it with `set_respawn_point`, for example for a `/spawnpoint` command (`forced` does not need
//! a bed). The plugin does not add sleep (there is no day and night cycle yet), and it does not
//! check for monsters near the bed.

use crate::explosion;
use scaffolding_core::event::{PlayerInteractBlock, PlayerRespawn};
use scaffolding_core::instance::block::{block_name, is_air, is_fluid, property, with_property};
use scaffolding_core::instance::dimension::{DimensionKey, DimensionType};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::sandstone::protocol::game::world::block_states::AIR;
use scaffolding_core::sandstone::protocol::packets::packet_parts::GameEventType;
use scaffolding_core::sandstone::protocol::packets::{GameEventPacket, Packet};
use scaffolding_core::sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtIntArray, NbtTag};
use scaffolding_core::{BlockPos, Cancellable, ChunkPos, GameContext, Instance, InstanceId, PlayerId, Plugin, Priority, SavedAttachment, TextComponent, Vec3};

/// The vanilla power of an exploding bed or respawn anchor.
pub const EXPLOSION_POWER: f32 = 5.0;
/// The most charges of a respawn anchor.
pub const MAX_CHARGES: u8 = 4;

/// The respawn point of a player (an attachment that the player store saves).
#[derive(Debug, Clone, PartialEq)]
pub struct RespawnPoint {
	/// The dimension key of the instance (`Instance::dimension_key`).
	pub dimension: DimensionKey,
	/// The bed or the respawn anchor.
	pub position: BlockPos,
	/// The look direction after the respawn when the point is forced.
	pub yaw: f32,
	/// The point needs no bed or anchor (vanilla `/spawnpoint`).
	pub forced: bool,
}

impl SavedAttachment for RespawnPoint {
	const KEY: &'static str = "scaffolding:respawn";

	fn to_nbt(&self) -> NbtTag {
		let mut tag = NbtCompound::new_no_name();
		tag.add("dimension", self.dimension.as_str());
		let p = self.position;
		tag.add("pos", NbtTag::IntArray(NbtIntArray::new(vec![p.x, p.y, p.z])));
		tag.add("yaw", self.yaw);
		tag.add("forced", self.forced);
		NbtTag::Compound(tag)
	}

	fn from_nbt(tag: &NbtTag) -> anyhow::Result<Self> {
		let NbtTag::Compound(tag) = tag else { anyhow::bail!("the respawn point is not a compound") };
		let dimension = tag.get_string("dimension").ok_or_else(|| anyhow::anyhow!("no dimension"))?;
		let Some(NbtTag::IntArray(pos)) = tag.get("pos") else { anyhow::bail!("no pos") };
		let [x, y, z] = pos.list[..] else { anyhow::bail!("pos must have 3 values") };
		Ok(Self {
			dimension: DimensionKey::new(dimension),
			position: BlockPos::new(x, y, z),
			yaw: match tag.get("yaw") {
				Some(NbtTag::Float(yaw)) if yaw.is_finite() => *yaw,
				_ => 0.0,
			},
			forced: matches!(tag.get("forced"), Some(NbtTag::Byte(b)) if *b != 0),
		})
	}
}

/// The respawn point of a player.
pub fn respawn_point(ctx: &GameContext, player: PlayerId) -> Option<&RespawnPoint> {
	ctx.players.get(player)?.get::<RespawnPoint>()
}

/// Set or remove the respawn point of a player. With `message`, the player sees "Respawn point
/// set" when the point changes.
pub fn set_respawn_point(ctx: &mut GameContext, player: PlayerId, point: Option<RespawnPoint>, message: bool) {
	let Some(p) = ctx.players.get_mut(player) else { return };
	match point {
		Some(point) => {
			if message && p.get::<RespawnPoint>() != Some(&point) {
				p.send_message(TextComponent::translatable("block.minecraft.set_spawn"));
			}
			p.attach(point);
		}
		None => {
			p.detach::<RespawnPoint>();
		}
	}
}

/// The vanilla beds and respawn anchors. See the module documentation.
#[derive(Debug, Default, Clone, Copy)]
pub struct RespawnPlugin;

impl Plugin for RespawnPlugin {
	fn name(&self) -> &str {
		"vanilla-respawn"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.saved_attachments.register::<RespawnPoint>();
		ctx.events.listen::<PlayerInteractBlock>().ignore_cancelled().handle(interact);
		// After `LevelPlugin` (LOW), which selects the world spawn.
		ctx.events.listen::<PlayerRespawn>().priority(Priority::NORMAL).handle(respawn);
	}
}

fn is_bed(state: i32) -> bool {
	block_name(state).is_some_and(|n| n.ends_with("_bed"))
}

fn is_anchor(state: i32) -> bool {
	block_name(state) == Some("minecraft:respawn_anchor")
}

fn charges(state: i32) -> u8 {
	property(state, "charges").and_then(|c| c.parse().ok()).unwrap_or(0)
}

/// The vanilla `bed_works`: beds set the respawn point in a dimension with sky light, and
/// respawn anchors work in a dimension with no sky light.
fn beds_work(world: &Instance) -> bool {
	world.dimension_type.has_skylight
}

/// The other half of a bed: the head is one block in the facing direction of the foot.
fn other_half(state: i32, pos: BlockPos) -> BlockPos {
	let (dx, dz) = match property(state, "facing") {
		Some("north") => (0, -1),
		Some("south") => (0, 1),
		Some("west") => (-1, 0),
		_ => (1, 0),
	};
	if property(state, "part") == Some("head") {
		pos.offset(-dx, 0, -dz)
	} else {
		pos.offset(dx, 0, dz)
	}
}

fn interact(ctx: &mut GameContext, e: &mut PlayerInteractBlock) {
	if is_bed(e.block) {
		use_bed(ctx, e);
	} else if is_anchor(e.block) {
		use_anchor(ctx, e);
	}
}

fn explode_block(ctx: &mut GameContext, instance: InstanceId, positions: &[BlockPos]) {
	if let Some(world) = ctx.instances.get_mut(instance) {
		for pos in positions {
			world.set_block(*pos, 0);
		}
	}
	let pos = positions[0];
	explosion::explode(ctx, instance, Vec3::new(pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5), EXPLOSION_POWER, None, true);
}

fn use_bed(ctx: &mut GameContext, e: &mut PlayerInteractBlock) {
	// Like vanilla: a sneaking player with an item places the item.
	let Some(p) = ctx.players.get(e.player) else { return };
	if p.is_sneaking() && e.item.is_some() {
		return;
	}
	e.cancel();
	let Some(world) = ctx.instances.get(e.instance) else { return };
	let other = other_half(e.block, e.position);
	if !beds_work(world) {
		explode_block(ctx, e.instance, &[e.position, other]);
		return;
	}
	// Vanilla `bedInRange`: 3 blocks to the side and 2 up or down from one half.
	let near = [e.position, other].iter().any(|b| {
		let pos = p.position;
		(pos.x - (b.x as f64 + 0.5)).abs() <= 3.0 && (pos.y - b.y as f64).abs() <= 2.0 && (pos.z - (b.z as f64 + 0.5)).abs() <= 3.0
	});
	if !near {
		p.send_action_bar(TextComponent::translatable("block.minecraft.bed.too_far_away"));
		return;
	}
	let head = if property(e.block, "part") == Some("head") {
		e.position
	} else {
		other
	};
	let point = RespawnPoint {
		dimension: world.dimension_key.clone(),
		position: head,
		yaw: 0.0,
		forced: false,
	};
	set_respawn_point(ctx, e.player, Some(point), true);
}

fn use_anchor(ctx: &mut GameContext, e: &mut PlayerInteractBlock) {
	let charges = charges(e.block);
	let glowstone = e.item.as_ref().is_some_and(|i| i.name() == "minecraft:glowstone");
	let Some(p) = ctx.players.get(e.player) else { return };
	let creative = p.game_mode == GameMode::Creative;
	// Vanilla: glowstone in the main hand charges the anchor; glowstone in the off hand with
	// another main hand item does not.
	if glowstone && charges < MAX_CHARGES {
		e.cancel();
		if let Some(state) = with_property(e.block, "charges", &(charges + 1).to_string())
			&& let Some(world) = ctx.instances.get_mut(e.instance)
		{
			world.set_block(e.position, state);
		}
		if !creative && let Some(p) = ctx.players.get_mut(e.player) {
			let slot = p.hand_slot(e.hand);
			let rest = p.inventory().get(slot).filter(|i| i.count() > 1).map(|i| i.copy_with_count(i.count() - 1));
			p.inventory_mut().set(slot, rest);
		}
		return;
	}
	if charges == 0 {
		return;
	}
	e.cancel();
	let Some(world) = ctx.instances.get(e.instance) else { return };
	if beds_work(world) {
		explode_block(ctx, e.instance, &[e.position]);
		return;
	}
	let point = RespawnPoint {
		dimension: world.dimension_key.clone(),
		position: e.position,
		yaw: 0.0,
		forced: false,
	};
	set_respawn_point(ctx, e.player, Some(point), true);
}

/// True if a player fits at `feet` (no collision at the feet and the head, and no liquid), with
/// a block to stand on below.
fn can_stand(world: &Instance, feet: BlockPos) -> bool {
	let solid = |pos: BlockPos| world.get_block(pos).and_then(collision_shape).is_some_and(|s| !s.is_empty());
	let free = |pos: BlockPos| {
		world
			.get_block(pos)
			.is_some_and(|state| collision_shape(state).is_none_or(|s| s.is_empty()) && !crate::survival::environment::is_water(state) && block_name(state) != Some("minecraft:lava"))
	};
	solid(feet.offset(0, -1, 0)) && free(feet) && free(feet.offset(0, 1, 0))
}

/// True if the collision boxes that touch the top of the block cover the whole top face (vanilla
/// `Block.isFaceFull(shape, Direction.UP)`). A state with no shape data counts as a full block.
pub fn is_top_face_full(state: i32) -> bool {
	const EPSILON: f64 = 1.0e-7;
	let Some(shape) = collision_shape(state) else { return true };
	let top: Vec<[f64; 4]> = shape.iter().filter(|b| b[4] >= 1.0 - EPSILON).map(|b| [b[0], b[2], b[3], b[5]]).collect();
	if top.is_empty() {
		return false;
	}
	// The face is full if each cell of the grid of the box edges is in a box.
	let mut xs: Vec<f64> = top.iter().flat_map(|b| [b[0], b[2]]).chain([0.0, 1.0]).filter(|v| (0.0..=1.0).contains(v)).collect();
	let mut zs: Vec<f64> = top.iter().flat_map(|b| [b[1], b[3]]).chain([0.0, 1.0]).filter(|v| (0.0..=1.0).contains(v)).collect();
	for v in [&mut xs, &mut zs] {
		v.sort_by(f64::total_cmp);
		v.dedup();
	}
	xs.windows(2).all(|x| {
		let cx = (x[0] + x[1]) / 2.0;
		zs.windows(2).all(|z| {
			let cz = (z[0] + z[1]) / 2.0;
			top.iter().any(|b| b[0] <= cx && cx <= b[2] && b[1] <= cz && cz <= b[3])
		})
	})
}

/// The position for a player at the world spawn of an instance. Vanilla
/// (`PlayerSpawnFinder.getOverworldRespawnPos`) does not use the Y of the world spawn in a
/// dimension with no ceiling: the player stands on the highest block with a full top face in the
/// spawn column. This loads the spawn chunk.
///
/// The result is the spawn point itself in the nether, and when the column has a liquid above
/// the highest full block or has no full block.
pub fn world_spawn_position(world: &mut Instance) -> Vec3 {
	let spawn = world.spawn;
	if world.dimension_type.name == DimensionType::THE_NETHER.name {
		return spawn.position();
	}
	let chunk = world.load_chunk(ChunkPos::of_block(spawn.x, spawn.z));
	let (x, z) = (spawn.x.rem_euclid(16) as u8, spawn.z.rem_euclid(16) as u8);
	let surface = (chunk.min_y()..chunk.max_y()).rev().find_map(|y| {
		let state = chunk.block(x, y, z).unwrap_or(AIR);
		if is_air(state) {
			None
		} else if is_fluid(state) {
			Some(None)
		} else if is_top_face_full(state) {
			Some(Some(y + 1))
		} else {
			None
		}
	});
	match surface.flatten() {
		Some(y) => Vec3::new(spawn.x as f64 + 0.5, y as f64, spawn.z as f64 + 0.5),
		None => spawn.position(),
	}
}

/// A safe place to stand next to the blocks `parts` (vanilla `findStandUpPosition`, in a
/// simpler order): the columns around the blocks, on the same level, then one up, then one down.
fn stand_up_position(world: &Instance, parts: &[BlockPos]) -> Option<Vec3> {
	for dy in [0, 1, -1] {
		for part in parts {
			for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
				let feet = part.offset(dx, dy, dz);
				if parts.contains(&feet) {
					continue;
				}
				if can_stand(world, feet) {
					return Some(Vec3::new(feet.x as f64 + 0.5, feet.y as f64, feet.z as f64 + 0.5));
				}
			}
		}
	}
	// Vanilla also lets the player stand on top of the block.
	parts
		.iter()
		.map(|part| part.offset(0, 1, 0))
		.find(|feet| world.get_block(*feet).and_then(collision_shape).is_none_or(|s| s.is_empty()))
		.map(|feet| Vec3::new(feet.x as f64 + 0.5, feet.y as f64 + 0.5625, feet.z as f64 + 0.5))
}

fn respawn(ctx: &mut GameContext, e: &mut PlayerRespawn) {
	let Some(point) = respawn_point(ctx, e.player).cloned() else { return };
	let Some((instance, world)) = ctx.instances.iter().find(|(_, i)| i.dimension_key == point.dimension) else {
		lost(ctx, e.player);
		return;
	};
	let state = world.get_block(point.position);
	let found = if point.forced {
		Some((point.position.x as f64 + 0.5, point.position.y as f64, point.position.z as f64 + 0.5)).map(|(x, y, z)| (Vec3::new(x, y, z), point.yaw))
	} else {
		match state {
			Some(state) if is_bed(state) && beds_work(world) => {
				let parts = [point.position, other_half(state, point.position)];
				stand_up_position(world, &parts).map(|pos| (pos, face(pos, point.position)))
			}
			Some(state) if is_anchor(state) && charges(state) > 0 && !beds_work(world) => {
				let pos = stand_up_position(world, &[point.position]);
				if pos.is_some()
					&& let Some(less) = with_property(state, "charges", &(charges(state) - 1).to_string())
					&& let Some(world) = ctx.instances.get_mut(instance)
				{
					world.set_block(point.position, less);
				}
				pos.map(|pos| (pos, face(pos, point.position)))
			}
			_ => None,
		}
	};
	match found {
		Some((position, yaw)) => {
			e.respawn_instance = instance;
			e.position = position;
			e.yaw = yaw;
			e.pitch = 0.0;
		}
		None => lost(ctx, e.player),
	}
}

/// The yaw from `from` to the middle of the block `to` (vanilla: the player looks at the bed).
fn face(from: Vec3, to: BlockPos) -> f32 {
	let (dx, dz) = (to.x as f64 + 0.5 - from.x, to.z as f64 + 0.5 - from.z);
	(dz.atan2(dx).to_degrees() - 90.0) as f32
}

/// The bed or the anchor is gone: remove the point, and the client shows "You have no home bed or
/// charged respawn anchor, or it was obstructed".
fn lost(ctx: &mut GameContext, player: PlayerId) {
	set_respawn_point(ctx, player, None, false);
	if let Some(p) = ctx.players.get(player) {
		p.connection.send(Packet::GameEvent(GameEventPacket::new(GameEventType::NoRespawnBlockAvailable, 0.0)));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::default_state;

	#[test]
	fn saved_point_round_trip() {
		let point = RespawnPoint {
			dimension: DimensionKey::the_nether(),
			position: BlockPos::new(3, 70, -9),
			yaw: 90.0,
			forced: true,
		};
		assert_eq!(RespawnPoint::from_nbt(&point.to_nbt()).unwrap(), point);
	}

	#[test]
	fn bed_halves() {
		let foot = with_property(default_state("red_bed").unwrap(), "facing", "east").unwrap();
		assert_eq!(other_half(foot, BlockPos::new(0, 0, 0)), BlockPos::new(1, 0, 0));
		let head = with_property(foot, "part", "head").unwrap();
		assert_eq!(other_half(head, BlockPos::new(1, 0, 0)), BlockPos::new(0, 0, 0));
		assert_eq!(face(Vec3::new(0.5, 0.0, -0.5), BlockPos::new(0, 0, 0)), 0.0, "south is yaw 0");
	}
}
