//! Block-state providers used by vegetation features.

use super::Region;
use super::placement::{IntProvider, Pos, weighted};
use super::predicate::BlockPredicate;
use crate::worldgen::noise::{NoiseParameters, NoiseStack, NormalNoise};
use crate::worldgen::random::{LegacyRandom, RandomSource};
use scaffolding_core::instance::block::{property, with_property};

#[derive(Debug, Clone, PartialEq)]
pub enum PlantStateProvider {
	Constant(i32),
	RuleBased {
		fallback: Option<i32>,
		rules: Vec<(BlockPredicate, i32)>,
	},
	Weighted(Vec<(i32, i32)>),
	RandomizedInt {
		source: Box<Self>,
		property: &'static str,
		values: IntProvider,
	},
	Noise {
		noise: ProviderNoise,
		states: Vec<i32>,
	},
	DualNoise {
		noise: ProviderNoise,
		slow: ProviderNoise,
		variety: (i32, i32),
		states: Vec<i32>,
	},
	NoiseThreshold {
		noise: ProviderNoise,
		threshold: f32,
		high_chance: f32,
		default_state: i32,
		low: Vec<i32>,
		high: Vec<i32>,
	},
}

#[derive(Debug, Clone)]
pub struct ProviderNoise {
	seed: i64,
	parameters: NoiseParameters,
	scale: f32,
	noise: NoiseStack,
}

impl PartialEq for ProviderNoise {
	fn eq(&self, other: &Self) -> bool {
		self.seed == other.seed && self.parameters == other.parameters && self.scale == other.scale
	}
}

impl ProviderNoise {
	pub fn new(seed: i64, parameters: NoiseParameters, scale: f32) -> Self {
		let mut random = LegacyRandom::new(seed);
		let noise = NormalNoise::new(parameters.clone()).create(&mut random);
		Self {
			seed,
			parameters,
			scale,
			noise,
		}
	}

	fn get(&self, (x, y, z): Pos) -> f32 {
		let scale = self.scale as f64;
		self.noise.get(x as f64 * scale, y as f64 * scale, z as f64 * scale)
	}

	fn get_slow(&self, (x, y, z): Pos) -> f32 {
		let scale = self.scale;
		self.noise.get((x as f32 * scale) as f64, (y as f32 * scale) as f64, (z as f32 * scale) as f64)
	}
}

fn noise_index(noise: f32, len: usize) -> usize {
	(((1.0 + noise) / 2.0).clamp(0.0, 0.9999) * len as f32) as usize
}

pub(super) fn rule_state(rules: &[(BlockPredicate, i32)], region: &Region, pos: Pos) -> Option<i32> {
	rules.iter().find(|(predicate, _)| predicate.test(region, pos)).map(|(_, state)| *state)
}

impl PlantStateProvider {
	pub(super) fn sample(&self, region: &Region, random: &mut impl RandomSource, pos: Pos) -> Option<i32> {
		match self {
			Self::Constant(state) => Some(*state),
			Self::RuleBased {
				fallback,
				rules,
			} => rule_state(rules, region, pos).or(*fallback),
			Self::Weighted(entries) => weighted(entries, random).copied(),
			Self::RandomizedInt {
				source,
				property: name,
				values,
			} => {
				let state = source.sample(region, random, pos)?;
				if property(state, name).is_none_or(|value| value.parse::<i32>().is_err()) {
					return Some(state);
				}
				Some(with_property(state, name, &values.sample(random).to_string()).unwrap_or(state))
			}
			Self::Noise {
				noise,
				states,
			} => states.get(noise_index(noise.get(pos), states.len())).copied(),
			Self::DualNoise {
				noise,
				slow,
				variety: (min, max),
				states,
			} => {
				let t = ((slow.get_slow(pos) as f64 + 1.0) / 2.0).clamp(0.0, 1.0);
				let count = (f64::from(*min) + t * (f64::from(*max) + 1.0 - f64::from(*min))) as usize;
				// Only the selected slow-noise entry is needed. Neither sampler consumes the feature random.
				let index = noise_index(noise.get(pos), count) as i32;
				let offset = (pos.0.wrapping_add(54545 * index), pos.1, pos.2.wrapping_add(34234 * index));
				states.get(noise_index(slow.get_slow(offset), states.len())).copied()
			}
			Self::NoiseThreshold {
				noise,
				threshold,
				high_chance,
				default_state,
				low,
				high,
			} => {
				let states = if noise.get(pos) < *threshold {
					low
				} else if random.next_float() < *high_chance {
					high
				} else {
					return Some(*default_state);
				};
				(!states.is_empty()).then(|| states[random.next_int_bounded(states.len() as i32) as usize])
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::noise::Normalization;

	#[test]
	fn flower_forest_noise_matches_vanilla() {
		let noise = ProviderNoise::new(
			2345,
			NoiseParameters {
				base_octave: 0,
				base_amplitude: 0.955388882960065,
				octave_count: 1,
				normalize: Normalization::Enabled,
				amplitude_modifiers: vec![],
			},
			0.020833334,
		);
		// Vanilla 26.3 NoiseBasedStateProvider initializes with a legacy random source.
		for (pos, bits) in [
			((0, 64, 0), 0xbd8be2ec),
			((31, 92, -94), 0x3e89571e),
			((-97761, 203, 684155), 0x3f0e9b9a),
			((935, 51, -254), 0xbcf1eb60),
		] {
			assert_eq!(noise.get(pos).to_bits(), bits, "{pos:?}");
		}
	}
}
