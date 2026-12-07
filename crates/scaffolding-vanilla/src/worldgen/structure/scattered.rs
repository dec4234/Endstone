//! The single pieces built in code (26.3): `BuriedTreasurePiece`, `SwampHutPiece`,
//! `DesertPyramidPiece` (with `DesertPyramidStructure.afterPlace`), and `JungleTemplePiece`.

use super::piece::{PieceBase, PieceOps, create_chest_at, is_water_or_lava, st, with};
use super::{BoundingBox, Direction, Rotation};
use crate::worldgen::feature::{HeightmapType, Region};
use crate::worldgen::random::{LegacyRandom, RandomSource};
use sandstone::protocol::game::world::block_states::AIR;
use scaffolding_core::instance::block::{block_name, is_air};

/// `ScatteredFeaturePiece`: a piece with a size and a height position that it takes from the
/// ground of the first chunk that places it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scattered {
	pub base: PieceBase,
	pub width: i32,
	pub height: i32,
	pub depth: i32,
	pub height_position: i32,
}

impl Scattered {
	/// A piece at `west`, `floor`, `north` with a direction.
	pub fn new(west: i32, floor: i32, north: i32, width: i32, height: i32, depth: i32, direction: Direction) -> Self {
		Self {
			base: PieceBase::new(0, BoundingBox::oriented(west, floor, north, direction, width, height, depth), Some(direction)),
			width,
			height,
			depth,
			height_position: -1,
		}
	}

	/// `updateAverageGroundHeight`: the average `MOTION_BLOCKING_NO_LEAVES` height of the columns
	/// of the box in the chunk.
	fn update_average_ground_height(&mut self, region: &mut Region, chunk_box: &BoundingBox, offset: i32) -> bool {
		if self.height_position >= 0 {
			return true;
		}
		let b = self.base.bounding_box;
		let (mut total, mut count) = (0, 0);
		for z in b.min_z..=b.max_z {
			for x in b.min_x..=b.max_x {
				if chunk_box.is_inside(x, 64, z) {
					total += region.height_at(HeightmapType::MotionBlockingNoLeaves, x, z);
					count += 1;
				}
			}
		}
		if count == 0 {
			return false;
		}
		self.height_position = total / count;
		self.base.bounding_box = b.moved(0, self.height_position - b.min_y + offset, 0);
		true
	}

	/// `updateHeightPositionToLowestGroundHeight`: the lowest `MOTION_BLOCKING_NO_LEAVES` height of
	/// the columns of the box.
	fn update_to_lowest_ground_height(&mut self, region: &mut Region, offset: i32) -> bool {
		if self.height_position >= 0 {
			return true;
		}
		let b = self.base.bounding_box;
		let mut lowest = region.min_y() + region.height();
		for z in b.min_z..=b.max_z {
			for x in b.min_x..=b.max_x {
				lowest = lowest.min(region.height_at(HeightmapType::MotionBlockingNoLeaves, x, z));
			}
		}
		self.height_position = lowest;
		self.base.bounding_box = b.moved(0, self.height_position - b.min_y + offset, 0);
		true
	}
}

impl PieceOps for Scattered {
	fn base(&self) -> &PieceBase {
		&self.base
	}
}

/// `BuriedTreasurePiece`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuriedTreasure {
	pub base: PieceBase,
}

impl BuriedTreasure {
	pub fn new(x: i32, y: i32, z: i32) -> Self {
		Self {
			base: PieceBase::new(0, BoundingBox::of_block(x, y, z), None),
		}
	}

	pub fn post_process(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox) {
		let (x, z) = (self.base.bounding_box.min_x, self.base.bounding_box.min_z);
		let mut y = region.height_at(HeightmapType::OceanFloorWg, x, z);
		while y > region.min_y() {
			let current = region.block(x, y, z);
			let below = region.block(x, y - 1, z);
			if matches!(
				block_name(below),
				Some("minecraft:sandstone" | "minecraft:stone" | "minecraft:andesite" | "minecraft:granite" | "minecraft:diorite")
			) {
				let soft = if !is_air(current) && !is_water_or_lava(current) {
					current
				} else {
					st("minecraft:sand")
				};
				// `Direction.values()`: down, up, north, south, west, east.
				for (index, (dx, dy, dz)) in [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)].into_iter().enumerate() {
					let (rx, ry, rz) = (x + dx, y + dy, z + dz);
					let relative = region.block(rx, ry, rz);
					if is_air(relative) || is_water_or_lava(relative) {
						let below_relative = region.block(rx, ry - 1, rz);
						if (is_air(below_relative) || is_water_or_lava(below_relative)) && index != 1 {
							region.set_block(rx, ry, rz, below);
						} else {
							region.set_block(rx, ry, rz, soft);
						}
					}
				}
				self.base.bounding_box = BoundingBox::of_block(x, y, z);
				create_chest_at(region, chunk_box, random, (x, y, z), None, "minecraft:chests/buried_treasure");
				return;
			}
			y -= 1;
		}
	}
}

/// `SwampHutPiece`, with its witch and its black cat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwampHut {
	pub piece: Scattered,
}

impl SwampHut {
	pub fn new(random: &mut impl RandomSource, west: i32, north: i32) -> Self {
		Self {
			piece: Scattered::new(west, 64, north, 7, 7, 9, Direction::random_horizontal(random)),
		}
	}

	pub fn post_process(&mut self, region: &mut Region, chunk_box: &BoundingBox) {
		if !self.piece.update_average_ground_height(region, chunk_box, 0) {
			return;
		}
		let p = &self.piece;
		let c = chunk_box;
		let planks = st("minecraft:spruce_planks");
		let log = st("minecraft:oak_log");
		let fence = st("minecraft:oak_fence");
		p.generate_box(region, c, 1, 1, 1, 5, 1, 7, planks, planks, false);
		p.generate_box(region, c, 1, 4, 2, 5, 4, 7, planks, planks, false);
		p.generate_box(region, c, 2, 1, 0, 4, 1, 0, planks, planks, false);
		p.generate_box(region, c, 2, 2, 2, 3, 3, 2, planks, planks, false);
		p.generate_box(region, c, 1, 2, 3, 1, 3, 6, planks, planks, false);
		p.generate_box(region, c, 5, 2, 3, 5, 3, 6, planks, planks, false);
		p.generate_box(region, c, 2, 2, 7, 4, 3, 7, planks, planks, false);
		p.generate_box(region, c, 1, 0, 2, 1, 3, 2, log, log, false);
		p.generate_box(region, c, 5, 0, 2, 5, 3, 2, log, log, false);
		p.generate_box(region, c, 1, 0, 7, 1, 3, 7, log, log, false);
		p.generate_box(region, c, 5, 0, 7, 5, 3, 7, log, log, false);
		p.place_block(region, fence, 2, 3, 2, c);
		p.place_block(region, fence, 3, 3, 7, c);
		p.place_block(region, AIR, 1, 3, 4, c);
		p.place_block(region, AIR, 5, 3, 4, c);
		p.place_block(region, AIR, 5, 3, 5, c);
		p.place_block(region, st("minecraft:potted_red_mushroom"), 1, 3, 5, c);
		p.place_block(region, st("minecraft:crafting_table"), 3, 2, 6, c);
		p.place_block(region, st("minecraft:cauldron"), 4, 2, 6, c);
		p.place_block(region, fence, 1, 2, 1, c);
		p.place_block(region, fence, 5, 2, 1, c);
		let north = st("minecraft:spruce_stairs[facing=north]");
		let east = st("minecraft:spruce_stairs[facing=east]");
		let west = st("minecraft:spruce_stairs[facing=west]");
		let south = st("minecraft:spruce_stairs[facing=south]");
		p.generate_box(region, c, 0, 4, 1, 6, 4, 1, north, north, false);
		p.generate_box(region, c, 0, 4, 2, 0, 4, 7, east, east, false);
		p.generate_box(region, c, 6, 4, 2, 6, 4, 7, west, west, false);
		p.generate_box(region, c, 0, 4, 8, 6, 4, 8, south, south, false);
		p.place_block(region, with(north, "shape", "outer_right"), 0, 4, 1, c);
		p.place_block(region, with(north, "shape", "outer_left"), 6, 4, 1, c);
		p.place_block(region, with(south, "shape", "outer_left"), 0, 4, 8, c);
		p.place_block(region, with(south, "shape", "outer_right"), 6, 4, 8, c);
		for z in [2, 7] {
			for x in [1, 5] {
				p.fill_column_down(region, log, x, -1, z, c);
			}
		}
		// The witch and the cat. Only one chunk box has their position, so the `spawnedWitch`
		// and `spawnedCat` flags change nothing.
		let (x, y, z) = p.base.world_pos(2, 2, 5);
		if c.is_inside(x, y, z) {
			let (fx, fy, fz) = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
			region.add_entity_of("minecraft:witch", fx, fy, fz, true);
			if let Some(kind) = scaffolding_core::EntityType::from_name("minecraft:cat") {
				let mut cat = scaffolding_core::instance::chunk::GeneratedEntity::new(kind, scaffolding_core::Vec3::new(fx, fy, fz));
				// `Cat.finalizeSpawn` in a swamp hut.
				cat.data.add("PersistenceRequired", sandstone::protocol_types::datatypes::nbt::NbtTag::Byte(1));
				cat.data.add("variant", "minecraft:all_black");
				region.add_entity(cat);
			}
		}
	}
}

/// `DesertPyramidPiece`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesertPyramid {
	pub piece: Scattered,
	has_placed_chest: [bool; 4],
	/// The world positions where the sand of the cellar can become suspicious sand.
	pub suspicious_sand: Vec<(i32, i32, i32)>,
	pub collapsed_roof: (i32, i32, i32),
}

impl DesertPyramid {
	pub fn new(random: &mut impl RandomSource, west: i32, north: i32) -> Self {
		Self {
			piece: Scattered::new(west, 64, north, 21, 15, 21, Direction::random_horizontal(random)),
			has_placed_chest: [false; 4],
			suspicious_sand: Vec::new(),
			collapsed_roof: (0, 0, 0),
		}
	}

	pub fn post_process(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox) {
		let offset = -random.next_int_bounded(3);
		if !self.piece.update_to_lowest_ground_height(region, offset) {
			return;
		}
		let c = chunk_box;
		let (w, d) = (self.piece.width, self.piece.depth);
		let sandstone = st("minecraft:sandstone");
		let cut = st("minecraft:cut_sandstone");
		let chiseled = st("minecraft:chiseled_sandstone");
		let orange = st("minecraft:orange_terracotta");
		let blue = st("minecraft:blue_terracotta");
		let p = &self.piece;
		p.generate_box(region, c, 0, -4, 0, w - 1, 0, d - 1, sandstone, sandstone, false);
		for pos in 1..=9 {
			p.generate_box(region, c, pos, pos, pos, w - 1 - pos, pos, d - 1 - pos, sandstone, sandstone, false);
			p.generate_box(region, c, pos + 1, pos, pos + 1, w - 2 - pos, pos, d - 2 - pos, AIR, AIR, false);
		}
		for x in 0..w {
			for z in 0..d {
				p.fill_column_down(region, sandstone, x, -5, z, c);
			}
		}
		let north = st("minecraft:sandstone_stairs[facing=north]");
		let south = st("minecraft:sandstone_stairs[facing=south]");
		let east = st("minecraft:sandstone_stairs[facing=east]");
		let west = st("minecraft:sandstone_stairs[facing=west]");
		p.generate_box(region, c, 0, 0, 0, 4, 9, 4, sandstone, AIR, false);
		p.generate_box(region, c, 1, 10, 1, 3, 10, 3, sandstone, sandstone, false);
		p.place_block(region, north, 2, 10, 0, c);
		p.place_block(region, south, 2, 10, 4, c);
		p.place_block(region, east, 0, 10, 2, c);
		p.place_block(region, west, 4, 10, 2, c);
		p.generate_box(region, c, w - 5, 0, 0, w - 1, 9, 4, sandstone, AIR, false);
		p.generate_box(region, c, w - 4, 10, 1, w - 2, 10, 3, sandstone, sandstone, false);
		p.place_block(region, north, w - 3, 10, 0, c);
		p.place_block(region, south, w - 3, 10, 4, c);
		p.place_block(region, east, w - 5, 10, 2, c);
		p.place_block(region, west, w - 1, 10, 2, c);
		p.generate_box(region, c, 8, 0, 0, 12, 4, 4, sandstone, AIR, false);
		p.generate_box(region, c, 9, 1, 0, 11, 3, 4, AIR, AIR, false);
		for (x, y) in [(9, 1), (9, 2), (9, 3), (10, 3), (11, 3), (11, 2), (11, 1)] {
			p.place_block(region, cut, x, y, 1, c);
		}
		p.generate_box(region, c, 4, 1, 1, 8, 3, 3, sandstone, AIR, false);
		p.generate_box(region, c, 4, 1, 2, 8, 2, 2, AIR, AIR, false);
		p.generate_box(region, c, 12, 1, 1, 16, 3, 3, sandstone, AIR, false);
		p.generate_box(region, c, 12, 1, 2, 16, 2, 2, AIR, AIR, false);
		p.generate_box(region, c, 5, 4, 5, w - 6, 4, d - 6, sandstone, sandstone, false);
		p.generate_box(region, c, 9, 4, 9, 11, 4, 11, AIR, AIR, false);
		p.generate_box(region, c, 8, 1, 8, 8, 3, 8, cut, cut, false);
		p.generate_box(region, c, 12, 1, 8, 12, 3, 8, cut, cut, false);
		p.generate_box(region, c, 8, 1, 12, 8, 3, 12, cut, cut, false);
		p.generate_box(region, c, 12, 1, 12, 12, 3, 12, cut, cut, false);
		p.generate_box(region, c, 1, 1, 5, 4, 4, 11, sandstone, sandstone, false);
		p.generate_box(region, c, w - 5, 1, 5, w - 2, 4, 11, sandstone, sandstone, false);
		p.generate_box(region, c, 6, 7, 9, 6, 7, 11, sandstone, sandstone, false);
		p.generate_box(region, c, w - 7, 7, 9, w - 7, 7, 11, sandstone, sandstone, false);
		p.generate_box(region, c, 5, 5, 9, 5, 7, 11, cut, cut, false);
		p.generate_box(region, c, w - 6, 5, 9, w - 6, 7, 11, cut, cut, false);
		p.place_block(region, AIR, 5, 5, 10, c);
		p.place_block(region, AIR, 5, 6, 10, c);
		p.place_block(region, AIR, 6, 6, 10, c);
		p.place_block(region, AIR, w - 6, 5, 10, c);
		p.place_block(region, AIR, w - 6, 6, 10, c);
		p.place_block(region, AIR, w - 7, 6, 10, c);
		p.generate_box(region, c, 2, 4, 4, 2, 6, 4, AIR, AIR, false);
		p.generate_box(region, c, w - 3, 4, 4, w - 3, 6, 4, AIR, AIR, false);
		p.place_block(region, north, 2, 4, 5, c);
		p.place_block(region, north, 2, 3, 4, c);
		p.place_block(region, north, w - 3, 4, 5, c);
		p.place_block(region, north, w - 3, 3, 4, c);
		p.generate_box(region, c, 1, 1, 3, 2, 2, 3, sandstone, sandstone, false);
		p.generate_box(region, c, w - 3, 1, 3, w - 2, 2, 3, sandstone, sandstone, false);
		p.place_block(region, sandstone, 1, 1, 2, c);
		p.place_block(region, sandstone, w - 2, 1, 2, c);
		p.place_block(region, st("minecraft:sandstone_slab"), 1, 2, 2, c);
		p.place_block(region, st("minecraft:sandstone_slab"), w - 2, 2, 2, c);
		p.place_block(region, west, 2, 1, 2, c);
		p.place_block(region, east, w - 3, 1, 2, c);
		p.generate_box(region, c, 4, 3, 5, 4, 3, 17, sandstone, sandstone, false);
		p.generate_box(region, c, w - 5, 3, 5, w - 5, 3, 17, sandstone, sandstone, false);
		p.generate_box(region, c, 3, 1, 5, 4, 2, 16, AIR, AIR, false);
		p.generate_box(region, c, w - 6, 1, 5, w - 5, 2, 16, AIR, AIR, false);
		let mut z = 5;
		while z <= 17 {
			p.place_block(region, cut, 4, 1, z, c);
			p.place_block(region, chiseled, 4, 2, z, c);
			p.place_block(region, cut, w - 5, 1, z, c);
			p.place_block(region, chiseled, w - 5, 2, z, c);
			z += 2;
		}
		for (x, z) in [(10, 7), (10, 8), (9, 9), (11, 9), (8, 10), (12, 10), (7, 10), (13, 10), (9, 11), (11, 11), (10, 12), (10, 13)] {
			p.place_block(region, orange, x, 0, z, c);
		}
		p.place_block(region, blue, 10, 0, 10, c);
		let mut x = 0;
		while x < w {
			let column = [
				(2, 1, cut),
				(2, 2, orange),
				(2, 3, cut),
				(3, 1, cut),
				(3, 2, orange),
				(3, 3, cut),
				(4, 1, orange),
				(4, 2, chiseled),
				(4, 3, orange),
				(5, 1, cut),
				(5, 2, orange),
				(5, 3, cut),
				(6, 1, orange),
				(6, 2, chiseled),
				(6, 3, orange),
				(7, 1, orange),
				(7, 2, orange),
				(7, 3, orange),
				(8, 1, cut),
				(8, 2, cut),
				(8, 3, cut),
			];
			for (y, z, state) in column {
				p.place_block(region, state, x, y, z, c);
			}
			x += w - 1;
		}
		let mut x = 2;
		while x <= w - 3 {
			let front = [
				(-1, 2, cut),
				(0, 2, orange),
				(1, 2, cut),
				(-1, 3, cut),
				(0, 3, orange),
				(1, 3, cut),
				(-1, 4, orange),
				(0, 4, chiseled),
				(1, 4, orange),
				(-1, 5, cut),
				(0, 5, orange),
				(1, 5, cut),
				(-1, 6, orange),
				(0, 6, chiseled),
				(1, 6, orange),
				(-1, 7, orange),
				(0, 7, orange),
				(1, 7, orange),
				(-1, 8, cut),
				(0, 8, cut),
				(1, 8, cut),
			];
			for (dx, y, state) in front {
				p.place_block(region, state, x + dx, y, 0, c);
			}
			x += w - 3 - 2;
		}
		p.generate_box(region, c, 8, 4, 0, 12, 6, 0, cut, cut, false);
		p.place_block(region, AIR, 8, 6, 0, c);
		p.place_block(region, AIR, 12, 6, 0, c);
		p.place_block(region, orange, 9, 5, 0, c);
		p.place_block(region, chiseled, 10, 5, 0, c);
		p.place_block(region, orange, 11, 5, 0, c);
		p.generate_box(region, c, 8, -14, 8, 12, -11, 12, cut, cut, false);
		p.generate_box(region, c, 8, -10, 8, 12, -10, 12, chiseled, chiseled, false);
		p.generate_box(region, c, 8, -9, 8, 12, -9, 12, cut, cut, false);
		p.generate_box(region, c, 8, -8, 8, 12, -1, 12, sandstone, sandstone, false);
		p.generate_box(region, c, 9, -11, 9, 11, -1, 11, AIR, AIR, false);
		p.place_block(region, st("minecraft:stone_pressure_plate"), 10, -11, 10, c);
		p.generate_box(region, c, 9, -13, 9, 11, -13, 11, st("minecraft:tnt"), AIR, false);
		p.place_block(region, AIR, 8, -11, 10, c);
		p.place_block(region, AIR, 8, -10, 10, c);
		p.place_block(region, chiseled, 7, -10, 10, c);
		p.place_block(region, cut, 7, -11, 10, c);
		p.place_block(region, AIR, 12, -11, 10, c);
		p.place_block(region, AIR, 12, -10, 10, c);
		p.place_block(region, chiseled, 13, -10, 10, c);
		p.place_block(region, cut, 13, -11, 10, c);
		p.place_block(region, AIR, 10, -11, 8, c);
		p.place_block(region, AIR, 10, -10, 8, c);
		p.place_block(region, chiseled, 10, -10, 7, c);
		p.place_block(region, cut, 10, -11, 7, c);
		p.place_block(region, AIR, 10, -11, 12, c);
		p.place_block(region, AIR, 10, -10, 12, c);
		p.place_block(region, chiseled, 10, -10, 13, c);
		p.place_block(region, cut, 10, -11, 13, c);
		for direction in [Direction::North, Direction::East, Direction::South, Direction::West] {
			let index = direction.data_2d();
			if !self.has_placed_chest[index] {
				let (sx, sz) = direction.step();
				self.has_placed_chest[index] = self.piece.create_chest(region, c, random, 10 + sx * 2, -11, 10 + sz * 2, "minecraft:chests/desert_pyramid");
			}
		}
		self.add_cellar(region, c);
	}

	fn add_cellar(&mut self, region: &mut Region, c: &BoundingBox) {
		let (x, y, z) = (16, -4, 13);
		// `addCellarStairs`.
		let stairs = super::blockstate::rotate_state(st("minecraft:sandstone_stairs"), Rotation::Counterclockwise90);
		let p = &self.piece;
		p.place_block(region, stairs, 13, -1, 17, c);
		p.place_block(region, stairs, 14, -2, 17, c);
		p.place_block(region, stairs, 15, -3, 17, c);
		let sand = st("minecraft:sand");
		let sandstone = st("minecraft:sandstone");
		let variant = region.random().next_bool();
		for dx in -4..=0 {
			p.place_block(region, sand, x + dx, y + 4, z + 4, c);
		}
		p.place_block(region, sand, x - 2, y + 3, z + 4, c);
		p.place_block(
			region,
			if variant {
				sand
			} else {
				sandstone
			},
			x - 1,
			y + 3,
			z + 4,
			c,
		);
		p.place_block(
			region,
			if !variant {
				sand
			} else {
				sandstone
			},
			x,
			y + 3,
			z + 4,
			c,
		);
		p.place_block(region, sand, x - 1, y + 2, z + 4, c);
		p.place_block(region, sandstone, x, y + 2, z + 4, c);
		p.place_block(region, sand, x, y + 1, z + 4, c);

		// `addCellarRoom`.
		let cut = st("minecraft:cut_sandstone");
		let chiseled = st("minecraft:chiseled_sandstone");
		for (y0, state) in [(y + 1, cut), (y + 2, chiseled), (-1, cut)] {
			p.generate_box(region, c, x - 3, y0, z - 3, x - 3, y0, z + 2, state, state, true);
			p.generate_box(region, c, x + 3, y0, z - 3, x + 3, y0, z + 2, state, state, true);
			p.generate_box(region, c, x - 3, y0, z - 3, x + 3, y0, z - 2, state, state, true);
			p.generate_box(region, c, x - 3, y0, z + 3, x + 3, y0, z + 3, state, state, true);
		}
		// The boxes of `addCellarRoom` come in the order of y + 1, y + 2, then -1 for each side,
		// as above.
		for sy in y + 1..=y + 3 {
			for sx in x - 2..=x + 2 {
				for sz in z - 2..=z + 2 {
					self.place_sand(sx, sy, sz);
				}
			}
		}
		self.place_collapsed_roof(region, c, x - 2, y + 4, z - 2, x + 2, z + 2);
		let orange = st("minecraft:orange_terracotta");
		let blue = st("minecraft:blue_terracotta");
		let p = &self.piece;
		p.place_block(region, blue, x, y, z, c);
		for (dx, dz) in [(1, -1), (1, 1), (-1, -1), (-1, 1), (2, 0), (-2, 0), (0, 2), (0, -2), (3, 0)] {
			p.place_block(region, orange, x + dx, y, z + dz, c);
		}
		self.place_sand(x + 3, y + 1, z);
		self.place_sand(x + 3, y + 2, z);
		let p = &self.piece;
		p.place_block(region, cut, x + 4, y + 1, z, c);
		p.place_block(region, chiseled, x + 4, y + 2, z, c);
		p.place_block(region, orange, x - 3, y, z, c);
		self.place_sand(x - 3, y + 1, z);
		self.place_sand(x - 3, y + 2, z);
		let p = &self.piece;
		p.place_block(region, cut, x - 4, y + 1, z, c);
		p.place_block(region, chiseled, x - 4, y + 2, z, c);
		p.place_block(region, orange, x, y, z + 3, c);
		self.place_sand(x, y + 1, z + 3);
		self.place_sand(x, y + 2, z + 3);
		self.piece.place_block(region, orange, x, y, z - 3, c);
		self.place_sand(x, y + 1, z - 3);
		self.place_sand(x, y + 2, z - 3);
		self.piece.place_block(region, cut, x, y + 1, z - 4, c);
		self.piece.place_block(region, chiseled, x, -2, z - 4, c);
	}

	fn place_sand(&mut self, x: i32, y: i32, z: i32) {
		let pos = self.piece.base.world_pos(x, y, z);
		self.suspicious_sand.push(pos);
	}

	#[allow(clippy::too_many_arguments)]
	fn place_collapsed_roof(&mut self, region: &mut Region, c: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, z1: i32) {
		for x in x0..=x1 {
			for z in z0..=z1 {
				let state = if region.random().next_float() < 0.33 {
					st("minecraft:sandstone")
				} else {
					st("minecraft:sand")
				};
				self.piece.place_block(region, state, x, y0, z, c);
			}
		}
		let (wx, wy, wz) = self.piece.base.world_pos(x0, y0, z0);
		let mut random = LegacyRandom::new(region.seed()).fork_positional().at(wx, wy, wz);
		let roof_x = random.next_int_between_inclusive(x0, x1);
		let roof_z = random.next_int_between_inclusive(z0, z1);
		self.collapsed_roof = self.piece.base.world_pos(roof_x, y0, roof_z);
	}
}

/// `placeSuspiciousSand`: the loot seed is the packed position.
fn place_suspicious_sand(region: &mut Region, (x, y, z): (i32, i32, i32)) {
	region.set_block(x, y, z, st("minecraft:suspicious_sand"));
	if let Some(entity) = region.block_entity_mut(x, y, z) {
		let seed = crate::worldgen::block_entity::block_pos_as_long(x, y, z);
		crate::worldgen::block_entity::add_loot(&mut entity.data, "minecraft:archaeology/desert_pyramid", seed);
	}
}

/// `DesertPyramidStructure.afterPlace`: suspicious sand at the collapsed roof and at 5 to 7 of
/// the sand positions of the cellar.
pub fn desert_pyramid_after_place(region: &mut Region, chunk_box: &BoundingBox, pyramids: &[&DesertPyramid], pieces_box: BoundingBox) {
	let mut unique: Vec<(i32, i32, i32)> = Vec::new();
	for pyramid in pyramids {
		unique.extend(pyramid.suspicious_sand.iter().copied());
		let (x, y, z) = pyramid.collapsed_roof;
		if chunk_box.is_inside(x, y, z) {
			place_suspicious_sand(region, (x, y, z));
		}
	}
	// `SortedArraySet` with `Vec3i.compareTo`: Y, then Z, then X.
	unique.sort_by_key(|&(x, y, z)| (y, z, x));
	unique.dedup();
	let (cx, cy, cz) = pieces_box.center();
	let mut random = LegacyRandom::new(region.seed()).fork_positional().at(cx, cy, cz);
	let mut shuffled = unique.clone();
	for i in (2..=shuffled.len()).rev() {
		let swap = random.next_int_bounded(i as i32) as usize;
		shuffled.swap(i - 1, swap);
	}
	let mut to_place = (unique.len() as i32).min(5 + random.next_int_bounded(3));
	for (x, y, z) in shuffled {
		if to_place > 0 {
			to_place -= 1;
			if chunk_box.is_inside(x, y, z) {
				place_suspicious_sand(region, (x, y, z));
			}
		} else if chunk_box.is_inside(x, y, z) {
			region.set_block(x, y, z, st("minecraft:sand"));
		}
	}
}

/// `JungleTemplePiece`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JungleTemple {
	pub piece: Scattered,
	placed_main_chest: bool,
	placed_hidden_chest: bool,
	placed_trap_1: bool,
	placed_trap_2: bool,
}

/// `MossStoneSelector`.
fn moss_stone<R: RandomSource>(random: &mut R, _edge: bool) -> i32 {
	if random.next_float() < 0.4 {
		st("minecraft:cobblestone")
	} else {
		st("minecraft:mossy_cobblestone")
	}
}

impl JungleTemple {
	pub fn new(random: &mut impl RandomSource, west: i32, north: i32) -> Self {
		Self {
			piece: Scattered::new(west, 64, north, 12, 10, 15, Direction::random_horizontal(random)),
			placed_main_chest: false,
			placed_hidden_chest: false,
			placed_trap_1: false,
			placed_trap_2: false,
		}
	}

	pub fn post_process<R: RandomSource>(&mut self, region: &mut Region, random: &mut R, chunk_box: &BoundingBox) {
		if !self.piece.update_average_ground_height(region, chunk_box, 0) {
			return;
		}
		let c = chunk_box;
		let (w, d) = (self.piece.width, self.piece.depth);
		let p = &self.piece;
		let sel: &dyn Fn(&mut R, bool) -> i32 = &moss_stone::<R>;
		let stone = |region: &mut Region, random: &mut R, x0, y0, z0, x1, y1, z1| p.generate_box_with(region, c, x0, y0, z0, x1, y1, z1, false, random, sel);
		stone(region, random, 0, -4, 0, w - 1, 0, d - 1);
		stone(region, random, 2, 1, 2, 9, 2, 2);
		stone(region, random, 2, 1, 12, 9, 2, 12);
		stone(region, random, 2, 1, 3, 2, 2, 11);
		stone(region, random, 9, 1, 3, 9, 2, 11);
		stone(region, random, 1, 3, 1, 10, 6, 1);
		stone(region, random, 1, 3, 13, 10, 6, 13);
		stone(region, random, 1, 3, 2, 1, 6, 12);
		stone(region, random, 10, 3, 2, 10, 6, 12);
		stone(region, random, 2, 3, 2, 9, 3, 12);
		stone(region, random, 2, 6, 2, 9, 6, 12);
		stone(region, random, 3, 7, 3, 8, 7, 11);
		stone(region, random, 4, 8, 4, 7, 8, 10);
		p.generate_air_box(region, c, 3, 1, 3, 8, 2, 11);
		p.generate_air_box(region, c, 4, 3, 6, 7, 3, 9);
		p.generate_air_box(region, c, 2, 4, 2, 9, 5, 12);
		p.generate_air_box(region, c, 4, 6, 5, 7, 6, 9);
		p.generate_air_box(region, c, 5, 7, 6, 6, 7, 8);
		p.generate_air_box(region, c, 5, 1, 2, 6, 2, 2);
		p.generate_air_box(region, c, 5, 2, 12, 6, 2, 12);
		p.generate_air_box(region, c, 5, 5, 1, 6, 5, 1);
		p.generate_air_box(region, c, 5, 5, 13, 6, 5, 13);
		p.place_block(region, AIR, 1, 5, 5, c);
		p.place_block(region, AIR, 10, 5, 5, c);
		p.place_block(region, AIR, 1, 5, 9, c);
		p.place_block(region, AIR, 10, 5, 9, c);
		for z in [0, 14] {
			stone(region, random, 2, 4, z, 2, 5, z);
			stone(region, random, 4, 4, z, 4, 5, z);
			stone(region, random, 7, 4, z, 7, 5, z);
			stone(region, random, 9, 4, z, 9, 5, z);
		}
		stone(region, random, 5, 6, 0, 6, 6, 0);
		for x in [0, 11] {
			let mut z = 2;
			while z <= 12 {
				stone(region, random, x, 4, z, x, 5, z);
				z += 2;
			}
			stone(region, random, x, 6, 5, x, 6, 5);
			stone(region, random, x, 6, 9, x, 6, 9);
		}
		stone(region, random, 2, 7, 2, 2, 9, 2);
		stone(region, random, 9, 7, 2, 9, 9, 2);
		stone(region, random, 2, 7, 12, 2, 9, 12);
		stone(region, random, 9, 7, 12, 9, 9, 12);
		stone(region, random, 4, 9, 4, 4, 9, 4);
		stone(region, random, 7, 9, 4, 7, 9, 4);
		stone(region, random, 4, 9, 10, 4, 9, 10);
		stone(region, random, 7, 9, 10, 7, 9, 10);
		stone(region, random, 5, 9, 7, 6, 9, 7);
		let east = st("minecraft:cobblestone_stairs[facing=east]");
		let west = st("minecraft:cobblestone_stairs[facing=west]");
		let south = st("minecraft:cobblestone_stairs[facing=south]");
		let north = st("minecraft:cobblestone_stairs[facing=north]");
		for (x, y, z) in [(5, 9, 6), (6, 9, 6)] {
			p.place_block(region, north, x, y, z, c);
		}
		p.place_block(region, south, 5, 9, 8, c);
		p.place_block(region, south, 6, 9, 8, c);
		for (x, y, z) in [(4, 0, 0), (5, 0, 0), (6, 0, 0), (7, 0, 0), (4, 1, 8), (4, 2, 9), (4, 3, 10), (7, 1, 8), (7, 2, 9), (7, 3, 10)] {
			p.place_block(region, north, x, y, z, c);
		}
		stone(region, random, 4, 1, 9, 4, 1, 9);
		stone(region, random, 7, 1, 9, 7, 1, 9);
		stone(region, random, 4, 1, 10, 7, 2, 10);
		stone(region, random, 5, 4, 5, 6, 4, 5);
		p.place_block(region, east, 4, 4, 5, c);
		p.place_block(region, west, 7, 4, 5, c);
		for i in 0..4 {
			p.place_block(region, south, 5, -i, 6 + i, c);
			p.place_block(region, south, 6, -i, 6 + i, c);
			p.generate_air_box(region, c, 5, -i, 7 + i, 6, -i, 9 + i);
		}
		p.generate_air_box(region, c, 1, -3, 12, 10, -1, 13);
		p.generate_air_box(region, c, 1, -3, 1, 3, -1, 13);
		p.generate_air_box(region, c, 1, -3, 1, 9, -1, 5);
		let mut z = 1;
		while z <= 13 {
			stone(region, random, 1, -3, z, 1, -2, z);
			z += 2;
		}
		let mut z = 2;
		while z <= 12 {
			stone(region, random, 1, -1, z, 3, -1, z);
			z += 2;
		}
		stone(region, random, 2, -2, 1, 5, -2, 1);
		stone(region, random, 7, -2, 1, 9, -2, 1);
		stone(region, random, 6, -3, 1, 6, -3, 1);
		stone(region, random, 6, -1, 1, 6, -1, 1);
		let hook = |facing: &str| with(with(st("minecraft:tripwire_hook"), "facing", facing), "attached", "true");
		let wire = |a: &str, b: &str| with(with(with(st("minecraft:tripwire"), a, "true"), b, "true"), "attached", "true");
		let redstone = |sides: &[(&str, &str)]| sides.iter().fold(st("minecraft:redstone_wire"), |s, (side, value)| with(s, side, value));
		p.place_block(region, hook("east"), 1, -3, 8, c);
		p.place_block(region, hook("west"), 4, -3, 8, c);
		p.place_block(region, wire("east", "west"), 2, -3, 8, c);
		p.place_block(region, wire("east", "west"), 3, -3, 8, c);
		let ns = redstone(&[("north", "side"), ("south", "side")]);
		for z in (2..=7).rev() {
			p.place_block(region, ns, 5, -3, z, c);
		}
		p.place_block(region, redstone(&[("north", "side"), ("west", "side")]), 5, -3, 1, c);
		p.place_block(region, redstone(&[("east", "side"), ("west", "side")]), 4, -3, 1, c);
		let mossy = st("minecraft:mossy_cobblestone");
		p.place_block(region, mossy, 3, -3, 1, c);
		let _ = p;
		if !self.placed_trap_1 {
			self.placed_trap_1 = self.piece.create_dispenser(region, c, random, 3, -2, 1, Direction::North, "minecraft:chests/jungle_temple_dispenser");
		}
		let p = &self.piece;
		p.place_block(region, with(st("minecraft:vine"), "south", "true"), 3, -2, 2, c);
		p.place_block(region, hook("north"), 7, -3, 1, c);
		p.place_block(region, hook("south"), 7, -3, 5, c);
		for z in 2..=4 {
			p.place_block(region, wire("north", "south"), 7, -3, z, c);
		}
		p.place_block(region, redstone(&[("east", "side"), ("west", "side")]), 8, -3, 6, c);
		p.place_block(region, redstone(&[("west", "side"), ("south", "side")]), 9, -3, 6, c);
		p.place_block(region, redstone(&[("north", "side"), ("south", "up")]), 9, -3, 5, c);
		p.place_block(region, mossy, 9, -3, 4, c);
		p.place_block(region, ns, 9, -2, 4, c);
		if !self.placed_trap_2 {
			self.placed_trap_2 = self.piece.create_dispenser(region, c, random, 9, -2, 3, Direction::West, "minecraft:chests/jungle_temple_dispenser");
		}
		let p = &self.piece;
		p.place_block(region, with(st("minecraft:vine"), "east", "true"), 8, -1, 3, c);
		p.place_block(region, with(st("minecraft:vine"), "east", "true"), 8, -2, 3, c);
		if !self.placed_main_chest {
			self.placed_main_chest = self.piece.create_chest(region, c, random, 8, -3, 3, "minecraft:chests/jungle_temple");
		}
		let p = &self.piece;
		for (x, y, z) in [(9, -3, 2), (8, -3, 1), (4, -3, 5), (5, -2, 5), (5, -1, 5), (6, -3, 5), (7, -2, 5), (7, -1, 5), (8, -3, 5)] {
			p.place_block(region, mossy, x, y, z, c);
		}
		p.generate_box_with(region, c, 9, -1, 1, 9, -1, 5, false, random, sel);
		p.generate_air_box(region, c, 8, -3, 8, 10, -1, 10);
		let chiseled = st("minecraft:chiseled_stone_bricks");
		for x in 8..=10 {
			p.place_block(region, chiseled, x, -2, 11, c);
		}
		let lever = st("minecraft:lever[facing=north,face=wall]");
		for x in 8..=10 {
			p.place_block(region, lever, x, -2, 12, c);
		}
		p.generate_box_with(region, c, 8, -3, 8, 8, -3, 10, false, random, sel);
		p.generate_box_with(region, c, 10, -3, 8, 10, -3, 10, false, random, sel);
		p.place_block(region, mossy, 10, -2, 9, c);
		p.place_block(region, ns, 8, -2, 9, c);
		p.place_block(region, ns, 8, -2, 10, c);
		p.place_block(region, redstone(&[("north", "side"), ("south", "side"), ("east", "side"), ("west", "side")]), 10, -1, 9, c);
		p.place_block(region, st("minecraft:sticky_piston[facing=up]"), 9, -2, 8, c);
		p.place_block(region, st("minecraft:sticky_piston[facing=west]"), 10, -2, 8, c);
		p.place_block(region, st("minecraft:sticky_piston[facing=west]"), 10, -1, 8, c);
		p.place_block(region, st("minecraft:repeater[facing=north]"), 10, -2, 10, c);
		if !self.placed_hidden_chest {
			self.placed_hidden_chest = self.piece.create_chest(region, c, random, 9, -3, 10, "minecraft:chests/jungle_temple");
		}
	}
}
