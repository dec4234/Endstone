//! Glow lichen and sculk vein placement, including the first step of multiface spreading.

use super::Region;
use super::placement::Pos;
use super::predicate::{BlockSet, Fluid};
use super::vegetation::{HORIZONTAL, block, relative, replaceable, set, with_waterlogged};
use crate::worldgen::random::RandomSource;
use sandstone::protocol::packets::packet_parts::block::BlockFace::{self, Bottom, Top};
use scaffolding_core::instance::block::{ALL_FACES, block_name, face_name, is_air, opposite, property, with_property};
use scaffolding_core::instance::placement::is_face_sturdy;

#[derive(Debug, Clone, PartialEq)]
pub struct MultifaceGrowth {
	pub state: i32,
	pub search_range: i32,
	pub floor: bool,
	pub ceiling: bool,
	pub walls: bool,
	pub spread_chance: f32,
	pub supports: BlockSet,
}

impl MultifaceGrowth {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		if !air_or_water(block(region, origin)) {
			return false;
		}
		let mut directions = Vec::with_capacity(6);
		if self.ceiling {
			directions.push(Top);
		}
		if self.floor {
			directions.push(Bottom);
		}
		if self.walls {
			directions.extend(HORIZONTAL);
		}
		let mut shuffled = directions.clone();
		shuffle(&mut shuffled, random);
		if self.try_place(region, random, origin, &shuffled) {
			return true;
		}
		for direction in shuffled {
			let mut faces: Vec<_> = directions.iter().copied().filter(|&face| face != opposite(direction)).collect();
			shuffle(&mut faces, random);
			// Vanilla computes this position from the origin on every search iteration.
			// Each unsuccessful iteration leaves the region and random unchanged.
			let pos = relative(origin, direction);
			let existing = block(region, pos);
			if self.search_range > 0 && (air_or_water(existing) || self.same_block(existing)) && self.try_place(region, random, pos, &faces) {
				return true;
			}
		}
		false
	}

	fn try_place(&self, region: &mut Region, random: &mut impl RandomSource, pos: Pos, faces: &[BlockFace]) -> bool {
		for &face in faces {
			if !self.supports.contains(block(region, relative(pos, face))) {
				continue;
			}
			let Some(state) = self.state_for_face(region, pos, face) else { return false };
			set(region, pos, state);
			region.mark_post_processing(pos.0, pos.1, pos.2);
			if random.next_float() < self.spread_chance {
				self.spread(region, random, pos, state, face);
			}
			return true;
		}
		false
	}

	fn state_for_face(&self, region: &Region, pos: Pos, face: BlockFace) -> Option<i32> {
		state_for_face(region, pos, face, self.state)
	}

	fn same_block(&self, state: i32) -> bool {
		block_name(state) == block_name(self.state)
	}

	fn spread(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos, source: i32, from: BlockFace) {
		let mut directions = ALL_FACES;
		shuffle(&mut directions, random);
		let sculk = block_name(source) == Some("minecraft:sculk_vein");
		for direction in directions {
			if direction == from || direction == opposite(from) || property(source, face_name(direction)) == Some("true") {
				continue;
			}
			let next = relative(origin, direction);
			for (index, (pos, face)) in [(origin, direction), (next, from), (relative(next, from), opposite(direction))].into_iter().enumerate() {
				let old = block(region, pos);
				let state = if sculk {
					vein_spread_state(region, origin, pos, face, self.state, index == 2)
				} else if can_replace(old, self.state) {
					self.state_for_face(region, pos, face)
				} else {
					None
				};
				if let Some(state) = state {
					region.mark_post_processing(pos.0, pos.1, pos.2);
					set(region, pos, state);
					return;
				}
			}
		}
	}
}

fn can_replace(old: i32, state: i32) -> bool {
	is_air(old) || block_name(old) == block_name(state) || (block_name(old) == Some("minecraft:water") && Fluid::of(old) == Fluid::Water)
}

fn state_for_face(region: &Region, pos: Pos, face: BlockFace, default: i32) -> Option<i32> {
	if !is_face_sturdy(block(region, relative(pos, face)), opposite(face)) {
		return None;
	}
	let old = block(region, pos);
	let state = if block_name(old) == block_name(default) {
		if property(old, face_name(face)) == Some("true") {
			return None;
		}
		old
	} else {
		with_waterlogged(default, Fluid::of(old) == Fluid::Water)
	};
	with_property(state, face_name(face), "true")
}

pub(super) fn vein_spread_state(region: &Region, origin: Pos, pos: Pos, face: BlockFace, vein: i32, wraps_corner: bool) -> Option<i32> {
	let old = block(region, pos);
	let support = block(region, relative(pos, face));
	if matches!(block_name(support), Some("minecraft:sculk" | "minecraft:sculk_catalyst" | "minecraft:moving_piston"))
		|| (wraps_corner && is_face_sturdy(block(region, relative(origin, opposite(face))), face))
		|| !matches!(Fluid::of(old), Fluid::Empty | Fluid::Water)
		|| matches!(block_name(old), Some("minecraft:fire" | "minecraft:soul_fire"))
		|| !(can_replace(old, vein) || replaceable(old))
	{
		return None;
	}
	state_for_face(region, pos, face, vein)
}

fn air_or_water(state: i32) -> bool {
	is_air(state) || block_name(state) == Some("minecraft:water")
}

pub(super) fn shuffle<T>(values: &mut [T], random: &mut impl RandomSource) {
	for len in (2..=values.len()).rev() {
		let index = random.next_int_bounded(len as i32) as usize;
		values.swap(len - 1, index);
	}
}
