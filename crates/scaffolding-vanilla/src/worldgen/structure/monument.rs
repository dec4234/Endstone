//! `OceanMonumentPieces` of vanilla 26.3: the room graph of `MonumentBuilding`, the room fitters,
//! and the blocks of the building and of each room, with the 3 elder guardians. The other
//! guardians come from the mob spawning of the structure, not from the generation.

use super::piece::{PieceBase, PieceOps, st};
use super::{BoundingBox, Direction};
use crate::worldgen::feature::Region;
use crate::worldgen::overworld::SEA_LEVEL;
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{AIR, WATER};
use scaffolding_core::instance::block::block_name;
use std::sync::Arc;

/// `Direction.get3DDataValue` of each direction.
const DOWN: usize = 0;
const UP: usize = 1;
const NORTH: usize = 2;
const SOUTH: usize = 3;
const WEST: usize = 4;
const EAST: usize = 5;

/// The steps of the six directions (`Direction.values()`), and the opposite of each.
const STEPS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
const OPPOSITE: [usize; 6] = [UP, DOWN, SOUTH, NORTH, EAST, WEST];

/// The prismarine, the prismarine bricks, the dark prismarine, and the sea lantern.
fn materials() -> (i32, i32, i32, i32) {
	(
		st("minecraft:prismarine"),
		st("minecraft:prismarine_bricks"),
		st("minecraft:dark_prismarine"),
		st("minecraft:sea_lantern"),
	)
}

/// `getRoomIndex`.
fn room_index(x: i32, y: i32, z: i32) -> i32 {
	y * 25 + z * 5 + x
}

/// `RoomDefinition`. The connections are indices in the room list of the monument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
	pub index: i32,
	pub connections: [Option<usize>; 6],
	pub has_opening: [bool; 6],
	claimed: bool,
	is_source: bool,
	scan_index: i32,
}

impl Room {
	fn new(index: i32) -> Self {
		Self {
			index,
			connections: [None; 6],
			has_opening: [false; 6],
			claimed: false,
			is_source: false,
			scan_index: 0,
		}
	}

	/// `countOpenings`.
	pub fn count_openings(&self) -> i32 {
		self.has_opening.iter().filter(|o| **o).count() as i32
	}

	/// `isSpecial`.
	fn is_special(&self) -> bool {
		self.index >= 75
	}
}

/// The rooms of a monument.
struct Graph {
	rooms: Vec<Room>,
}

impl Graph {
	fn add(&mut self, index: i32) -> usize {
		self.rooms.push(Room::new(index));
		self.rooms.len() - 1
	}

	/// `setConnection`.
	fn connect(&mut self, a: usize, direction: usize, b: usize) {
		self.rooms[a].connections[direction] = Some(b);
		self.rooms[b].connections[OPPOSITE[direction]] = Some(a);
	}

	fn conn(&self, a: usize, direction: usize) -> usize {
		self.rooms[a].connections[direction].unwrap_or(a)
	}

	/// `findSource`.
	fn find_source(&mut self, room: usize, scan_index: i32) -> bool {
		if self.rooms[room].is_source {
			return true;
		}
		self.rooms[room].scan_index = scan_index;
		for i in 0..6 {
			if let Some(next) = self.rooms[room].connections[i]
				&& self.rooms[room].has_opening[i]
				&& self.rooms[next].scan_index != scan_index
				&& self.find_source(next, scan_index)
			{
				return true;
			}
		}
		false
	}
}

/// The kind of a monument piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
	/// `MonumentBuilding` with its rooms.
	Building(Vec<Piece>),
	Entry,
	Simple,
	SimpleTop,
	DoubleY,
	DoubleX,
	DoubleZ,
	DoubleXY,
	DoubleYZ,
	Core,
	Wing,
	Penthouse,
}

/// One monument piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
	pub base: PieceBase,
	pub kind: Kind,
	rooms: Arc<Vec<Room>>,
	room: usize,
	main_design: i32,
}

impl PieceOps for Piece {
	fn base(&self) -> &PieceBase {
		&self.base
	}
}

/// The box of a room piece (`makeBoundingBox(orientation, definition, ...)`), before the move to
/// the building.
fn room_box(orientation: Direction, index: i32, w: i32, h: i32, d: i32) -> BoundingBox {
	let (rx, rz, ry) = (index % 5, index / 5 % 5, index / 25);
	let b = BoundingBox::oriented(0, 0, 0, orientation, w * 8, h * 4, d * 8);
	match orientation {
		Direction::North => b.moved(rx * 8, ry * 4, -(rz + d) * 8 + 1),
		Direction::South => b.moved(rx * 8, ry * 4, rz * 8),
		Direction::West => b.moved(-(rz + d) * 8 + 1, ry * 4, rx * 8),
		Direction::East => b.moved(rz * 8, ry * 4, rx * 8),
	}
}

/// `MonumentBuilding(random, west, north, direction)`.
pub fn generate(random: &mut impl RandomSource, west: i32, north: i32, direction: Direction) -> Piece {
	let base = PieceBase::new(0, BoundingBox::oriented(west, 39, north, direction, 58, 23, 58), Some(direction));
	let mut graph = Graph {
		rooms: Vec::new(),
	};
	// `generateRoomGraph`.
	let mut grid: [Option<usize>; 75] = [None; 75];
	for (y, xs, zs) in [(0, 0..5, 0..4), (1, 0..5, 0..4), (2, 1..4, 0..2)] {
		for x in xs {
			for z in zs.clone() {
				let pos = room_index(x, y, z);
				grid[pos as usize] = Some(graph.add(pos));
			}
		}
	}
	let source = grid[room_index(2, 0, 0) as usize].unwrap_or(0);
	for x in 0..5 {
		for z in 0..5 {
			for y in 0..3 {
				let Some(room) = grid[room_index(x, y, z) as usize] else { continue };
				for (d, (sx, sy, sz)) in STEPS.iter().enumerate() {
					let (nx, ny, nz) = (x + sx, y + sy, z + sz);
					if !(0..5).contains(&nx) || !(0..5).contains(&nz) || !(0..3).contains(&ny) {
						continue;
					}
					let Some(neighbor) = grid[room_index(nx, ny, nz) as usize] else { continue };
					if nz == z {
						graph.connect(room, d, neighbor);
					} else {
						graph.connect(room, OPPOSITE[d], neighbor);
					}
				}
			}
		}
	}
	let roof = graph.add(1003);
	let left_wing = graph.add(1001);
	let right_wing = graph.add(1002);
	let top = grid[room_index(2, 2, 0) as usize].unwrap_or(0);
	let left = grid[room_index(0, 1, 0) as usize].unwrap_or(0);
	let right = grid[room_index(4, 1, 0) as usize].unwrap_or(0);
	graph.connect(top, UP, roof);
	graph.connect(left, SOUTH, left_wing);
	graph.connect(right, SOUTH, right_wing);
	for r in [roof, left_wing, right_wing] {
		graph.rooms[r].claimed = true;
	}
	graph.rooms[source].is_source = true;
	let core = grid[room_index(random.next_int_bounded(4), 0, 2) as usize].unwrap_or(0);
	graph.rooms[core].claimed = true;
	let east = graph.conn(core, EAST);
	let north = graph.conn(core, NORTH);
	let east_north = graph.conn(east, NORTH);
	let core_up = graph.conn(core, UP);
	let east_up = graph.conn(east, UP);
	let north_up = graph.conn(north, UP);
	let east_north_up = graph.conn(east_north, UP);
	for r in [east, north, east_north, core_up, east_up, north_up, east_north_up] {
		graph.rooms[r].claimed = true;
	}
	let mut defs: Vec<usize> = Vec::new();
	for room in grid.iter().flatten() {
		let r = &mut graph.rooms[*room];
		r.has_opening = r.connections.map(|c| c.is_some());
		defs.push(*room);
	}
	let r = &mut graph.rooms[roof];
	r.has_opening = r.connections.map(|c| c.is_some());
	// `Util.shuffle`.
	for i in (2..=defs.len()).rev() {
		let swap = random.next_int_bounded(i as i32) as usize;
		defs.swap(i - 1, swap);
	}
	let mut scan_index = 1;
	for &def in &defs {
		let mut close_count = 0;
		let mut attempt_count = 0;
		while close_count < 2 && attempt_count < 5 {
			attempt_count += 1;
			let f = random.next_int_bounded(6) as usize;
			if !graph.rooms[def].has_opening[f] {
				continue;
			}
			let of = OPPOSITE[f];
			let other = graph.conn(def, f);
			graph.rooms[def].has_opening[f] = false;
			graph.rooms[other].has_opening[of] = false;
			let a = graph.find_source(def, scan_index);
			scan_index += 1;
			let found = a && {
				let b = graph.find_source(other, scan_index);
				scan_index += 1;
				b
			};
			if found {
				close_count += 1;
			} else {
				graph.rooms[def].has_opening[f] = true;
				graph.rooms[other].has_opening[of] = true;
			}
		}
	}
	defs.push(roof);
	defs.push(left_wing);
	defs.push(right_wing);

	graph.rooms[source].claimed = true;
	let mut children: Vec<(Kind, usize, i32, (i32, i32, i32))> = vec![(Kind::Entry, source, 0, (1, 1, 1)), (Kind::Core, core, 0, (2, 2, 2))];
	for &def in &defs {
		if graph.rooms[def].claimed || graph.rooms[def].is_special() {
			continue;
		}
		let room = &graph.rooms[def];
		let open = |r: &Room, d: usize| r.has_opening[d];
		let free = |d: usize| !graph.rooms[graph.conn(def, d)].claimed;
		// The fitters in order: double XY, double YZ, double Z, double X, double Y, simple top,
		// simple.
		if open(room, EAST) && free(EAST) && open(room, UP) && free(UP) && {
			let e = graph.conn(def, EAST);
			open(&graph.rooms[e], UP) && !graph.rooms[graph.conn(e, UP)].claimed
		} {
			let e = graph.conn(def, EAST);
			for r in [def, e, graph.conn(def, UP), graph.conn(e, UP)] {
				graph.rooms[r].claimed = true;
			}
			children.push((Kind::DoubleXY, def, 0, (2, 2, 1)));
		} else if open(room, NORTH) && free(NORTH) && open(room, UP) && free(UP) && {
			let n = graph.conn(def, NORTH);
			open(&graph.rooms[n], UP) && !graph.rooms[graph.conn(n, UP)].claimed
		} {
			let n = graph.conn(def, NORTH);
			for r in [def, n, graph.conn(def, UP), graph.conn(n, UP)] {
				graph.rooms[r].claimed = true;
			}
			children.push((Kind::DoubleYZ, def, 0, (1, 2, 2)));
		} else if open(room, NORTH) && free(NORTH) {
			let n = graph.conn(def, NORTH);
			graph.rooms[def].claimed = true;
			graph.rooms[n].claimed = true;
			children.push((Kind::DoubleZ, def, 0, (1, 1, 2)));
		} else if open(room, EAST) && free(EAST) {
			let e = graph.conn(def, EAST);
			graph.rooms[def].claimed = true;
			graph.rooms[e].claimed = true;
			children.push((Kind::DoubleX, def, 0, (2, 1, 1)));
		} else if open(room, UP) && free(UP) {
			let u = graph.conn(def, UP);
			graph.rooms[def].claimed = true;
			graph.rooms[u].claimed = true;
			children.push((Kind::DoubleY, def, 0, (1, 2, 1)));
		} else if !open(room, WEST) && !open(room, EAST) && !open(room, NORTH) && !open(room, SOUTH) && !open(room, UP) {
			graph.rooms[def].claimed = true;
			children.push((Kind::SimpleTop, def, 0, (1, 1, 1)));
		} else {
			graph.rooms[def].claimed = true;
			let design = random.next_int_bounded(3);
			children.push((Kind::Simple, def, design, (1, 1, 1)));
		}
	}
	let (ox, oy, oz) = base.world_pos(9, 0, 22);
	let rooms = Arc::new(graph.rooms);
	let mut pieces: Vec<Piece> = children
		.into_iter()
		.map(|(kind, room, main_design, (w, h, d))| {
			let b = room_box(direction, rooms[room].index, w, h, d).moved(ox, oy, oz);
			Piece {
				base: PieceBase::new(1, b, Some(direction)),
				kind,
				rooms: rooms.clone(),
				room,
				main_design,
			}
		})
		.collect();
	let left_box = BoundingBox::from_corners(base.world_pos(1, 1, 1), base.world_pos(23, 8, 21));
	let right_box = BoundingBox::from_corners(base.world_pos(34, 1, 1), base.world_pos(56, 8, 21));
	let penthouse = BoundingBox::from_corners(base.world_pos(22, 13, 22), base.world_pos(35, 17, 35));
	let wing_random = random.next_int();
	for (b, value) in [(left_box, wing_random), (right_box, wing_random.wrapping_add(1))] {
		pieces.push(Piece {
			base: PieceBase::new(1, b, Some(direction)),
			kind: Kind::Wing,
			rooms: rooms.clone(),
			room: 0,
			main_design: value & 1,
		});
	}
	pieces.push(Piece {
		base: PieceBase::new(1, penthouse, Some(direction)),
		kind: Kind::Penthouse,
		rooms: rooms.clone(),
		room: 0,
		main_design: 0,
	});
	Piece {
		base,
		kind: Kind::Building(pieces),
		rooms,
		room: 0,
		main_design: 0,
	}
}

impl Piece {
	fn room(&self) -> &Room {
		&self.rooms[self.room]
	}

	fn conn<'a>(&'a self, room: &'a Room, direction: usize) -> &'a Room {
		room.connections[direction].map_or(room, |c| &self.rooms[c])
	}

	/// `postProcess`.
	pub fn post_process<R: RandomSource>(&mut self, region: &mut Region, random: &mut R, cb: &BoundingBox) {
		match self.kind {
			Kind::Building(_) => self.building(region, cb, random),
			Kind::Entry => self.entry_room(region, cb, random),
			Kind::Simple => self.simple_room(region, cb, random),
			Kind::SimpleTop => self.simple_top_room(region, cb, random),
			Kind::DoubleY => self.double_y_room(region, cb, random),
			Kind::DoubleX => self.double_x_room(region, cb, random),
			Kind::DoubleZ => self.double_z_room(region, cb, random),
			Kind::DoubleXY => self.double_xy_room(region, cb, random),
			Kind::DoubleYZ => self.double_yz_room(region, cb, random),
			Kind::Core => self.core_room(region, cb, random),
			Kind::Wing => self.wing_room(region, cb, random),
			Kind::Penthouse => self.penthouse(region, cb, random),
		}
	}

	/// `spawnElder`: an elder guardian at the bottom center of a local block in the chunk box.
	fn spawn_elder(&self, region: &mut Region, cb: &BoundingBox, x: i32, y: i32, z: i32) {
		let (wx, wy, wz) = self.base().world_pos(x, y, z);
		if cb.is_inside(wx, wy, wz) {
			region.add_entity_of("minecraft:elder_guardian", f64::from(wx) + 0.5, f64::from(wy), f64::from(wz) + 0.5, false);
		}
	}

	/// `generateWaterBox`: water below the sea level and air above it, except on ice and water.
	#[allow(clippy::too_many_arguments)]
	fn water_box(&self, region: &mut Region, cb: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					let block = self.get_block(region, x, y, z, cb);
					if matches!(block_name(block), Some("minecraft:ice" | "minecraft:packed_ice" | "minecraft:blue_ice" | "minecraft:water")) {
						continue;
					}
					if self.base.world_y(y) >= SEA_LEVEL && block != WATER {
						self.place_block(region, AIR, x, y, z, cb);
					} else {
						self.place_block(region, WATER, x, y, z, cb);
					}
				}
			}
		}
	}

	/// `generateDefaultFloor`.
	fn default_floor(&self, region: &mut Region, cb: &BoundingBox, x: i32, z: i32, down_opening: bool) {
		let (gray, light, _, _) = materials();
		if down_opening {
			self.generate_box(region, cb, x, 0, z, x + 2, 0, z + 7, gray, gray, false);
			self.generate_box(region, cb, x + 5, 0, z, x + 7, 0, z + 7, gray, gray, false);
			self.generate_box(region, cb, x + 3, 0, z, x + 4, 0, z + 2, gray, gray, false);
			self.generate_box(region, cb, x + 3, 0, z + 5, x + 4, 0, z + 7, gray, gray, false);
			self.generate_box(region, cb, x + 3, 0, z + 2, x + 4, 0, z + 2, light, light, false);
			self.generate_box(region, cb, x + 3, 0, z + 5, x + 4, 0, z + 5, light, light, false);
			self.generate_box(region, cb, x + 2, 0, z + 3, x + 2, 0, z + 4, light, light, false);
			self.generate_box(region, cb, x + 5, 0, z + 3, x + 5, 0, z + 4, light, light, false);
		} else {
			self.generate_box(region, cb, x, 0, z, x + 7, 0, z + 7, gray, gray, false);
		}
	}

	/// `generateBoxOnFillOnly`: the state where the block is water.
	#[allow(clippy::too_many_arguments)]
	fn box_on_fill_only(&self, region: &mut Region, cb: &BoundingBox, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, state: i32) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				for z in z0..=z1 {
					if self.get_block(region, x, y, z, cb) == WATER {
						self.place_block(region, state, x, y, z, cb);
					}
				}
			}
		}
	}

	/// `chunkIntersects`.
	fn chunk_intersects(&self, cb: &BoundingBox, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
		let (wx0, wz0) = (self.base.world_x(x0, z0), self.base.world_z(x0, z0));
		let (wx1, wz1) = (self.base.world_x(x1, z1), self.base.world_z(x1, z1));
		cb.intersects_xz(wx0.min(wx1), wz0.min(wz1), wx0.max(wx1), wz0.max(wz1))
	}

	fn wing(&self, region: &mut Region, cb: &BoundingBox, is_flipped: bool, xoff: i32) {
		let (gray, light, _, _) = materials();
		if self.chunk_intersects(cb, xoff, 0, xoff + 23, 20) {
			self.generate_box(region, cb, xoff, 0, 0, xoff + 24, 0, 20, gray, gray, false);
			self.water_box(region, cb, xoff, 1, 0, xoff + 24, 10, 20);
			for i in 0..4 {
				self.generate_box(region, cb, xoff + i, i + 1, i, xoff + i, i + 1, 20, light, light, false);
				self.generate_box(region, cb, xoff + i + 7, i + 5, i + 7, xoff + i + 7, i + 5, 20, light, light, false);
				self.generate_box(region, cb, xoff + 17 - i, i + 5, i + 7, xoff + 17 - i, i + 5, 20, light, light, false);
				self.generate_box(region, cb, xoff + 24 - i, i + 1, i, xoff + 24 - i, i + 1, 20, light, light, false);
				self.generate_box(region, cb, xoff + i + 1, i + 1, i, xoff + 23 - i, i + 1, i, light, light, false);
				self.generate_box(region, cb, xoff + i + 8, i + 5, i + 7, xoff + 16 - i, i + 5, i + 7, light, light, false);
			}
			self.generate_box(region, cb, xoff + 4, 4, 4, xoff + 6, 4, 20, gray, gray, false);
			self.generate_box(region, cb, xoff + 7, 4, 4, xoff + 17, 4, 6, gray, gray, false);
			self.generate_box(region, cb, xoff + 18, 4, 4, xoff + 20, 4, 20, gray, gray, false);
			self.generate_box(region, cb, xoff + 11, 8, 11, xoff + 13, 8, 20, gray, gray, false);
			self.place_block(region, light, xoff + 12, 9, 12, cb);
			self.place_block(region, light, xoff + 12, 9, 15, cb);
			self.place_block(region, light, xoff + 12, 9, 18, cb);
			let left_pos = xoff
				+ if is_flipped {
					19
				} else {
					5
				};
			let right_pos = xoff
				+ if is_flipped {
					5
				} else {
					19
				};
			for z in (5..=20).rev().step_by(3) {
				self.place_block(region, light, left_pos, 5, z, cb);
			}
			for z in (7..=19).rev().step_by(3) {
				self.place_block(region, light, right_pos, 5, z, cb);
			}
			for i in 0..4 {
				let pos = if is_flipped {
					xoff + 24 - (17 - i * 3)
				} else {
					xoff + 17 - i * 3
				};
				self.place_block(region, light, pos, 5, 5, cb);
			}
			self.place_block(region, light, right_pos, 5, 5, cb);
			self.generate_box(region, cb, xoff + 11, 1, 12, xoff + 13, 7, 12, gray, gray, false);
			self.generate_box(region, cb, xoff + 12, 1, 11, xoff + 12, 7, 13, gray, gray, false);
		}
	}

	fn entrance_archs(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, _, lamp) = materials();
		if self.chunk_intersects(cb, 22, 5, 35, 17) {
			self.water_box(region, cb, 25, 0, 0, 32, 8, 20);
			for i in 0..4 {
				self.generate_box(region, cb, 24, 2, 5 + i * 4, 24, 4, 5 + i * 4, light, light, false);
				self.generate_box(region, cb, 22, 4, 5 + i * 4, 23, 4, 5 + i * 4, light, light, false);
				self.place_block(region, light, 25, 5, 5 + i * 4, cb);
				self.place_block(region, light, 26, 6, 5 + i * 4, cb);
				self.place_block(region, lamp, 26, 5, 5 + i * 4, cb);
				self.generate_box(region, cb, 33, 2, 5 + i * 4, 33, 4, 5 + i * 4, light, light, false);
				self.generate_box(region, cb, 34, 4, 5 + i * 4, 35, 4, 5 + i * 4, light, light, false);
				self.place_block(region, light, 32, 5, 5 + i * 4, cb);
				self.place_block(region, light, 31, 6, 5 + i * 4, cb);
				self.place_block(region, lamp, 31, 5, 5 + i * 4, cb);
				self.generate_box(region, cb, 27, 6, 5 + i * 4, 30, 6, 5 + i * 4, gray, gray, false);
			}
		}
	}

	fn entrance_wall(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, black, _) = materials();
		if self.chunk_intersects(cb, 15, 20, 42, 21) {
			self.generate_box(region, cb, 15, 0, 21, 42, 0, 21, gray, gray, false);
			self.water_box(region, cb, 26, 1, 21, 31, 3, 21);
			self.generate_box(region, cb, 21, 12, 21, 36, 12, 21, gray, gray, false);
			self.generate_box(region, cb, 17, 11, 21, 40, 11, 21, gray, gray, false);
			self.generate_box(region, cb, 16, 10, 21, 41, 10, 21, gray, gray, false);
			self.generate_box(region, cb, 15, 7, 21, 42, 9, 21, gray, gray, false);
			self.generate_box(region, cb, 16, 6, 21, 41, 6, 21, gray, gray, false);
			self.generate_box(region, cb, 17, 5, 21, 40, 5, 21, gray, gray, false);
			self.generate_box(region, cb, 21, 4, 21, 36, 4, 21, gray, gray, false);
			self.generate_box(region, cb, 22, 3, 21, 26, 3, 21, gray, gray, false);
			self.generate_box(region, cb, 31, 3, 21, 35, 3, 21, gray, gray, false);
			self.generate_box(region, cb, 23, 2, 21, 25, 2, 21, gray, gray, false);
			self.generate_box(region, cb, 32, 2, 21, 34, 2, 21, gray, gray, false);
			self.generate_box(region, cb, 28, 4, 20, 29, 4, 21, light, light, false);
			self.place_block(region, light, 27, 3, 21, cb);
			self.place_block(region, light, 30, 3, 21, cb);
			self.place_block(region, light, 26, 2, 21, cb);
			self.place_block(region, light, 31, 2, 21, cb);
			self.place_block(region, light, 25, 1, 21, cb);
			self.place_block(region, light, 32, 1, 21, cb);
			for i in 0..7 {
				self.place_block(region, black, 28 - i, 6 + i, 21, cb);
				self.place_block(region, black, 29 + i, 6 + i, 21, cb);
			}
			for i in 0..4 {
				self.place_block(region, black, 28 - i, 9 + i, 21, cb);
				self.place_block(region, black, 29 + i, 9 + i, 21, cb);
			}
			self.place_block(region, black, 28, 12, 21, cb);
			self.place_block(region, black, 29, 12, 21, cb);
			for i in 0..3 {
				self.place_block(region, black, 22 - i * 2, 8, 21, cb);
				self.place_block(region, black, 22 - i * 2, 9, 21, cb);
				self.place_block(region, black, 35 + i * 2, 8, 21, cb);
				self.place_block(region, black, 35 + i * 2, 9, 21, cb);
			}
			self.water_box(region, cb, 15, 13, 21, 42, 15, 21);
			self.water_box(region, cb, 15, 1, 21, 15, 6, 21);
			self.water_box(region, cb, 16, 1, 21, 16, 5, 21);
			self.water_box(region, cb, 17, 1, 21, 20, 4, 21);
			self.water_box(region, cb, 21, 1, 21, 21, 3, 21);
			self.water_box(region, cb, 22, 1, 21, 22, 2, 21);
			self.water_box(region, cb, 23, 1, 21, 24, 1, 21);
			self.water_box(region, cb, 42, 1, 21, 42, 6, 21);
			self.water_box(region, cb, 41, 1, 21, 41, 5, 21);
			self.water_box(region, cb, 37, 1, 21, 40, 4, 21);
			self.water_box(region, cb, 36, 1, 21, 36, 3, 21);
			self.water_box(region, cb, 33, 1, 21, 34, 1, 21);
			self.water_box(region, cb, 35, 1, 21, 35, 2, 21);
		}
	}

	fn roof_piece(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, _, lamp) = materials();
		if self.chunk_intersects(cb, 21, 21, 36, 36) {
			self.generate_box(region, cb, 21, 0, 22, 36, 0, 36, gray, gray, false);
			self.water_box(region, cb, 21, 1, 22, 36, 23, 36);
			for i in 0..4 {
				self.generate_box(region, cb, 21 + i, 13 + i, 21 + i, 36 - i, 13 + i, 21 + i, light, light, false);
				self.generate_box(region, cb, 21 + i, 13 + i, 36 - i, 36 - i, 13 + i, 36 - i, light, light, false);
				self.generate_box(region, cb, 21 + i, 13 + i, 22 + i, 21 + i, 13 + i, 35 - i, light, light, false);
				self.generate_box(region, cb, 36 - i, 13 + i, 22 + i, 36 - i, 13 + i, 35 - i, light, light, false);
			}
			self.generate_box(region, cb, 25, 16, 25, 32, 16, 32, gray, gray, false);
			self.generate_box(region, cb, 25, 17, 25, 25, 19, 25, light, light, false);
			self.generate_box(region, cb, 32, 17, 25, 32, 19, 25, light, light, false);
			self.generate_box(region, cb, 25, 17, 32, 25, 19, 32, light, light, false);
			self.generate_box(region, cb, 32, 17, 32, 32, 19, 32, light, light, false);
			self.place_block(region, light, 26, 20, 26, cb);
			self.place_block(region, light, 27, 21, 27, cb);
			self.place_block(region, lamp, 27, 20, 27, cb);
			self.place_block(region, light, 26, 20, 31, cb);
			self.place_block(region, light, 27, 21, 30, cb);
			self.place_block(region, lamp, 27, 20, 30, cb);
			self.place_block(region, light, 31, 20, 31, cb);
			self.place_block(region, light, 30, 21, 30, cb);
			self.place_block(region, lamp, 30, 20, 30, cb);
			self.place_block(region, light, 31, 20, 26, cb);
			self.place_block(region, light, 30, 21, 27, cb);
			self.place_block(region, lamp, 30, 20, 27, cb);
			self.generate_box(region, cb, 28, 21, 27, 29, 21, 27, gray, gray, false);
			self.generate_box(region, cb, 27, 21, 28, 27, 21, 29, gray, gray, false);
			self.generate_box(region, cb, 28, 21, 30, 29, 21, 30, gray, gray, false);
			self.generate_box(region, cb, 30, 21, 28, 30, 21, 29, gray, gray, false);
		}
	}

	fn lower_wall(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, _, _) = materials();
		if self.chunk_intersects(cb, 0, 21, 6, 58) {
			self.generate_box(region, cb, 0, 0, 21, 6, 0, 57, gray, gray, false);
			self.water_box(region, cb, 0, 1, 21, 6, 7, 57);
			self.generate_box(region, cb, 4, 4, 21, 6, 4, 53, gray, gray, false);
			for i in 0..4 {
				self.generate_box(region, cb, i, i + 1, 21, i, i + 1, 57 - i, light, light, false);
			}
			for z in (23..53).step_by(3) {
				self.place_block(region, light, 5, 5, z, cb);
			}
			self.place_block(region, light, 5, 5, 52, cb);
			for i in 0..4 {
				self.generate_box(region, cb, i, i + 1, 21, i, i + 1, 57 - i, light, light, false);
			}
			self.generate_box(region, cb, 4, 1, 52, 6, 3, 52, gray, gray, false);
			self.generate_box(region, cb, 5, 1, 51, 5, 3, 53, gray, gray, false);
		}
		if self.chunk_intersects(cb, 51, 21, 58, 58) {
			self.generate_box(region, cb, 51, 0, 21, 57, 0, 57, gray, gray, false);
			self.water_box(region, cb, 51, 1, 21, 57, 7, 57);
			self.generate_box(region, cb, 51, 4, 21, 53, 4, 53, gray, gray, false);
			for i in 0..4 {
				self.generate_box(region, cb, 57 - i, i + 1, 21, 57 - i, i + 1, 57 - i, light, light, false);
			}
			for z in (23..53).step_by(3) {
				self.place_block(region, light, 52, 5, z, cb);
			}
			self.place_block(region, light, 52, 5, 52, cb);
			self.generate_box(region, cb, 51, 1, 52, 53, 3, 52, gray, gray, false);
			self.generate_box(region, cb, 52, 1, 51, 52, 3, 53, gray, gray, false);
		}
		if self.chunk_intersects(cb, 0, 51, 57, 57) {
			self.generate_box(region, cb, 7, 0, 51, 50, 0, 57, gray, gray, false);
			self.water_box(region, cb, 7, 1, 51, 50, 10, 57);
			for i in 0..4 {
				self.generate_box(region, cb, i + 1, i + 1, 57 - i, 56 - i, i + 1, 57 - i, light, light, false);
			}
		}
	}

	fn middle_wall(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, _, _) = materials();
		if self.chunk_intersects(cb, 7, 21, 13, 50) {
			self.generate_box(region, cb, 7, 0, 21, 13, 0, 50, gray, gray, false);
			self.water_box(region, cb, 7, 1, 21, 13, 10, 50);
			self.generate_box(region, cb, 11, 8, 21, 13, 8, 53, gray, gray, false);
			for i in 0..4 {
				self.generate_box(region, cb, i + 7, i + 5, 21, i + 7, i + 5, 54, light, light, false);
			}
			for z in (21..=45).step_by(3) {
				self.place_block(region, light, 12, 9, z, cb);
			}
		}
		if self.chunk_intersects(cb, 44, 21, 50, 54) {
			self.generate_box(region, cb, 44, 0, 21, 50, 0, 50, gray, gray, false);
			self.water_box(region, cb, 44, 1, 21, 50, 10, 50);
			self.generate_box(region, cb, 44, 8, 21, 46, 8, 53, gray, gray, false);
			for i in 0..4 {
				self.generate_box(region, cb, 50 - i, i + 5, 21, 50 - i, i + 5, 54, light, light, false);
			}
			for z in (21..=45).step_by(3) {
				self.place_block(region, light, 45, 9, z, cb);
			}
		}
		if self.chunk_intersects(cb, 8, 44, 49, 54) {
			self.generate_box(region, cb, 14, 0, 44, 43, 0, 50, gray, gray, false);
			self.water_box(region, cb, 14, 1, 44, 43, 10, 50);
			for x in (12..=45).step_by(3) {
				self.place_block(region, light, x, 9, 45, cb);
				self.place_block(region, light, x, 9, 52, cb);
				if x == 12 || x == 18 || x == 24 || x == 33 || x == 39 || x == 45 {
					self.place_block(region, light, x, 9, 47, cb);
					self.place_block(region, light, x, 9, 50, cb);
					self.place_block(region, light, x, 10, 45, cb);
					self.place_block(region, light, x, 10, 46, cb);
					self.place_block(region, light, x, 10, 51, cb);
					self.place_block(region, light, x, 10, 52, cb);
					self.place_block(region, light, x, 11, 47, cb);
					self.place_block(region, light, x, 11, 50, cb);
					self.place_block(region, light, x, 12, 48, cb);
					self.place_block(region, light, x, 12, 49, cb);
				}
			}
			for i in 0..3 {
				self.generate_box(region, cb, 8 + i, 5 + i, 54, 49 - i, 5 + i, 54, gray, gray, false);
			}
			self.generate_box(region, cb, 11, 8, 54, 46, 8, 54, light, light, false);
			self.generate_box(region, cb, 14, 8, 44, 43, 8, 53, gray, gray, false);
		}
	}

	fn upper_wall(&self, region: &mut Region, cb: &BoundingBox) {
		let (gray, light, _, _) = materials();
		if self.chunk_intersects(cb, 14, 21, 20, 43) {
			self.generate_box(region, cb, 14, 0, 21, 20, 0, 43, gray, gray, false);
			self.water_box(region, cb, 14, 1, 22, 20, 14, 43);
			self.generate_box(region, cb, 18, 12, 22, 20, 12, 39, gray, gray, false);
			self.generate_box(region, cb, 18, 12, 21, 20, 12, 21, light, light, false);
			for i in 0..4 {
				self.generate_box(region, cb, i + 14, i + 9, 21, i + 14, i + 9, 43 - i, light, light, false);
			}
			for z in (23..=39).step_by(3) {
				self.place_block(region, light, 19, 13, z, cb);
			}
		}
		if self.chunk_intersects(cb, 37, 21, 43, 43) {
			self.generate_box(region, cb, 37, 0, 21, 43, 0, 43, gray, gray, false);
			self.water_box(region, cb, 37, 1, 22, 43, 14, 43);
			self.generate_box(region, cb, 37, 12, 22, 39, 12, 39, gray, gray, false);
			self.generate_box(region, cb, 37, 12, 21, 39, 12, 21, light, light, false);
			for i in 0..4 {
				self.generate_box(region, cb, 43 - i, i + 9, 21, 43 - i, i + 9, 43 - i, light, light, false);
			}
			for z in (23..=39).step_by(3) {
				self.place_block(region, light, 38, 13, z, cb);
			}
		}
		if self.chunk_intersects(cb, 15, 37, 42, 43) {
			self.generate_box(region, cb, 21, 0, 37, 36, 0, 43, gray, gray, false);
			self.water_box(region, cb, 21, 1, 37, 36, 14, 43);
			self.generate_box(region, cb, 21, 12, 37, 36, 12, 39, gray, gray, false);
			for i in 0..4 {
				self.generate_box(region, cb, 15 + i, i + 9, 43 - i, 42 - i, i + 9, 43 - i, light, light, false);
			}
			for x in (21..=36).step_by(3) {
				self.place_block(region, light, x, 13, 38, cb);
			}
		}
	}

	fn building<R: RandomSource>(&mut self, region: &mut Region, cb: &BoundingBox, random: &mut R) {
		let light = materials().1;
		let water_height = SEA_LEVEL.max(64) - self.base.bounding_box.min_y;
		self.water_box(region, cb, 0, 0, 0, 58, water_height, 58);
		self.wing(region, cb, false, 0);
		self.wing(region, cb, true, 33);
		self.entrance_archs(region, cb);
		self.entrance_wall(region, cb);
		self.roof_piece(region, cb);
		self.lower_wall(region, cb);
		self.middle_wall(region, cb);
		self.upper_wall(region, cb);
		for pillar_x in 0..7 {
			let mut pillar_z = 0;
			while pillar_z < 7 {
				if pillar_z == 0 && pillar_x == 3 {
					pillar_z = 6;
				}
				let (bx, bz) = (pillar_x * 9, pillar_z * 9);
				for w in 0..4 {
					for d in 0..4 {
						self.place_block(region, light, bx + w, 0, bz + d, cb);
						self.fill_column_down(region, light, bx + w, -1, bz + d, cb);
					}
				}
				if pillar_x != 0 && pillar_x != 6 {
					pillar_z += 6;
				} else {
					pillar_z += 1;
				}
			}
		}
		for i in 0..5 {
			self.water_box(region, cb, -1 - i, i * 2, -1 - i, -1 - i, 23, 58 + i);
			self.water_box(region, cb, 58 + i, i * 2, -1 - i, 58 + i, 23, 58 + i);
			self.water_box(region, cb, -i, i * 2, -1 - i, 57 + i, 23, -1 - i);
			self.water_box(region, cb, -i, i * 2, 58 + i, 57 + i, 23, 58 + i);
		}
		if let Kind::Building(children) = &mut self.kind {
			for child in children.iter_mut() {
				if child.base.bounding_box.intersects(cb) {
					child.post_process(region, random, cb);
				}
			}
		}
	}

	fn entry_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (_, light, _, _) = materials();
		self.generate_box(region, cb, 0, 3, 0, 2, 3, 7, light, light, false);
		self.generate_box(region, cb, 5, 3, 0, 7, 3, 7, light, light, false);
		self.generate_box(region, cb, 0, 2, 0, 1, 2, 7, light, light, false);
		self.generate_box(region, cb, 6, 2, 0, 7, 2, 7, light, light, false);
		self.generate_box(region, cb, 0, 1, 0, 0, 1, 7, light, light, false);
		self.generate_box(region, cb, 7, 1, 0, 7, 1, 7, light, light, false);
		self.generate_box(region, cb, 0, 1, 7, 7, 3, 7, light, light, false);
		self.generate_box(region, cb, 1, 1, 0, 2, 3, 0, light, light, false);
		self.generate_box(region, cb, 5, 1, 0, 6, 3, 0, light, light, false);
		if self.room().has_opening[NORTH] {
			self.water_box(region, cb, 3, 1, 7, 4, 2, 7);
		}
		if self.room().has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 3, 1, 2, 4);
		}
		if self.room().has_opening[EAST] {
			self.water_box(region, cb, 6, 1, 3, 7, 2, 4);
		}
	}

	fn simple_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, random: &mut R) {
		let (gray, light, black, lamp) = materials();
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 0, 0, self.room().has_opening[DOWN]);
		}
		if self.room().connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 4, 1, 6, 4, 6, gray);
		}
		let center_pillar = self.main_design != 0 && random.next_bool() && !self.room().has_opening[DOWN] && !self.room().has_opening[UP] && self.room().count_openings() > 1;
		if self.main_design == 0 {
			self.generate_box(region, cb, 0, 1, 0, 2, 1, 2, light, light, false);
			self.generate_box(region, cb, 0, 3, 0, 2, 3, 2, light, light, false);
			self.generate_box(region, cb, 0, 2, 0, 0, 2, 2, gray, gray, false);
			self.generate_box(region, cb, 1, 2, 0, 2, 2, 0, gray, gray, false);
			self.place_block(region, lamp, 1, 2, 1, cb);
			self.generate_box(region, cb, 5, 1, 0, 7, 1, 2, light, light, false);
			self.generate_box(region, cb, 5, 3, 0, 7, 3, 2, light, light, false);
			self.generate_box(region, cb, 7, 2, 0, 7, 2, 2, gray, gray, false);
			self.generate_box(region, cb, 5, 2, 0, 6, 2, 0, gray, gray, false);
			self.place_block(region, lamp, 6, 2, 1, cb);
			self.generate_box(region, cb, 0, 1, 5, 2, 1, 7, light, light, false);
			self.generate_box(region, cb, 0, 3, 5, 2, 3, 7, light, light, false);
			self.generate_box(region, cb, 0, 2, 5, 0, 2, 7, gray, gray, false);
			self.generate_box(region, cb, 1, 2, 7, 2, 2, 7, gray, gray, false);
			self.place_block(region, lamp, 1, 2, 6, cb);
			self.generate_box(region, cb, 5, 1, 5, 7, 1, 7, light, light, false);
			self.generate_box(region, cb, 5, 3, 5, 7, 3, 7, light, light, false);
			self.generate_box(region, cb, 7, 2, 5, 7, 2, 7, gray, gray, false);
			self.generate_box(region, cb, 5, 2, 7, 6, 2, 7, gray, gray, false);
			self.place_block(region, lamp, 6, 2, 6, cb);
			if self.room().has_opening[SOUTH] {
				self.generate_box(region, cb, 3, 3, 0, 4, 3, 0, light, light, false);
			} else {
				self.generate_box(region, cb, 3, 3, 0, 4, 3, 1, light, light, false);
				self.generate_box(region, cb, 3, 2, 0, 4, 2, 0, gray, gray, false);
				self.generate_box(region, cb, 3, 1, 0, 4, 1, 1, light, light, false);
			}
			if self.room().has_opening[NORTH] {
				self.generate_box(region, cb, 3, 3, 7, 4, 3, 7, light, light, false);
			} else {
				self.generate_box(region, cb, 3, 3, 6, 4, 3, 7, light, light, false);
				self.generate_box(region, cb, 3, 2, 7, 4, 2, 7, gray, gray, false);
				self.generate_box(region, cb, 3, 1, 6, 4, 1, 7, light, light, false);
			}
			if self.room().has_opening[WEST] {
				self.generate_box(region, cb, 0, 3, 3, 0, 3, 4, light, light, false);
			} else {
				self.generate_box(region, cb, 0, 3, 3, 1, 3, 4, light, light, false);
				self.generate_box(region, cb, 0, 2, 3, 0, 2, 4, gray, gray, false);
				self.generate_box(region, cb, 0, 1, 3, 1, 1, 4, light, light, false);
			}
			if self.room().has_opening[EAST] {
				self.generate_box(region, cb, 7, 3, 3, 7, 3, 4, light, light, false);
			} else {
				self.generate_box(region, cb, 6, 3, 3, 7, 3, 4, light, light, false);
				self.generate_box(region, cb, 7, 2, 3, 7, 2, 4, gray, gray, false);
				self.generate_box(region, cb, 6, 1, 3, 7, 1, 4, light, light, false);
			}
		} else if self.main_design == 1 {
			self.generate_box(region, cb, 2, 1, 2, 2, 3, 2, light, light, false);
			self.generate_box(region, cb, 2, 1, 5, 2, 3, 5, light, light, false);
			self.generate_box(region, cb, 5, 1, 5, 5, 3, 5, light, light, false);
			self.generate_box(region, cb, 5, 1, 2, 5, 3, 2, light, light, false);
			self.place_block(region, lamp, 2, 2, 2, cb);
			self.place_block(region, lamp, 2, 2, 5, cb);
			self.place_block(region, lamp, 5, 2, 5, cb);
			self.place_block(region, lamp, 5, 2, 2, cb);
			self.generate_box(region, cb, 0, 1, 0, 1, 3, 0, light, light, false);
			self.generate_box(region, cb, 0, 1, 1, 0, 3, 1, light, light, false);
			self.generate_box(region, cb, 0, 1, 7, 1, 3, 7, light, light, false);
			self.generate_box(region, cb, 0, 1, 6, 0, 3, 6, light, light, false);
			self.generate_box(region, cb, 6, 1, 7, 7, 3, 7, light, light, false);
			self.generate_box(region, cb, 7, 1, 6, 7, 3, 6, light, light, false);
			self.generate_box(region, cb, 6, 1, 0, 7, 3, 0, light, light, false);
			self.generate_box(region, cb, 7, 1, 1, 7, 3, 1, light, light, false);
			self.place_block(region, gray, 1, 2, 0, cb);
			self.place_block(region, gray, 0, 2, 1, cb);
			self.place_block(region, gray, 1, 2, 7, cb);
			self.place_block(region, gray, 0, 2, 6, cb);
			self.place_block(region, gray, 6, 2, 7, cb);
			self.place_block(region, gray, 7, 2, 6, cb);
			self.place_block(region, gray, 6, 2, 0, cb);
			self.place_block(region, gray, 7, 2, 1, cb);
			if !self.room().has_opening[SOUTH] {
				self.generate_box(region, cb, 1, 3, 0, 6, 3, 0, light, light, false);
				self.generate_box(region, cb, 1, 2, 0, 6, 2, 0, gray, gray, false);
				self.generate_box(region, cb, 1, 1, 0, 6, 1, 0, light, light, false);
			}
			if !self.room().has_opening[NORTH] {
				self.generate_box(region, cb, 1, 3, 7, 6, 3, 7, light, light, false);
				self.generate_box(region, cb, 1, 2, 7, 6, 2, 7, gray, gray, false);
				self.generate_box(region, cb, 1, 1, 7, 6, 1, 7, light, light, false);
			}
			if !self.room().has_opening[WEST] {
				self.generate_box(region, cb, 0, 3, 1, 0, 3, 6, light, light, false);
				self.generate_box(region, cb, 0, 2, 1, 0, 2, 6, gray, gray, false);
				self.generate_box(region, cb, 0, 1, 1, 0, 1, 6, light, light, false);
			}
			if !self.room().has_opening[EAST] {
				self.generate_box(region, cb, 7, 3, 1, 7, 3, 6, light, light, false);
				self.generate_box(region, cb, 7, 2, 1, 7, 2, 6, gray, gray, false);
				self.generate_box(region, cb, 7, 1, 1, 7, 1, 6, light, light, false);
			}
		} else if self.main_design == 2 {
			self.generate_box(region, cb, 0, 1, 0, 0, 1, 7, light, light, false);
			self.generate_box(region, cb, 7, 1, 0, 7, 1, 7, light, light, false);
			self.generate_box(region, cb, 1, 1, 0, 6, 1, 0, light, light, false);
			self.generate_box(region, cb, 1, 1, 7, 6, 1, 7, light, light, false);
			self.generate_box(region, cb, 0, 2, 0, 0, 2, 7, black, black, false);
			self.generate_box(region, cb, 7, 2, 0, 7, 2, 7, black, black, false);
			self.generate_box(region, cb, 1, 2, 0, 6, 2, 0, black, black, false);
			self.generate_box(region, cb, 1, 2, 7, 6, 2, 7, black, black, false);
			self.generate_box(region, cb, 0, 3, 0, 0, 3, 7, light, light, false);
			self.generate_box(region, cb, 7, 3, 0, 7, 3, 7, light, light, false);
			self.generate_box(region, cb, 1, 3, 0, 6, 3, 0, light, light, false);
			self.generate_box(region, cb, 1, 3, 7, 6, 3, 7, light, light, false);
			self.generate_box(region, cb, 0, 1, 3, 0, 2, 4, black, black, false);
			self.generate_box(region, cb, 7, 1, 3, 7, 2, 4, black, black, false);
			self.generate_box(region, cb, 3, 1, 0, 4, 2, 0, black, black, false);
			self.generate_box(region, cb, 3, 1, 7, 4, 2, 7, black, black, false);
			if self.room().has_opening[SOUTH] {
				self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
			}
			if self.room().has_opening[NORTH] {
				self.water_box(region, cb, 3, 1, 7, 4, 2, 7);
			}
			if self.room().has_opening[WEST] {
				self.water_box(region, cb, 0, 1, 3, 0, 2, 4);
			}
			if self.room().has_opening[EAST] {
				self.water_box(region, cb, 7, 1, 3, 7, 2, 4);
			}
		}
		if center_pillar {
			self.generate_box(region, cb, 3, 1, 3, 4, 1, 4, light, light, false);
			self.generate_box(region, cb, 3, 2, 3, 4, 2, 4, gray, gray, false);
			self.generate_box(region, cb, 3, 3, 3, 4, 3, 4, light, light, false);
		}
	}

	fn simple_top_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, random: &mut R) {
		let (gray, light, black, _) = materials();
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 0, 0, self.room().has_opening[DOWN]);
		}
		if self.room().connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 4, 1, 6, 4, 6, gray);
		}
		for x in 1..=6 {
			for z in 1..=6 {
				if random.next_int_bounded(3) != 0 {
					let y0 = 2 + if random.next_int_bounded(4) == 0 {
						0
					} else {
						1
					};
					let wet_sponge = st("minecraft:wet_sponge");
					self.generate_box(region, cb, x, y0, z, x, 3, z, wet_sponge, wet_sponge, false);
				}
			}
		}
		self.generate_box(region, cb, 0, 1, 0, 0, 1, 7, light, light, false);
		self.generate_box(region, cb, 7, 1, 0, 7, 1, 7, light, light, false);
		self.generate_box(region, cb, 1, 1, 0, 6, 1, 0, light, light, false);
		self.generate_box(region, cb, 1, 1, 7, 6, 1, 7, light, light, false);
		self.generate_box(region, cb, 0, 2, 0, 0, 2, 7, black, black, false);
		self.generate_box(region, cb, 7, 2, 0, 7, 2, 7, black, black, false);
		self.generate_box(region, cb, 1, 2, 0, 6, 2, 0, black, black, false);
		self.generate_box(region, cb, 1, 2, 7, 6, 2, 7, black, black, false);
		self.generate_box(region, cb, 0, 3, 0, 0, 3, 7, light, light, false);
		self.generate_box(region, cb, 7, 3, 0, 7, 3, 7, light, light, false);
		self.generate_box(region, cb, 1, 3, 0, 6, 3, 0, light, light, false);
		self.generate_box(region, cb, 1, 3, 7, 6, 3, 7, light, light, false);
		self.generate_box(region, cb, 0, 1, 3, 0, 2, 4, black, black, false);
		self.generate_box(region, cb, 7, 1, 3, 7, 2, 4, black, black, false);
		self.generate_box(region, cb, 3, 1, 0, 4, 2, 0, black, black, false);
		self.generate_box(region, cb, 3, 1, 7, 4, 2, 7, black, black, false);
		if self.room().has_opening[SOUTH] {
			self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
		}
	}

	fn double_y_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, _, _) = materials();
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 0, 0, self.room().has_opening[DOWN]);
		}
		let above = self.conn(self.room(), UP);
		if above.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 8, 1, 6, 8, 6, gray);
		}
		self.generate_box(region, cb, 0, 4, 0, 0, 4, 7, light, light, false);
		self.generate_box(region, cb, 7, 4, 0, 7, 4, 7, light, light, false);
		self.generate_box(region, cb, 1, 4, 0, 6, 4, 0, light, light, false);
		self.generate_box(region, cb, 1, 4, 7, 6, 4, 7, light, light, false);
		self.generate_box(region, cb, 2, 4, 1, 2, 4, 2, light, light, false);
		self.generate_box(region, cb, 1, 4, 2, 1, 4, 2, light, light, false);
		self.generate_box(region, cb, 5, 4, 1, 5, 4, 2, light, light, false);
		self.generate_box(region, cb, 6, 4, 2, 6, 4, 2, light, light, false);
		self.generate_box(region, cb, 2, 4, 5, 2, 4, 6, light, light, false);
		self.generate_box(region, cb, 1, 4, 5, 1, 4, 5, light, light, false);
		self.generate_box(region, cb, 5, 4, 5, 5, 4, 6, light, light, false);
		self.generate_box(region, cb, 6, 4, 5, 6, 4, 5, light, light, false);
		let mut definition = self.room();
		for y in (1..=5).step_by(4) {
			let mut z = 0;
			if definition.has_opening[SOUTH] {
				self.generate_box(region, cb, 2, y, z, 2, y + 2, z, light, light, false);
				self.generate_box(region, cb, 5, y, z, 5, y + 2, z, light, light, false);
				self.generate_box(region, cb, 3, y + 2, z, 4, y + 2, z, light, light, false);
			} else {
				self.generate_box(region, cb, 0, y, z, 7, y + 2, z, light, light, false);
				self.generate_box(region, cb, 0, y + 1, z, 7, y + 1, z, gray, gray, false);
			}
			z = 7;
			if definition.has_opening[NORTH] {
				self.generate_box(region, cb, 2, y, z, 2, y + 2, z, light, light, false);
				self.generate_box(region, cb, 5, y, z, 5, y + 2, z, light, light, false);
				self.generate_box(region, cb, 3, y + 2, z, 4, y + 2, z, light, light, false);
			} else {
				self.generate_box(region, cb, 0, y, z, 7, y + 2, z, light, light, false);
				self.generate_box(region, cb, 0, y + 1, z, 7, y + 1, z, gray, gray, false);
			}
			let mut x = 0;
			if definition.has_opening[WEST] {
				self.generate_box(region, cb, x, y, 2, x, y + 2, 2, light, light, false);
				self.generate_box(region, cb, x, y, 5, x, y + 2, 5, light, light, false);
				self.generate_box(region, cb, x, y + 2, 3, x, y + 2, 4, light, light, false);
			} else {
				self.generate_box(region, cb, x, y, 0, x, y + 2, 7, light, light, false);
				self.generate_box(region, cb, x, y + 1, 0, x, y + 1, 7, gray, gray, false);
			}
			x = 7;
			if definition.has_opening[EAST] {
				self.generate_box(region, cb, x, y, 2, x, y + 2, 2, light, light, false);
				self.generate_box(region, cb, x, y, 5, x, y + 2, 5, light, light, false);
				self.generate_box(region, cb, x, y + 2, 3, x, y + 2, 4, light, light, false);
			} else {
				self.generate_box(region, cb, x, y, 0, x, y + 2, 7, light, light, false);
				self.generate_box(region, cb, x, y + 1, 0, x, y + 1, 7, gray, gray, false);
			}
			definition = above;
		}
	}

	fn double_x_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, _, lamp) = materials();
		let east = self.conn(self.room(), EAST);
		let west = self.room();
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 8, 0, east.has_opening[DOWN]);
			self.default_floor(region, cb, 0, 0, west.has_opening[DOWN]);
		}
		if west.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 4, 1, 7, 4, 6, gray);
		}
		if east.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 8, 4, 1, 14, 4, 6, gray);
		}
		self.generate_box(region, cb, 0, 3, 0, 0, 3, 7, light, light, false);
		self.generate_box(region, cb, 15, 3, 0, 15, 3, 7, light, light, false);
		self.generate_box(region, cb, 1, 3, 0, 15, 3, 0, light, light, false);
		self.generate_box(region, cb, 1, 3, 7, 14, 3, 7, light, light, false);
		self.generate_box(region, cb, 0, 2, 0, 0, 2, 7, gray, gray, false);
		self.generate_box(region, cb, 15, 2, 0, 15, 2, 7, gray, gray, false);
		self.generate_box(region, cb, 1, 2, 0, 15, 2, 0, gray, gray, false);
		self.generate_box(region, cb, 1, 2, 7, 14, 2, 7, gray, gray, false);
		self.generate_box(region, cb, 0, 1, 0, 0, 1, 7, light, light, false);
		self.generate_box(region, cb, 15, 1, 0, 15, 1, 7, light, light, false);
		self.generate_box(region, cb, 1, 1, 0, 15, 1, 0, light, light, false);
		self.generate_box(region, cb, 1, 1, 7, 14, 1, 7, light, light, false);
		self.generate_box(region, cb, 5, 1, 0, 10, 1, 4, light, light, false);
		self.generate_box(region, cb, 6, 2, 0, 9, 2, 3, gray, gray, false);
		self.generate_box(region, cb, 5, 3, 0, 10, 3, 4, light, light, false);
		self.place_block(region, lamp, 6, 2, 3, cb);
		self.place_block(region, lamp, 9, 2, 3, cb);
		if west.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
		}
		if west.has_opening[NORTH] {
			self.water_box(region, cb, 3, 1, 7, 4, 2, 7);
		}
		if west.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 3, 0, 2, 4);
		}
		if east.has_opening[SOUTH] {
			self.water_box(region, cb, 11, 1, 0, 12, 2, 0);
		}
		if east.has_opening[NORTH] {
			self.water_box(region, cb, 11, 1, 7, 12, 2, 7);
		}
		if east.has_opening[EAST] {
			self.water_box(region, cb, 15, 1, 3, 15, 2, 4);
		}
	}

	fn double_z_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, _, lamp) = materials();
		let north = self.conn(self.room(), NORTH);
		let south = self.room();
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 0, 8, north.has_opening[DOWN]);
			self.default_floor(region, cb, 0, 0, south.has_opening[DOWN]);
		}
		if south.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 4, 1, 6, 4, 7, gray);
		}
		if north.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 4, 8, 6, 4, 14, gray);
		}
		self.generate_box(region, cb, 0, 3, 0, 0, 3, 15, light, light, false);
		self.generate_box(region, cb, 7, 3, 0, 7, 3, 15, light, light, false);
		self.generate_box(region, cb, 1, 3, 0, 7, 3, 0, light, light, false);
		self.generate_box(region, cb, 1, 3, 15, 6, 3, 15, light, light, false);
		self.generate_box(region, cb, 0, 2, 0, 0, 2, 15, gray, gray, false);
		self.generate_box(region, cb, 7, 2, 0, 7, 2, 15, gray, gray, false);
		self.generate_box(region, cb, 1, 2, 0, 7, 2, 0, gray, gray, false);
		self.generate_box(region, cb, 1, 2, 15, 6, 2, 15, gray, gray, false);
		self.generate_box(region, cb, 0, 1, 0, 0, 1, 15, light, light, false);
		self.generate_box(region, cb, 7, 1, 0, 7, 1, 15, light, light, false);
		self.generate_box(region, cb, 1, 1, 0, 7, 1, 0, light, light, false);
		self.generate_box(region, cb, 1, 1, 15, 6, 1, 15, light, light, false);
		self.generate_box(region, cb, 1, 1, 1, 1, 1, 2, light, light, false);
		self.generate_box(region, cb, 6, 1, 1, 6, 1, 2, light, light, false);
		self.generate_box(region, cb, 1, 3, 1, 1, 3, 2, light, light, false);
		self.generate_box(region, cb, 6, 3, 1, 6, 3, 2, light, light, false);
		self.generate_box(region, cb, 1, 1, 13, 1, 1, 14, light, light, false);
		self.generate_box(region, cb, 6, 1, 13, 6, 1, 14, light, light, false);
		self.generate_box(region, cb, 1, 3, 13, 1, 3, 14, light, light, false);
		self.generate_box(region, cb, 6, 3, 13, 6, 3, 14, light, light, false);
		self.generate_box(region, cb, 2, 1, 6, 2, 3, 6, light, light, false);
		self.generate_box(region, cb, 5, 1, 6, 5, 3, 6, light, light, false);
		self.generate_box(region, cb, 2, 1, 9, 2, 3, 9, light, light, false);
		self.generate_box(region, cb, 5, 1, 9, 5, 3, 9, light, light, false);
		self.generate_box(region, cb, 3, 2, 6, 4, 2, 6, light, light, false);
		self.generate_box(region, cb, 3, 2, 9, 4, 2, 9, light, light, false);
		self.generate_box(region, cb, 2, 2, 7, 2, 2, 8, light, light, false);
		self.generate_box(region, cb, 5, 2, 7, 5, 2, 8, light, light, false);
		self.place_block(region, lamp, 2, 2, 5, cb);
		self.place_block(region, lamp, 5, 2, 5, cb);
		self.place_block(region, lamp, 2, 2, 10, cb);
		self.place_block(region, lamp, 5, 2, 10, cb);
		self.place_block(region, light, 2, 3, 5, cb);
		self.place_block(region, light, 5, 3, 5, cb);
		self.place_block(region, light, 2, 3, 10, cb);
		self.place_block(region, light, 5, 3, 10, cb);
		if south.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
		}
		if south.has_opening[EAST] {
			self.water_box(region, cb, 7, 1, 3, 7, 2, 4);
		}
		if south.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 3, 0, 2, 4);
		}
		if north.has_opening[NORTH] {
			self.water_box(region, cb, 3, 1, 15, 4, 2, 15);
		}
		if north.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 11, 0, 2, 12);
		}
		if north.has_opening[EAST] {
			self.water_box(region, cb, 7, 1, 11, 7, 2, 12);
		}
	}

	fn double_xy_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, _, lamp) = materials();
		let east = self.conn(self.room(), EAST);
		let west = self.room();
		let west_up = self.conn(west, UP);
		let east_up = self.conn(east, UP);
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 8, 0, east.has_opening[DOWN]);
			self.default_floor(region, cb, 0, 0, west.has_opening[DOWN]);
		}
		if west_up.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 8, 1, 7, 8, 6, gray);
		}
		if east_up.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 8, 8, 1, 14, 8, 6, gray);
		}
		for y in 1..=7 {
			let mut block = light;
			if y == 2 || y == 6 {
				block = gray;
			}
			self.generate_box(region, cb, 0, y, 0, 0, y, 7, block, block, false);
			self.generate_box(region, cb, 15, y, 0, 15, y, 7, block, block, false);
			self.generate_box(region, cb, 1, y, 0, 15, y, 0, block, block, false);
			self.generate_box(region, cb, 1, y, 7, 14, y, 7, block, block, false);
		}
		self.generate_box(region, cb, 2, 1, 3, 2, 7, 4, light, light, false);
		self.generate_box(region, cb, 3, 1, 2, 4, 7, 2, light, light, false);
		self.generate_box(region, cb, 3, 1, 5, 4, 7, 5, light, light, false);
		self.generate_box(region, cb, 13, 1, 3, 13, 7, 4, light, light, false);
		self.generate_box(region, cb, 11, 1, 2, 12, 7, 2, light, light, false);
		self.generate_box(region, cb, 11, 1, 5, 12, 7, 5, light, light, false);
		self.generate_box(region, cb, 5, 1, 3, 5, 3, 4, light, light, false);
		self.generate_box(region, cb, 10, 1, 3, 10, 3, 4, light, light, false);
		self.generate_box(region, cb, 5, 7, 2, 10, 7, 5, light, light, false);
		self.generate_box(region, cb, 5, 5, 2, 5, 7, 2, light, light, false);
		self.generate_box(region, cb, 10, 5, 2, 10, 7, 2, light, light, false);
		self.generate_box(region, cb, 5, 5, 5, 5, 7, 5, light, light, false);
		self.generate_box(region, cb, 10, 5, 5, 10, 7, 5, light, light, false);
		self.place_block(region, light, 6, 6, 2, cb);
		self.place_block(region, light, 9, 6, 2, cb);
		self.place_block(region, light, 6, 6, 5, cb);
		self.place_block(region, light, 9, 6, 5, cb);
		self.generate_box(region, cb, 5, 4, 3, 6, 4, 4, light, light, false);
		self.generate_box(region, cb, 9, 4, 3, 10, 4, 4, light, light, false);
		self.place_block(region, lamp, 5, 4, 2, cb);
		self.place_block(region, lamp, 5, 4, 5, cb);
		self.place_block(region, lamp, 10, 4, 2, cb);
		self.place_block(region, lamp, 10, 4, 5, cb);
		if west.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
		}
		if west.has_opening[NORTH] {
			self.water_box(region, cb, 3, 1, 7, 4, 2, 7);
		}
		if west.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 3, 0, 2, 4);
		}
		if east.has_opening[SOUTH] {
			self.water_box(region, cb, 11, 1, 0, 12, 2, 0);
		}
		if east.has_opening[NORTH] {
			self.water_box(region, cb, 11, 1, 7, 12, 2, 7);
		}
		if east.has_opening[EAST] {
			self.water_box(region, cb, 15, 1, 3, 15, 2, 4);
		}
		if west_up.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 5, 0, 4, 6, 0);
		}
		if west_up.has_opening[NORTH] {
			self.water_box(region, cb, 3, 5, 7, 4, 6, 7);
		}
		if west_up.has_opening[WEST] {
			self.water_box(region, cb, 0, 5, 3, 0, 6, 4);
		}
		if east_up.has_opening[SOUTH] {
			self.water_box(region, cb, 11, 5, 0, 12, 6, 0);
		}
		if east_up.has_opening[NORTH] {
			self.water_box(region, cb, 11, 5, 7, 12, 6, 7);
		}
		if east_up.has_opening[EAST] {
			self.water_box(region, cb, 15, 5, 3, 15, 6, 4);
		}
	}

	fn double_yz_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, black, lamp) = materials();
		let north = self.conn(self.room(), NORTH);
		let south = self.room();
		let north_up = self.conn(north, UP);
		let south_up = self.conn(south, UP);
		if self.room().index / 25 > 0 {
			self.default_floor(region, cb, 0, 8, north.has_opening[DOWN]);
			self.default_floor(region, cb, 0, 0, south.has_opening[DOWN]);
		}
		if south_up.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 8, 1, 6, 8, 7, gray);
		}
		if north_up.connections[UP].is_none() {
			self.box_on_fill_only(region, cb, 1, 8, 8, 6, 8, 14, gray);
		}
		for y in 1..=7 {
			let mut block = light;
			if y == 2 || y == 6 {
				block = gray;
			}
			self.generate_box(region, cb, 0, y, 0, 0, y, 15, block, block, false);
			self.generate_box(region, cb, 7, y, 0, 7, y, 15, block, block, false);
			self.generate_box(region, cb, 1, y, 0, 6, y, 0, block, block, false);
			self.generate_box(region, cb, 1, y, 15, 6, y, 15, block, block, false);
		}
		for y in 1..=7 {
			let mut block = black;
			if y == 2 || y == 6 {
				block = lamp;
			}
			self.generate_box(region, cb, 3, y, 7, 4, y, 8, block, block, false);
		}
		if south.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 1, 0, 4, 2, 0);
		}
		if south.has_opening[EAST] {
			self.water_box(region, cb, 7, 1, 3, 7, 2, 4);
		}
		if south.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 3, 0, 2, 4);
		}
		if north.has_opening[NORTH] {
			self.water_box(region, cb, 3, 1, 15, 4, 2, 15);
		}
		if north.has_opening[WEST] {
			self.water_box(region, cb, 0, 1, 11, 0, 2, 12);
		}
		if north.has_opening[EAST] {
			self.water_box(region, cb, 7, 1, 11, 7, 2, 12);
		}
		if south_up.has_opening[SOUTH] {
			self.water_box(region, cb, 3, 5, 0, 4, 6, 0);
		}
		if south_up.has_opening[EAST] {
			self.water_box(region, cb, 7, 5, 3, 7, 6, 4);
			self.generate_box(region, cb, 5, 4, 2, 6, 4, 5, light, light, false);
			self.generate_box(region, cb, 6, 1, 2, 6, 3, 2, light, light, false);
			self.generate_box(region, cb, 6, 1, 5, 6, 3, 5, light, light, false);
		}
		if south_up.has_opening[WEST] {
			self.water_box(region, cb, 0, 5, 3, 0, 6, 4);
			self.generate_box(region, cb, 1, 4, 2, 2, 4, 5, light, light, false);
			self.generate_box(region, cb, 1, 1, 2, 1, 3, 2, light, light, false);
			self.generate_box(region, cb, 1, 1, 5, 1, 3, 5, light, light, false);
		}
		if north_up.has_opening[NORTH] {
			self.water_box(region, cb, 3, 5, 15, 4, 6, 15);
		}
		if north_up.has_opening[WEST] {
			self.water_box(region, cb, 0, 5, 11, 0, 6, 12);
			self.generate_box(region, cb, 1, 4, 10, 2, 4, 13, light, light, false);
			self.generate_box(region, cb, 1, 1, 10, 1, 3, 10, light, light, false);
			self.generate_box(region, cb, 1, 1, 13, 1, 3, 13, light, light, false);
		}
		if north_up.has_opening[EAST] {
			self.water_box(region, cb, 7, 5, 11, 7, 6, 12);
			self.generate_box(region, cb, 5, 4, 10, 6, 4, 13, light, light, false);
			self.generate_box(region, cb, 6, 1, 10, 6, 3, 10, light, light, false);
			self.generate_box(region, cb, 6, 1, 13, 6, 3, 13, light, light, false);
		}
	}

	fn core_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, black, lamp) = materials();
		self.box_on_fill_only(region, cb, 1, 8, 0, 14, 8, 14, gray);
		let mut block = light;
		self.generate_box(region, cb, 0, 7, 0, 0, 7, 15, block, block, false);
		self.generate_box(region, cb, 15, 7, 0, 15, 7, 15, block, block, false);
		self.generate_box(region, cb, 1, 7, 0, 15, 7, 0, block, block, false);
		self.generate_box(region, cb, 1, 7, 15, 14, 7, 15, block, block, false);
		for y in 1..=6 {
			block = light;
			if y == 2 || y == 6 {
				block = gray;
			}
			for x in (0..=15).step_by(15) {
				self.generate_box(region, cb, x, y, 0, x, y, 1, block, block, false);
				self.generate_box(region, cb, x, y, 6, x, y, 9, block, block, false);
				self.generate_box(region, cb, x, y, 14, x, y, 15, block, block, false);
			}
			self.generate_box(region, cb, 1, y, 0, 1, y, 0, block, block, false);
			self.generate_box(region, cb, 6, y, 0, 9, y, 0, block, block, false);
			self.generate_box(region, cb, 14, y, 0, 14, y, 0, block, block, false);
			self.generate_box(region, cb, 1, y, 15, 14, y, 15, block, block, false);
		}
		self.generate_box(region, cb, 6, 3, 6, 9, 6, 9, black, black, false);
		self.generate_box(region, cb, 7, 4, 7, 8, 5, 8, st("minecraft:gold_block"), st("minecraft:gold_block"), false);
		for y in (3..=6).step_by(3) {
			for x in (6..=9).step_by(3) {
				self.place_block(region, lamp, x, y, 6, cb);
				self.place_block(region, lamp, x, y, 9, cb);
			}
		}
		self.generate_box(region, cb, 5, 1, 6, 5, 2, 6, light, light, false);
		self.generate_box(region, cb, 5, 1, 9, 5, 2, 9, light, light, false);
		self.generate_box(region, cb, 10, 1, 6, 10, 2, 6, light, light, false);
		self.generate_box(region, cb, 10, 1, 9, 10, 2, 9, light, light, false);
		self.generate_box(region, cb, 6, 1, 5, 6, 2, 5, light, light, false);
		self.generate_box(region, cb, 9, 1, 5, 9, 2, 5, light, light, false);
		self.generate_box(region, cb, 6, 1, 10, 6, 2, 10, light, light, false);
		self.generate_box(region, cb, 9, 1, 10, 9, 2, 10, light, light, false);
		self.generate_box(region, cb, 5, 2, 5, 5, 6, 5, light, light, false);
		self.generate_box(region, cb, 5, 2, 10, 5, 6, 10, light, light, false);
		self.generate_box(region, cb, 10, 2, 5, 10, 6, 5, light, light, false);
		self.generate_box(region, cb, 10, 2, 10, 10, 6, 10, light, light, false);
		self.generate_box(region, cb, 5, 7, 1, 5, 7, 6, light, light, false);
		self.generate_box(region, cb, 10, 7, 1, 10, 7, 6, light, light, false);
		self.generate_box(region, cb, 5, 7, 9, 5, 7, 14, light, light, false);
		self.generate_box(region, cb, 10, 7, 9, 10, 7, 14, light, light, false);
		self.generate_box(region, cb, 1, 7, 5, 6, 7, 5, light, light, false);
		self.generate_box(region, cb, 1, 7, 10, 6, 7, 10, light, light, false);
		self.generate_box(region, cb, 9, 7, 5, 14, 7, 5, light, light, false);
		self.generate_box(region, cb, 9, 7, 10, 14, 7, 10, light, light, false);
		self.generate_box(region, cb, 2, 1, 2, 2, 1, 3, light, light, false);
		self.generate_box(region, cb, 3, 1, 2, 3, 1, 2, light, light, false);
		self.generate_box(region, cb, 13, 1, 2, 13, 1, 3, light, light, false);
		self.generate_box(region, cb, 12, 1, 2, 12, 1, 2, light, light, false);
		self.generate_box(region, cb, 2, 1, 12, 2, 1, 13, light, light, false);
		self.generate_box(region, cb, 3, 1, 13, 3, 1, 13, light, light, false);
		self.generate_box(region, cb, 13, 1, 12, 13, 1, 13, light, light, false);
		self.generate_box(region, cb, 12, 1, 13, 12, 1, 13, light, light, false);
	}

	fn wing_room<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (_, light, black, lamp) = materials();
		if self.main_design == 0 {
			for i in 0..4 {
				self.generate_box(region, cb, 10 - i, 3 - i, 20 - i, 12 + i, 3 - i, 20, light, light, false);
			}
			self.generate_box(region, cb, 7, 0, 6, 15, 0, 16, light, light, false);
			self.generate_box(region, cb, 6, 0, 6, 6, 3, 20, light, light, false);
			self.generate_box(region, cb, 16, 0, 6, 16, 3, 20, light, light, false);
			self.generate_box(region, cb, 7, 1, 7, 7, 1, 20, light, light, false);
			self.generate_box(region, cb, 15, 1, 7, 15, 1, 20, light, light, false);
			self.generate_box(region, cb, 7, 1, 6, 9, 3, 6, light, light, false);
			self.generate_box(region, cb, 13, 1, 6, 15, 3, 6, light, light, false);
			self.generate_box(region, cb, 8, 1, 7, 9, 1, 7, light, light, false);
			self.generate_box(region, cb, 13, 1, 7, 14, 1, 7, light, light, false);
			self.generate_box(region, cb, 9, 0, 5, 13, 0, 5, light, light, false);
			self.generate_box(region, cb, 10, 0, 7, 12, 0, 7, black, black, false);
			self.generate_box(region, cb, 8, 0, 10, 8, 0, 12, black, black, false);
			self.generate_box(region, cb, 14, 0, 10, 14, 0, 12, black, black, false);
			for z in (7..=18).rev().step_by(3) {
				self.place_block(region, lamp, 6, 3, z, cb);
				self.place_block(region, lamp, 16, 3, z, cb);
			}
			self.place_block(region, lamp, 10, 0, 10, cb);
			self.place_block(region, lamp, 12, 0, 10, cb);
			self.place_block(region, lamp, 10, 0, 12, cb);
			self.place_block(region, lamp, 12, 0, 12, cb);
			self.place_block(region, lamp, 8, 3, 6, cb);
			self.place_block(region, lamp, 14, 3, 6, cb);
			self.place_block(region, light, 4, 2, 4, cb);
			self.place_block(region, lamp, 4, 1, 4, cb);
			self.place_block(region, light, 4, 0, 4, cb);
			self.place_block(region, light, 18, 2, 4, cb);
			self.place_block(region, lamp, 18, 1, 4, cb);
			self.place_block(region, light, 18, 0, 4, cb);
			self.place_block(region, light, 4, 2, 18, cb);
			self.place_block(region, lamp, 4, 1, 18, cb);
			self.place_block(region, light, 4, 0, 18, cb);
			self.place_block(region, light, 18, 2, 18, cb);
			self.place_block(region, lamp, 18, 1, 18, cb);
			self.place_block(region, light, 18, 0, 18, cb);
			self.place_block(region, light, 9, 7, 20, cb);
			self.place_block(region, light, 13, 7, 20, cb);
			self.generate_box(region, cb, 6, 0, 21, 7, 4, 21, light, light, false);
			self.generate_box(region, cb, 15, 0, 21, 16, 4, 21, light, light, false);
			self.spawn_elder(region, cb, 11, 2, 16);
		} else if self.main_design == 1 {
			self.generate_box(region, cb, 9, 3, 18, 13, 3, 20, light, light, false);
			self.generate_box(region, cb, 9, 0, 18, 9, 2, 18, light, light, false);
			self.generate_box(region, cb, 13, 0, 18, 13, 2, 18, light, light, false);
			let mut x = 9;
			for _i in 0..2 {
				self.place_block(region, light, x, 6, 20, cb);
				self.place_block(region, lamp, x, 5, 20, cb);
				self.place_block(region, light, x, 4, 20, cb);
				x = 13;
			}
			self.generate_box(region, cb, 7, 3, 7, 15, 3, 14, light, light, false);
			x = 10;
			for _i in 0..2 {
				self.generate_box(region, cb, x, 0, 10, x, 6, 10, light, light, false);
				self.generate_box(region, cb, x, 0, 12, x, 6, 12, light, light, false);
				self.place_block(region, lamp, x, 0, 10, cb);
				self.place_block(region, lamp, x, 0, 12, cb);
				self.place_block(region, lamp, x, 4, 10, cb);
				self.place_block(region, lamp, x, 4, 12, cb);
				x = 12;
			}
			x = 8;
			for _i in 0..2 {
				self.generate_box(region, cb, x, 0, 7, x, 2, 7, light, light, false);
				self.generate_box(region, cb, x, 0, 14, x, 2, 14, light, light, false);
				x = 14;
			}
			self.generate_box(region, cb, 8, 3, 8, 8, 3, 13, black, black, false);
			self.generate_box(region, cb, 14, 3, 8, 14, 3, 13, black, black, false);
			self.spawn_elder(region, cb, 11, 5, 13);
		}
	}

	fn penthouse<R: RandomSource>(&self, region: &mut Region, cb: &BoundingBox, _random: &mut R) {
		let (gray, light, black, lamp) = materials();
		self.generate_box(region, cb, 2, -1, 2, 11, -1, 11, light, light, false);
		self.generate_box(region, cb, 0, -1, 0, 1, -1, 11, gray, gray, false);
		self.generate_box(region, cb, 12, -1, 0, 13, -1, 11, gray, gray, false);
		self.generate_box(region, cb, 2, -1, 0, 11, -1, 1, gray, gray, false);
		self.generate_box(region, cb, 2, -1, 12, 11, -1, 13, gray, gray, false);
		self.generate_box(region, cb, 0, 0, 0, 0, 0, 13, light, light, false);
		self.generate_box(region, cb, 13, 0, 0, 13, 0, 13, light, light, false);
		self.generate_box(region, cb, 1, 0, 0, 12, 0, 0, light, light, false);
		self.generate_box(region, cb, 1, 0, 13, 12, 0, 13, light, light, false);
		for i in (2..=11).step_by(3) {
			self.place_block(region, lamp, 0, 0, i, cb);
			self.place_block(region, lamp, 13, 0, i, cb);
			self.place_block(region, lamp, i, 0, 0, cb);
		}
		self.generate_box(region, cb, 2, 0, 3, 4, 0, 9, light, light, false);
		self.generate_box(region, cb, 9, 0, 3, 11, 0, 9, light, light, false);
		self.generate_box(region, cb, 4, 0, 9, 9, 0, 11, light, light, false);
		self.place_block(region, light, 5, 0, 8, cb);
		self.place_block(region, light, 8, 0, 8, cb);
		self.place_block(region, light, 10, 0, 10, cb);
		self.place_block(region, light, 3, 0, 10, cb);
		self.generate_box(region, cb, 3, 0, 3, 3, 0, 7, black, black, false);
		self.generate_box(region, cb, 10, 0, 3, 10, 0, 7, black, black, false);
		self.generate_box(region, cb, 6, 0, 10, 7, 0, 10, black, black, false);
		let mut x = 3;
		for _i in 0..2 {
			for z in (2..=8).step_by(3) {
				self.generate_box(region, cb, x, 0, z, x, 2, z, light, light, false);
			}
			x = 10;
		}
		self.generate_box(region, cb, 5, 0, 10, 5, 2, 10, light, light, false);
		self.generate_box(region, cb, 8, 0, 10, 8, 2, 10, light, light, false);
		self.generate_box(region, cb, 6, -1, 7, 7, -1, 8, black, black, false);
		self.water_box(region, cb, 6, -1, 3, 7, -1, 4);
		self.spawn_elder(region, cb, 6, 1, 6);
	}
}
