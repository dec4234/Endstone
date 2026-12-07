//! Placed features and placement modifiers (`PlacedFeature`, `FeaturePlacer`, and the
//! `PlacementModifier` types), with the value providers that they use.

use super::predicate::BlockPredicate;
use super::sorter::FeatureSteps;
use super::{Feature, HeightmapType, Region};
use crate::worldgen::carver::{GenerationContext, UniformHeight};
use crate::worldgen::material::VerticalAnchor;
use crate::worldgen::random::{RandomSource, WorldgenRandom};

/// `IntProvider`.
#[derive(Debug, Clone, PartialEq)]
pub enum IntProvider {
	/// `ConstantInt`. It does not use the random.
	Constant(i32),
	/// `UniformInt`: `min` to `max`, both inclusive.
	Uniform { min: i32, max: i32 },
	/// `BiasedToBottomInt`.
	BiasedToBottom { min: i32, max: i32 },
	/// `TrapezoidInt`, including the symmetric triangular fast path.
	Trapezoid { min: i32, max: i32, plateau: i32 },
	/// `ClampedInt`.
	Clamped { source: Box<IntProvider>, min: i32, max: i32 },
	/// `ClampedNormalInt`.
	ClampedNormal { mean: f32, deviation: f32, min: i32, max: i32 },
	/// `WeightedListInt`: a provider from a weighted list (`(provider, weight)`).
	WeightedList(Vec<(IntProvider, i32)>),
}

impl IntProvider {
	/// `IntProvider.sample`.
	pub fn sample(&self, random: &mut impl RandomSource) -> i32 {
		match self {
			Self::Constant(value) => *value,
			Self::Uniform {
				min,
				max,
			} => random.next_int_between_inclusive(*min, *max),
			Self::BiasedToBottom {
				min,
				max,
			} => {
				let bound = random.next_int_bounded(max - min + 1) + 1;
				min + random.next_int_bounded(bound)
			}
			Self::Trapezoid {
				min,
				max,
				plateau,
			} => {
				if *plateau == 0 && *min == -*max {
					return random.next_int_bounded(max + 1) - random.next_int_bounded(max + 1);
				}
				let range = max - min;
				if range == *plateau {
					return random.next_int_between_inclusive(*min, *max);
				}
				let slope = (range - plateau) / 2;
				min + random.next_int_between_inclusive(0, range - slope) + random.next_int_between_inclusive(0, slope)
			}
			Self::Clamped {
				source,
				min,
				max,
			} => source.sample(random).clamp(*min, *max),
			Self::ClampedNormal {
				mean,
				deviation,
				min,
				max,
			} => (mean + random.next_gaussian() as f32 * deviation).clamp(*min as f32, *max as f32) as i32,
			Self::WeightedList(entries) => weighted(entries, random).map_or(0, |provider| provider.sample(random)),
		}
	}
}

/// `WeightedList.getRandom` draws once from the total weight.
pub(super) fn weighted<'a, T>(entries: &'a [(T, i32)], random: &mut impl RandomSource) -> Option<&'a T> {
	let total = entries.iter().try_fold(0i32, |sum, (_, weight)| sum.checked_add(*weight))?;
	if total <= 0 {
		return None;
	}
	let mut selection = random.next_int_bounded(total);
	for (entry, weight) in entries {
		selection -= weight;
		if selection < 0 {
			return Some(entry);
		}
	}
	None
}

/// `HeightProvider`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeightProvider {
	/// `ConstantHeight`.
	Constant(VerticalAnchor),
	/// `UniformHeight`.
	Uniform(UniformHeight),
	/// `TrapezoidHeight`.
	Trapezoid { min: VerticalAnchor, max: VerticalAnchor, plateau: i32 },
	/// `VeryBiasedToBottomHeight`.
	VeryBiasedToBottom { min: VerticalAnchor, max: VerticalAnchor, inner: i32 },
}

/// `Mth.nextInt(random, min, max)`: `min` if `min >= max`, else a value in `min..=max`.
pub fn mth_next_int(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
	if min >= max {
		min
	} else {
		random.next_int_bounded(max - min + 1) + min
	}
}

impl HeightProvider {
	/// `HeightProvider.sample`.
	pub fn sample(&self, random: &mut impl RandomSource, context: &GenerationContext) -> i32 {
		let resolve = |anchor: VerticalAnchor| anchor.resolve(context.min_y, context.height);
		match *self {
			Self::Constant(anchor) => resolve(anchor),
			Self::Uniform(height) => height.sample(random, context),
			Self::Trapezoid {
				min,
				max,
				plateau,
			} => {
				let (min, max) = (resolve(min), resolve(max));
				if min > max {
					return min;
				}
				let range = max - min;
				if plateau >= range {
					return random.next_int_between_inclusive(min, max);
				}
				let plateau_start = (range - plateau) / 2;
				let plateau_end = range - plateau_start;
				let a = random.next_int_between_inclusive(0, plateau_end);
				let b = random.next_int_between_inclusive(0, plateau_start);
				min + a + b
			}
			Self::VeryBiasedToBottom {
				min,
				max,
				inner,
			} => {
				let (min, max) = (resolve(min), resolve(max));
				if max - min - inner + 1 <= 0 {
					return min;
				}
				let upper = mth_next_int(random, min + inner, max);
				let biased = mth_next_int(random, min, upper - 1);
				mth_next_int(random, min, biased - 1 + inner)
			}
		}
	}
}

/// `PlacementModifier`.
#[derive(Debug, Clone, PartialEq)]
pub enum Placement {
	/// `minecraft:biome` (`BiomeFilter`): the biome at the position has the placed feature.
	Biome,
	/// `minecraft:rarity_filter`: on average once in `chance` times.
	Rarity(i32),
	/// `minecraft:random_chance`.
	RandomChance(f32),
	/// `minecraft:randomly_selected`.
	RandomlySelected(Vec<Placement>),
	/// `minecraft:cuboid`.
	Cuboid {
		xz_size: IntProvider,
		y_size: IntProvider,
		include_edges: bool,
		include_interior: bool,
	},
	/// `minecraft:in_square`: a random X and Z in the chunk.
	InSquare,
	/// `minecraft:heightmap`: the first free Y of the column, if it is above the bottom.
	Heightmap(HeightmapType),
	/// `minecraft:offset`.
	Offset { x: IntProvider, y: IntProvider, z: IntProvider },
	/// `minecraft:count`: the position `count` times.
	Count(IntProvider),
	/// `minecraft:height_range`: a random Y.
	HeightRange(HeightProvider),
	/// `minecraft:fixed_placement`: each of these positions that is in the chunk of the origin.
	Fixed(Vec<(i32, i32, i32)>),
	/// `minecraft:block_predicate_filter`.
	BlockPredicate(BlockPredicate),
	/// `minecraft:surface_water_depth_filter`: at most this many blocks of water above the ocean
	/// floor.
	SurfaceWaterDepth(i32),
	/// `minecraft:surface_relative_threshold_filter`: the Y is in this range around the height.
	SurfaceRelativeThreshold { heightmap: HeightmapType, min: i32, max: i32 },
	/// `minecraft:environment_scan`: move up or down (`step` 1 or -1) until the target matches.
	EnvironmentScan {
		step: i32,
		target: BlockPredicate,
		allowed: BlockPredicate,
		max_steps: i32,
	},
	/// `minecraft:noise_threshold_count`: a count from the biome info noise.
	NoiseThresholdCount { noise_level: f64, below: i32, above: i32 },
	/// `minecraft:noise_based_count`.
	NoiseBasedCount { ratio: i32, factor: f64, offset: f64 },
	/// `minecraft:count_on_every_layer`: `count` random columns on each layer of floors, from the
	/// top down, until a layer has no floor in any of them.
	CountOnEveryLayer(IntProvider),
}

/// A position (X, Y, Z).
pub type Pos = (i32, i32, i32);

/// The information of `PlacementContext`.
pub struct PlacementContext<'s, 'r, 'a> {
	pub region: &'r mut Region<'a>,
	pub steps: &'s FeatureSteps,
	/// The placed feature for the biome filter (`topFeature`), or `None` without a biome check.
	pub top_feature: Option<&'static str>,
}

impl Placement {
	/// `PlacementModifier.modify`: the positions of this modifier at `origin`, in order.
	pub fn modify(&self, context: &mut PlacementContext, random: &mut WorldgenRandom, origin: Pos, output: &mut Vec<Pos>) {
		let (x, y, z) = origin;
		match self {
			Self::Biome => {
				let Some(key) = context.top_feature else { return };
				let biome = context.region.biome(x, y, z);
				if context.steps.biome(biome).is_some_and(|b| b.has_feature(key)) {
					output.push(origin);
				}
			}
			Self::Rarity(chance) => {
				if random.next_float() < 1.0 / *chance as f32 {
					output.push(origin);
				}
			}
			Self::RandomChance(chance) => {
				if random.next_float() < *chance {
					output.push(origin);
				}
			}
			Self::RandomlySelected(choices) => {
				if !choices.is_empty() {
					choices[random.next_int_bounded(choices.len() as i32) as usize].modify(context, random, origin, output);
				}
			}
			Self::Cuboid {
				xz_size,
				y_size,
				include_edges,
				include_interior,
			} => {
				let sy = y_size.sample(random);
				let sx = xz_size.sample(random);
				let sz = xz_size.sample(random);
				for dx in 0..=sx {
					for dy in 0..=sy {
						for dz in 0..=sz {
							let boundaries = u8::from(dx == 0 || dx == sx) + u8::from(dy == 0 || dy == sy) + u8::from(dz == 0 || dz == sz);
							if (boundaries > 0 || *include_interior) && (boundaries < 2 || *include_edges) {
								output.push((x + dx, y + dy, z + dz));
							}
						}
					}
				}
			}
			Self::InSquare => {
				let px = random.next_int_bounded(16) + x;
				let pz = random.next_int_bounded(16) + z;
				output.push((px, y, pz));
			}
			Self::Heightmap(kind) => {
				let height = context.region.height_at(*kind, x, z);
				if height > context.region.min_y() {
					output.push((x, height, z));
				}
			}
			Self::Offset {
				x: ox,
				y: oy,
				z: oz,
			} => {
				let dx = ox.sample(random);
				let dy = oy.sample(random);
				let dz = oz.sample(random);
				output.push((x + dx, y + dy, z + dz));
			}
			Self::Count(count) => {
				let count = count.sample(random);
				for _ in 0..count {
					output.push(origin);
				}
			}
			Self::HeightRange(height) => {
				let context = *context.region.context();
				output.push((x, height.sample(random, &context), z));
			}
			Self::BlockPredicate(predicate) => {
				if predicate.test(context.region, origin) {
					output.push(origin);
				}
			}
			Self::SurfaceWaterDepth(max_depth) => {
				let ocean_floor = context.region.height_at(HeightmapType::OceanFloor, x, z);
				let surface = context.region.height_at(HeightmapType::WorldSurface, x, z);
				if surface - ocean_floor <= *max_depth {
					output.push(origin);
				}
			}
			Self::SurfaceRelativeThreshold {
				heightmap,
				min,
				max,
			} => {
				let surface = context.region.height_at(*heightmap, x, z) as i64;
				if surface + *min as i64 <= y as i64 && y as i64 <= surface + *max as i64 {
					output.push(origin);
				}
			}
			Self::EnvironmentScan {
				step,
				target,
				allowed,
				max_steps,
			} => {
				let region = &*context.region;
				let mut pos = origin;
				if !allowed.test(region, pos) {
					return;
				}
				let mut i = 0;
				loop {
					if i < *max_steps {
						if target.test(region, pos) {
							output.push(pos);
							return;
						}
						pos.1 += step;
						if pos.1 < region.min_y() || pos.1 >= region.min_y() + region.height() {
							return;
						}
						if allowed.test(region, pos) {
							i += 1;
							continue;
						}
					}
					if target.test(region, pos) {
						output.push(pos);
					}
					return;
				}
			}
			Self::NoiseThresholdCount {
				noise_level,
				below,
				above,
			} => {
				let noise = crate::worldgen::surface::biome_info_noise(x as f64 / 200.0, z as f64 / 200.0);
				let count = if noise < *noise_level {
					*below
				} else {
					*above
				};
				for _ in 0..count {
					output.push(origin);
				}
			}
			Self::NoiseBasedCount {
				ratio,
				factor,
				offset,
			} => {
				let noise = crate::worldgen::surface::biome_info_noise(x as f64 / factor, z as f64 / factor);
				let count = ((noise + offset) * *ratio as f64).ceil() as i32;
				for _ in 0..count {
					output.push(origin);
				}
			}
			Self::CountOnEveryLayer(count) => {
				let mut layer = 0;
				loop {
					let mut found = false;
					// Vanilla samples the count again in each test of the loop.
					let mut i = 0;
					while i < count.sample(random) {
						let px = random.next_int_bounded(16) + x;
						let pz = random.next_int_bounded(16) + z;
						let start = context.region.height_at(HeightmapType::MotionBlocking, px, pz);
						if let Some(py) = floor_on_layer(context.region, px, start, pz, layer) {
							output.push((px, py, pz));
							found = true;
						}
						i += 1;
					}
					if !found {
						break;
					}
					layer += 1;
				}
			}
			Self::Fixed(positions) => {
				let (chunk_x, chunk_z) = (x >> 4, z >> 4);
				for &(px, py, pz) in positions.iter() {
					if px >> 4 == chunk_x && pz >> 4 == chunk_z {
						output.push((px, py, pz));
					}
				}
			}
		}
	}
}

/// `CountOnEveryLayerPlacement.findOnGroundYPosition`: the Y above the floor of layer `layer` of
/// a column, from `start` down. A floor is a block that is not empty or bedrock below an empty
/// block (air, water, or lava).
fn floor_on_layer(region: &Region, x: i32, start: i32, z: i32, layer: i32) -> Option<i32> {
	use scaffolding_core::instance::block::{block_name, is_air};
	let empty = |state: i32| is_air(state) || matches!(block_name(state), Some("minecraft:water" | "minecraft:lava"));
	let mut current = region.block(x, start, z);
	let mut found = 0;
	let mut y = start;
	while y > region.min_y() {
		let below = region.block(x, y - 1, z);
		if !empty(below) && empty(current) && block_name(below) != Some("minecraft:bedrock") {
			if found == layer {
				return Some(y);
			}
			found += 1;
		}
		current = below;
		y -= 1;
	}
	None
}

/// `PlacedFeature`: a configured feature and its placement modifiers.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFeature {
	/// The registry key (`minecraft:...`).
	pub key: &'static str,
	pub feature: Feature,
	pub placement: Vec<Placement>,
}

/// `FeaturePlacer.placeWithBiomeCheck`.
pub fn place_with_biome_check(feature: &'static PlacedFeature, steps: &FeatureSteps, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
	let mut context = PlacementContext {
		region,
		steps,
		top_feature: Some(feature.key),
	};
	place(feature, &mut context, random, origin)
}

/// A child placed feature runs its own modifiers without a top-level biome check.
pub(crate) fn place_nested(feature: &PlacedFeature, region: &mut Region, random: &mut WorldgenRandom, origin: Pos) -> bool {
	static EMPTY_STEPS: std::sync::OnceLock<FeatureSteps> = std::sync::OnceLock::new();
	let mut context = PlacementContext {
		region,
		steps: EMPTY_STEPS.get_or_init(FeatureSteps::default),
		top_feature: None,
	};
	place(feature, &mut context, random, origin)
}

/// `FeaturePlacer.place`: apply the modifiers depth first, as the stack of vanilla does, and place
/// the feature at each position of the last modifier.
pub fn place(feature: &PlacedFeature, context: &mut PlacementContext, random: &mut WorldgenRandom, origin: Pos) -> bool {
	let placement = &feature.placement;
	if placement.is_empty() {
		return feature.feature.place(context.region, random, origin);
	}
	let mut placed_any = false;
	let mut stack: Vec<(Pos, usize)> = vec![(origin, 0)];
	let mut modified = Vec::new();
	while let Some((pos, index)) = stack.pop() {
		modified.clear();
		placement[index].modify(context, random, pos, &mut modified);
		let next = index + 1;
		if next < placement.len() {
			for p in modified.iter().rev() {
				stack.push((*p, next));
			}
		} else {
			for p in &modified {
				placed_any |= feature.feature.place(context.region, random, *p);
			}
		}
	}
	placed_any
}
