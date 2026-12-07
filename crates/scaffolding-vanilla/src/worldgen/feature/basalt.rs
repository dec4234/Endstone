//! The features of the basalt deltas and the soul sand valley of vanilla 26.3: `delta_feature`,
//! `netherrack_replace_blobs`, `stepped_column_cluster`, `single_block_pillar`, and
//! `projected_random_patchy_square`.
//!
//! `manhattan_ordered` is `BlockPos.manhattanOrdered`, the order of the blocks of the deltas and
//! the blobs.

use super::Region;
use super::placement::{IntProvider, PlacedFeature, Pos, place_nested};
use super::predicate::{BlockPredicate, BlockSet};
use super::provider::PlantStateProvider;
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{block_index, block_name, is_air};

/// The Manhattan distance of two positions (`Vec3i.distManhattan`).
pub(super) fn manhattan(a: Pos, b: Pos) -> i32 {
	(a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs()
}

/// `BlockPos.manhattanOrdered`: the positions in a box of reach `reach` around `origin`, by their
/// Manhattan distance up to `max_depth`. In each distance, X changes slowest, then Y, and each
/// position with a Z offset comes before its mirror.
pub(super) fn manhattan_ordered(origin: Pos, reach: Pos, max_depth: i32) -> ManhattanOrdered {
	ManhattanOrdered {
		origin,
		reach,
		max_depth,
		depth: 0,
		max_x: 0,
		max_y: 0,
		x: 0,
		y: 0,
		mirror: None,
	}
}

/// The iterator of `manhattan_ordered`.
pub(super) struct ManhattanOrdered {
	origin: Pos,
	reach: Pos,
	max_depth: i32,
	depth: i32,
	max_x: i32,
	max_y: i32,
	x: i32,
	y: i32,
	/// The mirror of the last position, which comes next.
	mirror: Option<Pos>,
}

impl Iterator for ManhattanOrdered {
	type Item = Pos;

	fn next(&mut self) -> Option<Pos> {
		if let Some(mirror) = self.mirror.take() {
			return Some(mirror);
		}
		let (ox, oy, oz) = self.origin;
		let (reach_x, reach_y, reach_z) = self.reach;
		loop {
			if self.y > self.max_y {
				self.x += 1;
				if self.x > self.max_x {
					self.depth += 1;
					if self.depth > self.max_depth {
						return None;
					}
					self.max_x = reach_x.min(self.depth);
					self.x = -self.max_x;
				}
				self.max_y = reach_y.min(self.depth - self.x.abs());
				self.y = -self.max_y;
			}
			let (x, y) = (self.x, self.y);
			self.y += 1;
			let z = self.depth - x.abs() - y.abs();
			if z <= reach_z {
				if z != 0 {
					self.mirror = Some((ox + x, oy + y, oz - z));
				}
				return Some((ox + x, oy + y, oz + z));
			}
		}
	}
}

/// The block of a state, to compare blocks with `BlockState.is(Block)`.
fn same_block(a: i32, b: i32) -> bool {
	block_index(a).is_some_and(|i| block_index(b) == Some(i))
}

/// `delta_feature`: a pool of `contents` with a rim, on a floor with air above it.
#[derive(Debug, Clone, PartialEq)]
pub struct Delta {
	pub contents: i32,
	pub rim: i32,
	pub size: IntProvider,
	pub rim_size: IntProvider,
}

/// The blocks that a delta does not replace (`DeltaFeature.CANNOT_REPLACE`).
const DELTA_CANNOT_REPLACE: [&str; 7] = [
	"minecraft:bedrock",
	"minecraft:nether_bricks",
	"minecraft:nether_brick_fence",
	"minecraft:nether_brick_stairs",
	"minecraft:nether_wart",
	"minecraft:chest",
	"minecraft:spawner",
];

/// The six directions in the order of `Direction.values()`: down, up, north, south, west, and
/// east.
const DIRECTIONS: [Pos; 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];

impl Delta {
	/// `DeltaFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		let spawn_rim = random.next_double() < 0.9;
		let rim_x = if spawn_rim {
			self.rim_size.sample(random)
		} else {
			0
		};
		let rim_z = if spawn_rim {
			self.rim_size.sample(random)
		} else {
			0
		};
		let has_rim = spawn_rim && rim_x != 0 && rim_z != 0;
		let radius_x = self.size.sample(random);
		let radius_z = self.size.sample(random);
		let limit = radius_x.max(radius_z);
		let mut placed = false;
		for pos in manhattan_ordered(origin, (radius_x, 0, radius_z), radius_x + radius_z) {
			if manhattan(pos, origin) > limit {
				break;
			}
			if self.is_clear(region, pos) {
				if has_rim {
					placed = true;
					region.set_block(pos.0, pos.1, pos.2, self.rim);
				}
				let offset = (pos.0 + rim_x, pos.1, pos.2 + rim_z);
				if self.is_clear(region, offset) {
					placed = true;
					region.set_block(offset.0, offset.1, offset.2, self.contents);
				}
			}
		}
		placed
	}

	/// `DeltaFeature.isClear`: not the contents or a protected block, with air above and no air at
	/// the other five sides.
	fn is_clear(&self, region: &Region, (x, y, z): Pos) -> bool {
		let state = region.block(x, y, z);
		if same_block(state, self.contents) || block_name(state).is_some_and(|name| DELTA_CANNOT_REPLACE.contains(&name)) {
			return false;
		}
		DIRECTIONS.iter().all(|&(dx, dy, dz)| {
			let air = region.is_empty(x + dx, y + dy, z + dz);
			if dy == 1 {
				air
			} else {
				!air
			}
		})
	}
}

/// `netherrack_replace_blobs`: replace the `target` blocks in a blob around the first target
/// block below the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplaceBlobs {
	pub target: i32,
	pub state: i32,
	pub radius: IntProvider,
}

impl ReplaceBlobs {
	/// `ReplaceBlobsFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos) -> bool {
		let bottom = region.min_y() + 1;
		let top = region.min_y() + region.height() - 1;
		let mut y = y.clamp(bottom, top);
		let center = loop {
			if y <= bottom {
				return false;
			}
			if same_block(region.block(x, y, z), self.target) {
				break (x, y, z);
			}
			y -= 1;
		};
		let radius_x = self.radius.sample(random);
		let radius_y = self.radius.sample(random);
		let radius_z = self.radius.sample(random);
		let limit = radius_x.max(radius_y).max(radius_z);
		let mut replaced = false;
		for pos in manhattan_ordered(center, (radius_x, radius_y, radius_z), radius_x + radius_y + radius_z) {
			if manhattan(pos, center) > limit {
				break;
			}
			if same_block(region.block(pos.0, pos.1, pos.2), self.target) {
				region.set_block(pos.0, pos.1, pos.2, self.state);
				replaced = true;
			}
		}
		replaced
	}
}

/// `stepped_column_cluster`: a cluster of columns that are lower away from the origin, as the
/// basalt columns of the basalt deltas.
#[derive(Debug, Clone, PartialEq)]
pub struct SteppedColumnCluster {
	pub block: PlantStateProvider,
	pub continue_through: BlockPredicate,
	pub can_replace: BlockPredicate,
	pub cannot_place_on: BlockSet,
	pub cluster_reach: IntProvider,
	pub column_count: IntProvider,
	pub column_reach: IntProvider,
	pub height: IntProvider,
}

impl SteppedColumnCluster {
	/// `SteppedColumnClusterFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		if !self.can_place_at(region, origin) {
			return false;
		}
		let height = self.height.sample(random);
		let reach = height.min(self.cluster_reach.sample(random));
		let count = self.column_count.sample(random);
		let mut placed = false;
		// `BlockPos.randomBetweenClosed`: each position draws X, Y, and Z when the loop asks for
		// it, after the column of the last position.
		let width = 2 * reach + 1;
		for _ in 0..count.max(0) {
			let x = origin.0 - reach + random.next_int_bounded(width);
			let y = origin.1 + random.next_int_bounded(1);
			let z = origin.2 - reach + random.next_int_bounded(width);
			let pos = (x, y, z);
			let blocks = height - manhattan(pos, origin);
			if blocks >= 0 {
				let column_reach = self.column_reach.sample(random);
				placed |= self.place_column(region, random, pos, blocks, column_reach);
			}
		}
		placed
	}

	/// `placeColumn`: the columns in a square of `reach` around `origin`, from the surface below
	/// or the air above each block.
	fn place_column(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos, height: i32, reach: i32) -> bool {
		let mut placed = false;
		// `BlockPos.betweenClosed`: X changes fastest, then Z (one layer of Y).
		for z in origin.2 - reach..=origin.2 + reach {
			for x in origin.0 - reach..=origin.0 + reach {
				let pos = (x, origin.1, z);
				let steps = manhattan(pos, origin);
				let start = if self.can_replace.test(region, pos) {
					self.find_surface(region, pos, steps)
				} else {
					self.find_air(region, pos, steps)
				};
				let Some(mut cursor) = start else { continue };
				let mut blocks = height - steps / 2;
				while blocks >= 0 {
					if self.can_replace.test(region, cursor) {
						if let Some(state) = self.block.sample(region, random, cursor) {
							region.set_block(cursor.0, cursor.1, cursor.2, state);
						}
						cursor.1 += 1;
						placed = true;
					} else if self.continue_through.test(region, cursor) {
						cursor.1 += 1;
					} else {
						break;
					}
					blocks -= 1;
				}
			}
		}
		placed
	}

	/// `findSurface`: the first block at most `limit` blocks down where a column can stand.
	fn find_surface(&self, region: &Region, (x, mut y, z): Pos, mut limit: i32) -> Option<Pos> {
		while y > region.min_y() + 1 && limit > 0 {
			limit -= 1;
			if self.can_place_at(region, (x, y, z)) {
				return Some((x, y, z));
			}
			y -= 1;
		}
		None
	}

	/// `canPlaceAt`: the block can be replaced, and the block below is not air or a block of
	/// `cannot_place_on`.
	fn can_place_at(&self, region: &Region, (x, y, z): Pos) -> bool {
		if !self.can_replace.test(region, (x, y, z)) {
			return false;
		}
		let below = region.block(x, y - 1, z);
		!is_air(below) && !self.cannot_place_on.contains(below)
	}

	/// `findAir`: the first air block at most `limit` blocks up, if no block of `cannot_place_on`
	/// is in the way.
	fn find_air(&self, region: &Region, (x, mut y, z): Pos, mut limit: i32) -> Option<Pos> {
		let max_y = region.min_y() + region.height() - 1;
		while y <= max_y && limit > 0 {
			limit -= 1;
			let state = region.block(x, y, z);
			if self.cannot_place_on.contains(state) {
				return None;
			}
			if is_air(state) {
				return Some((x, y, z));
			}
			y += 1;
		}
		None
	}
}

/// `single_block_pillar`: a column of one block up or down, and a cap feature at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleBlockPillar {
	pub block: PlantStateProvider,
	pub can_replace: BlockPredicate,
	/// `BlockFace::Top` or `BlockFace::Bottom`.
	pub direction: BlockFace,
	pub chance_to_continue: f32,
	pub cap: Option<Box<PlacedFeature>>,
}

impl SingleBlockPillar {
	/// `SingleBlockPillarFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, (x, mut y, z): Pos) -> bool {
		let step = if self.direction == BlockFace::Top {
			1
		} else {
			-1
		};
		let (bottom, top) = (region.min_y(), region.min_y() + region.height());
		while self.can_replace.test(region, (x, y, z)) && random.next_float() < self.chance_to_continue && (bottom..top).contains(&y) {
			if let Some(state) = self.block.sample(region, random, (x, y, z)) {
				region.set_block(x, y, z, state);
			}
			y += step;
		}
		y -= step;
		if let Some(cap) = &self.cap {
			place_nested(cap, region, random, (x, y, z));
		}
		true
	}
}

/// `projected_random_patchy_square`: a square of random blocks, each moved down through the
/// blocks of `project_through`.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchySquare {
	pub block: PlantStateProvider,
	pub project_through: BlockPredicate,
	pub size: IntProvider,
	pub max_projection_height: i32,
}

impl PatchySquare {
	/// `ProjectedRandomPatchySquare.place`: a block is less likely far from both axes.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos) -> bool {
		let size = self.size.sample(random);
		let bound = size * size + 1;
		for dx in -size..=size {
			for dz in -size..=size {
				let probability = dx.abs() * dz.abs();
				if random.next_int_bounded(bound) >= bound - probability {
					continue;
				}
				let mut base = (x + dx, y, z + dz);
				let mut drop = self.max_projection_height;
				while self.project_through.test(region, (base.0, base.1 - 1, base.2)) {
					base.1 -= 1;
					drop -= 1;
					if drop <= 0 {
						break;
					}
				}
				if let Some(state) = self.block.sample(region, random, base) {
					region.set_block(base.0, base.1, base.2, state);
				}
			}
		}
		true
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The order of `BlockPos.withinBoxByManhattanDistance` for a reach of 1 on X and Z.
	#[test]
	fn manhattan_order_matches_vanilla() {
		let order: Vec<Pos> = manhattan_ordered((0, 0, 0), (1, 0, 1), 2).collect();
		assert_eq!(order, vec![(0, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (1, 0, 0), (-1, 0, 1), (-1, 0, -1), (1, 0, 1), (1, 0, -1)]);
		let all: Vec<Pos> = manhattan_ordered((5, 5, 5), (2, 1, 3), 6).collect();
		assert_eq!(all.len(), 5 * 3 * 7);
	}
}
