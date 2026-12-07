use sandstone::protocol::game::world::block_state_table::BLOCK_STATE_COUNT;
use scaffolding_core::instance::block::{block_name, property};
use scaffolding_core::{Chunk, ChunkPos, Instance};

const RADIUS: i32 = 256;

// The 26.3 POI registry. Bed heads, cauldrons and lightning rods have multiple block variants.
const TYPES: &[(&str, &str)] = &[
	("minecraft:armorer", "blast_furnace"),
	("minecraft:butcher", "smoker"),
	("minecraft:cartographer", "cartography_table"),
	("minecraft:cleric", "brewing_stand"),
	("minecraft:farmer", "composter"),
	("minecraft:fisherman", "barrel"),
	("minecraft:fletcher", "fletching_table"),
	("minecraft:leatherworker", "cauldron"),
	("minecraft:librarian", "lectern"),
	("minecraft:mason", "stonecutter"),
	("minecraft:shepherd", "loom"),
	("minecraft:toolsmith", "smithing_table"),
	("minecraft:weaponsmith", "grindstone"),
	("minecraft:home", "bed"),
	("minecraft:meeting", "bell"),
	("minecraft:beehive", "beehive"),
	("minecraft:bee_nest", "bee_nest"),
	("minecraft:nether_portal", "nether_portal"),
	("minecraft:lodestone", "lodestone"),
	("minecraft:test_instance", "test_instance_block"),
	("minecraft:lightning_rod", "lightning_rod"),
];

pub(super) fn names() -> impl Iterator<Item = &'static str> {
	TYPES.iter().map(|&(name, _)| name)
}

pub(super) fn search(instance: &Instance, names: Vec<&'static str>, origin: [i32; 3]) -> impl FnOnce() -> anyhow::Result<Option<super::Hit>> + Send + 'static {
	let [x, _, z] = origin;
	let min = ChunkPos::of_block(x - RADIUS, z - RADIUS);
	let max = ChunkPos::of_block(x + RADIUS, z + RADIUS);
	let dimension = instance.dimension_type;
	let loader = instance.loader();
	let template = instance.template().cloned();
	// Take cheap copies on the game thread so unsaved edits take precedence over disk data.
	let mut chunks = Vec::new();
	for cx in min.x..=max.x {
		for cz in min.z..=max.z {
			let dx = i64::from(x - x.clamp(cx * 16, cx * 16 + 15));
			let dz = i64::from(z - z.clamp(cz * 16, cz * 16 + 15));
			let distance = dx * dx + dz * dz;
			if distance <= i64::from(RADIUS).pow(2) {
				let pos = ChunkPos::new(cx, cz);
				chunks.push((distance, pos, instance.chunk_snapshot(pos)));
			}
		}
	}
	move || {
		let mut best_distance = i64::from(RADIUS).pow(2);
		let mut best = None;
		let states = matching_states(&names);
		chunks.sort_by_key(|(distance, pos, _)| (*distance, *pos));
		for (distance, pos, snapshot) in chunks {
			if distance > best_distance {
				break;
			}
			let stored = match (snapshot, &loader) {
				(None, Some(loader)) => loader.load(pos, &dimension)?,
				(chunk, _) => chunk,
			};
			let chunk = stored.as_ref().or_else(|| template.as_ref()?.chunk(pos));
			if let Some(chunk) = chunk {
				search_chunk(chunk, &states, origin, &mut best_distance, &mut best);
			}
		}
		Ok(best)
	}
}

fn matching_states(names: &[&str]) -> Vec<Option<&'static str>> {
	let types: Vec<_> = TYPES.iter().copied().filter(|(name, _)| names.contains(name)).collect();
	(0..BLOCK_STATE_COUNT)
		.map(|state| {
			let block = block_name(state)?.strip_prefix("minecraft:")?;
			types
				.iter()
				.find(|(_, kind)| match *kind {
					"bed" => block.ends_with("_bed") && property(state, "part") == Some("head"),
					"cauldron" => block == "cauldron" || block.ends_with("_cauldron"),
					"lightning_rod" => block.ends_with("lightning_rod"),
					kind => block == kind,
				})
				.map(|&(name, _)| name)
		})
		.collect()
}

fn search_chunk(chunk: &Chunk, states: &[Option<&str>], origin: [i32; 3], best_distance: &mut i64, best: &mut Option<super::Hit>) {
	let pos = chunk.pos();
	for (section_y, section) in chunk.sections().iter().enumerate() {
		let y = chunk.min_y() + section_y as i32 * 16;
		let dy = i64::from(origin[1]) - i64::from(origin[1].clamp(y, y + 15));
		if section.is_empty() || dy.abs() > i64::from(RADIUS) || dy * dy > *best_distance {
			continue;
		}
		for (index, state) in section.block_states().enumerate() {
			let Some(&Some(name)) = states.get(usize::from(state)) else { continue };
			let position = [pos.x * 16 + (index & 15) as i32, y + (index >> 8) as i32, pos.z * 16 + ((index >> 4) & 15) as i32];
			let distance = position.into_iter().zip(origin).map(|(a, b)| (i64::from(a) - i64::from(b)).pow(2)).sum();
			if distance < *best_distance || (distance == *best_distance && best.is_none()) {
				*best_distance = distance;
				*best = Some(super::Hit {
					name: name.to_owned(),
					position,
				});
			}
		}
	}
}
