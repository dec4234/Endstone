//! `OreFeature` and `ScatteredOreFeature`.

use super::predicate::RuleTest;
use super::{HeightmapType, Region};
use crate::worldgen::carver::mth_sin;
use crate::worldgen::random::{RandomSource, WorldgenRandom};

/// The configuration of `ore` and `scattered_ore`: the targets (a rule test and the ore state),
/// the size, and `discard_chance_on_air_exposure`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ore {
	pub targets: Vec<(RuleTest, i32)>,
	pub size: i32,
	pub discard_chance: f32,
}

/// The six neighbors of a block (`Direction.values()`).
const NEIGHBORS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];

impl Ore {
	/// `AbstractOreFeature.canPlaceOre`.
	fn can_place(&self, region: &Region, state: i32, target: &RuleTest, pos: (i32, i32, i32), random: &mut WorldgenRandom) -> bool {
		if !target.test(state, pos.1, random) {
			return false;
		}
		// `shouldSkipAirCheck`.
		let skip = if self.discard_chance <= 0.0 {
			true
		} else if self.discard_chance >= 1.0 {
			false
		} else {
			random.next_float() >= self.discard_chance
		};
		if skip {
			return true;
		}
		!NEIGHBORS.iter().any(|(dx, dy, dz)| region.is_empty(pos.0 + dx, pos.1 + dy, pos.2 + dz))
	}

	/// `OreFeature.place`.
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
		let (ox, oy, oz) = origin;
		let dir = random.next_float() * std::f32::consts::PI;
		let spread_xy = self.size as f32 / 8.0;
		let max_radius = ((self.size as f32 / 16.0 * 2.0 + 1.0) / 2.0).ceil() as i32;
		let (sin, cos) = ((dir as f64).sin(), (dir as f64).cos());
		let x0 = ox as f64 + sin * spread_xy as f64;
		let x1 = ox as f64 - sin * spread_xy as f64;
		let z0 = oz as f64 + cos * spread_xy as f64;
		let z1 = oz as f64 - cos * spread_xy as f64;
		let y0 = (oy + random.next_int_bounded(3) - 2) as f64;
		let y1 = (oy + random.next_int_bounded(3) - 2) as f64;
		let spread_ceil = spread_xy.ceil() as i32;
		let x_start = ox - spread_ceil - max_radius;
		let y_start = oy - 2 - max_radius;
		let z_start = oz - spread_ceil - max_radius;
		let size_xz = 2 * (spread_ceil + max_radius);
		let size_y = 2 * (2 + max_radius);
		for x in x_start..=x_start + size_xz {
			for z in z_start..=z_start + size_xz {
				if y_start <= region.height_at(HeightmapType::OceanFloorWg, x, z) {
					return self.do_place(region, random, [x0, x1, z0, z1, y0, y1], x_start, y_start, z_start, size_xz, size_y);
				}
			}
		}
		false
	}

	/// `OreFeature.doPlace`. The ore blocks go into the sections directly, so the heightmaps do not
	/// change.
	#[allow(clippy::too_many_arguments)]
	fn do_place(&self, region: &mut Region, random: &mut WorldgenRandom, ends: [f64; 6], x_start: i32, y_start: i32, z_start: i32, size_xz: i32, size_y: i32) -> bool {
		let [x0, x1, z0, z1, y0, y1] = ends;
		let size = self.size as usize;
		let mut data = vec![0.0f64; size * 4];
		let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
		for i in 0..size {
			let step = i as f32 / self.size as f32;
			let xx = lerp(step as f64, x0, x1);
			let yy = lerp(step as f64, y0, y1);
			let zz = lerp(step as f64, z0, z1);
			let ss = random.next_double() * self.size as f64 / 16.0;
			let r = ((mth_sin((std::f32::consts::PI * step) as f64) + 1.0) as f64 * ss + 1.0) / 2.0;
			data[i * 4] = xx;
			data[i * 4 + 1] = yy;
			data[i * 4 + 2] = zz;
			data[i * 4 + 3] = r;
		}
		for i1 in 0..size.saturating_sub(1) {
			if data[i1 * 4 + 3] <= 0.0 {
				continue;
			}
			for i2 in i1 + 1..size {
				if data[i2 * 4 + 3] <= 0.0 {
					continue;
				}
				let dx = data[i1 * 4] - data[i2 * 4];
				let dy = data[i1 * 4 + 1] - data[i2 * 4 + 1];
				let dz = data[i1 * 4 + 2] - data[i2 * 4 + 2];
				let dr = data[i1 * 4 + 3] - data[i2 * 4 + 3];
				if dr * dr > dx * dx + dy * dy + dz * dz {
					if dr > 0.0 {
						data[i2 * 4 + 3] = -1.0;
					} else {
						data[i1 * 4 + 3] = -1.0;
					}
				}
			}
		}

		let mut placed = 0;
		// `BitSet` grows as needed. The largest index is at the far corner of the box.
		let mut tested = vec![false; (size_xz + size_y * size_xz + size_xz * size_xz * size_y).max(0) as usize + 1];
		let (min_y, max_y) = (region.min_y(), region.min_y() + region.height());
		for i in 0..size {
			let r = data[i * 4 + 3];
			if r < 0.0 {
				continue;
			}
			let (xx, yy, zz) = (data[i * 4], data[i * 4 + 1], data[i * 4 + 2]);
			let x_min = ((xx - r).floor() as i32).max(x_start);
			let y_min = ((yy - r).floor() as i32).max(y_start);
			let z_min = ((zz - r).floor() as i32).max(z_start);
			let x_max = ((xx + r).floor() as i32).max(x_min);
			let y_max = ((yy + r).floor() as i32).max(y_min);
			let z_max = ((zz + r).floor() as i32).max(z_min);
			for x in x_min..=x_max {
				let xd = (x as f64 + 0.5 - xx) / r;
				if xd * xd >= 1.0 {
					continue;
				}
				for y in y_min..=y_max {
					let yd = (y as f64 + 0.5 - yy) / r;
					if xd * xd + yd * yd >= 1.0 {
						continue;
					}
					for z in z_min..=z_max {
						let zd = (z as f64 + 0.5 - zz) / r;
						if xd * xd + yd * yd + zd * zd >= 1.0 || y < min_y || y >= max_y {
							continue;
						}
						let index = (x - x_start + (y - y_start) * size_xz + (z - z_start) * size_xz * size_y) as usize;
						if index >= tested.len() || tested[index] {
							continue;
						}
						tested[index] = true;
						if !region.can_write(x, z) {
							continue;
						}
						let state = region.block(x, y, z);
						for (target, ore) in &self.targets {
							if self.can_place(region, state, target, (x, y, z), random) {
								region.set_block_raw(x, y, z, *ore);
								placed += 1;
								break;
							}
						}
					}
				}
			}
		}
		placed > 0
	}

	/// `ScatteredOreFeature.place`.
	pub fn place_scattered(&self, region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
		let tries = random.next_int_bounded(self.size + 1);
		for i in 0..tries {
			let max = i.min(7);
			let mut offset = || java_round((random.next_float() - random.next_float()) * max as f32);
			let (dx, dy, dz) = (offset(), offset(), offset());
			let pos = (origin.0 + dx, origin.1 + dy, origin.2 + dz);
			let state = region.block(pos.0, pos.1, pos.2);
			for (target, ore) in &self.targets {
				if self.can_place(region, state, target, pos, random) {
					region.set_block(pos.0, pos.1, pos.2, *ore);
					break;
				}
			}
		}
		true
	}
}

/// `Math.round(float)`: the nearest integer, with halves up.
fn java_round(value: f32) -> i32 {
	let floor = value.floor();
	if value - floor >= 0.5 {
		floor as i32 + 1
	} else {
		floor as i32
	}
}
