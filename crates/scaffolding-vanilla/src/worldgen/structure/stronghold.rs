//! `StrongholdPieces` and `StrongholdStructure.generatePieces` of vanilla 26.3: the piece layout
//! (with the weights, the imposed piece, and the pending children in random order) and the blocks
//! of each piece.

use super::piece::{PieceBase, PieceOps, st, with};
use super::{BoundingBox, Direction};
use crate::worldgen::feature::Region;
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::CAVE_AIR;

/// The class of a stronghold piece, for the weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
	Straight,
	PrisonHall,
	LeftTurn,
	RightTurn,
	RoomCrossing,
	StraightStairsDown,
	StairsDown,
	FiveCrossing,
	ChestCorridor,
	Library,
	PortalRoom,
}

/// `SmallDoorType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
	Opening,
	WoodDoor,
	Grates,
	IronDoor,
}

/// The kind of a stronghold piece and its own state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
	Straight {
		left_child: bool,
		right_child: bool,
	},
	PrisonHall,
	LeftTurn,
	RightTurn,
	RoomCrossing {
		room: i32,
	},
	StraightStairsDown,
	/// `StairsDown`, or the start piece (`is_source`).
	StairsDown {
		is_source: bool,
	},
	FiveCrossing {
		left_low: bool,
		left_high: bool,
		right_low: bool,
		right_high: bool,
	},
	ChestCorridor {
		has_placed_chest: bool,
	},
	Library {
		is_tall: bool,
	},
	PortalRoom {
		has_placed_spawner: bool,
	},
	FillerCorridor {
		steps: i32,
	},
}

/// One stronghold piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
	pub base: PieceBase,
	pub entry_door: Door,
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
}

impl Weight {
	fn do_place(&self, depth: i32) -> bool {
		let base = self.max_place_count == 0 || self.place_count < self.max_place_count;
		match self.class {
			Class::Library => base && depth > 4,
			Class::PortalRoom => base && depth > 5,
			_ => base,
		}
	}

	fn is_valid(&self) -> bool {
		self.max_place_count == 0 || self.place_count < self.max_place_count
	}
}

/// `STRONGHOLD_PIECE_WEIGHTS`.
const WEIGHTS: [(Class, i32, i32); 11] = [
	(Class::Straight, 40, 0),
	(Class::PrisonHall, 5, 5),
	(Class::LeftTurn, 20, 0),
	(Class::RightTurn, 20, 0),
	(Class::RoomCrossing, 10, 6),
	(Class::StraightStairsDown, 5, 5),
	(Class::StairsDown, 5, 5),
	(Class::FiveCrossing, 5, 4),
	(Class::ChestCorridor, 5, 4),
	(Class::Library, 10, 2),
	(Class::PortalRoom, 20, 1),
];

/// The state of one generation try: the pieces, the weights, and the start piece data.
struct Builder {
	pieces: Vec<Piece>,
	weights: Vec<Weight>,
	total_weight: i32,
	imposed: Option<Class>,
	previous: Option<Class>,
	pending: Vec<usize>,
	portal_room: bool,
}

impl Builder {
	fn new() -> Self {
		Self {
			pieces: Vec::new(),
			weights: WEIGHTS
				.iter()
				.map(|&(class, weight, max_place_count)| Weight {
					class,
					weight,
					place_count: 0,
					max_place_count,
				})
				.collect(),
			total_weight: 0,
			imposed: None,
			previous: None,
			pending: Vec::new(),
			portal_room: false,
		}
	}

	fn collides(&self, b: &BoundingBox) -> Option<&Piece> {
		self.pieces.iter().find(|p| p.base.bounding_box.intersects(b))
	}

	/// `updatePieceWeight`.
	fn update_piece_weight(&mut self) -> bool {
		self.total_weight = self.weights.iter().map(|w| w.weight).sum();
		self.weights.iter().any(|w| w.max_place_count > 0 && w.place_count < w.max_place_count)
	}
}

/// `randomSmallDoor`.
fn random_door(random: &mut impl RandomSource) -> Door {
	match random.next_int_bounded(5) {
		2 => Door::WoodDoor,
		3 => Door::Grates,
		4 => Door::IronDoor,
		_ => Door::Opening,
	}
}

/// `isOkBox`.
fn is_ok_box(b: &BoundingBox) -> bool {
	b.min_y > 10
}

fn new_piece(depth: i32, b: BoundingBox, direction: Direction, entry_door: Door, kind: Kind) -> Piece {
	Piece {
		base: PieceBase::new(depth, b, Some(direction)),
		entry_door,
		kind,
	}
}

/// `findAndCreatePieceFactory`: the `createPiece` of a class.
fn create_piece(builder: &Builder, class: Class, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	let free = |b: &BoundingBox| is_ok_box(b) && builder.collides(b).is_none();
	let orient = |ox, oy, oz, w, h, d| BoundingBox::orient(x, y, z, ox, oy, oz, w, h, d, direction);
	match class {
		Class::Straight => {
			let b = orient(-1, -1, 0, 5, 5, 7);
			free(&b).then(|| {
				let door = random_door(random);
				let left_child = random.next_int_bounded(2) == 0;
				let right_child = random.next_int_bounded(2) == 0;
				new_piece(
					depth,
					b,
					direction,
					door,
					Kind::Straight {
						left_child,
						right_child,
					},
				)
			})
		}
		Class::PrisonHall => {
			let b = orient(-1, -1, 0, 9, 5, 11);
			free(&b).then(|| new_piece(depth, b, direction, random_door(random), Kind::PrisonHall))
		}
		Class::LeftTurn | Class::RightTurn => {
			let b = orient(-1, -1, 0, 5, 5, 5);
			let kind = if class == Class::LeftTurn {
				Kind::LeftTurn
			} else {
				Kind::RightTurn
			};
			free(&b).then(|| new_piece(depth, b, direction, random_door(random), kind))
		}
		Class::RoomCrossing => {
			let b = orient(-4, -1, 0, 11, 7, 11);
			free(&b).then(|| {
				let door = random_door(random);
				let room = random.next_int_bounded(5);
				new_piece(
					depth,
					b,
					direction,
					door,
					Kind::RoomCrossing {
						room,
					},
				)
			})
		}
		Class::StraightStairsDown => {
			let b = orient(-1, -7, 0, 5, 11, 8);
			free(&b).then(|| new_piece(depth, b, direction, random_door(random), Kind::StraightStairsDown))
		}
		Class::StairsDown => {
			let b = orient(-1, -7, 0, 5, 11, 5);
			free(&b).then(|| {
				new_piece(
					depth,
					b,
					direction,
					random_door(random),
					Kind::StairsDown {
						is_source: false,
					},
				)
			})
		}
		Class::FiveCrossing => {
			let b = orient(-4, -3, 0, 10, 9, 11);
			free(&b).then(|| {
				let door = random_door(random);
				let left_low = random.next_bool();
				let left_high = random.next_bool();
				let right_low = random.next_bool();
				let right_high = random.next_int_bounded(3) > 0;
				new_piece(
					depth,
					b,
					direction,
					door,
					Kind::FiveCrossing {
						left_low,
						left_high,
						right_low,
						right_high,
					},
				)
			})
		}
		Class::ChestCorridor => {
			let b = orient(-1, -1, 0, 5, 5, 7);
			free(&b).then(|| {
				new_piece(
					depth,
					b,
					direction,
					random_door(random),
					Kind::ChestCorridor {
						has_placed_chest: false,
					},
				)
			})
		}
		Class::Library => {
			let mut b = orient(-4, -1, 0, 14, 11, 15);
			if !free(&b) {
				b = orient(-4, -1, 0, 14, 6, 15);
				if !free(&b) {
					return None;
				}
			}
			let door = random_door(random);
			Some(new_piece(
				depth,
				b,
				direction,
				door,
				Kind::Library {
					is_tall: b.y_span() > 6,
				},
			))
		}
		Class::PortalRoom => {
			let b = orient(-4, -1, 0, 11, 8, 16);
			free(&b).then(|| {
				new_piece(
					depth,
					b,
					direction,
					Door::Opening,
					Kind::PortalRoom {
						has_placed_spawner: false,
					},
				)
			})
		}
	}
}

/// `generatePieceFromSmallDoor`.
fn piece_from_small_door(builder: &mut Builder, random: &mut impl RandomSource, x: i32, y: i32, z: i32, direction: Direction, depth: i32) -> Option<Piece> {
	if !builder.update_piece_weight() {
		return None;
	}
	if let Some(imposed) = builder.imposed.take()
		&& let Some(piece) = create_piece(builder, imposed, random, x, y, z, direction, depth)
	{
		return Some(piece);
	}
	for _ in 0..5 {
		let mut selection = random.next_int_bounded(builder.total_weight);
		for index in 0..builder.weights.len() {
			let weight = builder.weights[index];
			selection -= weight.weight;
			if selection < 0 {
				if !weight.do_place(depth) || Some(weight.class) == builder.previous {
					break;
				}
				if let Some(piece) = create_piece(builder, weight.class, random, x, y, z, direction, depth) {
					builder.weights[index].place_count += 1;
					builder.previous = Some(weight.class);
					if !builder.weights[index].is_valid() {
						builder.weights.remove(index);
					}
					return Some(piece);
				}
			}
		}
	}
	// `FillerCorridor.findPieceBox`.
	let b = BoundingBox::orient(x, y, z, -1, -1, 0, 5, 5, 4, direction);
	let collision = builder.collides(&b)?.base.bounding_box;
	if collision.min_y != b.min_y {
		return None;
	}
	for d in (1..=2).rev() {
		let shorter = BoundingBox::orient(x, y, z, -1, -1, 0, 5, 5, d, direction);
		if !collision.intersects(&shorter) {
			let found = BoundingBox::orient(x, y, z, -1, -1, 0, 5, 5, d + 1, direction);
			if found.min_y <= 1 {
				return None;
			}
			let steps = if direction.is_z_axis() {
				found.z_span()
			} else {
				found.x_span()
			};
			return Some(new_piece(
				depth,
				found,
				direction,
				Door::Opening,
				Kind::FillerCorridor {
					steps,
				},
			));
		}
	}
	None
}

/// `generateAndAddPiece`.
#[allow(clippy::too_many_arguments)]
fn generate_and_add(builder: &mut Builder, random: &mut impl RandomSource, start: BoundingBox, x: i32, y: i32, z: i32, direction: Direction, depth: i32) {
	if depth > 50 || (x - start.min_x).abs() > 112 || (z - start.min_z).abs() > 112 {
		return;
	}
	if let Some(piece) = piece_from_small_door(builder, random, x, y, z, direction, depth + 1) {
		builder.pieces.push(piece);
		builder.pending.push(builder.pieces.len() - 1);
	}
}

/// `generateSmallDoorChildForward`.
fn child_forward(builder: &mut Builder, random: &mut impl RandomSource, start: BoundingBox, piece: &Piece, x_off: i32, y_off: i32) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let depth = piece.base.gen_depth;
	let (x, z) = match o {
		Direction::North => (b.min_x + x_off, b.min_z - 1),
		Direction::South => (b.min_x + x_off, b.max_z + 1),
		Direction::West => (b.min_x - 1, b.min_z + x_off),
		Direction::East => (b.max_x + 1, b.min_z + x_off),
	};
	generate_and_add(builder, random, start, x, b.min_y + y_off, z, o, depth);
}

/// `generateSmallDoorChildLeft`.
fn child_left(builder: &mut Builder, random: &mut impl RandomSource, start: BoundingBox, piece: &Piece, y_off: i32, z_off: i32) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let (x, z, direction) = match o {
		Direction::North | Direction::South => (b.min_x - 1, b.min_z + z_off, Direction::West),
		Direction::West | Direction::East => (b.min_x + z_off, b.min_z - 1, Direction::North),
	};
	generate_and_add(builder, random, start, x, b.min_y + y_off, z, direction, piece.base.gen_depth);
}

/// `generateSmallDoorChildRight`.
fn child_right(builder: &mut Builder, random: &mut impl RandomSource, start: BoundingBox, piece: &Piece, y_off: i32, z_off: i32) {
	let b = piece.base.bounding_box;
	let Some(o) = piece.base.orientation else { return };
	let (x, z, direction) = match o {
		Direction::North | Direction::South => (b.max_x + 1, b.min_z + z_off, Direction::East),
		Direction::West | Direction::East => (b.min_x + z_off, b.max_z + 1, Direction::South),
	};
	generate_and_add(builder, random, start, x, b.min_y + y_off, z, direction, piece.base.gen_depth);
}

/// `addChildren` of a piece.
fn add_children(builder: &mut Builder, random: &mut impl RandomSource, start: BoundingBox, index: usize) {
	let piece = builder.pieces[index].clone();
	let o = piece.base.orientation;
	match piece.kind {
		Kind::StairsDown {
			is_source,
		} => {
			if is_source {
				builder.imposed = Some(Class::FiveCrossing);
			}
			child_forward(builder, random, start, &piece, 1, 1);
		}
		Kind::Straight {
			left_child,
			right_child,
		} => {
			child_forward(builder, random, start, &piece, 1, 1);
			if left_child {
				child_left(builder, random, start, &piece, 1, 2);
			}
			if right_child {
				child_right(builder, random, start, &piece, 1, 2);
			}
		}
		Kind::ChestCorridor {
			..
		}
		| Kind::StraightStairsDown
		| Kind::PrisonHall => child_forward(builder, random, start, &piece, 1, 1),
		Kind::LeftTurn => {
			if o != Some(Direction::North) && o != Some(Direction::East) {
				child_right(builder, random, start, &piece, 1, 1);
			} else {
				child_left(builder, random, start, &piece, 1, 1);
			}
		}
		Kind::RightTurn => {
			if o != Some(Direction::North) && o != Some(Direction::East) {
				child_left(builder, random, start, &piece, 1, 1);
			} else {
				child_right(builder, random, start, &piece, 1, 1);
			}
		}
		Kind::RoomCrossing {
			..
		} => {
			child_forward(builder, random, start, &piece, 4, 1);
			child_left(builder, random, start, &piece, 1, 4);
			child_right(builder, random, start, &piece, 1, 4);
		}
		Kind::FiveCrossing {
			left_low,
			left_high,
			right_low,
			right_high,
		} => {
			let (mut a, mut b) = (3, 5);
			if o == Some(Direction::West) || o == Some(Direction::North) {
				a = 8 - a;
				b = 8 - b;
			}
			child_forward(builder, random, start, &piece, 5, 1);
			if left_low {
				child_left(builder, random, start, &piece, a, 1);
			}
			if left_high {
				child_left(builder, random, start, &piece, b, 7);
			}
			if right_low {
				child_right(builder, random, start, &piece, a, 1);
			}
			if right_high {
				child_right(builder, random, start, &piece, b, 7);
			}
		}
		Kind::PortalRoom {
			..
		} => builder.portal_room = true,
		Kind::Library {
			..
		}
		| Kind::FillerCorridor {
			..
		} => {}
	}
}

/// `StrongholdStructure.generatePieces`: tries with the seeds `seed`, `seed + 1`, ... until the
/// layout has a portal room. `random` is reseeded for each try (`setLargeFeatureSeed`).
pub fn generate(random: &mut crate::worldgen::random::WorldgenRandom, seed: i64, chunk_x: i32, chunk_z: i32, sea_level: i32, min_y: i32) -> Vec<Piece> {
	let mut tries: i64 = 0;
	loop {
		random.set_large_feature_seed(seed.wrapping_add(tries), chunk_x, chunk_z);
		tries += 1;
		let mut builder = Builder::new();
		let direction = Direction::random_horizontal(random);
		let start_box = BoundingBox::oriented(chunk_x * 16 + 2, 64, chunk_z * 16 + 2, direction, 5, 11, 5);
		builder.pieces.push(new_piece(
			0,
			start_box,
			direction,
			Door::Opening,
			Kind::StairsDown {
				is_source: true,
			},
		));
		add_children(&mut builder, random, start_box, 0);
		while !builder.pending.is_empty() {
			let pos = random.next_int_bounded(builder.pending.len() as i32) as usize;
			let index = builder.pending.remove(pos);
			add_children(&mut builder, random, start_box, index);
		}
		// `moveBelowSeaLevel`.
		let mut all = builder.pieces.iter().map(|p| p.base.bounding_box);
		if let Some(mut b) = all.next() {
			for other in all {
				b.encapsulate(&other);
			}
			let max_y = sea_level - 10;
			let mut y = b.y_span() + min_y + 1;
			if y < max_y {
				y += random.next_int_bounded(max_y - y);
			}
			let dy = y - b.max_y;
			for p in &mut builder.pieces {
				p.base.bounding_box = p.base.bounding_box.moved(0, dy, 0);
			}
		}
		if !builder.pieces.is_empty() && builder.portal_room {
			return builder.pieces;
		}
		if tries > 10_000 {
			return Vec::new();
		}
	}
}

/// `SmoothStoneSelector`.
fn smooth_stone<R: RandomSource>(random: &mut R, edge: bool) -> i32 {
	if !edge {
		return CAVE_AIR;
	}
	let selection = random.next_float();
	if selection < 0.2 {
		st("minecraft:cracked_stone_bricks")
	} else if selection < 0.5 {
		st("minecraft:mossy_stone_bricks")
	} else if selection < 0.55 {
		st("minecraft:infested_stone_bricks")
	} else {
		st("minecraft:stone_bricks")
	}
}

impl Piece {
	/// `generateSmallDoor`.
	fn small_door(&self, region: &mut Region, c: &BoundingBox, door: Door, x: i32, y: i32, z: i32) {
		let bricks = st("minecraft:stone_bricks");
		let frame = |region: &mut Region| {
			for (dx, dy) in [(0, 0), (0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (2, 0)] {
				self.place_block(region, bricks, x + dx, y + dy, z, c);
			}
		};
		match door {
			Door::Opening => self.generate_box(region, c, x, y, z, x + 2, y + 2, z, CAVE_AIR, CAVE_AIR, false),
			Door::WoodDoor => {
				frame(region);
				self.place_block(region, st("minecraft:oak_door"), x + 1, y, z, c);
				self.place_block(region, st("minecraft:oak_door[half=upper]"), x + 1, y + 1, z, c);
			}
			Door::Grates => {
				self.place_block(region, CAVE_AIR, x + 1, y, z, c);
				self.place_block(region, CAVE_AIR, x + 1, y + 1, z, c);
				let west = st("minecraft:iron_bars[west=true]");
				let east = st("minecraft:iron_bars[east=true]");
				let both = st("minecraft:iron_bars[east=true,west=true]");
				self.place_block(region, west, x, y, z, c);
				self.place_block(region, west, x, y + 1, z, c);
				self.place_block(region, both, x, y + 2, z, c);
				self.place_block(region, both, x + 1, y + 2, z, c);
				self.place_block(region, both, x + 2, y + 2, z, c);
				self.place_block(region, east, x + 2, y + 1, z, c);
				self.place_block(region, east, x + 2, y, z, c);
			}
			Door::IronDoor => {
				frame(region);
				self.place_block(region, st("minecraft:iron_door"), x + 1, y, z, c);
				self.place_block(region, st("minecraft:iron_door[half=upper]"), x + 1, y + 1, z, c);
				self.place_block(region, st("minecraft:stone_button[facing=north]"), x + 2, y + 1, z + 1, c);
				self.place_block(region, st("minecraft:stone_button[facing=south]"), x + 2, y + 1, z - 1, c);
			}
		}
	}

	/// `generateBox` with the `SmoothStoneSelector`.
	#[allow(clippy::too_many_arguments)]
	fn stone<R: RandomSource>(&self, region: &mut Region, c: &BoundingBox, random: &mut R, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, skip_air: bool) {
		self.generate_box_with(region, c, x0, y0, z0, x1, y1, z1, skip_air, random, &smooth_stone::<R>);
	}

	/// `postProcess`.
	pub fn post_process<R: RandomSource>(&mut self, region: &mut Region, random: &mut R, c: &BoundingBox) {
		let air = CAVE_AIR;
		let bricks = st("minecraft:stone_bricks");
		let slab = st("minecraft:smooth_stone_slab");
		let door = self.entry_door;
		match self.kind.clone() {
			Kind::FillerCorridor {
				steps,
			} => {
				for i in 0..steps {
					for x in 0..=4 {
						self.place_block(region, bricks, x, 0, i, c);
					}
					for y in 1..=3 {
						self.place_block(region, bricks, 0, y, i, c);
						self.place_block(region, air, 1, y, i, c);
						self.place_block(region, air, 2, y, i, c);
						self.place_block(region, air, 3, y, i, c);
						self.place_block(region, bricks, 4, y, i, c);
					}
					for x in 0..=4 {
						self.place_block(region, bricks, x, 4, i, c);
					}
				}
			}
			Kind::StairsDown {
				..
			} => {
				self.stone(region, c, random, 0, 0, 0, 4, 10, 4, true);
				self.small_door(region, c, door, 1, 7, 0);
				self.small_door(region, c, Door::Opening, 1, 1, 4);
				let blocks = [
					(bricks, 2, 6, 1),
					(bricks, 1, 5, 1),
					(slab, 1, 6, 1),
					(bricks, 1, 5, 2),
					(bricks, 1, 4, 3),
					(slab, 1, 5, 3),
					(bricks, 2, 4, 3),
					(bricks, 3, 3, 3),
					(slab, 3, 4, 3),
					(bricks, 3, 3, 2),
					(bricks, 3, 2, 1),
					(slab, 3, 3, 1),
					(bricks, 2, 2, 1),
					(bricks, 1, 1, 1),
					(slab, 1, 2, 1),
					(bricks, 1, 1, 2),
					(slab, 1, 1, 3),
				];
				for (state, x, y, z) in blocks {
					self.place_block(region, state, x, y, z, c);
				}
			}
			Kind::Straight {
				left_child,
				right_child,
			} => {
				self.stone(region, c, random, 0, 0, 0, 4, 4, 6, true);
				self.small_door(region, c, door, 1, 1, 0);
				self.small_door(region, c, Door::Opening, 1, 1, 6);
				let east = st("minecraft:wall_torch[facing=east]");
				let west = st("minecraft:wall_torch[facing=west]");
				self.maybe_generate_block(region, c, random, 0.1, 1, 2, 1, east);
				self.maybe_generate_block(region, c, random, 0.1, 3, 2, 1, west);
				self.maybe_generate_block(region, c, random, 0.1, 1, 2, 5, east);
				self.maybe_generate_block(region, c, random, 0.1, 3, 2, 5, west);
				if left_child {
					self.generate_box(region, c, 0, 1, 2, 0, 3, 4, air, air, false);
				}
				if right_child {
					self.generate_box(region, c, 4, 1, 2, 4, 3, 4, air, air, false);
				}
			}
			Kind::ChestCorridor {
				has_placed_chest,
			} => {
				self.stone(region, c, random, 0, 0, 0, 4, 4, 6, true);
				self.small_door(region, c, door, 1, 1, 0);
				self.small_door(region, c, Door::Opening, 1, 1, 6);
				self.generate_box(region, c, 3, 1, 2, 3, 1, 4, bricks, bricks, false);
				let brick_slab = st("minecraft:stone_brick_slab");
				self.place_block(region, brick_slab, 3, 1, 1, c);
				self.place_block(region, brick_slab, 3, 1, 5, c);
				self.place_block(region, brick_slab, 3, 2, 2, c);
				self.place_block(region, brick_slab, 3, 2, 4, c);
				for z in 2..=4 {
					self.place_block(region, brick_slab, 2, 1, z, c);
				}
				let (wx, wy, wz) = self.base.world_pos(3, 2, 3);
				if !has_placed_chest && c.is_inside(wx, wy, wz) {
					self.kind = Kind::ChestCorridor {
						has_placed_chest: true,
					};
					self.create_chest(region, c, random, 3, 2, 3, "minecraft:chests/stronghold_corridor");
				}
			}
			Kind::StraightStairsDown => {
				self.stone(region, c, random, 0, 0, 0, 4, 10, 7, true);
				self.small_door(region, c, door, 1, 7, 0);
				self.small_door(region, c, Door::Opening, 1, 1, 7);
				let stairs = st("minecraft:cobblestone_stairs[facing=south]");
				for i in 0..6 {
					for x in 1..=3 {
						self.place_block(region, stairs, x, 6 - i, 1 + i, c);
					}
					if i < 5 {
						for x in 1..=3 {
							self.place_block(region, bricks, x, 5 - i, 1 + i, c);
						}
					}
				}
			}
			Kind::LeftTurn | Kind::RightTurn => {
				self.stone(region, c, random, 0, 0, 0, 4, 4, 4, true);
				self.small_door(region, c, door, 1, 1, 0);
				let o = self.base.orientation;
				let other = o != Some(Direction::North) && o != Some(Direction::East);
				let east_side = (self.kind == Kind::LeftTurn) == other;
				if east_side {
					self.generate_box(region, c, 4, 1, 1, 4, 3, 3, air, air, false);
				} else {
					self.generate_box(region, c, 0, 1, 1, 0, 3, 3, air, air, false);
				}
			}
			Kind::RoomCrossing {
				room,
			} => self.room_crossing(region, c, random, room),
			Kind::PrisonHall => self.prison_hall(region, c, random),
			Kind::Library {
				is_tall,
			} => self.library(region, c, random, is_tall),
			Kind::FiveCrossing {
				left_low,
				left_high,
				right_low,
				right_high,
			} => {
				self.stone(region, c, random, 0, 0, 0, 9, 8, 10, true);
				self.small_door(region, c, door, 4, 3, 0);
				if left_low {
					self.generate_box(region, c, 0, 3, 1, 0, 5, 3, air, air, false);
				}
				if right_low {
					self.generate_box(region, c, 9, 3, 1, 9, 5, 3, air, air, false);
				}
				if left_high {
					self.generate_box(region, c, 0, 5, 7, 0, 7, 9, air, air, false);
				}
				if right_high {
					self.generate_box(region, c, 9, 5, 7, 9, 7, 9, air, air, false);
				}
				self.generate_box(region, c, 5, 1, 10, 7, 3, 10, air, air, false);
				self.stone(region, c, random, 1, 2, 1, 8, 2, 6, false);
				self.stone(region, c, random, 4, 1, 5, 4, 4, 9, false);
				self.stone(region, c, random, 8, 1, 5, 8, 4, 9, false);
				self.stone(region, c, random, 1, 4, 7, 3, 4, 9, false);
				self.stone(region, c, random, 1, 3, 5, 3, 3, 6, false);
				self.generate_box(region, c, 1, 3, 4, 3, 3, 4, slab, slab, false);
				self.generate_box(region, c, 1, 4, 6, 3, 4, 6, slab, slab, false);
				self.stone(region, c, random, 5, 1, 7, 7, 1, 8, false);
				self.generate_box(region, c, 5, 1, 9, 7, 1, 9, slab, slab, false);
				self.generate_box(region, c, 5, 2, 7, 7, 2, 7, slab, slab, false);
				self.generate_box(region, c, 4, 5, 7, 4, 5, 9, slab, slab, false);
				self.generate_box(region, c, 8, 5, 7, 8, 5, 9, slab, slab, false);
				let double = with(slab, "type", "double");
				self.generate_box(region, c, 5, 5, 7, 7, 5, 9, double, double, false);
				self.place_block(region, st("minecraft:wall_torch[facing=south]"), 6, 5, 6, c);
			}
			Kind::PortalRoom {
				has_placed_spawner,
			} => {
				if self.portal_room(region, c, random, has_placed_spawner) {
					self.kind = Kind::PortalRoom {
						has_placed_spawner: true,
					};
				}
			}
		}
	}

	fn room_crossing<R: RandomSource>(&self, region: &mut Region, c: &BoundingBox, random: &mut R, room: i32) {
		let air = CAVE_AIR;
		let bricks = st("minecraft:stone_bricks");
		let slab = st("minecraft:smooth_stone_slab");
		self.stone(region, c, random, 0, 0, 0, 10, 6, 10, true);
		self.small_door(region, c, self.entry_door, 4, 1, 0);
		self.generate_box(region, c, 4, 1, 10, 6, 3, 10, air, air, false);
		self.generate_box(region, c, 0, 1, 4, 0, 3, 6, air, air, false);
		self.generate_box(region, c, 10, 1, 4, 10, 3, 6, air, air, false);
		match room {
			0 => {
				self.place_block(region, bricks, 5, 1, 5, c);
				self.place_block(region, bricks, 5, 2, 5, c);
				self.place_block(region, bricks, 5, 3, 5, c);
				self.place_block(region, st("minecraft:wall_torch[facing=west]"), 4, 3, 5, c);
				self.place_block(region, st("minecraft:wall_torch[facing=east]"), 6, 3, 5, c);
				self.place_block(region, st("minecraft:wall_torch[facing=south]"), 5, 3, 4, c);
				self.place_block(region, st("minecraft:wall_torch[facing=north]"), 5, 3, 6, c);
				for (x, z) in [(4, 4), (4, 5), (4, 6), (6, 4), (6, 5), (6, 6), (5, 4), (5, 6)] {
					self.place_block(region, slab, x, 1, z, c);
				}
			}
			1 => {
				for i in 0..5 {
					self.place_block(region, bricks, 3, 1, 3 + i, c);
					self.place_block(region, bricks, 7, 1, 3 + i, c);
					self.place_block(region, bricks, 3 + i, 1, 3, c);
					self.place_block(region, bricks, 3 + i, 1, 7, c);
				}
				self.place_block(region, bricks, 5, 1, 5, c);
				self.place_block(region, bricks, 5, 2, 5, c);
				self.place_block(region, bricks, 5, 3, 5, c);
				self.place_block(region, st("minecraft:water"), 5, 4, 5, c);
			}
			2 => {
				let cobble = st("minecraft:cobblestone");
				for z in 1..=9 {
					self.place_block(region, cobble, 1, 3, z, c);
					self.place_block(region, cobble, 9, 3, z, c);
				}
				for x in 1..=9 {
					self.place_block(region, cobble, x, 3, 1, c);
					self.place_block(region, cobble, x, 3, 9, c);
				}
				for (x, y, z) in [(5, 1, 4), (5, 1, 6), (5, 3, 4), (5, 3, 6), (4, 1, 5), (6, 1, 5), (4, 3, 5), (6, 3, 5)] {
					self.place_block(region, cobble, x, y, z, c);
				}
				for y in 1..=3 {
					self.place_block(region, cobble, 4, y, 4, c);
					self.place_block(region, cobble, 6, y, 4, c);
					self.place_block(region, cobble, 4, y, 6, c);
					self.place_block(region, cobble, 6, y, 6, c);
				}
				self.place_block(region, st("minecraft:wall_torch"), 5, 3, 5, c);
				let planks = st("minecraft:oak_planks");
				for z in 2..=8 {
					self.place_block(region, planks, 2, 3, z, c);
					self.place_block(region, planks, 3, 3, z, c);
					if z <= 3 || z >= 7 {
						self.place_block(region, planks, 4, 3, z, c);
						self.place_block(region, planks, 5, 3, z, c);
						self.place_block(region, planks, 6, 3, z, c);
					}
					self.place_block(region, planks, 7, 3, z, c);
					self.place_block(region, planks, 8, 3, z, c);
				}
				let ladder = st("minecraft:ladder[facing=west]");
				for y in 1..=3 {
					self.place_block(region, ladder, 9, y, 3, c);
				}
				self.create_chest(region, c, random, 3, 4, 8, "minecraft:chests/stronghold_crossing");
			}
			_ => {}
		}
	}

	fn prison_hall<R: RandomSource>(&self, region: &mut Region, c: &BoundingBox, random: &mut R) {
		let air = CAVE_AIR;
		self.stone(region, c, random, 0, 0, 0, 8, 4, 10, true);
		self.small_door(region, c, self.entry_door, 1, 1, 0);
		self.generate_box(region, c, 1, 1, 10, 3, 3, 10, air, air, false);
		self.stone(region, c, random, 4, 1, 1, 4, 3, 1, false);
		self.stone(region, c, random, 4, 1, 3, 4, 3, 3, false);
		self.stone(region, c, random, 4, 1, 7, 4, 3, 7, false);
		self.stone(region, c, random, 4, 1, 9, 4, 3, 9, false);
		let ns = st("minecraft:iron_bars[north=true,south=true]");
		let nse = st("minecraft:iron_bars[north=true,south=true,east=true]");
		let we = st("minecraft:iron_bars[west=true,east=true]");
		for y in 1..=3 {
			self.place_block(region, ns, 4, y, 4, c);
			self.place_block(region, nse, 4, y, 5, c);
			self.place_block(region, ns, 4, y, 6, c);
			self.place_block(region, we, 5, y, 5, c);
			self.place_block(region, we, 6, y, 5, c);
			self.place_block(region, we, 7, y, 5, c);
		}
		self.place_block(region, ns, 4, 3, 2, c);
		self.place_block(region, ns, 4, 3, 8, c);
		let bottom = st("minecraft:iron_door[facing=west]");
		let top = st("minecraft:iron_door[facing=west,half=upper]");
		self.place_block(region, bottom, 4, 1, 2, c);
		self.place_block(region, top, 4, 2, 2, c);
		self.place_block(region, bottom, 4, 1, 8, c);
		self.place_block(region, top, 4, 2, 8, c);
	}

	fn library<R: RandomSource>(&self, region: &mut Region, c: &BoundingBox, random: &mut R, is_tall: bool) {
		let height = if is_tall {
			11
		} else {
			6
		};
		let planks = st("minecraft:oak_planks");
		let shelf = st("minecraft:bookshelf");
		self.stone(region, c, random, 0, 0, 0, 13, height - 1, 14, true);
		self.small_door(region, c, self.entry_door, 4, 1, 0);
		let web = st("minecraft:cobweb");
		self.generate_maybe_box(region, c, random, 0.07, 2, 1, 1, 11, 4, 13, web, web, false, false);
		for d in 1..=13 {
			if (d - 1) % 4 == 0 {
				self.generate_box(region, c, 1, 1, d, 1, 4, d, planks, planks, false);
				self.generate_box(region, c, 12, 1, d, 12, 4, d, planks, planks, false);
				self.place_block(region, st("minecraft:wall_torch[facing=east]"), 2, 3, d, c);
				self.place_block(region, st("minecraft:wall_torch[facing=west]"), 11, 3, d, c);
				if is_tall {
					self.generate_box(region, c, 1, 6, d, 1, 9, d, planks, planks, false);
					self.generate_box(region, c, 12, 6, d, 12, 9, d, planks, planks, false);
				}
			} else {
				self.generate_box(region, c, 1, 1, d, 1, 4, d, shelf, shelf, false);
				self.generate_box(region, c, 12, 1, d, 12, 4, d, shelf, shelf, false);
				if is_tall {
					self.generate_box(region, c, 1, 6, d, 1, 9, d, shelf, shelf, false);
					self.generate_box(region, c, 12, 6, d, 12, 9, d, shelf, shelf, false);
				}
			}
		}
		let mut d = 3;
		while d < 12 {
			self.generate_box(region, c, 3, 1, d, 4, 3, d, shelf, shelf, false);
			self.generate_box(region, c, 6, 1, d, 7, 3, d, shelf, shelf, false);
			self.generate_box(region, c, 9, 1, d, 10, 3, d, shelf, shelf, false);
			d += 2;
		}
		if is_tall {
			self.generate_box(region, c, 1, 5, 1, 3, 5, 13, planks, planks, false);
			self.generate_box(region, c, 10, 5, 1, 12, 5, 13, planks, planks, false);
			self.generate_box(region, c, 4, 5, 1, 9, 5, 2, planks, planks, false);
			self.generate_box(region, c, 4, 5, 12, 9, 5, 13, planks, planks, false);
			self.place_block(region, planks, 9, 5, 11, c);
			self.place_block(region, planks, 8, 5, 11, c);
			self.place_block(region, planks, 9, 5, 10, c);
			let fence = st("minecraft:oak_fence");
			let we = st("minecraft:oak_fence[west=true,east=true]");
			let ns = st("minecraft:oak_fence[north=true,south=true]");
			self.generate_box(region, c, 3, 6, 3, 3, 6, 11, ns, ns, false);
			self.generate_box(region, c, 10, 6, 3, 10, 6, 9, ns, ns, false);
			self.generate_box(region, c, 4, 6, 2, 9, 6, 2, we, we, false);
			self.generate_box(region, c, 4, 6, 12, 7, 6, 12, we, we, false);
			self.place_block(region, st("minecraft:oak_fence[north=true,east=true]"), 3, 6, 2, c);
			self.place_block(region, st("minecraft:oak_fence[south=true,east=true]"), 3, 6, 12, c);
			self.place_block(region, st("minecraft:oak_fence[north=true,west=true]"), 10, 6, 2, c);
			for i in 0..=2 {
				self.place_block(region, st("minecraft:oak_fence[south=true,west=true]"), 8 + i, 6, 12 - i, c);
				if i != 2 {
					self.place_block(region, st("minecraft:oak_fence[north=true,east=true]"), 8 + i, 6, 11 - i, c);
				}
			}
			let ladder = st("minecraft:ladder[facing=south]");
			for y in 1..=7 {
				self.place_block(region, ladder, 10, y, 13, c);
			}
			let e = with(fence, "east", "true");
			let w = with(fence, "west", "true");
			self.place_block(region, e, 6, 9, 7, c);
			self.place_block(region, w, 7, 9, 7, c);
			self.place_block(region, e, 6, 8, 7, c);
			self.place_block(region, w, 7, 8, 7, c);
			let nswe = with(with(ns, "west", "true"), "east", "true");
			self.place_block(region, nswe, 6, 7, 7, c);
			self.place_block(region, nswe, 7, 7, 7, c);
			self.place_block(region, e, 5, 7, 7, c);
			self.place_block(region, w, 8, 7, 7, c);
			self.place_block(region, with(e, "north", "true"), 6, 7, 6, c);
			self.place_block(region, with(e, "south", "true"), 6, 7, 8, c);
			self.place_block(region, with(w, "north", "true"), 7, 7, 6, c);
			self.place_block(region, with(w, "south", "true"), 7, 7, 8, c);
			let torch = st("minecraft:torch");
			for (x, z) in [(5, 7), (8, 7), (6, 6), (6, 8), (7, 6), (7, 8)] {
				self.place_block(region, torch, x, 8, z, c);
			}
		}
		self.create_chest(region, c, random, 3, 3, 5, "minecraft:chests/stronghold_library");
		if is_tall {
			self.place_block(region, CAVE_AIR, 12, 9, 1, c);
			self.create_chest(region, c, random, 12, 8, 1, "minecraft:chests/stronghold_library");
		}
	}

	/// The portal room. The result is true if it placed its spawner.
	fn portal_room<R: RandomSource>(&self, region: &mut Region, c: &BoundingBox, random: &mut R, has_placed_spawner: bool) -> bool {
		self.stone(region, c, random, 0, 0, 0, 10, 7, 15, false);
		self.small_door(region, c, Door::Grates, 4, 1, 0);
		self.stone(region, c, random, 1, 6, 1, 1, 6, 14, false);
		self.stone(region, c, random, 9, 6, 1, 9, 6, 14, false);
		self.stone(region, c, random, 2, 6, 1, 8, 6, 2, false);
		self.stone(region, c, random, 2, 6, 14, 8, 6, 14, false);
		self.stone(region, c, random, 1, 1, 1, 2, 1, 4, false);
		self.stone(region, c, random, 8, 1, 1, 9, 1, 4, false);
		let lava = st("minecraft:lava");
		self.generate_box(region, c, 1, 1, 1, 1, 1, 3, lava, lava, false);
		self.generate_box(region, c, 9, 1, 1, 9, 1, 3, lava, lava, false);
		self.stone(region, c, random, 3, 1, 8, 7, 1, 12, false);
		self.generate_box(region, c, 4, 1, 9, 6, 1, 11, lava, lava, false);
		let ns = st("minecraft:iron_bars[north=true,south=true]");
		let we = st("minecraft:iron_bars[west=true,east=true]");
		let mut z = 3;
		while z < 14 {
			self.generate_box(region, c, 0, 3, z, 0, 4, z, ns, ns, false);
			self.generate_box(region, c, 10, 3, z, 10, 4, z, ns, ns, false);
			z += 2;
		}
		let mut x = 2;
		while x < 9 {
			self.generate_box(region, c, x, 3, 15, x, 4, 15, we, we, false);
			x += 2;
		}
		let stairs = st("minecraft:stone_brick_stairs[facing=north]");
		self.stone(region, c, random, 4, 1, 5, 6, 1, 7, false);
		self.stone(region, c, random, 4, 2, 6, 6, 2, 7, false);
		self.stone(region, c, random, 4, 3, 7, 6, 3, 7, false);
		for x in 4..=6 {
			self.place_block(region, stairs, x, 1, 4, c);
			self.place_block(region, stairs, x, 2, 5, c);
			self.place_block(region, stairs, x, 3, 6, c);
		}
		let mut eyes = [false; 12];
		let mut all = true;
		for eye in &mut eyes {
			*eye = random.next_float() > 0.9;
			all &= *eye;
		}
		let frame = |facing: &'static str, eye: bool| {
			with(
				with(st("minecraft:end_portal_frame"), "facing", facing),
				"eye",
				if eye {
					"true"
				} else {
					"false"
				},
			)
		};
		let frames = [
			("north", 4, 8),
			("north", 5, 8),
			("north", 6, 8),
			("south", 4, 12),
			("south", 5, 12),
			("south", 6, 12),
			("east", 3, 9),
			("east", 3, 10),
			("east", 3, 11),
			("west", 7, 9),
			("west", 7, 10),
			("west", 7, 11),
		];
		for (i, (facing, x, z)) in frames.into_iter().enumerate() {
			self.place_block(region, frame(facing, eyes[i]), x, 3, z, c);
		}
		if all {
			let portal = st("minecraft:end_portal");
			for z in 9..=11 {
				for x in 4..=6 {
					self.place_block(region, portal, x, 3, z, c);
				}
			}
		}
		if !has_placed_spawner {
			let (wx, wy, wz) = self.base.world_pos(5, 3, 6);
			if c.is_inside(wx, wy, wz) {
				region.set_block(wx, wy, wz, st("minecraft:spawner"));
				region.set_spawner_entity(wx, wy, wz, "minecraft:silverfish");
				return true;
			}
		}
		false
	}
}
