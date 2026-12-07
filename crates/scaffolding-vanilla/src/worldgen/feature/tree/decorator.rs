use super::trunk::shuffle;
use super::*;
use crate::worldgen::feature::vegetation::replaceable;
use crate::worldgen::feature::{Feature, HeightmapType};
use sandstone::protocol::game::world::block_physics::light_dampening;
use scaffolding_core::instance::block::{default_state, face_name, opposite};

#[derive(Debug, Clone, PartialEq)]
pub enum Decorator {
	TrunkVine,
	LeafVine(f32),
	Cocoa(f32),
	Beehive(f32),
	CreakingHeart(f32),
	AlterGround(PlantStateProvider),
	OnGround {
		state: PlantStateProvider,
		height: i32,
		radius: i32,
		tries: i32,
	},
	AttachedToLogs {
		state: PlantStateProvider,
		directions: Vec<BlockFace>,
		chance: f32,
	},
	AttachedToLeaves {
		state: PlantStateProvider,
		directions: Vec<BlockFace>,
		chance: f32,
		radius: i32,
		height: i32,
		required_empty: i32,
	},
	PaleMoss {
		ground: f32,
		trunk: f32,
		leaves: f32,
		patch: Box<Feature>,
	},
	ShelfMushroom(f32),
}

pub(super) fn decorate(region: &mut Region, random: &mut WorldgenRandom, decorators: &[Decorator], positions: &mut Positions) {
	if decorators.is_empty() {
		return;
	}
	let ordered = |positions: &[Pos]| {
		let mut sorted: Vec<_> = PositionSet::from_positions(positions).buckets.into_values().flatten().collect();
		sorted.sort_by_key(|&(_, y, _)| y);
		sorted
	};
	let mut ctx = Context {
		region,
		random,
		logs: &ordered(&positions.logs),
		leaves: &ordered(&positions.leaves),
		roots: &ordered(&positions.roots),
		decorations: &mut positions.decorations,
	};
	for decorator in decorators {
		decorator.place(&mut ctx);
	}
}

struct Context<'a, 'r> {
	region: &'a mut Region<'r>,
	random: &'a mut WorldgenRandom,
	logs: &'a [Pos],
	leaves: &'a [Pos],
	roots: &'a [Pos],
	decorations: &'a mut Vec<Pos>,
}

impl Context<'_, '_> {
	fn set(&mut self, pos: Pos, state: i32) {
		self.decorations.push(pos);
		set(self.region, pos, state);
	}

	fn air(&self, pos: Pos) -> bool {
		is_air(block(self.region, pos))
	}

	fn lowest(&self) -> Vec<Pos> {
		let mut base = Vec::new();
		if self.roots.is_empty() || self.logs.first().zip(self.roots.first()).is_some_and(|(log, root)| log.1 == root.1) {
			base.extend_from_slice(self.logs);
		}
		base.extend_from_slice(self.roots);
		if let Some(&first) = base.first() {
			base.retain(|pos| pos.1 == first.1);
		}
		base
	}

	fn sample(&mut self, provider: &PlantStateProvider, pos: Pos) {
		if let Some(state) = provider.sample(self.region, self.random, pos) {
			self.set(pos, state);
		}
	}

	fn vine(&mut self, mut pos: Pos, toward: BlockFace, length: i32) {
		let Some(state) = default_state("minecraft:vine") else { return };
		let state = boolean_property(state, face_name(toward), true);
		for _ in 0..length {
			if !self.air(pos) {
				break;
			}
			self.set(pos, state);
			pos = above(pos, -1);
		}
	}

	fn podzol_circle(&mut self, provider: &PlantStateProvider, pos: Pos) {
		for x in -2_i32..=2 {
			for z in -2_i32..=2 {
				if x.abs() == 2 && z.abs() == 2 {
					continue;
				}
				for y in (-3..=2).rev() {
					let at = offset(pos, x, y, z);
					if let Some(state) = provider.sample(self.region, self.random, at) {
						self.set(at, state);
						break;
					}
					if y < 0 && !self.air(at) {
						break;
					}
				}
			}
		}
	}

	fn moss_hangers(&mut self, positions: &[Pos], chance: f32) {
		let Some(state) = default_state("minecraft:pale_hanging_moss") else { return };
		for &pos in positions {
			let mut pos = above(pos, -1);
			if self.random.next_float() >= chance || !self.air(pos) {
				continue;
			}
			while pos.1 > self.region.min_y() && self.air(above(pos, -1)) && self.random.next_float() >= 0.5 {
				self.set(pos, boolean_property(state, "tip", false));
				pos = above(pos, -1);
			}
			self.set(pos, boolean_property(state, "tip", true));
		}
	}
}

impl Decorator {
	fn place(&self, ctx: &mut Context) {
		match self {
			Self::TrunkVine | Self::LeafVine(_) => {
				let (positions, length) = if matches!(self, Self::TrunkVine) {
					(ctx.logs, 1)
				} else {
					(ctx.leaves, 5)
				};
				for &pos in positions {
					for face in [West, East, North, South] {
						let place = match self {
							Self::LeafVine(chance) => ctx.random.next_float() < *chance,
							_ => ctx.random.next_int_bounded(3) > 0,
						};
						if place {
							ctx.vine(relative(pos, face), opposite(face), length);
						}
					}
				}
			}
			Self::Cocoa(chance) => {
				if ctx.random.next_float() >= *chance {
					return;
				}
				let (Some(&base), Some(state)) = (ctx.logs.first(), default_state("minecraft:cocoa")) else {
					return;
				};
				for &log in ctx.logs.iter().take_while(|pos| pos.1 - base.1 <= 2) {
					for face in HORIZONTAL {
						let pos = relative(log, opposite(face));
						if ctx.random.next_float() <= 0.25 && ctx.air(pos) {
							let age = ctx.random.next_int_bounded(3).to_string();
							let state = with_property(state, "age", &age).unwrap_or(state);
							ctx.set(pos, with_property(state, "facing", face_name(face)).unwrap_or(state));
						}
					}
				}
			}
			Self::Beehive(chance) => {
				let (Some(&base), Some(&top)) = (ctx.logs.first(), ctx.logs.last()) else { return };
				if ctx.random.next_float() >= *chance {
					return;
				}
				let y = match ctx.leaves.first() {
					Some(leaf) => (leaf.1 - 1).max(base.1 + 1),
					None => (base.1 + 1 + ctx.random.next_int_bounded(3)).min(top.1),
				};
				let mut placements: Vec<_> = ctx.logs.iter().filter(|log| log.1 == y).flat_map(|&log| [East, South, West].map(|face| relative(log, face))).collect();
				shuffle(&mut placements, ctx.random);
				if let Some(pos) = placements.into_iter().find(|&pos| ctx.air(pos) && ctx.air(relative(pos, South))) {
					if let Some(state) = default_state("minecraft:bee_nest") {
						ctx.set(pos, with_property(state, "facing", "south").unwrap_or(state));
						// `storeBee(Occupant.create(random.nextInt(599)))` for 2 or 3 bees.
						let count = 2 + ctx.random.next_int_bounded(2);
						let mut bees = sandstone::protocol_types::datatypes::nbt::NbtList::new();
						for _ in 0..count {
							let ticks = ctx.random.next_int_bounded(599);
							let _ = bees.add(crate::worldgen::block_entity::bee_occupant(ticks));
						}
						if let Some(nest) = ctx.region.block_entity_mut(pos.0, pos.1, pos.2) {
							nest.data.add("bees", sandstone::protocol_types::datatypes::nbt::NbtTag::List(bees));
						}
					}
				}
			}
			Self::CreakingHeart(chance) => {
				if ctx.logs.is_empty() || ctx.random.next_float() >= *chance {
					return;
				}
				let mut logs = ctx.logs.to_vec();
				shuffle(&mut logs, ctx.random);
				if let Some(pos) = logs.into_iter().find(|&pos| ALL_FACES.into_iter().all(|face| tagged!(block(ctx.region, relative(pos, face)), "logs"))) {
					if let Some(state) = default_state("minecraft:creaking_heart") {
						let state = with_property(state, "creaking_heart_state", "dormant").unwrap_or(state);
						ctx.set(pos, boolean_property(state, "natural", true));
					}
				}
			}
			Self::AlterGround(provider) => {
				for origin in ctx.lowest() {
					for (x, z) in [(-1, -1), (2, -1), (-1, 2), (2, 2)] {
						ctx.podzol_circle(provider, offset(origin, x, 0, z));
					}
					for _ in 0..5 {
						let index = ctx.random.next_int_bounded(64);
						let (x, z) = (index % 8, index / 8);
						if x == 0 || x == 7 || z == 0 || z == 7 {
							ctx.podzol_circle(provider, offset(origin, x - 3, 0, z - 3));
						}
					}
				}
			}
			Self::OnGround {
				state,
				height,
				radius,
				tries,
			} => {
				let base = ctx.lowest();
				let Some(&first) = base.first() else { return };
				let (min_x, max_x, min_z, max_z) = base.iter().fold((first.0, first.0, first.2, first.2), |(min_x, max_x, min_z, max_z), &(x, _, z)| {
					(min_x.min(x), max_x.max(x), min_z.min(z), max_z.max(z))
				});
				for _ in 0..*tries {
					let x = ctx.random.next_int_between_inclusive(min_x - radius, max_x + radius);
					let y = ctx.random.next_int_between_inclusive(first.1 - height, first.1 + height);
					let z = ctx.random.next_int_between_inclusive(min_z - radius, max_z + radius);
					let pos = (x, y + 1, z);
					let old = block(ctx.region, pos);
					if (is_air(old) || block_name(old) == Some("minecraft:vine"))
						&& light_dampening(block(ctx.region, (x, y, z))) == Some(15)
						&& ctx.region.height_at(HeightmapType::MotionBlockingNoLeaves, x, z) <= pos.1
					{
						ctx.sample(state, pos);
					}
				}
			}
			Self::AttachedToLogs {
				state,
				directions,
				chance,
			} => {
				if directions.is_empty() {
					return;
				}
				let mut positions = ctx.logs.to_vec();
				shuffle(&mut positions, ctx.random);
				for log in positions {
					let face = directions[ctx.random.next_int_bounded(directions.len() as i32) as usize];
					let pos = relative(log, face);
					if ctx.random.next_float() <= *chance && ctx.air(pos) {
						ctx.sample(state, pos);
					}
				}
			}
			Self::AttachedToLeaves {
				state,
				directions,
				chance,
				radius,
				height,
				required_empty,
			} => {
				if directions.is_empty() {
					return;
				}
				let mut positions = ctx.leaves.to_vec();
				shuffle(&mut positions, ctx.random);
				let mut excluded = HashSet::new();
				for leaf in positions {
					let face = directions[ctx.random.next_int_bounded(directions.len() as i32) as usize];
					let pos = relative(leaf, face);
					if excluded.contains(&pos) || ctx.random.next_float() >= *chance {
						continue;
					}
					let (dx, dy, dz) = scaffolding_core::instance::block::face_offset(face);
					if !(1..=*required_empty).all(|i| ctx.air(offset(leaf, i * dx, i * dy, i * dz))) {
						continue;
					}
					for x in -*radius..=*radius {
						for y in -*height..=*height {
							for z in -*radius..=*radius {
								excluded.insert(offset(pos, x, y, z));
							}
						}
					}
					ctx.sample(state, pos);
				}
			}
			Self::PaleMoss {
				ground,
				trunk,
				leaves,
				patch,
			} => {
				let mut logs = ctx.logs.to_vec();
				shuffle(&mut logs, ctx.random);
				let Some(origin) = logs.into_iter().min_by_key(|pos| pos.1) else { return };
				if ctx.random.next_float() < *ground {
					patch.place(ctx.region, ctx.random, above(origin, 1));
				}
				ctx.moss_hangers(ctx.logs, *trunk);
				ctx.moss_hangers(ctx.leaves, *leaves);
			}
			Self::ShelfMushroom(chance) => place_shelves(ctx, *chance),
		}
	}
}

fn place_shelves(ctx: &mut Context, chance: f32) {
	if ctx.random.next_float() >= chance {
		return;
	}
	let (Some(&first), Some(&last), Some(state)) = (ctx.logs.first(), ctx.logs.last(), default_state("minecraft:shelf_mushroom")) else {
		return;
	};
	let fallen = first.1 == last.1;
	let directions = if fallen {
		if first.0 == last.0 {
			[East, West]
		} else {
			[North, South]
		}
	} else {
		let direction = ctx.random.next_int_bounded(4) as usize;
		[HORIZONTAL[direction], HORIZONTAL[(direction + 1) % 4]]
	};
	let shelf = |region: &Region, pos| block_name(block(region, pos)) == Some("minecraft:shelf_mushroom");
	for &log in ctx.logs {
		if !fallen && !(1..=4).contains(&(log.1 - first.1)) {
			continue;
		}
		for face in directions {
			if ctx.random.next_float() > 0.25 {
				continue;
			}
			let pos = relative(log, face);
			let nearby = |at| HORIZONTAL.into_iter().map(move |face| relative(at, face));
			if !replaceable(block(ctx.region, pos)) || std::iter::once(pos).chain(nearby(pos)).any(|p| block_name(block(ctx.region, p)) == Some("minecraft:water")) {
				continue;
			}
			if if fallen {
				nearby(pos).chain(nearby(log)).any(|p| shelf(ctx.region, p))
			} else {
				shelf(ctx.region, above(pos, -1))
			} {
				continue;
			}
			let age = ctx.random.next_int_bounded(2).to_string();
			let mushroom = with_property(state, "age", &age).unwrap_or(state);
			ctx.set(pos, with_property(mushroom, "facing", face_name(face)).unwrap_or(mushroom));
			if !fallen {
				break;
			}
		}
	}
}
