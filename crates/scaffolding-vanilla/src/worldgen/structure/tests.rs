//! Tests of the structure placement and starts. The vanilla values come from
//! `testdata/StructureDump.java` (26.3) for the seed 12345.

use super::*;
use crate::worldgen::end::EndGenerator;
use crate::worldgen::overworld::OverworldGenerator;
use scaffolding_core::instance::dimension::DimensionType;

/// The result of one structure in the tries of a chunk.
fn result_of(tries: &[StructureTry], name: &str) -> Option<TryResult> {
	tries.iter().find(|t| t.structure == name).map(|t| t.result)
}

#[test]
fn random_spread_gives_the_vanilla_placement_chunks() {
	let seed = 12345;
	// The villages: spacing 34, separation 8, salt 10387312. The chunk -134, 36 has a vanilla
	// village start, so it is the placement chunk of its spacing cell.
	assert_eq!(placement::potential_structure_chunk(seed, 10387312, 34, 8, SpreadType::Linear, -134, 36), Some(ChunkPos::new(-134, 36)));
	assert_eq!(placement::potential_structure_chunk(seed, 10387312, 34, 8, SpreadType::Linear, -120, 50), Some(ChunkPos::new(-134, 36)));
	// The end cities use the triangular spread: spacing 20, separation 11, salt 10387313.
	assert_eq!(
		placement::potential_structure_chunk(seed, 10387313, 20, 11, SpreadType::Triangular, -198, -38),
		Some(ChunkPos::new(-198, -38))
	);
	// A spacing that is not larger than the separation gives no chunk (no panic).
	assert_eq!(placement::potential_structure_chunk(seed, 1, 4, 4, SpreadType::Linear, 0, 0), None);
}

#[test]
fn locate_uses_vanilla_start_chunks_and_offsets() {
	use scaffolding_core::instance::generator::ChunkGenerator;

	let generator = OverworldGenerator::new(12345, DimensionType::OVERWORLD);
	let buried_treasure = generator.locate_structure(&["minecraft:buried_treasure"], [-3080, 67, 2696], None).unwrap().unwrap();
	assert_eq!(buried_treasure.position, [-3079, 0, 2697]);
	let stronghold = generator.locate_structure(&["minecraft:stronghold"], [0, 64, 0], None).unwrap().unwrap();
	assert_eq!(stronghold.position, [-560, 0, -1648]);
	assert!(generator.locate_structure(&["minecraft:end_city"], [0, 64, 0], None).unwrap().is_none());
}

#[test]
fn the_overworld_starts_match_vanilla() {
	let generator = OverworldGenerator::new(12345, DimensionType::OVERWORLD);
	let rings = &generator.structures().ring_positions(&generator)["minecraft:strongholds"];
	assert_eq!(rings.order.len(), 128);
	assert_eq!(&rings.order[..3], &[ChunkPos::new(-105, 124), ChunkPos::new(-35, -103), ChunkPos::new(110, 23)]);

	let b = BoundingBox::new;
	let cases = [
		((-199, 111), "minecraft:mineshaft", TryResult::Valid((-3176, 17, 1776), Some(b(-3247, 7, 1693, -3110, 32, 1856)))),
		((-168, 110), "minecraft:mineshaft_mesa", TryResult::Valid((-2680, 99, 1760), Some(b(-2767, 87, 1681, -2616, 113, 1842)))),
		((-153, 198), "minecraft:monument", TryResult::Valid((-2440, 36, 3176), Some(b(-2477, 39, 3139, -2420, 61, 3196)))),
		((-147, 65), "minecraft:jungle_pyramid", TryResult::Valid((-2344, 73, 1048), Some(b(-2352, 64, 1040, -2341, 73, 1054)))),
		((-149, -87), "minecraft:swamp_hut", TryResult::Valid((-2376, 63, -1384), Some(b(-2384, 64, -1392, -2378, 70, -1384)))),
		((-193, 168), "minecraft:buried_treasure", TryResult::Valid((-3080, 67, 2696), Some(b(-3079, 90, 2697, -3079, 90, 2697)))),
		((-105, 124), "minecraft:stronghold", TryResult::Valid((-1680, 0, 1984), Some(b(-1693, 22, 1935, -1581, 52, 2058)))),
	];
	for ((x, z), name, want) in cases {
		let tries = generator.structure_tries(ChunkPos::new(x, z));
		assert_eq!(result_of(&tries, name), Some(want), "{name} at chunk {x}, {z}: {tries:?}");
	}

	// The template and jigsaw structures use the built-in templates. The boxes come from
	// `StructureDump.java`.
	let template_cases = [
		((-10, 83), "minecraft:igloo", TryResult::Valid((-152, 72, 1336), Some(b(-159, 90, 1330, -152, 94, 1336)))),
		((-198, 197), "minecraft:shipwreck", TryResult::Valid((-3160, 44, 3160), Some(b(-3176, 90, 3163, -3149, 98, 3171)))),
		((-134, 36), "minecraft:village_plains", TryResult::Valid((-2149, 81, 571), Some(b(-2212, 68, 517, -2094, 110, 612)))),
	];
	for ((x, z), name, want) in template_cases {
		let tries = generator.structure_tries(ChunkPos::new(x, z));
		assert_eq!(result_of(&tries, name), Some(want), "{name} at chunk {x}, {z}: {tries:?}");
	}

	// Without templates, the template structures do not start.
	let mut no_templates = OverworldGenerator::new(12345, DimensionType::OVERWORLD);
	no_templates.set_structure_templates(None);
	let tries = no_templates.structure_tries(ChunkPos::new(-134, 36));
	assert!(matches!(result_of(&tries, "minecraft:village_plains"), Some(TryResult::NoTemplate(_))), "{tries:?}");
	assert!(no_templates.structure_starts(ChunkPos::new(-134, 36)).is_empty());

	// The mineshaft start covers the chunks of its box (after `adjustBoundingBox`, which does
	// nothing without a terrain adaptation).
	let starts = generator.structure_starts(ChunkPos::new(-199, 111));
	assert_eq!(starts.len(), 1);
	assert_eq!(starts[0].bounding_box(), Some(b(-3247, 7, 1693, -3110, 32, 1856)));
	let references = generator.structure_references(ChunkPos::new(-201, 109));
	assert_eq!(references.get("minecraft:mineshaft"), Some(&vec![ChunkPos::new(-199, 111)]));
}

#[test]
fn the_end_city_start_matches_vanilla() {
	let generator = EndGenerator::new(12345, DimensionType::THE_END);
	let tries = generator.structure_tries(ChunkPos::new(-198, -38));
	// The stub and the box of the pieces are the same as in vanilla (`StructureDump.java`).
	let want = TryResult::Valid((-3161, 61, -601), Some(BoundingBox::new(-3227, 61, -686, -3149, 143, -562)));
	assert_eq!(result_of(&tries, "minecraft:end_city"), Some(want), "{tries:?}");
	// The End has only the end city set.
	assert_eq!(generator.structures().sets().iter().map(|s| s.name).collect::<Vec<_>>(), vec!["minecraft:end_cities"]);
}

/// The woodland mansion of the seed -8712331004995642117 in the dump of `StructureDump.java`:
/// the stub, and the box of all the pieces.
#[test]
fn the_mansion_start_matches_vanilla() {
	let generator = OverworldGenerator::new(-8712331004995642117, DimensionType::OVERWORLD);
	let tries = generator.structure_tries(ChunkPos::new(-122, -144));
	let want = TryResult::Valid((-1945, 62, -2297), Some(BoundingBox::new(-2004, 62, -2316, -1934, 92, -2256)));
	assert_eq!(result_of(&tries, "minecraft:mansion"), Some(want), "{tries:?}");
}

#[test]
fn the_end_column_densities_match_the_chunk_densities() {
	let generator = EndGenerator::new(12345, DimensionType::THE_END);
	let noise = generator.noise();
	let pos = ChunkPos::new(-198, -38);
	let chunk = noise.chunk_densities(pos);
	let height = crate::worldgen::end::NOISE_HEIGHT as usize;
	for (x, z) in [(0usize, 0usize), (7, 3), (8, 8), (15, 15), (3, 12)] {
		let column = noise.column_densities(pos.x * 16 + x as i32, pos.z * 16 + z as i32);
		for (y, value) in column.iter().enumerate() {
			assert_eq!(value.to_bits(), chunk[(x * height + y) * 16 + z].to_bits(), "column {x}, {z} at Y {y}");
		}
	}
}

#[test]
fn templates_and_boxes_follow_vanilla() {
	// `StructureTemplate.getBoundingBox` of a 6 x 10 x 6 ruined portal, with a pivot.
	let pivot = (3, 0, 3);
	assert_eq!(template_box((0, 5, 0), Rotation::None, pivot, Mirror::None, (6, 10, 6)), BoundingBox::new(0, 5, 0, 5, 14, 5));
	assert_eq!(template_box((0, 5, 0), Rotation::Clockwise90, pivot, Mirror::None, (6, 10, 6)), BoundingBox::new(1, 5, 0, 6, 14, 5));
	assert_eq!(template_box((0, 5, 0), Rotation::None, pivot, Mirror::FrontBack, (6, 10, 6)), BoundingBox::new(-5, 5, 0, 0, 14, 5));
	// A jigsaw block of a template turns with the rotation.
	assert_eq!(transform((13, 24, 20), Mirror::None, Rotation::Clockwise180, (0, 0, 0)), (-13, 24, -20));

	// A template from its NBT: the size and the jigsaw blocks of the first palette.
	use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtList, NbtTag};
	let ints = |v: [i32; 3]| NbtTag::List(NbtList::from_vec(v.iter().map(|i| NbtTag::Int(*i)).collect()).expect("a list of ints"));
	let mut stone = NbtCompound::new_no_name();
	stone.add("id", NbtTag::String("minecraft:stone".into()));
	let mut jigsaw = NbtCompound::new_no_name();
	jigsaw.add("id", NbtTag::String("minecraft:jigsaw".into()));
	let mut data = NbtCompound::new_no_name();
	data.add("name", NbtTag::String("minecraft:city_anchor".into()));
	let mut block_a = NbtCompound::new_no_name();
	block_a.add("pos", ints([0, 0, 0]));
	block_a.add("state", NbtTag::Int(0));
	let mut block_b = NbtCompound::new_no_name();
	block_b.add("pos", ints([1, 2, 3]));
	block_b.add("state", NbtTag::Int(1));
	block_b.add("nbt", NbtTag::Compound(data));
	let mut root = NbtCompound::new_no_name();
	root.add("size", ints([4, 5, 6]));
	root.add("palette", NbtTag::List(NbtList::from_vec(vec![NbtTag::Compound(stone), NbtTag::Compound(jigsaw)]).expect("a palette")));
	root.add(
		"blocks",
		NbtTag::List(NbtList::from_vec(vec![NbtTag::Compound(block_a), NbtTag::Compound(block_b)]).expect("the blocks")),
	);
	let template = template::StructureTemplate::from_nbt(&root).expect("a template");
	assert_eq!(template.size, (4, 5, 6));
	assert_eq!(template.palettes, 1);
	assert_eq!(template.jigsaws.len(), 1);
	assert_eq!(template.jigsaws[0].pos, (1, 2, 3));
	assert_eq!(template.jigsaws[0].name, "minecraft:city_anchor");
	assert_eq!(template.jigsaws[0].target, "minecraft:empty");
	// A template without a size is an error, not a panic.
	assert!(template::StructureTemplate::from_nbt(&NbtCompound::new_no_name()).is_err());
}

#[test]
fn frequency_reducers_follow_vanilla() {
	// `legacy_type_1` (pillager outposts) uses `1 / probability` as the bound: 0.2 gives 5.
	assert_eq!((1.0f32 / 0.2f32) as i32, 5);
	// A probability of 0 never generates and has no division by zero.
	assert!(!placement::should_generate(FrequencyReduction::LegacyType1, 12345, 0, 3, 4, 0.0));
	// Each vanilla mineshaft start of the dump passes the `legacy_type_3` reducer at 0.004.
	assert!(placement::should_generate(FrequencyReduction::LegacyType3, 12345, 0, -199, 111, 0.004));
	assert!(placement::should_generate(FrequencyReduction::LegacyType3, 12345, 0, -168, 110, 0.004));
	// And each buried treasure start passes `legacy_type_2` at 0.01.
	assert!(placement::should_generate(FrequencyReduction::LegacyType2, 12345, 0, -193, 168, 0.01));
}

/// The built-in templates.
fn reference_templates() -> Option<Arc<template::StructureTemplates>> {
	template::StructureTemplates::vanilla()
}

/// The build script gets the same jar as the reference tool.
#[test]
fn build_script_uses_the_target_jar() {
	assert_eq!(env!("SCAFFOLDING_TEMPLATE_VERSION"), crate::worldgen::TARGET_VERSION);
	assert_eq!(env!("SCAFFOLDING_TEMPLATE_JAR_SHA1"), crate::worldgen::SERVER_JAR_SHA1);
	assert_eq!(env!("SCAFFOLDING_TEMPLATE_JAR_URL"), crate::worldgen::SERVER_JAR_URL);
}

/// The built-in bundle has each template of the 26.3 jar, and each template reads.
#[test]
fn built_in_templates_read() {
	let templates = template::StructureTemplates::vanilla().expect("the built-in templates");
	let ids = templates.ids();
	assert_eq!(ids.len(), 1511);
	for id in &ids {
		assert!(templates.get(id).is_some(), "{id} does not read");
	}
	for folder in [
		"village",
		"woodland_mansion",
		"ancient_city",
		"trial_chambers",
		"trail_ruins",
		"end_city",
		"bastion",
		"nether_fossils",
		"shipwreck",
		"igloo",
	] {
		assert!(ids.iter().any(|id| id.starts_with(&format!("minecraft:{folder}/"))), "no {folder} templates");
	}
}

/// The boxes of the starts of the dump (`StructureDump.java`) for the seed 12345, by structure:
/// the matched and the total starts. The test needs the dump of `worldgen_reference`. Run it with `--ignored --nocapture` for the table.
#[test]
#[ignore]
fn start_boxes_match_the_dump() {
	let Some(templates) = reference_templates() else { return };
	let dump = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/worldgen-reference/26.3/seeds/seed_12345/structures/structures.txt");
	let Ok(text) = std::fs::read_to_string(dump) else { return };
	let mut generator = OverworldGenerator::new(12345, DimensionType::OVERWORLD);
	generator.set_structure_templates(Some(templates));
	let mut table: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
	for line in text.lines() {
		let w: Vec<&str> = line.split(' ').collect();
		if w.len() < 12 || w[0] != "try" || w[1] != "overworld" || w[5] != "valid" {
			continue;
		}
		let n = |i: usize| w[i].parse::<i32>().unwrap();
		let want = BoundingBox::new(n(9), n(10), n(11), n(12), n(13), n(14));
		let starts = generator.structure_starts(ChunkPos::new(n(2), n(3)));
		let got = starts.iter().find(|s| s.structure.name == w[4]).and_then(|s| s.pieces_box);
		let entry = table.entry(w[4].to_string()).or_default();
		entry.1 += 1;
		if got == Some(want) {
			entry.0 += 1;
		} else if entry.1 - entry.0 <= 2 {
			eprintln!("{} at {} {}: want {want:?}, got {got:?}", w[4], w[2], w[3]);
		}
	}
	for (name, (ok, total)) in &table {
		eprintln!("{name}: {ok} of {total}");
	}
	assert!(table.values().all(|(ok, total)| ok == total));
}
