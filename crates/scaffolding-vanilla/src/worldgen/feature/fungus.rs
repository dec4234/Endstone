//! `huge_fungus`: the huge crimson and warped fungi of the Nether forests (vanilla 26.3
//! `HugeFungusFeature`, not planted).

use super::Region;
use super::placement::{Pos, mth_next_int};
use super::predicate::BlockPredicate;
use super::vegetation::replaceable;
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use sandstone::protocol::game::world::block_states::AIR;
use scaffolding_core::instance::block::{block_index, default_state, with_property};

/// A huge fungus: a stem and a hat, with shroomlights and, below a nether wart hat, weeping vines.
#[derive(Debug, Clone, PartialEq)]
pub struct HugeFungus {
	/// The block below the origin (the nylium).
	pub valid_base: i32,
	pub stem: i32,
	pub hat: i32,
	pub decor: i32,
	/// The plants that the stem replaces.
	pub replaceable_blocks: BlockPredicate,
}

fn same_block(a: i32, b: i32) -> bool {
	block_index(a).is_some_and(|i| block_index(b) == Some(i))
}

impl HugeFungus {
	/// `HugeFungusFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
		let (x, y, z) = origin;
		if !same_block(region.block(x, y - 1, z), self.valid_base) {
			return false;
		}
		let mut height = mth_next_int(random, 4, 13);
		if random.next_int_bounded(12) == 0 {
			height *= 2;
		}
		// `chunkGenerator.getGenDepth()`.
		if y + height + 1 >= region.context().height {
			return false;
		}
		let huge = random.next_float() < 0.06;
		region.set_block(x, y, z, AIR);
		self.place_stem(region, random, origin, height, huge);
		self.place_hat(region, random, origin, height, huge);
		true
	}

	/// `isReplaceable`: a replaceable block, or one of the plants if `plants` is true.
	fn is_replaceable(&self, region: &Region, pos: Pos, plants: bool) -> bool {
		replaceable(region.block(pos.0, pos.1, pos.2)) || (plants && self.replaceable_blocks.test(region, pos))
	}

	fn place_stem(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos, height: i32, huge: bool) {
		let radius = i32::from(huge);
		for dx in -radius..=radius {
			for dz in -radius..=radius {
				let corner = huge && dx.abs() == radius && dz.abs() == radius;
				for dy in 0..height {
					let pos = (x + dx, y + dy, z + dz);
					if !self.is_replaceable(region, pos, true) {
						continue;
					}
					if !corner || random.next_float() < 0.1 {
						region.set_block(pos.0, pos.1, pos.2, self.stem);
					}
				}
			}
		}
	}

	fn place_hat(&self, region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos, height: i32, huge: bool) {
		let vines = default_state("minecraft:nether_wart_block").is_some_and(|wart| same_block(self.hat, wart));
		let hat_height = (random.next_int_bounded(1 + height / 3) + 5).min(height);
		let hat_start = height - hat_height;
		for dy in hat_start..=height {
			let mut radius = if dy < height - random.next_int_bounded(3) {
				2
			} else {
				1
			};
			if hat_height > 8 && dy < hat_start + 4 {
				radius = 3;
			}
			if huge {
				radius += 1;
			}
			for dx in -radius..=radius {
				for dz in -radius..=radius {
					let edge_x = dx == -radius || dx == radius;
					let edge_z = dz == -radius || dz == radius;
					let inside = !edge_x && !edge_z && dy != height;
					let corner = edge_x && edge_z;
					let bottom = dy < hat_start + 3;
					let pos = (x + dx, y + dy, z + dz);
					if !self.is_replaceable(region, pos, false) {
						continue;
					}
					if bottom {
						if !inside {
							self.place_hat_drop_block(region, random, pos, vines);
						}
					} else if inside {
						self.place_hat_block(
							region,
							random,
							pos,
							0.1,
							0.2,
							if vines {
								0.1
							} else {
								0.0
							},
						);
					} else if corner {
						self.place_hat_block(
							region,
							random,
							pos,
							0.01,
							0.7,
							if vines {
								0.083
							} else {
								0.0
							},
						);
					} else {
						self.place_hat_block(
							region,
							random,
							pos,
							5.0e-4,
							0.98,
							if vines {
								0.07
							} else {
								0.0
							},
						);
					}
				}
			}
		}
	}

	fn place_hat_block(&self, region: &mut Region, random: &mut WorldgenRandom, pos: Pos, decor: f32, hat: f32, vines: f32) {
		if random.next_float() < decor {
			region.set_block(pos.0, pos.1, pos.2, self.decor);
		} else if random.next_float() < hat {
			region.set_block(pos.0, pos.1, pos.2, self.hat);
			if random.next_float() < vines {
				place_weeping_vines(region, random, pos);
			}
		}
	}

	fn place_hat_drop_block(&self, region: &mut Region, random: &mut WorldgenRandom, pos: Pos, vines: bool) {
		if same_block(region.block(pos.0, pos.1 - 1, pos.2), self.hat) {
			region.set_block(pos.0, pos.1, pos.2, self.hat);
		} else if f64::from(random.next_float()) < 0.15 {
			region.set_block(pos.0, pos.1, pos.2, self.hat);
			if vines && random.next_int_bounded(11) == 0 {
				place_weeping_vines(region, random, pos);
			}
		}
	}
}

/// `tryPlaceWeepingVines`: a column of weeping vines below a hat block, if the block below is air.
fn place_weeping_vines(region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos) {
	let y = y - 1;
	if !region.is_empty(x, y, z) {
		return;
	}
	let mut height = mth_next_int(random, 1, 5);
	if random.next_int_bounded(7) == 0 {
		height *= 2;
	}
	let (Some(head), Some(plant)) = (default_state("minecraft:weeping_vines"), default_state("minecraft:weeping_vines_plant")) else {
		return;
	};
	// `placeWeepingVinesColumn` with ages 23 to 25.
	for i in 0..=height {
		let py = y - i;
		if region.is_empty(x, py, z) {
			if i == height || !region.is_empty(x, py - 1, z) {
				let age = mth_next_int(random, 23, 25).to_string();
				region.set_block(x, py, z, with_property(head, "age", &age).unwrap_or(head));
				break;
			}
			region.set_block(x, py, z, plant);
		}
	}
}
