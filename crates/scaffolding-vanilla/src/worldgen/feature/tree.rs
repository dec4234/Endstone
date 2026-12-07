//! Tree placement, clearance checks, and leaf distance propagation.

mod decorator;
mod foliage;
mod trunk;

pub use decorator::Decorator;
pub use foliage::{Foliage, FoliageKind};
pub use trunk::Trunk;

use super::Region;
use super::placement::{IntProvider, Pos};
use super::predicate::{BlockPredicate, BlockSet, Fluid};
use super::provider::PlantStateProvider;
use super::vegetation::{HORIZONTAL, block, relative, set, water_at, with_waterlogged};
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use sandstone::protocol::packets::packet_parts::block::BlockFace::{self, Bottom, East, North, South, Top, West};
use scaffolding_core::instance::block::{ALL_FACES, block_name, is_air, property, with_property};
use scaffolding_core::instance::placement::is_face_sturdy;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::OnceLock;

macro_rules! tagged {
	($state:expr, $tag:literal) => {{
		static TAG: OnceLock<BlockSet> = OnceLock::new();
		TAG.get_or_init(|| BlockSet::tag(concat!("minecraft:", $tag))).contains($state)
	}};
}
use tagged;

fn offset((x, y, z): Pos, dx: i32, dy: i32, dz: i32) -> Pos {
	(x + dx, y + dy, z + dz)
}

fn above(pos: Pos, dy: i32) -> Pos {
	offset(pos, 0, dy, 0)
}

fn distance(a: Pos, b: Pos) -> i32 {
	(a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs()
}

fn horizontal(random: &mut WorldgenRandom) -> BlockFace {
	HORIZONTAL[random.next_int_bounded(4) as usize]
}

fn axis(face: BlockFace) -> &'static str {
	match face {
		North | South => "z",
		East | West => "x",
		_ => "y",
	}
}

fn valid_tree_pos(state: i32) -> bool {
	is_air(state) || tagged!(state, "replaceable_by_trees")
}

/// The iteration order of a Java HashSet of BlockPos with list buckets.
struct PositionSet {
	buckets: BTreeMap<usize, VecDeque<Pos>>,
	members: HashSet<Pos>,
	capacity: usize,
}

impl PositionSet {
	fn new() -> Self {
		Self {
			buckets: BTreeMap::new(),
			members: HashSet::new(),
			capacity: 16,
		}
	}

	fn from_positions(positions: &[Pos]) -> Self {
		let mut set = Self::new();
		for &pos in positions {
			set.insert(pos);
		}
		set
	}

	fn bucket((x, y, z): Pos, capacity: usize) -> usize {
		let hash = (y.wrapping_add(z.wrapping_mul(31)).wrapping_mul(31).wrapping_add(x)) as u32;
		((hash ^ (hash >> 16)) as usize) & (capacity - 1)
	}

	fn insert(&mut self, pos: Pos) {
		if !self.members.insert(pos) {
			return;
		}
		let bucket = self.buckets.entry(Self::bucket(pos, self.capacity)).or_default();
		bucket.push_back(pos);
		if self.members.len() > self.capacity * 3 / 4 || self.capacity < 64 && bucket.len() >= 9 {
			self.capacity *= 2;
			for pos in std::mem::take(&mut self.buckets).into_values().flatten() {
				self.buckets.entry(Self::bucket(pos, self.capacity)).or_default().push_back(pos);
			}
		}
	}

	fn pop(&mut self) -> Option<Pos> {
		let mut first = self.buckets.first_entry()?;
		let pos = first.get_mut().pop_front()?;
		if first.get().is_empty() {
			first.remove();
		}
		self.members.remove(&pos);
		Some(pos)
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clearance {
	pub limit: i32,
	pub lower: i32,
	pub middle: Option<(i32, i32)>,
	pub upper: i32,
	pub min_clipped: Option<i32>,
}

impl Clearance {
	fn radius(&self, height: i32, y: i32) -> i32 {
		if y < self.limit {
			return self.lower;
		}
		match self.middle {
			Some((limit, radius)) if y < height - limit => radius,
			_ => self.upper,
		}
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
	pub height: (i32, i32, i32),
	pub trunk: Trunk,
	pub log: PlantStateProvider,
	pub soil: PlantStateProvider,
	pub foliage: Foliage,
	pub leaves: PlantStateProvider,
	pub roots: Option<MangroveRoots>,
	pub clearance: Clearance,
	pub ignore_vines: bool,
	pub decorators: Vec<Decorator>,
}

#[derive(Default)]
struct Positions {
	logs: Vec<Pos>,
	leaves: Vec<Pos>,
	roots: Vec<Pos>,
	decorations: Vec<Pos>,
}

struct TreePlacement<'a, 'r> {
	tree: &'a Tree,
	region: &'a mut Region<'r>,
	random: &'a mut WorldgenRandom,
	positions: Positions,
}

#[derive(Clone, Copy)]
struct Attachment {
	pos: Pos,
	radius: i32,
	double: bool,
}

impl Attachment {
	fn at(pos: Pos) -> Self {
		Self {
			pos,
			radius: 0,
			double: false,
		}
	}
}

impl Tree {
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		let (base, rand_a, rand_b) = self.height;
		let height = base + random.next_int_bounded(rand_a + 1) + random.next_int_bounded(rand_b + 1);
		let foliage_height = self.foliage.height(random, height);
		let radius = self.foliage.radius(random, height - foliage_height);
		let trunk_origin = self.roots.as_ref().map_or(origin, |roots| above(origin, roots.trunk_offset.sample(random)));
		if origin.1.min(trunk_origin.1) <= region.min_y() || origin.1.max(trunk_origin.1) + height + 1 > region.min_y() + region.height() {
			return false;
		}
		let mut placement = TreePlacement {
			tree: self,
			region,
			random,
			positions: Positions::default(),
		};
		let free_height = placement.free_height(trunk_origin, height);
		if free_height < height && self.clearance.min_clipped.is_none_or(|min| free_height < min) {
			return false;
		}
		if let Some(roots) = &self.roots {
			if !roots.place(&mut placement, origin, trunk_origin) {
				return false;
			}
		}
		for attachment in placement.place_trunk(trunk_origin, free_height) {
			placement.place_foliage(attachment, foliage_height, radius);
		}
		if placement.positions.logs.is_empty() && placement.positions.leaves.is_empty() {
			return false;
		}
		let mut positions = placement.positions;
		decorator::decorate(region, random, &self.decorators, &mut positions);
		update_leaves(region, &positions);
		true
	}
}

impl TreePlacement<'_, '_> {
	fn free_height(&self, origin: Pos, height: i32) -> i32 {
		for y in 0..=height + 1 {
			let radius = self.tree.clearance.radius(height, y);
			for x in -radius..=radius {
				for z in -radius..=radius {
					let state = block(self.region, offset(origin, x, y, z));
					if !self.trunk_free(state) || !self.tree.ignore_vines && block_name(state) == Some("minecraft:vine") {
						return y - 2;
					}
				}
			}
		}
		height
	}

	fn trunk_valid(&self, state: i32) -> bool {
		valid_tree_pos(state) || matches!(&self.tree.trunk, Trunk::Upward { through, .. } if through.contains(state))
	}

	fn trunk_free(&self, state: i32) -> bool {
		self.trunk_valid(state) || tagged!(state, "logs")
	}

	fn soil(&mut self, pos: Pos) {
		if let Some(state) = self.tree.soil.sample(self.region, self.random, pos) {
			self.positions.logs.push(pos);
			set(self.region, pos, state);
		}
	}

	fn log(&mut self, pos: Pos, axis: &str) -> bool {
		if !self.trunk_valid(block(self.region, pos)) {
			return false;
		}
		let Some(state) = self.tree.log.sample(self.region, self.random, pos) else { return false };
		self.positions.logs.push(pos);
		set(self.region, pos, with_property(state, "axis", axis).unwrap_or(state));
		true
	}

	fn leaf(&mut self, pos: Pos) -> bool {
		let old = block(self.region, pos);
		if !valid_tree_pos(old) || property(old, "persistent") == Some("true") {
			return false;
		}
		let Some(state) = self.tree.leaves.sample(self.region, self.random, pos) else { return false };
		self.positions.leaves.push(pos);
		set(self.region, pos, with_waterlogged(state, Fluid::of(old) == Fluid::Water));
		true
	}
}

fn update_leaves(
	region: &mut Region,
	Positions {
		logs,
		leaves,
		roots,
		decorations,
	}: &Positions,
) {
	let mut points = logs.iter().chain(leaves).chain(roots).chain(decorations).copied();
	let Some(first) = points.next() else { return };
	let ((min_x, min_y, min_z), (max_x, max_y, max_z)) = points.fold((first, first), |(min, max), p| {
		((min.0.min(p.0), min.1.min(p.1), min.2.min(p.2)), (max.0.max(p.0), max.1.max(p.1), max.2.max(p.2)))
	});
	let inside = |(x, y, z)| x >= min_x && x <= max_x && y >= min_y && y <= max_y && z >= min_z && z <= max_z;
	let mut visited: HashSet<Pos> = roots.iter().chain(decorations).copied().collect();
	let mut pending: [PositionSet; 7] = std::array::from_fn(|_| PositionSet::new());
	let log_set = PositionSet::from_positions(logs);
	for pos in log_set.buckets.into_values().flatten() {
		pending[0].insert(pos);
	}
	let mut depth = 0;
	while depth < pending.len() {
		let Some(pos) = pending[depth].pop() else {
			depth += 1;
			continue;
		};
		// A leaf can already have been queued at a larger distance before a closer
		// neighbor reaches it. Vanilla processes both entries; later ticks settle it.
		visited.insert(pos);
		if depth != 0 {
			let state = block(region, pos);
			if let Some(state) = with_property(state, "distance", &depth.to_string()) {
				set(region, pos, state);
			}
		}
		for face in ALL_FACES {
			let next = relative(pos, face);
			if visited.contains(&next) || !inside(next) {
				continue;
			}
			let state = block(region, next);
			let old = if tagged!(state, "prevents_nearby_leaf_decay") {
				Some(0)
			} else {
				property(state, "distance").and_then(|value| value.parse::<usize>().ok())
			};
			if let Some(old) = old {
				let next_depth = old.min(depth + 1);
				if next_depth < pending.len() {
					pending[next_depth].insert(next);
					depth = depth.min(next_depth);
				}
			}
		}
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct MangroveRoots {
	pub trunk_offset: IntProvider,
	pub state: PlantStateProvider,
	pub above: Option<(f32, PlantStateProvider)>,
	pub through: BlockSet,
	pub muddy: BlockSet,
	pub muddy_state: PlantStateProvider,
	pub width: i32,
	pub length: usize,
	pub skew: f32,
}

impl MangroveRoots {
	fn can_place(&self, region: &Region, pos: Pos) -> bool {
		let state = block(region, pos);
		valid_tree_pos(state) || self.through.contains(state)
	}

	fn simulate(&self, ctx: &mut TreePlacement, pos: Pos, direction: BlockFace, origin: Pos, out: &mut Vec<Pos>, layer: usize) -> bool {
		if layer >= self.length || out.len() > self.length {
			return false;
		}
		let below = above(pos, -1);
		let next = relative(pos, direction);
		let width = distance(pos, origin);
		let (first, second) = if width > self.width - 3 && width <= self.width {
			(below, (ctx.random.next_float() < self.skew).then(|| above(next, -1)))
		} else if width > self.width || ctx.random.next_float() < self.skew || !ctx.random.next_bool() {
			(below, None)
		} else {
			(next, None)
		};
		for root in std::iter::once(first).chain(second) {
			if self.can_place(ctx.region, root) {
				out.push(root);
				if !self.simulate(ctx, root, direction, origin, out, layer + 1) {
					return false;
				}
			}
		}
		true
	}

	fn place(&self, ctx: &mut TreePlacement, origin: Pos, trunk: Pos) -> bool {
		if (origin.1..trunk.1).any(|y| !self.can_place(ctx.region, (origin.0, y, origin.2))) {
			return false;
		}
		let mut roots = vec![above(trunk, -1)];
		for direction in HORIZONTAL {
			let pos = relative(trunk, direction);
			let mut branch = Vec::new();
			if !self.simulate(ctx, pos, direction, trunk, &mut branch, 0) {
				return false;
			}
			roots.extend(branch);
			roots.push(pos);
		}
		for pos in roots {
			let old = block(ctx.region, pos);
			let muddy = self.muddy.contains(old);
			if !muddy && !self.can_place(ctx.region, pos) {
				continue;
			}
			let provider = if muddy {
				&self.muddy_state
			} else {
				&self.state
			};
			if let Some(state) = provider.sample(ctx.region, ctx.random, pos) {
				ctx.positions.roots.push(pos);
				set(ctx.region, pos, with_waterlogged(state, water_at(old)));
			}
			if !muddy {
				if let Some((chance, provider)) = &self.above {
					let top = above(pos, 1);
					if ctx.random.next_float() < *chance && is_air(block(ctx.region, top)) {
						if let Some(state) = provider.sample(ctx.region, ctx.random, top) {
							ctx.positions.roots.push(top);
							set(ctx.region, top, state);
						}
					}
				}
			}
		}
		true
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct FallenTree {
	pub log: PlantStateProvider,
	pub length: IntProvider,
	pub stump_decorators: Vec<Decorator>,
	pub log_decorators: Vec<Decorator>,
}

impl FallenTree {
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		self.place_log(region, random, origin, "y");
		let mut stump = Positions {
			logs: vec![origin],
			..Positions::default()
		};
		decorator::decorate(region, random, &self.stump_decorators, &mut stump);
		let direction = horizontal(random);
		let length = self.length.sample(random) - 2;
		let (dx, _, dz) = scaffolding_core::instance::block::face_offset(direction);
		let gap = 2 + random.next_int_bounded(2);
		let mut start = offset(origin, dx * gap, 1, dz * gap);
		for _ in 0..6 {
			if valid_tree_pos(block(region, start)) && is_face_sturdy(block(region, above(start, -1)), Top) {
				break;
			}
			start.1 -= 1;
		}
		let logs = (0..length).map(|i| offset(start, dx * i, 0, dz * i));
		let mut unsupported = 0;
		for pos in logs.clone() {
			if !valid_tree_pos(block(region, pos)) {
				return true;
			}
			unsupported = if is_face_sturdy(block(region, above(pos, -1)), Top) {
				0
			} else {
				unsupported + 1
			};
			if unsupported > 2 {
				return true;
			}
		}
		let logs: Vec<_> = logs.collect();
		for &pos in &logs {
			self.place_log(region, random, pos, axis(direction));
		}
		let mut fallen_log = Positions {
			logs,
			..Positions::default()
		};
		decorator::decorate(region, random, &self.log_decorators, &mut fallen_log);
		true
	}

	fn place_log(&self, region: &mut Region, random: &mut WorldgenRandom, pos: Pos, axis: &str) {
		if let Some(state) = self.log.sample(region, random, pos) {
			set(region, pos, with_property(state, "axis", axis).unwrap_or(state));
		}
		region.mark_above_for_post_processing(pos.0, pos.1, pos.2);
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct HugeMushroom {
	pub red: bool,
	pub cap: PlantStateProvider,
	pub stem: PlantStateProvider,
	pub radius: i32,
	pub ground: BlockPredicate,
}

impl HugeMushroom {
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		let mut height = 4 + random.next_int_bounded(3);
		if random.next_int_bounded(12) == 0 {
			height *= 2;
		}
		if origin.1 <= region.min_y() || origin.1 + height + 1 >= region.min_y() + region.height() || !self.ground.test(region, above(origin, -1)) {
			return false;
		}
		for y in 0..=height {
			let radius = if self.red || y <= 3 {
				0
			} else {
				self.radius
			};
			for x in -radius..=radius {
				for z in -radius..=radius {
					let state = block(region, offset(origin, x, y, z));
					if !is_air(state) && !tagged!(state, "leaves") {
						return false;
					}
				}
			}
		}
		let first_cap = if self.red {
			height - 3
		} else {
			height
		};
		for y in first_cap..=height {
			let radius = self.radius - i32::from(self.red && y == height);
			for x in -radius..=radius {
				for z in -radius..=radius {
					let x_edge = x.abs() == radius;
					let z_edge = z.abs() == radius;
					if (self.red && y < height && x_edge == z_edge) || (!self.red && x_edge && z_edge) {
						continue;
					}
					if let Some(mut state) = self.cap.sample(region, random, origin) {
						let reaches_side = |coord: i32, other_edge| {
							if self.red {
								coord > self.radius - 2
							} else {
								coord == radius || other_edge && coord == radius - 1
							}
						};
						for (face, value) in [
							("west", reaches_side(-x, z_edge)),
							("east", reaches_side(x, z_edge)),
							("north", reaches_side(-z, x_edge)),
							("south", reaches_side(z, x_edge)),
						] {
							state = boolean_property(state, face, value);
						}
						if self.red {
							state = boolean_property(state, "up", y >= height - 1);
						}
						mushroom_block(region, offset(origin, x, y, z), state);
					}
				}
			}
		}
		for y in 0..height {
			if let Some(state) = self.stem.sample(region, random, origin) {
				mushroom_block(region, above(origin, y), state);
			}
		}
		true
	}
}

fn boolean_property(state: i32, name: &str, value: bool) -> i32 {
	with_property(
		state,
		name,
		if value {
			"true"
		} else {
			"false"
		},
	)
	.unwrap_or(state)
}

fn mushroom_block(region: &mut Region, pos: Pos, state: i32) {
	let old = block(region, pos);
	if is_air(old) || tagged!(old, "replaceable_by_mushrooms") {
		set(region, pos, state);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::carver::GenerationContext;
	use crate::worldgen::feature::ProtoChunk;
	use crate::worldgen::random::{Random, XoroshiroRandom};
	use scaffolding_core::ChunkPos;
	use scaffolding_core::instance::{block::default_state, chunk::Chunk, dimension::DimensionType};

	#[test]
	fn oak_leaf_distances_match_vanilla_during_decoration() {
		let dirt = default_state("minecraft:dirt").unwrap();
		let oak = Tree {
			height: (4, 2, 0),
			trunk: Trunk::Straight,
			log: PlantStateProvider::Constant(default_state("minecraft:oak_log").unwrap()),
			soil: PlantStateProvider::RuleBased {
				fallback: None,
				rules: vec![],
			},
			foliage: Foliage {
				kind: FoliageKind::Blob(3),
				radius: IntProvider::Constant(2),
				offset: IntProvider::Constant(0),
			},
			leaves: PlantStateProvider::Constant(default_state("minecraft:oak_leaves").unwrap()),
			roots: None,
			clearance: Clearance {
				limit: 1,
				lower: 0,
				middle: None,
				upper: 1,
				min_clipped: None,
			},
			ignore_vines: true,
			decorators: vec![],
		};
		let dimension = DimensionType::OVERWORLD;
		let chunks = (-1..=1)
			.flat_map(|z| {
				(-1..=1).map(move |x| {
					ProtoChunk::new(Chunk::new(
						ChunkPos {
							x,
							z,
						},
						&dimension,
					))
				})
			})
			.collect();
		let mut region = Region {
			center: ChunkPos {
				x: 0,
				z: 0,
			},
			chunks,
			seed: 0,
			zoom_seed: 0,
			min_y: dimension.min_y,
			height: dimension.height,
			context: GenerationContext {
				min_y: dimension.min_y,
				height: dimension.height,
			},
			sea_level: dimension.sea_level,
			has_skylight: dimension.has_skylight,
			uncached_biome: &|_, _, _| 0,
			random: None,
			templates: None,
		};
		region.set_block(8, 63, 8, dirt);
		let mut random = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(12345)));
		assert!(oak.place(&mut region, &mut random, (8, 64, 8)));
		// Vanilla 26.3 processes both queued distances for this leaf before block ticks.
		assert_eq!(property(region.block(8, 67, 7), "distance"), Some("2"));
		assert_eq!(property(region.block(8, 69, 7), "distance"), Some("1"));
		assert_eq!(random.next_int(), 1837159828);
	}
}
