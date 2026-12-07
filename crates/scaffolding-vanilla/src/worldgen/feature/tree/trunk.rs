use super::*;
use crate::worldgen::carver::{mth_cos, mth_sin};

#[derive(Debug, Clone, PartialEq)]
pub enum Trunk {
	Straight,
	Giant,
	MegaJungle,
	Forking,
	DarkOak,
	Fancy,
	Bending {
		min_leaf_height: i32,
		length: IntProvider,
	},
	Upward {
		through: BlockSet,
		chance: f32,
		length: IntProvider,
		steps: IntProvider,
	},
	Cherry {
		count: IntProvider,
		horizontal: IntProvider,
		start: (i32, i32),
		end: IntProvider,
	},
	Poplar {
		branches: IntProvider,
		above_branches: IntProvider,
	},
}

impl TreePlacement<'_, '_> {
	pub(super) fn place_trunk(&mut self, origin: Pos, height: i32) -> Vec<Attachment> {
		match &self.tree.trunk {
			Trunk::Straight => {
				self.soil(above(origin, -1));
				self.vertical_trunk(origin, height);
				vec![Attachment::at(above(origin, height))]
			}
			Trunk::Giant | Trunk::MegaJungle => self.giant_trunk(origin, height),
			Trunk::Forking => self.forking_trunk(origin, height),
			Trunk::DarkOak => self.dark_oak_trunk(origin, height),
			Trunk::Fancy => self.fancy_trunk(origin, height),
			Trunk::Bending {
				min_leaf_height,
				length,
			} => {
				let direction = horizontal(self.random);
				self.soil(above(origin, -1));
				let mut pos = origin;
				let mut attachments = Vec::new();
				for y in 0..height {
					if y + 1 >= height - 1 + self.random.next_int_bounded(2) {
						pos = relative(pos, direction);
					}
					self.log(pos, "y");
					if y >= *min_leaf_height {
						attachments.push(Attachment::at(pos));
					}
					pos = above(pos, 1);
				}
				for _ in 0..=length.sample(self.random) {
					self.log(pos, "y");
					attachments.push(Attachment::at(pos));
					pos = relative(pos, direction);
				}
				attachments
			}
			Trunk::Upward {
				chance,
				length,
				steps,
				..
			} => {
				let mut attachments = Vec::new();
				for y in 0..height {
					let pos = above(origin, y);
					if self.log(pos, "y") && y < height - 1 && self.random.next_float() < *chance {
						let direction = horizontal(self.random);
						let start = (length.sample(self.random) - length.sample(self.random) - 1).max(0);
						let steps = steps.sample(self.random);
						let mut branch = pos;
						let mut end_y = pos.1 + start;
						for index in start..height.min(start + steps) {
							if index >= 1 {
								branch = relative(branch, direction);
								branch.1 = pos.1 + index;
								end_y = branch.1 + i32::from(self.log(branch, "y"));
								attachments.push(Attachment::at(branch));
							}
						}
						if end_y - pos.1 > 1 {
							branch.1 = end_y;
							attachments.push(Attachment::at(branch));
							attachments.push(Attachment::at(above(branch, -2)));
						}
					}
					if y == height - 1 {
						attachments.push(Attachment::at(above(pos, 1)));
					}
				}
				attachments
			}
			Trunk::Cherry {
				count,
				horizontal,
				start,
				end,
			} => self.cherry_trunk(origin, height, count, horizontal, *start, end),
			Trunk::Poplar {
				branches,
				above_branches,
			} => {
				self.soil(above(origin, -1));
				let branch_height = height - above_branches.sample(self.random);
				for y in 0..height {
					let pos = above(origin, y);
					self.log(pos, "y");
					let mut directions = [Bottom, Top, North, South, West, East];
					shuffle(&mut directions, self.random);
					if y == branch_height - 1 {
						let count = branches.sample(self.random).max(0) as usize;
						for direction in directions.into_iter().filter(|&face| face != Top && face != Bottom).take(count) {
							self.log(relative(pos, direction), axis(direction));
						}
					}
				}
				vec![Attachment::at(above(origin, branch_height))]
			}
		}
	}

	fn vertical_trunk(&mut self, origin: Pos, height: i32) {
		for y in 0..height {
			self.log(above(origin, y), "y");
		}
	}

	fn square_soil(&mut self, origin: Pos) {
		for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
			self.soil(offset(origin, x, -1, z));
		}
	}

	fn giant_trunk(&mut self, origin: Pos, height: i32) -> Vec<Attachment> {
		self.square_soil(origin);
		for y in 0..height {
			self.log(above(origin, y), "y");
			if y < height - 1 {
				for (x, z) in [(1, 0), (1, 1), (0, 1)] {
					self.log(offset(origin, x, y, z), "y");
				}
			}
		}
		let mut attachments = vec![Attachment {
			double: true,
			..Attachment::at(above(origin, height))
		}];
		if self.tree.trunk == Trunk::MegaJungle {
			let mut y = height - 2 - self.random.next_int_bounded(4);
			while y > height / 2 {
				let angle = (self.random.next_float() * (std::f32::consts::PI * 2.0)) as f64;
				let (sin, cos) = (mth_sin(angle), mth_cos(angle));
				let mut tip = origin;
				for step in 0..5 {
					tip = offset(origin, (1.5 + cos * step as f32) as i32, y - 3 + step / 2, (1.5 + sin * step as f32) as i32);
					self.log(tip, "y");
				}
				tip.1 = origin.1 + y;
				attachments.push(Attachment {
					radius: -2,
					..Attachment::at(tip)
				});
				y -= 2 + self.random.next_int_bounded(4);
			}
		}
		attachments
	}

	fn forking_trunk(&mut self, origin: Pos, height: i32) -> Vec<Attachment> {
		self.soil(above(origin, -1));
		let direction = horizontal(self.random);
		let lean_height = height - self.random.next_int_bounded(4) - 1;
		let mut lean_steps = 3 - self.random.next_int_bounded(3);
		let mut pos = origin;
		let mut top = None;
		for y in 0..height {
			pos.1 = origin.1 + y;
			if y >= lean_height && lean_steps > 0 {
				pos = relative(pos, direction);
				lean_steps -= 1;
			}
			if self.log(pos, "y") {
				top = Some(pos.1 + 1);
			}
		}
		let mut attachments = Vec::new();
		if let Some(y) = top {
			attachments.push(Attachment {
				radius: 1,
				..Attachment::at((pos.0, y, pos.2))
			});
		}
		let branch_direction = horizontal(self.random);
		if direction != branch_direction {
			let start = lean_height - self.random.next_int_bounded(2) - 1;
			let steps = 1 + self.random.next_int_bounded(3);
			let mut branch = origin;
			let mut top = None;
			for y in start.max(1)..height.min(start + steps) {
				branch = relative(branch, branch_direction);
				branch.1 = origin.1 + y;
				if self.log(branch, "y") {
					top = Some(branch.1 + 1);
				}
			}
			if let Some(y) = top {
				attachments.push(Attachment::at((branch.0, y, branch.2)));
			}
		}
		attachments
	}

	fn dark_oak_trunk(&mut self, origin: Pos, height: i32) -> Vec<Attachment> {
		self.square_soil(origin);
		let direction = horizontal(self.random);
		let lean_height = height - self.random.next_int_bounded(4);
		let mut lean_steps = 2 - self.random.next_int_bounded(3);
		let mut pos = origin;
		for y in 0..height {
			pos.1 = origin.1 + y;
			if y >= lean_height && lean_steps > 0 {
				pos = relative(pos, direction);
				lean_steps -= 1;
			}
			let state = block(self.region, pos);
			if is_air(state) || tagged!(state, "leaves") {
				for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
					self.log(offset(pos, x, 0, z), "y");
				}
			}
		}
		let mut attachments = vec![Attachment {
			double: true,
			..Attachment::at(pos)
		}];
		for x in -1..=2 {
			for z in -1..=2 {
				if (0..=1).contains(&x) && (0..=1).contains(&z) || self.random.next_int_bounded(3) != 0 {
					continue;
				}
				let length = 2 + self.random.next_int_bounded(3);
				let tip = offset(origin, x, height - 1, z);
				for y in 1..=length {
					self.log(above(tip, -y), "y");
				}
				attachments.push(Attachment::at(tip));
			}
		}
		attachments
	}

	fn cherry_trunk(&mut self, origin: Pos, height: i32, count: &IntProvider, length: &IntProvider, (min, max): (i32, i32), end: &IntProvider) -> Vec<Attachment> {
		self.soil(above(origin, -1));
		let first = (height - 1 + self.random.next_int_between_inclusive(min, max)).max(0);
		let mut second = (height - 1 + self.random.next_int_between_inclusive(min, max - 1)).max(0);
		second += i32::from(second >= first);
		let count = count.sample(self.random);
		let trunk_height = match count {
			3 => height,
			2 => first.max(second) + 1,
			_ => first + 1,
		};
		self.vertical_trunk(origin, trunk_height);
		let mut attachments = Vec::new();
		if count == 3 {
			attachments.push(Attachment::at(above(origin, trunk_height)));
		}
		let direction = horizontal(self.random);
		for (start, direction) in [(first, direction), (second, scaffolding_core::instance::block::opposite(direction))].into_iter().take(if count >= 2 {
			2
		} else {
			1
		}) {
			let end_y = height - 1 + end.sample(self.random);
			let extended = start < trunk_height - 1 || end_y < start;
			let distance = length.sample(self.random) + i32::from(extended);
			let (dx, _, dz) = scaffolding_core::instance::block::face_offset(direction);
			let tip = offset(origin, dx * distance, end_y, dz * distance);
			let mut pos = above(origin, start);
			for _ in 0..if extended {
				2
			} else {
				1
			} {
				pos = relative(pos, direction);
				self.log(pos, axis(direction));
			}
			for _ in 0..super::distance(pos, tip) {
				let remaining = super::distance(pos, tip);
				if self.random.next_float() < (tip.1 - pos.1).abs() as f32 / remaining as f32 {
					pos.1 += (tip.1 - pos.1).signum();
					self.log(pos, "y");
				} else {
					pos = relative(pos, direction);
					self.log(pos, axis(direction));
				}
			}
			attachments.push(Attachment::at(above(tip, 1)));
		}
		attachments
	}

	fn fancy_trunk(&mut self, origin: Pos, height: i32) -> Vec<Attachment> {
		let height = height + 2;
		let trunk_height = (height as f64 * 0.618).floor() as i32;
		self.soil(above(origin, -1));
		let mut branches = vec![(above(origin, trunk_height), above(origin, height - 5))];
		for y in (0..=height - 5).rev() {
			if (y as f32) < height as f32 * 0.3 {
				continue;
			}
			let radius = height as f32 / 2.0;
			let dy = radius - y as f32;
			let shape = if dy.abs() >= radius {
				0.0
			} else {
				(radius * radius - dy * dy).sqrt() * 0.5
			};
			let radius = shape as f64 * (self.random.next_float() as f64 + 0.328);
			let angle = (self.random.next_float() * 2.0) as f64 * std::f64::consts::PI;
			let dx = (radius * angle.sin() + 0.5).floor() as i32;
			let dz = (radius * angle.cos() + 0.5).floor() as i32;
			let tip = offset(origin, dx, y - 1, dz);
			if self.limb(tip, above(tip, 5), false) {
				let branch_y = (tip.1 as f64 - ((dx * dx + dz * dz) as f64).sqrt() * 0.381).min((origin.1 + trunk_height) as f64) as i32;
				let start = (origin.0, branch_y, origin.2);
				if self.limb(start, tip, false) {
					branches.push((start, tip));
				}
			}
		}
		self.limb(origin, above(origin, trunk_height), true);
		let mut attachments = Vec::new();
		for (start, tip) in branches {
			if ((start.1 - origin.1) as f64) < height as f64 * 0.2 {
				continue;
			}
			if start != tip {
				self.limb(start, tip, true);
			}
			attachments.push(Attachment::at(tip));
		}
		attachments
	}

	fn limb(&mut self, start: Pos, end: Pos, place: bool) -> bool {
		let delta = (end.0 - start.0, end.1 - start.1, end.2 - start.2);
		let steps = delta.0.abs().max(delta.1.abs()).max(delta.2.abs());
		if steps == 0 {
			return true;
		}
		let component = |value: i32, i| (0.5 + i as f32 * (value as f32 / steps as f32)).floor() as i32;
		for i in 0..=steps {
			let x = component(delta.0, i);
			let z = component(delta.2, i);
			let pos = offset(start, x, component(delta.1, i), z);
			if place {
				let axis = if x == 0 && z == 0 {
					"y"
				} else if x.abs() >= z.abs() {
					"x"
				} else {
					"z"
				};
				self.log(pos, axis);
			} else if !self.trunk_free(block(self.region, pos)) {
				return false;
			}
		}
		true
	}
}

pub(super) fn shuffle<T>(values: &mut [T], random: &mut WorldgenRandom) {
	for end in (2..=values.len()).rev() {
		values.swap(end - 1, random.next_int_bounded(end as i32) as usize);
	}
}
