//! Item frames and glow item frames: vanilla `HangingEntityItem` and `ItemFrame`.
//!
//! - A right click with an item frame on a face of a block hangs a frame on that face. The frame
//!   needs a solid block behind it (or a repeater or comparator for a frame on a wall), no block
//!   collision where it hangs, and no other frame or painting in its space. A block that uses the
//!   click (for example a door) takes it first, unless the player sneaks. A survival player uses
//!   one frame. Adventure and spectator players do not place frames.
//! - A right click on an empty frame puts one of the held items in it. A right click on a frame
//!   with an item turns the item by 45 degrees.
//! - A left click on a frame with an item drops the item. A left click on an empty frame breaks
//!   it and drops the frame. Creative players get no drops.
//! - Every 100 ticks, a frame that cannot hang any more (its block is gone) breaks and drops.
//! - A filled map in a frame shows its picture to the players that see the frame.
//! - Frames that the world generation makes (the elytra of an end city) get their item and
//!   direction.
//!
//! An `ItemFrame` is the behavior of the frame entity. Use `spawn_item_frame` to hang one from a
//! plugin, and `Entity::behavior_mut::<ItemFrame>` to read or change it. The frames are not saved
//! with the chunks.

use log::debug;
use scaffolding_core::entity::meta::{Direction, MetadataValue};
use scaffolding_core::entity::physics::Aabb;
use scaffolding_core::event::{Cancellable, EntityEnterView, EntityLeaveView, GeneratedEntitySpawn, PlayerInteractBlock};
use scaffolding_core::instance::block::{face_offset, opposite};
use scaffolding_core::instance::placement::UseState;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::ui::{MapId, Sound, SoundCategory};
use scaffolding_core::{BlockPos, Entity, EntityBehavior, EntityId, EntityRef, EntityType, GameContext, Hand, InstanceId, ItemStack, PlayerId, Vec3};
use std::collections::{HashMap, HashSet};

/// Metadata index of the direction of a hanging entity (Direction).
pub const DIRECTION_INDEX: u8 = 8;
/// Metadata index of the item in a frame (Slot).
pub const ITEM_INDEX: u8 = 9;
/// Metadata index of the rotation of the item in a frame (VarInt, 0 to 7).
pub const ROTATION_INDEX: u8 = 10;
/// The number of rotations of an item in a frame (45 degrees each).
pub const ROTATIONS: u8 = 8;
/// Vanilla `HangingEntity.checkInterval`: the ticks between two checks that a frame can hang.
const CHECK_INTERVAL: u32 = 100;
/// Half the depth of a frame is 1/32, so its center is this far from the center of its block.
const WALL_OFFSET: f64 = 0.5 - 1.0 / 32.0;

/// An item frame or a glow item frame: the behavior of the frame entity.
#[derive(Debug, Clone)]
pub struct ItemFrame {
	facing: BlockFace,
	glow: bool,
	item: Option<ItemStack>,
	rotation: u8,
	fixed: bool,
	check: u32,
}

impl ItemFrame {
	/// An empty frame that hangs with its front to `facing`. `glow` makes a glow item frame.
	pub fn new(facing: BlockFace, glow: bool) -> Self {
		Self {
			facing,
			glow,
			item: None,
			rotation: 0,
			fixed: false,
			check: 0,
		}
	}

	/// A fixed frame: players cannot change it or break it, and it does not need a block behind
	/// it (vanilla `Fixed`).
	pub fn fixed(mut self, fixed: bool) -> Self {
		self.fixed = fixed;
		self
	}

	/// The direction of the front of the frame. The frame hangs on the block on the other side.
	pub fn facing(&self) -> BlockFace {
		self.facing
	}

	pub fn is_glow(&self) -> bool {
		self.glow
	}

	pub fn is_fixed(&self) -> bool {
		self.fixed
	}

	/// The item in the frame.
	pub fn item(&self) -> Option<&ItemStack> {
		self.item.as_ref()
	}

	/// The rotation of the item, from 0 to 7 (45 degrees each).
	pub fn rotation(&self) -> u8 {
		self.rotation
	}

	/// The entity type of the frame.
	pub fn entity_type(&self) -> Option<EntityType> {
		EntityType::from_name(if self.glow {
			"minecraft:glow_item_frame"
		} else {
			"minecraft:item_frame"
		})
	}

	/// The item that the frame drops when it breaks.
	pub fn frame_item(&self) -> Option<ItemStack> {
		ItemStack::of(if self.glow {
			"minecraft:glow_item_frame"
		} else {
			"minecraft:item_frame"
		})
	}

	/// The name of a frame sound, for example `minecraft:entity.item_frame.place`.
	fn sound(&self, name: &str) -> Sound {
		let frame = if self.glow {
			"glow_item_frame"
		} else {
			"item_frame"
		};
		Sound::new(format!("minecraft:entity.{frame}.{name}")).category(SoundCategory::Blocks)
	}
}

impl EntityBehavior for ItemFrame {
	fn as_any(&self) -> Option<&dyn std::any::Any> {
		Some(self)
	}

	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.check += 1;
		if self.check < CHECK_INTERVAL {
			return;
		}
		self.check = 0;
		let Some(e) = ctx.entities.get(entity) else { return };
		let (instance, pos) = (e.instance(), block_of(e.position()));
		if !self.fixed && !survives(ctx, instance, pos, self.facing, self.has_map(), Some(entity)) {
			self.break_frame(ctx, entity, None);
		}
	}

	fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, player: PlayerId, hand: Hand) {
		if self.fixed {
			return;
		}
		let Some(p) = ctx.players.get(player).filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator) else {
			return;
		};
		let creative = p.game_mode == GameMode::Creative;
		let (slot, held) = (p.hand_slot(hand), p.item_in_hand(hand).cloned());
		let Some(position) = ctx.entities.get(entity).map(Entity::position) else { return };
		let instance = p.instance();
		if self.item.is_some() {
			self.rotation = (self.rotation + 1) % ROTATIONS;
			if let Some(e) = ctx.entities.get_mut(entity) {
				e.metadata_mut().set(ROTATION_INDEX, MetadataValue::VarInt(VarInt(i32::from(self.rotation))));
			}
			ctx.play_sound(instance, position, &self.sound("rotate_item"));
			return;
		}
		let Some(held) = held else { return };
		self.set_item(ctx, entity, Some(held.copy_with_count(1)));
		ctx.play_sound(instance, position, &self.sound("add_item"));
		if !creative && let Some(p) = ctx.players.get_mut(player) {
			let rest = (held.count() > 1).then(|| held.copy_with_count(held.count() - 1));
			p.inventory_mut().set(slot, rest);
		}
	}

	fn attack(&mut self, ctx: &mut GameContext, entity: EntityId, player: PlayerId) {
		if self.fixed || ctx.entities.get(entity).is_none_or(Entity::is_invulnerable) {
			return;
		}
		let Some(p) = ctx.players.get(player).filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator) else {
			return;
		};
		let creative = p.game_mode == GameMode::Creative;
		if self.item.is_none() {
			self.break_frame(ctx, entity, Some(creative));
			return;
		}
		let Some((instance, position)) = ctx.entities.get(entity).map(|e| (e.instance(), e.position())) else {
			return;
		};
		let item = self.item.clone();
		self.set_item(ctx, entity, None);
		ctx.play_sound(instance, position, &self.sound("remove_item"));
		if !creative && let Some(item) = item {
			drop_at(ctx, instance, position, self.facing, item);
		}
	}

	fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
		Some(self)
	}
}

impl ItemFrame {
	fn has_map(&self) -> bool {
		self.item.as_ref().and_then(MapId::of).is_some()
	}

	/// Put an item in the frame (one item of the stack), or take it out with `None`. The
	/// viewers see the change at the end of the tick. This plays no sound and drops nothing.
	///
	/// Call it on the behavior of a frame entity: `entity` is the frame.
	pub fn set_item(&mut self, ctx: &mut GameContext, entity: EntityId, item: Option<ItemStack>) {
		let item = item.map(|i| i.copy_with_count(1));
		let old_map = self.item.as_ref().and_then(MapId::of);
		let new_map = item.as_ref().and_then(MapId::of);
		self.item = item;
		if let Some(e) = ctx.entities.get_mut(entity) {
			e.metadata_mut().set(ITEM_INDEX, MetadataValue::Slot(ItemStack::slot_data(self.item.as_ref())));
		}
		if old_map != new_map {
			let frames = ctx.resources.get_or_insert_with(FrameMaps::default);
			match new_map {
				Some(map) => frames.frames.insert(entity, map),
				None => frames.frames.remove(&entity),
			};
			for map in old_map.into_iter().chain(new_map) {
				refresh_map_viewers(ctx, map);
			}
		}
	}

	/// Break the frame: remove the entity, play the break sound, and drop the frame and its item
	/// unless `creative` is `Some(true)` (the attacker is a creative player).
	fn break_frame(&mut self, ctx: &mut GameContext, entity: EntityId, creative: Option<bool>) {
		let Some((instance, position)) = ctx.entities.get(entity).map(|e| (e.instance(), e.position())) else {
			return;
		};
		let item = self.item.take();
		ctx.remove_entity(entity);
		if let Some(map) = item.as_ref().and_then(MapId::of) {
			if let Some(frames) = ctx.resources.get_mut::<FrameMaps>() {
				frames.frames.remove(&entity);
			}
			refresh_map_viewers(ctx, map);
		}
		ctx.play_sound(instance, position, &self.sound("break"));
		if creative == Some(true) {
			return;
		}
		if let Some(frame) = self.frame_item() {
			drop_at(ctx, instance, position, self.facing, frame);
		}
		if let Some(item) = item {
			drop_at(ctx, instance, position, self.facing, item);
		}
	}
}

/// Hang a frame on the block behind `pos` with its front to `facing`, if it can hang there (see
/// the module documentation). Returns the frame entity. A fixed frame needs no block behind it.
pub fn spawn_item_frame(ctx: &mut GameContext, instance: InstanceId, pos: BlockPos, frame: ItemFrame) -> Option<EntityId> {
	if !frame.fixed && !survives(ctx, instance, pos, frame.facing, frame.has_map(), None) {
		return None;
	}
	let entity_type = frame.entity_type()?;
	let (dx, dy, dz) = face_offset(frame.facing);
	let center = |block: i32, d: i32| f64::from(block) + 0.5 - f64::from(d) * WALL_OFFSET;
	let position = Vec3::new(center(pos.x, dx), center(pos.y, dy), center(pos.z, dz));
	// `HangingEntity.setDirection`: a frame on a wall looks out of the wall, a frame on a floor
	// or a ceiling looks up or down.
	let (yaw, pitch) = match frame.facing {
		BlockFace::South => (0.0, 0.0),
		BlockFace::West => (90.0, 0.0),
		BlockFace::North => (180.0, 0.0),
		BlockFace::East => (270.0, 0.0),
		BlockFace::Top => (0.0, -90.0),
		BlockFace::Bottom => (0.0, 90.0),
	};
	let mut entity = Entity::new(entity_type, position).with_rotation(yaw, pitch).with_data(frame.facing as i32);
	let metadata = entity.metadata_mut();
	metadata.set(DIRECTION_INDEX, MetadataValue::Direction(direction(frame.facing)));
	metadata.set(ITEM_INDEX, MetadataValue::Slot(ItemStack::slot_data(frame.item.as_ref())));
	metadata.set(ROTATION_INDEX, MetadataValue::VarInt(VarInt(i32::from(frame.rotation))));
	let map = frame.item.as_ref().and_then(MapId::of);
	let id = ctx.spawn_entity(instance, entity.with_behavior(frame))?;
	if let Some(map) = map {
		ctx.resources.get_or_insert_with(FrameMaps::default).frames.insert(id, map);
	}
	Some(id)
}

/// The listeners of the item frames. `BlocksPlugin` calls it.
pub(super) fn register_events(ctx: &mut GameContext) {
	ctx.entity_persistence.register("scaffolding:item_frame", save_frame, load_frame);
	ctx.events.on(place_frame);
	ctx.events.on(|ctx: &mut GameContext, e: &mut GeneratedEntitySpawn| generated_frame(ctx, e));
	ctx.events.on(|ctx: &mut GameContext, e: &mut EntityEnterView| view_changed(ctx, e.target));
	ctx.events.on(|ctx: &mut GameContext, e: &mut EntityLeaveView| view_changed(ctx, e.target));
}

fn save_frame(entity: &Entity) -> Option<NbtCompound> {
	let frame = entity.behavior::<ItemFrame>()?;
	let mut nbt = NbtCompound::new_no_name();
	nbt.add("facing", frame.facing as i8);
	nbt.add("glow", frame.glow);
	nbt.add("rotation", frame.rotation as i8);
	nbt.add("fixed", frame.fixed);
	nbt.add("check", i64::from(frame.check));
	if let Some(item) = &frame.item {
		nbt.add("item", item.to_nbt());
	}
	Some(nbt)
}

fn load_frame(entity: &mut Entity, nbt: &NbtCompound) -> anyhow::Result<()> {
	let facing = match nbt.get("facing") {
		Some(NbtTag::Byte(0)) => BlockFace::Bottom,
		Some(NbtTag::Byte(1)) => BlockFace::Top,
		Some(NbtTag::Byte(2)) => BlockFace::North,
		Some(NbtTag::Byte(3)) => BlockFace::South,
		Some(NbtTag::Byte(4)) => BlockFace::West,
		Some(NbtTag::Byte(5)) => BlockFace::East,
		_ => anyhow::bail!("invalid item frame facing"),
	};
	let mut frame = ItemFrame::new(facing, nbt.get_bool("glow").unwrap_or(false)).fixed(nbt.get_bool("fixed").unwrap_or(false));
	if let Some(NbtTag::Byte(rotation)) = nbt.get("rotation") {
		frame.rotation = rotation.rem_euclid(ROTATIONS as i8) as u8;
	}
	if let Some(NbtTag::Long(check)) = nbt.get("check") {
		frame.check = u32::try_from(*check).unwrap_or_default();
	}
	frame.item = match entity.metadata().get(ITEM_INDEX) {
		Some(MetadataValue::Slot(slot)) => ItemStack::from_slot(slot),
		_ => match nbt.get("item") {
			Some(NbtTag::Compound(item)) => ItemStack::from_nbt(item),
			_ => None,
		},
	};
	let metadata = entity.metadata_mut();
	metadata.set(DIRECTION_INDEX, MetadataValue::Direction(direction(frame.facing)));
	metadata.set(ITEM_INDEX, MetadataValue::Slot(ItemStack::slot_data(frame.item.as_ref())));
	metadata.set(ROTATION_INDEX, MetadataValue::VarInt(VarInt(i32::from(frame.rotation))));
	entity.set_behavior(frame);
	Ok(())
}

/// A right click with an item frame on a block hangs a frame on the clicked face.
fn place_frame(ctx: &mut GameContext, e: &mut PlayerInteractBlock) {
	let glow = match e.item.as_ref().map(ItemStack::name) {
		Some("minecraft:item_frame") => false,
		Some("minecraft:glow_item_frame") => true,
		_ => return,
	};
	let Some(p) = ctx.players.get(e.player) else { return };
	if p.is_dead() || matches!(p.game_mode, GameMode::Adventure | GameMode::Spectator) {
		return;
	}
	if block_uses_click(ctx, e) {
		return;
	}
	let (creative, slot) = (p.game_mode == GameMode::Creative, p.hand_slot(e.hand));
	let pos = e.position.relative(e.face);
	let frame = ItemFrame::new(e.face, glow);
	let sound = frame.sound("place");
	let Some(id) = spawn_item_frame(ctx, e.instance, pos, frame) else {
		debug!("An item frame cannot hang at {pos:?} with its front to {:?}", e.face);
		return;
	};
	// The click is used: the core does not try to place a block, and sends the hand slot again.
	e.cancel();
	if let Some(position) = ctx.entities.get(id).map(Entity::position) {
		ctx.play_sound(e.instance, position, &sound);
	}
	if !creative && let Some(item) = e.item.as_ref() {
		let rest = (item.count() > 1).then(|| item.copy_with_count(item.count() - 1));
		if let Some(p) = ctx.players.get_mut(e.player) {
			p.inventory_mut().set(slot, rest);
		}
	}
}

/// True if the clicked block uses the click (a door or a trapdoor), as the core decides it: a
/// sneaking player with an item uses the item.
fn block_uses_click(ctx: &GameContext, e: &PlayerInteractBlock) -> bool {
	let Some(p) = ctx.players.get(e.player) else { return false };
	if p.is_sneaking() {
		return false;
	}
	let Some(instance) = ctx.instances.get(e.instance) else { return false };
	let Some(rule) = ctx.placement_rules.get(e.block) else { return false };
	let state = UseState {
		instance,
		position: e.position,
		block: e.block,
		face: e.face,
		cursor: e.cursor,
		hand: e.hand,
		player_position: p.position,
		yaw: p.yaw,
		pitch: p.pitch,
	};
	rule.block_use(&state).is_some()
}

/// Give a frame of the world generation its behavior: vanilla `ItemFrame.readAdditionalSaveData`
/// (`Facing`, `Item`, `ItemRotation`, `Fixed`, `Invisible`).
fn generated_frame(ctx: &mut GameContext, e: &mut GeneratedEntitySpawn) {
	let Some(entity) = ctx.entities.get(e.entity) else { return };
	let glow = match entity.entity_type().name() {
		"minecraft:item_frame" => false,
		"minecraft:glow_item_frame" => true,
		_ => return,
	};
	let byte = |name: &str| match e.data.get(name) {
		Some(NbtTag::Byte(b)) => Some(*b),
		_ => None,
	};
	let facing = match byte("Facing") {
		Some(0) => BlockFace::Bottom,
		Some(1) => BlockFace::Top,
		Some(2) => BlockFace::North,
		Some(4) => BlockFace::West,
		Some(5) => BlockFace::East,
		_ => BlockFace::South,
	};
	let mut frame = ItemFrame::new(facing, glow).fixed(byte("Fixed") == Some(1));
	frame.item = match e.data.get("Item") {
		Some(NbtTag::Compound(item)) => ItemStack::from_nbt(item).map(|i| i.copy_with_count(1)),
		_ => None,
	};
	frame.rotation = byte("ItemRotation").map_or(0, |r| r.rem_euclid(ROTATIONS as i8) as u8);
	let invisible = byte("Invisible") == Some(1);
	let pos = block_position(&e.data).unwrap_or_else(|| block_of(entity.position()));
	let instance = e.instance;
	ctx.remove_entity(e.entity);
	// The generator checked the place. A fixed spawn does not check it again.
	let fixed = frame.fixed;
	let Some(id) = spawn_item_frame(ctx, instance, pos, frame.fixed(true)) else { return };
	if let Some(entity) = ctx.entities.get_mut(id) {
		if let Some(frame) = entity.behavior_mut::<ItemFrame>() {
			frame.fixed = fixed;
		}
		if invisible {
			entity.metadata_mut().set_flag(scaffolding_core::entity::meta::EntityFlag::INVISIBLE, true);
		}
	}
}

/// The `block_pos` (or the old `TileX`, `TileY`, `TileZ`) of a saved hanging entity.
fn block_position(data: &NbtCompound) -> Option<BlockPos> {
	if let Some(NbtTag::IntArray(a)) = data.get("block_pos")
		&& let [x, y, z] = a.list.as_slice()
	{
		return Some(BlockPos::new(*x, *y, *z));
	}
	let int = |name: &str| match data.get(name) {
		Some(NbtTag::Int(v)) => Some(*v),
		_ => None,
	};
	Some(BlockPos::new(int("TileX")?, int("TileY")?, int("TileZ")?))
}

/// The block of a frame at `position`.
fn block_of(position: Vec3) -> BlockPos {
	BlockPos::containing(position.x, position.y, position.z)
}

fn direction(face: BlockFace) -> Direction {
	match face {
		BlockFace::Bottom => Direction::Down,
		BlockFace::Top => Direction::Up,
		BlockFace::North => Direction::North,
		BlockFace::South => Direction::South,
		BlockFace::West => Direction::West,
		BlockFace::East => Direction::East,
	}
}

fn face(direction: Direction) -> BlockFace {
	match direction {
		Direction::Down => BlockFace::Bottom,
		Direction::Up => BlockFace::Top,
		Direction::North => BlockFace::North,
		Direction::South => BlockFace::South,
		Direction::West => BlockFace::West,
		Direction::East => BlockFace::East,
	}
}

/// The box of a frame in block `pos` (vanilla `ItemFrame.calculateBoundingBox`): 1/16 deep
/// against the wall, 12/16 wide, or a full block wide with a map.
pub fn frame_box(pos: BlockPos, facing: BlockFace, map: bool) -> Aabb {
	let (dx, dy, dz) = face_offset(facing);
	let width = if map {
		1.0
	} else {
		0.75
	};
	let size = |d: i32| {
		if d == 0 {
			width
		} else {
			1.0 / 16.0
		}
	};
	let center = |block: i32, d: i32| f64::from(block) + 0.5 - f64::from(d) * WALL_OFFSET;
	let (cx, cy, cz) = (center(pos.x, dx), center(pos.y, dy), center(pos.z, dz));
	let (hx, hy, hz) = (size(dx) / 2.0, size(dy) / 2.0, size(dz) / 2.0);
	Aabb::new(Vec3::new(cx - hx, cy - hy, cz - hz), Vec3::new(cx + hx, cy + hy, cz + hz))
}

/// True if a frame can hang in block `pos` with its front to `facing` (vanilla
/// `ItemFrame.survives`): a solid block (or a repeater or comparator for a wall frame) behind it,
/// no block collision in its box, and no other hanging entity in its box. `except` is the frame
/// itself.
pub fn survives(ctx: &GameContext, instance: InstanceId, pos: BlockPos, facing: BlockFace, map: bool, except: Option<EntityId>) -> bool {
	let Some(world) = ctx.instances.get(instance) else { return false };
	let Some(behind) = world.get_block(pos.relative(opposite(facing))) else { return false };
	let horizontal = !matches!(facing, BlockFace::Top | BlockFace::Bottom);
	let diode = matches!(super::short_name(behind), "repeater" | "comparator");
	if !is_solid(behind) && !(horizontal && diode) {
		return false;
	}
	let area = frame_box(pos, facing, map);
	// The blocks that the box touches: a map frame reaches into the blocks next to it.
	let (min, max) = (block_of(area.min), block_of(Vec3::new(area.max.x - 1e-7, area.max.y - 1e-7, area.max.z - 1e-7)));
	for x in min.x..=max.x {
		for y in min.y..=max.y {
			for z in min.z..=max.z {
				let Some(state) = world.get_block(BlockPos::new(x, y, z)) else { return false };
				let shape = collision_shape(state).unwrap_or(&[]);
				let offset = Vec3::new(f64::from(x), f64::from(y), f64::from(z));
				let hit = shape.iter().any(|b| {
					let part = Aabb::new(Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5])).offset(offset);
					part.intersects(&area)
				});
				if hit {
					return false;
				}
			}
		}
	}
	!ctx.entities
		.in_instance(instance)
		.any(|(id, e)| Some(id) != except && hanging_box(e).is_some_and(|b| b.intersects(&area)))
}

/// Vanilla `BlockState.isSolid` (the legacy solid flag): the bounds of the collision shape are
/// 1 block high, or their mean size is at least 0.7291666 (35/48). A fence is solid, a carpet is
/// not.
pub fn is_solid(state: i32) -> bool {
	let Some(shape) = collision_shape(state).filter(|s| !s.is_empty()) else { return false };
	let min = |i: usize| shape.iter().map(|b| b[i]).fold(f64::INFINITY, f64::min);
	let max = |i: usize| shape.iter().map(|b| b[i]).fold(f64::NEG_INFINITY, f64::max);
	let (x, y, z) = (max(3) - min(0), max(4) - min(1), max(5) - min(2));
	(x + y + z) / 3.0 >= 0.729_166_666_666_666_6 || y >= 1.0
}

/// The box of a hanging entity (a frame or a painting), or `None` for other entities.
fn hanging_box(entity: &Entity) -> Option<Aabb> {
	match entity.entity_type().name() {
		"minecraft:item_frame" | "minecraft:glow_item_frame" => {
			let facing = match entity.metadata().get(DIRECTION_INDEX) {
				Some(MetadataValue::Direction(d)) => face(*d),
				_ => BlockFace::South,
			};
			let map = match entity.metadata().get(ITEM_INDEX) {
				Some(MetadataValue::Slot(slot)) => ItemStack::from_slot(slot).as_ref().and_then(MapId::of).is_some(),
				_ => false,
			};
			Some(frame_box(block_of(entity.position()), facing, map))
		}
		"minecraft:painting" => Some(entity.bounding_box()),
		_ => None,
	}
}

/// Drop an item from a frame (vanilla `HangingEntity.spawnAtLocation`): a little out of the wall,
/// with the small random push of a new item entity.
fn drop_at(ctx: &mut GameContext, instance: InstanceId, position: Vec3, facing: BlockFace, item: ItemStack) {
	let (dx, _, dz) = face_offset(facing);
	let at = Vec3::new(position.x + f64::from(dx) * 0.15, position.y, position.z + f64::from(dz) * 0.15);
	let seed = ctx.tick.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ position.x.to_bits() ^ position.z.to_bits().rotate_left(17);
	let spread = |shift: u32| ((seed >> shift) & 0xFFFF) as f64 / 65535.0 * 0.2 - 0.1;
	ctx.spawn_item(instance, at, item, Vec3::new(spread(0), 0.2, spread(16)));
}

/// The frames that hold a filled map, and the map viewers that the frames added.
#[derive(Debug, Default)]
struct FrameMaps {
	frames: HashMap<EntityId, MapId>,
	/// The players that a frame made a viewer of each map. A viewer that another plugin added is
	/// not here, so a frame does not remove it.
	viewers: HashMap<MapId, HashSet<PlayerId>>,
}

/// A frame came into or went out of the view of a player.
fn view_changed(ctx: &mut GameContext, target: EntityRef) {
	let Some(id) = target.as_entity() else { return };
	if let Some(map) = ctx.entities.get(id).and_then(|entity| entity.behavior::<ItemFrame>()).and_then(ItemFrame::item).and_then(MapId::of) {
		ctx.resources.get_or_insert_with(FrameMaps::default).frames.insert(id, map);
	}
	let Some(map) = ctx.resources.get::<FrameMaps>().and_then(|f| f.frames.get(&id).copied()) else {
		return;
	};
	refresh_map_viewers(ctx, map);
}

/// Make the players that see a frame with `map` the viewers of the map, so that they get its
/// picture.
fn refresh_map_viewers(ctx: &mut GameContext, map: MapId) {
	let Some(mut frames) = ctx.resources.remove::<FrameMaps>() else { return };
	frames.frames.retain(|id, _| ctx.entities.contains(*id));
	let showing: Vec<EntityRef> = frames.frames.iter().filter(|(_, m)| **m == map).map(|(id, _)| EntityRef::Entity(*id)).collect();
	let want: HashSet<PlayerId> = ctx.players.iter().filter(|(_, p)| showing.iter().any(|f| p.can_see(*f))).map(|(id, _)| id).collect();
	let added = frames.viewers.entry(map).or_default();
	if let Some(data) = ctx.maps.get_mut(map) {
		for player in added.difference(&want).copied().collect::<Vec<_>>() {
			data.remove_viewer(player);
			added.remove(&player);
		}
		for player in want {
			if !added.contains(&player) && data.add_viewer(player) {
				added.insert(player);
			}
		}
	}
	if added.is_empty() {
		frames.viewers.remove(&map);
	}
	ctx.resources.insert(frames);
}
