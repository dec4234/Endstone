use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Foliage {
	pub kind: FoliageKind,
	pub radius: IntProvider,
	pub offset: IntProvider,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoliageKind {
	Blob(i32),
	Bush(i32),
	Fancy(i32),
	Jungle(i32),
	Acacia,
	DarkOak,
	Pine(IntProvider),
	Spruce(IntProvider),
	MegaPine(IntProvider),
	Spread {
		height: IntProvider,
		attempts: i32,
	},
	Cherry {
		height: IntProvider,
		bottom_hole: f32,
		corner_hole: f32,
		hanging: f32,
		extension: f32,
	},
	Poplar {
		height: IntProvider,
		side_hole: f32,
	},
}

impl Foliage {
	pub(super) fn height(&self, random: &mut WorldgenRandom, tree_height: i32) -> i32 {
		match &self.kind {
			FoliageKind::Blob(height) | FoliageKind::Bush(height) | FoliageKind::Fancy(height) | FoliageKind::Jungle(height) => *height,
			FoliageKind::Acacia => 0,
			FoliageKind::DarkOak => 4,
			FoliageKind::Spruce(trunk) => (tree_height - trunk.sample(random)).max(4),
			FoliageKind::Pine(height)
			| FoliageKind::MegaPine(height)
			| FoliageKind::Spread {
				height,
				..
			}
			| FoliageKind::Cherry {
				height,
				..
			}
			| FoliageKind::Poplar {
				height,
				..
			} => height.sample(random),
		}
	}

	pub(super) fn radius(&self, random: &mut WorldgenRandom, trunk_height: i32) -> i32 {
		let radius = self.radius.sample(random);
		if matches!(self.kind, FoliageKind::Pine(_)) {
			radius + random.next_int_bounded((trunk_height + 1).max(1))
		} else {
			radius
		}
	}
}

impl TreePlacement<'_, '_> {
	pub(super) fn place_foliage(&mut self, mut attachment: Attachment, height: i32, base_radius: i32) {
		let start = self.tree.foliage.offset.sample(self.random);
		let radius = base_radius + attachment.radius;
		match self.tree.foliage.kind {
			FoliageKind::Blob(_) | FoliageKind::Bush(_) => {
				for y in (start - height..=start).rev() {
					let width = if matches!(self.tree.foliage.kind, FoliageKind::Blob(_)) {
						(radius - 1 - y / 2).max(0)
					} else {
						radius - 1 - y
					};
					self.leaf_row(attachment, y, width);
				}
			}
			FoliageKind::Fancy(_) => {
				for y in (start - height..=start).rev() {
					self.leaf_row(attachment, y, base_radius + i32::from(y != start && y != start - height));
				}
			}
			FoliageKind::Jungle(_) => {
				let height = if attachment.double {
					height
				} else {
					1 + self.random.next_int_bounded(2)
				};
				for y in (start - height..=start).rev() {
					self.leaf_row(attachment, y, radius + 1 - y);
				}
			}
			FoliageKind::Pine(_) => {
				let mut width = 0;
				for y in (start - height..=start).rev() {
					self.leaf_row(attachment, y, width);
					if width >= 1 && y == start - height + 1 {
						width -= 1;
					} else if width < radius {
						width += 1;
					}
				}
			}
			FoliageKind::Spruce(_) => {
				let mut width = self.random.next_int_bounded(2);
				let mut max = 1;
				let mut min = 0;
				for y in (-height..=start).rev() {
					self.leaf_row(attachment, y, width);
					if width >= max {
						width = min;
						min = 1;
						max = (max + 1).min(radius);
					} else {
						width += 1;
					}
				}
			}
			FoliageKind::MegaPine(_) => {
				let mut last = 0;
				for y in start - height..=start {
					let width = radius + (-y as f32 / height as f32 * 3.5).floor() as i32;
					let extra = y < 0 && width == last && (attachment.pos.1 + y) & 1 == 0;
					self.leaf_row(
						Attachment {
							pos: above(attachment.pos, y),
							..attachment
						},
						0,
						width + i32::from(extra),
					);
					last = width;
				}
			}
			FoliageKind::Acacia => {
				attachment.pos = above(attachment.pos, start);
				self.leaf_row(attachment, -1 - height, radius);
				self.leaf_row(attachment, -height, base_radius - 1);
				self.leaf_row(attachment, 0, radius - 1);
			}
			FoliageKind::DarkOak => {
				attachment.pos = above(attachment.pos, start);
				self.leaf_row(attachment, -1, base_radius + 2);
				if attachment.double {
					self.leaf_row(attachment, 0, base_radius + 3);
					self.leaf_row(attachment, 1, base_radius + 2);
					if self.random.next_bool() {
						self.leaf_row(attachment, 2, base_radius);
					}
				} else {
					self.leaf_row(attachment, 0, base_radius + 1);
				}
			}
			FoliageKind::Spread {
				attempts,
				..
			} => {
				if base_radius <= 0 || height <= 0 {
					return;
				}
				for _ in 0..attempts {
					let mut spread = |bound| self.random.next_int_bounded(bound) - self.random.next_int_bounded(bound);
					let pos = offset(attachment.pos, spread(base_radius), spread(height), spread(base_radius));
					self.leaf(pos);
				}
			}
			FoliageKind::Cherry {
				hanging,
				extension,
				..
			} => {
				attachment.pos = above(attachment.pos, start);
				let width = radius - 1;
				self.leaf_row(attachment, height - 3, width - 2);
				self.leaf_row(attachment, height - 4, width - 1);
				for y in (0..=height - 5).rev() {
					self.leaf_row(attachment, y, width);
				}
				self.hanging_row(attachment, -1, width, hanging, extension);
				self.hanging_row(attachment, -2, width - 1, hanging, extension);
			}
			FoliageKind::Poplar {
				side_hole,
				..
			} => {
				attachment.pos = above(attachment.pos, start);
				let radius = radius - 1;
				let flip = self.random.next_bool();
				for (y, width) in [(height - 1, radius - 2), (height - 2, radius - 1), (height - 3, radius - 1)] {
					self.poplar_row(attachment, y, width, height, flip, side_hole, false);
				}
				for y in (1..=height - 4).rev() {
					self.poplar_row(attachment, y, radius, height, flip, side_hole, false);
				}
				self.poplar_row(attachment, height - 4, radius, height, flip, side_hole, true);
				self.poplar_row(attachment, 0, radius - 1, height, flip, side_hole, false);
				self.poplar_row(attachment, -1, (radius - 2).clamp(1, 2), height, flip, side_hole, false);
			}
		}
	}

	fn leaf_row(&mut self, attachment: Attachment, y: i32, radius: i32) {
		if radius < 0 {
			return;
		}
		let edge = radius + i32::from(attachment.double);
		for dx in -radius..=edge {
			for dz in -radius..=edge {
				let abs = |delta: i32| {
					if attachment.double {
						delta.abs().min((delta - 1).abs())
					} else {
						delta.abs()
					}
				};
				let (x, z) = (abs(dx), abs(dz));
				let corner = x == radius && z == radius;
				let skip = match self.tree.foliage.kind {
					FoliageKind::Blob(_) => corner && (self.random.next_int_bounded(2) == 0 || y == 0),
					FoliageKind::Bush(_) => corner && self.random.next_int_bounded(2) == 0,
					FoliageKind::Fancy(_) => (x as f32 + 0.5).powi(2) + (z as f32 + 0.5).powi(2) > (radius * radius) as f32,
					FoliageKind::Pine(_) | FoliageKind::Spruce(_) => corner && radius > 0,
					FoliageKind::MegaPine(_) | FoliageKind::Jungle(_) => x + z >= 7 || x * x + z * z > radius * radius,
					FoliageKind::Acacia if y == 0 => (x > 1 || z > 1) && x != 0 && z != 0,
					FoliageKind::Acacia => corner && radius > 0,
					FoliageKind::DarkOak if y == 0 && attachment.double => (dx == -radius || dx >= radius) && (dz == -radius || dz >= radius),
					FoliageKind::DarkOak if y == 1 => x + z > radius * 2 - 2,
					FoliageKind::DarkOak => y == -1 && !attachment.double && corner,
					FoliageKind::Cherry {
						bottom_hole,
						corner_hole,
						..
					} => {
						(y == -1 && (x == radius || z == radius) && self.random.next_float() < bottom_hole)
							|| if radius > 2 {
								corner || (x + z > radius * 2 - 2 && self.random.next_float() < corner_hole)
							} else {
								corner && self.random.next_float() < corner_hole
							}
					}
					_ => false,
				};
				if !skip {
					self.leaf(offset(attachment.pos, dx, y, dz));
				}
			}
		}
	}

	fn hanging_row(&mut self, attachment: Attachment, y: i32, radius: i32, chance: f32, extension: f32) {
		self.leaf_row(attachment, y, radius);
		let log = above(attachment.pos, -1);
		let positive_edge = radius + i32::from(attachment.double);
		for (along, outward) in HORIZONTAL.into_iter().zip([East, South, West, North]) {
			let (dx, _, dz) = scaffolding_core::instance::block::face_offset(along);
			let (ex, _, ez) = scaffolding_core::instance::block::face_offset(outward);
			let edge = if ex + ez > 0 {
				positive_edge
			} else {
				radius
			};
			for i in -radius..positive_edge {
				let pos = offset(attachment.pos, edge * ex + i * dx, y, edge * ez + i * dz);
				let hanging = above(pos, -1);
				if self.positions.leaves.contains(&pos) && distance(hanging, log) < 7 && self.random.next_float() <= chance && self.leaf(hanging) {
					let tip = above(hanging, -1);
					if distance(tip, log) < 7 && self.random.next_float() <= extension {
						self.leaf(tip);
					}
				}
			}
		}
	}

	fn poplar_row(&mut self, attachment: Attachment, y: i32, radius: i32, height: i32, flip: bool, chance: f32, logs: bool) {
		let partial = y == height - 1 || y == height - 2;
		for x in -radius..=radius + i32::from(attachment.double) {
			for z in -radius..=radius + i32::from(attachment.double) {
				let ax = x.abs();
				let az = z.abs();
				let small_corner = x != 0 && z != 0 && ((x.signum() == z.signum()) == flip);
				let cut = if small_corner {
					radius - 1
				} else {
					radius + i32::from(partial)
				};
				let pos = offset(attachment.pos, x, y, z);
				if logs {
					if ax + az <= radius * 2 - cut - 2
						&& (az == 0 && radius - ax >= 4 || ax == 0 && radius - az >= 4)
						&& self.tree.leaves.sample(self.region, self.random, pos) == Some(block(self.region, pos))
					{
						if let Some(state) = self.tree.log.sample(self.region, self.random, pos) {
							let axis = if az == 0 {
								"x"
							} else {
								"z"
							};
							self.positions.leaves.push(pos);
							set(self.region, pos, with_property(state, "axis", axis).unwrap_or(state));
						}
					}
				} else if !(partial && (ax == radius || az == radius)) {
					let hole = self.random.next_float() <= chance;
					if ax + az <= radius * 2 - cut - i32::from(hole) {
						self.leaf(pos);
					}
				}
			}
		}
	}
}
