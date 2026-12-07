//! `FeatureSorter.buildFeaturesPerStep`: the order of the placed features in each decoration
//! step, and the index of each feature in its step. The index is part of the feature seed
//! (`setFeatureSeed`), so it must be the vanilla index.

use super::placement::PlacedFeature;
use scaffolding_core::instance::generator::biome_id;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The features of one biome (`BiomeGenerationSettings.features`): the index of each feature of
/// each step in `FeatureSteps`, and the keys of all its features.
#[derive(Debug, Clone, Default)]
pub struct BiomeFeatures {
	steps: Vec<Vec<usize>>,
	keys: Vec<&'static str>,
}

impl BiomeFeatures {
	/// The indices of the features of a step.
	pub fn step(&self, step: usize) -> &[usize] {
		self.steps.get(step).map_or(&[], |s| s.as_slice())
	}

	/// `hasFeature`: the biome has this placed feature in any step.
	pub fn has_feature(&self, key: &str) -> bool {
		self.keys.contains(&key)
	}
}

/// The sorted features of each step of a biome source, and the features of each biome.
#[derive(Debug, Default)]
pub struct FeatureSteps {
	steps: Vec<Vec<&'static PlacedFeature>>,
	biomes: HashMap<i32, BiomeFeatures>,
}

/// The features of one biome as data: the biome key and the keys of the placed features of each
/// step.
pub type BiomeFeatureList = (&'static str, &'static [&'static [&'static str]]);

impl FeatureSteps {
	/// `buildFeaturesPerStep` over the possible biomes of a biome source, in the order of
	/// `possibleBiomes`. `lookup` gives each placed feature by key. A key that `lookup` does not
	/// have is left out.
	pub fn build(biomes: &[BiomeFeatureList], lookup: impl Fn(&str) -> Option<&'static PlacedFeature>) -> Self {
		// `FeatureData`: (step, feature index) is the sort key, as in the vanilla comparator.
		type Node = (usize, usize);
		let mut index_of: HashMap<&'static str, usize> = HashMap::new();
		let mut features: Vec<&'static PlacedFeature> = Vec::new();
		let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
		let mut max_step = 0;
		for (_, steps) in biomes {
			max_step = max_step.max(steps.len());
			let mut list: Vec<Node> = Vec::new();
			for (step, keys) in steps.iter().enumerate() {
				for key in keys.iter() {
					let Some(feature) = lookup(key) else { continue };
					let index = *index_of.entry(feature.key).or_insert_with(|| {
						features.push(feature);
						features.len() - 1
					});
					list.push((step, index));
				}
			}
			for (i, node) in list.iter().enumerate() {
				let next = edges.entry(*node).or_default();
				if let Some(after) = list.get(i + 1) {
					next.insert(*after);
				}
			}
		}

		// `Graph.depthFirstSearch` from each node in the order of the map. Vanilla fails on a
		// cycle. Here a node in progress is skipped.
		fn visit(
			node: (usize, usize),
			edges: &BTreeMap<(usize, usize), BTreeSet<(usize, usize)>>,
			discovered: &mut BTreeSet<(usize, usize)>,
			visiting: &mut BTreeSet<(usize, usize)>,
			out: &mut Vec<(usize, usize)>,
		) {
			if discovered.contains(&node) || visiting.contains(&node) {
				return;
			}
			visiting.insert(node);
			if let Some(next) = edges.get(&node) {
				for n in next {
					visit(*n, edges, discovered, visiting, out);
				}
			}
			visiting.remove(&node);
			discovered.insert(node);
			out.push(node);
		}
		let mut discovered = BTreeSet::new();
		let mut visiting = BTreeSet::new();
		let mut sorted = Vec::new();
		for node in edges.keys() {
			visit(*node, &edges, &mut discovered, &mut visiting, &mut sorted);
		}
		sorted.reverse();

		let mut steps: Vec<Vec<&'static PlacedFeature>> = vec![Vec::new(); max_step];
		let mut step_index: Vec<HashMap<&'static str, usize>> = vec![HashMap::new(); max_step];
		for (step, index) in sorted {
			let feature = features[index];
			step_index[step].insert(feature.key, steps[step].len());
			steps[step].push(feature);
		}

		let mut by_biome = HashMap::new();
		for (biome, list) in biomes {
			let mut features = BiomeFeatures::default();
			for (step, keys) in list.iter().enumerate() {
				let indices = keys.iter().filter_map(|k| lookup(k)).filter_map(|f| step_index[step].get(f.key).copied()).collect();
				features.steps.push(indices);
				features.keys.extend(keys.iter().filter_map(|k| lookup(k)).map(|f| f.key));
			}
			by_biome.insert(biome_id(biome), features);
		}
		Self {
			steps,
			biomes: by_biome,
		}
	}

	/// The number of steps (the longest feature list of a biome).
	pub fn step_count(&self) -> usize {
		self.steps.len()
	}

	/// The feature at an index of a step.
	pub fn feature(&self, step: usize, index: usize) -> Option<&'static PlacedFeature> {
		self.steps.get(step).and_then(|s| s.get(index)).copied()
	}

	/// The features of a biome by ID, or `None` for a biome that the source does not have.
	pub fn biome(&self, biome: i32) -> Option<&BiomeFeatures> {
		self.biomes.get(&biome)
	}

	/// The keys of the features of a step, in order.
	pub fn step_keys(&self, step: usize) -> Vec<&'static str> {
		self.steps.get(step).map_or(Vec::new(), |s| s.iter().map(|f| f.key).collect())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::worldgen::feature::overworld::{OVERWORLD_BIOME_FEATURES, overworld_feature_steps, overworld_placed_features};

	/// Each placed feature of the overworld biomes is in one step of the sort, and each biome of
	/// the parameter list has its feature list.
	#[test]
	fn the_overworld_sort_has_each_feature_once() {
		let steps = overworld_feature_steps();
		assert_eq!(steps.step_count(), 11);
		let total: usize = (0..11).map(|s| steps.step_keys(s).len()).sum();
		assert_eq!(total, overworld_placed_features().len());
		assert_eq!(total, 171);
		for (biome, _) in OVERWORLD_BIOME_FEATURES {
			assert!(steps.biome(biome_id(biome)).is_some(), "{biome}");
		}
		// The freeze feature is the last feature of the last step of each biome.
		assert_eq!(steps.step_keys(10), vec!["minecraft:freeze_top_layer"]);
	}
}
