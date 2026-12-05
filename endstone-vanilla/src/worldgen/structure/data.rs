//! The vanilla 26.3 structure sets, structures, and start pools. `testdata/structures.py` writes
//! this file from the data pack, and `check-data` compares it with the data pack again.

use super::*;
use crate::worldgen::carver::UniformHeight;
use crate::worldgen::feature::HeightmapType;
use crate::worldgen::material::VerticalAnchor;

/// The structure sets (`worldgen/structure_set`), in the registry order.
pub static STRUCTURE_SETS: &[StructureSetDef] = &[
	StructureSetDef {
		name: "minecraft:abandoned_camp",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 37,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 91231127,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[
			("minecraft:abandoned_camp_bamboo_jungle", 1),
			("minecraft:abandoned_camp_birch_forest", 1),
			("minecraft:abandoned_camp_cherry_grove", 1),
			("minecraft:abandoned_camp_dappled_forest", 1),
			("minecraft:abandoned_camp_flower_forest", 1),
			("minecraft:abandoned_camp_forest", 1),
			("minecraft:abandoned_camp_meadow", 1),
			("minecraft:abandoned_camp_old_growth_pine_taiga", 1),
			("minecraft:abandoned_camp_old_growth_birch_forest", 1),
			("minecraft:abandoned_camp_old_growth_spruce_taiga", 1),
			("minecraft:abandoned_camp_pale_garden", 1),
			("minecraft:abandoned_camp_savanna", 1),
			("minecraft:abandoned_camp_snowy_taiga", 1),
			("minecraft:abandoned_camp_sparse_jungle", 1),
			("minecraft:abandoned_camp_swamp", 1),
			("minecraft:abandoned_camp_taiga", 1),
			("minecraft:abandoned_camp_windswept_forest", 1),
			("minecraft:abandoned_camp_wooded_badlands", 1),
		],
	},
	StructureSetDef {
		name: "minecraft:ancient_cities",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 24,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 20083232,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:ancient_city", 1)],
	},
	StructureSetDef {
		name: "minecraft:buried_treasures",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 1,
				separation: 0,
				spread_type: SpreadType::Linear,
			},
			salt: 0,
			frequency: 0.01,
			reduction: FrequencyReduction::LegacyType2,
			exclusion: None,
			locate_offset: (9, 0, 9),
		},
		structures: &[("minecraft:buried_treasure", 1)],
	},
	StructureSetDef {
		name: "minecraft:desert_pyramids",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 14357617,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:desert_pyramid", 1)],
	},
	StructureSetDef {
		name: "minecraft:end_cities",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 20,
				separation: 11,
				spread_type: SpreadType::Triangular,
			},
			salt: 10387313,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:end_city", 1)],
	},
	StructureSetDef {
		name: "minecraft:igloos",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 14357618,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:igloo", 1)],
	},
	StructureSetDef {
		name: "minecraft:jungle_temples",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 14357619,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:jungle_pyramid", 1)],
	},
	StructureSetDef {
		name: "minecraft:mineshafts",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 1,
				separation: 0,
				spread_type: SpreadType::Linear,
			},
			salt: 0,
			frequency: 0.004,
			reduction: FrequencyReduction::LegacyType3,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:mineshaft", 1), ("minecraft:mineshaft_mesa", 1)],
	},
	StructureSetDef {
		name: "minecraft:nether_complexes",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 27,
				separation: 4,
				spread_type: SpreadType::Linear,
			},
			salt: 30084232,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:fortress", 2), ("minecraft:bastion_remnant", 3)],
	},
	StructureSetDef {
		name: "minecraft:nether_fossils",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 2,
				separation: 1,
				spread_type: SpreadType::Linear,
			},
			salt: 14357921,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:nether_fossil", 1)],
	},
	StructureSetDef {
		name: "minecraft:ocean_monuments",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 5,
				spread_type: SpreadType::Triangular,
			},
			salt: 10387313,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:monument", 1)],
	},
	StructureSetDef {
		name: "minecraft:ocean_ruins",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 20,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 14357621,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:ocean_ruin_cold", 1), ("minecraft:ocean_ruin_warm", 1)],
	},
	StructureSetDef {
		name: "minecraft:pillager_outposts",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 165745296,
			frequency: 0.2,
			reduction: FrequencyReduction::LegacyType1,
			exclusion: Some(ExclusionZone {
				other_set: "minecraft:villages",
				chunk_count: 10,
			}),
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:pillager_outpost", 1)],
	},
	StructureSetDef {
		name: "minecraft:ruined_portals",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 40,
				separation: 15,
				spread_type: SpreadType::Linear,
			},
			salt: 34222645,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[
			("minecraft:ruined_portal", 1),
			("minecraft:ruined_portal_desert", 1),
			("minecraft:ruined_portal_jungle", 1),
			("minecraft:ruined_portal_swamp", 1),
			("minecraft:ruined_portal_mountain", 1),
			("minecraft:ruined_portal_ocean", 1),
			("minecraft:ruined_portal_nether", 1),
		],
	},
	StructureSetDef {
		name: "minecraft:shipwrecks",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 24,
				separation: 4,
				spread_type: SpreadType::Linear,
			},
			salt: 165745295,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:shipwreck", 1), ("minecraft:shipwreck_beached", 1)],
	},
	StructureSetDef {
		name: "minecraft:strongholds",
		placement: Placement {
			kind: PlacementKind::ConcentricRings {
				distance: 32,
				spread: 3,
				count: 128,
				preferred_biomes: &[
					"minecraft:plains",
					"minecraft:sunflower_plains",
					"minecraft:snowy_plains",
					"minecraft:ice_spikes",
					"minecraft:desert",
					"minecraft:forest",
					"minecraft:flower_forest",
					"minecraft:birch_forest",
					"minecraft:dark_forest",
					"minecraft:pale_garden",
					"minecraft:old_growth_birch_forest",
					"minecraft:old_growth_pine_taiga",
					"minecraft:old_growth_spruce_taiga",
					"minecraft:taiga",
					"minecraft:snowy_taiga",
					"minecraft:savanna",
					"minecraft:savanna_plateau",
					"minecraft:windswept_hills",
					"minecraft:windswept_gravelly_hills",
					"minecraft:windswept_forest",
					"minecraft:windswept_savanna",
					"minecraft:jungle",
					"minecraft:sparse_jungle",
					"minecraft:bamboo_jungle",
					"minecraft:badlands",
					"minecraft:eroded_badlands",
					"minecraft:wooded_badlands",
					"minecraft:meadow",
					"minecraft:cherry_grove",
					"minecraft:grove",
					"minecraft:snowy_slopes",
					"minecraft:frozen_peaks",
					"minecraft:jagged_peaks",
					"minecraft:stony_peaks",
					"minecraft:mushroom_fields",
					"minecraft:dripstone_caves",
					"minecraft:lush_caves",
					"minecraft:sulfur_caves",
				],
			},
			salt: 0,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:stronghold", 1)],
	},
	StructureSetDef {
		name: "minecraft:swamp_huts",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 32,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 14357620,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:swamp_hut", 1)],
	},
	StructureSetDef {
		name: "minecraft:trail_ruins",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 34,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 83469867,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:trail_ruins", 1)],
	},
	StructureSetDef {
		name: "minecraft:trial_chambers",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 34,
				separation: 12,
				spread_type: SpreadType::Linear,
			},
			salt: 94251327,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:trial_chambers", 1)],
	},
	StructureSetDef {
		name: "minecraft:villages",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 34,
				separation: 8,
				spread_type: SpreadType::Linear,
			},
			salt: 10387312,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[
			("minecraft:village_plains", 1),
			("minecraft:village_desert", 1),
			("minecraft:village_savanna", 1),
			("minecraft:village_snowy", 1),
			("minecraft:village_taiga", 1),
		],
	},
	StructureSetDef {
		name: "minecraft:woodland_mansions",
		placement: Placement {
			kind: PlacementKind::RandomSpread {
				spacing: 80,
				separation: 20,
				spread_type: SpreadType::Triangular,
			},
			salt: 10387319,
			frequency: 1.0,
			reduction: FrequencyReduction::Default,
			exclusion: None,
			locate_offset: (0, 0, 0),
		},
		structures: &[("minecraft:mansion", 1)],
	},
];

/// The structures (`worldgen/structure`), in the registry order. The biome lists have the tags
/// resolved.
pub static STRUCTURES: &[StructureDef] = &[
	StructureDef {
		name: "minecraft:abandoned_camp_bamboo_jungle",
		biomes: &["minecraft:bamboo_jungle"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/bamboo_jungle",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_birch_forest",
		biomes: &["minecraft:birch_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/birch_forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_cherry_grove",
		biomes: &["minecraft:cherry_grove"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/cherry_grove",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_dappled_forest",
		biomes: &["minecraft:dappled_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/dappled_forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_flower_forest",
		biomes: &["minecraft:flower_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/flower_forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_forest",
		biomes: &["minecraft:forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_meadow",
		biomes: &["minecraft:meadow"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/meadow",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_old_growth_birch_forest",
		biomes: &["minecraft:old_growth_birch_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/old_growth_birch_forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_old_growth_pine_taiga",
		biomes: &["minecraft:old_growth_pine_taiga"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/old_growth_pine_taiga",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_old_growth_spruce_taiga",
		biomes: &["minecraft:old_growth_spruce_taiga"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_pale_garden",
		biomes: &["minecraft:pale_garden"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/pale_garden",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_savanna",
		biomes: &["minecraft:savanna"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/savanna",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_snowy_taiga",
		biomes: &["minecraft:snowy_taiga"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/snowy_taiga",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_sparse_jungle",
		biomes: &["minecraft:sparse_jungle"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/sparse_jungle",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_swamp",
		biomes: &["minecraft:swamp"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/swamp",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_taiga",
		biomes: &["minecraft:taiga"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/taiga",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_windswept_forest",
		biomes: &["minecraft:windswept_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/windswept_forest",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:abandoned_camp_wooded_badlands",
		biomes: &["minecraft:wooded_badlands"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:abandoned_camp/tent/wooded_badlands",
			start_jigsaw_name: None,
			size: 2,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:ancient_city",
		biomes: &["minecraft:deep_dark"],
		step: 7,
		terrain_adaptation: TerrainAdaptation::BeardBox,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:ancient_city/city_center",
			start_jigsaw_name: Some("minecraft:city_anchor"),
			size: 7,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(-27)),
			project_start_to_heightmap: None,
			max_distance_from_center: (116, 116),
			use_expansion_hack: false,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:bastion_remnant",
		biomes: &["minecraft:crimson_forest", "minecraft:nether_wastes", "minecraft:soul_sand_valley", "minecraft:warped_forest"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:bastion/starts",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(33)),
			project_start_to_heightmap: None,
			max_distance_from_center: (80, 80),
			use_expansion_hack: false,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:buried_treasure",
		biomes: &["minecraft:beach", "minecraft:snowy_beach"],
		step: 3,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::BuriedTreasure,
	},
	StructureDef {
		name: "minecraft:desert_pyramid",
		biomes: &["minecraft:desert"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::DesertPyramid,
	},
	StructureDef {
		name: "minecraft:end_city",
		biomes: &["minecraft:end_highlands", "minecraft:end_midlands"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::EndCity,
	},
	StructureDef {
		name: "minecraft:fortress",
		biomes: &[
			"minecraft:nether_wastes",
			"minecraft:soul_sand_valley",
			"minecraft:crimson_forest",
			"minecraft:warped_forest",
			"minecraft:basalt_deltas",
		],
		step: 7,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::NetherFortress,
	},
	StructureDef {
		name: "minecraft:igloo",
		biomes: &["minecraft:snowy_taiga", "minecraft:snowy_plains", "minecraft:snowy_slopes"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Igloo,
	},
	StructureDef {
		name: "minecraft:jungle_pyramid",
		biomes: &["minecraft:bamboo_jungle", "minecraft:jungle"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::JungleTemple,
	},
	StructureDef {
		name: "minecraft:mansion",
		biomes: &["minecraft:dark_forest", "minecraft:pale_garden"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Mansion,
	},
	StructureDef {
		name: "minecraft:mineshaft",
		biomes: &[
			"minecraft:deep_frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:deep_ocean",
			"minecraft:deep_lukewarm_ocean",
			"minecraft:frozen_ocean",
			"minecraft:ocean",
			"minecraft:cold_ocean",
			"minecraft:lukewarm_ocean",
			"minecraft:warm_ocean",
			"minecraft:river",
			"minecraft:frozen_river",
			"minecraft:beach",
			"minecraft:snowy_beach",
			"minecraft:meadow",
			"minecraft:frozen_peaks",
			"minecraft:jagged_peaks",
			"minecraft:stony_peaks",
			"minecraft:snowy_slopes",
			"minecraft:cherry_grove",
			"minecraft:windswept_hills",
			"minecraft:windswept_forest",
			"minecraft:windswept_gravelly_hills",
			"minecraft:taiga",
			"minecraft:snowy_taiga",
			"minecraft:old_growth_pine_taiga",
			"minecraft:old_growth_spruce_taiga",
			"minecraft:bamboo_jungle",
			"minecraft:jungle",
			"minecraft:sparse_jungle",
			"minecraft:forest",
			"minecraft:flower_forest",
			"minecraft:birch_forest",
			"minecraft:old_growth_birch_forest",
			"minecraft:dappled_forest",
			"minecraft:dark_forest",
			"minecraft:pale_garden",
			"minecraft:grove",
			"minecraft:stony_shore",
			"minecraft:mushroom_fields",
			"minecraft:ice_spikes",
			"minecraft:windswept_savanna",
			"minecraft:desert",
			"minecraft:savanna",
			"minecraft:snowy_plains",
			"minecraft:plains",
			"minecraft:sunflower_plains",
			"minecraft:swamp",
			"minecraft:mangrove_swamp",
			"minecraft:savanna_plateau",
			"minecraft:dripstone_caves",
			"minecraft:lush_caves",
			"minecraft:sulfur_caves",
		],
		step: 3,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Mineshaft {
			mesa: false,
		},
	},
	StructureDef {
		name: "minecraft:mineshaft_mesa",
		biomes: &["minecraft:badlands", "minecraft:eroded_badlands", "minecraft:wooded_badlands"],
		step: 3,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Mineshaft {
			mesa: true,
		},
	},
	StructureDef {
		name: "minecraft:monument",
		biomes: &["minecraft:deep_frozen_ocean", "minecraft:deep_cold_ocean", "minecraft:deep_ocean", "minecraft:deep_lukewarm_ocean"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::OceanMonument,
	},
	StructureDef {
		name: "minecraft:nether_fossil",
		biomes: &["minecraft:soul_sand_valley"],
		step: 7,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::NetherFossil {
			height: StartHeight::Uniform(UniformHeight {
				min: VerticalAnchor::Absolute(32),
				max: VerticalAnchor::BelowTop(2),
			}),
		},
	},
	StructureDef {
		name: "minecraft:ocean_ruin_cold",
		biomes: &[
			"minecraft:frozen_ocean",
			"minecraft:cold_ocean",
			"minecraft:ocean",
			"minecraft:deep_frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:deep_ocean",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::OceanRuin {
			warm: false,
			large_probability: 0.3,
			cluster_probability: 0.9,
		},
	},
	StructureDef {
		name: "minecraft:ocean_ruin_warm",
		biomes: &["minecraft:lukewarm_ocean", "minecraft:warm_ocean", "minecraft:deep_lukewarm_ocean"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::OceanRuin {
			warm: true,
			large_probability: 0.3,
			cluster_probability: 0.9,
		},
	},
	StructureDef {
		name: "minecraft:pillager_outpost",
		biomes: &[
			"minecraft:desert",
			"minecraft:plains",
			"minecraft:savanna",
			"minecraft:snowy_plains",
			"minecraft:taiga",
			"minecraft:meadow",
			"minecraft:frozen_peaks",
			"minecraft:jagged_peaks",
			"minecraft:stony_peaks",
			"minecraft:snowy_slopes",
			"minecraft:cherry_grove",
			"minecraft:grove",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:pillager_outpost/base_plates",
			start_jigsaw_name: None,
			size: 7,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:ruined_portal",
		biomes: &[
			"minecraft:beach",
			"minecraft:snowy_beach",
			"minecraft:river",
			"minecraft:frozen_river",
			"minecraft:taiga",
			"minecraft:snowy_taiga",
			"minecraft:old_growth_pine_taiga",
			"minecraft:old_growth_spruce_taiga",
			"minecraft:forest",
			"minecraft:flower_forest",
			"minecraft:birch_forest",
			"minecraft:old_growth_birch_forest",
			"minecraft:dappled_forest",
			"minecraft:dark_forest",
			"minecraft:pale_garden",
			"minecraft:grove",
			"minecraft:mushroom_fields",
			"minecraft:ice_spikes",
			"minecraft:dripstone_caves",
			"minecraft:lush_caves",
			"minecraft:sulfur_caves",
			"minecraft:savanna",
			"minecraft:snowy_plains",
			"minecraft:plains",
			"minecraft:sunflower_plains",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[
			RuinedPortalSetup {
				placement: PortalPlacement::Underground,
				air_pocket_probability: 1.0,
				mossiness: 0.2,
				overgrown: false,
				vines: false,
				can_be_cold: true,
				replace_with_blackstone: false,
				weight: 0.5,
			},
			RuinedPortalSetup {
				placement: PortalPlacement::OnLandSurface,
				air_pocket_probability: 0.0,
				mossiness: 0.2,
				overgrown: false,
				vines: false,
				can_be_cold: true,
				replace_with_blackstone: false,
				weight: 0.5,
			},
		]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_desert",
		biomes: &["minecraft:desert"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[RuinedPortalSetup {
			placement: PortalPlacement::PartlyBuried,
			air_pocket_probability: 0.0,
			mossiness: 0.0,
			overgrown: false,
			vines: false,
			can_be_cold: false,
			replace_with_blackstone: false,
			weight: 1.0,
		}]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_jungle",
		biomes: &["minecraft:bamboo_jungle", "minecraft:jungle", "minecraft:sparse_jungle"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[RuinedPortalSetup {
			placement: PortalPlacement::OnLandSurface,
			air_pocket_probability: 0.0,
			mossiness: 0.8,
			overgrown: true,
			vines: true,
			can_be_cold: false,
			replace_with_blackstone: false,
			weight: 1.0,
		}]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_mountain",
		biomes: &[
			"minecraft:badlands",
			"minecraft:eroded_badlands",
			"minecraft:wooded_badlands",
			"minecraft:windswept_hills",
			"minecraft:windswept_forest",
			"minecraft:windswept_gravelly_hills",
			"minecraft:savanna_plateau",
			"minecraft:windswept_savanna",
			"minecraft:stony_shore",
			"minecraft:meadow",
			"minecraft:frozen_peaks",
			"minecraft:jagged_peaks",
			"minecraft:stony_peaks",
			"minecraft:snowy_slopes",
			"minecraft:cherry_grove",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[
			RuinedPortalSetup {
				placement: PortalPlacement::InMountain,
				air_pocket_probability: 1.0,
				mossiness: 0.2,
				overgrown: false,
				vines: false,
				can_be_cold: true,
				replace_with_blackstone: false,
				weight: 0.5,
			},
			RuinedPortalSetup {
				placement: PortalPlacement::OnLandSurface,
				air_pocket_probability: 0.0,
				mossiness: 0.2,
				overgrown: false,
				vines: false,
				can_be_cold: true,
				replace_with_blackstone: false,
				weight: 0.5,
			},
		]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_nether",
		biomes: &[
			"minecraft:nether_wastes",
			"minecraft:soul_sand_valley",
			"minecraft:crimson_forest",
			"minecraft:warped_forest",
			"minecraft:basalt_deltas",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[RuinedPortalSetup {
			placement: PortalPlacement::InNether,
			air_pocket_probability: 0.0,
			mossiness: 0.0,
			overgrown: false,
			vines: false,
			can_be_cold: false,
			replace_with_blackstone: true,
			weight: 1.0,
		}]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_ocean",
		biomes: &[
			"minecraft:deep_frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:deep_ocean",
			"minecraft:deep_lukewarm_ocean",
			"minecraft:frozen_ocean",
			"minecraft:ocean",
			"minecraft:cold_ocean",
			"minecraft:lukewarm_ocean",
			"minecraft:warm_ocean",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[RuinedPortalSetup {
			placement: PortalPlacement::OnOceanFloor,
			air_pocket_probability: 0.0,
			mossiness: 0.8,
			overgrown: false,
			vines: false,
			can_be_cold: true,
			replace_with_blackstone: false,
			weight: 1.0,
		}]),
	},
	StructureDef {
		name: "minecraft:ruined_portal_swamp",
		biomes: &["minecraft:swamp", "minecraft:mangrove_swamp"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::RuinedPortal(&[RuinedPortalSetup {
			placement: PortalPlacement::OnOceanFloor,
			air_pocket_probability: 0.0,
			mossiness: 0.5,
			overgrown: false,
			vines: true,
			can_be_cold: false,
			replace_with_blackstone: false,
			weight: 1.0,
		}]),
	},
	StructureDef {
		name: "minecraft:shipwreck",
		biomes: &[
			"minecraft:deep_frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:deep_ocean",
			"minecraft:deep_lukewarm_ocean",
			"minecraft:frozen_ocean",
			"minecraft:ocean",
			"minecraft:cold_ocean",
			"minecraft:lukewarm_ocean",
			"minecraft:warm_ocean",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Shipwreck {
			beached: false,
		},
	},
	StructureDef {
		name: "minecraft:shipwreck_beached",
		biomes: &["minecraft:beach", "minecraft:snowy_beach"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::Shipwreck {
			beached: true,
		},
	},
	StructureDef {
		name: "minecraft:stronghold",
		biomes: &[
			"minecraft:mushroom_fields",
			"minecraft:deep_frozen_ocean",
			"minecraft:frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:cold_ocean",
			"minecraft:deep_ocean",
			"minecraft:ocean",
			"minecraft:deep_lukewarm_ocean",
			"minecraft:lukewarm_ocean",
			"minecraft:warm_ocean",
			"minecraft:stony_shore",
			"minecraft:swamp",
			"minecraft:mangrove_swamp",
			"minecraft:snowy_slopes",
			"minecraft:snowy_plains",
			"minecraft:snowy_beach",
			"minecraft:windswept_gravelly_hills",
			"minecraft:grove",
			"minecraft:windswept_hills",
			"minecraft:snowy_taiga",
			"minecraft:windswept_forest",
			"minecraft:taiga",
			"minecraft:plains",
			"minecraft:meadow",
			"minecraft:beach",
			"minecraft:forest",
			"minecraft:old_growth_spruce_taiga",
			"minecraft:flower_forest",
			"minecraft:birch_forest",
			"minecraft:dark_forest",
			"minecraft:pale_garden",
			"minecraft:savanna_plateau",
			"minecraft:savanna",
			"minecraft:jungle",
			"minecraft:badlands",
			"minecraft:desert",
			"minecraft:wooded_badlands",
			"minecraft:jagged_peaks",
			"minecraft:stony_peaks",
			"minecraft:frozen_river",
			"minecraft:river",
			"minecraft:ice_spikes",
			"minecraft:dappled_forest",
			"minecraft:old_growth_pine_taiga",
			"minecraft:sunflower_plains",
			"minecraft:old_growth_birch_forest",
			"minecraft:sparse_jungle",
			"minecraft:bamboo_jungle",
			"minecraft:eroded_badlands",
			"minecraft:windswept_savanna",
			"minecraft:cherry_grove",
			"minecraft:frozen_peaks",
			"minecraft:dripstone_caves",
			"minecraft:lush_caves",
			"minecraft:sulfur_caves",
			"minecraft:deep_dark",
		],
		step: 4,
		terrain_adaptation: TerrainAdaptation::Bury,
		kind: StructureKind::Stronghold,
	},
	StructureDef {
		name: "minecraft:swamp_hut",
		biomes: &["minecraft:swamp"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::None,
		kind: StructureKind::SwampHut,
	},
	StructureDef {
		name: "minecraft:trail_ruins",
		biomes: &[
			"minecraft:taiga",
			"minecraft:snowy_taiga",
			"minecraft:old_growth_pine_taiga",
			"minecraft:old_growth_spruce_taiga",
			"minecraft:old_growth_birch_forest",
			"minecraft:jungle",
		],
		step: 3,
		terrain_adaptation: TerrainAdaptation::Bury,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:trail_ruins/tower",
			start_jigsaw_name: None,
			size: 7,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(-15)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: false,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:trial_chambers",
		biomes: &[
			"minecraft:mushroom_fields",
			"minecraft:deep_frozen_ocean",
			"minecraft:frozen_ocean",
			"minecraft:deep_cold_ocean",
			"minecraft:cold_ocean",
			"minecraft:deep_ocean",
			"minecraft:ocean",
			"minecraft:deep_lukewarm_ocean",
			"minecraft:lukewarm_ocean",
			"minecraft:warm_ocean",
			"minecraft:stony_shore",
			"minecraft:swamp",
			"minecraft:mangrove_swamp",
			"minecraft:snowy_slopes",
			"minecraft:snowy_plains",
			"minecraft:snowy_beach",
			"minecraft:windswept_gravelly_hills",
			"minecraft:grove",
			"minecraft:windswept_hills",
			"minecraft:snowy_taiga",
			"minecraft:windswept_forest",
			"minecraft:taiga",
			"minecraft:plains",
			"minecraft:meadow",
			"minecraft:beach",
			"minecraft:forest",
			"minecraft:old_growth_spruce_taiga",
			"minecraft:flower_forest",
			"minecraft:birch_forest",
			"minecraft:dark_forest",
			"minecraft:pale_garden",
			"minecraft:savanna_plateau",
			"minecraft:savanna",
			"minecraft:jungle",
			"minecraft:badlands",
			"minecraft:desert",
			"minecraft:wooded_badlands",
			"minecraft:jagged_peaks",
			"minecraft:stony_peaks",
			"minecraft:frozen_river",
			"minecraft:river",
			"minecraft:ice_spikes",
			"minecraft:dappled_forest",
			"minecraft:old_growth_pine_taiga",
			"minecraft:sunflower_plains",
			"minecraft:old_growth_birch_forest",
			"minecraft:sparse_jungle",
			"minecraft:bamboo_jungle",
			"minecraft:eroded_badlands",
			"minecraft:windswept_savanna",
			"minecraft:cherry_grove",
			"minecraft:frozen_peaks",
			"minecraft:dripstone_caves",
			"minecraft:lush_caves",
			"minecraft:sulfur_caves",
		],
		step: 3,
		terrain_adaptation: TerrainAdaptation::Encapsulate,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:trial_chambers/chamber/end",
			start_jigsaw_name: None,
			size: 20,
			start_height: StartHeight::Uniform(UniformHeight {
				min: VerticalAnchor::Absolute(-40),
				max: VerticalAnchor::Absolute(-20),
			}),
			project_start_to_heightmap: None,
			max_distance_from_center: (116, 116),
			use_expansion_hack: false,
			dimension_padding: (10, 10),
		}),
	},
	StructureDef {
		name: "minecraft:village_desert",
		biomes: &["minecraft:desert"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:village/desert/town_centers",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:village_plains",
		biomes: &["minecraft:plains", "minecraft:meadow"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:village/plains/town_centers",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:village_savanna",
		biomes: &["minecraft:savanna"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:village/savanna/town_centers",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:village_snowy",
		biomes: &["minecraft:snowy_plains"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:village/snowy/town_centers",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
	StructureDef {
		name: "minecraft:village_taiga",
		biomes: &["minecraft:taiga"],
		step: 4,
		terrain_adaptation: TerrainAdaptation::BeardThin,
		kind: StructureKind::Jigsaw(JigsawStructure {
			start_pool: "minecraft:village/taiga/town_centers",
			start_jigsaw_name: None,
			size: 6,
			start_height: StartHeight::Constant(VerticalAnchor::Absolute(0)),
			project_start_to_heightmap: Some(HeightmapType::WorldSurfaceWg),
			max_distance_from_center: (80, 80),
			use_expansion_hack: true,
			dimension_padding: (0, 0),
		}),
	},
];

/// The biome tag `minecraft:required_ocean_monument_surrounding`, resolved.
pub static REQUIRED_OCEAN_MONUMENT_SURROUNDING: &[&str] = &[
	"minecraft:deep_frozen_ocean",
	"minecraft:deep_cold_ocean",
	"minecraft:deep_ocean",
	"minecraft:deep_lukewarm_ocean",
	"minecraft:frozen_ocean",
	"minecraft:ocean",
	"minecraft:cold_ocean",
	"minecraft:lukewarm_ocean",
	"minecraft:warm_ocean",
	"minecraft:river",
	"minecraft:frozen_river",
];

/// The structure tags (`tags/worldgen/structure`), with nested tags resolved.
pub static STRUCTURE_TAGS: &[(&str, &[&str])] = &[
	(
		"minecraft:abandoned_camp",
		&[
			"minecraft:abandoned_camp_bamboo_jungle",
			"minecraft:abandoned_camp_birch_forest",
			"minecraft:abandoned_camp_cherry_grove",
			"minecraft:abandoned_camp_dappled_forest",
			"minecraft:abandoned_camp_flower_forest",
			"minecraft:abandoned_camp_forest",
			"minecraft:abandoned_camp_meadow",
			"minecraft:abandoned_camp_old_growth_birch_forest",
			"minecraft:abandoned_camp_old_growth_pine_taiga",
			"minecraft:abandoned_camp_old_growth_spruce_taiga",
			"minecraft:abandoned_camp_pale_garden",
			"minecraft:abandoned_camp_savanna",
			"minecraft:abandoned_camp_snowy_taiga",
			"minecraft:abandoned_camp_sparse_jungle",
			"minecraft:abandoned_camp_swamp",
			"minecraft:abandoned_camp_taiga",
			"minecraft:abandoned_camp_windswept_forest",
			"minecraft:abandoned_camp_wooded_badlands",
		],
	),
	("minecraft:cats_spawn_as_black", &["minecraft:swamp_hut"]),
	("minecraft:cats_spawn_in", &["minecraft:swamp_hut"]),
	(
		"minecraft:dolphin_located",
		&["minecraft:ocean_ruin_cold", "minecraft:ocean_ruin_warm", "minecraft:shipwreck", "minecraft:shipwreck_beached"],
	),
	("minecraft:eye_of_ender_located", &["minecraft:stronghold"]),
	("minecraft:mineshaft", &["minecraft:mineshaft", "minecraft:mineshaft_mesa"]),
	("minecraft:ocean_ruin", &["minecraft:ocean_ruin_cold", "minecraft:ocean_ruin_warm"]),
	("minecraft:on_abandoned_camp_bamboo_jungle", &["minecraft:abandoned_camp_bamboo_jungle"]),
	("minecraft:on_abandoned_camp_birch_forest", &["minecraft:abandoned_camp_birch_forest"]),
	("minecraft:on_abandoned_camp_cherry_grove", &["minecraft:abandoned_camp_cherry_grove"]),
	("minecraft:on_abandoned_camp_dappled_forest", &["minecraft:abandoned_camp_dappled_forest"]),
	("minecraft:on_abandoned_camp_flower_forest", &["minecraft:abandoned_camp_flower_forest"]),
	("minecraft:on_abandoned_camp_pale_garden", &["minecraft:abandoned_camp_pale_garden"]),
	("minecraft:on_abandoned_camp_swamp", &["minecraft:abandoned_camp_swamp"]),
	("minecraft:on_abandoned_camp_windswept_forest", &["minecraft:abandoned_camp_windswept_forest"]),
	("minecraft:on_ancient_city_maps", &["minecraft:ancient_city"]),
	("minecraft:on_buried_trial_chambers_maps", &["minecraft:trial_chambers"]),
	("minecraft:on_desert_pyramid_maps", &["minecraft:desert_pyramid"]),
	("minecraft:on_desert_village_maps", &["minecraft:village_desert"]),
	("minecraft:on_jungle_pyramid_maps", &["minecraft:jungle_pyramid"]),
	("minecraft:on_mineshaft_maps", &["minecraft:mineshaft"]),
	("minecraft:on_ocean_monument_maps", &["minecraft:monument"]),
	("minecraft:on_ocean_ruin_warm_maps", &["minecraft:ocean_ruin_warm"]),
	("minecraft:on_plains_village_maps", &["minecraft:village_plains"]),
	("minecraft:on_savanna_village_maps", &["minecraft:village_savanna"]),
	("minecraft:on_snowy_village_maps", &["minecraft:village_snowy"]),
	("minecraft:on_swamp_hut_maps", &["minecraft:swamp_hut"]),
	("minecraft:on_taiga_village_maps", &["minecraft:village_taiga"]),
	("minecraft:on_treasure_maps", &["minecraft:buried_treasure"]),
	("minecraft:on_woodland_mansion_maps", &["minecraft:mansion"]),
	(
		"minecraft:ruined_portal",
		&[
			"minecraft:ruined_portal_desert",
			"minecraft:ruined_portal_jungle",
			"minecraft:ruined_portal_mountain",
			"minecraft:ruined_portal_nether",
			"minecraft:ruined_portal_ocean",
			"minecraft:ruined_portal",
			"minecraft:ruined_portal_swamp",
		],
	),
	("minecraft:shipwreck", &["minecraft:shipwreck", "minecraft:shipwreck_beached"]),
	(
		"minecraft:village",
		&[
			"minecraft:village_plains",
			"minecraft:village_desert",
			"minecraft:village_savanna",
			"minecraft:village_snowy",
			"minecraft:village_taiga",
		],
	),
];

/// The start pools of the jigsaw structures (`worldgen/template_pool`): the elements and their
/// weights, in the order of the pool.
pub static START_POOLS: &[TemplatePoolDef] = &[
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/bamboo_jungle",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/bamboo_jungle/tent_bamboo_jungle_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/birch_forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/birch_forest/tent_birch_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/cherry_grove",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/cherry_grove/tent_cherry_grove_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/dappled_forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/dappled_forest/tent_dappled_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/flower_forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/flower_forest/tent_flower_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/forest/tent_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/meadow",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/meadow/tent_meadow_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/old_growth_birch_forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_birch_forest/tent_old_growth_birch_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/old_growth_pine_taiga",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_pine_taiga/tent_old_growth_pine_taiga_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/old_growth_spruce_taiga/tent_old_growth_spruce_taiga_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/pale_garden",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/pale_garden/tent_pale_garden_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/savanna",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/savanna/tent_savanna_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/snowy_taiga",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/snowy_taiga/tent_snowy_taiga_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/sparse_jungle",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/sparse_jungle/tent_sparse_jungle_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/swamp",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/swamp/tent_swamp_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/taiga",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/taiga/tent_taiga_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/windswept_forest",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/windswept_forest/tent_windswept_forest_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:abandoned_camp/tent/wooded_badlands",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_3",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_4",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_5",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_6",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_7",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_8",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_9",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:abandoned_camp/tent/wooded_badlands/tent_wooded_badlands_10",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:ancient_city/city_center",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:ancient_city/city_center/city_center_1",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:ancient_city/city_center/city_center_2",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:ancient_city/city_center/city_center_3",
					legacy: false,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:bastion/starts",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:bastion/units/air_base",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:bastion/hoglin_stable/air_base",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:bastion/treasure/big_air_full",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:bastion/bridge/starting_pieces/entrance_base",
					legacy: false,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:pillager_outpost/base_plates",
		elements: &[(
			PoolElement::Single {
				location: "minecraft:pillager_outpost/base_plate",
				legacy: true,
			},
			1,
		)],
	},
	TemplatePoolDef {
		name: "minecraft:trail_ruins/tower",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:trail_ruins/tower/tower_1",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:trail_ruins/tower/tower_2",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:trail_ruins/tower/tower_3",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:trail_ruins/tower/tower_4",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:trail_ruins/tower/tower_5",
					legacy: false,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:trial_chambers/chamber/end",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:trial_chambers/corridor/end_1",
					legacy: false,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:trial_chambers/corridor/end_2",
					legacy: false,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:village/desert/town_centers",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_1",
					legacy: true,
				},
				98,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_2",
					legacy: true,
				},
				98,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/desert/town_centers/desert_meeting_point_3",
					legacy: true,
				},
				49,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_1",
					legacy: true,
				},
				2,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_2",
					legacy: true,
				},
				2,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/desert/zombie/town_centers/desert_meeting_point_3",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:village/plains/town_centers",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:village/plains/town_centers/plains_fountain_01",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_1",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_2",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/town_centers/plains_meeting_point_3",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_fountain_01",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/plains/zombie/town_centers/plains_meeting_point_3",
					legacy: true,
				},
				1,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:village/savanna/town_centers",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_1",
					legacy: true,
				},
				100,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_2",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_3",
					legacy: true,
				},
				150,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/town_centers/savanna_meeting_point_4",
					legacy: true,
				},
				150,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_1",
					legacy: true,
				},
				2,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_3",
					legacy: true,
				},
				3,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/savanna/zombie/town_centers/savanna_meeting_point_4",
					legacy: true,
				},
				3,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:village/snowy/town_centers",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_1",
					legacy: true,
				},
				100,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_2",
					legacy: true,
				},
				50,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/town_centers/snowy_meeting_point_3",
					legacy: true,
				},
				150,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_1",
					legacy: true,
				},
				2,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_2",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/snowy/zombie/town_centers/snowy_meeting_point_3",
					legacy: true,
				},
				3,
			),
		],
	},
	TemplatePoolDef {
		name: "minecraft:village/taiga/town_centers",
		elements: &[
			(
				PoolElement::Single {
					location: "minecraft:village/taiga/town_centers/taiga_meeting_point_1",
					legacy: true,
				},
				49,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/taiga/town_centers/taiga_meeting_point_2",
					legacy: true,
				},
				49,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/taiga/zombie/town_centers/taiga_meeting_point_1",
					legacy: true,
				},
				1,
			),
			(
				PoolElement::Single {
					location: "minecraft:village/taiga/zombie/town_centers/taiga_meeting_point_2",
					legacy: true,
				},
				1,
			),
		],
	},
];
