//! `NetherFortressPieces` and `NetherFortressStructure.generatePieces` of vanilla 26.3: the piece
//! layout (the bridge and castle weights, the pending children in random order, and the move
//! inside Y 48 to 70) and the blocks of each piece.

use super::piece::{PieceBase, PieceOps, st, with};
use super::{BoundingBox, Direction};
use crate::worldgen::feature::Region;
use crate::worldgen::random::{LegacyRandom, RandomSource};
use sandstone::protocol::game::world::block_states::AIR;

/// `BuiltInLootTables.NETHER_BRIDGE`.
const NETHER_BRIDGE: &str = "minecraft:chests/nether_bridge";

/// The deepest piece (`MAX_DEPTH`).
const MAX_DEPTH: i32 = 30;

/// The class of a fortress piece, for the weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
	BridgeStraight,
	BridgeCrossing,
	RoomCrossing,
	StairsRoom,
	MonsterThrone,
	CastleEntrance,
	CastleSmallCorridor,
	CastleSmallCorridorCrossing,
	CastleSmallCorridorRightTurn,
	CastleSmallCorridorLeftTurn,
	CastleCorridorStairs,
	CastleCorridorTBalcony,
	CastleStalkRoom,
}

/// The kind of a fortress piece and its own state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
	BridgeStraight,
	BridgeEndFiller {
		self_seed: i32,
	},
	/// `BridgeCrossing`, also the start piece.
	BridgeCrossing,
	RoomCrossing,
	StairsRoom,
	MonsterThrone {
		has_placed_spawner: bool,
	},
	CastleEntrance,
	CastleStalkRoom,
	CastleSmallCorridor,
	CastleSmallCorridorCrossing,
	CastleSmallCorridorRightTurn {
		needs_chest: bool,
	},
	CastleSmallCorridorLeftTurn {
		needs_chest: bool,
	},
	CastleCorridorStairs,
	CastleCorridorTBalcony,
}

/// One fortress piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
	pub base: PieceBase,
	pub kind: Kind,
}

impl PieceOps for Piece {
	fn base(&self) -> &PieceBase {
		&self.base
	}
}

/// `PieceWeight`.
#[derive(Debug, Clone, Copy)]
struct Weight {
	class: Class,
	weight: i32,
	place_count: i32,
	max_place_count: i32,
	allow_in_row: bool,
}

impl Weight {
	/// `doPlace` and `isValid`: the piece can be placed again.
	fn is_valid(&self) -> bool {
		self.max_place_count == 0 || self.place_count < self.max_place_count
	}
}

/// `BRIDGE_PIECE_WEIGHTS`: the class, the weight, the most places, and `allowInRow`.
const BRIDGE_WEIGHTS: [(Class, i32, i32, bool); 6] = [
	(Class::BridgeStraight, 30, 0, true),
	(Class::BridgeCrossing, 10, 4, false),
	(Class::RoomCrossing, 10, 4, false),
	(Class::StairsRoom, 10, 3, false),
	(Class::MonsterThrone, 5, 2, false),
	(Class::CastleEntrance, 5, 1, false),
];

/// `CASTLE_PIECE_WEIGHTS`.
const CASTLE_WEIGHTS: [(Class, i32, i32, bool); 7] = [
	(Class::CastleSmallCorridor, 25, 0, true),
	(Class::CastleSmallCorridorCrossing, 15, 5, false),
	(Class::CastleSmallCorridorRightTurn, 5, 10, false),
	(Class::CastleSmallCorridorLeftTurn, 5, 10, false),
	(Class::CastleCorridorStairs, 10, 3, true),
	(Class::CastleCorridorTBalcony, 7, 2, false),
	(Class::CastleStalkRoom, 5, 2, false),
];

fn weights(list: &[(Class, i32, i32, bool)]) -> Vec<Weight> {
	list.iter()
		.map(|&(class, weight, max_place_count, allow_in_row)| Weight {
			class,
			weight,
			place_count: 0,
			max_place_count,
			allow_in_row,
		})
		.collect()
}

/// The state of the generation: the pieces (`StructurePiecesBuilder`) and the data of the start
/// piece (the weights, the previous piece, and the pending children).
struct Builder {
	pieces: Vec<Piece>,
	bridge: Vec<Weight>,
	castle: Vec<Weight>,
	previous: Option<Class>,
	pending: Vec<usize>,
	/// The box of the start piece.
	start: BoundingBox,
}

impl Builder {
	/// `findCollisionPiece` is not null.
	fn collides(&self, b: &BoundingBox) -> bool {
		self.pieces.iter().any(|p| p.base.bounding_box.intersects(b))
	}

	/// `isOkBox` and no collision.
	fn free(&self, b: &BoundingBox) -> bool {
		b.min_y > 10 && !self.collides(b)
	}
}

fn new_piece(depth: i32, b: BoundingBox, direction: Direction, kind: Kind) -> Piece {
	Piece {
		base: PieceBase::new(depth, b, Some(direction)),
		kind,
	}
}

/// `BridgeEndFiller.createPiece`. The random gives the seed of the piece only if the box is free.
fn bridge_end_filler(builder: &Builder, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	let b = BoundingBox::orient(x, y, z, -1, -3, 0, 5, 10, 8, direction);
	builder.free(&b).then(|| {
		let self_seed = random.next_int();
		new_piece(
			depth,
			b,
			direction,
			Kind::BridgeEndFiller {
				self_seed,
			},
		)
	})
}

/// `findAndCreateBridgePieceFactory`: the `createPiece` of a class.
#[allow(clippy::too_many_arguments)]
fn create_piece(builder: &Builder, class: Class, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	let orient = |ox, oy, oz, w, h, d| BoundingBox::orient(x, y, z, ox, oy, oz, w, h, d, direction);
	let (b, kind) = match class {
		Class::BridgeStraight => (orient(-1, -3, 0, 5, 10, 19), Kind::BridgeStraight),
		Class::BridgeCrossing => (orient(-8, -3, 0, 19, 10, 19), Kind::BridgeCrossing),
		Class::RoomCrossing => (orient(-2, 0, 0, 7, 9, 7), Kind::RoomCrossing),
		Class::StairsRoom => (orient(-2, 0, 0, 7, 11, 7), Kind::StairsRoom),
		Class::MonsterThrone => (
			orient(-2, 0, 0, 7, 8, 9),
			Kind::MonsterThrone {
				has_placed_spawner: false,
			},
		),
		Class::CastleEntrance => (orient(-5, -3, 0, 13, 14, 13), Kind::CastleEntrance),
		Class::CastleSmallCorridor => (orient(-1, 0, 0, 5, 7, 5), Kind::CastleSmallCorridor),
		Class::CastleSmallCorridorCrossing => (orient(-1, 0, 0, 5, 7, 5), Kind::CastleSmallCorridorCrossing),
		Class::CastleSmallCorridorRightTurn | Class::CastleSmallCorridorLeftTurn => {
			let b = orient(-1, 0, 0, 5, 7, 5);
			if !builder.free(&b) {
				return None;
			}
			let needs_chest = random.next_int_bounded(3) == 0;
			let kind = if class == Class::CastleSmallCorridorRightTurn {
				Kind::CastleSmallCorridorRightTurn {
					needs_chest,
				}
			} else {
				Kind::CastleSmallCorridorLeftTurn {
					needs_chest,
				}
			};
			return Some(new_piece(depth, b, direction, kind));
		}
		Class::CastleCorridorStairs => (orient(-1, -7, 0, 5, 14, 10), Kind::CastleCorridorStairs),
		Class::CastleCorridorTBalcony => (orient(-3, 0, 0, 9, 7, 9), Kind::CastleCorridorTBalcony),
		Class::CastleStalkRoom => (orient(-5, -3, 0, 13, 14, 13), Kind::CastleStalkRoom),
	};
	builder.free(&b).then(|| new_piece(depth, b, direction, kind))
}

/// `generatePiece`: up to 5 weighted tries in the bridge or castle list, else an end filler.
#[allow(clippy::too_many_arguments)]
fn generate_piece(builder: &mut Builder, castle: bool, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	// `updatePieceWeight`: -1 if no piece with a limit can be placed again.
	let list = if castle {
		&builder.castle
	} else {
		&builder.bridge
	};
	let any_limited = list.iter().any(|w| w.max_place_count > 0 && w.place_count < w.max_place_count);
	let total_weight = if any_limited {
		list.iter().map(|w| w.weight).sum()
	} else {
		-1
	};
	if total_weight > 0 && depth <= MAX_DEPTH {
		for _ in 0..5 {
			let mut selection = random.next_int_bounded(total_weight);
			let count = if castle {
				builder.castle.len()
			} else {
				builder.bridge.len()
			};
			for index in 0..count {
				let weight = if castle {
					builder.castle[index]
				} else {
					builder.bridge[index]
				};
				selection -= weight.weight;
				if selection < 0 {
					if !weight.is_valid() || (Some(weight.class) == builder.previous && !weight.allow_in_row) {
						break;
					}
					if let Some(piece) = create_piece(builder, weight.class, random, x, y, z, direction, depth) {
						let list = if castle {
							&mut builder.castle
						} else {
							&mut builder.bridge
						};
						list[index].place_count += 1;
						builder.previous = Some(weight.class);
						if !list[index].is_valid() {
							list.remove(index);
						}
						return Some(piece);
					}
				}
			}
		}
	}
	bridge_end_filler(builder, random, x, y, z, direction, depth)
}

/// `generateAndAddPiece`. Out of 112 blocks from the start, an end filler is made but not added
/// (it only draws its seed from the random).
#[allow(clippy::too_many_arguments)]
fn generate_and_add(builder: &mut Builder, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32, castle: bool) {
	if (x - builder.start.min_x).abs() <= 112 && (z - builder.start.min_z).abs() <= 112 {
		if let Some(piece) = generate_piece(builder, castle, random, x, y, z, direction, depth + 1) {
			builder.pieces.push(piece);
			builder.pending.push(builder.pieces.len() - 1);
		}
	} else {
		let _ = bridge_end_filler(builder, random, x, y, z, direction, depth);
	}
}

/// `generateChildForward`.
fn child_forward(builder: &mut Builder, random: &mut impl RandomSource, piece: &Piece, x_off: i32, y_off: i32, castle: bool) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let (x, z) = match o {
		Direction::North => (b.min_x + x_off, b.min_z - 1),
		Direction::South => (b.min_x + x_off, b.max_z + 1),
		Direction::West => (b.min_x - 1, b.min_z + x_off),
		Direction::East => (b.max_x + 1, b.min_z + x_off),
	};
	generate_and_add(builder, random, x, b.min_y + y_off, z, o, piece.base.gen_depth, castle);
}

/// `generateChildLeft`.
fn child_left(builder: &mut Builder, random: &mut impl RandomSource, piece: &Piece, y_off: i32, z_off: i32, castle: bool) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let (x, z, direction) = match o {
		Direction::North | Direction::South => (b.min_x - 1, b.min_z + z_off, Direction::West),
		Direction::West | Direction::East => (b.min_x + z_off, b.min_z - 1, Direction::North),
	};
	generate_and_add(builder, random, x, b.min_y + y_off, z, direction, piece.base.gen_depth, castle);
}

/// `generateChildRight`.
fn child_right(builder: &mut Builder, random: &mut impl RandomSource, piece: &Piece, y_off: i32, z_off: i32, castle: bool) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let (x, z, direction) = match o {
		Direction::North | Direction::South => (b.max_x + 1, b.min_z + z_off, Direction::East),
		Direction::West | Direction::East => (b.min_x + z_off, b.max_z + 1, Direction::South),
	};
	generate_and_add(builder, random, x, b.min_y + y_off, z, direction, piece.base.gen_depth, castle);
}

/// `addChildren` of a piece.
fn add_children(builder: &mut Builder, random: &mut impl RandomSource, index: usize) {
	let piece = builder.pieces[index].clone();
	match piece.kind {
		Kind::BridgeStraight => child_forward(builder, random, &piece, 1, 3, false),
		Kind::BridgeCrossing => {
			child_forward(builder, random, &piece, 8, 3, false);
			child_left(builder, random, &piece, 3, 8, false);
			child_right(builder, random, &piece, 3, 8, false);
		}
		Kind::RoomCrossing => {
			child_forward(builder, random, &piece, 2, 0, false);
			child_left(builder, random, &piece, 0, 2, false);
			child_right(builder, random, &piece, 0, 2, false);
		}
		Kind::StairsRoom => child_right(builder, random, &piece, 6, 2, false),
		Kind::CastleEntrance => child_forward(builder, random, &piece, 5, 3, true),
		Kind::CastleStalkRoom => {
			child_forward(builder, random, &piece, 5, 3, true);
			child_forward(builder, random, &piece, 5, 11, true);
		}
		Kind::CastleSmallCorridor | Kind::CastleCorridorStairs => child_forward(builder, random, &piece, 1, 0, true),
		Kind::CastleSmallCorridorCrossing => {
			child_forward(builder, random, &piece, 1, 0, true);
			child_left(builder, random, &piece, 0, 1, true);
			child_right(builder, random, &piece, 0, 1, true);
		}
		Kind::CastleSmallCorridorRightTurn {
			..
		} => child_right(builder, random, &piece, 0, 1, true),
		Kind::CastleSmallCorridorLeftTurn {
			..
		} => child_left(builder, random, &piece, 0, 1, true),
		Kind::CastleCorridorTBalcony => {
			let z_off = match piece.base.orientation {
				Some(Direction::West | Direction::North) => 5,
				_ => 1,
			};
			// The castle flag of each child is drawn just before that child.
			let castle = random.next_int_bounded(8) > 0;
			child_left(builder, random, &piece, 0, z_off, castle);
			let castle = random.next_int_bounded(8) > 0;
			child_right(builder, random, &piece, 0, z_off, castle);
		}
		Kind::BridgeEndFiller {
			..
		}
		| Kind::MonsterThrone {
			..
		} => {}
	}
}

/// `NetherFortressStructure.generatePieces`: the start crossing at the chunk corner + 2 and Y 64,
/// its children in random order, then the move of all pieces inside Y 48 to 70.
pub fn generate(random: &mut impl RandomSource, chunk_x: i32, chunk_z: i32) -> Vec<Piece> {
	let direction = Direction::random_horizontal(random);
	let start = BoundingBox::oriented(chunk_x * 16 + 2, 64, chunk_z * 16 + 2, direction, 19, 10, 19);
	let mut builder = Builder {
		pieces: vec![new_piece(0, start, direction, Kind::BridgeCrossing)],
		bridge: weights(&BRIDGE_WEIGHTS),
		castle: weights(&CASTLE_WEIGHTS),
		previous: None,
		pending: Vec::new(),
		start,
	};
	add_children(&mut builder, random, 0);
	while !builder.pending.is_empty() {
		let pos = random.next_int_bounded(builder.pending.len() as i32) as usize;
		let index = builder.pending.remove(pos);
		add_children(&mut builder, random, index);
	}
	// `moveInsideHeights(random, 48, 70)`.
	let mut all = builder.pieces.iter().map(|p| p.base.bounding_box);
	if let Some(mut b) = all.next() {
		for other in all {
			b.encapsulate(&other);
		}
		let span = 70 - 48 + 1 - b.y_span();
		let y = if span > 1 {
			48 + random.next_int_bounded(span)
		} else {
			48
		};
		let dy = y - b.min_y;
		for piece in &mut builder.pieces {
			piece.base.bounding_box = piece.base.bounding_box.moved(0, dy, 0);
		}
	}
	builder.pieces
}

impl Piece {
	/// `postProcess`: place the blocks of the piece in the chunk box.
	pub fn post_process(&mut self, region: &mut Region, random: &mut impl RandomSource, c: &BoundingBox) {
		match self.kind.clone() {
			Kind::BridgeStraight => self.bridge_straight(region, c),
			Kind::BridgeEndFiller {
				self_seed,
			} => self.bridge_end_filler(region, c, self_seed),
			Kind::BridgeCrossing => self.bridge_crossing(region, c),
			Kind::RoomCrossing => self.room_crossing(region, c),
			Kind::StairsRoom => self.stairs_room(region, c),
			Kind::MonsterThrone {
				has_placed_spawner,
			} => {
				let has_placed_spawner = self.monster_throne(region, c, has_placed_spawner);
				self.kind = Kind::MonsterThrone {
					has_placed_spawner,
				};
			}
			Kind::CastleEntrance => self.castle_entrance(region, c),
			Kind::CastleStalkRoom => self.castle_stalk_room(region, c),
			Kind::CastleSmallCorridor => self.castle_small_corridor_piece(region, c),
			Kind::CastleSmallCorridorCrossing => self.castle_small_corridor_crossing_piece(region, c),
			Kind::CastleSmallCorridorRightTurn {
				needs_chest,
			} => {
				let needs_chest = self.castle_small_corridor_right_turn_piece(region, c, random, needs_chest);
				self.kind = Kind::CastleSmallCorridorRightTurn {
					needs_chest,
				};
			}
			Kind::CastleSmallCorridorLeftTurn {
				needs_chest,
			} => {
				let needs_chest = self.castle_small_corridor_left_turn_piece(region, c, random, needs_chest);
				self.kind = Kind::CastleSmallCorridorLeftTurn {
					needs_chest,
				};
			}
			Kind::CastleCorridorStairs => self.castle_corridor_stairs_piece(region, c),
			Kind::CastleCorridorTBalcony => self.castle_corridor_t_balcony_piece(region, c),
		}
	}

	/// `BridgeStraight.postProcess`.
	fn bridge_straight(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 3, 0, 4, 4, 18, bricks, bricks, false);
		self.generate_box(region, c, 1, 5, 0, 3, 7, 18, AIR, AIR, false);
		self.generate_box(region, c, 0, 5, 0, 0, 5, 18, bricks, bricks, false);
		self.generate_box(region, c, 4, 5, 0, 4, 5, 18, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 4, 2, 5, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 13, 4, 2, 18, bricks, bricks, false);
		self.generate_box(region, c, 0, 0, 0, 4, 1, 3, bricks, bricks, false);
		self.generate_box(region, c, 0, 0, 15, 4, 1, 18, bricks, bricks, false);
		for x in 0..=4 {
			for z in 0..=2 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, x, -1, 18 - z, c);
			}
		}
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		let nse_fence = with(ns_fence, "east", "true");
		let nsw_fence = with(ns_fence, "west", "true");
		self.generate_box(region, c, 0, 1, 1, 0, 4, 1, nse_fence, nse_fence, false);
		self.generate_box(region, c, 0, 3, 4, 0, 4, 4, nse_fence, nse_fence, false);
		self.generate_box(region, c, 0, 3, 14, 0, 4, 14, nse_fence, nse_fence, false);
		self.generate_box(region, c, 0, 1, 17, 0, 4, 17, nse_fence, nse_fence, false);
		self.generate_box(region, c, 4, 1, 1, 4, 4, 1, nsw_fence, nsw_fence, false);
		self.generate_box(region, c, 4, 3, 4, 4, 4, 4, nsw_fence, nsw_fence, false);
		self.generate_box(region, c, 4, 3, 14, 4, 4, 14, nsw_fence, nsw_fence, false);
		self.generate_box(region, c, 4, 1, 17, 4, 4, 17, nsw_fence, nsw_fence, false);
	}

	/// `BridgeEndFiller.postProcess`.
	fn bridge_end_filler(&self, region: &mut Region, c: &BoundingBox, self_seed: i32) {
		let bricks = st("minecraft:nether_bricks");
		let mut self_random = LegacyRandom::new(i64::from(self_seed));
		for x in 0..=4 {
			for y in 3..=4 {
				let z = self_random.next_int_bounded(8);
				self.generate_box(region, c, x, y, 0, x, y, z, bricks, bricks, false);
			}
		}
		let z = self_random.next_int_bounded(8);
		self.generate_box(region, c, 0, 5, 0, 0, 5, z, bricks, bricks, false);
		let z = self_random.next_int_bounded(8);
		self.generate_box(region, c, 4, 5, 0, 4, 5, z, bricks, bricks, false);
		for x in 0..=4 {
			let z = self_random.next_int_bounded(5);
			self.generate_box(region, c, x, 2, 0, x, 2, z, bricks, bricks, false);
		}
		for x in 0..=4 {
			for y in 0..=1 {
				let z = self_random.next_int_bounded(3);
				self.generate_box(region, c, x, y, 0, x, y, z, bricks, bricks, false);
			}
		}
	}

	/// `BridgeCrossing.postProcess`.
	fn bridge_crossing(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 7, 3, 0, 11, 4, 18, bricks, bricks, false);
		self.generate_box(region, c, 0, 3, 7, 18, 4, 11, bricks, bricks, false);
		self.generate_box(region, c, 8, 5, 0, 10, 7, 18, AIR, AIR, false);
		self.generate_box(region, c, 0, 5, 8, 18, 7, 10, AIR, AIR, false);
		self.generate_box(region, c, 7, 5, 0, 7, 5, 7, bricks, bricks, false);
		self.generate_box(region, c, 7, 5, 11, 7, 5, 18, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 0, 11, 5, 7, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 11, 11, 5, 18, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 7, 7, 5, 7, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 7, 18, 5, 7, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 11, 7, 5, 11, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 11, 18, 5, 11, bricks, bricks, false);
		self.generate_box(region, c, 7, 2, 0, 11, 2, 5, bricks, bricks, false);
		self.generate_box(region, c, 7, 2, 13, 11, 2, 18, bricks, bricks, false);
		self.generate_box(region, c, 7, 0, 0, 11, 1, 3, bricks, bricks, false);
		self.generate_box(region, c, 7, 0, 15, 11, 1, 18, bricks, bricks, false);
		for x in 7..=11 {
			for z in 0..=2 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, x, -1, 18 - z, c);
			}
		}
		self.generate_box(region, c, 0, 2, 7, 5, 2, 11, bricks, bricks, false);
		self.generate_box(region, c, 13, 2, 7, 18, 2, 11, bricks, bricks, false);
		self.generate_box(region, c, 0, 0, 7, 3, 1, 11, bricks, bricks, false);
		self.generate_box(region, c, 15, 0, 7, 18, 1, 11, bricks, bricks, false);
		for x in 0..=2 {
			for z in 7..=11 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, 18 - x, -1, z, c);
			}
		}
	}

	/// `RoomCrossing.postProcess`.
	fn room_crossing(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 6, 1, 6, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 6, 7, 6, AIR, AIR, false);
		self.generate_box(region, c, 0, 2, 0, 1, 6, 0, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 6, 1, 6, 6, bricks, bricks, false);
		self.generate_box(region, c, 5, 2, 0, 6, 6, 0, bricks, bricks, false);
		self.generate_box(region, c, 5, 2, 6, 6, 6, 6, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 0, 6, 1, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 5, 0, 6, 6, bricks, bricks, false);
		self.generate_box(region, c, 6, 2, 0, 6, 6, 1, bricks, bricks, false);
		self.generate_box(region, c, 6, 2, 5, 6, 6, 6, bricks, bricks, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.generate_box(region, c, 2, 6, 0, 4, 6, 0, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 0, 4, 5, 0, we_fence, we_fence, false);
		self.generate_box(region, c, 2, 6, 6, 4, 6, 6, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 6, 4, 5, 6, we_fence, we_fence, false);
		self.generate_box(region, c, 0, 6, 2, 0, 6, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 2, 0, 5, 4, ns_fence, ns_fence, false);
		self.generate_box(region, c, 6, 6, 2, 6, 6, 4, bricks, bricks, false);
		self.generate_box(region, c, 6, 5, 2, 6, 5, 4, ns_fence, ns_fence, false);
		for x in 0..=6 {
			for z in 0..=6 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}

	/// `StairsRoom.postProcess`.
	fn stairs_room(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 6, 1, 6, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 6, 10, 6, AIR, AIR, false);
		self.generate_box(region, c, 0, 2, 0, 1, 8, 0, bricks, bricks, false);
		self.generate_box(region, c, 5, 2, 0, 6, 8, 0, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 1, 0, 8, 6, bricks, bricks, false);
		self.generate_box(region, c, 6, 2, 1, 6, 8, 6, bricks, bricks, false);
		self.generate_box(region, c, 1, 2, 6, 5, 8, 6, bricks, bricks, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.generate_box(region, c, 0, 3, 2, 0, 5, 4, ns_fence, ns_fence, false);
		self.generate_box(region, c, 6, 3, 2, 6, 5, 2, ns_fence, ns_fence, false);
		self.generate_box(region, c, 6, 3, 4, 6, 5, 4, ns_fence, ns_fence, false);
		self.place_block(region, bricks, 5, 2, 5, c);
		self.generate_box(region, c, 4, 2, 5, 4, 3, 5, bricks, bricks, false);
		self.generate_box(region, c, 3, 2, 5, 3, 4, 5, bricks, bricks, false);
		self.generate_box(region, c, 2, 2, 5, 2, 5, 5, bricks, bricks, false);
		self.generate_box(region, c, 1, 2, 5, 1, 6, 5, bricks, bricks, false);
		self.generate_box(region, c, 1, 7, 1, 5, 7, 4, bricks, bricks, false);
		self.generate_box(region, c, 6, 8, 2, 6, 8, 4, AIR, AIR, false);
		self.generate_box(region, c, 2, 6, 0, 4, 8, 0, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 0, 4, 5, 0, we_fence, we_fence, false);
		for x in 0..=6 {
			for z in 0..=6 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}

	/// `MonsterThrone.postProcess`.
	fn monster_throne(&self, region: &mut Region, c: &BoundingBox, has_placed_spawner: bool) -> bool {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 2, 0, 6, 7, 7, AIR, AIR, false);
		self.generate_box(region, c, 1, 0, 0, 5, 1, 7, bricks, bricks, false);
		self.generate_box(region, c, 1, 2, 1, 5, 2, 7, bricks, bricks, false);
		self.generate_box(region, c, 1, 3, 2, 5, 3, 7, bricks, bricks, false);
		self.generate_box(region, c, 1, 4, 3, 5, 4, 7, bricks, bricks, false);
		self.generate_box(region, c, 1, 2, 0, 1, 4, 2, bricks, bricks, false);
		self.generate_box(region, c, 5, 2, 0, 5, 4, 2, bricks, bricks, false);
		self.generate_box(region, c, 1, 5, 2, 1, 5, 3, bricks, bricks, false);
		self.generate_box(region, c, 5, 5, 2, 5, 5, 3, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 3, 0, 5, 8, bricks, bricks, false);
		self.generate_box(region, c, 6, 5, 3, 6, 5, 8, bricks, bricks, false);
		self.generate_box(region, c, 1, 5, 8, 5, 5, 8, bricks, bricks, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "west", "true"), 1, 6, 3, c);
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "east", "true"), 5, 6, 3, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "east", "true"), "north", "true"), 0, 6, 3, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "west", "true"), "north", "true"), 6, 6, 3, c);
		self.generate_box(region, c, 0, 6, 4, 0, 6, 7, ns_fence, ns_fence, false);
		self.generate_box(region, c, 6, 6, 4, 6, 6, 7, ns_fence, ns_fence, false);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "east", "true"), "south", "true"), 0, 6, 8, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "west", "true"), "south", "true"), 6, 6, 8, c);
		self.generate_box(region, c, 1, 6, 8, 5, 6, 8, we_fence, we_fence, false);
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "east", "true"), 1, 7, 8, c);
		self.generate_box(region, c, 2, 7, 8, 4, 7, 8, we_fence, we_fence, false);
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "west", "true"), 5, 7, 8, c);
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "east", "true"), 2, 8, 8, c);
		self.place_block(region, we_fence, 3, 8, 8, c);
		self.place_block(region, with(st("minecraft:nether_brick_fence"), "west", "true"), 4, 8, 8, c);
		let mut placed = has_placed_spawner;
		let (wx, wy, wz) = self.base.world_pos(3, 5, 5);
		if !placed && c.is_inside(wx, wy, wz) {
			placed = true;
			region.set_block(wx, wy, wz, st("minecraft:spawner"));
			region.set_spawner_entity(wx, wy, wz, "minecraft:blaze");
		}
		for x in 0..=6 {
			for z in 0..=6 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
		placed
	}

	/// `CastleEntrance.postProcess`.
	fn castle_entrance(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 3, 0, 12, 4, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 0, 12, 13, 12, AIR, AIR, false);
		self.generate_box(region, c, 0, 5, 0, 1, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 0, 12, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 11, 4, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 8, 5, 11, 10, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 5, 9, 11, 7, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 0, 4, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 8, 5, 0, 10, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 5, 9, 0, 7, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 2, 11, 2, 10, 12, 10, bricks, bricks, false);
		self.generate_box(region, c, 5, 8, 0, 7, 8, 0, st("minecraft:nether_brick_fence"), st("minecraft:nether_brick_fence"), false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		for i in (1..=11).step_by(2) {
			self.generate_box(region, c, i, 10, 0, i, 11, 0, we_fence, we_fence, false);
			self.generate_box(region, c, i, 10, 12, i, 11, 12, we_fence, we_fence, false);
			self.generate_box(region, c, 0, 10, i, 0, 11, i, ns_fence, ns_fence, false);
			self.generate_box(region, c, 12, 10, i, 12, 11, i, ns_fence, ns_fence, false);
			self.place_block(region, bricks, i, 13, 0, c);
			self.place_block(region, bricks, i, 13, 12, c);
			self.place_block(region, bricks, 0, 13, i, c);
			self.place_block(region, bricks, 12, 13, i, c);
			if i != 11 {
				self.place_block(region, we_fence, i + 1, 13, 0, c);
				self.place_block(region, we_fence, i + 1, 13, 12, c);
				self.place_block(region, ns_fence, 0, 13, i + 1, c);
				self.place_block(region, ns_fence, 12, 13, i + 1, c);
			}
		}
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "north", "true"), "east", "true"), 0, 13, 0, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "south", "true"), "east", "true"), 0, 13, 12, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "south", "true"), "west", "true"), 12, 13, 12, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "north", "true"), "west", "true"), 12, 13, 0, c);
		for z in (3..=9).step_by(2) {
			self.generate_box(region, c, 1, 7, z, 1, 8, z, with(ns_fence, "west", "true"), with(ns_fence, "west", "true"), false);
			self.generate_box(region, c, 11, 7, z, 11, 8, z, with(ns_fence, "east", "true"), with(ns_fence, "east", "true"), false);
		}
		self.generate_box(region, c, 4, 2, 0, 8, 2, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 4, 12, 2, 8, bricks, bricks, false);
		self.generate_box(region, c, 4, 0, 0, 8, 1, 3, bricks, bricks, false);
		self.generate_box(region, c, 4, 0, 9, 8, 1, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 0, 4, 3, 1, 8, bricks, bricks, false);
		self.generate_box(region, c, 9, 0, 4, 12, 1, 8, bricks, bricks, false);
		for x in 4..=8 {
			for z in 0..=2 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, x, -1, 12 - z, c);
			}
		}
		for x in 0..=2 {
			for z in 4..=8 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, 12 - x, -1, z, c);
			}
		}
		self.generate_box(region, c, 5, 5, 5, 7, 5, 7, bricks, bricks, false);
		self.generate_box(region, c, 6, 1, 6, 6, 4, 6, AIR, AIR, false);
		self.place_block(region, bricks, 6, 0, 6, c);
		self.place_block(region, st("minecraft:lava"), 6, 5, 6, c);
		let (wx, wy, wz) = self.base.world_pos(6, 5, 6);
		if c.is_inside(wx, wy, wz) {
			region.schedule_fluid_tick(wx, wy, wz);
		}
	}

	/// `CastleStalkRoom.postProcess`.
	fn castle_stalk_room(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 3, 0, 12, 4, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 5, 0, 12, 13, 12, AIR, AIR, false);
		self.generate_box(region, c, 0, 5, 0, 1, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 11, 5, 0, 12, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 11, 4, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 8, 5, 11, 10, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 5, 9, 11, 7, 12, 12, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 0, 4, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 8, 5, 0, 10, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 5, 9, 0, 7, 12, 1, bricks, bricks, false);
		self.generate_box(region, c, 2, 11, 2, 10, 12, 10, bricks, bricks, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		let nsw_fence = with(ns_fence, "west", "true");
		let nse_fence = with(ns_fence, "east", "true");
		for i in (1..=11).step_by(2) {
			self.generate_box(region, c, i, 10, 0, i, 11, 0, we_fence, we_fence, false);
			self.generate_box(region, c, i, 10, 12, i, 11, 12, we_fence, we_fence, false);
			self.generate_box(region, c, 0, 10, i, 0, 11, i, ns_fence, ns_fence, false);
			self.generate_box(region, c, 12, 10, i, 12, 11, i, ns_fence, ns_fence, false);
			self.place_block(region, bricks, i, 13, 0, c);
			self.place_block(region, bricks, i, 13, 12, c);
			self.place_block(region, bricks, 0, 13, i, c);
			self.place_block(region, bricks, 12, 13, i, c);
			if i != 11 {
				self.place_block(region, we_fence, i + 1, 13, 0, c);
				self.place_block(region, we_fence, i + 1, 13, 12, c);
				self.place_block(region, ns_fence, 0, 13, i + 1, c);
				self.place_block(region, ns_fence, 12, 13, i + 1, c);
			}
		}
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "north", "true"), "east", "true"), 0, 13, 0, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "south", "true"), "east", "true"), 0, 13, 12, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "south", "true"), "west", "true"), 12, 13, 12, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "north", "true"), "west", "true"), 12, 13, 0, c);
		for z in (3..=9).step_by(2) {
			self.generate_box(region, c, 1, 7, z, 1, 8, z, nsw_fence, nsw_fence, false);
			self.generate_box(region, c, 11, 7, z, 11, 8, z, nse_fence, nse_fence, false);
		}
		let stairs = with(st("minecraft:nether_brick_stairs"), "facing", "north");
		for i in 0..=6 {
			let z = i + 4;
			for x in 5..=7 {
				self.place_block(region, stairs, x, 5 + i, z, c);
			}
			if (5..=8).contains(&z) {
				self.generate_box(region, c, 5, 5, z, 7, i + 4, z, bricks, bricks, false);
			} else if (9..=10).contains(&z) {
				self.generate_box(region, c, 5, 8, z, 7, i + 4, z, bricks, bricks, false);
			}
			if i >= 1 {
				self.generate_box(region, c, 5, 6 + i, z, 7, 9 + i, z, AIR, AIR, false);
			}
		}
		for x in 5..=7 {
			self.place_block(region, stairs, x, 12, 11, c);
		}
		self.generate_box(region, c, 5, 6, 7, 5, 7, 7, nse_fence, nse_fence, false);
		self.generate_box(region, c, 7, 6, 7, 7, 7, 7, nsw_fence, nsw_fence, false);
		self.generate_box(region, c, 5, 13, 12, 7, 13, 12, AIR, AIR, false);
		self.generate_box(region, c, 2, 5, 2, 3, 5, 3, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 9, 3, 5, 10, bricks, bricks, false);
		self.generate_box(region, c, 2, 5, 4, 2, 5, 8, bricks, bricks, false);
		self.generate_box(region, c, 9, 5, 2, 10, 5, 3, bricks, bricks, false);
		self.generate_box(region, c, 9, 5, 9, 10, 5, 10, bricks, bricks, false);
		self.generate_box(region, c, 10, 5, 4, 10, 5, 8, bricks, bricks, false);
		let east_stairs = with(stairs, "facing", "east");
		let west_stairs = with(stairs, "facing", "west");
		self.place_block(region, west_stairs, 4, 5, 2, c);
		self.place_block(region, west_stairs, 4, 5, 3, c);
		self.place_block(region, west_stairs, 4, 5, 9, c);
		self.place_block(region, west_stairs, 4, 5, 10, c);
		self.place_block(region, east_stairs, 8, 5, 2, c);
		self.place_block(region, east_stairs, 8, 5, 3, c);
		self.place_block(region, east_stairs, 8, 5, 9, c);
		self.place_block(region, east_stairs, 8, 5, 10, c);
		self.generate_box(region, c, 3, 4, 4, 4, 4, 8, st("minecraft:soul_sand"), st("minecraft:soul_sand"), false);
		self.generate_box(region, c, 8, 4, 4, 9, 4, 8, st("minecraft:soul_sand"), st("minecraft:soul_sand"), false);
		self.generate_box(region, c, 3, 5, 4, 4, 5, 8, st("minecraft:nether_wart"), st("minecraft:nether_wart"), false);
		self.generate_box(region, c, 8, 5, 4, 9, 5, 8, st("minecraft:nether_wart"), st("minecraft:nether_wart"), false);
		self.generate_box(region, c, 4, 2, 0, 8, 2, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 4, 12, 2, 8, bricks, bricks, false);
		self.generate_box(region, c, 4, 0, 0, 8, 1, 3, bricks, bricks, false);
		self.generate_box(region, c, 4, 0, 9, 8, 1, 12, bricks, bricks, false);
		self.generate_box(region, c, 0, 0, 4, 3, 1, 8, bricks, bricks, false);
		self.generate_box(region, c, 9, 0, 4, 12, 1, 8, bricks, bricks, false);
		for x in 4..=8 {
			for z in 0..=2 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, x, -1, 12 - z, c);
			}
		}
		for x in 0..=2 {
			for z in 4..=8 {
				self.fill_column_down(region, bricks, x, -1, z, c);
				self.fill_column_down(region, bricks, 12 - x, -1, z, c);
			}
		}
	}

	/// `CastleSmallCorridorPiece.postProcess`.
	fn castle_small_corridor_piece(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 4, 1, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 4, 5, 4, AIR, AIR, false);
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.generate_box(region, c, 0, 2, 0, 0, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 4, 2, 0, 4, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 3, 1, 0, 4, 1, ns_fence, ns_fence, false);
		self.generate_box(region, c, 0, 3, 3, 0, 4, 3, ns_fence, ns_fence, false);
		self.generate_box(region, c, 4, 3, 1, 4, 4, 1, ns_fence, ns_fence, false);
		self.generate_box(region, c, 4, 3, 3, 4, 4, 3, ns_fence, ns_fence, false);
		self.generate_box(region, c, 0, 6, 0, 4, 6, 4, bricks, bricks, false);
		for x in 0..=4 {
			for z in 0..=4 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}

	/// `CastleSmallCorridorCrossingPiece.postProcess`.
	fn castle_small_corridor_crossing_piece(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 4, 1, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 4, 5, 4, AIR, AIR, false);
		self.generate_box(region, c, 0, 2, 0, 0, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 4, 2, 0, 4, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 4, 0, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 4, 2, 4, 4, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 6, 0, 4, 6, 4, bricks, bricks, false);
		for x in 0..=4 {
			for z in 0..=4 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}

	/// `CastleSmallCorridorRightTurnPiece.postProcess`.
	fn castle_small_corridor_right_turn_piece(&self, region: &mut Region, c: &BoundingBox, random: &mut impl RandomSource, needs_chest: bool) -> bool {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 4, 1, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 4, 5, 4, AIR, AIR, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.generate_box(region, c, 0, 2, 0, 0, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 3, 1, 0, 4, 1, ns_fence, ns_fence, false);
		self.generate_box(region, c, 0, 3, 3, 0, 4, 3, ns_fence, ns_fence, false);
		self.generate_box(region, c, 4, 2, 0, 4, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 1, 2, 4, 4, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 1, 3, 4, 1, 4, 4, we_fence, we_fence, false);
		self.generate_box(region, c, 3, 3, 4, 3, 4, 4, we_fence, we_fence, false);
		let mut needs = needs_chest;
		let (wx, wy, wz) = self.base.world_pos(1, 2, 3);
		if needs && c.is_inside(wx, wy, wz) {
			needs = false;
			self.create_chest(region, c, random, 1, 2, 3, NETHER_BRIDGE);
		}
		self.generate_box(region, c, 0, 6, 0, 4, 6, 4, bricks, bricks, false);
		for x in 0..=4 {
			for z in 0..=4 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
		needs
	}

	/// `CastleSmallCorridorLeftTurnPiece.postProcess`.
	fn castle_small_corridor_left_turn_piece(&self, region: &mut Region, c: &BoundingBox, random: &mut impl RandomSource, needs_chest: bool) -> bool {
		let bricks = st("minecraft:nether_bricks");
		self.generate_box(region, c, 0, 0, 0, 4, 1, 4, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 4, 5, 4, AIR, AIR, false);
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		self.generate_box(region, c, 4, 2, 0, 4, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 4, 3, 1, 4, 4, 1, ns_fence, ns_fence, false);
		self.generate_box(region, c, 4, 3, 3, 4, 4, 3, ns_fence, ns_fence, false);
		self.generate_box(region, c, 0, 2, 0, 0, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 4, 3, 5, 4, bricks, bricks, false);
		self.generate_box(region, c, 1, 3, 4, 1, 4, 4, we_fence, we_fence, false);
		self.generate_box(region, c, 3, 3, 4, 3, 4, 4, we_fence, we_fence, false);
		let mut needs = needs_chest;
		let (wx, wy, wz) = self.base.world_pos(3, 2, 3);
		if needs && c.is_inside(wx, wy, wz) {
			needs = false;
			self.create_chest(region, c, random, 3, 2, 3, NETHER_BRIDGE);
		}
		self.generate_box(region, c, 0, 6, 0, 4, 6, 4, bricks, bricks, false);
		for x in 0..=4 {
			for z in 0..=4 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
		needs
	}

	/// `CastleCorridorStairsPiece.postProcess`.
	fn castle_corridor_stairs_piece(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		let stairs = with(st("minecraft:nether_brick_stairs"), "facing", "south");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		for step in 0..=9 {
			let floor = 1.max(7 - step);
			let roof = (floor + 5).max(14 - step).min(13);
			let z = step;
			self.generate_box(region, c, 0, 0, step, 4, floor, step, bricks, bricks, false);
			self.generate_box(region, c, 1, floor + 1, step, 3, roof - 1, step, AIR, AIR, false);
			if step <= 6 {
				self.place_block(region, stairs, 1, floor + 1, step, c);
				self.place_block(region, stairs, 2, floor + 1, step, c);
				self.place_block(region, stairs, 3, floor + 1, step, c);
			}
			self.generate_box(region, c, 0, roof, step, 4, roof, step, bricks, bricks, false);
			self.generate_box(region, c, 0, floor + 1, step, 0, roof - 1, step, bricks, bricks, false);
			self.generate_box(region, c, 4, floor + 1, step, 4, roof - 1, step, bricks, bricks, false);
			if step & 1 == 0 {
				self.generate_box(region, c, 0, floor + 2, step, 0, floor + 3, step, ns_fence, ns_fence, false);
				self.generate_box(region, c, 4, floor + 2, step, 4, floor + 3, step, ns_fence, ns_fence, false);
			}
			for x in 0..=4 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}

	/// `CastleCorridorTBalconyPiece.postProcess`.
	fn castle_corridor_t_balcony_piece(&self, region: &mut Region, c: &BoundingBox) {
		let bricks = st("minecraft:nether_bricks");
		let ns_fence = with(with(st("minecraft:nether_brick_fence"), "north", "true"), "south", "true");
		let we_fence = with(with(st("minecraft:nether_brick_fence"), "west", "true"), "east", "true");
		self.generate_box(region, c, 0, 0, 0, 8, 1, 8, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 8, 5, 8, AIR, AIR, false);
		self.generate_box(region, c, 0, 6, 0, 8, 6, 5, bricks, bricks, false);
		self.generate_box(region, c, 0, 2, 0, 2, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 6, 2, 0, 8, 5, 0, bricks, bricks, false);
		self.generate_box(region, c, 1, 3, 0, 1, 4, 0, we_fence, we_fence, false);
		self.generate_box(region, c, 7, 3, 0, 7, 4, 0, we_fence, we_fence, false);
		self.generate_box(region, c, 0, 2, 4, 8, 2, 8, bricks, bricks, false);
		self.generate_box(region, c, 1, 1, 4, 2, 2, 4, AIR, AIR, false);
		self.generate_box(region, c, 6, 1, 4, 7, 2, 4, AIR, AIR, false);
		self.generate_box(region, c, 1, 3, 8, 7, 3, 8, we_fence, we_fence, false);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "east", "true"), "south", "true"), 0, 3, 8, c);
		self.place_block(region, with(with(st("minecraft:nether_brick_fence"), "west", "true"), "south", "true"), 8, 3, 8, c);
		self.generate_box(region, c, 0, 3, 6, 0, 3, 7, ns_fence, ns_fence, false);
		self.generate_box(region, c, 8, 3, 6, 8, 3, 7, ns_fence, ns_fence, false);
		self.generate_box(region, c, 0, 3, 4, 0, 5, 5, bricks, bricks, false);
		self.generate_box(region, c, 8, 3, 4, 8, 5, 5, bricks, bricks, false);
		self.generate_box(region, c, 1, 3, 5, 2, 5, 5, bricks, bricks, false);
		self.generate_box(region, c, 6, 3, 5, 7, 5, 5, bricks, bricks, false);
		self.generate_box(region, c, 1, 4, 5, 1, 5, 5, we_fence, we_fence, false);
		self.generate_box(region, c, 7, 4, 5, 7, 5, 5, we_fence, we_fence, false);
		for z in 0..=5 {
			for x in 0..=8 {
				self.fill_column_down(region, bricks, x, -1, z, c);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::random::{Random, WorldgenRandom};

	/// The box of all the pieces of the fortress that starts in a chunk.
	fn fortress_box(seed: i64, chunk_x: i32, chunk_z: i32) -> (usize, BoundingBox) {
		let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		random.set_large_feature_seed(seed, chunk_x, chunk_z);
		let pieces = generate(&mut random, chunk_x, chunk_z);
		let mut bounds = pieces[0].base.bounding_box;
		for piece in &pieces[1..] {
			bounds.encapsulate(&piece.base.bounding_box);
		}
		(pieces.len(), bounds)
	}

	/// The start boxes of the vanilla structure dump (`StructureDump.java`) for two seeds.
	#[test]
	fn fortress_boxes_match_vanilla() {
		let (count, bounds) = fortress_box(12345, 6, -32);
		assert!(count > 1);
		assert_eq!(bounds, BoundingBox::new(20, 48, -535, 200, 69, -389));
		let (_, bounds) = fortress_box(1808671882, 6, 7);
		assert_eq!(bounds, BoundingBox::new(-12, 48, 9, 182, 77, 227));
	}
}
