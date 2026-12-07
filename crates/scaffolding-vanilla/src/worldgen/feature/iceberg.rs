//! The round and elliptical shapes, smoothing, and cutouts of `IcebergFeature`.

use super::Region;
use super::placement::Pos;
use super::simple::SIDES;
use crate::worldgen::overworld::SEA_LEVEL;
use crate::worldgen::random::RandomSource;
use sandstone::protocol::game::world::block_states::{AIR, BLUE_ICE, ICE, PACKED_ICE, SNOW_BLOCK, WATER};
use scaffolding_core::instance::block::{block_name, is_air};
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Debug, Clone, PartialEq)]
pub struct Iceberg {
	pub state: i32,
}

struct Shape {
	ellipse: bool,
	a: i32,
	c: i32,
	angle: f64,
	width: i32,
	snow_on_top: bool,
}

impl Iceberg {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, (x, _, z): Pos) -> bool {
		let origin = (x, SEA_LEVEL, z);
		let snow_on_top = random.next_double() > 0.7;
		let angle = random.next_double() * TAU;
		let a = 11 - random.next_int_bounded(5);
		let c = 3 + random.next_int_bounded(3);
		let ellipse = random.next_double() > 0.7;
		let mut above = if ellipse {
			random.next_int_bounded(6) + 6
		} else {
			random.next_int_bounded(15) + 3
		};
		if !ellipse && random.next_double() > 0.9 {
			above += random.next_int_bounded(19) + 7;
		}
		let below = (above + random.next_int_bounded(11)).min(18);
		let width = (above + random.next_int_bounded(7) - random.next_int_bounded(5)).min(11);
		let shape = Shape {
			ellipse,
			a,
			c,
			angle,
			width,
			snow_on_top,
		};
		let extent = if ellipse {
			a
		} else {
			11
		};

		for dx in -extent..extent {
			for dz in -extent..extent {
				for dy in 0..above {
					let radius = if ellipse {
						ellipse_radius(dy, above, width)
					} else {
						round_radius(random, dy, above, width)
					};
					if ellipse || dx < radius {
						self.place_block(region, random, origin, (dx, dy, dz), &shape, above, radius, extent);
					}
				}
			}
		}
		shape.smooth(region, origin, above);

		for dx in -extent..extent {
			for dz in -extent..extent {
				for dy in (1 - below..=-1).rev() {
					let a = if ellipse {
						(extent as f32 * (1.0 - (dy * dy) as f32 / (below as f32 * 8.0))).ceil() as i32
					} else {
						extent
					};
					let radius = steep_radius(random, -dy, below, width);
					if dx < radius {
						self.place_block(region, random, origin, (dx, dy, dz), &shape, below, radius, a);
					}
				}
			}
		}
		if random.next_double()
			> if ellipse {
				0.1
			} else {
				0.7
			} {
			shape.cutout(region, random, origin, above);
		}
		true
	}

	fn place_block(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): Pos, (dx, dy, dz): Pos, shape: &Shape, height: i32, radius: i32, a: i32) {
		let remaining = height - dy;
		let distance = if shape.ellipse {
			let c = if dy > 0 && remaining <= 3 {
				shape.c - (4 - remaining)
			} else {
				shape.c
			};
			ellipse_distance(dx, dz, a, c, shape.angle)
		} else {
			let offset = 10.0 * random.next_float().clamp(0.2, 0.8) / radius as f32;
			offset as f64 + (dx * dx) as f64 + (dz * dz) as f64 - (radius * radius) as f64
		};

		if distance < 0.0 {
			let threshold = if shape.ellipse {
				-0.5
			} else {
				(-6 - random.next_int_bounded(3)) as f64
			};
			if distance > threshold && random.next_double() > 0.9 {
				return;
			}
			let (x, y, z) = (x + dx, y + dy, z + dz);
			let existing = region.block(x, y, z);
			let water = block_name(existing) == Some("minecraft:water");
			if is_air(existing) || matches!(existing, SNOW_BLOCK | ICE) || water {
				let snow_chance = !shape.ellipse || random.next_double() > 0.05;
				let divisor = if shape.ellipse {
					3
				} else {
					2
				};
				let snow = shape.snow_on_top && !water && remaining as f64 <= random.next_int_bounded((height / divisor).max(1)) as f64 + height as f64 * 0.6 && snow_chance;
				region.set_block(
					x,
					y,
					z,
					if snow {
						SNOW_BLOCK
					} else {
						self.state
					},
				);
			}
		}
	}
}

impl Shape {
	fn smooth(&self, region: &mut Region, (x, y, z): Pos, height: i32) {
		let a = if self.ellipse {
			self.a
		} else {
			self.width / 2
		};
		for x in x - a..=x + a {
			for z in z - a..=z + a {
				for y in y..=y + height {
					let state = region.block(x, y, z);
					if !is_iceberg(state) && block_name(state) != Some("minecraft:snow") {
						continue;
					}
					if region.is_empty(x, y - 1, z) {
						region.set_block(x, y, z, AIR);
						region.set_block(x, y + 1, z, AIR);
					} else if is_iceberg(state) && SIDES.iter().filter(|&&(dx, dz)| !is_iceberg(region.block(x + dx, y, z + dz))).count() >= 3 {
						region.set_block(x, y, z, AIR);
					}
				}
			}
		}
	}

	fn cutout(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos, height: i32) {
		let sign_x = if random.next_bool() {
			-1
		} else {
			1
		};
		let sign_z = if random.next_bool() {
			-1
		} else {
			1
		};
		let mut offset = || {
			let mut value = random.next_int_bounded((self.width / 2 - 2).max(1));
			if random.next_bool() {
				value = self.width / 2 + 1 - random.next_int_bounded((self.width - self.width / 2 - 1).max(1));
			}
			value
		};
		let mut x = offset();
		let mut z = offset();
		if self.ellipse {
			x = random.next_int_bounded((self.a - 5).max(1));
			z = x;
		}
		let center = (x * sign_x, z * sign_z);
		let angle = if self.ellipse {
			self.angle + FRAC_PI_2
		} else {
			random.next_double() * TAU
		};
		for dy in 0..height - 3 {
			let radius = round_radius(random, dy, height, self.width);
			self.carve(region, origin, center, dy, radius, angle);
		}
		let mut dy = -1;
		// Vanilla samples a fresh lower bound on every iteration, including the last check.
		while dy > -height + random.next_int_bounded(5) {
			let radius = steep_radius(random, -dy, height, self.width);
			self.carve(region, origin, center, dy, radius, angle);
			dy -= 1;
		}
	}

	fn carve(&self, region: &mut Region, (x, y, z): Pos, center: (i32, i32), dy: i32, radius: i32, angle: f64) {
		let a = radius + 1 + self.a / 3;
		let c = (radius - 3).min(3) + self.c / 2 - 1;
		for dx in -a..a {
			for dz in -a..a {
				if ellipse_distance(dx - center.0, dz - center.1, a, c, angle) < 0.0 && is_iceberg(region.block(x + dx, y + dy, z + dz)) {
					region.set_block(
						x + dx,
						y + dy,
						z + dz,
						if dy < 0 {
							WATER
						} else {
							AIR
						},
					);
					if dy >= 0 && block_name(region.block(x + dx, y + dy + 1, z + dz)) == Some("minecraft:snow") {
						region.set_block(x + dx, y + dy + 1, z + dz, AIR);
					}
				}
			}
		}
	}
}

fn is_iceberg(state: i32) -> bool {
	matches!(state, PACKED_ICE | SNOW_BLOCK | BLUE_ICE)
}

fn ellipse_distance(x: i32, z: i32, a: i32, c: i32, angle: f64) -> f64 {
	let (x, z) = (x as f64, z as f64);
	let (sin, cos) = angle.sin_cos();
	let major = (x * cos - z * sin) / a as f64;
	let minor = (x * sin + z * cos) / c as f64;
	major * major + minor * minor - 1.0
}

fn round_radius(random: &mut impl RandomSource, y: i32, height: i32, width: i32) -> i32 {
	let k = 3.5 - random.next_float();
	let mut scale = (1.0 - (y * y) as f32 / (height as f32 * k)) * width as f32;
	if height > 15 + random.next_int_bounded(5) {
		let y = if y < 3 + random.next_int_bounded(6) {
			y / 2
		} else {
			y
		};
		scale = (1.0 - y as f32 / (height as f32 * k * 0.4)) * width as f32;
	}
	(scale / 2.0).ceil() as i32
}

fn ellipse_radius(y: i32, height: i32, width: i32) -> i32 {
	let scale = (1.0 - (y * y) as f32 / height as f32) * width as f32;
	(scale / 2.0).ceil() as i32
}

fn steep_radius(random: &mut impl RandomSource, y: i32, height: i32, width: i32) -> i32 {
	let k = 1.0 + random.next_float() / 2.0;
	let scale = (1.0 - y as f32 / (height as f32 * k)) * width as f32;
	(scale / 2.0).ceil() as i32
}
