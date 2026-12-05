//! The piece layout of `MineshaftPieces` (26.3): the room, the corridors, the crossings, and the
//! stairs, with the same random calls in the same order. The blocks of the pieces are milestone
//! F7. The start of a mineshaft needs the layout, because its Y comes from the box of all pieces.

use super::{BoundingBox, Direction};
use crate::worldgen::random::RandomSource;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
	pub kind: PieceKind,
	pub bounding_box: BoundingBox,
	/// The orientation of a corridor or stairs, or the direction of a crossing.
	pub direction: Option<Direction>,
	pub depth: i32,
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
	};
	let mut layout = Layout {
		pieces: vec![room],
	};
	add_room_children(&mut layout, random, room.bounding_box, &room);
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
	layout.pieces.push(piece);
	match piece.kind {
		PieceKind::Room => add_room_children(layout, random, start, &piece),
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
		})
	} else if selection >= 70 {
		let b = find_stairs(layout, x, y, z, direction)?;
		Some(Piece {
			kind: PieceKind::Stairs,
			bounding_box: b,
			direction: Some(direction),
			depth,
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

/// `MineShaftRoom.addChildren`: entrances on the four sides.
fn add_room_children(layout: &mut Layout, random: &mut impl RandomSource, start: BoundingBox, room: &Piece) {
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
			generate_and_add(layout, random, start, x, y, z, direction, depth);
			pos += 4;
		}
	}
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
