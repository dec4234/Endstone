//! `LakeFeature`: a cavity formed from overlapping ellipsoids, with a fluid floor and a barrier.

use super::Region;
use super::placement::Pos;
use super::predicate::{BlockPredicate, Fluid, is_solid};
use super::simple::{StateProvider, should_freeze};
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{CAVE_AIR, ICE};
use scaffolding_core::instance::block::{block_name, is_air};
use scaffolding_core::instance::generator::biome_name;

#[derive(Debug, Clone, PartialEq)]
pub struct Lake {
	pub fluid: StateProvider,
	pub barrier: StateProvider,
	pub can_place: BlockPredicate,
	pub can_replace_with_air_or_fluid: BlockPredicate,
	pub can_replace_with_barrier: BlockPredicate,
}

const WIDTH: usize = 16;
const HEIGHT: usize = 8;
const VOLUME: usize = WIDTH * WIDTH * HEIGHT;
const FLUID_HEIGHT: usize = 4;

fn index(x: usize, y: usize, z: usize) -> usize {
	(x * WIDTH + z) * HEIGHT + y
}

fn cavity(random: &mut impl RandomSource) -> [bool; VOLUME] {
	let mut grid = [false; VOLUME];
	for _ in 0..random.next_int_bounded(4) + 4 {
		let xr = random.next_double() * 6.0 + 3.0;
		let yr = random.next_double() * 4.0 + 2.0;
		let zr = random.next_double() * 6.0 + 3.0;
		let xp = random.next_double() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
		let yp = random.next_double() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
		let zp = random.next_double() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;
		for x in 1..WIDTH - 1 {
			for z in 1..WIDTH - 1 {
				for y in 1..HEIGHT - 1 {
					let dx = (x as f64 - xp) / (xr / 2.0);
					let dy = (y as f64 - yp) / (yr / 2.0);
					let dz = (z as f64 - zp) / (zr / 2.0);
					if dx * dx + dy * dy + dz * dz < 1.0 {
						grid[index(x, y, z)] = true;
					}
				}
			}
		}
	}
	grid
}

fn is_boundary(grid: &[bool; VOLUME], x: usize, y: usize, z: usize) -> bool {
	!grid[index(x, y, z)]
		&& (x + 1 < WIDTH && grid[index(x + 1, y, z)]
			|| x > 0 && grid[index(x - 1, y, z)]
			|| z + 1 < WIDTH && grid[index(x, y, z + 1)]
			|| z > 0 && grid[index(x, y, z - 1)]
			|| y + 1 < HEIGHT && grid[index(x, y + 1, z)]
			|| y > 0 && grid[index(x, y - 1, z)])
}

impl Lake {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): Pos) -> bool {
		if y <= region.min_y() + 4 {
			return false;
		}
		let origin = (x - 8, y - 4, z - 8);
		let offset = |x, y, z| (origin.0 + x as i32, origin.1 + y as i32, origin.2 + z as i32);
		let grid = cavity(random);
		let fluid = self.fluid.state(region, origin);
		let cells = || (0..WIDTH).flat_map(|x| (0..WIDTH).flat_map(move |z| (0..HEIGHT).map(move |y| (x, y, z))));

		for (x, y, z) in cells().filter(|&(x, y, z)| is_boundary(&grid, x, y, z)) {
			let pos = offset(x, y, z);
			let state = region.block(pos.0, pos.1, pos.2);
			if (y >= FLUID_HEIGHT && matches!(block_name(state), Some("minecraft:water" | "minecraft:lava" | "minecraft:bubble_column")))
				|| (y < FLUID_HEIGHT && state != fluid && !is_solid(state))
				|| !self.can_place.test(region, pos)
			{
				return false;
			}
		}
		for (x, y, z) in cells().filter(|&(x, y, z)| grid[index(x, y, z)]) {
			let pos = offset(x, y, z);
			if self.can_replace_with_air_or_fluid.test(region, pos) {
				region.set_block(
					pos.0,
					pos.1,
					pos.2,
					if y >= FLUID_HEIGHT {
						CAVE_AIR
					} else {
						fluid
					},
				);
				if y >= FLUID_HEIGHT {
					// The air block tick of vanilla does nothing.
					region.mark_above_for_post_processing(pos.0, pos.1, pos.2);
				}
			}
		}

		let barrier = self.barrier.state(region, origin);
		if !is_air(barrier) {
			for (x, y, z) in cells().filter(|&(x, y, z)| is_boundary(&grid, x, y, z)) {
				if y >= FLUID_HEIGHT && random.next_int_bounded(2) == 0 {
					continue;
				}
				let pos = offset(x, y, z);
				if is_solid(region.block(pos.0, pos.1, pos.2)) && self.can_replace_with_barrier.test(region, pos) {
					region.set_block(pos.0, pos.1, pos.2, barrier);
					region.mark_above_for_post_processing(pos.0, pos.1, pos.2);
				}
			}
		}
		if matches!(Fluid::of(fluid), Fluid::Water | Fluid::FlowingWater) {
			for x in 0..WIDTH {
				for z in 0..WIDTH {
					let pos = offset(x, FLUID_HEIGHT, z);
					if biome_name(region.biome(pos.0, pos.1, pos.2)).is_some_and(|biome| should_freeze(region, biome, pos.0, pos.1, pos.2)) && self.can_replace_with_air_or_fluid.test(region, pos) {
						region.set_block(pos.0, pos.1, pos.2, ICE);
					}
				}
			}
		}
		true
	}
}
