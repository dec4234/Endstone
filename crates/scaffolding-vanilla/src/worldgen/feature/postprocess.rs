//! `LevelChunk.postProcessGeneration`: the last step of a generated chunk. For each block of the
//! postprocessing list, in the vanilla order:
//!
//! - a block with a fluid gets one fluid tick (`FlowingFluid.tick`): the fluid spreads down, or to
//!   the sides on the shortest path to a hole.
//! - a fluid block (`LiquidBlock`) gets its block tick: a water source above soul sand or magma
//!   becomes a bubble column, with the water sources above it.
//! - another block gets the shape updates from its neighbors (`Block.updateFromNeighbourShapes`):
//!   fences, walls, panes, bars and stairs connect, and blocks that lose their support break.
//!
//! Vanilla runs this when the chunk becomes a ticking chunk, and these changes can write to the
//! neighbor chunks. Scaffolding runs it when the chunk is finished (the chunk and its 8 neighbors are
//! decorated) and writes only to the chunk itself, because the neighbors can already be finished.
//!
//! Not done: the block updates that the new fluid blocks start in vanilla (`setBlockAndUpdate`:
//! lava next to water becomes obsidian or cobblestone, and the neighbors get shape updates), the
//! scheduled ticks that these updates add, and the light check of mushrooms (they need a light
//! level below 13 on most blocks, and Scaffolding has no light during the generation).

use super::predicate::is_solid;
use super::vegetation::can_survive;
use super::{PostProcessPos, Region};
use crate::blocks::{BlockReader, neighbor_update};
use crate::worldgen::reference::has_fluid;
use crate::worldgen::structure::processor::in_tag;
use sandstone::protocol::game::world::block_physics::collision_shape;
use sandstone::protocol::game::world::block_states::{AIR, LAVA, STONE, WATER};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::ChunkPos;
use scaffolding_core::instance::block::{BlockPos, block_info, block_name, default_state, is_air, property, with_property};
use std::collections::HashMap;
use std::sync::OnceLock;

impl BlockReader for Region<'_> {
	fn block_at(&self, pos: BlockPos) -> i32 {
		self.block(pos.x, pos.y, pos.z)
	}
}

/// Run the postprocessing of the center chunk of the region, and clear its list.
pub fn post_process(region: &mut Region) {
	let center = region.center();
	let marks: Vec<PostProcessPos> = region.chunks[4].post_processing().collect();
	region.chunks[4].clear_post_processing();
	let (base_x, base_z) = (center.x * 16, center.z * 16);
	for mark in marks {
		let pos = (base_x + mark.x as i32, mark.y, base_z + mark.z as i32);
		let state = region.block(pos.0, pos.1, pos.2);
		let fluid = FluidState::of(state);
		if fluid.kind != Kind::Empty {
			let mut ctx = Writer {
				region: &mut *region,
				center,
			};
			ctx.fluid_tick(pos, state, fluid);
		}
		if is_liquid_block(state) {
			liquid_tick(region, center, pos, state);
		} else {
			let new = update_from_neighbour_shapes(region, pos, state);
			if new != state {
				Writer {
					region: &mut *region,
					center,
				}
				.set(pos, new);
			}
		}
	}
}

type Pos = (i32, i32, i32);

/// The horizontal directions in the vanilla order (`Direction.Plane.HORIZONTAL`).
const HORIZONTAL: [BlockFace; 4] = [BlockFace::North, BlockFace::East, BlockFace::South, BlockFace::West];

fn offset(face: BlockFace) -> Pos {
	scaffolding_core::instance::block::face_offset(face)
}

fn relative((x, y, z): Pos, face: BlockFace) -> Pos {
	let (dx, dy, dz) = offset(face);
	(x + dx, y + dy, z + dz)
}

fn opposite(face: BlockFace) -> BlockFace {
	scaffolding_core::instance::block::opposite(face)
}

/// Writes to the center chunk only.
struct Writer<'r, 'a> {
	region: &'r mut Region<'a>,
	center: ChunkPos,
}

impl Writer<'_, '_> {
	fn block(&self, (x, y, z): Pos) -> i32 {
		self.region.block(x, y, z)
	}

	/// `setBlock` with no updates of the neighbors. A block outside the center chunk is not set.
	fn set(&mut self, (x, y, z): Pos, state: i32) {
		if ChunkPos::of_block(x, z) == self.center {
			self.region.set_block_known_shape(x, y, z, state);
		}
	}
}

/// A fluid type of a fluid state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Empty,
	Water,
	Lava,
}

/// A vanilla `FluidState`: the fluid, source or flowing, the amount (1 to 8) and `falling`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FluidState {
	kind: Kind,
	source: bool,
	amount: u8,
	falling: bool,
}

impl FluidState {
	const EMPTY: Self = Self {
		kind: Kind::Empty,
		source: false,
		amount: 0,
		falling: false,
	};

	/// `BlockState.getFluidState`.
	fn of(state: i32) -> Self {
		let Some(info) = block_info(state) else { return Self::EMPTY };
		let kind = if info.first_id == WATER {
			Kind::Water
		} else if info.first_id == LAVA {
			Kind::Lava
		} else if has_fluid(state) {
			return Self::source(Kind::Water, false);
		} else {
			return Self::EMPTY;
		};
		let level: u8 = property(state, "level").and_then(|l| l.parse().ok()).unwrap_or(0);
		match level {
			0 => Self::source(kind, false),
			1..=7 => Self::flowing(kind, 8 - level, false),
			_ => Self::flowing(kind, 8, true),
		}
	}

	fn source(kind: Kind, falling: bool) -> Self {
		Self {
			kind,
			source: true,
			amount: 8,
			falling,
		}
	}

	fn flowing(kind: Kind, amount: u8, falling: bool) -> Self {
		Self {
			kind,
			source: false,
			amount,
			falling,
		}
	}

	/// `createLegacyBlock`: the fluid block with the legacy `level`.
	fn legacy_block(self) -> i32 {
		let block = match self.kind {
			Kind::Empty => return AIR,
			Kind::Water => WATER,
			Kind::Lava => LAVA,
		};
		let level = if self.source {
			0
		} else {
			8 - self.amount.min(8)
				+ if self.falling {
					8
				} else {
					0
				}
		};
		with_property(block, "level", &level.to_string()).unwrap_or(block)
	}

	/// `getOwnHeight`.
	fn own_height(self) -> f32 {
		self.amount as f32 / 9.0
	}
}

/// The settings of one flowing fluid in the overworld (`WaterFluid` and `LavaFluid`, no fast
/// lava, the default source conversion game rules: water yes, lava no).
struct Fluid {
	kind: Kind,
	slope_find_distance: i32,
	drop_off: u8,
	converts_to_source: bool,
}

const WATER_FLUID: Fluid = Fluid {
	kind: Kind::Water,
	slope_find_distance: 4,
	drop_off: 1,
	converts_to_source: true,
};

const LAVA_FLUID: Fluid = Fluid {
	kind: Kind::Lava,
	slope_find_distance: 2,
	drop_off: 2,
	converts_to_source: false,
};

/// True for `water` and `lava` (`LiquidBlock`).
fn is_liquid_block(state: i32) -> bool {
	block_info(state).is_some_and(|b| b.first_id == WATER || b.first_id == LAVA)
}

/// True for the blocks that hold a fluid of their own (`LiquidBlockContainer`): the waterlogged
/// blocks, kelp and seagrass.
fn is_container(state: i32) -> bool {
	property(state, "waterlogged").is_some() || matches!(block_name(state), Some("minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass"))
}

/// `canHoldAnyFluid`.
fn can_hold_any_fluid(state: i32) -> bool {
	is_container(state) || in_tag("minecraft:washed_away_by_fluids", state)
}

/// `canHoldSpecificFluid`: a container takes only a water source (`SimpleWaterloggedBlock`), kelp
/// and seagrass take nothing.
fn can_hold_specific_fluid(state: i32, fluid: FluidState) -> bool {
	if !is_container(state) {
		return true;
	}
	property(state, "waterlogged").is_some() && fluid.kind == Kind::Water && fluid.source
}

const FULL: [[f64; 6]; 1] = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];

fn shape(state: i32) -> &'static [[f64; 6]] {
	collision_shape(state).unwrap_or(&FULL)
}

fn is_full(boxes: &[[f64; 6]]) -> bool {
	boxes == FULL
}

/// True if a box touches the face of its block in a direction, and covers the point `(a, b)` of
/// that face (the axes of `face_covers`).
fn covers_point(bounds: &[f64; 6], face: BlockFace, a: f64, b: f64) -> bool {
	let [min_x, min_y, min_z, max_x, max_y, max_z] = *bounds;
	let (touches, (a0, a1), (b0, b1)) = match face {
		BlockFace::Bottom => (min_y <= 0.0, (min_x, max_x), (min_z, max_z)),
		BlockFace::Top => (max_y >= 1.0, (min_x, max_x), (min_z, max_z)),
		BlockFace::North => (min_z <= 0.0, (min_x, max_x), (min_y, max_y)),
		BlockFace::South => (max_z >= 1.0, (min_x, max_x), (min_y, max_y)),
		BlockFace::West => (min_x <= 0.0, (min_z, max_z), (min_y, max_y)),
		BlockFace::East => (max_x >= 1.0, (min_z, max_z), (min_y, max_y)),
	};
	touches && a > a0 && a < a1 && b > b0 && b < b1
}

/// `Shapes.mergedFaceOccludes`: the face of `from` toward `direction` and the opposite face of
/// `to` together cover the whole face, at the precision of one pixel.
fn merged_face_occludes(from: &[[f64; 6]], to: &[[f64; 6]], direction: BlockFace) -> bool {
	let back = opposite(direction);
	(0..16).all(|i| {
		(0..16).all(|j| {
			let (a, b) = ((i as f64 + 0.5) / 16.0, (j as f64 + 0.5) / 16.0);
			from.iter().any(|r| covers_point(r, direction, a, b)) || to.iter().any(|r| covers_point(r, back, a, b))
		})
	})
}

/// `canPassThroughWall`: the fluid can go from `from` to `to` in `direction`.
fn can_pass_through_wall(direction: BlockFace, from: i32, to: i32) -> bool {
	let to_shape = shape(to);
	if is_full(to_shape) {
		return false;
	}
	let from_shape = shape(from);
	if is_full(from_shape) {
		return false;
	}
	if from_shape.is_empty() && to_shape.is_empty() {
		return true;
	}
	!merged_face_occludes(from_shape, to_shape, direction)
}

impl Fluid {
	fn for_kind(kind: Kind) -> Option<&'static Fluid> {
		match kind {
			Kind::Water => Some(&WATER_FLUID),
			Kind::Lava => Some(&LAVA_FLUID),
			Kind::Empty => None,
		}
	}

	fn is_source_of_this(&self, fluid: FluidState) -> bool {
		fluid.kind == self.kind && fluid.source
	}

	/// `canMaybePassThrough`.
	fn can_maybe_pass_through(&self, from: i32, direction: BlockFace, to: i32) -> bool {
		!self.is_source_of_this(FluidState::of(to)) && can_hold_any_fluid(to) && can_pass_through_wall(direction, from, to)
	}

	/// `canPassThrough` with the flowing fluid.
	fn can_pass_through(&self, from: i32, direction: BlockFace, to: i32) -> bool {
		self.can_maybe_pass_through(from, direction, to) && can_hold_specific_fluid(to, FluidState::flowing(self.kind, 1, false))
	}

	/// `isWaterHole`.
	fn is_hole(&self, top: i32, bottom: i32) -> bool {
		if !can_pass_through_wall(BlockFace::Bottom, top, bottom) {
			return false;
		}
		FluidState::of(bottom).kind == self.kind || (can_hold_any_fluid(bottom) && can_hold_specific_fluid(bottom, FluidState::flowing(self.kind, 1, false)))
	}

	/// `canBeReplacedWith` of the fluid at a block.
	fn can_be_replaced(&self, w: &Writer, pos: Pos, existing: FluidState, direction: BlockFace) -> bool {
		match existing.kind {
			Kind::Empty => true,
			Kind::Water => direction == BlockFace::Bottom && self.kind != Kind::Water,
			Kind::Lava => {
				let height = if FluidState::of(w.block(relative(pos, BlockFace::Top))).kind == Kind::Lava {
					1.0
				} else {
					existing.own_height()
				};
				height >= 0.444_444_45 && self.kind == Kind::Water
			}
		}
	}

	/// `getNewLiquid`: the fluid that a block gets from its neighbors.
	fn new_liquid(&self, w: &Writer, pos: Pos, state: i32) -> FluidState {
		let mut highest = 0;
		let mut sources = 0;
		for face in HORIZONTAL {
			let n = w.block(relative(pos, face));
			let fluid = FluidState::of(n);
			if fluid.kind == self.kind && can_pass_through_wall(face, state, n) {
				if fluid.source {
					sources += 1;
				}
				highest = highest.max(fluid.amount);
			}
		}
		if sources >= 2 && self.converts_to_source {
			let below = w.block(relative(pos, BlockFace::Bottom));
			if is_solid(below) || self.is_source_of_this(FluidState::of(below)) {
				return FluidState::source(self.kind, false);
			}
		}
		let above = w.block(relative(pos, BlockFace::Top));
		let above_fluid = FluidState::of(above);
		if above_fluid.kind == self.kind && can_pass_through_wall(BlockFace::Top, state, above) {
			return FluidState::flowing(self.kind, 8, true);
		}
		match highest.checked_sub(self.drop_off) {
			Some(amount) if amount > 0 => FluidState::flowing(self.kind, amount, false),
			_ => FluidState::EMPTY,
		}
	}

	/// `getSlopeDistance`.
	fn slope_distance(&self, w: &Writer, pos: Pos, pass: i32, from: BlockFace, state: i32, holes: &mut HashMap<Pos, bool>) -> i32 {
		let mut lowest = 1000;
		for face in HORIZONTAL {
			if face == from {
				continue;
			}
			let test = relative(pos, face);
			let test_state = w.block(test);
			if self.can_pass_through(state, face, test_state) {
				if self.cached_hole(w, test, holes) {
					return pass;
				}
				if pass < self.slope_find_distance {
					lowest = lowest.min(self.slope_distance(w, test, pass + 1, opposite(face), test_state, holes));
				}
			}
		}
		lowest
	}

	fn cached_hole(&self, w: &Writer, pos: Pos, holes: &mut HashMap<Pos, bool>) -> bool {
		*holes.entry(pos).or_insert_with(|| self.is_hole(w.block(pos), w.block(relative(pos, BlockFace::Bottom))))
	}

	/// `getSpread`: the directions to the nearest holes, with the new fluid of each side.
	fn spread_targets(&self, w: &Writer, pos: Pos, state: i32) -> Vec<(BlockFace, FluidState)> {
		let mut lowest = 1000;
		let mut result: Vec<(BlockFace, FluidState)> = Vec::new();
		let mut holes = HashMap::new();
		for face in HORIZONTAL {
			let test = relative(pos, face);
			let test_state = w.block(test);
			if !self.can_maybe_pass_through(state, face, test_state) {
				continue;
			}
			let new = self.new_liquid(w, test, test_state);
			if !can_hold_specific_fluid(test_state, new) {
				continue;
			}
			let distance = if self.cached_hole(w, test, &mut holes) {
				0
			} else {
				self.slope_distance(w, test, 1, opposite(face), test_state, &mut holes)
			};
			if distance < lowest {
				result.clear();
			}
			if distance <= lowest {
				if self.can_be_replaced(w, test, FluidState::of(test_state), face) {
					result.push((face, new));
				}
				lowest = distance;
			}
		}
		// `EnumMap` order: down, up, north, south, west, east.
		result.sort_by_key(|(face, _)| face_order(*face));
		result
	}
}

fn face_order(face: BlockFace) -> u8 {
	match face {
		BlockFace::Bottom => 0,
		BlockFace::Top => 1,
		BlockFace::North => 2,
		BlockFace::South => 3,
		BlockFace::West => 4,
		BlockFace::East => 5,
	}
}

impl Writer<'_, '_> {
	/// `FlowingFluid.tick`.
	fn fluid_tick(&mut self, pos: Pos, mut state: i32, mut fluid: FluidState) {
		let Some(kind) = Fluid::for_kind(fluid.kind) else { return };
		if !fluid.source {
			let new = kind.new_liquid(self, pos, self.block(pos));
			if new.kind == Kind::Empty {
				fluid = new;
				state = AIR;
				self.set(pos, AIR);
			} else if new != fluid {
				fluid = new;
				state = new.legacy_block();
				self.set(pos, state);
			}
		}
		self.spread(kind, pos, state, fluid);
	}

	/// `FlowingFluid.spread`.
	fn spread(&mut self, kind: &Fluid, pos: Pos, state: i32, fluid: FluidState) {
		if fluid.kind == Kind::Empty {
			return;
		}
		let below_pos = relative(pos, BlockFace::Bottom);
		let below = self.block(below_pos);
		let below_fluid = FluidState::of(below);
		if kind.can_maybe_pass_through(state, BlockFace::Bottom, below) {
			let new = kind.new_liquid(self, below_pos, below);
			if kind.can_be_replaced(self, below_pos, below_fluid, BlockFace::Bottom) && can_hold_specific_fluid(below, new) {
				self.spread_to(kind, below_pos, below, BlockFace::Bottom, new);
				let sources = HORIZONTAL.iter().filter(|f| kind.is_source_of_this(FluidState::of(self.block(relative(pos, **f))))).count();
				if sources >= 3 {
					self.spread_to_sides(kind, pos, fluid, state);
				}
				return;
			}
		}
		if fluid.source || !kind.is_hole(state, below) {
			self.spread_to_sides(kind, pos, fluid, state);
		}
	}

	/// `spreadToSides`.
	fn spread_to_sides(&mut self, kind: &Fluid, pos: Pos, fluid: FluidState, state: i32) {
		let amount = if fluid.falling {
			7
		} else {
			fluid.amount as i32 - kind.drop_off as i32
		};
		if amount <= 0 {
			return;
		}
		for (face, new) in kind.spread_targets(self, pos, state) {
			let target = relative(pos, face);
			let target_state = self.block(target);
			self.spread_to(kind, target, target_state, face, new);
		}
	}

	/// `spreadTo` (`LavaFluid.spreadTo` makes stone where lava flows down into water).
	fn spread_to(&mut self, kind: &Fluid, pos: Pos, state: i32, direction: BlockFace, target: FluidState) {
		if kind.kind == Kind::Lava && direction == BlockFace::Bottom && FluidState::of(state).kind == Kind::Water {
			if is_liquid_block(state) {
				self.set(pos, STONE);
			}
			return;
		}
		if is_container(state) {
			// `placeLiquid`: a waterlogged block takes only a water source.
			if property(state, "waterlogged") == Some("false") && target.kind == Kind::Water && target.source {
				self.set(pos, with_property(state, "waterlogged", "true").unwrap_or(state));
			}
			return;
		}
		self.set(pos, target.legacy_block());
	}
}

/// `LiquidBlock.tick`: a full water source above soul sand or magma becomes a bubble column with
/// the water sources above it (`BubbleColumnBlock.updateColumn`).
fn liquid_tick(region: &mut Region, center: ChunkPos, pos: Pos, state: i32) {
	let fluid = FluidState::of(state);
	if fluid.kind != Kind::Water || !fluid.source {
		return;
	}
	let below = region.block(pos.0, pos.1 - 1, pos.2);
	let column = bubble_column_state(below, state);
	let mut w = Writer {
		region,
		center,
	};
	if !can_occupy(state) {
		return;
	}
	w.set(pos, column);
	let mut at = relative(pos, BlockFace::Top);
	while can_occupy(w.block(at)) {
		if ChunkPos::of_block(at.0, at.2) != center || at.1 >= w.region.min_y() + w.region.height() {
			return;
		}
		w.set(at, column);
		at = relative(at, BlockFace::Top);
	}
}

fn bubble_column(drag: bool) -> i32 {
	static STATES: OnceLock<[i32; 2]> = OnceLock::new();
	let states = STATES.get_or_init(|| {
		let column = default_state("bubble_column").unwrap_or(WATER);
		[with_property(column, "drag", "false").unwrap_or(column), with_property(column, "drag", "true").unwrap_or(column)]
	});
	states[drag as usize]
}

fn is_bubble_column(state: i32) -> bool {
	block_name(state) == Some("minecraft:bubble_column")
}

/// `BubbleColumnBlock.canOccupy`.
fn can_occupy(state: i32) -> bool {
	is_bubble_column(state) || (is_liquid_block(state) && FluidState::of(state) == FluidState::source(Kind::Water, false))
}

/// `BubbleColumnBlock.getColumnState`.
fn bubble_column_state(below: i32, occupy: i32) -> i32 {
	if is_bubble_column(below) {
		below
	} else if block_name(below) == Some("minecraft:soul_sand") {
		bubble_column(false)
	} else if block_name(below) == Some("minecraft:magma_block") {
		bubble_column(true)
	} else if is_bubble_column(occupy) {
		WATER
	} else {
		occupy
	}
}

/// `Block.updateFromNeighbourShapes` for the blocks whose shape updates Scaffolding has: the blocks
/// of `blocks::neighbor_update`, glow lichen and sculk veins, and plants that lose their ground.
pub(crate) fn update_from_neighbour_shapes(region: &Region, (x, y, z): Pos, state: i32) -> i32 {
	if is_air(state) {
		return state;
	}
	let pos = BlockPos::new(x, y, z);
	if let Some(new) = neighbor_update(region, pos, state) {
		return new;
	}
	match block_name(state) {
		Some("minecraft:glow_lichen" | "minecraft:sculk_vein" | "minecraft:resin_clump") => multiface_update(region, (x, y, z), state),
		// The mushrooms need the light level, which Scaffolding does not have here.
		Some("minecraft:brown_mushroom" | "minecraft:red_mushroom") => state,
		_ if is_plant(state) && !can_survive(state, region, (x, y, z)) => {
			if FluidState::of(state).kind == Kind::Water && property(state, "waterlogged").is_some() {
				WATER
			} else {
				AIR
			}
		}
		_ => state,
	}
}

/// The plants whose shape update is the survival check of `VegetationBlock` and its subtypes.
fn is_plant(state: i32) -> bool {
	in_tag("minecraft:flowers", state)
		|| in_tag("minecraft:saplings", state)
		|| matches!(
			block_name(state),
			Some(
				"minecraft:short_grass"
					| "minecraft:fern"
					| "minecraft:tall_grass"
					| "minecraft:large_fern"
					| "minecraft:dead_bush"
					| "minecraft:bush"
					| "minecraft:short_dry_grass"
					| "minecraft:tall_dry_grass"
					| "minecraft:firefly_bush"
					| "minecraft:sweet_berry_bush"
					| "minecraft:leaf_litter"
					| "minecraft:azalea"
					| "minecraft:flowering_azalea"
			)
		)
}

/// `MultifaceBlock.updateShape` for each side: a face whose block does not hold it goes, and the
/// block goes with its last face.
fn multiface_update(region: &Region, pos: Pos, mut state: i32) -> i32 {
	let faces = [
		(BlockFace::West, "west"),
		(BlockFace::East, "east"),
		(BlockFace::North, "north"),
		(BlockFace::South, "south"),
		(BlockFace::Bottom, "down"),
		(BlockFace::Top, "up"),
	];
	for (face, name) in faces {
		if property(state, name) != Some("true") {
			continue;
		}
		let (nx, ny, nz) = relative(pos, face);
		let neighbor = region.block(nx, ny, nz);
		if !scaffolding_core::instance::placement::is_face_sturdy(neighbor, opposite(face)) {
			state = with_property(state, name, "false").unwrap_or(state);
		}
	}
	let any = faces.iter().any(|(_, name)| property(state, name) == Some("true"));
	if any {
		state
	} else if property(state, "waterlogged") == Some("true") {
		WATER
	} else {
		AIR
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fluid_states_and_legacy_levels() {
		let water = |level: &str| with_property(WATER, "level", level).unwrap();
		assert_eq!(FluidState::of(WATER), FluidState::source(Kind::Water, false));
		assert_eq!(FluidState::of(water("3")), FluidState::flowing(Kind::Water, 5, false));
		assert_eq!(FluidState::of(water("8")), FluidState::flowing(Kind::Water, 8, true));
		for level in 0..16 {
			let state = water(&level.to_string());
			let back = FluidState::of(state).legacy_block();
			// Levels 9 to 15 are falling water of amount 8, the same as level 8.
			assert_eq!(back, water(&level.min(8).to_string()));
		}
		assert_eq!(FluidState::of(default_state("seagrass").unwrap()), FluidState::source(Kind::Water, false));
		assert!(in_tag("minecraft:washed_away_by_fluids", AIR), "air holds a fluid");
	}

	#[test]
	fn walls_stop_fluids() {
		assert!(!can_pass_through_wall(BlockFace::North, AIR, STONE));
		assert!(can_pass_through_wall(BlockFace::North, AIR, AIR));
		let slab = default_state("oak_slab").unwrap();
		assert!(can_pass_through_wall(BlockFace::North, AIR, slab), "a bottom slab does not cover the side");
		let top_slab = with_property(slab, "type", "top").unwrap();
		assert!(!can_pass_through_wall(BlockFace::Bottom, AIR, top_slab), "a top slab covers its top");
	}
}
