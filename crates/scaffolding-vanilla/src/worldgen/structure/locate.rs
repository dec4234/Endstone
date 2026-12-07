use super::{PlacementKind, StructureSetDef, StructureSource, StructureState, TryResult, placement, structure};
use scaffolding_core::ChunkPos;
use scaffolding_core::instance::generator::LocatedStructure;
use scaffolding_core::instance::loader::ChunkLoader;

/// Vanilla's `/locate structure` limit, measured in placement cells.
const SEARCH_RADIUS: i32 = 100;

impl StructureState {
	/// Search the concentric ring placements, then the random-spread placements one ring at
	/// a time. Vanilla takes the first valid start per placement in a ring and stops after
	/// comparing the hits from that ring to the best concentric-ring hit.
	pub fn locate(&self, source: &dyn StructureSource, names: &[&str], origin: [i32; 3], loader: Option<&dyn ChunkLoader>) -> anyhow::Result<Option<LocatedStructure>> {
		let [x, _, z] = origin;
		anyhow::ensure!(
			(-30_000_000..=30_000_000).contains(&x) && (-30_000_000..=30_000_000).contains(&z),
			"the search origin is outside the world"
		);
		let origin_chunk = ChunkPos::of_block(x, z);
		let possible_biomes = source.possible_biomes();
		let mut random_spread = Vec::new();
		let mut best = None;
		let mut best_distance = f64::INFINITY;
		let mut consider = |hit: LocatedStructure| {
			let distance = distance_squared(origin, hit.position);
			if distance < best_distance {
				best_distance = distance;
				best = Some(hit);
			}
		};
		for &set in self.sets() {
			// A shared set can contain structures from different biome sources.
			let requested: Vec<_> = names
				.iter()
				.copied()
				.filter(|name| set.structures.iter().any(|(id, _)| id == name))
				.filter(|name| structure(name).is_some_and(|def| def.biomes.iter().any(|biome| possible_biomes.contains(biome))))
				.collect();
			if requested.is_empty() {
				continue;
			}
			let check = move |pos| self.locate_candidate(source, loader, set, &requested, pos);
			match set.placement.kind {
				PlacementKind::ConcentricRings {
					..
				} => {
					if let Some(rings) = self.ring_positions(source).get(set.name) {
						let mut candidates = rings.order.clone();
						// The concentric placement ranks chunks by their center at Y=32.
						candidates.sort_by_key(|pos| distance_squared(origin, [pos.x * 16 + 8, 32, pos.z * 16 + 8]) as u64);
						for pos in candidates {
							if let Some(hit) = check(pos)? {
								consider(hit);
								break;
							}
						}
					}
				}
				PlacementKind::RandomSpread {
					spacing,
					separation,
					spread_type,
				} => {
					random_spread.push(move |radius| {
						let mut at = |dx, dz| {
							let pos = placement::potential_structure_chunk(
								self.seed(),
								set.placement.salt,
								spacing,
								separation,
								spread_type,
								origin_chunk.x + dx * spacing,
								origin_chunk.z + dz * spacing,
							);
							pos.map_or(Ok(None), &check)
						};
						search_ring(radius, &mut at)
					});
				}
			}
		}
		if !random_spread.is_empty() {
			for radius in 0..=SEARCH_RADIUS {
				let mut found = false;
				for search in &random_spread {
					if let Some(hit) = search(radius)? {
						consider(hit);
						found = true;
					}
				}
				if found {
					break;
				}
			}
		}
		Ok(best)
	}

	fn locate_candidate(&self, source: &dyn StructureSource, loader: Option<&dyn ChunkLoader>, set: &StructureSetDef, names: &[&str], pos: ChunkPos) -> anyhow::Result<Option<LocatedStructure>> {
		let saved = match loader {
			Some(loader) => loader.structure_starts(pos)?,
			None => None,
		};
		let name = if let Some(saved) = saved {
			names.iter().copied().find(|name| saved.iter().any(|id| id == name))
		} else {
			let mut tries = Vec::new();
			self.try_set(source, set, pos, &mut tries);
			tries
				.iter()
				.find(|(attempt, _)| matches!(attempt.result, TryResult::Valid(..)) && names.contains(&attempt.structure))
				.map(|(attempt, _)| attempt.structure)
		};
		let (x, y, z) = set.placement.locate_offset;
		Ok(name.map(|name| LocatedStructure {
			name: name.to_owned(),
			position: [pos.x * 16 + x, y, pos.z * 16 + z],
		}))
	}
}

fn search_ring<T>(radius: i32, mut at: impl FnMut(i32, i32) -> anyhow::Result<Option<T>>) -> anyhow::Result<Option<T>> {
	for x in -radius..=radius {
		if x.abs() == radius {
			for z in -radius..=radius {
				if let Some(hit) = at(x, z)? {
					return Ok(Some(hit));
				}
			}
		} else {
			for z in [-radius, radius] {
				if let Some(hit) = at(x, z)? {
					return Ok(Some(hit));
				}
			}
		}
	}
	Ok(None)
}

fn distance_squared(a: [i32; 3], b: [i32; 3]) -> f64 {
	a.into_iter().zip(b).map(|(a, b)| (f64::from(a) - f64::from(b)).powi(2)).sum()
}
