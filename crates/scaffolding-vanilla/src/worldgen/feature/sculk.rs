//! Sculk charge cursors and vein spreading during world generation.

use super::Region;
use super::cave::{add, distance_squared};
use super::multiface::{shuffle, vein_spread_state};
use super::placement::Pos;
use super::predicate::{BlockSet, Fluid};
use super::vegetation::{block, relative, set, with_waterlogged};
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{AIR, SCULK, SCULK_SENSOR, SCULK_SHRIEKER, SCULK_VEIN, WATER};
use sandstone::protocol::packets::packet_parts::block::BlockFace::{self, Top};
use scaffolding_core::instance::block::{ALL_FACES, block_name, default_state, face_name, face_offset, is_air, opposite, property, with_property};
use scaffolding_core::instance::placement::{is_face_sturdy, is_full_block};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct SculkPatch {
	pub charge_count: i32,
	pub amount_per_charge: i32,
	pub spread_attempts: i32,
	pub spread_rounds: i32,
	pub growth_rounds: i32,
}

impl SculkPatch {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		let start = block(region, origin);
		if !is_sculk_behaviour(start) && (!(is_air(start) || source_water(start)) || !ALL_FACES.into_iter().any(|face| is_full_block(block(region, relative(origin, face))))) {
			return false;
		}
		for round in 0..self.spread_rounds + self.growth_rounds {
			let mut cursors = Vec::new();
			for _ in 0..self.charge_count {
				let mut charge = self.amount_per_charge;
				while cursors.len() < 32 && charge > 0 {
					let amount = charge.min(1000);
					cursors.push(Cursor {
						pos: origin,
						charge: amount,
						delay: false,
						decay_delay: true,
						faces: None,
					});
					charge -= amount;
				}
			}
			for _ in 0..self.spread_attempts {
				if cursors.is_empty() {
					break;
				}
				// World generation keeps cursors in insertion order and never merges them.
				cursors.retain_mut(|cursor| {
					cursor.update(region, random, origin, round < self.spread_rounds);
					cursor.charge > 0
				});
			}
		}
		true
	}
}

struct Cursor {
	pos: Pos,
	charge: i32,
	delay: bool,
	decay_delay: bool,
	faces: Option<u8>,
}

impl Cursor {
	fn update(&mut self, region: &mut Region, random: &mut impl RandomSource, origin: Pos, spread_veins: bool) {
		if self.delay {
			self.delay = false;
			return;
		}
		let pos = self.pos;
		let mut state = block(region, pos);
		if spread_veins {
			if is_sculk_behaviour(state) || self.faces == Some(0) {
				spread_all(region, pos, state, false);
			} else if let Some(faces) = self.faces {
				if is_air(state) || Fluid::of(state) == Fluid::Water {
					regrow(region, pos, state, faces);
				}
			} else {
				spread_all(region, pos, state, true);
			}
			state = block(region, pos);
		}
		let is_vein = vein(state);
		let is_sculk = state == SCULK;
		self.charge = if is_sculk {
			use_sculk_charge(region, random, pos, origin, self.charge)
		} else if is_vein {
			if spread_veins && place_sculk(region, random, pos, state) {
				self.charge - 1
			} else if random.next_int_bounded(5) == 0 {
				self.charge / 2
			} else {
				self.charge
			}
		} else if self.decay_delay {
			self.charge
		} else {
			0
		};
		if self.charge <= 0 {
			discharge(region, pos, state);
			return;
		}
		let transfer = find_transfer(region, random, pos, origin);
		discharge(region, pos, state);
		let Some(transfer) = transfer else {
			self.charge = 0;
			return;
		};
		self.pos = transfer;
		let transferred = block(region, transfer);
		if is_sculk_behaviour(transferred) {
			let faces = ALL_FACES.into_iter().enumerate().fold(0, |mask, (i, face)| mask | (u8::from(has_face(transferred, face)) << i));
			self.faces = Some(faces);
		}
		self.decay_delay = is_sculk || is_vein;
		self.delay = true;
	}
}

fn vein(state: i32) -> bool {
	block_name(state) == Some("minecraft:sculk_vein")
}

fn is_sculk_behaviour(state: i32) -> bool {
	state == SCULK || vein(state)
}

fn has_face(state: i32, face: BlockFace) -> bool {
	property(state, face_name(face)) == Some("true")
}

fn source_water(state: i32) -> bool {
	block_name(state) == Some("minecraft:water") && Fluid::of(state) == Fluid::Water
}

fn vein_default() -> i32 {
	static VEIN: OnceLock<i32> = OnceLock::new();
	*VEIN.get_or_init(|| default_state("minecraft:sculk_vein").unwrap_or(SCULK_VEIN))
}

fn can_attach(region: &Region, pos: Pos, face: BlockFace) -> bool {
	is_face_sturdy(block(region, relative(pos, face)), opposite(face))
}

fn regrow(region: &mut Region, pos: Pos, old: i32, faces: u8) {
	let mut state = vein_default();
	for (i, face) in ALL_FACES.into_iter().enumerate() {
		if faces & (1 << i) != 0 && can_attach(region, pos, face) {
			state = with_property(state, face_name(face), "true").unwrap_or(state);
		}
	}
	if state != vein_default() {
		set(region, pos, with_waterlogged(state, Fluid::of(old) != Fluid::Empty));
	}
}

fn spread_all(region: &mut Region, origin: Pos, source: i32, same_space_only: bool) {
	for from in ALL_FACES {
		if vein(source) && !has_face(source, from) {
			continue;
		}
		for direction in ALL_FACES {
			if direction == from || direction == opposite(from) || (vein(source) && has_face(source, direction)) {
				continue;
			}
			let next = relative(origin, direction);
			let candidates = [(origin, direction), (next, from), (relative(next, from), opposite(direction))];
			let count = if same_space_only {
				1
			} else {
				3
			};
			for (index, (pos, face)) in candidates.into_iter().take(count).enumerate() {
				if let Some(state) = vein_spread_state(region, origin, pos, face, vein_default(), index == 2) {
					set(region, pos, state);
					break;
				}
			}
		}
	}
}

fn place_sculk(region: &mut Region, random: &mut impl RandomSource, pos: Pos, state: i32) -> bool {
	static REPLACEABLE: OnceLock<BlockSet> = OnceLock::new();
	let replaceable = REPLACEABLE.get_or_init(|| BlockSet::tag("minecraft:sculk_replaceable_world_gen"));
	let mut faces = ALL_FACES;
	shuffle(&mut faces, random);
	for face in faces {
		let target = relative(pos, face);
		if has_face(state, face) && replaceable.contains(block(region, target)) {
			set(region, target, SCULK);
			spread_all(region, target, SCULK, false);
			for side in ALL_FACES {
				if side != opposite(face) {
					let neighbor = relative(target, side);
					discharge(region, neighbor, block(region, neighbor));
				}
			}
			return true;
		}
	}
	false
}

fn discharge(region: &mut Region, pos: Pos, mut state: i32) {
	if !vein(state) {
		return;
	}
	for face in ALL_FACES {
		if has_face(state, face) && block(region, relative(pos, face)) == SCULK {
			state = with_property(state, face_name(face), "false").unwrap_or(state);
		}
	}
	if !ALL_FACES.into_iter().any(|face| has_face(state, face)) {
		state = if Fluid::of(block(region, pos)) == Fluid::Empty {
			AIR
		} else {
			WATER
		};
	}
	set(region, pos, state);
}

fn use_sculk_charge(region: &mut Region, random: &mut impl RandomSource, pos: Pos, origin: Pos, charge: i32) -> i32 {
	if random.next_int_bounded(5) != 0 {
		return charge;
	}
	let distance = distance_squared(pos, origin);
	if distance >= 1.0 && can_grow(region, pos) {
		if random.next_int_bounded(50) < charge {
			let target = relative(pos, Top);
			let growth = if random.next_int_bounded(11) == 0 {
				let state = default_state("minecraft:sculk_shrieker").unwrap_or(SCULK_SHRIEKER);
				with_property(state, "can_summon", "true").unwrap_or(state)
			} else {
				default_state("minecraft:sculk_sensor").unwrap_or(SCULK_SENSOR)
			};
			set(region, target, with_waterlogged(growth, Fluid::of(block(region, target)) != Fluid::Empty));
		}
		return (charge - 50).max(0);
	}
	if random.next_int_bounded(10) == 0 {
		let outer = distance.sqrt() as f32 - 1.0;
		let factor = (outer * outer / 529.0).min(1.0);
		charge
			- if distance < 1.0 {
				1
			} else {
				(charge as f32 * factor * 0.5) as i32
			}
			.max(1)
	} else {
		charge
	}
}

fn can_grow(region: &Region, pos: Pos) -> bool {
	static INHIBITORS: OnceLock<BlockSet> = OnceLock::new();
	let above = block(region, relative(pos, Top));
	if !is_air(above) && !source_water(above) {
		return false;
	}
	let inhibitors = INHIBITORS.get_or_init(|| BlockSet::tag("minecraft:sculk_growth_inhibitors"));
	let mut count = 0;
	for dz in -4..=4 {
		for dy in 0..=2 {
			for dx in -4..=4 {
				if inhibitors.contains(block(region, add(pos, (dx, dy, dz)))) {
					count += 1;
					if count > 2 {
						return false;
					}
				}
			}
		}
	}
	true
}

fn find_transfer(region: &Region, random: &mut impl RandomSource, pos: Pos, origin: Pos) -> Option<Pos> {
	static SUBSTRATE: OnceLock<BlockSet> = OnceLock::new();
	// BlockPos.betweenClosed iterates X first, then Y, then Z.
	const OFFSETS: [Pos; 18] = [
		(0, -1, -1),
		(-1, 0, -1),
		(0, 0, -1),
		(1, 0, -1),
		(0, 1, -1),
		(-1, -1, 0),
		(0, -1, 0),
		(1, -1, 0),
		(-1, 0, 0),
		(1, 0, 0),
		(-1, 1, 0),
		(0, 1, 0),
		(1, 1, 0),
		(0, -1, 1),
		(-1, 0, 1),
		(0, 0, 1),
		(1, 0, 1),
		(0, 1, 1),
	];
	let substrate = SUBSTRATE.get_or_init(|| BlockSet::tag("minecraft:sculk_replaceable"));
	let mut offsets = OFFSETS;
	shuffle(&mut offsets, random);
	let mut transfer = None;
	for offset in offsets {
		let target = add(pos, offset);
		let dx = target.0 - origin.0;
		let dz = target.2 - origin.2;
		let state = block(region, target);
		if dx * dx + dz * dz > 144 || !is_sculk_behaviour(state) || !unobstructed(region, pos, offset) {
			continue;
		}
		transfer = Some(target);
		if vein(state) && ALL_FACES.into_iter().any(|face| has_face(state, face) && substrate.contains(block(region, relative(target, face)))) {
			break;
		}
	}
	transfer
}

fn unobstructed(region: &Region, from: Pos, (dx, dy, dz): Pos) -> bool {
	if dx.abs() + dy.abs() + dz.abs() == 1 {
		return true;
	}
	ALL_FACES.into_iter().any(|face| {
		let (x, y, z) = face_offset(face);
		x * dx + y * dy + z * dz > 0 && !can_attach(region, from, face)
	})
}
