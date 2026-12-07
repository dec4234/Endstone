//! Ground patches in caves and the root system that connects a surface feature to a cave.

use super::placement::{IntProvider, PlacedFeature, Pos, place_nested};
use super::predicate::{BlockPredicate, BlockSet, Fluid, is_solid};
use super::provider::PlantStateProvider;
use super::vegetation::{HORIZONTAL, block, can_survive, relative, set, water_at, with_waterlogged};
use super::{HeightmapType, Region};
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use sandstone::protocol::game::world::block_states::WATER;
use sandstone::protocol::packets::packet_parts::block::BlockFace::{self, Bottom, Top};
use scaffolding_core::instance::block::{block_index, face_offset, is_air, opposite};
use scaffolding_core::instance::placement::is_face_sturdy;

#[derive(Debug, Clone, PartialEq)]
pub struct VegetationPatch {
	pub replaceable: BlockSet,
	pub ground: PlantStateProvider,
	pub vegetation: Box<PlacedFeature>,
	pub surface: BlockFace,
	pub depth: IntProvider,
	pub extra_bottom_chance: f32,
	pub vertical_range: i32,
	pub vegetation_chance: f32,
	pub radius: IntProvider,
	pub extra_edge_chance: f32,
	pub waterlogged: bool,
}

impl VegetationPatch {
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos) -> bool {
		let rx = self.radius.sample(random) + 1;
		let rz = self.radius.sample(random) + 1;
		let away = opposite(self.surface);
		let mut ground = Vec::new();
		for dx in -rx..=rx {
			for dz in -rz..=rz {
				let (edge_x, edge_z) = (dx.abs() == rx, dz.abs() == rz);
				if edge_x && edge_z {
					continue;
				}
				if (edge_x || edge_z) && (self.extra_edge_chance == 0.0 || random.next_float() > self.extra_edge_chance) {
					continue;
				}
				let mut candidate = (x + dx, y, z + dz);
				for _ in 0..self.vertical_range {
					if !is_air(block(region, candidate)) {
						break;
					}
					candidate = relative(candidate, self.surface);
				}
				for _ in 0..self.vertical_range {
					if is_air(block(region, candidate)) {
						break;
					}
					candidate = relative(candidate, away);
				}
				let surface = relative(candidate, self.surface);
				if !is_air(block(region, candidate)) || !is_face_sturdy(block(region, surface), away) {
					continue;
				}
				let depth = self.depth.sample(random) + i32::from(self.extra_bottom_chance > 0.0 && random.next_float() < self.extra_bottom_chance);
				if self.place_ground(region, random, surface, depth) {
					ground.push(surface);
				}
			}
		}
		order_patch(&mut ground);
		if self.waterlogged {
			ground.retain(|&pos| HORIZONTAL.into_iter().chain([Bottom]).all(|face| is_face_sturdy(block(region, relative(pos, face)), opposite(face))));
			// The waterlogged patch builds a second HashSet from the first set's iteration.
			order_patch(&mut ground);
			for &pos in &ground {
				set(region, pos, WATER);
			}
		}
		for &pos in &ground {
			if self.vegetation_chance <= 0.0 || random.next_float() >= self.vegetation_chance {
				continue;
			}
			let origin = if self.waterlogged {
				relative(pos, Bottom)
			} else {
				pos
			};
			if place_nested(&self.vegetation, region, random, relative(origin, away)) && self.waterlogged {
				set(region, pos, with_waterlogged(block(region, pos), true));
			}
		}
		!ground.is_empty()
	}

	fn place_ground(&self, region: &mut Region, random: &mut WorldgenRandom, mut pos: Pos, depth: i32) -> bool {
		for layer in 0..depth {
			let Some(target) = self.ground.sample(region, random, pos) else { return layer != 0 };
			let existing = block(region, pos);
			if block_index(existing) == block_index(target) {
				continue;
			}
			if !self.replaceable.contains(existing) {
				return layer != 0;
			}
			set(region, pos, target);
			pos = relative(pos, self.surface);
		}
		true
	}
}

/// Vanilla iterates a Java HashSet of BlockPos when assigning vegetation random draws.
/// Stable bucket order preserves insertion order for collisions in the patch.
fn order_patch(positions: &mut [Pos]) {
	let capacity = (positions.len().saturating_mul(4).div_ceil(3)).next_power_of_two().max(16);
	positions.sort_by_key(|&(x, y, z)| {
		let hash = (y.wrapping_add(z.wrapping_mul(31)).wrapping_mul(31).wrapping_add(x)) as u32;
		((hash ^ (hash >> 16)) as usize) & (capacity - 1)
	});
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootSystem {
	pub tree: Box<PlacedFeature>,
	pub required_space: i32,
	pub level_test_distance: i32,
	pub max_level_deviation: i32,
	pub root_radius: i32,
	pub root_attempts: i32,
	pub root_replaceable: BlockSet,
	pub root_state: PlantStateProvider,
	pub max_height: i32,
	pub hanging_radius: i32,
	pub hanging_span: i32,
	pub hanging_attempts: i32,
	pub hanging_state: PlantStateProvider,
	pub allowed_water: i32,
	pub allowed_tree_position: BlockPredicate,
}

impl RootSystem {
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		if !is_air(block(region, origin)) {
			return false;
		}
		if self.place_tree_and_dirt(region, random, origin) {
			let (x, y, z) = origin;
			for _ in 0..self.hanging_attempts {
				let pos = (x + spread(random, self.hanging_radius), y + spread(random, self.hanging_span), z + spread(random, self.hanging_radius));
				if is_air(block(region, pos)) {
					if let Some(state) = self.hanging_state.sample(region, random, pos) {
						if can_survive(state, region, pos) && is_face_sturdy(block(region, relative(pos, Top)), Bottom) {
							set(region, pos, state);
						}
					}
				}
			}
		}
		true
	}

	fn place_tree_and_dirt(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos) -> bool {
		for dy in 0..self.max_height {
			let tree_y = y + dy + 1;
			let pos = (x, tree_y, z);
			if region.height_at(HeightmapType::WorldSurface, x, z) < tree_y {
				return false;
			}
			if !self.allowed_tree_position.test(region, pos) || !self.space_for_tree(region, pos) {
				continue;
			}
			let below = block(region, relative(pos, Bottom));
			if matches!(Fluid::of(below), Fluid::Lava | Fluid::FlowingLava) || !is_solid(below) {
				return false;
			}
			if place_nested(&self.tree, region, random, pos) {
				for root_y in y..y + dy {
					for _ in 0..self.root_attempts {
						let root = (x + spread(random, self.root_radius), root_y, z + spread(random, self.root_radius));
						if self.root_replaceable.contains(block(region, root)) {
							if let Some(state) = self.root_state.sample(region, random, root) {
								set(region, root, state);
							}
						}
					}
				}
				return true;
			}
		}
		false
	}

	fn space_for_tree(&self, region: &Region, (x, y, z): Pos) -> bool {
		let vertical = (1..=self.required_space).all(|dy| {
			let state = block(region, (x, y + dy, z));
			is_air(state) || (dy <= self.allowed_water + 1 && water_at(state))
		});
		vertical
			&& (self.level_test_distance <= 0
				|| HORIZONTAL.into_iter().all(|face| {
					let (dx, _, dz) = face_offset(face);
					let (x, z) = (x + dx * self.level_test_distance, z + dz * self.level_test_distance);
					!is_air(block(region, (x, y - self.max_level_deviation, z))) && is_air(block(region, (x, y + self.max_level_deviation, z)))
				}))
	}
}

fn spread(random: &mut impl RandomSource, radius: i32) -> i32 {
	if radius <= 0 {
		return 0;
	}
	random.next_int_bounded(radius) - random.next_int_bounded(radius)
}
