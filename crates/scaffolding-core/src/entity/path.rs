//! Pathfinding for entities: a node grid from the block collision shapes and an A* search.
//!
//! A node is a block position where the feet of the entity can stand: there is a floor below
//! (or a low block such as a slab in the node block), and the bounding box of the entity fits
//! above the floor. From a node, the search can walk to the next node (also up a step that is
//! not higher than `PathOptions::step_height`), jump one block up, fall down a safe distance,
//! and go through doors (if `PathOptions::open_doors` is true). Diagonal moves do not cut
//! corners. Lava, fire, cactus, magma blocks and other blocks that hurt are not in paths.
//!
//! There are three ways to search:
//! - `find_path` searches now, on the thread that calls it, with no budget.
//! - `GameContext::find_path` queues a search for an entity, and `GameContext::poll_path` gives
//!   the result. Short searches run on the game thread, in the path budget of the instance (see
//!   `Instance::path_budget`): a search that needs more nodes continues in the next tick, so that
//!   200 mobs that search at the same time do not make a tick too long. A long search (see
//!   `PathOptions::async_distance`) runs off the game thread with a snapshot of the chunks near
//!   the path, and its result comes back on the game loop.
//! - A `Navigator` (for an `EntityBehavior`) keeps a path to a goal. It searches again only when
//!   the goal moves far, a block on the path changes, the entity is stuck, or the path ends
//!   before the goal.
//!
//! The search has three modes (`NavMode`):
//! - `Walk` (the default): the nodes above. With `PathOptions::can_float`, the top of water is a
//!   node too (a mob that swims across). With `PathOptions::climb`, paths go up and down ladders,
//!   vines and scaffolding. With `PathOptions::climb_walls`, paths go straight up walls (a spider).
//! - `Swim`: a node is a block where the box of the entity is all in water. Paths go in all six
//!   directions (fish, squid, guardians).
//! - `Fly`: a node is a block where the box of the entity is in air (no fluid). Paths go in all
//!   six directions (bees, bats, ghasts).
//!
//! A search has a node limit and a distance limit. If it cannot get to the goal, the path goes
//! to the node nearest to the goal (`Path::reached_goal` is false).

use crate::entity::physics::Physics;
use crate::entity::{EntityId, EntityType};
use crate::game::GameContext;
use crate::instance::block::{BlockPos, block_name, property};
use crate::instance::chunk::{Chunk, ChunkPos};
use crate::instance::{Instance, InstanceId};
use crate::player::Vec3;
use crate::scheduler::TaskId;
use sandstone::protocol::game::world::block_physics::collision_shape;
use sandstone::protocol::game::world::block_state_table::BLOCK_STATE_COUNT;
use slotmap::{SlotMap, new_key_type};
use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::collections::{BinaryHeap, HashMap};
use std::fmt::{Debug, Formatter};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::LazyLock;

/// The default path budget of an instance: the path nodes that the searches on the game thread
/// can visit in one tick, for all entities in the instance.
pub const DEFAULT_PATH_BUDGET: usize = 20_000;

const EPSILON: f64 = 1.0e-5;
const FULL: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];

// ---------------------------------------------------------------------------------------------
// Block classes
// ---------------------------------------------------------------------------------------------

/// The block hurts an entity in it or on it (lava, fire, cactus, magma and others).
const DANGER: u8 = 1;
/// Water, or a waterlogged block.
pub(crate) const WATER: u8 = 2;
/// A closed door that a mob can open (all doors but iron doors).
const DOOR: u8 = 4;
/// A door or a fence: a mob in this block does not jump out of it (vanilla `MoveControl`).
const NO_JUMP: u8 = 8;
/// A ladder, a vine or scaffolding: an entity in it climbs.
pub(crate) const CLIMBABLE: u8 = 16;
/// Lava.
pub(crate) const LAVA: u8 = 32;

/// What the pathfinding must know about one block state. One table for all states, so that a
/// node check does no name or property lookups.
#[derive(Clone, Copy)]
struct BlockClass {
	shape: &'static [[f64; 6]],
	/// The top of the collision shape, in blocks from the bottom of the block (0 for no
	/// collision, 1.5 for a fence).
	top: f64,
	flags: u8,
}

static CLASSES: LazyLock<Box<[BlockClass]>> = LazyLock::new(|| (0..BLOCK_STATE_COUNT).map(classify).collect());

fn classify(state: i32) -> BlockClass {
	let mut shape = collision_shape(state).unwrap_or(FULL);
	let name = block_name(state).unwrap_or("").trim_start_matches("minecraft:");
	let mut flags = 0;
	if name.ends_with("_door") || name.ends_with("_fence") {
		flags |= NO_JUMP;
	}
	if name.ends_with("_door") {
		// A door is thin, at one side of its block, so the box of an entity at the block center
		// does not touch it. Like vanilla, a closed door is a full block and an open door is
		// open space.
		if property(state, "open") == Some("true") {
			shape = &[];
		} else {
			shape = FULL;
			if name != "iron_door" {
				flags |= DOOR;
			}
		}
	}
	let top = shape.iter().map(|b| b[4]).fold(0.0, f64::max);
	if matches!(
		name,
		"ladder" | "vine" | "scaffolding" | "twisting_vines" | "twisting_vines_plant" | "weeping_vines" | "weeping_vines_plant" | "cave_vines" | "cave_vines_plant"
	) {
		flags |= CLIMBABLE;
	}
	if name == "lava" {
		flags |= LAVA;
	}
	match name {
		"lava" | "fire" | "soul_fire" | "cactus" | "magma_block" | "sweet_berry_bush" | "wither_rose" | "powder_snow" => flags |= DANGER,
		"campfire" | "soul_campfire" if property(state, "lit") == Some("true") => flags |= DANGER,
		"water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" => flags |= WATER,
		_ => {}
	}
	if property(state, "waterlogged") == Some("true") {
		flags |= WATER;
	}
	BlockClass {
		shape,
		top,
		flags,
	}
}

/// The pathfinding flags of a block state (`WATER`, `LAVA`, `CLIMBABLE` and others).
pub(crate) fn block_flags(state: i32) -> u8 {
	class_of(state).flags
}

fn class_of(state: i32) -> BlockClass {
	usize::try_from(state).ok().and_then(|i| CLASSES.get(i).copied()).unwrap_or(BlockClass {
		shape: FULL,
		top: 1.0,
		flags: 0,
	})
}

// ---------------------------------------------------------------------------------------------
// Block views
// ---------------------------------------------------------------------------------------------

/// The blocks that a search reads: an `Instance` on the game thread, or a `ChunkSnapshot` off
/// the game thread. A position in a chunk that the view does not have is a solid block.
pub trait BlockView {
	fn view_chunk(&self, pos: ChunkPos) -> Option<&Chunk>;

	/// Sky light at a block, when available to this view.
	fn view_sky_light(&self, _pos: BlockPos) -> Option<u8> {
		None
	}

	/// The `Instance::block_stamp` of the blocks in the view. A path keeps it, to find later
	/// block changes.
	fn view_stamp(&self) -> u64 {
		0
	}
}

impl BlockView for Instance {
	fn view_chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
		self.chunk(pos)
	}

	fn view_sky_light(&self, pos: BlockPos) -> Option<u8> {
		self.sky_light(pos)
	}

	fn view_stamp(&self) -> u64 {
		self.block_stamp()
	}
}

/// A copy of some chunks of an instance, for a search off the game thread. The copy is cheap:
/// the chunk sections share their block arrays with the instance (copy on write).
pub struct ChunkSnapshot {
	chunks: HashMap<ChunkPos, Chunk>,
	stamp: u64,
}

impl ChunkSnapshot {
	/// A copy of the loaded chunks from `min` to `max` (both included).
	pub fn new(instance: &Instance, min: ChunkPos, max: ChunkPos) -> Self {
		let mut chunks = HashMap::new();
		for x in min.x..=max.x {
			for z in min.z..=max.z {
				let pos = ChunkPos::new(x, z);
				if let Some(chunk) = instance.chunk(pos) {
					chunks.insert(pos, chunk.save_copy());
				}
			}
		}
		Self {
			chunks,
			stamp: instance.block_stamp(),
		}
	}

	/// The number of chunks in the copy.
	pub fn len(&self) -> usize {
		self.chunks.len()
	}

	pub fn is_empty(&self) -> bool {
		self.chunks.is_empty()
	}
}

impl BlockView for ChunkSnapshot {
	fn view_chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
		self.chunks.get(&pos)
	}

	fn view_stamp(&self) -> u64 {
		self.stamp
	}
}

/// Reads blocks from a view, and keeps the last chunk: most reads are in the same chunk.
struct Reader<'a, V: BlockView + ?Sized> {
	view: &'a V,
	last: Cell<(ChunkPos, Option<&'a Chunk>)>,
}

impl<'a, V: BlockView + ?Sized> Reader<'a, V> {
	fn new(view: &'a V) -> Self {
		Self {
			view,
			last: Cell::new((ChunkPos::new(i32::MIN, i32::MIN), None)),
		}
	}

	/// The class of a block, or `None` if the view does not have the chunk or `y` is below the
	/// world (both are solid for the search). Above the world is air.
	fn class(&self, x: i32, y: i32, z: i32) -> Option<BlockClass> {
		let pos = ChunkPos::new(x >> 4, z >> 4);
		let (last_pos, last) = self.last.get();
		let chunk = if last_pos == pos {
			last
		} else {
			let chunk = self.view.view_chunk(pos);
			self.last.set((pos, chunk));
			chunk
		}?;
		if y >= chunk.max_y() {
			return Some(class_of(0));
		}
		chunk.block((x & 15) as u8, y, (z & 15) as u8).map(class_of)
	}
}

// ---------------------------------------------------------------------------------------------
// Options, nodes and paths
// ---------------------------------------------------------------------------------------------

/// How an entity moves in a path search (see the module documentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavMode {
	/// On the ground (the default).
	#[default]
	Walk,
	/// In water only.
	Swim,
	/// In the air.
	Fly,
}

/// The settings of a path search: the size and the moves of the entity, and the limits.
#[derive(Debug, Clone, PartialEq)]
pub struct PathOptions {
	/// Walk, swim or fly.
	pub mode: NavMode,
	/// A walking entity can swim across the top of water (the vanilla `canFloat`). The `Float`
	/// goal sets it.
	pub can_float: bool,
	/// A walking entity can climb ladders, vines and scaffolding.
	pub climb: bool,
	/// A walking entity can climb walls (a spider), at most `max_climb` blocks high.
	pub climb_walls: bool,
	/// The highest wall that `climb_walls` climbs, in blocks. The default is 16.
	pub max_climb: i32,
	/// The size of the bounding box on X and Z, in blocks.
	pub width: f64,
	/// The size of the bounding box on Y, in blocks.
	pub height: f64,
	/// The highest step that the entity walks up with no jump (0.6 for most mobs).
	pub step_height: f64,
	/// The highest step that the entity can jump up. The default 1.125 is one block (and a
	/// carpet), not a fence (1.5).
	pub jump_height: f64,
	/// The largest safe fall, in blocks. The default is 3 (no fall damage).
	pub max_fall: f64,
	/// The largest number of nodes that one search visits.
	pub max_nodes: usize,
	/// The largest horizontal distance of a node from the start, in blocks.
	pub max_distance: f64,
	/// A node within this distance of the goal reaches the goal. With 0, only the goal column
	/// (one block up or down) reaches it.
	pub reach: f64,
	/// Paths can go through closed doors that are not iron doors. The entity must open them
	/// (see `NodeKind::Door`).
	pub open_doors: bool,
	/// Diagonal moves (they do not cut corners).
	pub diagonal: bool,
	/// The added cost of a node in water. Higher values keep the entity out of water.
	pub water_cost: f64,
	/// When set, keep paths out of direct sunlight at this height above the feet.
	/// These searches use the live light map and run within the instance's path budget.
	pub shade_eye_height: Option<f64>,
	/// A queued search (`GameContext::find_path`) with a distance from the start to the goal of
	/// at least this value runs off the game thread. `None`: always on the game thread.
	pub async_distance: Option<f64>,
}

impl PathOptions {
	/// The options for an entity of this size, with the vanilla mob moves.
	pub fn new(width: f64, height: f64) -> Self {
		Self {
			mode: NavMode::Walk,
			can_float: false,
			climb: false,
			climb_walls: false,
			max_climb: 16,
			width,
			height,
			step_height: 0.6,
			jump_height: 1.125,
			max_fall: 3.0,
			max_nodes: 2_000,
			max_distance: 48.0,
			reach: 0.0,
			open_doors: false,
			diagonal: true,
			water_cost: 4.0,
			shade_eye_height: None,
			async_distance: Some(24.0),
		}
	}

	pub(crate) fn permits_light_at(&self, view: &(impl BlockView + ?Sized), feet: Vec3) -> bool {
		self.shade_eye_height.is_none_or(|height| {
			let eye = BlockPos::new(feet.x.floor() as i32, (feet.y + height).floor() as i32, feet.z.floor() as i32);
			view.view_sky_light(eye).is_some_and(|light| light < 15)
		})
	}

	/// The options for an entity with this physics: its bounding box and its step height.
	pub fn for_physics(physics: &Physics) -> Self {
		let mut options = Self::new(physics.width, physics.height);
		options.step_height = physics.step_height;
		options
	}

	/// The options for an entity type: its vanilla bounding box, and the vanilla moves: flying
	/// mobs fly, water mobs swim, and spiders climb walls.
	pub fn for_type(entity_type: EntityType) -> Self {
		let mut options = Self::for_physics(&Physics::for_type(entity_type));
		let name = entity_type.name().trim_start_matches("minecraft:");
		if crate::entity::physics::is_flying_type(name) {
			options.mode = NavMode::Fly;
		} else if crate::entity::physics::is_aquatic_type(name) {
			options.mode = NavMode::Swim;
		}
		options.climb_walls = matches!(name, "spider" | "cave_spider");
		options
	}

	pub fn with_mode(mut self, mode: NavMode) -> Self {
		self.mode = mode;
		self
	}

	pub fn with_float(mut self, can_float: bool) -> Self {
		self.can_float = can_float;
		self
	}

	pub fn with_climbing(mut self, climb: bool) -> Self {
		self.climb = climb;
		self
	}

	pub fn with_wall_climbing(mut self, climb_walls: bool) -> Self {
		self.climb_walls = climb_walls;
		self
	}

	pub fn with_max_nodes(mut self, nodes: usize) -> Self {
		self.max_nodes = nodes;
		self
	}

	pub fn with_max_distance(mut self, distance: f64) -> Self {
		self.max_distance = distance;
		self
	}

	pub fn with_max_fall(mut self, distance: f64) -> Self {
		self.max_fall = distance;
		self
	}

	pub fn with_reach(mut self, reach: f64) -> Self {
		self.reach = reach;
		self
	}

	pub fn with_open_doors(mut self, open_doors: bool) -> Self {
		self.open_doors = open_doors;
		self
	}

	pub fn with_diagonal(mut self, diagonal: bool) -> Self {
		self.diagonal = diagonal;
		self
	}

	pub fn with_async_distance(mut self, distance: Option<f64>) -> Self {
		self.async_distance = distance;
		self
	}
}

/// How the entity gets to a node from the node before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
	/// The first node: the position of the entity.
	Start,
	/// Walk (also up a low step, or down a small drop).
	Walk,
	/// Jump up.
	Jump,
	/// Walk off an edge and fall.
	Fall,
	/// Go through a closed door. Open it first.
	Door,
	/// Climb up or down a ladder, or up a wall.
	Climb,
	/// Swim (`NavMode::Swim`).
	Swim,
	/// Fly (`NavMode::Fly`).
	Fly,
}

impl NodeKind {
	/// True for the moves in three dimensions (climb, swim and fly): the entity must get near
	/// the node on Y too.
	pub fn is_vertical(self) -> bool {
		matches!(self, NodeKind::Climb | NodeKind::Swim | NodeKind::Fly)
	}
}

/// One node of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathNode {
	/// The block that holds the feet.
	pub pos: BlockPos,
	/// The Y of the floor (the feet), for example `pos.y + 0.5` on a slab.
	pub floor: f64,
	pub kind: NodeKind,
}

impl PathNode {
	/// The point to walk to: the center of the block, on the floor.
	pub fn position(&self) -> Vec3 {
		Vec3::new(self.pos.x as f64 + 0.5, self.floor, self.pos.z as f64 + 0.5)
	}
}

/// The result of a search: the nodes from the start to the goal (or to the node nearest to the
/// goal).
#[derive(Debug, Clone)]
pub struct Path {
	nodes: Vec<PathNode>,
	reached: bool,
	exhausted: bool,
	goal: Vec3,
	stamp: u64,
	chunks: Vec<ChunkPos>,
	visited: usize,
}

impl Path {
	/// All nodes. The first node is the start.
	pub fn nodes(&self) -> &[PathNode] {
		&self.nodes
	}

	/// The last node.
	pub fn end(&self) -> &PathNode {
		self.nodes.last().expect("a path has the start node")
	}

	pub fn len(&self) -> usize {
		self.nodes.len()
	}

	/// Always false: a path has at least the start node.
	pub fn is_empty(&self) -> bool {
		self.nodes.is_empty()
	}

	/// True if the path goes to the goal. False if it goes to the node nearest to the goal (the
	/// goal is too far, the search used all its nodes, or there is no way).
	pub fn reached_goal(&self) -> bool {
		self.reached
	}

	/// True if the path does not reach the goal and there is no way to the goal: the search
	/// visited all nodes that it could get to in the distance limit. False if the node limit
	/// stopped the search (a new search from the end of the path can get nearer).
	pub fn has_no_way(&self) -> bool {
		self.exhausted
	}

	/// The goal of the search.
	pub fn goal(&self) -> Vec3 {
		self.goal
	}

	/// The number of nodes that the search visited.
	pub fn nodes_visited(&self) -> usize {
		self.visited
	}

	/// The chunks that the path goes through.
	pub fn chunks(&self) -> &[ChunkPos] {
		&self.chunks
	}

	/// True if no chunk of the path changed after the search (see `Instance::chunk_stamp`). This
	/// is fast. Block changes count after the sync pass of their tick.
	pub fn is_up_to_date(&self, instance: &Instance) -> bool {
		self.chunks.iter().all(|c| instance.chunk_stamp(*c).is_some_and(|s| s <= self.stamp))
	}

	/// True if the nodes from `from` to the end are still nodes of the same height. This is
	/// fast if no chunk of the path changed (`is_up_to_date`). Otherwise it checks each node.
	pub fn is_walkable(&self, instance: &Instance, options: &PathOptions, from: usize) -> bool {
		if self.is_up_to_date(instance) {
			return true;
		}
		let grid = Grid::new(instance, options);
		self.nodes.iter().skip(from).all(|n| match grid.node(n.pos.x, n.pos.y, n.pos.z) {
			Some(info) => (info.floor - n.floor).abs() < 0.01,
			None => false,
		})
	}
}

/// Search for a path now, on this thread, with no budget. Returns `None` if the start is not a
/// node (for example, the entity is in the air or in a block).
pub fn find_path(view: &(impl BlockView + ?Sized), start: Vec3, goal: Vec3, options: &PathOptions) -> Option<Path> {
	let mut search = Search::new(view, start, goal, options.clone());
	search.run(view, usize::MAX);
	search.take_result()
}

// ---------------------------------------------------------------------------------------------
// The node grid
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct NodeInfo {
	floor: f64,
	door: bool,
	water: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Space {
	/// `dry`: a block in the box is not water.
	Clear {
		door: bool,
		water: bool,
		dry: bool,
	},
	Blocked,
}

/// The node checks, on a block view.
struct Grid<'a, V: BlockView + ?Sized> {
	reader: Reader<'a, V>,
	options: &'a PathOptions,
}

impl<'a, V: BlockView + ?Sized> Grid<'a, V> {
	fn new(view: &'a V, options: &'a PathOptions) -> Self {
		Self {
			reader: Reader::new(view),
			options,
		}
	}

	/// The collision top of a block for the floor: a door that the entity can open, and a ladder
	/// that it climbs, have none.
	fn top(&self, class: &BlockClass) -> f64 {
		if (class.flags & DOOR != 0 && self.options.open_doors) || (class.flags & CLIMBABLE != 0 && self.options.climb) {
			0.0
		} else {
			class.top
		}
	}

	/// The floor of the node at the block `(x, y, z)`: a low block in this block (a slab, a
	/// carpet), or a block below with a top of 1 or more. `None` if there is no floor at this Y.
	fn floor(&self, x: i32, y: i32, z: i32) -> Option<f64> {
		let here = self.reader.class(x, y, z)?;
		let here_top = self.top(&here);
		if here_top > EPSILON {
			return (here_top < 1.0 - EPSILON).then_some(y as f64 + here_top);
		}
		let below = self.reader.class(x, y - 1, z)?;
		let below_top = self.top(&below);
		if below_top >= 1.0 - EPSILON {
			return Some(y as f64 - 1.0 + below_top);
		}
		// In a ladder: the entity holds on with no floor.
		if self.options.climb && here.flags & CLIMBABLE != 0 {
			return Some(y as f64);
		}
		// The top of water: the entity swims.
		if self.options.can_float && here.flags & WATER != 0 && self.reader.class(x, y + 1, z).is_some_and(|c| c.flags & WATER == 0) {
			return Some(y as f64);
		}
		None
	}

	/// True if the block is a ladder that the entity climbs.
	fn climbable(&self, x: i32, y: i32, z: i32) -> bool {
		self.options.climb && self.reader.class(x, y, z).is_some_and(|c| c.flags & CLIMBABLE != 0)
	}

	/// Check the box of the entity at the center of the column `(x, z)`, from `y0` to `y1`.
	fn space(&self, x: i32, z: i32, y0: f64, y1: f64) -> Space {
		let half = self.options.width / 2.0;
		let (cx, cz) = (x as f64 + 0.5, z as f64 + 0.5);
		let (min_x, max_x) = (cx - half + EPSILON, cx + half - EPSILON);
		let (min_y, max_y) = (y0 + EPSILON, y1 - EPSILON);
		let (min_z, max_z) = (cz - half + EPSILON, cz + half - EPSILON);
		let (mut door, mut water, mut dry) = (false, false, false);
		let (bx0, bx1) = (min_x.floor() as i32, max_x.floor() as i32);
		let (by0, by1) = (min_y.floor() as i32, max_y.floor() as i32);
		let (bz0, bz1) = (min_z.floor() as i32, max_z.floor() as i32);
		for bx in bx0..=bx1 {
			for bz in bz0..=bz1 {
				// One block more below, for fences and walls (1.5 blocks high).
				for by in by0 - 1..=by1 {
					let Some(class) = self.reader.class(bx, by, bz) else {
						if by >= by0 {
							return Space::Blocked;
						}
						continue;
					};
					if by >= by0 {
						if class.flags & DANGER != 0 {
							return Space::Blocked;
						}
						water |= class.flags & WATER != 0;
						dry |= class.flags & WATER == 0;
						if class.flags & DOOR != 0 && self.options.open_doors {
							door = true;
							continue;
						}
					}
					let (fx, fy, fz) = (bx as f64, by as f64, bz as f64);
					for b in class.shape {
						if min_x < fx + b[3] && max_x > fx + b[0] && min_y < fy + b[4] && max_y > fy + b[1] && min_z < fz + b[5] && max_z > fz + b[2] {
							return Space::Blocked;
						}
					}
				}
			}
		}
		Space::Clear {
			door,
			water,
			dry,
		}
	}

	/// The node at the block `(x, y, z)`, or `None` if the entity cannot stand (or swim, or fly)
	/// there.
	fn node(&self, x: i32, y: i32, z: i32) -> Option<NodeInfo> {
		match self.options.mode {
			NavMode::Walk => {}
			NavMode::Swim | NavMode::Fly => {
				let floor = y as f64;
				return match self.space(x, z, floor, floor + self.options.height) {
					Space::Clear {
						water,
						dry,
						..
					} if (self.options.mode == NavMode::Swim && !dry) || (self.options.mode == NavMode::Fly && !water) => Some(NodeInfo {
						floor,
						door: false,
						water,
					}),
					_ => None,
				};
			}
		}
		let floor = self.floor(x, y, z)?;
		// The block that the entity stands on must not hurt.
		let ground = self.reader.class(x, (floor - 0.01).floor() as i32, z)?;
		if ground.flags & DANGER != 0 {
			return None;
		}
		match self.space(x, z, floor, floor + self.options.height) {
			Space::Clear {
				door,
				water,
				..
			} => Some(NodeInfo {
				floor,
				door,
				water,
			}),
			Space::Blocked => None,
		}
	}
}

// ---------------------------------------------------------------------------------------------
// The A* search
// ---------------------------------------------------------------------------------------------

/// A fast hash for block positions (the search does many lookups).
#[derive(Default)]
struct PosHasher(u64);

impl Hasher for PosHasher {
	fn finish(&self) -> u64 {
		self.0
	}

	fn write(&mut self, bytes: &[u8]) {
		for b in bytes {
			self.write_u64(*b as u64);
		}
	}

	fn write_i32(&mut self, n: i32) {
		self.write_u64(n as u32 as u64);
	}

	fn write_u64(&mut self, n: u64) {
		self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
	}
}

type PosMap<T> = HashMap<BlockPos, T, BuildHasherDefault<PosHasher>>;

#[derive(Debug, Clone, Copy)]
struct Record {
	pos: BlockPos,
	floor: f64,
	kind: NodeKind,
	parent: u32,
	g: f64,
	h: f64,
	closed: bool,
}

#[derive(Debug, Clone, Copy)]
struct Open {
	f: f64,
	h: f64,
	g: f64,
	index: u32,
}

impl PartialEq for Open {
	fn eq(&self, other: &Self) -> bool {
		self.cmp(other) == Ordering::Equal
	}
}

impl Eq for Open {}

impl PartialOrd for Open {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for Open {
	/// The heap is a max-heap, so the smallest cost is the largest entry. On equal cost, the
	/// node nearer to the goal goes first.
	fn cmp(&self, other: &Self) -> Ordering {
		other.f.total_cmp(&self.f).then_with(|| other.h.total_cmp(&self.h))
	}
}

const CARDINALS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAGONALS: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

/// A search that can stop and continue later (the path budget). It owns all its data, so it can
/// move to another thread.
pub(crate) struct Search {
	options: PathOptions,
	goal: Vec3,
	goal_block: BlockPos,
	start: Vec3,
	stamp: u64,
	records: Vec<Record>,
	index: PosMap<u32>,
	open: BinaryHeap<Open>,
	/// The node checks, so that each block position is checked one time.
	nodes: PosMap<Option<NodeInfo>>,
	/// The record nearest to the goal.
	best: u32,
	visited: usize,
	state: SearchState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchState {
	Running,
	/// The search found the goal (the record index), or stopped at the best node.
	Done {
		end: u32,
		reached: bool,
		/// The search visited all nodes that it could get to (in the distance limit).
		exhausted: bool,
	},
	/// The start is not a node.
	NoStart,
}

impl Search {
	pub(crate) fn new(view: &(impl BlockView + ?Sized), start: Vec3, goal: Vec3, options: PathOptions) -> Self {
		let goal_block = BlockPos::containing(goal.x, goal.y + EPSILON, goal.z);
		let mut search = Self {
			options,
			goal,
			goal_block,
			start,
			stamp: view.view_stamp(),
			records: Vec::new(),
			index: PosMap::default(),
			open: BinaryHeap::new(),
			nodes: PosMap::default(),
			best: 0,
			visited: 0,
			state: SearchState::Running,
		};
		search.add_start(view);
		search
	}

	/// The start node: the block of the feet. An entity in the air (a jump, a knockback) starts
	/// at the node below it.
	fn add_start(&mut self, view: &(impl BlockView + ?Sized)) {
		if !self.start.is_finite() || !self.goal.is_finite() {
			self.state = SearchState::NoStart;
			return;
		}
		let grid = Grid::new(view, &self.options);
		let (x, z) = (self.start.x.floor() as i32, self.start.z.floor() as i32);
		let y = (self.start.y + EPSILON).floor() as i32;
		let ys = if self.options.mode == NavMode::Walk {
			[y, y - 1, y - 2, y - 3, y - 4, y + 1]
		} else {
			[y, y + 1, y - 1, y, y, y]
		};
		let Some((y, info)) = ys.into_iter().find_map(|y| grid.node(x, y, z).map(|n| (y, n))) else {
			self.state = SearchState::NoStart;
			return;
		};
		let pos = BlockPos::new(x, y, z);
		let h = self.heuristic(pos, info.floor);
		self.records.push(Record {
			pos,
			floor: info.floor,
			kind: NodeKind::Start,
			parent: u32::MAX,
			g: 0.0,
			h,
			closed: false,
		});
		self.index.insert(pos, 0);
		self.open.push(Open {
			f: h,
			h,
			g: 0.0,
			index: 0,
		});
	}

	fn heuristic(&self, pos: BlockPos, floor: f64) -> f64 {
		let (dx, dy, dz) = (pos.x as f64 + 0.5 - self.goal.x, floor - self.goal.y, pos.z as f64 + 0.5 - self.goal.z);
		(dx * dx + dy * dy + dz * dz).sqrt()
	}

	fn is_goal(&self, record: &Record) -> bool {
		let p = record.pos;
		(p.x == self.goal_block.x && p.z == self.goal_block.z && (p.y - self.goal_block.y).abs() <= 1) || record.h <= self.options.reach
	}

	pub(crate) fn is_done(&self) -> bool {
		self.state != SearchState::Running
	}

	pub(crate) fn visited(&self) -> usize {
		self.visited
	}

	pub(crate) fn options(&self) -> &PathOptions {
		&self.options
	}

	/// The straight distance from the start to the goal.
	pub(crate) fn distance(&self) -> f64 {
		let (dx, dy, dz) = (self.goal.x - self.start.x, self.goal.y - self.start.y, self.goal.z - self.start.z);
		(dx * dx + dy * dy + dz * dz).sqrt()
	}

	/// The chunks that the search can read: the start and the goal, with the distance limit.
	pub(crate) fn chunk_area(&self) -> (ChunkPos, ChunkPos) {
		let limit = self.options.max_distance + 1.0;
		let margin = 8.0;
		let clamp = |v: f64, center: f64| v.clamp(center - limit, center + limit);
		let min_x = clamp(self.start.x.min(self.goal.x) - margin, self.start.x);
		let max_x = clamp(self.start.x.max(self.goal.x) + margin, self.start.x);
		let min_z = clamp(self.start.z.min(self.goal.z) - margin, self.start.z);
		let max_z = clamp(self.start.z.max(self.goal.z) + margin, self.start.z);
		(
			ChunkPos::new((min_x.floor() as i32) >> 4, (min_z.floor() as i32) >> 4),
			ChunkPos::new((max_x.floor() as i32) >> 4, (max_z.floor() as i32) >> 4),
		)
	}

	fn node(&mut self, grid: &Grid<impl BlockView + ?Sized>, x: i32, y: i32, z: i32) -> Option<NodeInfo> {
		*self.nodes.entry(BlockPos::new(x, y, z)).or_insert_with(|| grid.node(x, y, z))
	}

	/// The neighbor in the column `(x, z)` of a node: a walk, a jump or a fall, or a climb up the
	/// wall (with `climb_walls`).
	fn neighbor(&mut self, grid: &Grid<impl BlockView + ?Sized>, from: &Record, x: i32, z: i32) -> Option<(BlockPos, NodeInfo, NodeKind)> {
		self.walk_neighbor(grid, from, x, z).or_else(|| {
			if grid.options.climb_walls {
				self.wall_neighbor(grid, from, x, z)
			} else {
				None
			}
		})
	}

	/// Climb the wall in the column `(x, z)` to the first node above it. The entity goes up in its
	/// own column, so that column must be free up to the top of the wall.
	fn wall_neighbor(&mut self, grid: &Grid<impl BlockView + ?Sized>, from: &Record, x: i32, z: i32) -> Option<(BlockPos, NodeInfo, NodeKind)> {
		let o = grid.options;
		for dy in 2..=o.max_climb.max(2) {
			if let Some(info) = self.node(grid, x, from.pos.y + dy, z) {
				if info.door || grid.space(from.pos.x, from.pos.z, from.floor, info.floor + o.height) == Space::Blocked {
					return None;
				}
				return Some((BlockPos::new(x, from.pos.y + dy, z), info, NodeKind::Climb));
			}
		}
		None
	}

	/// The neighbor in the column `(x, z)` of a node with the floor `floor` at `y`: the same
	/// level, one block up (a step or a jump), or down (a fall).
	fn walk_neighbor(&mut self, grid: &Grid<impl BlockView + ?Sized>, from: &Record, x: i32, z: i32) -> Option<(BlockPos, NodeInfo, NodeKind)> {
		let o = grid.options;
		let (y, floor) = (from.pos.y, from.floor);
		for dy in [0, 1] {
			if let Some(info) = self.node(grid, x, y + dy, z) {
				let rise = info.floor - floor;
				let kind = if info.door {
					NodeKind::Door
				} else if rise <= o.step_height + EPSILON {
					NodeKind::Walk
				} else if rise <= o.jump_height + EPSILON && grid.space(from.pos.x, from.pos.z, floor, info.floor + o.height) != Space::Blocked {
					// The head must have space for the jump, at the start column.
					NodeKind::Jump
				} else {
					return None;
				};
				if kind == NodeKind::Door && rise > o.step_height + EPSILON {
					return None;
				}
				return Some((BlockPos::new(x, y + dy, z), info, kind));
			}
			if dy == 0 && grid.floor(x, y, z).is_some() {
				// A floor at this level, but no space: a wall. Try one block up.
				continue;
			}
			if dy == 0 && grid.space(x, z, floor, floor + o.height) != Space::Blocked {
				// No floor at this level and space to walk out: a drop.
				return self.drop(grid, floor, x, y, z);
			}
		}
		None
	}

	/// Walk off an edge into the column `(x, z)` and fall to the first floor below.
	fn drop(&mut self, grid: &Grid<impl BlockView + ?Sized>, floor: f64, x: i32, y: i32, z: i32) -> Option<(BlockPos, NodeInfo, NodeKind)> {
		let o = grid.options;
		let levels = o.max_fall.ceil() as i32 + 1;
		for d in 1..=levels {
			if let Some(info) = self.node(grid, x, y - d, z) {
				let fall = floor - info.floor;
				if fall > o.max_fall + EPSILON || info.door {
					return None;
				}
				// The whole fall must be free (and not through lava or fire).
				if grid.space(x, z, info.floor, floor + o.height) == Space::Blocked {
					return None;
				}
				let kind = if fall <= o.step_height + EPSILON {
					NodeKind::Walk
				} else {
					NodeKind::Fall
				};
				return Some((BlockPos::new(x, y - d, z), info, kind));
			}
		}
		None
	}

	fn add_neighbor(&mut self, parent: u32, pos: BlockPos, info: NodeInfo, kind: NodeKind, horizontal: f64) {
		let from = self.records[parent as usize];
		let dx = (pos.x - self.records[0].pos.x) as f64;
		let dz = (pos.z - self.records[0].pos.z) as f64;
		if dx * dx + dz * dz > self.options.max_distance * self.options.max_distance {
			return;
		}
		let mut cost = horizontal;
		match kind {
			NodeKind::Jump => cost += 0.5,
			NodeKind::Fall => cost += (from.floor - info.floor) * 0.5,
			NodeKind::Door => cost += 1.0,
			NodeKind::Climb => cost += (info.floor - from.floor).abs(),
			NodeKind::Start | NodeKind::Walk | NodeKind::Swim | NodeKind::Fly => {}
		}
		if info.water && self.options.mode == NavMode::Walk {
			cost += self.options.water_cost;
		}
		let g = from.g + cost;
		let index = match self.index.get(&pos) {
			Some(&i) => {
				let record = &mut self.records[i as usize];
				if record.closed || record.g <= g {
					return;
				}
				record.g = g;
				record.parent = parent;
				record.kind = kind;
				i
			}
			None => {
				let i = self.records.len() as u32;
				let h = self.heuristic(pos, info.floor);
				self.records.push(Record {
					pos,
					floor: info.floor,
					kind,
					parent,
					g,
					h,
					closed: false,
				});
				self.index.insert(pos, i);
				i
			}
		};
		let h = self.records[index as usize].h;
		self.open.push(Open {
			f: g + h,
			h,
			g,
			index,
		});
	}

	/// Visit at most `budget` nodes. Returns the number of visited nodes.
	pub(crate) fn run(&mut self, view: &(impl BlockView + ?Sized), budget: usize) -> usize {
		if self.state != SearchState::Running {
			return 0;
		}
		let options = self.options.clone();
		let grid = Grid::new(view, &options);
		let mut used = 0;
		while used < budget {
			if self.visited >= self.options.max_nodes {
				self.finish(self.best, false);
				break;
			}
			let Some(open) = self.open.pop() else {
				self.finish(self.best, false);
				if let SearchState::Done {
					exhausted,
					..
				} = &mut self.state
				{
					*exhausted = true;
				}
				break;
			};
			let index = open.index;
			let record = self.records[index as usize];
			if record.closed || open.g > record.g {
				continue;
			}
			self.records[index as usize].closed = true;
			self.visited += 1;
			used += 1;
			let best = &self.records[self.best as usize];
			if record.h < best.h || (record.h == best.h && record.g < best.g) {
				self.best = index;
			}
			if self.is_goal(&record) {
				self.finish(index, true);
				break;
			}

			if options.mode != NavMode::Walk {
				self.expand_3d(&grid, index, &record);
				continue;
			}
			if options.climb {
				// Up and down a ladder.
				let (x, y, z) = (record.pos.x, record.pos.y, record.pos.z);
				for (dy, ladder) in [(1, y + 1), (-1, y - 1)] {
					if grid.climbable(x, ladder, z)
						&& let Some(info) = self.node(&grid, x, y + dy, z)
						&& !info.door
					{
						self.add_neighbor(index, BlockPos::new(x, y + dy, z), info, NodeKind::Climb, 0.0);
					}
				}
			}

			let mut straight = [None; 4];
			for (i, (dx, dz)) in CARDINALS.into_iter().enumerate() {
				if let Some((pos, info, kind)) = self.neighbor(&grid, &record, record.pos.x + dx, record.pos.z + dz)
					&& options.permits_light_at(view, Vec3::new(pos.x as f64 + 0.5, info.floor, pos.z as f64 + 0.5))
				{
					straight[i] = Some((pos, info, kind));
					self.add_neighbor(index, pos, info, kind, 1.0);
				}
			}
			if self.options.diagonal {
				for (dx, dz) in DIAGONALS {
					// Both sides must be flat walks at the same level, so that the move does not
					// cut a corner.
					let side = |d: (i32, i32)| {
						let i = CARDINALS.iter().position(|c| *c == d).expect("a cardinal");
						matches!(straight[i], Some((pos, info, NodeKind::Walk)) if pos.y == record.pos.y && (info.floor - record.floor).abs() <= options.step_height + EPSILON)
					};
					if !side((dx, 0)) || !side((0, dz)) {
						continue;
					}
					let (x, z) = (record.pos.x + dx, record.pos.z + dz);
					if let Some(info) = self.node(&grid, x, record.pos.y, z)
						&& !info.door
						&& (info.floor - record.floor).abs() <= options.step_height + EPSILON
						&& options.permits_light_at(view, Vec3::new(x as f64 + 0.5, info.floor, z as f64 + 0.5))
					{
						self.add_neighbor(index, BlockPos::new(x, record.pos.y, z), info, NodeKind::Walk, std::f64::consts::SQRT_2);
					}
				}
			}
		}
		used
	}

	/// The neighbors of a swim or fly node: the six directions, and the four diagonals on X and Z
	/// (with free sides, so that the move does not cut a corner).
	fn expand_3d(&mut self, grid: &Grid<impl BlockView + ?Sized>, index: u32, record: &Record) {
		let kind = if self.options.mode == NavMode::Swim {
			NodeKind::Swim
		} else {
			NodeKind::Fly
		};
		let p = record.pos;
		let mut sides = [false; 4];
		for (i, (dx, dz)) in CARDINALS.into_iter().enumerate() {
			if let Some(info) = self.node(grid, p.x + dx, p.y, p.z + dz) {
				sides[i] = true;
				self.add_neighbor(index, BlockPos::new(p.x + dx, p.y, p.z + dz), info, kind, 1.0);
			}
		}
		for dy in [1, -1] {
			if let Some(info) = self.node(grid, p.x, p.y + dy, p.z) {
				self.add_neighbor(index, BlockPos::new(p.x, p.y + dy, p.z), info, kind, 1.0);
			}
		}
		if self.options.diagonal {
			for (dx, dz) in DIAGONALS {
				let side = |d: (i32, i32)| sides[CARDINALS.iter().position(|c| *c == d).expect("a cardinal")];
				if side((dx, 0))
					&& side((0, dz))
					&& let Some(info) = self.node(grid, p.x + dx, p.y, p.z + dz)
				{
					self.add_neighbor(index, BlockPos::new(p.x + dx, p.y, p.z + dz), info, kind, std::f64::consts::SQRT_2);
				}
			}
		}
	}

	fn finish(&mut self, end: u32, reached: bool) {
		self.state = SearchState::Done {
			end,
			reached,
			exhausted: false,
		};
	}

	/// The path, when the search is done. `None` if the start is not a node.
	pub(crate) fn take_result(&mut self) -> Option<Path> {
		let SearchState::Done {
			end,
			reached,
			exhausted,
		} = self.state
		else {
			return None;
		};
		let mut nodes = Vec::new();
		let mut i = end;
		while i != u32::MAX {
			let r = &self.records[i as usize];
			nodes.push(PathNode {
				pos: r.pos,
				floor: r.floor,
				kind: r.kind,
			});
			i = r.parent;
		}
		nodes.reverse();
		let half = self.options.width / 2.0 + 0.5;
		let mut chunks: Vec<ChunkPos> = Vec::new();
		for n in &nodes {
			let (cx, cz) = (n.pos.x as f64 + 0.5, n.pos.z as f64 + 0.5);
			for x in [cx - half, cx + half] {
				for z in [cz - half, cz + half] {
					chunks.push(ChunkPos::new((x.floor() as i32) >> 4, (z.floor() as i32) >> 4));
				}
			}
		}
		chunks.sort_unstable();
		chunks.dedup();
		Some(Path {
			nodes,
			reached,
			exhausted: exhausted && !reached,
			goal: self.goal,
			stamp: self.stamp,
			chunks,
			visited: self.visited,
		})
	}
}

// ---------------------------------------------------------------------------------------------
// Queued searches
// ---------------------------------------------------------------------------------------------

new_key_type! {
	/// A queued path search (see `GameContext::find_path`).
	pub struct PathTicket;
}

/// The state of a queued search.
#[derive(Debug, Clone)]
pub enum PathPoll {
	/// The search is not done.
	Pending,
	/// The path. It can end before the goal (see `Path::reached_goal`).
	Found(Path),
	/// No path: the start is not a node, the instance does not exist, or the ticket is not
	/// known (its result was taken, or it was not taken in time).
	NotFound,
}

pub(crate) enum Job {
	Queued(Box<Search>),
	/// Off the game thread. The task is `None` for a short time before the spawn.
	Running(Option<TaskId>),
	/// The result, and the tick when the search was done.
	Done(Option<Path>, u64),
}

pub(crate) struct Request {
	pub(crate) instance: InstanceId,
	pub(crate) job: Job,
}

/// The queued path searches: `GameContext::paths`. Use `GameContext::find_path` to queue a
/// search.
pub struct Pathfinder {
	pub(crate) requests: SlotMap<PathTicket, Request>,
	/// The searches on the game thread, oldest first.
	pub(crate) queue: VecDeque<PathTicket>,
	pub(crate) running: usize,
	/// The largest number of searches that run off the game thread at the same time. More long
	/// searches wait, or run on the game thread. The default is 8.
	pub max_async: usize,
	pub(crate) nodes_last_tick: usize,
}

impl Default for Pathfinder {
	fn default() -> Self {
		Self {
			requests: SlotMap::with_key(),
			queue: VecDeque::new(),
			running: 0,
			max_async: 8,
			nodes_last_tick: 0,
		}
	}
}

impl Pathfinder {
	/// The number of searches that are not done (on the game thread and off it).
	pub fn pending(&self) -> usize {
		self.queue.len() + self.running
	}

	/// The number of searches that run off the game thread now.
	pub fn running_async(&self) -> usize {
		self.running
	}

	/// The number of nodes that the searches on the game thread visited in the last tick, for
	/// all instances.
	pub fn nodes_last_tick(&self) -> usize {
		self.nodes_last_tick
	}
}

impl Debug for Pathfinder {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Pathfinder")
			.field("requests", &self.requests.len())
			.field("queue", &self.queue.len())
			.field("running", &self.running)
			.finish()
	}
}

// ---------------------------------------------------------------------------------------------
// The navigator
// ---------------------------------------------------------------------------------------------

/// The vanilla jump rule (`MoveControl`) for an entity at `position` that walks to `target`
/// (the next point of a path). The entity jumps only when:
///
/// - the target is higher than `options.step_height` and nearer than 1 block horizontally (or
///   the width of the entity, if more), or
/// - its feet are in a block, below the top of the collision shape (not a door or a fence).
///
/// It does not jump when it only touches a wall: then the navigator finds that it is stuck and
/// searches again.
pub fn wants_jump(view: &(impl BlockView + ?Sized), position: Vec3, target: Vec3, options: &PathOptions) -> bool {
	let (dx, dz) = (target.x - position.x, target.z - position.z);
	if target.y - position.y > options.step_height && dx * dx + dz * dz < options.width.max(1.0) {
		return true;
	}
	let (x, y, z) = (position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
	Reader::new(view).class(x, y, z).is_some_and(|c| c.top > 0.0 && c.flags & NO_JUMP == 0 && position.y < y as f64 + c.top)
}

/// The floor height of the node at the block `pos`: the Y where an entity with these options can
/// stand in this block. `None` if it cannot stand there (no floor, no space, or danger).
pub fn node_floor(view: &(impl BlockView + ?Sized), pos: BlockPos, options: &PathOptions) -> Option<f64> {
	Grid::new(view, options).node(pos.x, pos.y, pos.z).map(|n| n.floor)
}

/// Keeps a path from an entity to a goal, for an `EntityBehavior`. Call `tick` each tick: it
/// gives the next point to walk to, and searches again only when it must (the path cache):
///
/// - the goal moved more than `repath_distance` (or 1/8 of the distance to the goal, if that is
///   more) from the goal of the path,
/// - a block on the path changed and a node of the path is not a node now,
/// - the entity did not get to the next node in `stuck_ticks` ticks,
/// - the entity is at the end of a path that does not reach the goal (if the search found that
///   there is no way, only after `10 * repath_interval` ticks).
///
/// The navigator does not move the entity: the behavior walks to the point (and jumps for a
/// `NodeKind::Jump` node, and opens a door for a `NodeKind::Door` node).
#[derive(Debug, Clone)]
pub struct Navigator {
	pub options: PathOptions,
	/// See the type documentation. The default is 1 block.
	pub repath_distance: f64,
	/// The smallest number of ticks between two searches for a moved goal. The default is 10.
	pub repath_interval: u64,
	/// The default is 60.
	pub stuck_ticks: u64,
	goal: Option<Vec3>,
	path: Option<Path>,
	next: usize,
	pending: Option<(PathTicket, Vec3)>,
	last_search: Option<u64>,
	last_progress: u64,
	failed: bool,
}

impl Navigator {
	pub fn new(options: PathOptions) -> Self {
		Self {
			options,
			repath_distance: 1.0,
			repath_interval: 10,
			stuck_ticks: 60,
			goal: None,
			path: None,
			next: 0,
			pending: None,
			last_search: None,
			last_progress: 0,
			failed: false,
		}
	}

	/// A navigator for an entity type (its vanilla bounding box).
	pub fn for_type(entity_type: EntityType) -> Self {
		Self::new(PathOptions::for_type(entity_type))
	}

	/// Walk to a goal. A small change of the goal keeps the path (see the type documentation).
	pub fn set_goal(&mut self, goal: Vec3) {
		self.goal = goal.is_finite().then_some(goal);
	}

	/// Change the sunlight restriction and refresh the route to the current goal.
	pub fn set_shade_eye_height(&mut self, ctx: &mut GameContext, height: Option<f64>) {
		if self.options.shade_eye_height == height {
			return;
		}
		self.options.shade_eye_height = height;
		if let Some((ticket, _)) = self.pending.take() {
			ctx.cancel_path(ticket);
		}
		self.path = None;
		self.last_search = None;
		self.failed = false;
	}

	/// Stop: no goal and no path.
	pub fn stop(&mut self) {
		self.goal = None;
		self.path = None;
		self.pending = None;
		self.failed = false;
	}

	pub fn goal(&self) -> Option<Vec3> {
		self.goal
	}

	/// The current path.
	pub fn path(&self) -> Option<&Path> {
		self.path.as_ref()
	}

	/// The node to walk to now.
	pub fn next_node(&self) -> Option<&PathNode> {
		self.path.as_ref().and_then(|p| p.nodes.get(self.next))
	}

	/// The index of `next_node` in the path.
	pub fn next_index(&self) -> usize {
		self.next
	}

	/// True while a search runs.
	pub fn is_searching(&self) -> bool {
		self.pending.is_some()
	}

	/// True if the last search found no path (the start is not a node).
	pub fn has_failed(&self) -> bool {
		self.failed
	}

	/// True if the entity is at the end of a path that reaches the goal.
	pub fn has_arrived(&self) -> bool {
		self.path.as_ref().is_some_and(|p| p.reached && self.next >= p.nodes.len())
	}

	/// True if the navigator has nothing more to do for its goal: no goal, the entity is at the
	/// end of the path to the goal, or no path was found. A search that runs is not done.
	pub fn is_done(&self) -> bool {
		let Some(goal) = self.goal else { return true };
		if self.failed {
			return true;
		}
		if self.pending.is_some() {
			return false;
		}
		self.path.as_ref().is_some_and(|p| {
			let (dx, dy, dz) = (goal.x - p.goal.x, goal.y - p.goal.y, goal.z - p.goal.z);
			self.next >= p.nodes.len() && (dx * dx + dy * dy + dz * dz).sqrt() <= self.repath_distance
		})
	}

	/// Update the path for the entity, and return the point to walk to (`None`: stand still).
	pub fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) -> Option<Vec3> {
		let (position, instance) = {
			let e = ctx.entities.get(entity)?;
			(e.position(), e.instance())
		};
		let now = ctx.tick;
		if let Some((ticket, goal)) = self.pending {
			match ctx.poll_path(ticket) {
				PathPoll::Pending => {}
				PathPoll::Found(path) => {
					self.pending = None;
					self.failed = false;
					self.set_path(path, goal, position, now);
				}
				PathPoll::NotFound => {
					self.pending = None;
					self.failed = true;
					self.path = None;
				}
			}
		}
		let goal = self.goal?;
		let inst = ctx.instances.get(instance)?;

		let mut must_search = false;
		if let Some(path) = &self.path
			&& !path.is_walkable(inst, &self.options, self.next)
		{
			self.path = None;
			must_search = true;
		}
		self.advance(position, now);
		// Light can change independently of collision and while a search is pending.
		if self.next_node().is_some_and(|node| !self.options.permits_light_at(inst, node.position())) {
			self.path = None;
			must_search = true;
		}

		let since_search = self.last_search.map_or(u64::MAX, |t| now.saturating_sub(t));
		let wants_search = match &self.path {
			None => true,
			Some(path) => {
				let (dx, dy, dz) = (goal.x - path.goal.x, goal.y - path.goal.y, goal.z - path.goal.z);
				let moved = (dx * dx + dy * dy + dz * dz).sqrt();
				let (ex, ez) = (goal.x - position.x, goal.z - position.z);
				let threshold = self.repath_distance.max((ex * ex + ez * ez).sqrt() / 8.0);
				let at_end = self.next >= path.nodes.len();
				// At the end of a path with no way to the goal, a new search gives the same
				// path: wait for a move of the goal, or try again after a long time (a block
				// change away from the path can open a way).
				let retry = if path.exhausted {
					self.repath_interval * 10
				} else {
					self.repath_interval
				};
				moved > threshold || (at_end && !path.reached && since_search >= retry) || (!at_end && now.saturating_sub(self.last_progress) > self.stuck_ticks)
			}
		};
		if self.pending.is_none() && (must_search || (wants_search && since_search >= self.repath_interval)) {
			self.pending = Some((ctx.find_path(instance, position, goal, &self.options), goal));
			self.last_search = Some(now);
		}
		self.next_node().map(PathNode::position)
	}

	fn set_path(&mut self, path: Path, goal: Vec3, position: Vec3, now: u64) {
		let mut path = path;
		path.goal = goal;
		self.path = Some(path);
		self.next = 1;
		self.last_progress = now;
		self.advance(position, now);
	}

	/// Go to the next node while the entity is at the current one.
	fn advance(&mut self, position: Vec3, now: u64) {
		let Some(path) = &self.path else { return };
		let reach = if self.options.width > 0.75 {
			self.options.width / 2.0
		} else {
			0.75 - self.options.width / 2.0
		};
		while let Some(node) = path.nodes.get(self.next) {
			let p = node.position();
			let (dx, dz) = (p.x - position.x, p.z - position.z);
			let vertical = if node.kind.is_vertical() {
				0.6
			} else {
				1.0
			};
			if dx * dx + dz * dz < reach * reach && (position.y - node.floor).abs() < vertical {
				self.next += 1;
				self.last_progress = now;
			} else {
				break;
			}
		}
	}
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use sandstone::protocol::game::world::block_states::{AIR, IRON_DOOR, LADDER, LAVA, OAK_DOOR, OAK_FENCE, OAK_SLAB, STONE, WATER};

	/// The ground top is at y = 0 (stone from -4 to -1).
	pub(crate) fn world() -> Instance {
		let dim = DimensionType::OVERWORLD;
		let mut instance = Instance::new(dim, FlatGenerator::new(&dim, &[FlatLayer::new(STONE, 64)], "minecraft:plains"));
		for x in -4..4 {
			for z in -4..4 {
				instance.load_chunk(ChunkPos::new(x, z));
			}
		}
		instance
	}

	fn options() -> PathOptions {
		PathOptions::new(0.6, 1.95)
	}

	pub(crate) fn wall(instance: &mut Instance, x: i32, z0: i32, z1: i32, height: i32) {
		for z in z0..=z1 {
			for y in 0..height {
				instance.set_block(BlockPos::new(x, y, z), STONE);
			}
		}
	}

	pub(crate) fn at(x: i32, z: i32) -> Vec3 {
		Vec3::new(x as f64 + 0.5, 0.0, z as f64 + 0.5)
	}

	/// No node of the path is inside a block, and each step is one block on X or Z (or both).
	pub(crate) fn check(instance: &Instance, path: &Path) {
		let o = options();
		let grid = Grid::new(instance, &o);
		for pair in path.nodes().windows(2) {
			let (a, b) = (pair[0].pos, pair[1].pos);
			assert!((a.x - b.x).abs() <= 1 && (a.z - b.z).abs() <= 1, "{a:?} {b:?}");
		}
		for n in path.nodes() {
			assert!(grid.node(n.pos.x, n.pos.y, n.pos.z).is_some(), "{n:?} is not a node");
		}
	}

	#[test]
	fn the_flat_ground_gives_a_straight_path() {
		let instance = world();
		let path = find_path(&instance, at(0, 0), at(10, 0), &options()).unwrap();
		assert!(path.reached_goal());
		assert_eq!(path.len(), 11);
		assert_eq!(path.end().pos, BlockPos::new(10, 0, 0));
		assert!(path.nodes()[1..].iter().all(|n| n.kind == NodeKind::Walk && n.floor == 0.0));
		check(&instance, &path);
	}

	#[test]
	fn a_shade_restricted_path_routes_around_a_sunlit_gap() {
		let mut instance = world();
		for x in 1..=7 {
			for z in 1..=3 {
				if (x, z) != (4, 1) {
					instance.set_block(BlockPos::new(x, 3, z), STONE);
				}
			}
		}
		instance.light_chunk(ChunkPos::new(0, 0));
		let start = at(1, 1);
		let goal = at(7, 1);
		let mut options = options();
		let direct = find_path(&instance, start, goal, &options).unwrap();
		assert!(direct.nodes().iter().any(|node| node.pos == BlockPos::new(4, 0, 1)));

		options.shade_eye_height = Some(1.65);
		let shaded = find_path(&instance, start, goal, &options).unwrap();
		assert!(shaded.reached_goal());
		assert!(shaded.nodes().iter().all(|node| options.permits_light_at(&instance, node.position())));
	}

	#[test]
	fn the_path_goes_around_a_wall_and_does_not_cut_corners() {
		let mut instance = world();
		wall(&mut instance, 5, -5, 5, 3);
		let path = find_path(&instance, at(0, 0), at(10, 0), &options()).unwrap();
		assert!(path.reached_goal());
		check(&instance, &path);
		assert!(path.nodes().iter().any(|n| n.pos.z.abs() >= 6), "the path goes around the wall end");
		// The corner of the wall: no diagonal move goes past it.
		for pair in path.nodes().windows(2) {
			let (a, b) = (pair[0].pos, pair[1].pos);
			if a.x != b.x && a.z != b.z {
				assert!(instance.get_block(BlockPos::new(a.x, 0, b.z)) != Some(STONE) && instance.get_block(BlockPos::new(b.x, 0, a.z)) != Some(STONE));
			}
		}
	}

	#[test]
	fn jumps_up_one_block_but_not_two() {
		let mut instance = world();
		wall(&mut instance, 3, -20, 20, 1);
		let path = find_path(&instance, at(0, 0), at(6, 0), &options()).unwrap();
		assert!(path.reached_goal());
		let jump = path.nodes().iter().find(|n| n.kind == NodeKind::Jump).expect("a jump");
		assert_eq!(jump.pos, BlockPos::new(3, 1, 0));
		assert_eq!(jump.floor, 1.0);
		// After the block, a drop of 1 is a fall (more than the step height).
		assert!(path.nodes().iter().any(|n| n.kind == NodeKind::Fall && n.pos.x == 4));

		let mut instance = world();
		wall(&mut instance, 3, -20, 20, 2);
		let path = find_path(&instance, at(0, 0), at(6, 0), &options().with_max_distance(16.0)).unwrap();
		assert!(!path.reached_goal(), "a wall of 2 blocks with no end within the distance limit");
		assert_eq!(path.end().pos.x, 2);
	}

	/// The vanilla `MoveControl` rule: a jump only for a higher target that is near, or for feet
	/// in a block. A mob that walks into a wall does not jump.
	#[test]
	fn jumps_only_like_vanilla() {
		let mut instance = world();
		wall(&mut instance, 3, -1, 1, 1);
		let o = options();
		let feet = Vec3::new(2.6, 0.0, 0.5);
		// A target on the same level, past the wall: no jump.
		assert!(!wants_jump(&instance, feet, Vec3::new(4.5, 0.0, 0.5), &o));
		// A target one block up and near: jump.
		assert!(wants_jump(&instance, feet, Vec3::new(3.5, 1.0, 0.5), &o));
		// One block up but far: not yet.
		assert!(!wants_jump(&instance, at(0, 0), Vec3::new(3.5, 1.0, 0.5), &o));
		// A slab step is lower than the step height: no jump.
		assert!(!wants_jump(&instance, feet, Vec3::new(3.5, 0.5, 0.5), &o));
		// Feet in a block (for example after a block was put there): jump.
		assert!(wants_jump(&instance, Vec3::new(3.5, 0.2, 0.5), Vec3::new(4.5, 0.0, 0.5), &o));
	}

	#[test]
	fn walks_up_slabs_with_no_jump() {
		let mut instance = world();
		instance.set_block(BlockPos::new(2, 0, 0), OAK_SLAB);
		wall(&mut instance, 3, 0, 0, 1);
		let path = find_path(&instance, at(0, 0), at(3, 0), &options().with_diagonal(false)).unwrap();
		assert!(path.reached_goal());
		let nodes: Vec<(i32, f64, NodeKind)> = path.nodes().iter().map(|n| (n.pos.x, n.floor, n.kind)).collect();
		assert_eq!(nodes, [(0, 0.0, NodeKind::Start), (1, 0.0, NodeKind::Walk), (2, 0.5, NodeKind::Walk), (3, 1.0, NodeKind::Walk)]);
	}

	#[test]
	fn falls_only_a_safe_distance() {
		let mut instance = world();
		// A platform 3 high at x 0 to 2, and 5 high at x 10 to 12.
		for x in -5..=2 {
			for z in -30..=30 {
				for y in 0..3 {
					instance.set_block(BlockPos::new(x, y, z), STONE);
				}
			}
		}
		let path = find_path(&instance, Vec3::new(0.5, 3.0, 0.5), at(6, 0), &options()).unwrap();
		assert!(path.reached_goal());
		let fall = path.nodes().iter().find(|n| n.kind == NodeKind::Fall).unwrap();
		assert_eq!((fall.pos.x, fall.floor), (3, 0.0));

		let path = find_path(&instance, Vec3::new(0.5, 3.0, 0.5), at(6, 0), &options().with_max_fall(2.0)).unwrap();
		assert!(!path.reached_goal(), "a fall of 3 is too high");
		assert!(path.has_no_way(), "the search visited all of the platform");
	}

	#[test]
	fn fences_are_not_jumped() {
		let mut instance = world();
		for z in -40..=40 {
			instance.set_block(BlockPos::new(3, 0, z), OAK_FENCE);
		}
		let path = find_path(&instance, at(0, 0), at(6, 0), &options().with_max_distance(16.0)).unwrap();
		assert!(!path.reached_goal());
	}

	#[test]
	fn doors() {
		let mut instance = world();
		wall(&mut instance, 3, -40, 40, 3);
		instance.set_block(BlockPos::new(3, 0, 0), OAK_DOOR);
		instance.set_block(BlockPos::new(3, 1, 0), crate::instance::block::with_property(OAK_DOOR, "half", "upper").unwrap());
		instance.set_block(BlockPos::new(3, 2, 0), STONE);
		assert_eq!(property(OAK_DOOR, "open"), Some("false"));
		let closed = find_path(&instance, at(0, 0), at(6, 0), &options().with_max_distance(16.0)).unwrap();
		assert!(!closed.reached_goal(), "a closed door with open_doors false");
		let open = find_path(&instance, at(0, 0), at(6, 0), &options().with_open_doors(true)).unwrap();
		assert!(open.reached_goal());
		assert_eq!(open.nodes().iter().find(|n| n.kind == NodeKind::Door).unwrap().pos, BlockPos::new(3, 0, 0));

		instance.set_block(BlockPos::new(3, 0, 0), IRON_DOOR);
		instance.set_block(BlockPos::new(3, 1, 0), crate::instance::block::with_property(IRON_DOOR, "half", "upper").unwrap());
		let iron = find_path(&instance, at(0, 0), at(6, 0), &options().with_open_doors(true).with_max_distance(16.0)).unwrap();
		assert!(!iron.reached_goal(), "a mob cannot open an iron door");
	}

	#[test]
	fn lava_is_not_in_a_path() {
		let mut instance = world();
		for z in -40..=40 {
			for x in 3..=4 {
				instance.set_block(BlockPos::new(x, -1, z), LAVA);
			}
		}
		instance.set_block(BlockPos::new(3, -1, 10), STONE);
		instance.set_block(BlockPos::new(4, -1, 10), STONE);
		let path = find_path(&instance, at(0, 0), at(7, 0), &options()).unwrap();
		assert!(path.reached_goal());
		check(&instance, &path);
		assert!(path.nodes().iter().all(|n| !(3..=4).contains(&n.pos.x) || n.pos.z == 10), "the path uses the stone bridge");
	}

	#[test]
	fn the_node_limit_gives_the_nearest_node() {
		let mut instance = world();
		wall(&mut instance, 5, -40, 40, 3);
		let path = find_path(&instance, at(0, 0), at(10, 0), &options().with_max_nodes(50)).unwrap();
		assert!(!path.reached_goal());
		assert_eq!(path.nodes_visited(), 50);
		assert_eq!(path.end().pos, BlockPos::new(4, 0, 0), "the nearest node to the goal");
		assert!(!path.has_no_way(), "the node limit stopped the search");
	}

	#[test]
	fn no_start_node_in_the_air() {
		let instance = world();
		assert!(find_path(&instance, Vec3::new(0.5, 20.0, 0.5), at(5, 0), &options()).is_none());
		// Mid-jump is fine.
		assert!(find_path(&instance, Vec3::new(0.5, 1.2, 0.5), at(5, 0), &options()).is_some());
	}

	#[test]
	fn a_wide_entity_needs_a_wide_gap() {
		let mut instance = world();
		wall(&mut instance, 5, -40, -1, 3);
		wall(&mut instance, 5, 1, 40, 3);
		// A gap of one block at z = 0.
		let narrow = find_path(&instance, at(0, 0), at(10, 0), &options()).unwrap();
		assert!(narrow.reached_goal());
		let spider = find_path(&instance, at(0, 0), at(10, 0), &PathOptions::new(1.4, 0.9).with_max_distance(16.0)).unwrap();
		assert!(!spider.reached_goal());
	}

	#[test]
	fn a_snapshot_gives_the_same_path() {
		let mut instance = world();
		wall(&mut instance, 5, -5, 5, 3);
		let snapshot = ChunkSnapshot::new(&instance, ChunkPos::new(-2, -2), ChunkPos::new(2, 2));
		let a = find_path(&instance, at(0, 0), at(10, 0), &options()).unwrap();
		let b = find_path(&snapshot, at(0, 0), at(10, 0), &options()).unwrap();
		assert_eq!(a.nodes(), b.nodes());
	}

	#[test]
	fn a_block_change_on_the_path_is_found() {
		let mut instance = world();
		let path = find_path(&instance, at(0, 0), at(10, 0), &options()).unwrap();
		assert!(path.is_up_to_date(&instance));
		// A change away from the path does not change the path.
		instance.set_block(BlockPos::new(0, 0, 40), STONE);
		instance.take_block_changes();
		assert!(path.is_up_to_date(&instance));
		// A change in the chunk but not on the nodes: the nodes are checked again, and they are
		// fine.
		instance.set_block(BlockPos::new(5, 0, 5), STONE);
		instance.take_block_changes();
		assert!(!path.is_up_to_date(&instance));
		assert!(path.is_walkable(&instance, &options(), 0));
		instance.set_block(BlockPos::new(5, 1, 0), STONE);
		instance.take_block_changes();
		assert!(!path.is_walkable(&instance, &options(), 0));
		assert!(path.is_walkable(&instance, &options(), 6), "the nodes after the block are fine");
	}

	/// A pool of water from x 0 to 15, z -8 to 7, and y -6 to -1 (the stone ends at -1).
	pub(crate) fn pool(instance: &mut Instance) {
		for x in 0..16 {
			for z in -8..8 {
				for y in -6..0 {
					instance.set_block(BlockPos::new(x, y, z), WATER);
				}
			}
		}
	}

	#[test]
	fn a_fish_swims_only_in_water() {
		let mut instance = world();
		pool(&mut instance);
		// A stone pillar in the pool, from the bottom to the top.
		for y in -6..0 {
			instance.set_block(BlockPos::new(6, y, 0), STONE);
		}
		let fish = PathOptions::new(0.5, 0.3).with_mode(NavMode::Swim);
		let path = find_path(&instance, Vec3::new(2.5, -4.0, 0.5), Vec3::new(10.5, -2.0, 0.5), &fish).unwrap();
		assert!(path.reached_goal());
		assert!(path.nodes()[1..].iter().all(|n| n.kind == NodeKind::Swim));
		assert!(path.nodes().iter().all(|n| n.pos != BlockPos::new(6, n.pos.y, 0)), "around the pillar");
		assert!(path.nodes().iter().all(|n| n.pos.y < 0), "in the water");
		let land = find_path(&instance, Vec3::new(2.5, -4.0, 0.5), at(20, 0), &fish.clone().with_max_distance(24.0)).unwrap();
		assert!(!land.reached_goal(), "a fish does not go on land");
	}

	#[test]
	fn a_flying_mob_goes_over_a_wall() {
		let mut instance = world();
		wall(&mut instance, 5, -40, 40, 4);
		let bee = PathOptions::new(0.7, 0.6).with_mode(NavMode::Fly);
		let path = find_path(&instance, Vec3::new(0.5, 1.0, 0.5), Vec3::new(10.5, 1.0, 0.5), &bee).unwrap();
		assert!(path.reached_goal());
		assert!(path.nodes().iter().any(|n| n.pos.x == 5 && n.pos.y >= 4), "over the wall");
		assert!(path.nodes()[1..].iter().all(|n| n.kind == NodeKind::Fly));
		// Not through water.
		let mut instance = world();
		pool(&mut instance);
		for x in 0..16 {
			for z in -8..8 {
				for y in 0..20 {
					instance.set_block(
						BlockPos::new(x, y, z),
						if y < 19 {
							WATER
						} else {
							STONE
						},
					);
				}
			}
		}
		let path = find_path(&instance, Vec3::new(-2.5, 1.0, 0.5), Vec3::new(18.5, 1.0, 0.5), &bee.clone().with_max_distance(30.0)).unwrap();
		assert!(path.reached_goal());
		assert!(path.nodes().iter().all(|n| !(0..16).contains(&n.pos.x) || !(-8..8).contains(&n.pos.z)), "around the water");
	}

	#[test]
	fn a_walking_mob_that_floats_swims_across_a_river() {
		let mut instance = world();
		for x in 3..=5 {
			for z in -40..=40 {
				for y in -3..0 {
					instance.set_block(BlockPos::new(x, y, z), WATER);
				}
			}
		}
		let walker = options().with_max_distance(16.0);
		assert!(!find_path(&instance, at(0, 0), at(8, 0), &walker).unwrap().reached_goal());
		let swimmer = options().with_float(true);
		let path = find_path(&instance, at(0, 0), at(8, 0), &swimmer).unwrap();
		assert!(path.reached_goal());
		assert!(path.nodes().iter().any(|n| n.pos.x == 4 && n.pos.y == -1), "on the top of the water: {:?}", path.nodes());
		assert!(path.nodes().iter().all(|n| n.pos.y >= -1), "not under the water");
	}

	#[test]
	fn climbs_a_ladder_only_with_climb() {
		let mut instance = world();
		wall(&mut instance, 3, -40, 40, 4);
		let ladder = crate::instance::block::with_property(LADDER, "facing", "west").unwrap();
		for y in 0..4 {
			instance.set_block(BlockPos::new(2, y, 0), ladder);
		}
		let goal = Vec3::new(3.5, 4.0, 0.5);
		let walker = options().with_max_distance(16.0);
		assert!(!find_path(&instance, at(0, 0), goal, &walker).unwrap().reached_goal());
		let climber = options().with_climbing(true);
		let path = find_path(&instance, at(0, 0), goal, &climber).unwrap();
		assert!(path.reached_goal(), "{:?}", path.nodes());
		let climbs: Vec<_> = path.nodes().iter().filter(|n| n.kind == NodeKind::Climb).map(|n| (n.pos, n.floor)).collect();
		assert_eq!(climbs, [(BlockPos::new(2, 1, 0), 1.0), (BlockPos::new(2, 2, 0), 2.0), (BlockPos::new(2, 3, 0), 3.0)]);
		// And down again.
		let down = find_path(&instance, goal, at(0, 0), &climber).unwrap();
		assert!(down.reached_goal(), "{:?}", down.nodes());
		instance.set_block(BlockPos::new(2, 2, 0), AIR);
		assert!(!find_path(&instance, at(0, 0), goal, &climber.with_max_distance(16.0)).unwrap().reached_goal(), "a gap in the ladder");
	}

	#[test]
	fn a_spider_climbs_a_wall() {
		let mut instance = world();
		wall(&mut instance, 3, -40, 40, 5);
		let goal = Vec3::new(3.5, 5.0, 0.5);
		// A cave spider: a box of 1.4 (a spider) does not fit next to the wall on the block grid.
		let spider = PathOptions::new(0.7, 0.5).with_max_distance(16.0);
		assert!(!find_path(&instance, at(0, 0), goal, &spider).unwrap().reached_goal());
		let path = find_path(&instance, at(0, 0), goal, &spider.with_wall_climbing(true)).unwrap();
		assert!(path.reached_goal());
		let climb = path.nodes().iter().find(|n| n.kind == NodeKind::Climb).expect("a climb");
		assert_eq!((climb.pos.x, climb.floor), (3, 5.0));
		assert!(PathOptions::for_type(EntityType::from_name("spider").unwrap()).climb_walls);
		assert_eq!(PathOptions::for_type(EntityType::from_name("bee").unwrap()).mode, NavMode::Fly);
		assert_eq!(PathOptions::for_type(EntityType::from_name("cod").unwrap()).mode, NavMode::Swim);
	}
}
