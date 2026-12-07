//! `WoodlandMansionPieces` and `WoodlandMansionStructure.afterPlace` of vanilla 26.3: the grid of
//! the floors and the rooms (`MansionGrid`), and the pieces of the walls, the roofs, the
//! corridors, and the rooms (`MansionPiecePlacer`). The evokers, the vindicators, and the allays
//! are entities (milestone F8), but their data markers become air, as in vanilla.

use super::piece::{dir_name, st, with};
use super::processor::{IGNORE_STRUCTURE_BLOCK, PlaceSettings};
use super::template::{StructureTemplate, StructureTemplates};
use super::templates::{Kind, TemplatePiece};
use super::{BoundingBox, Direction, Mirror, Rotation};
use crate::worldgen::feature::Region;
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::AIR;
use scaffolding_core::instance::block::{block_name, is_air};
use std::sync::Arc;

type Pos = (i32, i32, i32);

/// `Direction.Plane.HORIZONTAL`.
const HORIZONTAL: [Direction; 4] = [Direction::North, Direction::East, Direction::South, Direction::West];

const CLEAR: i32 = 0;
const CORRIDOR: i32 = 1;
const ROOM: i32 = 2;
const START_ROOM: i32 = 3;
const TEST_ROOM: i32 = 4;
const BLOCKED: i32 = 5;
const ROOM_1X1: i32 = 65536;
const ROOM_1X2: i32 = 131072;
const ROOM_2X2: i32 = 262144;
const ROOM_ORIGIN_FLAG: i32 = 1048576;
const ROOM_DOOR_FLAG: i32 = 2097152;
const ROOM_STAIRS_FLAG: i32 = 4194304;
const ROOM_CORRIDOR_FLAG: i32 = 8388608;
const ROOM_TYPE_MASK: i32 = 983040;
const ROOM_ID_MASK: i32 = 65535;

/// `BlockPos.relative(direction, distance)`.
fn rel(p: Pos, direction: Direction, distance: i32) -> Pos {
	let (dx, dz) = direction.step();
	(p.0 + dx * distance, p.1, p.2 + dz * distance)
}

/// `BlockPos.above(distance)`.
fn above(p: Pos, distance: i32) -> Pos {
	(p.0, p.1 + distance, p.2)
}

/// `BlockPos.rotate(rotation)`.
fn rotate_pos(p: Pos, rotation: Rotation) -> Pos {
	match rotation {
		Rotation::None => p,
		Rotation::Clockwise90 => (-p.2, p.1, p.0),
		Rotation::Clockwise180 => (-p.0, p.1, -p.2),
		Rotation::Counterclockwise90 => (p.2, p.1, -p.0),
	}
}

/// `StructureTemplate.getZeroPositionWithTransform` with no mirror.
fn zero_position(p: Pos, rotation: Rotation, size_x: i32, size_z: i32) -> Pos {
	let (sx, sz) = (size_x - 1, size_z - 1);
	match rotation {
		Rotation::Counterclockwise90 => (p.0, p.1, p.2 + sx),
		Rotation::Clockwise90 => (p.0 + sz, p.1, p.2),
		Rotation::Clockwise180 => (p.0 + sx, p.1, p.2 + sz),
		Rotation::None => p,
	}
}

/// `SimpleGrid`.
#[derive(Debug, Clone)]
struct Grid {
	cells: Vec<i32>,
	width: i32,
	height: i32,
	outside: i32,
}

impl Grid {
	fn new(width: i32, height: i32, outside: i32) -> Self {
		Self {
			cells: vec![0; (width.max(0) * height.max(0)) as usize],
			width,
			height,
			outside,
		}
	}

	fn index(&self, x: i32, y: i32) -> Option<usize> {
		(x >= 0 && x < self.width && y >= 0 && y < self.height).then(|| (x * self.height + y) as usize)
	}

	fn set(&mut self, x: i32, y: i32, value: i32) {
		if let Some(i) = self.index(x, y) {
			self.cells[i] = value;
		}
	}

	fn set_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: i32) {
		for y in y0..=y1 {
			for x in x0..=x1 {
				self.set(x, y, value);
			}
		}
	}

	fn get(&self, x: i32, y: i32) -> i32 {
		self.index(x, y).map_or(self.outside, |i| self.cells[i])
	}

	fn set_if(&mut self, x: i32, y: i32, if_value: i32, value: i32) {
		if self.get(x, y) == if_value {
			self.set(x, y, value);
		}
	}

	fn edges_to(&self, x: i32, y: i32, value: i32) -> bool {
		self.get(x - 1, y) == value || self.get(x + 1, y) == value || self.get(x, y + 1) == value || self.get(x, y - 1) == value
	}
}

/// `MansionGrid.isHouse`.
fn is_house(grid: &Grid, x: i32, y: i32) -> bool {
	matches!(grid.get(x, y), CORRIDOR | ROOM | START_ROOM | TEST_ROOM)
}

/// `Util.shuffle`.
fn shuffle<T>(values: &mut [T], random: &mut impl RandomSource) {
	for i in (2..=values.len()).rev() {
		let j = random.next_int_bounded(i as i32) as usize;
		values.swap(i - 1, j);
	}
}

/// `MansionGrid.recursiveCorridor`.
fn recursive_corridor(grid: &mut Grid, x: i32, y: i32, heading: Direction, depth: i32, random: &mut impl RandomSource) {
	if depth <= 0 {
		return;
	}
	let (hx, hz) = heading.step();
	grid.set(x, y, CORRIDOR);
	grid.set_if(x + hx, y + hz, CLEAR, CORRIDOR);
	for _ in 0..8 {
		let next = Direction::from_data_2d(random.next_int_bounded(4));
		if next != heading.opposite() && (next != Direction::East || !random.next_bool()) {
			let (nx, ny) = (x + hx, y + hz);
			let (sx, sz) = next.step();
			if grid.get(nx + sx, ny + sz) == CLEAR && grid.get(nx + sx * 2, ny + sz * 2) == CLEAR {
				recursive_corridor(grid, x + hx + sx, y + hz + sz, next, depth - 1, random);
				break;
			}
		}
	}
	let (cx, cz) = heading.clockwise().step();
	let (ccx, ccz) = heading.counter_clockwise().step();
	grid.set_if(x + cx, y + cz, CLEAR, ROOM);
	grid.set_if(x + ccx, y + ccz, CLEAR, ROOM);
	grid.set_if(x + hx + cx, y + hz + cz, CLEAR, ROOM);
	grid.set_if(x + hx + ccx, y + hz + ccz, CLEAR, ROOM);
	grid.set_if(x + hx * 2, y + hz * 2, CLEAR, ROOM);
	grid.set_if(x + cx * 2, y + cz * 2, CLEAR, ROOM);
	grid.set_if(x + ccx * 2, y + ccz * 2, CLEAR, ROOM);
}

/// `MansionGrid.cleanEdges`.
fn clean_edges(grid: &mut Grid) -> bool {
	let mut touched = false;
	for y in 0..grid.height {
		for x in 0..grid.width {
			if grid.get(x, y) != CLEAR {
				continue;
			}
			let count = |cells: [(i32, i32); 4], grid: &Grid| cells.iter().filter(|(dx, dy)| is_house(grid, x + dx, y + dy)).count();
			let direct = count([(1, 0), (-1, 0), (0, 1), (0, -1)], grid);
			// Three or more house neighbors, or two with at most one diagonal house neighbor.
			if direct >= 3 || (direct == 2 && count([(1, 1), (-1, 1), (1, -1), (-1, -1)], grid) <= 1) {
				grid.set(x, y, ROOM);
				touched = true;
			}
		}
	}
	touched
}

/// `MansionGrid.identifyRooms`.
fn identify_rooms(from: &Grid, rooms: &mut Grid, random: &mut impl RandomSource) {
	let mut positions = Vec::new();
	for y in 0..from.height {
		for x in 0..from.width {
			if from.get(x, y) == ROOM {
				positions.push((x, y));
			}
		}
	}
	shuffle(&mut positions, random);
	let mut room_id = 10;
	for (x, y) in positions {
		if rooms.get(x, y) != CLEAR {
			continue;
		}
		let (mut x0, mut x1, mut y0, mut y1) = (x, x, y, y);
		let mut kind = ROOM_1X1;
		let free = |dx: i32, dy: i32| rooms.get(x + dx, y + dy) == CLEAR && from.get(x + dx, y + dy) == ROOM;
		let free_2x2 = |dx: i32, dy: i32| {
			rooms.get(x + dx, y) == CLEAR
				&& rooms.get(x, y + dy) == CLEAR
				&& rooms.get(x + dx, y + dy) == CLEAR
				&& from.get(x + dx, y) == ROOM
				&& from.get(x, y + dy) == ROOM
				&& from.get(x + dx, y + dy) == ROOM
		};
		if free_2x2(1, 1) {
			x1 = x + 1;
			y1 = y + 1;
			kind = ROOM_2X2;
		} else if free_2x2(-1, 1) {
			x0 = x - 1;
			y1 = y + 1;
			kind = ROOM_2X2;
		} else if free_2x2(-1, -1) {
			x0 = x - 1;
			y0 = y - 1;
			kind = ROOM_2X2;
		} else if free(1, 0) {
			x1 = x + 1;
			kind = ROOM_1X2;
		} else if free(0, 1) {
			y1 = y + 1;
			kind = ROOM_1X2;
		} else if free(-1, 0) {
			x0 = x - 1;
			kind = ROOM_1X2;
		} else if free(0, -1) {
			y0 = y - 1;
			kind = ROOM_1X2;
		}
		let mut door_x = if random.next_bool() {
			x0
		} else {
			x1
		};
		let mut door_y = if random.next_bool() {
			y0
		} else {
			y1
		};
		let other = |v: i32, a: i32, b: i32| {
			if v == a {
				b
			} else {
				a
			}
		};
		let mut door_flag = ROOM_DOOR_FLAG;
		if !from.edges_to(door_x, door_y, CORRIDOR) {
			door_x = other(door_x, x0, x1);
			door_y = other(door_y, y0, y1);
			if !from.edges_to(door_x, door_y, CORRIDOR) {
				door_y = other(door_y, y0, y1);
				if !from.edges_to(door_x, door_y, CORRIDOR) {
					door_x = other(door_x, x0, x1);
					door_y = other(door_y, y0, y1);
					if !from.edges_to(door_x, door_y, CORRIDOR) {
						door_flag = 0;
						door_x = x0;
						door_y = y0;
					}
				}
			}
		}
		for ry in y0..=y1 {
			for rx in x0..=x1 {
				if rx == door_x && ry == door_y {
					rooms.set(rx, ry, ROOM_ORIGIN_FLAG | door_flag | kind | room_id);
				} else {
					rooms.set(rx, ry, kind | room_id);
				}
			}
		}
		room_id += 1;
	}
}

/// `MansionGrid`.
struct MansionGrid {
	base: Grid,
	third_floor: Grid,
	floor_rooms: [Grid; 3],
	entrance_x: i32,
	entrance_y: i32,
}

impl MansionGrid {
	fn new(random: &mut impl RandomSource) -> Self {
		let (ex, ey) = (7, 4);
		let mut base = Grid::new(11, 11, BLOCKED);
		base.set_rect(ex, ey, ex + 1, ey + 1, START_ROOM);
		base.set_rect(ex - 1, ey, ex - 1, ey + 1, ROOM);
		base.set_rect(ex + 2, ey - 2, ex + 3, ey + 3, BLOCKED);
		base.set_rect(ex + 1, ey - 2, ex + 1, ey - 1, CORRIDOR);
		base.set_rect(ex + 1, ey + 2, ex + 1, ey + 3, CORRIDOR);
		base.set(ex - 1, ey - 1, CORRIDOR);
		base.set(ex - 1, ey + 2, CORRIDOR);
		base.set_rect(0, 0, 11, 1, BLOCKED);
		base.set_rect(0, 9, 11, 11, BLOCKED);
		recursive_corridor(&mut base, ex, ey - 2, Direction::West, 6, random);
		recursive_corridor(&mut base, ex, ey + 3, Direction::West, 6, random);
		recursive_corridor(&mut base, ex - 2, ey - 1, Direction::West, 3, random);
		recursive_corridor(&mut base, ex - 2, ey + 2, Direction::West, 3, random);
		while clean_edges(&mut base) {}
		let mut floor_rooms = [Grid::new(11, 11, BLOCKED), Grid::new(11, 11, BLOCKED), Grid::new(11, 11, BLOCKED)];
		identify_rooms(&base, &mut floor_rooms[0], random);
		identify_rooms(&base, &mut floor_rooms[1], random);
		floor_rooms[0].set_rect(ex + 1, ey, ex + 1, ey + 1, ROOM_CORRIDOR_FLAG);
		floor_rooms[1].set_rect(ex + 1, ey, ex + 1, ey + 1, ROOM_CORRIDOR_FLAG);
		let third_floor = Grid::new(base.width, base.height, BLOCKED);
		let mut grid = Self {
			base,
			third_floor,
			floor_rooms,
			entrance_x: ex,
			entrance_y: ey,
		};
		grid.setup_third_floor(random);
		let [_, _, third_rooms] = &mut grid.floor_rooms;
		identify_rooms(&grid.third_floor, third_rooms, random);
		grid
	}

	/// `isRoomId`.
	fn is_room_id(&self, x: i32, y: i32, floor: usize, room_id: i32) -> bool {
		(self.floor_rooms[floor].get(x, y) & ROOM_ID_MASK) == room_id
	}

	/// `get1x2RoomDirection`.
	fn room_direction_1x2(&self, x: i32, y: i32, floor: usize, room_id: i32) -> Option<Direction> {
		HORIZONTAL.into_iter().find(|d| {
			let (dx, dz) = d.step();
			self.is_room_id(x + dx, y + dz, floor, room_id)
		})
	}

	/// `setupThirdFloor`.
	fn setup_third_floor(&mut self, random: &mut impl RandomSource) {
		let (width, height) = (self.third_floor.width, self.third_floor.height);
		let mut potential = Vec::new();
		for y in 0..height {
			for x in 0..width {
				let data = self.floor_rooms[1].get(x, y);
				if data & ROOM_TYPE_MASK == ROOM_1X2 && data & ROOM_DOOR_FLAG == ROOM_DOOR_FLAG {
					potential.push((x, y));
				}
			}
		}
		if potential.is_empty() {
			self.third_floor.set_rect(0, 0, width, height, BLOCKED);
			return;
		}
		let (rx, ry) = potential[random.next_int_bounded(potential.len() as i32) as usize];
		let data = self.floor_rooms[1].get(rx, ry);
		self.floor_rooms[1].set(rx, ry, data | ROOM_STAIRS_FLAG);
		let Some(direction) = self.room_direction_1x2(rx, ry, 1, data & ROOM_ID_MASK) else {
			// A 1x2 room always has its second cell, so this does not occur.
			self.third_floor.set_rect(0, 0, width, height, BLOCKED);
			self.floor_rooms[1].set(rx, ry, data);
			return;
		};
		let (dx, dz) = direction.step();
		let (end_x, end_y) = (rx + dx, ry + dz);
		for y in 0..height {
			for x in 0..width {
				if !is_house(&self.base, x, y) {
					self.third_floor.set(x, y, BLOCKED);
				} else if x == rx && y == ry {
					self.third_floor.set(x, y, START_ROOM);
				} else if x == end_x && y == end_y {
					self.third_floor.set(x, y, START_ROOM);
					self.floor_rooms[2].set(x, y, ROOM_CORRIDOR_FLAG);
				}
			}
		}
		let corridors: Vec<Direction> = HORIZONTAL
			.into_iter()
			.filter(|d| {
				let (dx, dz) = d.step();
				self.third_floor.get(end_x + dx, end_y + dz) == CLEAR
			})
			.collect();
		if corridors.is_empty() {
			self.third_floor.set_rect(0, 0, width, height, BLOCKED);
			self.floor_rooms[1].set(rx, ry, data);
		} else {
			let corridor = corridors[random.next_int_bounded(corridors.len() as i32) as usize];
			let (cx, cz) = corridor.step();
			recursive_corridor(&mut self.third_floor, end_x + cx, end_y + cz, corridor, 4, random);
			while clean_edges(&mut self.third_floor) {}
		}
	}
}

/// `FloorRoomCollection`: the first floor (0), or the second and the third floor.
struct Rooms(usize);

impl Rooms {
	fn pick(random: &mut impl RandomSource, prefix: &str, count: i32) -> String {
		format!("{prefix}{}", random.next_int_bounded(count) + 1)
	}

	fn room_1x1(&self, random: &mut impl RandomSource) -> String {
		Self::pick(
			random,
			if self.0 == 0 {
				"1x1_a"
			} else {
				"1x1_b"
			},
			5,
		)
	}

	fn room_1x1_secret(&self, random: &mut impl RandomSource) -> String {
		Self::pick(random, "1x1_as", 4)
	}

	fn room_1x2_side(&self, random: &mut impl RandomSource, stairs: bool) -> String {
		match (self.0, stairs) {
			(0, _) => Self::pick(random, "1x2_a", 9),
			(_, true) => "1x2_c_stairs".to_string(),
			_ => Self::pick(random, "1x2_c", 4),
		}
	}

	fn room_1x2_front(&self, random: &mut impl RandomSource, stairs: bool) -> String {
		match (self.0, stairs) {
			(0, _) => Self::pick(random, "1x2_b", 5),
			(_, true) => "1x2_d_stairs".to_string(),
			_ => Self::pick(random, "1x2_d", 5),
		}
	}

	fn room_1x2_secret(&self, random: &mut impl RandomSource) -> String {
		if self.0 == 0 {
			Self::pick(random, "1x2_s", 2)
		} else {
			Self::pick(random, "1x2_se", 1)
		}
	}

	fn room_2x2(&self, random: &mut impl RandomSource) -> String {
		if self.0 == 0 {
			Self::pick(random, "2x2_a", 4)
		} else {
			Self::pick(random, "2x2_b", 5)
		}
	}

	fn room_2x2_secret(&self) -> String {
		"2x2_s1".to_string()
	}
}

/// The door of a room: a side, or up (the secret rooms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Door {
	Side(Direction),
	Up,
}

/// `PlacementData`.
struct PlacementData {
	rotation: Rotation,
	position: Pos,
	wall: &'static str,
}

/// `MansionPiecePlacer`.
struct Placer<'a, R: RandomSource> {
	templates: &'a StructureTemplates,
	random: &'a mut R,
	start_x: i32,
	start_y: i32,
	pieces: Vec<TemplatePiece>,
	/// The first template that is missing.
	missing: Option<String>,
}

impl<R: RandomSource> Placer<'_, R> {
	/// `new WoodlandMansionPiece(...)`.
	fn add(&mut self, name: &str, position: Pos, rotation: Rotation, mirror: Mirror) {
		let location = format!("minecraft:woodland_mansion/{name}");
		let settings = PlaceSettings {
			rotation,
			mirror,
			processors: vec![IGNORE_STRUCTURE_BLOCK],
			..PlaceSettings::default()
		};
		let template = match self.templates.get(&location) {
			Some(t) => t,
			None => {
				self.missing.get_or_insert(location.clone());
				Arc::new(StructureTemplate {
					size: (1, 1, 1),
					blocks: Vec::new(),
					palettes: 0,
					jigsaws: Vec::new(),
					palette_jigsaws: Vec::new(),
					entities: Vec::new(),
				})
			}
		};
		self.pieces.push(TemplatePiece::new(&location, template, settings, position, Kind::Mansion, 0));
	}

	fn piece(&mut self, name: &str, position: Pos, rotation: Rotation) {
		self.add(name, position, rotation, Mirror::None);
	}

	/// The position of a grid cell from an origin.
	fn cell(&self, origin: Pos, rotation: Rotation, x: i32, y: i32) -> Pos {
		let p = rel(origin, rotation.rotate(Direction::South), 8 + (y - self.start_y) * 8);
		rel(p, rotation.rotate(Direction::East), (x - self.start_x) * 8)
	}

	/// `createMansion`.
	fn create_mansion(&mut self, origin: Pos, rotation: Rotation, mansion: &MansionGrid) {
		let mut data = PlacementData {
			rotation,
			position: origin,
			wall: "wall_flat",
		};
		self.entrance(&mut data);
		let mut second = PlacementData {
			rotation: data.rotation,
			position: above(data.position, 8),
			wall: "wall_window",
		};
		let base = &mansion.base;
		let third = &mansion.third_floor;
		self.start_x = mansion.entrance_x + 1;
		self.start_y = mansion.entrance_y + 1;
		let end_x = mansion.entrance_x + 1;
		let end_y = mansion.entrance_y;
		let (sx, sy) = (self.start_x, self.start_y);
		self.traverse_outer_walls(&mut data, base, Direction::South, sx, sy, end_x, end_y);
		self.traverse_outer_walls(&mut second, base, Direction::South, sx, sy, end_x, end_y);
		let mut third_data = PlacementData {
			rotation: data.rotation,
			position: above(data.position, 19),
			wall: "wall_window",
		};
		'search: for y in 0..third.height {
			for x in (0..third.width).rev() {
				if is_house(third, x, y) {
					third_data.position = rel(third_data.position, rotation.rotate(Direction::South), 8 + (y - self.start_y) * 8);
					third_data.position = rel(third_data.position, rotation.rotate(Direction::East), (x - self.start_x) * 8);
					self.traverse_wall_piece(&mut third_data);
					self.traverse_outer_walls(&mut third_data, third, Direction::South, x, y, x, y);
					break 'search;
				}
			}
		}
		self.create_roof(above(origin, 16), rotation, base, Some(third));
		self.create_roof(above(origin, 27), rotation, third, None);

		for floor in 0..3usize {
			let rooms_of = Rooms(floor);
			let floor_origin = above(
				origin,
				8 * floor as i32
					+ if floor == 2 {
						3
					} else {
						0
					},
			);
			let rooms = &mansion.floor_rooms[floor];
			let grid = if floor == 2 {
				third
			} else {
				base
			};
			let south_piece = if floor == 0 {
				"carpet_south_1"
			} else {
				"carpet_south_2"
			};
			let west_piece = if floor == 0 {
				"carpet_west_1"
			} else {
				"carpet_west_2"
			};
			let corridor_flag = |x: i32, y: i32| rooms.get(x, y) & ROOM_CORRIDOR_FLAG == ROOM_CORRIDOR_FLAG;
			for y in 0..grid.height {
				for x in 0..grid.width {
					if grid.get(x, y) != CORRIDOR {
						continue;
					}
					let pos = self.cell(floor_origin, rotation, x, y);
					self.piece("corridor_floor", pos, rotation);
					if grid.get(x, y - 1) == CORRIDOR || corridor_flag(x, y - 1) {
						self.piece("carpet_north", above(rel(pos, rotation.rotate(Direction::East), 1), 1), rotation);
					}
					if grid.get(x + 1, y) == CORRIDOR || corridor_flag(x + 1, y) {
						let p = rel(rel(pos, rotation.rotate(Direction::South), 1), rotation.rotate(Direction::East), 5);
						self.piece("carpet_east", above(p, 1), rotation);
					}
					if grid.get(x, y + 1) == CORRIDOR || corridor_flag(x, y + 1) {
						let p = rel(rel(pos, rotation.rotate(Direction::South), 5), rotation.rotate(Direction::West), 1);
						self.piece(south_piece, p, rotation);
					}
					if grid.get(x - 1, y) == CORRIDOR || corridor_flag(x - 1, y) {
						let p = rel(rel(pos, rotation.rotate(Direction::West), 1), rotation.rotate(Direction::North), 1);
						self.piece(west_piece, p, rotation);
					}
				}
			}

			let wall_piece = if floor == 0 {
				"indoors_wall_1"
			} else {
				"indoors_wall_2"
			};
			let door_piece = if floor == 0 {
				"indoors_door_1"
			} else {
				"indoors_door_2"
			};
			let pick = |door: Option<Door>, side: Direction| {
				if door == Some(Door::Side(side)) {
					door_piece
				} else {
					wall_piece
				}
			};
			for y in 0..grid.height {
				for x in 0..grid.width {
					let mut third_start = floor == 2 && grid.get(x, y) == START_ROOM;
					if grid.get(x, y) != ROOM && !third_start {
						continue;
					}
					let room_data = rooms.get(x, y);
					let room_type = room_data & ROOM_TYPE_MASK;
					let room_id = room_data & ROOM_ID_MASK;
					third_start = third_start && room_data & ROOM_CORRIDOR_FLAG == ROOM_CORRIDOR_FLAG;
					let mut doors = Vec::new();
					if room_data & ROOM_DOOR_FLAG == ROOM_DOOR_FLAG {
						for direction in HORIZONTAL {
							let (dx, dz) = direction.step();
							if grid.get(x + dx, y + dz) == CORRIDOR {
								doors.push(direction);
							}
						}
					}
					let door = if !doors.is_empty() {
						Some(Door::Side(doors[self.random.next_int_bounded(doors.len() as i32) as usize]))
					} else if room_data & ROOM_ORIGIN_FLAG == ROOM_ORIGIN_FLAG {
						Some(Door::Up)
					} else {
						None
					};
					let room_pos = rel(
						rel(floor_origin, rotation.rotate(Direction::South), 8 + (y - self.start_y) * 8),
						rotation.rotate(Direction::East),
						-1 + (x - self.start_x) * 8,
					);
					if is_house(grid, x - 1, y) && !mansion.is_room_id(x - 1, y, floor, room_id) {
						self.piece(pick(door, Direction::West), room_pos, rotation);
					}
					if grid.get(x + 1, y) == CORRIDOR && !third_start {
						let p = rel(room_pos, rotation.rotate(Direction::East), 8);
						self.piece(pick(door, Direction::East), p, rotation);
					}
					if is_house(grid, x, y + 1) && !mansion.is_room_id(x, y + 1, floor, room_id) {
						let p = rel(rel(room_pos, rotation.rotate(Direction::South), 7), rotation.rotate(Direction::East), 7);
						self.piece(pick(door, Direction::South), p, rotation.then(Rotation::Clockwise90));
					}
					if grid.get(x, y - 1) == CORRIDOR && !third_start {
						let p = rel(rel(room_pos, rotation.rotate(Direction::North), 1), rotation.rotate(Direction::East), 7);
						self.piece(pick(door, Direction::North), p, rotation.then(Rotation::Clockwise90));
					}
					if room_type == ROOM_1X1 {
						self.add_room_1x1(room_pos, rotation, door, &rooms_of);
					} else if room_type == ROOM_1X2 && door.is_some() {
						let room_dir = mansion.room_direction_1x2(x, y, floor, room_id);
						let stairs = room_data & ROOM_STAIRS_FLAG == ROOM_STAIRS_FLAG;
						self.add_room_1x2(room_pos, rotation, room_dir, door, &rooms_of, stairs);
					} else if room_type == ROOM_2X2 && door.is_some() && door != Some(Door::Up) {
						let Some(Door::Side(door_dir)) = door else { continue };
						let mut room_dir = door_dir.clockwise();
						let (dx, dz) = room_dir.step();
						if !mansion.is_room_id(x + dx, y + dz, floor, room_id) {
							room_dir = room_dir.opposite();
						}
						self.add_room_2x2(room_pos, rotation, room_dir, door_dir, &rooms_of);
					} else if room_type == ROOM_2X2 && door == Some(Door::Up) {
						self.add_room_2x2_secret(room_pos, rotation, &rooms_of);
					}
				}
			}
		}
	}

	/// `traverseOuterWalls`.
	#[allow(clippy::too_many_arguments)]
	fn traverse_outer_walls(&mut self, data: &mut PlacementData, grid: &Grid, direction: Direction, start_x: i32, start_y: i32, end_x: i32, end_y: i32) {
		let (mut gx, mut gy) = (start_x, start_y);
		let start_direction = direction;
		let mut direction = direction;
		loop {
			let (dx, dz) = direction.step();
			let (cx, cz) = direction.counter_clockwise().step();
			if !is_house(grid, gx + dx, gy + dz) {
				self.traverse_turn(data);
				direction = direction.clockwise();
				if gx != end_x || gy != end_y || start_direction != direction {
					self.traverse_wall_piece(data);
				}
			} else if is_house(grid, gx + dx + cx, gy + dz + cz) {
				self.traverse_inner_turn(data);
				gx += dx;
				gy += dz;
				direction = direction.counter_clockwise();
			} else {
				gx += dx;
				gy += dz;
				if gx != end_x || gy != end_y || start_direction != direction {
					self.traverse_wall_piece(data);
				}
			}
			if gx == end_x && gy == end_y && start_direction == direction {
				break;
			}
		}
	}

	/// `createRoof`.
	fn create_roof(&mut self, roof_origin: Pos, rotation: Rotation, grid: &Grid, above_grid: Option<&Grid>) {
		let east = rotation.rotate(Direction::East);
		let west = rotation.rotate(Direction::West);
		let south = rotation.rotate(Direction::South);
		let north = rotation.rotate(Direction::North);
		let cw90 = rotation.then(Rotation::Clockwise90);
		let cw180 = rotation.then(Rotation::Clockwise180);
		let ccw90 = rotation.then(Rotation::Counterclockwise90);
		for y in 0..grid.height {
			for x in 0..grid.width {
				let position = self.cell(roof_origin, rotation, x, y);
				let is_above = above_grid.is_some_and(|g| is_house(g, x, y));
				if !is_house(grid, x, y) || is_above {
					continue;
				}
				self.piece("roof", above(position, 3), rotation);
				if !is_house(grid, x + 1, y) {
					self.piece("roof_front", rel(position, east, 6), rotation);
				}
				if !is_house(grid, x - 1, y) {
					self.piece("roof_front", rel(rel(position, east, 0), south, 7), cw180);
				}
				if !is_house(grid, x, y - 1) {
					self.piece("roof_front", rel(position, west, 1), ccw90);
				}
				if !is_house(grid, x, y + 1) {
					self.piece("roof_front", rel(rel(position, east, 6), south, 6), cw90);
				}
			}
		}
		if let Some(above_grid) = above_grid {
			for y in 0..grid.height {
				for x in 0..grid.width {
					let position = self.cell(roof_origin, rotation, x, y);
					if !is_house(grid, x, y) || !is_house(above_grid, x, y) {
						continue;
					}
					if !is_house(grid, x + 1, y) {
						self.piece("small_wall", rel(position, east, 7), rotation);
					}
					if !is_house(grid, x - 1, y) {
						self.piece("small_wall", rel(rel(position, west, 1), south, 6), cw180);
					}
					if !is_house(grid, x, y - 1) {
						self.piece("small_wall", rel(rel(position, west, 0), north, 1), ccw90);
					}
					if !is_house(grid, x, y + 1) {
						self.piece("small_wall", rel(rel(position, east, 6), south, 7), cw90);
					}
					if !is_house(grid, x + 1, y) {
						if !is_house(grid, x, y - 1) {
							self.piece("small_wall_corner", rel(rel(position, east, 7), north, 2), rotation);
						}
						if !is_house(grid, x, y + 1) {
							self.piece("small_wall_corner", rel(rel(position, east, 8), south, 7), cw90);
						}
					}
					if !is_house(grid, x - 1, y) {
						if !is_house(grid, x, y - 1) {
							self.piece("small_wall_corner", rel(rel(position, west, 2), north, 1), ccw90);
						}
						if !is_house(grid, x, y + 1) {
							self.piece("small_wall_corner", rel(rel(position, west, 1), south, 8), cw180);
						}
					}
				}
			}
		}
		for y in 0..grid.height {
			for x in 0..grid.width {
				let position = self.cell(roof_origin, rotation, x, y);
				let is_above = above_grid.is_some_and(|g| is_house(g, x, y));
				if !is_house(grid, x, y) || is_above {
					continue;
				}
				if !is_house(grid, x + 1, y) {
					let p2 = rel(position, east, 6);
					if !is_house(grid, x, y + 1) {
						self.piece("roof_corner", rel(p2, south, 6), rotation);
					} else if is_house(grid, x + 1, y + 1) {
						self.piece("roof_inner_corner", rel(p2, south, 5), rotation);
					}
					if !is_house(grid, x, y - 1) {
						self.piece("roof_corner", p2, ccw90);
					} else if is_house(grid, x + 1, y - 1) {
						self.piece("roof_inner_corner", rel(rel(position, east, 9), north, 2), cw90);
					}
				}
				if !is_house(grid, x - 1, y) {
					let p2 = rel(rel(position, east, 0), south, 0);
					if !is_house(grid, x, y + 1) {
						self.piece("roof_corner", rel(p2, south, 6), cw90);
					} else if is_house(grid, x - 1, y + 1) {
						self.piece("roof_inner_corner", rel(rel(p2, south, 8), west, 3), ccw90);
					}
					if !is_house(grid, x, y - 1) {
						self.piece("roof_corner", p2, cw180);
					} else if is_house(grid, x - 1, y - 1) {
						self.piece("roof_inner_corner", rel(p2, south, 1), cw180);
					}
				}
			}
		}
	}

	/// `entrance`.
	fn entrance(&mut self, data: &mut PlacementData) {
		let west = data.rotation.rotate(Direction::West);
		self.piece("entrance", rel(data.position, west, 9), data.rotation);
		data.position = rel(data.position, data.rotation.rotate(Direction::South), 16);
	}

	/// `traverseWallPiece`.
	fn traverse_wall_piece(&mut self, data: &mut PlacementData) {
		self.piece(data.wall, rel(data.position, data.rotation.rotate(Direction::East), 7), data.rotation);
		data.position = rel(data.position, data.rotation.rotate(Direction::South), 8);
	}

	/// `traverseTurn`.
	fn traverse_turn(&mut self, data: &mut PlacementData) {
		data.position = rel(data.position, data.rotation.rotate(Direction::South), -1);
		self.piece("wall_corner", data.position, data.rotation);
		data.position = rel(data.position, data.rotation.rotate(Direction::South), -7);
		data.position = rel(data.position, data.rotation.rotate(Direction::West), -6);
		data.rotation = data.rotation.then(Rotation::Clockwise90);
	}

	/// `traverseInnerTurn`.
	fn traverse_inner_turn(&mut self, data: &mut PlacementData) {
		data.position = rel(data.position, data.rotation.rotate(Direction::South), 6);
		data.position = rel(data.position, data.rotation.rotate(Direction::East), 8);
		data.rotation = data.rotation.then(Rotation::Counterclockwise90);
	}

	/// `addRoom1x1`.
	fn add_room_1x1(&mut self, room_pos: Pos, rotation: Rotation, door: Option<Door>, rooms: &Rooms) {
		let mut piece_rotation = Rotation::None;
		let mut room = rooms.room_1x1(self.random);
		if door != Some(Door::Side(Direction::East)) {
			match door {
				Some(Door::Side(Direction::North)) => piece_rotation = piece_rotation.then(Rotation::Counterclockwise90),
				Some(Door::Side(Direction::West)) => piece_rotation = piece_rotation.then(Rotation::Clockwise180),
				Some(Door::Side(Direction::South)) => piece_rotation = piece_rotation.then(Rotation::Clockwise90),
				_ => room = rooms.room_1x1_secret(self.random),
			}
		}
		let orientation = zero_position((1, 0, 0), piece_rotation, 7, 7);
		piece_rotation = piece_rotation.then(rotation);
		let orientation = rotate_pos(orientation, rotation);
		let pos = (room_pos.0 + orientation.0, room_pos.1, room_pos.2 + orientation.2);
		self.piece(&room, pos, piece_rotation);
	}

	/// `addRoom1x2`.
	fn add_room_1x2(&mut self, room_pos: Pos, rotation: Rotation, room_dir: Option<Direction>, door: Option<Door>, rooms: &Rooms, stairs: bool) {
		use Direction::{East, North, South, West};
		let e = rotation.rotate(East);
		let s = rotation.rotate(South);
		let n = rotation.rotate(North);
		let w = rotation.rotate(West);
		let cw90 = rotation.then(Rotation::Clockwise90);
		let cw180 = rotation.then(Rotation::Clockwise180);
		let ccw90 = rotation.then(Rotation::Counterclockwise90);
		let Some(room_dir) = room_dir else { return };
		match door {
			Some(Door::Side(door_dir)) => match (door_dir, room_dir) {
				(East, South) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.piece(&name, rel(room_pos, e, 1), rotation);
				}
				(East, North) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.add(&name, rel(rel(room_pos, e, 1), s, 6), rotation, Mirror::LeftRight);
				}
				(West, North) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.piece(&name, rel(rel(room_pos, e, 7), s, 6), cw180);
				}
				(West, South) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.add(&name, rel(room_pos, e, 7), rotation, Mirror::FrontBack);
				}
				(South, East) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.add(&name, rel(room_pos, e, 1), cw90, Mirror::LeftRight);
				}
				(South, West) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.piece(&name, rel(room_pos, e, 7), cw90);
				}
				(North, West) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.add(&name, rel(rel(room_pos, e, 7), s, 6), cw90, Mirror::FrontBack);
				}
				(North, East) => {
					let name = rooms.room_1x2_side(self.random, stairs);
					self.piece(&name, rel(rel(room_pos, e, 1), s, 6), ccw90);
				}
				(South, North) => {
					let name = rooms.room_1x2_front(self.random, stairs);
					self.piece(&name, rel(rel(room_pos, e, 1), n, 8), rotation);
				}
				(North, South) => {
					let name = rooms.room_1x2_front(self.random, stairs);
					self.piece(&name, rel(rel(room_pos, e, 7), s, 14), cw180);
				}
				(West, East) => {
					let name = rooms.room_1x2_front(self.random, stairs);
					self.piece(&name, rel(room_pos, e, 15), cw90);
				}
				(East, West) => {
					let name = rooms.room_1x2_front(self.random, stairs);
					self.piece(&name, rel(rel(room_pos, w, 7), s, 6), ccw90);
				}
				_ => {}
			},
			Some(Door::Up) => match room_dir {
				East => {
					let name = rooms.room_1x2_secret(self.random);
					self.piece(&name, rel(room_pos, e, 15), cw90);
				}
				South => {
					let name = rooms.room_1x2_secret(self.random);
					self.piece(&name, rel(rel(room_pos, e, 1), n, 0), rotation);
				}
				_ => {}
			},
			None => {}
		}
	}

	/// `addRoom2x2`.
	fn add_room_2x2(&mut self, room_pos: Pos, rotation: Rotation, room_dir: Direction, door_dir: Direction, rooms: &Rooms) {
		use Direction::{East, North, South, West};
		let (mut east, mut south) = (0, 0);
		let mut piece_rotation = rotation;
		let mut mirror = Mirror::None;
		match (door_dir, room_dir) {
			(East, South) => east = -7,
			(East, North) => {
				east = -7;
				south = 6;
				mirror = Mirror::LeftRight;
			}
			(North, East) => {
				east = 1;
				south = 14;
				piece_rotation = rotation.then(Rotation::Counterclockwise90);
			}
			(North, West) => {
				east = 7;
				south = 14;
				piece_rotation = rotation.then(Rotation::Counterclockwise90);
				mirror = Mirror::LeftRight;
			}
			(South, West) => {
				east = 7;
				south = -8;
				piece_rotation = rotation.then(Rotation::Clockwise90);
			}
			(South, East) => {
				east = 1;
				south = -8;
				piece_rotation = rotation.then(Rotation::Clockwise90);
				mirror = Mirror::LeftRight;
			}
			(West, North) => {
				east = 15;
				south = 6;
				piece_rotation = rotation.then(Rotation::Clockwise180);
			}
			(West, South) => {
				east = 15;
				mirror = Mirror::FrontBack;
			}
			_ => {}
		}
		let pos = rel(rel(room_pos, rotation.rotate(East), east), rotation.rotate(South), south);
		let name = rooms.room_2x2(self.random);
		self.add(&name, pos, piece_rotation, mirror);
	}

	/// `addRoom2x2Secret`.
	fn add_room_2x2_secret(&mut self, room_pos: Pos, rotation: Rotation, rooms: &Rooms) {
		let pos = rel(room_pos, rotation.rotate(Direction::East), 1);
		self.add(&rooms.room_2x2_secret(), pos, rotation, Mirror::None);
	}
}

/// `WoodlandMansionPieces.generateMansion`. The error is the first missing template.
pub fn generate(templates: Option<&StructureTemplates>, origin: Pos, rotation: Rotation, random: &mut impl RandomSource) -> Result<Vec<TemplatePiece>, String> {
	let Some(templates) = templates else {
		return Err("minecraft:woodland_mansion/entrance".to_string());
	};
	let grid = MansionGrid::new(random);
	let mut placer = Placer {
		templates,
		random,
		start_x: 0,
		start_y: 0,
		pieces: Vec::new(),
		missing: None,
	};
	placer.create_mansion(origin, rotation, &grid);
	match placer.missing {
		Some(missing) => Err(missing),
		None => Ok(placer.pieces),
	}
}

/// `WoodlandMansionPiece.handleDataMarker`: the chests (with their loot seed) and the markers of
/// the mobs, which become air.
pub fn handle_data_marker(marker: &str, (x, y, z): Pos, rotation: Rotation, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox) {
	if marker.starts_with("Chest") {
		let facing = match marker {
			"ChestWest" => Some(Direction::West),
			"ChestEast" => Some(Direction::East),
			"ChestSouth" => Some(Direction::South),
			"ChestNorth" => Some(Direction::North),
			_ => None,
		};
		let mut state = st("minecraft:chest");
		if let Some(facing) = facing {
			state = with(state, "facing", dir_name(rotation.rotate(facing)));
		}
		// `createChest`.
		if chunk_box.is_inside(x, y, z) && block_name(region.block(x, y, z)) != Some("minecraft:chest") && region.set_block(x, y, z, state) {
			region.set_loot_table(x, y, z, random, "minecraft:chests/woodland_mansion");
		}
	} else {
		let (mob, count) = match marker {
			"Mage" => ("minecraft:evoker", 1),
			"Warrior" => ("minecraft:vindicator", 1),
			// Vanilla draws 1 to 3 allays from the random of the level, which is not the same in
			// two runs. Scaffolding takes the count from the position.
			"Group of Allays" => ("minecraft:allay", 1 + (x ^ y ^ z).rem_euclid(3)),
			_ => return,
		};
		for _ in 0..count {
			region.add_entity_of(mob, f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5, true);
		}
		region.set_block(x, y, z, AIR);
	}
}

/// `WoodlandMansionStructure.afterPlace`: cobblestone below the pieces down to the ground.
pub fn after_place(region: &mut Region, chunk_box: &BoundingBox, boxes: &[BoundingBox]) {
	let Some(mut pieces_box) = boxes.first().copied() else { return };
	for b in &boxes[1..] {
		pieces_box.encapsulate(b);
	}
	let cobblestone = st("minecraft:cobblestone");
	let min_y = region.min_y();
	let y_start = pieces_box.min_y;
	for x in chunk_box.min_x..=chunk_box.max_x {
		for z in chunk_box.min_z..=chunk_box.max_z {
			if is_air(region.block(x, y_start, z)) || !pieces_box.is_inside(x, y_start, z) || !boxes.iter().any(|b| b.is_inside(x, y_start, z)) {
				continue;
			}
			for y in (min_y + 1..y_start).rev() {
				let state = region.block(x, y, z);
				if !is_air(state) && !matches!(block_name(state), Some("minecraft:water" | "minecraft:lava")) {
					break;
				}
				region.set_block(x, y, z, cobblestone);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::random::{LegacyRandom, Random, WorldgenRandom};

	/// The grid has a start room and rooms on each floor, and a seed gives the same pieces again.
	#[test]
	fn mansion_layout_is_stable() {
		let templates = StructureTemplates::vanilla().expect("the built-in templates");
		let make = || {
			let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(42)));
			generate(Some(&templates), (100, 70, 200), Rotation::Clockwise90, &mut random).expect("all mansion templates")
		};
		let pieces = make();
		assert!(pieces.len() > 100, "only {} pieces", pieces.len());
		assert_eq!(pieces[0].location, "minecraft:woodland_mansion/entrance");
		assert!(pieces.iter().any(|p| p.location.contains("/roof")));
		assert!(pieces.iter().any(|p| p.location.contains("/1x1_") || p.location.contains("/1x2_") || p.location.contains("/2x2_")));
		assert_eq!(pieces, make());
	}
}
