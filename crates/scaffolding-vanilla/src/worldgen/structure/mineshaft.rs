//! The piece layout of `MineshaftPieces` (26.3): the room, the corridors, the crossings, and the
//! stairs, with the same random calls in the same order, and the blocks of each piece
//! (`postProcess`). The start of a mineshaft needs the layout, because its Y comes from the box
//! of all pieces.

use super::piece::{PieceBase, PieceOps, is_liquid, is_replaceable_by_structures, is_solid_render, st, with};
use super::{BoundingBox, Direction};
use crate::worldgen::feature::Region;
use crate::worldgen::random::RandomSource;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{block_index, block_name, is_air};
use scaffolding_core::instance::placement::{can_support_center, is_face_sturdy};

/// `MAX_DEPTH`: the deepest generation depth of a child piece.
const MAX_DEPTH: i32 = 8;

/// The kind of a mineshaft piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
	Room,
	Corridor { has_rails: bool, spider_corridor: bool },
	Crossing { two_floored: bool },
	Stairs,
}

/// One mineshaft piece: its box, its direction, and its generation depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
	pub kind: PieceKind,
	pub bounding_box: BoundingBox,
	/// The orientation of a corridor or stairs, or the direction of a crossing.
	pub direction: Option<Direction>,
	pub depth: i32,
	/// The entrance boxes of a room (`childEntranceBoxes`).
	pub entrances: Vec<BoundingBox>,
	/// A spider corridor placed its spawner.
	pub has_placed_spider: bool,
}

/// The pieces of a mineshaft, in the order that vanilla adds them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
	pub pieces: Vec<Piece>,
}

impl Layout {
	/// `StructurePiecesBuilder.findCollisionPiece`: true if a piece box intersects the box.
	fn collides(&self, b: &BoundingBox) -> bool {
		self.pieces.iter().any(|p| p.bounding_box.intersects(b))
	}

	/// `getBoundingBox`: the box of all pieces.
	pub fn bounding_box(&self) -> Option<BoundingBox> {
		let mut iter = self.pieces.iter();
		let mut out = iter.next()?.bounding_box;
		for p in iter {
			out.encapsulate(&p.bounding_box);
		}
		Some(out)
	}

	/// `offsetPiecesVertically`.
	pub fn offset_vertically(&mut self, dy: i32) {
		for p in &mut self.pieces {
			p.bounding_box = p.bounding_box.moved(0, dy, 0);
			for e in &mut p.entrances {
				*e = e.moved(0, dy, 0);
			}
		}
	}

	/// `moveBelowSeaLevel`: the Y offset that it applies.
	pub fn move_below_sea_level(&mut self, sea_level: i32, min_y: i32, random: &mut impl RandomSource, offset: i32) -> i32 {
		let Some(b) = self.bounding_box() else { return 0 };
		let max_y = sea_level - offset;
		let mut y = b.y_span() + min_y + 1;
		if y < max_y {
			y += random.next_int_bounded(max_y - y);
		}
		let dy = y - b.max_y;
		self.offset_vertically(dy);
		dy
	}
}

/// The room and all the pieces from it (`MineShaftRoom` and `addChildren`), at the block X and Z
/// of the room corner. The pieces start at Y 50 (`MAGIC_START_Y`).
pub fn generate(random: &mut impl RandomSource, west: i32, north: i32) -> Layout {
	let max_x = west + 7 + random.next_int_bounded(6);
	let max_y = 54 + random.next_int_bounded(6);
	let max_z = north + 7 + random.next_int_bounded(6);
	let room = Piece {
		kind: PieceKind::Room,
		bounding_box: BoundingBox::new(west, 50, north, max_x, max_y, max_z),
		direction: None,
		depth: 0,
		entrances: Vec::new(),
		has_placed_spider: false,
	};
	let start = room.bounding_box;
	let mut layout = Layout {
		pieces: vec![room.clone()],
	};
	let entrances = add_room_children(&mut layout, random, start, &room);
	layout.pieces[0].entrances = entrances;
	layout
}

/// `MineshaftPieces.generateAndAddPiece`: a random piece at a foot position, and its children.
/// It gives the box of the new piece.
#[allow(clippy::too_many_arguments)]
fn generate_and_add(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<BoundingBox> {
	if depth > MAX_DEPTH {
		return None;
	}
	if (x - start.min_x).abs() > 80 || (z - start.min_z).abs() > 80 {
		return None;
	}
	let piece = random_shaft_piece(layout, random, x, y, z, direction, depth + 1)?;
	layout.pieces.push(piece.clone());
	match piece.kind {
		PieceKind::Room => {
			add_room_children(layout, random, start, &piece);
		}
		PieceKind::Corridor {
			..
		} => add_corridor_children(layout, random, start, &piece),
		PieceKind::Crossing {
			..
		} => add_crossing_children(layout, random, start, &piece),
		PieceKind::Stairs => add_stairs_children(layout, random, start, &piece),
	}
	Some(piece.bounding_box)
}

/// `createRandomShaftPiece`.
fn random_shaft_piece(layout: &Layout, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	let selection = random.next_int_bounded(100);
	if selection >= 80 {
		let b = find_crossing(layout, random, x, y, z, direction)?;
		Some(Piece {
			kind: PieceKind::Crossing {
				two_floored: b.y_span() > 3,
			},
			bounding_box: b,
			direction: Some(direction),
			depth,
			entrances: Vec::new(),
			has_placed_spider: false,
		})
	} else if selection >= 70 {
		let b = find_stairs(layout, x, y, z, direction)?;
		Some(Piece {
			kind: PieceKind::Stairs,
			bounding_box: b,
			direction: Some(direction),
			depth,
			entrances: Vec::new(),
			has_placed_spider: false,
		})
	} else {
		let b = find_corridor(layout, random, x, y, z, direction)?;
		let has_rails = random.next_int_bounded(3) == 0;
		let spider_corridor = !has_rails && random.next_int_bounded(23) == 0;
		Some(Piece {
			kind: PieceKind::Corridor {
				has_rails,
				spider_corridor,
			},
			bounding_box: b,
			direction: Some(direction),
			depth,
			entrances: Vec::new(),
			has_placed_spider: false,
		})
	}
}

/// `MineShaftCorridor.findCorridorSize`.
fn find_corridor(layout: &Layout, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction) -> Option<BoundingBox> {
	let mut length = random.next_int_bounded(3) + 2;
	while length > 0 {
		let blocks = length * 5;
		let b = match direction {
			Direction::North => BoundingBox::new(0, 0, -(blocks - 1), 2, 2, 0),
			Direction::South => BoundingBox::new(0, 0, 0, 2, 2, blocks - 1),
			Direction::West => BoundingBox::new(-(blocks - 1), 0, 0, 0, 2, 2),
			Direction::East => BoundingBox::new(0, 0, 0, blocks - 1, 2, 2),
		}
		.moved(x, y, z);
		if !layout.collides(&b) {
			return Some(b);
		}
		length -= 1;
	}
	None
}

/// `MineShaftCrossing.findCrossing`.
fn find_crossing(layout: &Layout, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction) -> Option<BoundingBox> {
	let top = if random.next_int_bounded(4) == 0 {
		6
	} else {
		2
	};
	let b = match direction {
		Direction::North => BoundingBox::new(-1, 0, -4, 3, top, 0),
		Direction::South => BoundingBox::new(-1, 0, 0, 3, top, 4),
		Direction::West => BoundingBox::new(-4, 0, -1, 0, top, 3),
		Direction::East => BoundingBox::new(0, 0, -1, 4, top, 3),
	}
	.moved(x, y, z);
	(!layout.collides(&b)).then_some(b)
}

/// `MineShaftStairs.findStairs`.
fn find_stairs(layout: &Layout, x: i32, y: i32, z: i32, direction: Direction) -> Option<BoundingBox> {
	let b = match direction {
		Direction::North => BoundingBox::new(0, -5, -8, 2, 2, 0),
		Direction::South => BoundingBox::new(0, -5, 0, 2, 2, 8),
		Direction::West => BoundingBox::new(-8, -5, 0, 0, 2, 2),
		Direction::East => BoundingBox::new(0, -5, 0, 8, 2, 2),
	}
	.moved(x, y, z);
	(!layout.collides(&b)).then_some(b)
}

/// `MineShaftRoom.addChildren`: entrances on the four sides. The result is the entrance box of
/// each child.
fn add_room_children(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, room: &Piece) -> Vec<BoundingBox> {
	let mut entrances = Vec::new();
	let b = room.bounding_box;
	let depth = room.depth;
	let height_space = (b.y_span() - 3 - 1).max(1);
	let sides = [
		(Direction::North, b.x_span()),
		(Direction::South, b.x_span()),
		(Direction::West, b.z_span()),
		(Direction::East, b.z_span()),
	];
	for (direction, span) in sides {
		let mut pos = 0;
		while pos < span {
			pos += random.next_int_bounded(span);
			if pos + 3 > span {
				break;
			}
			let y = b.min_y + random.next_int_bounded(height_space) + 1;
			let (x, z) = match direction {
				Direction::North => (b.min_x + pos, b.min_z - 1),
				Direction::South => (b.min_x + pos, b.max_z + 1),
				Direction::West => (b.min_x - 1, b.min_z + pos),
				Direction::East => (b.max_x + 1, b.min_z + pos),
			};
			if let Some(c) = generate_and_add(layout, random, start, x, y, z, direction, depth) {
				entrances.push(match direction {
					Direction::North => BoundingBox::new(c.min_x, c.min_y, b.min_z, c.max_x, c.max_y, b.min_z + 1),
					Direction::South => BoundingBox::new(c.min_x, c.min_y, b.max_z - 1, c.max_x, c.max_y, b.max_z),
					Direction::West => BoundingBox::new(b.min_x, c.min_y, c.min_z, b.min_x + 1, c.max_y, c.max_z),
					Direction::East => BoundingBox::new(b.max_x - 1, c.min_y, c.min_z, b.max_x, c.max_y, c.max_z),
				});
			}
			pos += 4;
		}
	}
	entrances
}

/// `MineShaftCorridor.addChildren`.
fn add_corridor_children(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, corridor: &Piece) {
	let b = corridor.bounding_box;
	let depth = corridor.depth;
	let Some(orientation) = corridor.direction else { return };
	let end = random.next_int_bounded(4);
	let y = b.min_y - 1 + random.next_int_bounded(3);
	let (x, z, direction) = match orientation {
		Direction::North => match end {
			0 | 1 => (b.min_x, b.min_z - 1, orientation),
			2 => (b.min_x - 1, b.min_z, Direction::West),
			_ => (b.max_x + 1, b.min_z, Direction::East),
		},
		Direction::South => match end {
			0 | 1 => (b.min_x, b.max_z + 1, orientation),
			2 => (b.min_x - 1, b.max_z - 3, Direction::West),
			_ => (b.max_x + 1, b.max_z - 3, Direction::East),
		},
		Direction::West => match end {
			0 | 1 => (b.min_x - 1, b.min_z, orientation),
			2 => (b.min_x, b.min_z - 1, Direction::North),
			_ => (b.min_x, b.max_z + 1, Direction::South),
		},
		Direction::East => match end {
			0 | 1 => (b.max_x + 1, b.min_z, orientation),
			2 => (b.max_x - 3, b.min_z - 1, Direction::North),
			_ => (b.max_x - 3, b.max_z + 1, Direction::South),
		},
	};
	generate_and_add(layout, random, start, x, y, z, direction, depth);

	if depth < MAX_DEPTH {
		if orientation.is_z_axis() {
			let mut z = b.min_z + 3;
			while z + 3 <= b.max_z {
				match random.next_int_bounded(5) {
					0 => {
						generate_and_add(layout, random, start, b.min_x - 1, b.min_y, z, Direction::West, depth + 1);
					}
					1 => {
						generate_and_add(layout, random, start, b.max_x + 1, b.min_y, z, Direction::East, depth + 1);
					}
					_ => {}
				}
				z += 5;
			}
		} else {
			let mut x = b.min_x + 3;
			while x + 3 <= b.max_x {
				match random.next_int_bounded(5) {
					0 => {
						generate_and_add(layout, random, start, x, b.min_y, b.min_z - 1, Direction::North, depth + 1);
					}
					1 => {
						generate_and_add(layout, random, start, x, b.min_y, b.max_z + 1, Direction::South, depth + 1);
					}
					_ => {}
				}
				x += 5;
			}
		}
	}
}

/// `MineShaftCrossing.addChildren`.
fn add_crossing_children(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, crossing: &Piece) {
	let b = crossing.bounding_box;
	let depth = crossing.depth;
	let north = (b.min_x + 1, b.min_z - 1, Direction::North);
	let south = (b.min_x + 1, b.max_z + 1, Direction::South);
	let west = (b.min_x - 1, b.min_z + 1, Direction::West);
	let east = (b.max_x + 1, b.min_z + 1, Direction::East);
	let exits = match crossing.direction.unwrap_or(Direction::South) {
		Direction::North => [north, west, east],
		Direction::South => [south, west, east],
		Direction::West => [north, south, west],
		Direction::East => [north, south, east],
	};
	for (x, z, direction) in exits {
		generate_and_add(layout, random, start, x, b.min_y, z, direction, depth);
	}
	if matches!(
		crossing.kind,
		PieceKind::Crossing {
			two_floored: true
		}
	) {
		let upper = b.min_y + 3 + 1;
		if random.next_bool() {
			generate_and_add(layout, random, start, b.min_x + 1, upper, b.min_z - 1, Direction::North, depth);
		}
		if random.next_bool() {
			generate_and_add(layout, random, start, b.min_x - 1, upper, b.min_z + 1, Direction::West, depth);
		}
		if random.next_bool() {
			generate_and_add(layout, random, start, b.max_x + 1, upper, b.min_z + 1, Direction::East, depth);
		}
		if random.next_bool() {
			generate_and_add(layout, random, start, b.min_x + 1, upper, b.max_z + 1, Direction::South, depth);
		}
	}
}

/// `MineShaftStairs.addChildren`.
fn add_stairs_children(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, stairs: &Piece) {
	let b = stairs.bounding_box;
	let Some(orientation) = stairs.direction else { return };
	let (x, z) = match orientation {
		Direction::North => (b.min_x, b.min_z - 1),
		Direction::South => (b.min_x, b.max_z + 1),
		Direction::West => (b.min_x - 1, b.min_z),
		Direction::East => (b.max_x + 1, b.min_z),
	};
	generate_and_add(layout, random, start, x, b.min_y, z, orientation, stairs.depth);
}

/// `MineshaftStructure.Type`: the wood, the planks, and the fence of a mineshaft.
#[derive(Debug, Clone, Copy)]
struct Materials {
	wood: i32,
	planks: i32,
	fence: i32,
}

impl Materials {
	fn of(mesa: bool) -> Self {
		if mesa {
			Self {
				wood: st("minecraft:dark_oak_log"),
				planks: st("minecraft:dark_oak_planks"),
				fence: st("minecraft:dark_oak_fence"),
			}
		} else {
			Self {
				wood: st("minecraft:oak_log"),
				planks: st("minecraft:oak_planks"),
				fence: st("minecraft:oak_fence"),
			}
		}
	}
}

/// A mineshaft piece with its base and its materials, for the block helpers.
struct Placer<'a> {
	piece: &'a Piece,
	base: PieceBase,
	materials: Materials,
}

impl PieceOps for Placer<'_> {
	fn base(&self) -> &PieceBase {
		&self.base
	}

	/// `MineShaftPiece.canBeReplaced`: not the planks, the wood, the fence, or a chain.
	fn can_be_replaced(&self, region: &Region, x: i32, y: i32, z: i32, chunk_box: &BoundingBox) -> bool {
		let block = block_index(self.get_block(region, x, y, z, chunk_box));
		let m = &self.materials;
		![m.planks, m.wood, m.fence, st("minecraft:iron_chain")].iter().any(|s| block_index(*s) == block)
	}
}

const CAVE_AIR_STATE: i32 = sandstone::protocol::game::world::block_states::CAVE_AIR;

impl Piece {
	/// `postProcess` of the piece. `mesa` selects the dark oak materials.
	pub fn post_process(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, mesa: bool) {
		let orientation = match self.kind {
			PieceKind::Corridor {
				..
			}
			| PieceKind::Stairs => self.direction,
			_ => None,
		};
		let placer = Placer {
			piece: self,
			base: PieceBase::new(self.depth, self.bounding_box, orientation),
			materials: Materials::of(mesa),
		};
		if placer.is_in_invalid_location(region, chunk_box) {
			return;
		}
		match self.kind {
			PieceKind::Room => placer.room(region, chunk_box),
			PieceKind::Stairs => placer.stairs(region, chunk_box),
			PieceKind::Crossing {
				two_floored,
			} => placer.crossing(region, chunk_box, two_floored),
			PieceKind::Corridor {
				has_rails,
				spider_corridor,
			} => {
				let placed = placer.corridor(region, random, chunk_box, has_rails, spider_corridor);
				if placed {
					self.has_placed_spider = true;
				}
			}
		}
	}
}

impl Placer<'_> {
	/// `isInInvalidLocation`: a mineshaft-blocking biome at the center, or a liquid on a side of
	/// the box (one block larger, in the chunk).
	fn is_in_invalid_location(&self, region: &Region, c: &BoundingBox) -> bool {
		let b = &self.base.bounding_box;
		let x0 = (b.min_x - 1).max(c.min_x);
		let y0 = (b.min_y - 1).max(c.min_y);
		let z0 = (b.min_z - 1).max(c.min_z);
		let x1 = (b.max_x + 1).min(c.max_x);
		let y1 = (b.max_y + 1).min(c.max_y);
		let z1 = (b.max_z + 1).min(c.max_z);
		let biome = region.biome((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2);
		if biome == scaffolding_core::instance::generator::biome_id("minecraft:deep_dark") {
			return true;
		}
		let liquid = |x, y, z| is_liquid(region.block(x, y, z));
		for x in x0..=x1 {
			for z in z0..=z1 {
				if liquid(x, y0, z) || liquid(x, y1, z) {
					return true;
				}
			}
		}
		for x in x0..=x1 {
			for y in y0..=y1 {
				if liquid(x, y, z0) || liquid(x, y, z1) {
					return true;
				}
			}
		}
		for z in z0..=z1 {
			for y in y0..=y1 {
				if liquid(x0, y, z) || liquid(x1, y, z) {
					return true;
				}
			}
		}
		false
	}

	/// `setPlanksBlock`.
	fn set_planks(&self, region: &mut Region, c: &BoundingBox, x: i32, y: i32, z: i32) {
		if self.is_interior(region, x, y, z, c) {
			let (wx, wy, wz) = self.base.world_pos(x, y, z);
			if !is_face_sturdy(region.block(wx, wy, wz), BlockFace::Top) {
				region.set_block(wx, wy, wz, self.materials.planks);
			}
		}
	}

	fn room(&self, region: &mut Region, c: &BoundingBox) {
		let b = self.base.bounding_box;
		self.generate_box(
			region,
			c,
			b.min_x,
			b.min_y + 1,
			b.min_z,
			b.max_x,
			(b.min_y + 3).min(b.max_y),
			b.max_z,
			CAVE_AIR_STATE,
			CAVE_AIR_STATE,
			false,
		);
		for e in &self.piece.entrances {
			self.generate_box(region, c, e.min_x, e.max_y - 2, e.min_z, e.max_x, e.max_y, e.max_z, CAVE_AIR_STATE, CAVE_AIR_STATE, false);
		}
		self.generate_upper_half_sphere(region, c, b.min_x, b.min_y + 4, b.min_z, b.max_x, b.max_y, b.max_z, CAVE_AIR_STATE, false);
	}

	fn stairs(&self, region: &mut Region, c: &BoundingBox) {
		self.generate_box(region, c, 0, 5, 0, 2, 7, 1, CAVE_AIR_STATE, CAVE_AIR_STATE, false);
		self.generate_box(region, c, 0, 0, 7, 2, 2, 8, CAVE_AIR_STATE, CAVE_AIR_STATE, false);
		for i in 0..5 {
			let low = 5
				- i
				- if i < 4 {
					1
				} else {
					0
				};
			self.generate_box(region, c, 0, low, 2 + i, 2, 7 - i, 2 + i, CAVE_AIR_STATE, CAVE_AIR_STATE, false);
		}
	}

	fn crossing(&self, region: &mut Region, c: &BoundingBox, two_floored: bool) {
		let b = self.base.bounding_box;
		let air = CAVE_AIR_STATE;
		if two_floored {
			self.generate_box(region, c, b.min_x + 1, b.min_y, b.min_z, b.max_x - 1, b.min_y + 3 - 1, b.max_z, air, air, false);
			self.generate_box(region, c, b.min_x, b.min_y, b.min_z + 1, b.max_x, b.min_y + 3 - 1, b.max_z - 1, air, air, false);
			self.generate_box(region, c, b.min_x + 1, b.max_y - 2, b.min_z, b.max_x - 1, b.max_y, b.max_z, air, air, false);
			self.generate_box(region, c, b.min_x, b.max_y - 2, b.min_z + 1, b.max_x, b.max_y, b.max_z - 1, air, air, false);
			self.generate_box(region, c, b.min_x + 1, b.min_y + 3, b.min_z + 1, b.max_x - 1, b.min_y + 3, b.max_z - 1, air, air, false);
		} else {
			self.generate_box(region, c, b.min_x + 1, b.min_y, b.min_z, b.max_x - 1, b.max_y, b.max_z, air, air, false);
			self.generate_box(region, c, b.min_x, b.min_y, b.min_z + 1, b.max_x, b.max_y, b.max_z - 1, air, air, false);
		}
		for (x, z) in [(b.min_x + 1, b.min_z + 1), (b.min_x + 1, b.max_z - 1), (b.max_x - 1, b.min_z + 1), (b.max_x - 1, b.max_z - 1)] {
			// `placeSupportPillar`.
			if !is_air(self.get_block(region, x, b.max_y + 1, z, c)) {
				self.generate_box(region, c, x, b.min_y, z, x, b.max_y, z, self.materials.planks, air, false);
			}
		}
		let y = b.min_y - 1;
		for x in b.min_x..=b.max_x {
			for z in b.min_z..=b.max_z {
				self.set_planks(region, c, x, y, z);
			}
		}
	}

	/// The corridor. The result is true if a spider corridor placed its spawner.
	fn corridor(&self, region: &mut Region, random: &mut impl RandomSource, c: &BoundingBox, has_rails: bool, spider_corridor: bool) -> bool {
		let b = self.base.bounding_box;
		let sections = if self.piece.direction.is_some_and(Direction::is_z_axis) {
			b.z_span() / 5
		} else {
			b.x_span() / 5
		};
		let length = sections * 5 - 1;
		let air = CAVE_AIR_STATE;
		let mut placed_spider = self.piece.has_placed_spider;
		let mut new_spider = false;
		self.generate_box(region, c, 0, 0, 0, 2, 1, length, air, air, false);
		self.generate_maybe_box(region, c, random, 0.8, 0, 2, 0, 2, 2, length, air, air, false, false);
		if spider_corridor {
			self.generate_maybe_box(region, c, random, 0.6, 0, 0, 0, 2, 1, length, st("minecraft:cobweb"), air, false, true);
		}
		for section in 0..sections {
			let z = 2 + section * 5;
			self.place_support(region, c, 0, 0, z, 2, 2, random);
			for (probability, x, dz) in [(0.1, 0, -1), (0.1, 2, -1), (0.1, 0, 1), (0.1, 2, 1), (0.05, 0, -2), (0.05, 2, -2), (0.05, 0, 2), (0.05, 2, 2)] {
				self.maybe_place_cobweb(region, c, random, probability, x, 2, z + dz);
			}
			if random.next_int_bounded(100) == 0 {
				self.create_minecart_chest(region, c, random, 2, 0, z - 1);
			}
			if random.next_int_bounded(100) == 0 {
				self.create_minecart_chest(region, c, random, 0, 0, z + 1);
			}
			if spider_corridor && !placed_spider {
				let new_z = z - 1 + random.next_int_bounded(3);
				let (wx, wy, wz) = self.base.world_pos(1, 0, new_z);
				if c.is_inside(wx, wy, wz) && self.is_interior(region, 1, 0, new_z, c) {
					placed_spider = true;
					new_spider = true;
					region.set_block(wx, wy, wz, st("minecraft:spawner"));
					region.set_spawner_entity(wx, wy, wz, "minecraft:cave_spider");
				}
			}
		}
		for x in 0..=2 {
			for z in 0..=length {
				self.set_planks(region, c, x, -1, z);
			}
		}
		self.place_double_support(region, c, 0, -1, 2);
		if sections > 1 {
			self.place_double_support(region, c, 0, -1, length - 2);
		}
		if has_rails {
			let rail = st("minecraft:rail[shape=north_south]");
			for z in 0..=length {
				let floor = self.get_block(region, 1, -1, z, c);
				if !is_air(floor) && is_solid_render(floor) {
					let probability = if self.is_interior(region, 1, 0, z, c) {
						0.7
					} else {
						0.9
					};
					self.maybe_generate_block(region, c, random, probability, 1, 0, z, rail);
				}
			}
		}
		new_spider
	}

	/// `MineShaftCorridor.createChest`: a rail with a chest minecart.
	fn create_minecart_chest(&self, region: &mut Region, c: &BoundingBox, random: &mut impl RandomSource, x: i32, y: i32, z: i32) {
		let (wx, wy, wz) = self.base.world_pos(x, y, z);
		if c.is_inside(wx, wy, wz) && is_air(region.block(wx, wy, wz)) && !is_air(region.block(wx, wy - 1, wz)) {
			let shape = if random.next_bool() {
				"north_south"
			} else {
				"east_west"
			};
			self.place_block(region, with(st("minecraft:rail"), "shape", shape), x, y, z, c);
			let seed = random.next_long();
			if let Some(kind) = scaffolding_core::EntityType::from_name("minecraft:chest_minecart") {
				let position = scaffolding_core::Vec3::new(f64::from(wx) + 0.5, f64::from(wy) + 0.5, f64::from(wz) + 0.5);
				let mut minecart = scaffolding_core::instance::chunk::GeneratedEntity::new(kind, position);
				crate::worldgen::block_entity::add_loot(&mut minecart.data, "minecraft:chests/abandoned_mineshaft", seed);
				region.add_entity(minecart);
			}
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn place_support(&self, region: &mut Region, c: &BoundingBox, x0: i32, y0: i32, z: i32, y1: i32, x1: i32, random: &mut impl RandomSource) {
		// `isSupportingBox`.
		if (x0..=x1).any(|x| is_air(self.get_block(region, x, y1 + 1, z, c))) {
			return;
		}
		let m = self.materials;
		let air = CAVE_AIR_STATE;
		self.generate_box(region, c, x0, y0, z, x0, y1 - 1, z, with(m.fence, "west", "true"), air, false);
		self.generate_box(region, c, x1, y0, z, x1, y1 - 1, z, with(m.fence, "east", "true"), air, false);
		if random.next_int_bounded(4) == 0 {
			self.generate_box(region, c, x0, y1, z, x0, y1, z, m.planks, air, false);
			self.generate_box(region, c, x1, y1, z, x1, y1, z, m.planks, air, false);
		} else {
			self.generate_box(region, c, x0, y1, z, x1, y1, z, m.planks, air, false);
			self.maybe_generate_block(region, c, random, 0.05, x0 + 1, y1, z - 1, st("minecraft:wall_torch[facing=south]"));
			self.maybe_generate_block(region, c, random, 0.05, x0 + 1, y1, z + 1, st("minecraft:wall_torch[facing=north]"));
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn maybe_place_cobweb(&self, region: &mut Region, c: &BoundingBox, random: &mut impl RandomSource, probability: f32, x: i32, y: i32, z: i32) {
		if self.is_interior(region, x, y, z, c) && random.next_float() < probability && self.has_sturdy_neighbours(region, c, x, y, z, 2) {
			self.place_block(region, st("minecraft:cobweb"), x, y, z, c);
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn has_sturdy_neighbours(&self, region: &Region, c: &BoundingBox, x: i32, y: i32, z: i32, count: i32) -> bool {
		let (wx, wy, wz) = self.base.world_pos(x, y, z);
		let mut sturdy = 0;
		// `Direction.values()`, with the face of the neighbor that looks back.
		let faces = [
			((0, -1, 0), BlockFace::Top),
			((0, 1, 0), BlockFace::Bottom),
			((0, 0, -1), BlockFace::South),
			((0, 0, 1), BlockFace::North),
			((-1, 0, 0), BlockFace::East),
			((1, 0, 0), BlockFace::West),
		];
		for ((dx, dy, dz), face) in faces {
			let (nx, ny, nz) = (wx + dx, wy + dy, wz + dz);
			if c.is_inside(nx, ny, nz) && is_face_sturdy(region.block(nx, ny, nz), face) {
				sturdy += 1;
				if sturdy >= count {
					return true;
				}
			}
		}
		false
	}

	/// `placeDoubleLowerOrUpperSupport`.
	fn place_double_support(&self, region: &mut Region, c: &BoundingBox, x: i32, y: i32, z: i32) {
		let planks = block_index(self.materials.planks);
		if block_index(self.get_block(region, x, y, z, c)) == planks {
			self.fill_pillar_down_or_chain_up(region, x, y, z, c);
		}
		if block_index(self.get_block(region, x + 2, y, z, c)) == planks {
			self.fill_pillar_down_or_chain_up(region, x + 2, y, z, c);
		}
	}

	/// `fillPillarDownOrChainUp`.
	fn fill_pillar_down_or_chain_up(&self, region: &mut Region, x: i32, y: i32, z: i32, c: &BoundingBox) {
		let (wx, world_y, wz) = self.base.world_pos(x, y, z);
		if !c.is_inside(wx, world_y, wz) {
			return;
		}
		let max_y = region.min_y() + region.height() - 1;
		let mut distance = 1;
		let mut check_below = true;
		let mut check_above = true;
		while check_below || check_above {
			if check_below {
				let py = world_y - distance;
				let below = region.block(wx, py, wz);
				let empty = is_replaceable_by_structures(below) && block_name(below) != Some("minecraft:lava");
				if !empty && is_face_sturdy(below, BlockFace::Top) {
					for fy in py + 1..world_y {
						region.set_block(wx, fy, wz, self.materials.wood);
					}
					return;
				}
				check_below = distance <= 20 && empty && py > region.min_y() + 1;
			}
			if check_above {
				let py = world_y + distance;
				let above = region.block(wx, py, wz);
				let empty = is_replaceable_by_structures(above);
				if !empty && can_support_center(above, BlockFace::Bottom) && !is_falling_block(above) {
					region.set_block(wx, world_y + 1, wz, self.materials.fence);
					for fy in world_y + 2..world_y + distance {
						region.set_block(wx, fy, wz, st("minecraft:iron_chain"));
					}
					return;
				}
				check_above = distance <= 50 && empty && py < max_y;
			}
			distance += 1;
		}
	}
}

/// A `FallingBlock`: sand, gravel, concrete powder, anvils, dragon eggs, scaffolding, pointed
/// dripstone, and suspicious sand and gravel.
fn is_falling_block(state: i32) -> bool {
	matches!(block_name(state), Some(name) if name.ends_with("sand") || name.ends_with("gravel") || name.ends_with("concrete_powder") || name.ends_with("anvil") || matches!(name, "minecraft:dragon_egg" | "minecraft:scaffolding" | "minecraft:pointed_dripstone"))
}
