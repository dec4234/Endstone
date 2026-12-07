//! Compare generated chunks with reference chunks that the vanilla server made.
//!
//! The reference worlds come from the vanilla server of `TARGET_VERSION` at fixed seeds
//! (`REFERENCE_SEEDS`) and fixed chunk areas (`REFERENCE_AREAS`). The `worldgen_reference` testbed
//! downloads the server, makes the worlds, and runs this comparison.
//!
//! The comparison reports each generation stage on its own, so that each remaining gap is
//! visible:
//!
//! - `biomes`: the biome of each 4 x 4 x 4 cell.
//! - `heightmap <TYPE>`: the four heightmaps that vanilla saves in a finished chunk. The candidate
//!   heights come from its blocks, with the vanilla rules (`HeightmapRules`).
//! - `terrain shape`: the class of each block (air, fluid, or solid), so a terrain shape that is
//!   correct shows up before the surface blocks are correct.
//! - `block states`: the exact state of each block.
//! - `structure starts`: the structures that start in each chunk.
//! - `structure references (known boxes)`: the chunks with a start whose box covers each chunk
//!   (`createReferences`), for the structures whose pieces the candidate builds.
//! - `heightmap rules check`: the heightmaps from the reference blocks against the saved reference
//!   heightmaps. This checks the comparison itself, so it must be 100%.
//!
//! The finished chunks have features, so a correct base terrain cannot match them exactly. For
//! the overworld, `StageDump.java` also writes the chunks after each generation stage
//! (`StageReference`), and the router values at fixed points (`Probe`, which `compare_probes`
//! computes with the Rust router). `compare` then has the rows `<stage> stage: ...` for the
//! `biomes`, `noise`, `surface`, and `carvers` stages. The heightmaps of a stage come from its
//! blocks. The row `stage reference check: biomes` compares
//! the biomes stage with the finished vanilla chunks, so it must be 100%.
//!
//! For a candidate with all the stages up to the carvers, the row `finished: differences after
//! the carvers stage` explains each block where the candidate differs from the finished chunk: the
//! candidate block must be the block of the vanilla carvers stage, so a later stage (features,
//! structures, or fluid updates) changed it. `SpawnCheck` compares the world spawn.
//!
//! The reference areas have few structure starts. `StructureDump.java` runs the vanilla structure
//! start code over a large square of chunks for the Overworld, Nether, and End
//! (`StructureDumpDimension`), and `DimensionReport::compare_structure_dump` compares each try of
//! the candidate with it in the rows `structures: ...`.

use sandstone::protocol::game::info::registry::vanilla_registries::VANILLA_TAGS;
use sandstone::protocol::game::world::anvil::{self, BlockState, Dimension, vanilla_biomes};
use sandstone::protocol::game::world::block_state_table::BLOCKS;
use sandstone::protocol_types::datatypes::nbt::NbtTag;
use scaffolding_core::instance::block::{block_info, block_name, default_state, is_air, is_fluid};
use scaffolding_core::instance::dimension::{DimensionKey, DimensionType};
use scaffolding_core::{Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;
use std::sync::OnceLock;

/// The seed texts of the reference worlds. The server reads each as `level-seed`, so they also
/// check `parse_seed`: a number, a negative number, and a text seed.
pub const REFERENCE_SEEDS: &[&str] = &["12345", "-8712331004995642117", "Scaffolding"];

/// A square of chunks in one dimension: the chunks within `radius` of the center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferenceArea {
	pub dimension: &'static str,
	pub center_x: i32,
	pub center_z: i32,
	pub radius: i32,
	/// Why this area is in the set.
	pub note: &'static str,
}

impl ReferenceArea {
	pub fn chunks(&self) -> impl Iterator<Item = ChunkPos> + '_ {
		let r = self.radius;
		(-r..=r).flat_map(move |dz| (-r..=r).map(move |dx| ChunkPos::new(self.center_x + dx, self.center_z + dz)))
	}

	/// The block corners `(min_x, min_z, max_x, max_z)` of the area, for `/forceload add`.
	pub fn block_bounds(&self) -> (i32, i32, i32, i32) {
		let r = self.radius;
		((self.center_x - r) * 16, (self.center_z - r) * 16, (self.center_x + r) * 16 + 15, (self.center_z + r) * 16 + 15)
	}
}

/// The reference chunk areas. Each area is a square, so each chunk has its neighbors in the set,
/// and the areas include negative coordinates.
pub const REFERENCE_AREAS: &[ReferenceArea] = &[
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 0,
		center_z: 0,
		radius: 2,
		note: "the origin, across the chunk axes",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -37,
		center_z: 52,
		radius: 1,
		note: "negative X, positive Z",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 180,
		center_z: -230,
		radius: 1,
		note: "far from the origin, negative Z",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -1000,
		center_z: -1000,
		radius: 1,
		note: "far from the origin, both negative",
	},
	// The next areas are the result of the `/locate biome` search (`BiomeSource.findClosestBiome3d`
	// from 0, 64, 0) for the seed 12345. For the other seeds they are other terrain. The origin area
	// has lush caves for the seed 12345.
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -24,
		center_z: -10,
		radius: 1,
		note: "a mountain peak (jagged_peaks for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 8,
		center_z: 24,
		radius: 1,
		note: "an ocean with deep ocean (deep_ocean for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -2,
		center_z: -14,
		radius: 1,
		note: "a river (river for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -168,
		center_z: 114,
		radius: 1,
		note: "badlands (badlands for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: -166,
		center_z: 110,
		radius: 1,
		note: "eroded badlands pillars (eroded_badlands for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 20,
		center_z: 98,
		radius: 1,
		note: "a frozen ocean with icebergs (deep_frozen_ocean for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 8,
		center_z: -6,
		radius: 1,
		note: "deep dark (deep_dark for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 34,
		center_z: -34,
		radius: 1,
		note: "dripstone caves (dripstone_caves for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::OVERWORLD,
		center_x: 70,
		center_z: 52,
		radius: 1,
		note: "sulfur caves (sulfur_caves for the seed 12345)",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 0,
		center_z: 0,
		radius: 1,
		note: "the origin",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -20,
		center_z: 15,
		radius: 1,
		note: "negative X, positive Z",
	},
	// Biome and noise-column searches and valid StructureDump starts for seed 12345.
	// The other seeds use these coordinates as additional terrain samples.
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -2,
		center_z: 2,
		radius: 1,
		note: "Nether wastes to crimson forest transition",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -3,
		center_z: 3,
		radius: 1,
		note: "crimson forest",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 2,
		center_z: -3,
		radius: 1,
		note: "lava shore at Y 31-32",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 5,
		center_z: -5,
		radius: 1,
		note: "warped forest",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -16,
		center_z: 16,
		radius: 1,
		note: "basalt deltas",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -22,
		center_z: 8,
		radius: 1,
		note: "soul sand valley",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 0,
		center_z: -18,
		radius: 1,
		note: "ruined Nether portal start",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -17,
		center_z: -8,
		radius: 1,
		note: "bastion remnant start",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: -22,
		center_z: 6,
		radius: 1,
		note: "Nether fossil start and its terrain adaptation",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 6,
		center_z: -32,
		radius: 1,
		note: "Nether fortress start",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 11,
		center_z: 18,
		radius: 1,
		note: "bastion treasure room (start at chunk 12, 20)",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_NETHER,
		center_x: 27,
		center_z: -1,
		radius: 1,
		note: "bastion hoglin stable (start at chunk 28, 1)",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_END,
		center_x: 0,
		center_z: 0,
		radius: 2,
		note: "the main island",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_END,
		center_x: 80,
		center_z: 0,
		radius: 1,
		note: "the outer islands",
	},
	ReferenceArea {
		dimension: DimensionKey::THE_END,
		center_x: -60,
		center_z: -70,
		radius: 1,
		note: "the outer islands, both negative",
	},
];

/// The vanilla dimension type of a vanilla dimension key.
pub fn dimension_type(key: &str) -> Option<DimensionType> {
	match key {
		DimensionKey::OVERWORLD => Some(DimensionType::OVERWORLD),
		DimensionKey::THE_NETHER => Some(DimensionType::THE_NETHER),
		DimensionKey::THE_END => Some(DimensionType::THE_END),
		_ => None,
	}
}

/// The block tags of a data pack (`data/<namespace>/tags/block/**.json`), with each tag that
/// another tag includes resolved.
#[derive(Debug, Clone, Default)]
pub struct BlockTags {
	/// Tag name to its raw entries (block names, and `#tag` references).
	raw: HashMap<String, Vec<String>>,
}

impl BlockTags {
	/// Read the block tags of the `minecraft` namespace from an extracted data pack folder (the
	/// folder that has `data/`).
	pub fn load(data_root: &Path) -> anyhow::Result<Self> {
		let dir = data_root.join("data").join("minecraft").join("tags").join("block");
		let mut tags = Self::default();
		let mut stack = vec![dir.clone()];
		while let Some(folder) = stack.pop() {
			for entry in std::fs::read_dir(&folder).map_err(|e| anyhow::anyhow!("{}: {e}", folder.display()))? {
				let path = entry?.path();
				if path.is_dir() {
					stack.push(path);
				} else if path.extension().is_some_and(|e| e == "json") {
					let relative = path.strip_prefix(&dir)?.with_extension("");
					let name = format!("minecraft:{}", relative.to_string_lossy().replace('\\', "/"));
					tags.add_json(&name, &std::fs::read_to_string(&path)?)?;
				}
			}
		}
		Ok(tags)
	}

	/// Add one tag file. An entry is a string or an object with an `id` (vanilla allows
	/// `{"id": ..., "required": false}`).
	pub fn add_json(&mut self, name: &str, json: &str) -> anyhow::Result<()> {
		let value: serde_json::Value = serde_json::from_str(json)?;
		let values = value.get("values").and_then(|v| v.as_array()).ok_or_else(|| anyhow::anyhow!("tag {name} has no values"))?;
		let entries = values
			.iter()
			.filter_map(|v| v.as_str().or_else(|| v.get("id").and_then(|id| id.as_str())))
			.map(str::to_string)
			.collect();
		self.raw.insert(name.to_string(), entries);
		Ok(())
	}

	/// The block tags that the client knows, from the tag data of sandstone (`VANILLA_TAGS`). These
	/// tags are already resolved, so the generators can use them without the data pack.
	/// `check-data` compares the heightmap tags with the data pack.
	pub fn vanilla() -> Self {
		let mut tags = Self::default();
		for (_, entries) in VANILLA_TAGS.iter().filter(|(registry, _)| *registry == "minecraft:block") {
			for (name, ids) in *entries {
				let blocks = ids.iter().filter_map(|id| usize::try_from(*id).ok().and_then(|i| BLOCKS.get(i))).map(|b| b.name.to_string()).collect();
				tags.raw.insert(name.to_string(), blocks);
			}
		}
		tags
	}

	/// All blocks in a tag, with the included tags resolved. An unknown tag is empty.
	pub fn resolve(&self, tag: &str) -> HashSet<String> {
		let mut blocks = HashSet::new();
		let mut seen = HashSet::new();
		let mut stack = vec![tag.to_string()];
		while let Some(name) = stack.pop() {
			if !seen.insert(name.clone()) {
				continue;
			}
			for entry in self.raw.get(&name).into_iter().flatten() {
				match entry.strip_prefix('#') {
					Some(inner) => stack.push(inner.to_string()),
					None => {
						blocks.insert(entry.clone());
					}
				}
			}
		}
		blocks
	}
}

/// The heightmaps that vanilla saves in a finished chunk, in the order of the report.
pub const HEIGHTMAP_TYPES: [&str; 4] = ["WORLD_SURFACE", "OCEAN_FLOOR", "MOTION_BLOCKING", "MOTION_BLOCKING_NO_LEAVES"];

/// The blocks that always hold water. Each other water block has `waterlogged=true`.
const ALWAYS_WATER: [&str; 5] = ["minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:kelp", "minecraft:kelp_plant", "minecraft:bubble_column"];

/// True if the state has a fluid (`!getFluidState().isEmpty()`): water, lava, a waterlogged
/// block, or a block that always holds water.
pub fn has_fluid(state: i32) -> bool {
	is_fluid(state) || block_info(state).is_some_and(|b| ALWAYS_WATER.contains(&b.name))
}

/// The vanilla 26.3 heightmap rules (`Heightmap.Types`):
///
/// - `WORLD_SURFACE`: not air.
/// - `OCEAN_FLOOR`: in the block tag `minecraft:blocks_motion_in_heightmap`.
/// - `MOTION_BLOCKING`: in that tag, or has a fluid.
/// - `MOTION_BLOCKING_NO_LEAVES`: in `minecraft:blocks_motion_in_heightmap_no_leaves`, or has a fluid.
#[derive(Debug, Clone)]
pub struct HeightmapRules {
	motion: HashSet<String>,
	motion_no_leaves: HashSet<String>,
}

impl HeightmapRules {
	pub fn new(tags: &BlockTags) -> Self {
		Self {
			motion: tags.resolve("minecraft:blocks_motion_in_heightmap"),
			motion_no_leaves: tags.resolve("minecraft:blocks_motion_in_heightmap_no_leaves"),
		}
	}

	/// The rules with the tags of `BlockTags::vanilla`, made once.
	pub fn vanilla() -> &'static Self {
		static RULES: OnceLock<HeightmapRules> = OnceLock::new();
		RULES.get_or_init(|| Self::new(&BlockTags::vanilla()))
	}

	/// The four flags of a state, in the order of `HEIGHTMAP_TYPES`.
	pub fn flags(&self, state: i32) -> [bool; 4] {
		let name = block_info(state).map_or("", |b| b.name);
		let fluid = has_fluid(state);
		let motion = self.motion.contains(name);
		[!is_air(state), motion, motion || fluid, self.motion_no_leaves.contains(name) || fluid]
	}

	/// The heightmaps of a chunk: for each column (index `z * 16 + x`), the Y above the highest
	/// block that the rule accepts, or the dimension's `min_y` if there is none.
	pub fn heightmaps(&self, chunk: &Chunk) -> [[i32; 256]; 4] {
		let mut cache: HashMap<i32, [bool; 4]> = HashMap::new();
		let mut maps = [[chunk.min_y(); 256]; 4];
		for z in 0..16u8 {
			for x in 0..16u8 {
				let column = z as usize * 16 + x as usize;
				let mut left = 4;
				for y in (chunk.min_y()..chunk.max_y()).rev() {
					let state = chunk.block(x, y, z).unwrap_or(0);
					let flags = *cache.entry(state).or_insert_with(|| self.flags(state));
					for (i, flag) in flags.iter().enumerate() {
						if *flag && maps[i][column] == chunk.min_y() {
							maps[i][column] = y + 1;
							left -= 1;
						}
					}
					if left == 0 {
						break;
					}
				}
			}
		}
		maps
	}
}

/// A finished chunk from a vanilla region file.
#[derive(Debug, Clone)]
pub struct ReferenceChunk {
	pub chunk: Chunk,
	/// The saved heightmaps by name, as absolute Y values by column (`z * 16 + x`).
	pub heightmaps: BTreeMap<String, Vec<i32>>,
	/// The structures that start in this chunk, by name.
	pub structure_starts: BTreeSet<String>,
	/// The structure references of this chunk: for each structure, the chunks of its starts whose
	/// box covers this chunk.
	pub structure_references: BTreeMap<String, BTreeSet<ChunkPos>>,
}

/// Why a block of a finished Nether candidate chunk differs from the finished vanilla chunk, if a
/// known cause explains it:
///
/// - `decoration order`: one of `other_orders` has the vanilla block. These are the same chunk
///   from the candidate with other orders of the chunk decoration. The features of neighbor
///   chunks overlap, and a feature reads the blocks of the features before it, so the order
///   changes the blocks. The reference server decorates the chunks on several threads, and it
///   also decorates the chunks two chunks out from a finished chunk (for the light), so its
///   order is not known.
/// - a cause of `nether_tick_cause`.
pub fn nether_finished_cause(reference: &Chunk, candidate: &Chunk, other_orders: &[&Chunk], x: u8, y: i32, z: u8) -> Option<&'static str> {
	let want = reference.block(x, y, z);
	if want.is_some() && other_orders.iter().any(|other| other.block(x, y, z) == want) {
		return Some("decoration order");
	}
	nether_tick_cause(reference, candidate, x, y, z)
}

/// Why a block of a finished Nether candidate chunk (with the structures and the features) can
/// differ from the finished vanilla chunk, if a known step after the generation explains it. The
/// reference server ticked the chunks after it generated them.
///
/// - `nylium tick`: vanilla has netherrack where the candidate has nylium, and vanilla has a block
///   that is not air above it. A random tick of `NyliumBlock` turns covered nylium into netherrack.
/// - `lava flow`: vanilla has flowing lava where the candidate has air, lava, or a plant. A fluid
///   tick of a lava spring or a lava lake makes the flowing lava, and the lava destroys the
///   plants.
/// - `vine growth`: vanilla has a weeping or twisting vine where the candidate has air or a
///   vine, and vanilla has the plant block of the vine on the root side (above a weeping vine,
///   below a twisting vine). A random tick of the vine head makes the vine longer.
pub fn nether_tick_cause(reference: &Chunk, candidate: &Chunk, x: u8, y: i32, z: u8) -> Option<&'static str> {
	let want = reference.block(x, y, z).unwrap_or(0);
	let got = candidate.block(x, y, z).unwrap_or(0);
	let (want_name, got_name) = (block_name(want)?, block_name(got)?);
	let covered = reference.block(x, y + 1, z).is_some_and(|b| !is_air(b));
	if want_name == "minecraft:netherrack" && matches!(got_name, "minecraft:crimson_nylium" | "minecraft:warped_nylium") && covered {
		return Some("nylium tick");
	}
	// A fluid tick: a lava source (a spring or a lake) flows into the blocks that the generation
	// leaves empty, and it destroys the plants there.
	let flowing = want_name == "minecraft:lava" && default_state("minecraft:lava").is_some_and(|source| want != source);
	let flow_target = is_air(got)
		|| matches!(
			got_name,
			"minecraft:lava"
				| "minecraft:fire"
				| "minecraft:soul_fire"
				| "minecraft:crimson_roots"
				| "minecraft:warped_roots"
				| "minecraft:nether_sprouts"
				| "minecraft:crimson_fungus"
				| "minecraft:warped_fungus"
				| "minecraft:brown_mushroom"
				| "minecraft:red_mushroom"
				| "minecraft:weeping_vines"
				| "minecraft:weeping_vines_plant"
				| "minecraft:twisting_vines"
				| "minecraft:twisting_vines_plant"
		);
	if flowing && flow_target {
		return Some("lava flow");
	}
	// A random tick of a vine head below the age limit makes the vine longer: weeping vines grow
	// down and twisting vines grow up, and the old head becomes the plant block.
	for (head, plant, toward_root) in [
		("minecraft:weeping_vines", "minecraft:weeping_vines_plant", 1),
		("minecraft:twisting_vines", "minecraft:twisting_vines_plant", -1),
	] {
		let vine = |name: &str| name == head || name == plant;
		let root_side = reference.block(x, y + toward_root, z).and_then(block_name);
		if vine(want_name) && (is_air(got) || vine(got_name)) && root_side == Some(plant) {
			return Some("vine growth");
		}
	}
	None
}

/// The entity types that the Scaffolding generation makes: the end crystals of the spikes, the
/// chest minecarts of the mineshafts, and the mobs and other entities of the structures. The
/// cats and the animals of the villages are not here: the vanilla `SPAWN` stage and the cat
/// spawner also make them.
pub const GENERATED_ENTITY_TYPES: [&str; 18] = [
	"minecraft:end_crystal",
	"minecraft:chest_minecart",
	"minecraft:elder_guardian",
	"minecraft:witch",
	"minecraft:drowned",
	"minecraft:shulker",
	"minecraft:item_frame",
	"minecraft:evoker",
	"minecraft:vindicator",
	"minecraft:allay",
	"minecraft:villager",
	"minecraft:zombie_villager",
	"minecraft:iron_golem",
	"minecraft:piglin",
	"minecraft:piglin_brute",
	"minecraft:hoglin",
	"minecraft:armor_stand",
	"minecraft:cushion",
];

/// An entity of a reference world.
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceEntity {
	pub id: String,
	pub pos: (f64, f64, f64),
}

/// The entities of one chunk in the entity files of a reference dimension (`entities/` next to
/// `region/`). Empty if the file or the chunk is not there.
pub fn read_reference_entities(entities_dir: &Path, pos: ChunkPos) -> anyhow::Result<Vec<ReferenceEntity>> {
	let path = entities_dir.join(anvil::region_file_name(pos.x, pos.z));
	if !path.exists() {
		return Ok(Vec::new());
	}
	let mut region = anvil::RegionFile::open(&path)?;
	let Some(nbt) = region.read_chunk_nbt(pos.x, pos.z)? else {
		return Ok(Vec::new());
	};
	let Some(NbtTag::List(list)) = nbt.get("Entities") else {
		return Ok(Vec::new());
	};
	let mut entities = Vec::new();
	for entity in &list.list {
		let NbtTag::Compound(entity) = entity else { continue };
		let Some(NbtTag::String(id)) = entity.get("id") else { continue };
		let Some(NbtTag::List(position)) = entity.get("Pos") else { continue };
		let [NbtTag::Double(x), NbtTag::Double(y), NbtTag::Double(z)] = position.list.as_slice() else {
			continue;
		};
		entities.push(ReferenceEntity {
			id: id.clone(),
			pos: (*x, *y, *z),
		});
	}
	Ok(entities)
}

/// The result of a read of one reference chunk.
#[derive(Debug)]
pub enum ReferenceRead {
	Finished(Box<ReferenceChunk>),
	/// The chunk is in the file, but vanilla did not finish it (it has this status).
	Unfinished(String),
	Missing,
}

impl ReferenceChunk {
	/// Read a chunk from a region file folder.
	pub fn read(region_dir: &Path, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<ReferenceRead> {
		let path = region_dir.join(anvil::region_file_name(pos.x, pos.z));
		if !path.exists() {
			return Ok(ReferenceRead::Missing);
		}
		let mut region = anvil::RegionFile::open(&path)?;
		let Some(chunk) = region.read_chunk(pos.x, pos.z)? else {
			return Ok(ReferenceRead::Missing);
		};
		if chunk.status != "minecraft:full" {
			return Ok(ReferenceRead::Unfinished(chunk.status));
		}
		Ok(ReferenceRead::Finished(Box::new(Self::from_anvil(&chunk, pos, dimension)?)))
	}

	pub fn from_anvil(chunk: &anvil::Chunk, pos: ChunkPos, dimension: &DimensionType) -> anyhow::Result<Self> {
		let anvil_dimension = Dimension {
			min_section_y: dimension.min_y >> 4,
			section_count: dimension.section_count(),
			biomes: vanilla_biomes(),
		};
		let packet = chunk.to_packet(&anvil_dimension)?;
		let heightmaps = chunk.heightmaps.iter().map(|(name, packed)| (name.clone(), unpack_heightmap(packed, dimension))).collect();
		Ok(Self {
			chunk: Chunk::from_packet_data(pos, dimension, &packet.data)?,
			heightmaps,
			structure_starts: structure_starts(chunk),
			structure_references: structure_references(chunk),
		})
	}
}

/// The values of a saved heightmap as absolute Y values. Vanilla packs 256 values of
/// `ceil(log2(height + 1))` bits, low bits first, and a value does not cross a long.
pub fn unpack_heightmap(packed: &[i64], dimension: &DimensionType) -> Vec<i32> {
	let bits = (u32::BITS - (dimension.height as u32).leading_zeros()) as usize;
	let per_long = 64 / bits;
	let mask = (1u64 << bits) - 1;
	(0..256)
		.map(|i| {
			let word = packed.get(i / per_long).copied().unwrap_or(0) as u64;
			((word >> ((i % per_long) * bits)) & mask) as i32 + dimension.min_y
		})
		.collect()
}

/// The names in `structures.starts` that are real starts (vanilla writes `INVALID` for none).
fn structure_starts(chunk: &anvil::Chunk) -> BTreeSet<String> {
	let Some(NbtTag::Compound(structures)) = chunk.other.get("structures") else {
		return BTreeSet::new();
	};
	let Some(NbtTag::Compound(starts)) = structures.get("starts") else {
		return BTreeSet::new();
	};
	starts
		.iter()
		.filter(|(_, start)| match start {
			NbtTag::Compound(c) => !matches!(c.get("id"), Some(NbtTag::String(id)) if id == "INVALID"),
			_ => false,
		})
		.map(|(name, _)| name.to_string())
		.collect()
}

/// The `structures.References` of a chunk: each structure with the chunks of its starts (packed
/// as `ChunkPos.pack`: X in the low 32 bits, Z in the high 32 bits).
fn structure_references(chunk: &anvil::Chunk) -> BTreeMap<String, BTreeSet<ChunkPos>> {
	let Some(NbtTag::Compound(structures)) = chunk.other.get("structures") else {
		return BTreeMap::new();
	};
	let Some(NbtTag::Compound(references)) = structures.get("References") else {
		return BTreeMap::new();
	};
	references
		.iter()
		.filter_map(|(name, tag)| match tag {
			NbtTag::LongArray(packed) => {
				let chunks = packed.clone().into_iter().map(|p: i64| ChunkPos::new(p as i32, (p >> 32) as i32)).collect::<BTreeSet<_>>();
				(!chunks.is_empty()).then(|| (name.to_string(), chunks))
			}
			_ => None,
		})
		.collect()
}

/// The matches of one stage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageResult {
	pub name: String,
	pub matched: u64,
	pub total: u64,
	/// The first differences, as text.
	pub examples: Vec<String>,
}

impl StageResult {
	const MAX_EXAMPLES: usize = 5;

	fn new(name: impl Into<String>) -> Self {
		Self {
			name: name.into(),
			..Self::default()
		}
	}

	fn check(&mut self, same: bool, describe: impl FnOnce() -> String) {
		self.total += 1;
		if same {
			self.matched += 1;
		} else if self.examples.len() < Self::MAX_EXAMPLES {
			self.examples.push(describe());
		}
	}

	pub fn percent(&self) -> f64 {
		if self.total == 0 {
			100.0
		} else {
			self.matched as f64 * 100.0 / self.total as f64
		}
	}

	pub fn is_exact(&self) -> bool {
		self.matched == self.total
	}
}

/// The comparison of one dimension.
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionReport {
	pub dimension: String,
	pub compared: usize,
	/// The reference chunks that are not in the files, or not finished, with the reason.
	pub skipped: Vec<(ChunkPos, String)>,
	pub stages: Vec<StageResult>,
	/// The different blocks of the finished chunks by block (the block names of the reference and
	/// of the candidate, without properties), from `explain_finished`.
	pub difference_pairs: HashMap<(String, String), usize>,
	/// The number of explained differences of each cause (`explain_nether_finished`).
	pub difference_causes: BTreeMap<&'static str, usize>,
	/// The different blocks of the finished chunks by the structures that reference the chunk
	/// (empty for a chunk with no reference).
	pub differences_by_starts: BTreeMap<String, usize>,
}

const STAGE_BIOMES: usize = 0;
const STAGE_HEIGHTMAPS: usize = 1;
const STAGE_SHAPE: usize = STAGE_HEIGHTMAPS + 4;
const STAGE_BLOCKS: usize = STAGE_SHAPE + 1;
const STAGE_STRUCTURES: usize = STAGE_BLOCKS + 1;
const STAGE_RULES: usize = STAGE_STRUCTURES + 1;

impl DimensionReport {
	pub fn new(dimension: impl Into<String>) -> Self {
		let mut stages = vec![StageResult::new("biomes")];
		stages.extend(HEIGHTMAP_TYPES.iter().map(|t| StageResult::new(format!("heightmap {t}"))));
		stages.push(StageResult::new("terrain shape"));
		stages.push(StageResult::new("block states"));
		stages.push(StageResult::new("structure starts"));
		stages.push(StageResult::new("heightmap rules check"));
		Self {
			dimension: dimension.into(),
			compared: 0,
			skipped: Vec::new(),
			stages,
			difference_pairs: HashMap::new(),
			difference_causes: BTreeMap::new(),
			differences_by_starts: BTreeMap::new(),
		}
	}

	/// Compare one candidate chunk with its reference chunk. `candidate_starts` are the structures
	/// that the candidate generator starts in this chunk.
	pub fn compare(&mut self, reference: &ReferenceChunk, candidate: &Chunk, candidate_starts: &BTreeSet<String>, rules: &HeightmapRules) {
		self.compared += 1;
		let r = &reference.chunk;
		let pos = r.pos();
		let (base_x, base_z) = (pos.x * 16, pos.z * 16);

		compare_biomes(&mut self.stages[STAGE_BIOMES], r, candidate);

		// Validate each saved heightmap before comparing it with candidate heights.
		let candidate_heights = rules.heightmaps(candidate);
		let reference_heights = rules.heightmaps(r);
		for (i, name) in HEIGHTMAP_TYPES.iter().enumerate() {
			let Some(saved) = reference.heightmaps.get(*name).filter(|map| map.len() == 256) else {
				self.stages[STAGE_RULES].check(false, || format!("chunk {}, {}: missing or incomplete {name}", pos.x, pos.z));
				continue;
			};
			let mut valid = true;
			for (column, (&want, &own)) in saved.iter().zip(&reference_heights[i]).enumerate() {
				let (x, z) = (base_x + (column % 16) as i32, base_z + (column / 16) as i32);
				self.stages[STAGE_RULES].check(want == own, || format!("{name} column {x}, {z}: saved {want}, from blocks {own}"));
				valid &= want == own;
			}
			if valid {
				for (column, (&want, &got)) in saved.iter().zip(&candidate_heights[i]).enumerate() {
					let (x, z) = (base_x + (column % 16) as i32, base_z + (column / 16) as i32);
					self.stages[STAGE_HEIGHTMAPS + i].check(want == got, || format!("column {x}, {z}: want {want}, got {got}"));
				}
			}
		}

		let (shape, blocks) = self.stages.split_at_mut(STAGE_BLOCKS);
		compare_blocks(&mut shape[STAGE_SHAPE], &mut blocks[0], r, candidate);

		// Structure starts: one check for each structure that either side starts here.
		for name in reference.structure_starts.union(candidate_starts) {
			let (want, got) = (reference.structure_starts.contains(name), candidate_starts.contains(name));
			self.stages[STAGE_STRUCTURES].check(want == got, || {
				let side = if want {
					"missing"
				} else {
					"extra"
				};
				format!("chunk {}, {}: {side} {name}", pos.x, pos.z)
			});
		}
	}

	/// Compare adapted noise blocks and the changes relative to the structure-free noise.
	/// `source` names the candidate's terrain adjustment in the row names: the fixture box, or the
	/// candidate's own structure starts.
	pub fn compare_fossil_noise(&mut self, source: &str, plain: &Chunk, adapted: &Chunk, candidate_plain: &Chunk, candidate_adapted: &Chunk) -> anyhow::Result<()> {
		let blocks = self.row(&format!("noise stage with fossil ({source}): block states"));
		let changes = self.row(&format!("noise stage with fossil ({source}): adaptation changes"));
		let pos = adapted.pos();
		let mut changed = 0;
		for y in adapted.min_y()..adapted.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let before = plain.block(x, y, z).unwrap_or(0);
					let after = adapted.block(x, y, z).unwrap_or(0);
					let got_before = candidate_plain.block(x, y, z).unwrap_or(0);
					let got_after = candidate_adapted.block(x, y, z).unwrap_or(0);
					let at = || format!("{}, {y}, {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32);
					self.stages[blocks].check(after == got_after, || format!("{}: want {}, got {}", at(), state_name(after), state_name(got_after)));
					changed += usize::from(before != after);
					if before != after || got_before != got_after {
						self.stages[changes].check((before, after) == (got_before, got_after), || {
							format!(
								"{}: want {} to {}, got {} to {}",
								at(),
								state_name(before),
								state_name(after),
								state_name(got_before),
								state_name(got_after)
							)
						});
					}
				}
			}
		}
		anyhow::ensure!(changed != 0, "the fossil fixture at {}, {} changed no blocks", pos.x, pos.z);
		Ok(())
	}

	/// Compare the Nether lookups outside the chunk fill with the vanilla stage dump.
	pub fn compare_nether_lookups(&mut self, text: &str, generator: &super::nether::NetherGenerator) -> anyhow::Result<()> {
		use super::climate::TargetPoint;
		use super::nether::NOISE_HEIGHT;
		use super::nether_biomes::nether_parameter_list;
		let parameters = self.row("Nether climate preset entries");
		let boundaries = self.row("Nether climate boundary choices");
		let columns = self.row("Nether base column block states");
		let zoom = self.row("Nether zoomed biome lookups");
		let list = nether_parameter_list();
		let mut entries = list.values().iter();
		let mut last = None;
		let mut zoom_cache = HashMap::new();
		for line in text.lines() {
			let fields: Vec<_> = line.split_whitespace().collect();
			match fields.as_slice() {
				["parameter", ..] => {
					let (point, name) = entries.next().ok_or_else(|| anyhow::anyhow!("extra Nether preset entry: {line}"))?;
					let mut actual = format!("parameter {name}");
					for range in point.parameter_space().iter().take(6) {
						let _ = write!(actual, " {} {}", range.min, range.max);
					}
					let _ = write!(actual, " {}", point.offset);
					self.stages[parameters].check(line == actual, || format!("want {line}, got {actual}"));
				}
				["boundary", temperature, humidity, expected] => {
					let target = TargetPoint {
						temperature: temperature.parse()?,
						humidity: humidity.parse()?,
						continentalness: 0,
						erosion: 0,
						depth: 0,
						weirdness: 0,
					};
					let actual = list.find_value(&target, &mut last);
					self.stages[boundaries].check(expected == actual, || format!("{temperature}, {humidity}: want {expected}, got {actual}"));
				}
				["column", x, z, states @ ..] => {
					let (x, z) = (x.parse()?, z.parse()?);
					let column = generator.base_column(x, z);
					anyhow::ensure!(states.len() == NOISE_HEIGHT as usize && column.states.len() == states.len(), "wrong base column height at {x}, {z}");
					for (index, (state, actual)) in states.iter().zip(column.states).enumerate() {
						let expected = state.parse::<i32>()?;
						let y = column.min_y + index as i32;
						self.stages[columns].check(expected == actual, || format!("{x}, {y}, {z}: want {}, got {}", state_name(expected), state_name(actual)));
					}
				}
				["zoom", x, y, z, expected] => {
					let (x, y, z) = (x.parse::<i32>()?, y.parse()?, z.parse::<i32>()?);
					let pos = ChunkPos::new(x >> 4, z >> 4);
					let actual = zoom_cache.entry(pos).or_insert_with(|| generator.biome_zoom(pos)).biome(x, y, z);
					self.stages[zoom].check(*expected == actual, || format!("{x}, {y}, {z}: want {expected}, got {actual}"));
				}
				_ => anyhow::bail!("invalid Nether lookup record: {line}"),
			}
		}
		anyhow::ensure!(entries.next().is_none(), "missing Nether preset entries");
		for row in [boundaries, columns, zoom] {
			anyhow::ensure!(self.stages[row].total != 0, "missing {}", self.stages[row].name);
		}
		Ok(())
	}

	/// Compare the structure references of a reference chunk with the references of the candidate,
	/// in the row `structure references (known boxes)`. Only the structures in `known` are
	/// checked: the candidate knows the box of their pieces. One check for each such structure
	/// that either side references.
	pub fn compare_references(&mut self, reference: &ReferenceChunk, candidate: &BTreeMap<String, BTreeSet<ChunkPos>>, known: impl Fn(&str) -> bool) {
		let row = self.row("structure references (known boxes)");
		let pos = reference.chunk.pos();
		let names: BTreeSet<&String> = reference.structure_references.keys().chain(candidate.keys()).filter(|n| known(n)).collect();
		let empty = BTreeSet::new();
		for name in names {
			let want = reference.structure_references.get(name).unwrap_or(&empty);
			let got = candidate.get(name).unwrap_or(&empty);
			self.stages[row].check(want == got, || format!("chunk {}, {}: {name}: want {want:?}, got {got:?}", pos.x, pos.z));
		}
	}

	/// Compare the structure tries of a candidate with `StructureDump.java` in its area, in the
	/// rows `structures: ...`:
	///
	/// - `ring positions`: each ring position of each concentric rings set.
	/// - `tries`: each try of each chunk (`<structure> <result>`, see `try_line`). A valid start
	///   without a known box matches the vanilla start by its position.
	/// - `starts`: each valid start of either side, by structure and position.
	/// - `start boxes`: the box of the pieces of each start that the candidate knows.
	///
	/// `candidate_tries` gives the tries of one chunk as `try_line` lines, with `None` for a box
	/// that the candidate does not know.
	pub fn compare_structure_dump(&mut self, vanilla: &StructureDumpDimension, candidate_rings: &BTreeMap<String, Vec<ChunkPos>>, candidate_tries: &HashMap<ChunkPos, Vec<String>>) {
		let rings = self.row("structures: ring positions");
		for name in vanilla.rings.keys().chain(candidate_rings.keys()).collect::<BTreeSet<_>>() {
			let empty = Vec::new();
			let (want, got) = (vanilla.rings.get(name).unwrap_or(&empty), candidate_rings.get(name).unwrap_or(&empty));
			for i in 0..want.len().max(got.len()) {
				let (w, g) = (want.get(i), got.get(i));
				self.stages[rings].check(w == g, || format!("{name} {i}: want {w:?}, got {g:?}"));
			}
		}
		let (tries, starts, boxes) = (self.row("structures: tries"), self.row("structures: starts"), self.row("structures: start boxes"));
		let mut chunks: Vec<ChunkPos> = vanilla.tries.keys().chain(candidate_tries.keys()).copied().collect::<BTreeSet<_>>().into_iter().collect();
		chunks.sort_by_key(|p| (p.x, p.z));
		let empty = Vec::new();
		for pos in chunks {
			let want = vanilla.tries.get(&pos).unwrap_or(&empty);
			let got = candidate_tries.get(&pos).unwrap_or(&empty);
			for i in 0..want.len().max(got.len()) {
				let (w, g) = (want.get(i).map(String::as_str), got.get(i).map(String::as_str));
				let same = match (w, g) {
					(Some(w), Some(g)) => try_lines_match(w, g),
					_ => false,
				};
				self.stages[tries].check(same, || format!("chunk {}, {} try {i}: want `{}`, got `{}`", pos.x, pos.z, w.unwrap_or("-"), g.unwrap_or("-")));
			}
			let valid = |lines: &[String]| -> BTreeMap<String, (String, Option<String>)> {
				lines
					.iter()
					.filter_map(|line| {
						let tokens: Vec<&str> = line.split_whitespace().collect();
						(tokens.get(1) == Some(&"valid") && tokens.len() >= 5).then(|| (tokens[0].to_string(), (tokens[2..5].join(" "), (tokens.len() >= 11).then(|| tokens[5..11].join(" ")))))
					})
					.collect()
			};
			let (want_starts, got_starts) = (valid(want), valid(got));
			for name in want_starts.keys().chain(got_starts.keys()).collect::<BTreeSet<_>>() {
				let (w, g) = (want_starts.get(name), got_starts.get(name));
				self.stages[starts].check(w.map(|v| &v.0) == g.map(|v| &v.0), || {
					format!("chunk {}, {}: {name}: want {:?}, got {:?}", pos.x, pos.z, w.map(|v| &v.0), g.map(|v| &v.0))
				});
				if let Some((_, Some(got_box))) = g {
					let want_box = w.and_then(|v| v.1.as_ref());
					self.stages[boxes].check(want_box == Some(got_box), || format!("chunk {}, {}: {name}: want box {want_box:?}, got {got_box}", pos.x, pos.z));
				}
			}
		}
	}

	/// Compare the biomes stage of `StageDump` with the biomes of the finished vanilla chunk, in the
	/// row `stage reference check: biomes`. The biomes do not change after their stage, so this
	/// checks the stage references themselves and must be 100%.
	pub fn check_stage_reference(&mut self, finished: &ReferenceChunk, biomes: &Chunk) {
		let row = self.row("stage reference check: biomes");
		compare_biomes(&mut self.stages[row], &finished.chunk, biomes);
	}

	/// Explain the differences of a finished chunk, in the row `finished: differences after the
	/// carvers stage`. A candidate without features and structures gives its carvers stage as the
	/// finished chunk. Each block where it differs from the finished vanilla chunk is one check,
	/// and the check passes if the candidate block is the block of the vanilla carvers stage: then
	/// a later stage (the features, the structures, or the fluid updates of the postprocessing)
	/// changed the block in vanilla. The row must be 100%.
	///
	/// The row `finished: different blocks in chunks with a structure start` counts the same
	/// blocks, and a check fails if the chunk has a structure start.
	pub fn explain_finished(&mut self, finished: &ReferenceChunk, carvers: &Chunk, candidate: &Chunk) {
		let row = self.row("finished: different blocks that the candidate did not change after the carvers stage");
		let structures = self.row("finished: different blocks in chunks with a structure start");
		let r = &finished.chunk;
		let pos = r.pos();
		let starts = finished.structure_starts.iter().cloned().collect::<Vec<_>>().join(", ");
		let referenced = finished.structure_references.keys().cloned().collect::<Vec<_>>().join(", ");
		for y in r.min_y()..r.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let want = r.block(x, y, z).unwrap_or(0);
					let got = candidate.block(x, y, z).unwrap_or(0);
					if want == got {
						continue;
					}
					let stage = carvers.block(x, y, z).unwrap_or(0);
					let name = |state: i32| block_info(state).map_or("?", |b| b.name).to_string();
					*self.difference_pairs.entry((name(want), name(got))).or_default() += 1;
					*self.differences_by_starts.entry(referenced.clone()).or_default() += 1;
					let at = || format!("{}, {y}, {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32);
					self.stages[row].check(stage == got, || {
						format!("{}: finished {}, carvers stage {}, candidate {}", at(), state_name(want), state_name(stage), state_name(got))
					});
					self.stages[structures].check(starts.is_empty(), || format!("{}: {} ({starts})", at(), state_name(want)));
				}
			}
		}
	}

	/// Compare the blocks inside the piece boxes of the candidate's structures with the finished
	/// vanilla chunk.
	///
	/// - `structure pieces: block states`: one check for each block in a piece box.
	/// - `structure pieces: unexplained differences`: one check for each difference, and a check
	///   fails if `nether_finished_cause` does not explain it.
	pub fn compare_structure_blocks(&mut self, reference: &ReferenceChunk, candidate: &Chunk, other_orders: &[&Chunk], boxes: &[super::structure::BoundingBox]) {
		let blocks = self.row("structure pieces: block states");
		let unexplained = self.row("structure pieces: unexplained differences");
		let r = &reference.chunk;
		let pos = r.pos();
		for y in r.min_y()..r.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let (bx, bz) = (pos.x * 16 + x as i32, pos.z * 16 + z as i32);
					if !boxes.iter().any(|b| b.is_inside(bx, y, bz)) {
						continue;
					}
					let want = r.block(x, y, z).unwrap_or(0);
					let got = candidate.block(x, y, z).unwrap_or(0);
					let at = || format!("{bx}, {y}, {bz}: want {}, got {}", state_name(want), state_name(got));
					self.stages[blocks].check(want == got, at);
					if want != got {
						let cause = nether_finished_cause(r, candidate, other_orders, x, y, z);
						self.stages[unexplained].check(cause.is_some(), at);
					}
				}
			}
		}
	}

	/// Compare each block of a finished Nether candidate chunk (with the structures and the
	/// features) with the finished vanilla chunk, and explain each difference.
	///
	/// - `finished: unexplained differences`: one check for each different block, and a check
	///   fails if `nether_finished_cause` does not explain it. The report lists the unexplained
	///   differences by block, and the explained ones by cause.
	pub fn explain_nether_finished(&mut self, reference: &ReferenceChunk, candidate: &Chunk, other_orders: &[&Chunk]) {
		let row = self.row("finished: unexplained differences");
		let r = &reference.chunk;
		let pos = r.pos();
		for y in r.min_y()..r.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let want = r.block(x, y, z).unwrap_or(0);
					let got = candidate.block(x, y, z).unwrap_or(0);
					if want == got {
						continue;
					}
					let cause = nether_finished_cause(r, candidate, other_orders, x, y, z);
					match cause {
						Some(cause) => *self.difference_causes.entry(cause).or_default() += 1,
						None => {
							let name = |state: i32| block_info(state).map_or("?", |b| b.name).to_string();
							*self.difference_pairs.entry((name(want), name(got))).or_default() += 1;
						}
					}
					self.stages[row].check(cause.is_some(), || {
						format!("{}, {y}, {}: want {}, got {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32, state_name(want), state_name(got))
					});
				}
			}
		}
	}

	/// The row with this name. A new name adds a row at the end.
	/// Compare the block entities of a finished candidate chunk with the reference chunk:
	///
	/// - `block entities: type`: one check for each position where either side has a block
	///   entity.
	/// - `block entities: loot table`: one check for each reference block entity with a loot table
	///   (`LootTable` and `LootTableSeed`).
	/// - `block entities: spawner entity`: one check for each reference spawner.
	pub fn compare_block_entities(&mut self, reference: &ReferenceChunk, candidate: &Chunk) {
		let pos = reference.chunk.pos();
		let want: BTreeMap<_, _> = reference.chunk.block_entities().collect();
		let got: BTreeMap<_, _> = candidate.block_entities().collect();
		let kinds = self.row("block entities: type");
		for at in want.keys().chain(got.keys()).collect::<BTreeSet<_>>() {
			let (w, g) = (want.get(at).map(|e| e.kind()), got.get(at).map(|e| e.kind()));
			self.stages[kinds].check(w == g, || {
				format!(
					"chunk {}, {} block {}, {}, {}: want {w:?}, got {g:?}",
					pos.x,
					pos.z,
					pos.x * 16 + at.0 as i32,
					at.1,
					pos.z * 16 + at.2 as i32
				)
			});
		}
		let loot = self.row("block entities: loot table");
		let spawners = self.row("block entities: spawner entity");
		for (at, entity) in &want {
			let other = got.get(at);
			let describe = |w: String, g: String| format!("block {}, {}, {}: want {w}, got {g}", pos.x * 16 + at.0 as i32, at.1, pos.z * 16 + at.2 as i32);
			if entity.data.get("LootTable").is_some() {
				let key = |e: &scaffolding_core::instance::chunk::BlockEntity| format!("{:?} {:?}", e.data.get("LootTable"), e.data.get("LootTableSeed"));
				let (w, g) = (key(entity), other.map(|e| key(e)).unwrap_or_default());
				self.stages[loot].check(w == g, || describe(w.clone(), g.clone()));
			}
			if entity.kind() == "minecraft:mob_spawner" {
				let key = |e: &scaffolding_core::instance::chunk::BlockEntity| format!("{:?}", e.data.get("SpawnData"));
				let (w, g) = (key(entity), other.map(|e| key(e)).unwrap_or_default());
				self.stages[spawners].check(w == g, || describe(w.clone(), g.clone()));
			}
		}
	}

	/// Compare the generated entities of a candidate chunk with the entities of the reference
	/// world in the same chunk. Only the types in `GENERATED_ENTITY_TYPES` count: the reference
	/// also has the animals of the vanilla `SPAWN` stage and mobs from the mob spawning. The
	/// server ticked the reference chunks, so the mobs can be in other blocks than at the
	/// generation.
	///
	/// - `entities: count by type`: one check for each type in the chunk.
	/// - `entities: block position`: one check for each reference entity: a candidate entity of
	///   the same type is in the same block.
	pub fn compare_entities(&mut self, pos: ChunkPos, reference: &[ReferenceEntity], candidate: &[scaffolding_core::instance::chunk::GeneratedEntity]) {
		let reference: Vec<&ReferenceEntity> = reference.iter().filter(|e| GENERATED_ENTITY_TYPES.contains(&e.id.as_str())).collect();
		let candidate: Vec<(String, (i32, i32, i32))> = candidate
			.iter()
			.map(|e| (e.kind.name().to_string(), (e.position.x.floor() as i32, e.position.y.floor() as i32, e.position.z.floor() as i32)))
			.collect();
		let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
		for e in &reference {
			counts.entry(e.id.as_str()).or_default().0 += 1;
		}
		for (id, _) in &candidate {
			counts.entry(id.as_str()).or_default().1 += 1;
		}
		let row = self.row("entities: count by type");
		for (id, (w, g)) in counts {
			self.stages[row].check(w == g, || format!("chunk {}, {}: {id}: want {w}, got {g}", pos.x, pos.z));
		}
		let row = self.row("entities: block position");
		for e in reference {
			let block = (e.pos.0.floor() as i32, e.pos.1.floor() as i32, e.pos.2.floor() as i32);
			let found = candidate.iter().any(|(id, at)| *id == e.id && *at == block);
			self.stages[row].check(found, || format!("{} at {:.2}, {:.2}, {:.2}: no candidate in the block", e.id, e.pos.0, e.pos.1, e.pos.2));
		}
	}

	/// Compare the generated entities of all compared chunks by type, in the row `entities: total
	/// count by type`: one check for each type. The mobs of the reference world moved between
	/// the chunks of the area, so this row counts the mobs that `compare_entities` cannot place.
	/// `totals` has the reference and the candidate counts of each type.
	pub fn compare_entity_totals(&mut self, totals: &BTreeMap<String, (usize, usize)>) {
		let row = self.row("entities: total count by type");
		for (id, (w, g)) in totals {
			self.stages[row].check(w == g, || format!("{id}: want {w}, got {g}"));
		}
	}

	/// Add the generated entities of one chunk to the totals of `compare_entity_totals`.
	pub fn add_entity_totals(totals: &mut BTreeMap<String, (usize, usize)>, reference: &[ReferenceEntity], candidate: &[scaffolding_core::instance::chunk::GeneratedEntity]) {
		for e in reference.iter().filter(|e| GENERATED_ENTITY_TYPES.contains(&e.id.as_str())) {
			totals.entry(e.id.clone()).or_default().0 += 1;
		}
		for e in candidate {
			totals.entry(e.kind.name().to_string()).or_default().1 += 1;
		}
	}

	fn row(&mut self, name: &str) -> usize {
		match self.stages.iter().position(|s| s.name == name) {
			Some(i) => i,
			None => {
				self.stages.push(StageResult::new(name));
				self.stages.len() - 1
			}
		}
	}

	/// Compare a candidate chunk with the reference chunk of one generation stage. The biomes
	/// stage compares the biomes. The other stages compare the four heightmaps (both from the
	/// blocks), the terrain shape, and the block states, in the rows `<stage> stage: <row>`.
	pub fn compare_stage(&mut self, stage: Stage, reference: &Chunk, candidate: &Chunk, rules: &HeightmapRules) {
		let prefix = format!("{} stage:", stage.name());
		if stage == Stage::Biomes {
			let row = self.row(&format!("{prefix} biomes"));
			compare_biomes(&mut self.stages[row], reference, candidate);
			return;
		}
		let pos = reference.pos();
		let candidate_heights = rules.heightmaps(candidate);
		let reference_heights = rules.heightmaps(reference);
		for (i, name) in HEIGHTMAP_TYPES.iter().enumerate() {
			let row = self.row(&format!("{prefix} heightmap {name}"));
			for column in 0..256 {
				let (want, got) = (reference_heights[i][column], candidate_heights[i][column]);
				let (x, z) = (pos.x * 16 + (column % 16) as i32, pos.z * 16 + (column / 16) as i32);
				self.stages[row].check(want == got, || format!("column {x}, {z}: want {want}, got {got}"));
			}
		}
		let shape = self.row(&format!("{prefix} terrain shape"));
		let blocks = self.row(&format!("{prefix} block states"));
		let mut shape_row = std::mem::take(&mut self.stages[shape]);
		compare_blocks(&mut shape_row, &mut self.stages[blocks], reference, candidate);
		self.stages[shape] = shape_row;
		if stage == Stage::Noise && self.dimension == DimensionKey::OVERWORLD {
			self.compare_noise_blocks(reference, candidate);
		}
	}

	/// The rows that put each block of the noise stage in one group, so that each difference has
	/// a cause. In `Aquifer.computeSubstance`, a density above 0 always gives the default block,
	/// and the global fluid picker gives lava below Y -54. Only the other blocks (a density at or
	/// below 0, from Y -54 up) go to the aquifer.
	///
	/// - `noise stage: solid blocks of the candidate`: the blocks that the candidate fills (its
	///   density is above 0).
	/// - `noise stage: below the lava level`: the other blocks below Y -54.
	/// - `noise stage: aquifer blocks`: the other blocks. A candidate without aquifers can differ
	///   here only.
	/// - `noise stage: terrain shape at Y 0 and above`: the terrain shape without most of the
	///   aquifer range.
	fn compare_noise_blocks(&mut self, reference: &Chunk, candidate: &Chunk) {
		let pos = reference.pos();
		let rows = [
			"noise stage: solid blocks of the candidate",
			"noise stage: below the lava level",
			"noise stage: aquifer blocks",
			"noise stage: terrain shape at Y 0 and above",
		]
		.map(|name| self.row(name));
		for y in reference.min_y()..reference.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let want = reference.block(x, y, z).unwrap_or(0);
					let got = candidate.block(x, y, z).unwrap_or(0);
					let at = || format!("{}, {y}, {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32);
					let group = if block_class(got) == "solid" {
						0
					} else if y < -54 {
						1
					} else {
						2
					};
					self.stages[rows[group]].check(want == got, || format!("{}: want {}, got {}", at(), state_name(want), state_name(got)));
					if y >= 0 {
						self.stages[rows[3]].check(block_class(want) == block_class(got), || format!("{}: want {}, got {}", at(), block_class(want), block_class(got)));
					}
				}
			}
		}
	}

	pub fn skip(&mut self, pos: ChunkPos, reason: impl Into<String>) {
		self.skipped.push((pos, reason.into()));
	}
}

/// One check for each 4 x 4 x 4 biome cell.
fn compare_biomes(row: &mut StageResult, reference: &Chunk, candidate: &Chunk) {
	let pos = reference.pos();
	for y in (reference.min_y()..reference.max_y()).step_by(4) {
		for z in (0..16u8).step_by(4) {
			for x in (0..16u8).step_by(4) {
				let (want, got) = (reference.biome(x, y, z), candidate.biome(x, y, z));
				row.check(want == got, || {
					format!("cell at {}, {y}, {}: want {}, got {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32, biome(want), biome(got))
				});
			}
		}
	}
}

/// One check for each block: its class (air, fluid, or solid) in `shape`, and its state in `blocks`.
fn compare_blocks(shape: &mut StageResult, blocks: &mut StageResult, reference: &Chunk, candidate: &Chunk) {
	let pos = reference.pos();
	for y in reference.min_y()..reference.max_y() {
		for z in 0..16u8 {
			for x in 0..16u8 {
				let want = reference.block(x, y, z).unwrap_or(0);
				let got = candidate.block(x, y, z).unwrap_or(0);
				let at = || format!("{}, {y}, {}", pos.x * 16 + x as i32, pos.z * 16 + z as i32);
				shape.check(block_class(want) == block_class(got), || format!("{}: want {}, got {}", at(), block_class(want), block_class(got)));
				blocks.check(want == got, || format!("{}: want {}, got {}", at(), state_name(want), state_name(got)));
			}
		}
	}
}

fn biome(id: Option<i32>) -> &'static str {
	id.and_then(scaffolding_core::instance::generator::biome_name).unwrap_or("?")
}

fn block_class(state: i32) -> &'static str {
	if is_air(state) {
		"air"
	} else if is_fluid(state) {
		"fluid"
	} else {
		"solid"
	}
}

fn state_name(state: i32) -> String {
	let Some(block) = BlockState::from_id(state) else { return format!("#{state}") };
	if block.properties.is_empty() {
		return block.name;
	}
	let properties: Vec<String> = block.properties.iter().map(|(k, v)| format!("{k}={v}")).collect();
	format!("{}[{}]", block.name, properties.join(","))
}

/// The generation stages that `StageDump.java` writes, in the vanilla order. Vanilla runs the
/// last three in `buildTerrain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage {
	/// `createBiomes`: the biome of each 4 x 4 x 4 cell.
	Biomes,
	/// `doFill`: the density, the aquifers, and the default block and fluid.
	Noise,
	/// `buildSurface`: the surface rules (with the ore veins and the deepslate).
	Surface,
	/// `generateCarvers`: the cave and canyon carvers.
	Carvers,
}

impl Stage {
	pub const ALL: [Stage; 4] = [Stage::Biomes, Stage::Noise, Stage::Surface, Stage::Carvers];

	pub fn name(self) -> &'static str {
		match self {
			Stage::Biomes => "biomes",
			Stage::Noise => "noise",
			Stage::Surface => "surface",
			Stage::Carvers => "carvers",
		}
	}

	pub fn from_name(name: &str) -> Option<Self> {
		Self::ALL.into_iter().find(|s| s.name() == name)
	}
}

/// The source of `StageDump.java`, which the `worldgen_reference` testbed compiles and runs with
/// the classes of the vanilla server jar.
pub const STAGE_DUMP_JAVA: &str = include_str!("testdata/StageDump.java");

/// The source of `StructureDump.java`, which the testbed compiles with `StageDump.java` and runs
/// with the classes of the vanilla server jar.
pub const STRUCTURE_DUMP_JAVA: &str = include_str!("testdata/StructureDump.java");

/// The name of the file that `StructureDump.java` writes.
pub const STRUCTURES_FILE: &str = "structures.txt";

/// The vanilla structure data of one dimension from `StructureDump.java`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructureDumpDimension {
	/// The chunks from -radius to radius on each axis.
	pub radius: i32,
	/// The ring positions of each concentric rings set, in order.
	pub rings: BTreeMap<String, Vec<ChunkPos>>,
	/// The tries of each chunk with tries, as `<structure> <result>` lines.
	pub tries: HashMap<ChunkPos, Vec<String>>,
}

/// Read the output of `StructureDump.java`: the data of each dimension by its short name
/// (`overworld`, `the_nether`, `the_end`).
pub fn parse_structure_dump(text: &str) -> anyhow::Result<BTreeMap<String, StructureDumpDimension>> {
	let mut out: BTreeMap<String, StructureDumpDimension> = BTreeMap::new();
	for (number, line) in text.lines().enumerate() {
		let tokens: Vec<&str> = line.split_whitespace().collect();
		let int = |i: usize| -> anyhow::Result<i32> { tokens.get(i).context_line(number)?.parse::<i32>().map_err(|e| anyhow::anyhow!("line {}: {e}", number + 1)) };
		match tokens.first().copied() {
			Some("area") => {
				let dimension = tokens.get(1).context_line(number)?.to_string();
				out.entry(dimension).or_default().radius = int(2)?;
			}
			Some("ring") => {
				let dimension = tokens.get(1).context_line(number)?.to_string();
				let set = tokens.get(2).context_line(number)?.to_string();
				let pos = ChunkPos::new(int(4)?, int(5)?);
				out.entry(dimension).or_default().rings.entry(set).or_default().push(pos);
			}
			Some("try") => {
				let dimension = tokens.get(1).context_line(number)?.to_string();
				let pos = ChunkPos::new(int(2)?, int(3)?);
				let rest = tokens.get(4..).unwrap_or(&[]).join(" ");
				out.entry(dimension).or_default().tries.entry(pos).or_default().push(rest);
			}
			_ => {}
		}
	}
	Ok(out)
}

/// A line number for the errors of `parse_structure_dump`.
trait ContextLine<T> {
	fn context_line(self, number: usize) -> anyhow::Result<T>;
}

impl<T> ContextLine<T> for Option<T> {
	fn context_line(self, number: usize) -> anyhow::Result<T> {
		self.ok_or_else(|| anyhow::anyhow!("line {}: too few values", number + 1))
	}
}

/// One structure try as a `StructureDump.java` line: `<structure> <result>`. A valid start without
/// a known box has only its position.
pub fn try_line(t: &super::structure::StructureTry) -> String {
	use super::structure::TryResult;
	let p = |(x, y, z): (i32, i32, i32)| format!("{x} {y} {z}");
	let result = match t.result {
		TryResult::None => "none".to_string(),
		TryResult::Biome(pos) => format!("biome {}", p(pos)),
		TryResult::Empty(pos) => format!("empty {}", p(pos)),
		TryResult::Valid(pos, None) => format!("valid {}", p(pos)),
		TryResult::Valid(pos, Some(b)) => format!("valid {} {} {} {} {} {} {}", p(pos), b.min_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z),
		TryResult::NoTemplate(id) => format!("no-template {id}"),
		TryResult::Unsupported => "unsupported".to_string(),
	};
	format!("{} {result}", t.structure)
}

/// True if a candidate try line matches a vanilla line. A valid candidate start without a box
/// matches by its structure and position.
fn try_lines_match(vanilla: &str, candidate: &str) -> bool {
	if vanilla == candidate {
		return true;
	}
	let (w, g): (Vec<&str>, Vec<&str>) = (vanilla.split_whitespace().collect(), candidate.split_whitespace().collect());
	g.len() == 5 && g.get(1) == Some(&"valid") && w.len() >= 5 && w[..5] == g[..]
}

/// The name of the stage file that `StageDump.java` writes in its output folder.
pub const STAGES_FILE: &str = "stages.txt";
/// The name of the probe file that `StageDump.java` writes in its output folder.
pub const FOSSIL_STAGE_FILE: &str = "fossil.txt";

pub const PROBES_FILE: &str = "probes.txt";
pub const NETHER_LOOKUPS_FILE: &str = "nether_lookups.txt";

/// The vanilla chunks of one seed after each generation stage (`stages.txt` of `StageDump.java`).
/// It keeps the text of each record and makes a chunk only when `chunk` asks for it.
#[derive(Debug, Clone)]
pub struct StageReference {
	dimension: DimensionType,
	/// The palette line and the data line of each chunk and stage.
	records: HashMap<(ChunkPos, Stage), (String, String)>,
}

impl StageReference {
	pub fn load(path: &Path, dimension: &DimensionType) -> anyhow::Result<Self> {
		let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
		Self::parse(&text, dimension)
	}

	/// Read the records of a stage file: `chunk <x> <z> <stage>`, `palette ...`, and
	/// `data <index>[*<count>] ...`.
	pub fn parse(text: &str, dimension: &DimensionType) -> anyhow::Result<Self> {
		if let Some(key) = text.lines().find_map(|line| line.strip_prefix("# dimension ")) {
			anyhow::ensure!(key == dimension.name, "stage file dimension {key} does not match {}", dimension.name);
		}
		let mut records = HashMap::new();
		let mut lines = text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
		while let Some(head) = lines.next() {
			let parts: Vec<&str> = head.split(' ').collect();
			let ["chunk", x, z, stage] = parts[..] else {
				anyhow::bail!("expected `chunk <x> <z> <stage>`, got `{head}`")
			};
			let pos = ChunkPos::new(x.parse()?, z.parse()?);
			let stage = Stage::from_name(stage).ok_or_else(|| anyhow::anyhow!("unknown stage `{stage}`"))?;
			let palette = lines.next().and_then(|l| l.strip_prefix("palette ")).ok_or_else(|| anyhow::anyhow!("no palette for `{head}`"))?;
			let data = lines.next().and_then(|l| l.strip_prefix("data ")).ok_or_else(|| anyhow::anyhow!("no data for `{head}`"))?;
			anyhow::ensure!(records.insert((pos, stage), (palette.to_string(), data.to_string())).is_none(), "duplicate record `{head}`");
		}
		Ok(Self {
			dimension: *dimension,
			records,
		})
	}

	/// The number of records (chunks and stages).
	pub fn len(&self) -> usize {
		self.records.len()
	}

	pub fn is_empty(&self) -> bool {
		self.records.is_empty()
	}

	pub fn has(&self, pos: ChunkPos, stage: Stage) -> bool {
		self.records.contains_key(&(pos, stage))
	}

	/// The chunk after `stage`, or `None` if the file does not have it. The chunk of a block
	/// stage also has the biomes of the biomes stage. The biome cells and the blocks are in the
	/// order Y, Z, X from the bottom of the world.
	pub fn chunk(&self, pos: ChunkPos, stage: Stage) -> anyhow::Result<Option<Chunk>> {
		let Some((palette, data)) = self.records.get(&(pos, stage)) else { return Ok(None) };
		let dimension = &self.dimension;
		let mut chunk = match stage {
			Stage::Biomes => Chunk::new(pos, dimension),
			_ => self.chunk(pos, Stage::Biomes)?.unwrap_or_else(|| Chunk::new(pos, dimension)),
		};
		let what = format!("chunk {}, {} {}", pos.x, pos.z, stage.name());
		let indices = run_length_decode(data)?;
		let height = dimension.height as usize;
		if stage == Stage::Biomes {
			let ids = palette.split(' ').map(biome_index).collect::<anyhow::Result<Vec<i32>>>()?;
			anyhow::ensure!(indices.len() == height / 4 * 16, "{what}: {} biome cells", indices.len());
			for (i, index) in indices.iter().enumerate() {
				let (x, z, y) = ((i % 4) * 4, (i / 4 % 4) * 4, (i / 16) * 4);
				let id = *ids.get(*index).ok_or_else(|| anyhow::anyhow!("{what}: palette index {index}"))?;
				chunk.set_biome(x as u8, dimension.min_y + y as i32, z as u8, id);
			}
		} else {
			let states = palette.split(' ').map(parse_block_state).collect::<anyhow::Result<Vec<i32>>>()?;
			anyhow::ensure!(indices.len() == height * 256, "{what}: {} blocks", indices.len());
			for (i, index) in indices.iter().enumerate() {
				let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
				let state = *states.get(*index).ok_or_else(|| anyhow::anyhow!("{what}: palette index {index}"))?;
				if state != 0 {
					chunk.set_block(x as u8, dimension.min_y + y as i32, z as u8, state);
				}
			}
		}
		Ok(Some(chunk))
	}
}

/// `<index>[*<count>] ...` to the list of indices.
fn run_length_decode(data: &str) -> anyhow::Result<Vec<usize>> {
	let mut out = Vec::new();
	for token in data.split(' ') {
		let (index, count) = match token.split_once('*') {
			Some((index, count)) => (index.parse::<usize>()?, count.parse::<usize>()?),
			None => (token.parse::<usize>()?, 1),
		};
		out.extend(std::iter::repeat_n(index, count));
	}
	Ok(out)
}

/// The registry index of a vanilla biome name. An unknown name is an error, not plains.
fn biome_index(name: &str) -> anyhow::Result<i32> {
	let id = scaffolding_core::instance::generator::biome_id(name);
	anyhow::ensure!(scaffolding_core::instance::generator::biome_name(id) == Some(name), "unknown biome `{name}`");
	Ok(id)
}

/// The state ID of a block state as `/setblock` writes it, for example `minecraft:water[level=0]`.
pub fn parse_block_state(text: &str) -> anyhow::Result<i32> {
	let (name, properties) = match text.split_once('[') {
		Some((name, rest)) => (name, rest.strip_suffix(']').ok_or_else(|| anyhow::anyhow!("no `]` in `{text}`"))?),
		None => (text, ""),
	};
	let mut state = BlockState::new(name);
	for pair in properties.split(',').filter(|p| !p.is_empty()) {
		let (key, value) = pair.split_once('=').ok_or_else(|| anyhow::anyhow!("bad property `{pair}` in `{text}`"))?;
		state.properties.insert(key.to_string(), value.to_string());
	}
	state.to_id().map_err(|e| anyhow::anyhow!("{text}: {e:?}"))
}

/// One value of the probe file: a density function at one block, with the point path
/// (`sampleValue`) and the chunk fill path (`sampleVolume`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe<'a> {
	/// A registry name (`minecraft:overworld/continents`), `router/<field>`, or
	/// `aquifer/<field>`.
	pub function: &'a str,
	pub x: i32,
	pub y: i32,
	pub z: i32,
	pub point: f32,
	pub volume: Option<f32>,
}

/// The lines of a probe file: `probe <function> <x> <y> <z> <point bits> <volume bits>`, or `-` outside the volume.
pub fn parse_probes(text: &str) -> anyhow::Result<Vec<Probe<'_>>> {
	let mut probes = Vec::new();
	for line in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
		let parts: Vec<&str> = line.split(' ').collect();
		let ["probe", function, x, y, z, point, volume] = parts[..] else {
			anyhow::bail!("bad probe line `{line}`")
		};
		probes.push(Probe {
			function,
			x: x.parse()?,
			y: y.parse()?,
			z: z.parse()?,
			point: f32::from_bits(point.parse::<i32>()? as u32),
			volume: (volume != "-").then(|| volume.parse::<i32>().map(|bits| f32::from_bits(bits as u32))).transpose()?,
		});
	}
	Ok(probes)
}

/// The result of one `check-data` group: the entries that are the same as in the data pack, and
/// a description of each difference.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataCheck {
	pub name: String,
	pub same: usize,
	pub differences: Vec<String>,
}

/// Each JSON file in `dir` and its subfolders, by key (`minecraft:<path without .json>`).
fn read_json_folder(dir: &Path) -> anyhow::Result<BTreeMap<String, serde_json::Value>> {
	let mut pack = BTreeMap::new();
	let mut stack = vec![dir.to_path_buf()];
	while let Some(folder) = stack.pop() {
		for entry in std::fs::read_dir(&folder).map_err(|e| anyhow::anyhow!("{}: {e}", folder.display()))? {
			let path = entry?.path();
			if path.is_dir() {
				stack.push(path);
			} else if path.extension().is_some_and(|e| e == "json") {
				let key = format!("minecraft:{}", path.strip_prefix(dir)?.with_extension("").to_string_lossy().replace('\\', "/"));
				let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
				pack.insert(key, value);
			}
		}
	}
	Ok(pack)
}

fn worldgen_dir(data_root: &Path, folder: &str) -> std::path::PathBuf {
	data_root.join("data").join("minecraft").join("worldgen").join(folder)
}

/// Compare the Rust noises (`noises::ALL`) with `worldgen/noise` of an extracted data pack (the
/// folder that has `data/`). Each noise must be in both, with the same JSON.
pub fn check_noise_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	let mut pack = read_json_folder(&worldgen_dir(data_root, "noise"))?;
	let mut check = DataCheck {
		name: "worldgen/noise".into(),
		..DataCheck::default()
	};
	for noise in super::noises::ALL {
		let ours = noise.parameters().to_json();
		match pack.remove(noise.key) {
			None => check.differences.push(format!("{}: not in the data pack", noise.key)),
			Some(theirs) if theirs == ours => check.same += 1,
			Some(theirs) => check.differences.push(format!("{}: data pack {theirs}, Rust {ours}", noise.key)),
		}
	}
	for key in pack.keys() {
		check.differences.push(format!("{key}: not in the Rust noises"));
	}
	Ok(check)
}

/// The data pack folders of `worldgen/density_function` that `router::registry` makes: the
/// entries at the top and the three overworld presets. The nether and End entries are not ported.
fn is_ported_density_function(key: &str) -> bool {
	let path = key.strip_prefix("minecraft:").unwrap_or(key);
	!path.contains('/') || ["overworld/", "overworld_amplified/", "overworld_large_biomes/"].iter().any(|p| path.starts_with(p))
}

/// Compare the Rust density functions (`router::registry`) with `worldgen/density_function` of an
/// extracted data pack.
pub fn check_density_function_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	let mut pack = read_json_folder(&worldgen_dir(data_root, "density_function"))?;
	pack.retain(|key, _| is_ported_density_function(key));
	let mut check = DataCheck {
		name: "worldgen/density_function".into(),
		..DataCheck::default()
	};
	for (key, function) in &super::router::registry().functions {
		let ours = function.to_json();
		match pack.remove(key) {
			None => check.differences.push(format!("{key}: not in the data pack")),
			Some(theirs) if theirs == ours => check.same += 1,
			Some(theirs) => check.differences.push(format!("{key}: {}", json_difference(&theirs, &ours, ""))),
		}
	}
	for key in pack.keys() {
		check.differences.push(format!("{key}: not in the Rust density functions"));
	}
	Ok(check)
}

/// Compare the noise router and the aquifer functions of each overworld preset with
/// `worldgen/noise_settings` of an extracted data pack.
pub fn check_noise_settings_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	use super::router::{AquiferFunctions, NoiseRouter, OverworldPreset};
	let dir = worldgen_dir(data_root, "noise_settings");
	let mut check = DataCheck {
		name: "worldgen/noise_settings (router and aquifers)".into(),
		..DataCheck::default()
	};
	for preset in OverworldPreset::ALL {
		let name = preset.settings_name();
		let path = dir.join(format!("{name}.json"));
		let settings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?)?;
		let router = NoiseRouter::overworld(preset);
		let aquifers = AquiferFunctions::overworld(preset);
		let groups = [("noise_router", router.fields().to_vec()), ("aquifers", aquifers.fields().to_vec())];
		for (group, fields) in groups {
			for (field, function) in fields {
				let ours = function.to_json();
				match settings.get(group).and_then(|g| g.get(field)) {
					None => check.differences.push(format!("{name} {group}.{field}: not in the data pack")),
					Some(theirs) if *theirs == ours => check.same += 1,
					Some(theirs) => check.differences.push(format!("{name} {group}.{field}: {}", json_difference(theirs, &ours, ""))),
				}
			}
		}
	}
	Ok(check)
}

/// Compare the spawn targets (`spawn::OVERWORLD_SPAWN_TARGET`, with the router functions of each
/// overworld preset) with `spawn_target` of the overworld noise settings. A range matches if the
/// data pack values as `float` are the Rust values.
pub fn check_spawn_target_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	use super::router::{NoiseRouter, OverworldPreset};
	use super::spawn::OVERWORLD_SPAWN_TARGET;
	let dir = worldgen_dir(data_root, "noise_settings");
	let mut check = DataCheck {
		name: "worldgen/noise_settings (spawn_target)".into(),
		..DataCheck::default()
	};
	for preset in OverworldPreset::ALL {
		let name = preset.settings_name();
		let path = dir.join(format!("{name}.json"));
		let settings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?)?;
		let Some(targets) = settings.get("spawn_target").and_then(|t| t.as_array()) else {
			check.differences.push(format!("{name}: no spawn_target"));
			continue;
		};
		if targets.len() != OVERWORLD_SPAWN_TARGET.len() {
			check
				.differences
				.push(format!("{name}: {} targets in the data pack, {} in Rust", targets.len(), OVERWORLD_SPAWN_TARGET.len()));
			continue;
		}
		let router = NoiseRouter::overworld(preset);
		let functions = [&router.continents, &router.erosion, &router.ridges, &router.temperature, &router.vegetation];
		for (i, (theirs, ours)) in targets.iter().zip(&OVERWORLD_SPAWN_TARGET).enumerate() {
			let Some(theirs) = theirs.as_object() else {
				check.differences.push(format!("{name} target {i}: not an object"));
				continue;
			};
			let mut keys = Vec::new();
			for ((field, (min, max)), function) in ours.ranges().into_iter().zip(functions) {
				let key = function.to_json().as_str().map(str::to_string).unwrap_or_default();
				let range = theirs
					.get(&key)
					.and_then(|r| r.as_array())
					.map(|r| r.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect::<Vec<_>>());
				match range {
					Some(r) if r == [min, max] => check.same += 1,
					other => check.differences.push(format!("{name} target {i} {field} ({key}): data pack {other:?}, Rust [{min}, {max}]")),
				}
				keys.push(key);
			}
			for key in theirs.keys().filter(|k| !keys.contains(k)) {
				check.differences.push(format!("{name} target {i}: {key} is not in the Rust target"));
			}
		}
	}
	Ok(check)
}

/// Compare the heightmap block tags of `BlockTags::vanilla` (the tag data of sandstone, which the
/// generators use) with the block tags of the data pack.
pub fn check_heightmap_tag_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	let pack = BlockTags::load(data_root)?;
	let ours = BlockTags::vanilla();
	let mut check = DataCheck {
		name: "tags/block (heightmap and feature tags)".into(),
		..DataCheck::default()
	};
	let tags = [
		"minecraft:blocks_motion_in_heightmap",
		"minecraft:blocks_motion_in_heightmap_no_leaves",
		"minecraft:stone_ore_replaceables",
		"minecraft:deepslate_ore_replaceables",
		"minecraft:height_specific_ore_replaceables",
		"minecraft:cannot_support_snow_layer",
		"minecraft:support_override_snow_layer",
		"minecraft:air",
		"minecraft:features_cannot_replace",
		"minecraft:dripstone_replaceable_blocks",
		"minecraft:geode_invalid_blocks",
		"minecraft:ice_spike_replaceable",
		"minecraft:sculk_growth_inhibitors",
		"minecraft:sculk_replaceable",
		"minecraft:sculk_replaceable_world_gen",
		"minecraft:sulfur_spike_replaceable_blocks",
		"minecraft:forest_rock_can_place_on",
		"minecraft:lava_pool_stone_cannot_replace",
		"minecraft:azalea_grows_on",
		"minecraft:azalea_root_replaceable",
		"minecraft:base_stone_overworld",
		"minecraft:beneath_bamboo_podzol_replaceable",
		"minecraft:beneath_tree_podzol_replaceable",
		"minecraft:cannot_replace_below_tree_trunk",
		"minecraft:cannot_support_kelp",
		"minecraft:cannot_support_seagrass",
		"minecraft:huge_brown_mushroom_can_place_on",
		"minecraft:huge_red_mushroom_can_place_on",
		"minecraft:lush_ground_replaceable",
		"minecraft:mangrove_logs_can_grow_through",
		"minecraft:mangrove_roots_can_grow_through",
		"minecraft:moss_replaceable",
		"minecraft:overrides_mushroom_light_requirement",
		"minecraft:prevents_nearby_leaf_decay",
		"minecraft:replaceable",
		"minecraft:replaceable_by_mushrooms",
		"minecraft:replaceable_by_trees",
		"minecraft:supports_azalea",
		"minecraft:supports_bamboo",
		"minecraft:supports_cactus",
		"minecraft:supports_dry_vegetation",
		"minecraft:supports_hanging_mangrove_propagule",
		"minecraft:supports_lily_pad",
		"minecraft:supports_mangrove_propagule",
		"minecraft:supports_small_dripleaf",
		"minecraft:supports_sugar_cane",
		"minecraft:supports_sugar_cane_adjacently",
		"minecraft:supports_vegetation",
	];
	for tag in tags {
		let (theirs, ours) = (pack.resolve(tag), ours.resolve(tag));
		if theirs.is_empty() {
			check.differences.push(format!("{tag}: not in the data pack"));
		} else if theirs == ours {
			check.same += 1;
		} else {
			let mut missing: Vec<&String> = theirs.difference(&ours).collect();
			let mut extra: Vec<&String> = ours.difference(&theirs).collect();
			missing.sort();
			extra.sort();
			check.differences.push(format!("{tag}: not in sandstone {missing:?}, only in sandstone {extra:?}"));
		}
	}
	Ok(check)
}

/// Compare the feature lists of the overworld, Nether, and End biomes (`feature::overworld`,
/// `feature::nether`, and `feature::end`) with `features` of `worldgen/biome` in an extracted data
/// pack.
pub fn check_biome_feature_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	let pack = read_json_folder(&worldgen_dir(data_root, "biome"))?;
	let mut check = DataCheck {
		name: "worldgen/biome (features of the overworld, Nether, and End biomes)".into(),
		..DataCheck::default()
	};
	let lists = super::feature::overworld::OVERWORLD_BIOME_FEATURES
		.iter()
		.chain(super::feature::nether::NETHER_BIOME_FEATURES.iter())
		.chain(super::feature::end::END_BIOME_FEATURES.iter());
	let mut seen = HashSet::new();
	for (biome, steps) in lists {
		seen.insert(*biome);
		let ours: Vec<Vec<&str>> = steps.iter().map(|s| s.to_vec()).collect();
		let Some(theirs) = pack.get(*biome).and_then(|b| b.get("features")).cloned() else {
			check.differences.push(format!("{biome}: not in the data pack"));
			continue;
		};
		let theirs: Vec<Vec<String>> = serde_json::from_value(theirs)?;
		if theirs.iter().map(|s| s.iter().map(String::as_str).collect::<Vec<_>>()).collect::<Vec<_>>() == ours {
			check.same += 1;
		} else {
			check.differences.push(format!("{biome}: data pack {theirs:?}, Rust {ours:?}"));
		}
	}
	// `the_void` is the biome of the void superflat preset, which no generator here uses.
	for key in pack.keys().filter(|k| !seen.contains(k.as_str()) && k.as_str() != "minecraft:the_void") {
		check.differences.push(format!("{key}: no Rust feature list"));
	}
	Ok(check)
}

/// Compare the Rust Nether settings, material rule, carver, and density functions with the
/// extracted data pack. The biome feature lists are checked by `check_biome_feature_data`.
pub fn check_nether_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	use super::nether;
	use super::router::{NoiseRouter, nether_registry};
	use serde_json::{Value, json};
	let mut check = DataCheck {
		name: "Nether worldgen data".into(),
		..DataCheck::default()
	};
	let root = worldgen_dir(data_root, "");
	let router = NoiseRouter::nether().fields().into_iter().map(|(name, function)| (name.to_owned(), function.to_json())).collect();
	let settings = json!({
		"noise_router": Value::Object(router),
		"noise": { "min_y": nether::NOISE_MIN_Y, "height": nether::NOISE_HEIGHT },
		"sea_level": nether::SEA_LEVEL,
		"legacy_random_source": nether::LEGACY_RANDOM_SOURCE,
		"default_block": state_name(nether::DEFAULT_BLOCK),
		"default_fluid": block_name(nether::FLUID_PICKER.default_fluid),
		"material_rule": super::material::NETHER,
	});
	let rule = super::material::registry()
		.rule(super::material::NETHER)
		.ok_or_else(|| anyhow::anyhow!("no Rust Nether material rule"))?;
	let carver = super::carver::NETHER_CAVE.to_json().ok_or_else(|| anyhow::anyhow!("the Nether cave carver has no JSON form"))?;
	let mut entries = vec![
		("noise_settings/nether".to_owned(), settings),
		("material_rule/nether".to_owned(), rule.to_json()),
		("carver/nether_cave".to_owned(), carver),
	];
	// The generator uses only the Nether cave carver in every Nether biome.
	for (_, biome) in super::nether_biomes::nether_parameter_list().values() {
		let biome = biome.strip_prefix("minecraft:").unwrap_or(biome);
		entries.push((format!("biome/{biome}"), json!({ "carvers": "minecraft:nether_cave" })));
	}

	let mut density = read_json_folder(&root.join("density_function"))?;
	density.retain(|name, _| name.starts_with("minecraft:nether/"));
	for (name, function) in &nether_registry().functions {
		compare_entry(&mut check, &mut density, name, function.to_json());
	}
	for name in density.keys() {
		check.differences.push(format!("{name}: not in the Rust Nether registry"));
	}
	for (name, expected) in entries {
		let path = root.join(format!("{name}.json"));
		let contents = match std::fs::read_to_string(&path) {
			Ok(contents) => contents,
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
				check.differences.push(format!("{name}: not in the data pack"));
				continue;
			}
			Err(error) => return Err(error.into()),
		};
		let mut actual: Value = serde_json::from_str(&contents)?;
		// For noise settings and biomes, compare the fields used by the Nether generator.
		if (name == "noise_settings/nether" || name.starts_with("biome/"))
			&& let (Some(actual), Some(expected)) = (actual.as_object_mut(), expected.as_object())
		{
			actual.retain(|key, _| expected.contains_key(key));
		}
		if actual == expected {
			check.same += 1;
		} else {
			check.differences.push(format!("{name}: {}", json_difference(&actual, &expected, "")));
		}
	}
	Ok(check)
}

/// The members of a worldgen tag of an extracted data pack, in the order of the tag, with the nested
/// tags in place and no repeats.
fn resolve_worldgen_tag(data_root: &Path, registry: &str, name: &str, out: &mut Vec<String>) -> anyhow::Result<()> {
	let path = name.strip_prefix("minecraft:").unwrap_or(name);
	let file = data_root.join("data").join("minecraft").join("tags").join("worldgen").join(registry).join(format!("{path}.json"));
	let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?)?;
	for entry in value.get("values").and_then(|v| v.as_array()).into_iter().flatten() {
		let entry = entry.as_str().or_else(|| entry.get("id").and_then(|i| i.as_str())).unwrap_or_default();
		if let Some(tag) = entry.strip_prefix('#') {
			resolve_worldgen_tag(data_root, registry, tag, out)?;
		} else {
			let full = if entry.contains(':') {
				entry.to_string()
			} else {
				format!("minecraft:{entry}")
			};
			if !out.contains(&full) {
				out.push(full);
			}
		}
	}
	Ok(())
}

/// A biome list of the data pack (a tag, one biome, or a list) as biome names.
fn resolve_biomes(data_root: &Path, value: &serde_json::Value) -> anyhow::Result<Vec<String>> {
	let mut out = Vec::new();
	match value {
		serde_json::Value::String(text) if text.starts_with('#') => resolve_worldgen_tag(data_root, "biome", &text[1..], &mut out)?,
		serde_json::Value::String(text) => out.push(text.clone()),
		serde_json::Value::Array(items) => out.extend(items.iter().filter_map(|i| i.as_str().map(str::to_string))),
		_ => {}
	}
	Ok(out)
}

/// Compare the Rust structure tables (`structure::data`) with `worldgen/structure_set`,
/// `worldgen/structure`, structure tags and the start pools in `worldgen/template_pool` of an
/// extracted data pack. The biome and structure lists are compared after resolving tags.
pub fn check_structure_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	use super::structure::data::{REQUIRED_OCEAN_MONUMENT_SURROUNDING, START_POOLS, STRUCTURE_SETS, STRUCTURE_TAGS, STRUCTURES};
	use super::structure::{FrequencyReduction, PlacementKind, PoolElement, SpreadType, StartHeight, StructureKind, TerrainAdaptation};
	use serde_json::{Value, json};
	let mut check = DataCheck {
		name: "Structure sets, structures, structure tags, and start pools".into(),
		..DataCheck::default()
	};
	let compare = |check: &mut DataCheck, key: &str, ours: Value, theirs: Value| {
		if ours == theirs {
			check.same += 1;
		} else {
			check.differences.push(format!("{key}: data pack {theirs}, Rust {ours}"));
		}
	};
	let float = |v: f32| json!((v as f64 * 1e6).round() / 1e6);
	let pack_float = |v: Option<&Value>, default: f64| json!((v.and_then(Value::as_f64).unwrap_or(default) * 1e6).round() / 1e6);

	let tag_dir = data_root.join("data/minecraft/tags/worldgen/structure");
	for (name, members) in STRUCTURE_TAGS {
		let mut pack = Vec::new();
		resolve_worldgen_tag(data_root, "structure", name, &mut pack)?;
		compare(&mut check, name, json!(members), json!(pack));
	}
	for name in read_json_folder(&tag_dir)?.keys() {
		if !STRUCTURE_TAGS.iter().any(|(tag, _)| tag == name) {
			check.differences.push(format!("{name}: no Rust structure tag"));
		}
	}

	let sets = read_json_folder(&worldgen_dir(data_root, "structure_set"))?;
	for set in STRUCTURE_SETS {
		let Some(theirs) = sets.get(set.name) else {
			check.differences.push(format!("{}: not in the data pack", set.name));
			continue;
		};
		let p = &set.placement;
		let tp = &theirs["placement"];
		let reduction = match p.reduction {
			FrequencyReduction::Default => "default",
			FrequencyReduction::LegacyType1 => "legacy_type_1",
			FrequencyReduction::LegacyType2 => "legacy_type_2",
			FrequencyReduction::LegacyType3 => "legacy_type_3",
		};
		let mut ours = json!({
			"salt": p.salt,
			"frequency": float(p.frequency),
			"reduction": reduction,
			"exclusion": p.exclusion.map(|e| json!([e.other_set, e.chunk_count])),
			"locate_offset": [p.locate_offset.0, p.locate_offset.1, p.locate_offset.2],
			"structures": set.structures.iter().map(|(n, w)| json!([n, w])).collect::<Vec<_>>(),
		});
		let mut pack = json!({
			"salt": tp["salt"],
			"frequency": pack_float(tp.get("frequency"), 1.0),
			"reduction": tp.get("frequency_reduction_method").and_then(Value::as_str).unwrap_or("default"),
			"exclusion": tp.get("exclusion_zone").map(|e| json!([e["other_set"], e["chunk_count"]])),
			"locate_offset": tp.get("locate_offset").cloned().unwrap_or(json!([0, 0, 0])),
			"structures": theirs["structures"].as_array().into_iter().flatten().map(|e| json!([e["structure"], e["weight"]])).collect::<Vec<_>>(),
		});
		match p.kind {
			PlacementKind::RandomSpread {
				spacing,
				separation,
				spread_type,
			} => {
				ours["kind"] = json!([
					"minecraft:random_spread",
					spacing,
					separation,
					if spread_type == SpreadType::Triangular {
						"triangular"
					} else {
						"linear"
					}
				]);
				pack["kind"] = json!([tp["type"], tp["spacing"], tp["separation"], tp.get("spread_type").and_then(Value::as_str).unwrap_or("linear")]);
			}
			PlacementKind::ConcentricRings {
				distance,
				spread,
				count,
				preferred_biomes,
			} => {
				ours["kind"] = json!(["minecraft:concentric_rings", distance, spread, count, preferred_biomes]);
				pack["kind"] = json!([tp["type"], tp["distance"], tp["spread"], tp["count"], resolve_biomes(data_root, &tp["preferred_biomes"])?]);
			}
		}
		compare(&mut check, set.name, ours, pack);
	}
	for key in sets.keys().filter(|k| !STRUCTURE_SETS.iter().any(|s| s.name == k.as_str())) {
		check.differences.push(format!("{key}: no Rust structure set"));
	}

	const STEPS: [&str; 11] = [
		"raw_generation",
		"lakes",
		"local_modifications",
		"underground_structures",
		"surface_structures",
		"strongholds",
		"underground_ores",
		"underground_decoration",
		"fluid_springs",
		"vegetal_decoration",
		"top_layer_modification",
	];
	let structures = read_json_folder(&worldgen_dir(data_root, "structure"))?;
	for def in STRUCTURES {
		let Some(theirs) = structures.get(def.name) else {
			check.differences.push(format!("{}: not in the data pack", def.name));
			continue;
		};
		let adaptation = match def.terrain_adaptation {
			TerrainAdaptation::None => "none",
			TerrainAdaptation::Bury => "bury",
			TerrainAdaptation::BeardThin => "beard_thin",
			TerrainAdaptation::BeardBox => "beard_box",
			TerrainAdaptation::Encapsulate => "encapsulate",
		};
		let anchor = |a: super::material::VerticalAnchor| match a {
			super::material::VerticalAnchor::Absolute(y) => json!({ "absolute": y }),
			super::material::VerticalAnchor::AboveBottom(y) => json!({ "above_bottom": y }),
			super::material::VerticalAnchor::BelowTop(y) => json!({ "below_top": y }),
		};
		let start_height = |h: StartHeight| match h {
			StartHeight::Constant(a) => anchor(a),
			StartHeight::Uniform(u) => json!({ "type": "minecraft:uniform", "min_inclusive": anchor(u.min), "max_inclusive": anchor(u.max) }),
		};
		let (kind, details) = match def.kind {
			StructureKind::BuriedTreasure => ("buried_treasure", json!(null)),
			StructureKind::DesertPyramid => ("desert_pyramid", json!(null)),
			StructureKind::EndCity => ("end_city", json!(null)),
			StructureKind::Igloo => ("igloo", json!(null)),
			StructureKind::JungleTemple => ("jungle_temple", json!(null)),
			StructureKind::Mansion => ("woodland_mansion", json!(null)),
			StructureKind::Mineshaft {
				mesa,
			} => (
				"mineshaft",
				json!(if mesa {
					"mesa"
				} else {
					"normal"
				}),
			),
			StructureKind::OceanMonument => ("ocean_monument", json!(null)),
			StructureKind::OceanRuin {
				warm,
				large_probability,
				cluster_probability,
			} => (
				"ocean_ruin",
				json!([
					if warm {
						"warm"
					} else {
						"cold"
					},
					float(large_probability),
					float(cluster_probability)
				]),
			),
			StructureKind::Shipwreck {
				beached,
			} => ("shipwreck", json!(beached)),
			StructureKind::Stronghold => ("stronghold", json!(null)),
			StructureKind::SwampHut => ("swamp_hut", json!(null)),
			StructureKind::RuinedPortal(setups) => ("ruined_portal", json!(setups.len())),
			StructureKind::Jigsaw(j) => (
				"jigsaw",
				json!([
					j.start_pool,
					j.start_jigsaw_name,
					j.size,
					start_height(j.start_height),
					j.project_start_to_heightmap.map(|h| if h == super::feature::HeightmapType::OceanFloorWg {
						"OCEAN_FLOOR_WG"
					} else {
						"WORLD_SURFACE_WG"
					}),
					j.max_distance_from_center.0,
					j.use_expansion_hack,
					j.dimension_padding.0,
				]),
			),
			StructureKind::NetherFortress => ("fortress", json!(null)),
			StructureKind::NetherFossil {
				height,
			} => ("nether_fossil", start_height(height)),
		};
		let ours = json!({
			"type": format!("minecraft:{kind}"),
			"biomes": def.biomes,
			"step": STEPS.get(def.step as usize),
			"terrain_adaptation": adaptation,
			"details": details,
		});
		let t = theirs;
		let pack_details = match kind {
			"mineshaft" => t["mineshaft_type"].clone(),
			"ocean_ruin" => json!([t["biome_temp"], pack_float(t.get("large_probability"), 0.0), pack_float(t.get("cluster_probability"), 0.0)]),
			"shipwreck" => t["is_beached"].clone(),
			"ruined_portal" => json!(t["setups"].as_array().map_or(0, Vec::len)),
			"nether_fossil" => t["height"].clone(),
			"jigsaw" => {
				let distance = &t["max_distance_from_center"];
				let horizontal = distance.get("horizontal").cloned().unwrap_or_else(|| distance.clone());
				let padding = &t["dimension_padding"];
				let bottom = padding.get("bottom").cloned().unwrap_or_else(|| {
					if padding.is_null() {
						json!(0)
					} else {
						padding.clone()
					}
				});
				json!([
					t["start_pool"],
					t.get("start_jigsaw_name"),
					t["size"],
					t["start_height"],
					t.get("project_start_to_heightmap"),
					horizontal,
					t["use_expansion_hack"],
					bottom,
				])
			}
			_ => json!(null),
		};
		let pack = json!({
			"type": t["type"],
			"biomes": resolve_biomes(data_root, &t["biomes"])?,
			"step": t["step"],
			"terrain_adaptation": t.get("terrain_adaptation").and_then(Value::as_str).unwrap_or("none"),
			"details": pack_details,
		});
		compare(&mut check, def.name, ours, pack);
	}
	for key in structures.keys().filter(|k| !STRUCTURES.iter().any(|s| s.name == k.as_str())) {
		check.differences.push(format!("{key}: no Rust structure"));
	}

	let mut surrounding = Vec::new();
	resolve_worldgen_tag(data_root, "biome", "required_ocean_monument_surrounding", &mut surrounding)?;
	compare(
		&mut check,
		"#minecraft:required_ocean_monument_surrounding",
		json!(REQUIRED_OCEAN_MONUMENT_SURROUNDING),
		json!(surrounding),
	);

	let pools = read_json_folder(&worldgen_dir(data_root, "template_pool"))?;
	for pool in START_POOLS {
		let Some(theirs) = pools.get(pool.name) else {
			check.differences.push(format!("{}: not in the data pack", pool.name));
			continue;
		};
		let ours: Vec<Value> = pool
			.elements
			.iter()
			.map(|(element, weight)| match element {
				PoolElement::Single {
					location,
					legacy,
				} => json!([
					if *legacy {
						"minecraft:legacy_single_pool_element"
					} else {
						"minecraft:single_pool_element"
					},
					location,
					weight
				]),
				PoolElement::Empty => json!(["minecraft:empty_pool_element", null, weight]),
			})
			.collect();
		let pack: Vec<Value> = theirs["elements"]
			.as_array()
			.into_iter()
			.flatten()
			.map(|e| json!([e["element"]["element_type"], e["element"].get("location"), e["weight"]]))
			.collect();
		compare(&mut check, pool.name, json!(ours), json!(pack));
	}
	Ok(check)
}

/// A resource name with the `minecraft:` namespace.
fn full_name(name: &str) -> String {
	if name.contains(':') {
		name.to_string()
	} else {
		format!("minecraft:{name}")
	}
}

/// A block state of the data pack (a name, or `Name` and `Properties`) as `name[key=value,...]`
/// with the properties in order, as `testdata/processors.py` writes it.
fn pack_state(value: &serde_json::Value) -> String {
	if let Some(name) = value.as_str() {
		return full_name(name);
	}
	let name = value.get("Name").or_else(|| value.get("id")).and_then(serde_json::Value::as_str).unwrap_or_default();
	let mut out = full_name(name);
	if let Some(props) = value.get("Properties").or_else(|| value.get("properties")).and_then(serde_json::Value::as_object)
		&& !props.is_empty()
	{
		let mut pairs: Vec<String> = props.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default())).collect();
		pairs.sort();
		out = format!("{out}[{}]", pairs.join(","));
	}
	out
}

/// A float of a processor, rounded so that `f32` and the JSON values compare.
fn round6(v: f64) -> serde_json::Value {
	serde_json::json!((v * 1e6).round() / 1e6)
}

/// The JSON of a Rust structure processor, in the form of `pack_processor`.
fn rust_processor(p: &super::structure::processor::Processor) -> serde_json::Value {
	use super::feature::HeightmapType;
	use super::structure::processor::{PosTest, Processor, RuleTest};
	use serde_json::json;
	let rule_test = |t: &RuleTest| match *t {
		RuleTest::AlwaysTrue => json!(["always_true"]),
		RuleTest::Block(b) => json!(["block_match", b]),
		RuleTest::State(s) => json!(["blockstate_match", s]),
		RuleTest::Tag(t) => json!(["tag_match", t]),
		RuleTest::RandomBlock(b, p) => json!(["random_block_match", b, round6(p as f64)]),
		RuleTest::RandomState(s, p) => json!(["random_blockstate_match", s, round6(p as f64)]),
	};
	let pos_test = |t: &PosTest| match *t {
		PosTest::AlwaysTrue => json!(["always_true"]),
		PosTest::Linear {
			min_chance,
			max_chance,
			min_dist,
			max_dist,
		} => json!(["linear_pos", round6(min_chance as f64), round6(max_chance as f64), min_dist, max_dist]),
		PosTest::AxisAligned {
			min_chance,
			max_chance,
			min_dist,
			max_dist,
			axis,
		} => json!(["axis_aligned_linear_pos", round6(min_chance as f64), round6(max_chance as f64), min_dist, max_dist, axis.to_string()]),
	};
	match p {
		Processor::Ignore(blocks) => json!({ "type": "block_ignore", "blocks": blocks }),
		Processor::Rot {
			tag,
			integrity,
		} => json!({ "type": "block_rot", "tag": tag, "integrity": round6(*integrity as f64) }),
		Processor::Rule(rules) => json!({
			"type": "rule",
			"rules": rules.iter().map(|r| json!([rule_test(&r.input), rule_test(&r.location), pos_test(&r.position), r.output, r.append_loot])).collect::<Vec<_>>(),
		}),
		Processor::Capped {
			delegate,
			min,
			max,
		} => json!({ "type": "capped", "delegate": rust_processor(delegate), "limit": [min, max] }),
		Processor::Gravity {
			heightmap,
			offset,
		} => {
			let name = match heightmap {
				HeightmapType::WorldSurfaceWg => "WORLD_SURFACE_WG",
				HeightmapType::WorldSurface => "WORLD_SURFACE",
				HeightmapType::OceanFloorWg => "OCEAN_FLOOR_WG",
				HeightmapType::OceanFloor => "OCEAN_FLOOR",
				HeightmapType::MotionBlocking => "MOTION_BLOCKING",
				HeightmapType::MotionBlockingNoLeaves => "MOTION_BLOCKING_NO_LEAVES",
			};
			json!({ "type": "gravity", "heightmap": name, "offset": offset })
		}
		Processor::JigsawReplacement => json!({ "type": "jigsaw_replacement" }),
		Processor::Protected(tag) => json!({ "type": "protected_blocks", "value": tag }),
		Processor::Age(mossiness) => json!({ "type": "block_age", "mossiness": round6(*mossiness as f64) }),
		Processor::Blackstone => json!({ "type": "blackstone_replace" }),
		Processor::LavaSubmerged => json!({ "type": "lava_submerged_block" }),
		Processor::Nop => json!({ "type": "nop" }),
	}
}

/// The JSON of a processor of the data pack, in the form of `rust_processor`.
fn pack_processor(p: &serde_json::Value) -> serde_json::Value {
	use serde_json::{Value, json};
	let text = |v: &Value| v.as_str().map(full_name).unwrap_or_default();
	let float = |v: Option<&Value>| round6(v.and_then(Value::as_f64).unwrap_or(0.0));
	let rule_test = |t: &Value| {
		let kind = t["predicate_type"].as_str().unwrap_or_default().trim_start_matches("minecraft:");
		match kind {
			"block_match" => json!([kind, text(&t["block"])]),
			"blockstate_match" => json!([kind, pack_state(&t["block_state"])]),
			"tag_match" => json!([kind, text(&t["tag"])]),
			"random_block_match" => json!([kind, text(&t["block"]), float(t.get("probability"))]),
			"random_blockstate_match" => json!([kind, pack_state(&t["block_state"]), float(t.get("probability"))]),
			_ => json!([kind]),
		}
	};
	let pos_test = |t: Option<&Value>| {
		let Some(t) = t else { return json!(["always_true"]) };
		let kind = t["predicate_type"].as_str().unwrap_or_default().trim_start_matches("minecraft:");
		let dist = |key: &str| t.get(key).and_then(Value::as_i64).unwrap_or(0);
		match kind {
			"linear_pos" => json!([kind, float(t.get("min_chance")), float(t.get("max_chance")), dist("min_dist"), dist("max_dist")]),
			"axis_aligned_linear_pos" => json!([
				kind,
				float(t.get("min_chance")),
				float(t.get("max_chance")),
				dist("min_dist"),
				dist("max_dist"),
				t.get("axis").and_then(Value::as_str).unwrap_or("y")
			]),
			_ => json!([kind]),
		}
	};
	let kind = p["processor_type"].as_str().unwrap_or_default().trim_start_matches("minecraft:");
	match kind {
		"block_ignore" => json!({
			"type": kind,
			"blocks": p["blocks"].as_array().into_iter().flatten().map(|b| pack_state(b).split('[').next().unwrap_or_default().to_string()).collect::<Vec<_>>(),
		}),
		"block_rot" => {
			// Rust has only a tag (or all blocks). A list of blocks stays as it is, so it differs.
			let tag = match p.get("rottable_blocks") {
				None => Value::Null,
				Some(Value::String(t)) if t.starts_with('#') => json!(full_name(&t[1..])),
				Some(other) => other.clone(),
			};
			json!({ "type": kind, "tag": tag, "integrity": float(p.get("integrity")) })
		}
		"rule" => json!({
			"type": kind,
			"rules": p["rules"]
				.as_array()
				.into_iter()
				.flatten()
				.map(|r| {
					let modifier = r.get("block_entity_modifier");
					let loot = (modifier.and_then(|m| m["type"].as_str()) == Some("minecraft:append_loot")).then(|| modifier.and_then(|m| m["loot_table"].as_str()).map(full_name)).flatten();
					json!([rule_test(&r["input_predicate"]), rule_test(&r["location_predicate"]), pos_test(r.get("position_predicate")), pack_state(&r["output_state"]), loot])
				})
				.collect::<Vec<_>>(),
		}),
		"capped" => {
			let limit = &p["limit"];
			let (min, max) = match limit.as_i64() {
				Some(v) => (v, v),
				None => match limit["type"].as_str() {
					Some("minecraft:constant") => (limit["value"].as_i64().unwrap_or(0), limit["value"].as_i64().unwrap_or(0)),
					_ => (limit["min_inclusive"].as_i64().unwrap_or(0), limit["max_inclusive"].as_i64().unwrap_or(0)),
				},
			};
			json!({ "type": kind, "delegate": pack_processor(&p["delegate"]), "limit": [min, max] })
		}
		"gravity" => json!({
			"type": kind,
			"heightmap": p.get("heightmap").and_then(Value::as_str).unwrap_or("WORLD_SURFACE_WG"),
			"offset": p.get("offset").and_then(Value::as_i64).unwrap_or(0),
		}),
		"protected_blocks" => json!({ "type": kind, "value": p["value"].as_str().map(|v| full_name(v.trim_start_matches('#'))) }),
		"block_age" => json!({ "type": kind, "mossiness": float(p.get("mossiness")) }),
		_ => json!({ "type": kind }),
	}
}

/// Compare `structure::pools` (written by `testdata/pools.py`) with `worldgen/processor_list`,
/// `worldgen/template_pool`, and the pool aliases of `worldgen/structure` in an extracted data
/// pack: each processor list, each pool with its fallback and its elements (with the processors
/// of each element in full), and the aliases of each structure.
pub fn check_pool_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	use super::structure::jigsaw::{Alias, Element, Projection};
	use super::structure::pools::{POOL_ALIASES, POOLS, PROCESSOR_LISTS};
	use serde_json::{Value, json};
	let mut check = DataCheck {
		name: "worldgen/processor_list, worldgen/template_pool, and the pool aliases (structure::pools)".into(),
		..DataCheck::default()
	};
	let compare = |check: &mut DataCheck, key: &str, ours: Value, theirs: Value| {
		if ours == theirs {
			check.same += 1;
		} else {
			check.differences.push(format!("{key}: data pack {theirs}, Rust {ours}"));
		}
	};

	let lists = read_json_folder(&worldgen_dir(data_root, "processor_list"))?;
	let pack_list = |value: &Value| -> Value {
		let processors = match value {
			Value::String(name) => lists.get(&full_name(name)).map(|l| &l["processors"]).cloned().unwrap_or(Value::Null),
			Value::Array(_) => value.clone(),
			_ => value["processors"].clone(),
		};
		json!(processors.as_array().into_iter().flatten().map(pack_processor).collect::<Vec<_>>())
	};
	let rust_list = |list: &[super::structure::processor::Processor]| json!(list.iter().map(rust_processor).collect::<Vec<_>>());
	for (name, list) in PROCESSOR_LISTS {
		match lists.get(*name) {
			Some(theirs) => compare(&mut check, name, rust_list(list), pack_list(theirs)),
			None => check.differences.push(format!("{name}: not in the data pack")),
		}
	}
	for key in lists.keys().filter(|k| !PROCESSOR_LISTS.iter().any(|(n, _)| n == k)) {
		check.differences.push(format!("{key}: no Rust processor list"));
	}

	let projection = |p: Projection| match p {
		Projection::Rigid => "rigid",
		Projection::TerrainMatching => "terrain_matching",
	};
	fn rust_element(e: &Element, projection: &dyn Fn(Projection) -> &'static str, list: &dyn Fn(&[super::structure::processor::Processor]) -> Value) -> Value {
		match e {
			Element::Empty => json!({ "type": "empty_pool_element" }),
			Element::Single {
				location,
				processors,
				projection: p,
				legacy,
				waterlogging,
			} => json!({
				"type": if *legacy { "legacy_single_pool_element" } else { "single_pool_element" },
				"location": location,
				"processors": list(processors),
				"projection": projection(*p),
				"liquid": waterlogging.map(|w| if w { "apply_waterlogging" } else { "ignore_waterlogging" }),
			}),
			Element::Feature {
				feature,
				projection: p,
			} => json!({ "type": "feature_pool_element", "feature": feature, "projection": projection(*p) }),
			Element::List {
				elements,
				projection: p,
			} => json!({
				"type": "list_pool_element",
				"elements": elements.iter().map(|e| rust_element(e, projection, list)).collect::<Vec<_>>(),
				"projection": projection(*p),
			}),
		}
	}
	fn pack_element(e: &Value, projection: Option<&Value>, list: &dyn Fn(&Value) -> Value) -> Value {
		let kind = e["element_type"].as_str().unwrap_or_default().trim_start_matches("minecraft:");
		let projection = projection.unwrap_or(&e["projection"]).clone();
		match kind {
			"single_pool_element" | "legacy_single_pool_element" => json!({
				"type": kind,
				"location": e["location"].as_str().map(full_name),
				"processors": list(&e["processors"]),
				"projection": projection,
				"liquid": e.get("override_liquid_settings"),
			}),
			"feature_pool_element" => json!({ "type": kind, "feature": e["feature"].as_str().map(full_name), "projection": projection }),
			"list_pool_element" => json!({
				"type": kind,
				"elements": e["elements"].as_array().into_iter().flatten().map(|x| pack_element(x, Some(&projection), list)).collect::<Vec<_>>(),
				"projection": projection,
			}),
			_ => json!({ "type": kind }),
		}
	}
	let pools = read_json_folder(&worldgen_dir(data_root, "template_pool"))?;
	for pool in POOLS {
		let Some(theirs) = pools.get(pool.name) else {
			check.differences.push(format!("{}: not in the data pack", pool.name));
			continue;
		};
		let ours = json!({
			"fallback": pool.fallback,
			"elements": pool.elements.iter().map(|(e, w)| json!([rust_element(e, &projection, &rust_list), w])).collect::<Vec<_>>(),
		});
		let pack = json!({
			"fallback": theirs["fallback"].as_str().map(full_name),
			"elements": theirs["elements"].as_array().into_iter().flatten().map(|e| json!([pack_element(&e["element"], None, &pack_list), e["weight"]])).collect::<Vec<_>>(),
		});
		compare(&mut check, pool.name, ours, pack);
	}
	for key in pools.keys().filter(|k| !POOLS.iter().any(|p| p.name == k.as_str())) {
		check.differences.push(format!("{key}: no Rust pool"));
	}

	fn rust_alias(a: &Alias) -> Value {
		match a {
			Alias::Direct(alias, target) => json!(["direct", alias, target]),
			Alias::Random(alias, targets) => json!(["random", alias, targets.iter().map(|(t, w)| json!([t, w])).collect::<Vec<_>>()]),
			Alias::RandomGroup(groups) => json!(["random_group", groups.iter().map(|(g, w)| json!([g.iter().map(rust_alias).collect::<Vec<_>>(), w])).collect::<Vec<_>>()]),
		}
	}
	fn pack_alias(b: &Value) -> Value {
		let name = |v: &Value| v.as_str().map(full_name);
		match b["type"].as_str().unwrap_or_default() {
			"minecraft:direct" => json!(["direct", name(&b["alias"]), name(&b["target"])]),
			"minecraft:random" => json!([
				"random",
				name(&b["alias"]),
				b["targets"].as_array().into_iter().flatten().map(|t| json!([name(&t["data"]), t["weight"]])).collect::<Vec<_>>()
			]),
			"minecraft:random_group" => json!([
				"random_group",
				b["groups"]
					.as_array()
					.into_iter()
					.flatten()
					.map(|g| json!([g["data"].as_array().into_iter().flatten().map(pack_alias).collect::<Vec<_>>(), g["weight"]]))
					.collect::<Vec<_>>()
			]),
			other => json!([other]),
		}
	}
	let structures = read_json_folder(&worldgen_dir(data_root, "structure"))?;
	for (key, theirs) in structures.iter().filter(|(_, s)| s.get("pool_aliases").and_then(Value::as_array).is_some_and(|a| !a.is_empty())) {
		let pack = json!(theirs["pool_aliases"].as_array().into_iter().flatten().map(pack_alias).collect::<Vec<_>>());
		match POOL_ALIASES.iter().find(|(name, _)| name == key) {
			Some((_, ours)) => compare(&mut check, key, json!(ours.iter().map(rust_alias).collect::<Vec<_>>()), pack),
			None => check.differences.push(format!("{key}: no Rust pool aliases")),
		}
	}
	for (name, _) in POOL_ALIASES.iter().filter(|(name, _)| !structures.contains_key(*name)) {
		check.differences.push(format!("{name}: pool aliases of a structure that is not in the data pack"));
	}
	Ok(check)
}

/// The material rules that `material` does not port: the End rule.
const UNPORTED_MATERIAL_RULES: [&str; 1] = ["minecraft:end"];

/// Compare the Rust material rules and conditions (`material::registry`) with
/// `worldgen/material_rule` and `worldgen/material_condition` of an extracted data pack. The End
/// rule is not ported.
pub fn check_material_data(data_root: &Path) -> anyhow::Result<DataCheck> {
	let registry = super::material::registry();
	let mut check = DataCheck {
		name: "worldgen/material_rule and worldgen/material_condition".into(),
		..DataCheck::default()
	};
	let mut rules = read_json_folder(&worldgen_dir(data_root, "material_rule"))?;
	rules.retain(|key, _| !UNPORTED_MATERIAL_RULES.contains(&key.as_str()));
	let mut conditions = read_json_folder(&worldgen_dir(data_root, "material_condition"))?;
	for (key, rule) in &registry.rules {
		compare_entry(&mut check, &mut rules, key, rule.to_json());
	}
	for (key, condition) in &registry.conditions {
		compare_entry(&mut check, &mut conditions, key, condition.to_json());
	}
	for key in rules.keys().chain(conditions.keys()) {
		check.differences.push(format!("{key}: not in the Rust material rules"));
	}
	Ok(check)
}

/// Compare one Rust entry with the data pack entry of the same key, and take it from `pack`.
fn compare_entry(check: &mut DataCheck, pack: &mut BTreeMap<String, serde_json::Value>, key: &str, ours: serde_json::Value) {
	match pack.remove(key) {
		None => check.differences.push(format!("{key}: not in the data pack")),
		Some(theirs) if theirs == ours => check.same += 1,
		Some(theirs) => check.differences.push(format!("{key}: {}", json_difference(&theirs, &ours, ""))),
	}
}

/// The first place where two JSON values differ, as a path and the two values.
fn json_difference(theirs: &serde_json::Value, ours: &serde_json::Value, path: &str) -> String {
	use serde_json::Value;
	match (theirs, ours) {
		(Value::Object(a), Value::Object(b)) => {
			for key in a.keys().chain(b.keys()) {
				if a.get(key) != b.get(key) {
					return match (a.get(key), b.get(key)) {
						(Some(x), Some(y)) => json_difference(x, y, &format!("{path}.{key}")),
						(x, y) => format!("at `{path}.{key}`: data pack {x:?}, Rust {y:?}"),
					};
				}
			}
			format!("at `{path}`: equal")
		}
		(Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
			for (i, (x, y)) in a.iter().zip(b).enumerate() {
				if x != y {
					return json_difference(x, y, &format!("{path}[{i}]"));
				}
			}
			format!("at `{path}`: equal")
		}
		_ => format!("at `{path}`: data pack {theirs}, Rust {ours}"),
	}
}

/// The result of the router probes of one seed: the values that match by bits on each path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProbeCheck {
	pub total: usize,
	/// The values of the point path (`sampleValue`) that match.
	pub point_same: usize,
	/// The values of the volume path (`sampleVolume` in a `NoiseChunk`) that match.
	pub volume_same: usize,
	/// The number of probes within the generation volume.
	pub volume_total: usize,
	/// A line for each value that does not match, or each function that the Rust router does not
	/// have.
	pub differences: Vec<String>,
}

/// Compute each probe of `StageDump.java` with the Rust overworld router of `seed`, on the two
/// paths. As in StageDump, the point path has no caches, and the volume path samples the whole
/// chunk (Y -64 to 320) in one caching context for each probe point, with the functions in the
/// order of the file.
pub fn compare_probes(seed: i64, probes: &[Probe<'_>]) -> ProbeCheck {
	use super::router::{OverworldNoise, OverworldPreset};
	let mut noise = OverworldNoise::new(seed, OverworldPreset::Default);
	compare_router_probes(probes, -64, 384, |name| {
		let function = noise.probe_function(name)?;
		Some(noise.sampler(&function))
	})
}

pub fn compare_nether_probes(seed: i64, probes: &[Probe<'_>]) -> ProbeCheck {
	use super::nether::{NOISE_HEIGHT, NOISE_MIN_Y};
	use super::router::{NoiseRouter, nether_compiler, nether_registry};
	let router = NoiseRouter::nether();
	let mut compiler = nether_compiler(seed);
	compare_router_probes(probes, NOISE_MIN_Y, NOISE_HEIGHT, |name| {
		let function = if let Some(field) = name.strip_prefix("router/") {
			router.fields().into_iter().find(|(key, _)| *key == field)?.1
		} else {
			nether_registry().functions.get(name)?
		};
		Some(compiler.sampler(function))
	})
}

fn compare_router_probes(probes: &[Probe<'_>], min_y: i32, height: i32, mut sampler: impl FnMut(&str) -> Option<std::sync::Arc<super::sampler::Sampler>>) -> ProbeCheck {
	use super::noise::DensityVolume;
	use super::sampler::SamplerContext;
	let mut check = ProbeCheck::default();
	let mut previous = None;
	let mut context = SamplerContext::cached();
	for probe in probes {
		check.total += 1;
		check.volume_total += usize::from(probe.volume.is_some());
		let point = (probe.x, probe.y, probe.z);
		if previous != Some(point) {
			context = SamplerContext::cached();
			previous = Some(point);
		}
		let Some(sampler) = sampler(probe.function) else {
			check.differences.push(format!("{}: not in the Rust router", probe.function));
			continue;
		};
		let at = format!("{} at {} {} {}", probe.function, probe.x, probe.y, probe.z);
		let point_value = sampler.sample(&mut SamplerContext::uncached(), probe.x, probe.y, probe.z);
		if point_value.to_bits() == probe.point.to_bits() {
			check.point_same += 1;
		} else {
			check.differences.push(format!("{at}: point vanilla {}, Rust {point_value}", probe.point));
		}
		if let Some(expected) = probe.volume {
			let volume = DensityVolume::new(16, height, 16, probe.x.div_euclid(16) * 16, min_y, probe.z.div_euclid(16) * 16);
			let mut buffer = vec![0.0f32; volume.size()];
			sampler.sample_volume(&mut context, &mut buffer, &volume);
			let volume_value = volume.index_of_block(probe.x, probe.y, probe.z).map_or(f32::NAN, |i| buffer[i]);
			if volume_value.to_bits() == expected.to_bits() {
				check.volume_same += 1;
			} else {
				check.differences.push(format!("{at}: volume vanilla {expected}, Rust {volume_value}"));
			}
		}
	}
	check
}

/// The comparison of one reference world.
#[derive(Debug, Clone, PartialEq)]
pub struct SeedReport {
	/// The `level-seed` text.
	pub seed_text: String,
	/// The seed from `parse_seed`.
	pub parsed_seed: Option<i64>,
	/// The seed that the reference world saved (`world_gen_settings.dat` in 26.x).
	pub level_seed: Option<i64>,
	/// The name of the candidate generator.
	pub generator: String,
	pub dimensions: Vec<DimensionReport>,
	/// Router probes by dimension key.
	pub probes: BTreeMap<String, ProbeCheck>,
	/// The world spawn of the reference world and of the candidate, if the candidate has the
	/// vanilla spawn search.
	pub spawn: Option<SpawnCheck>,
}

/// The world spawn of a reference world (from its `level.dat`) and of the candidate generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnCheck {
	/// The spawn that vanilla saved, if `level.dat` has one.
	pub vanilla: Option<(i32, i32, i32)>,
	/// The block X and Z of the noise spawn search of the candidate (`getOrigin`).
	pub origin: (i32, i32),
	/// The spawn of the candidate (`setInitialSpawn`).
	pub candidate: (i32, i32, i32),
	/// The block under the vanilla spawn in the finished vanilla chunk, if the region files have
	/// the chunk. Vanilla finds the spawn on finished chunks, so this shows the feature when only
	/// the Y is different.
	pub vanilla_ground: Option<String>,
}

impl SpawnCheck {
	pub fn is_exact(&self) -> bool {
		self.vanilla == Some(self.candidate)
	}

	/// The spawn as one line of text.
	pub fn describe(&self) -> String {
		let result = match self.vanilla {
			Some(v) if v == self.candidate => "the same as vanilla".to_string(),
			Some((x, y, z)) if (x, z) == (self.candidate.0, self.candidate.2) => match &self.vanilla_ground {
				Some(ground) => format!("the same column, vanilla Y {y} on {ground}"),
				None => format!("the same column, vanilla Y {y}"),
			},
			Some((x, y, z)) => format!("DIFFERENT: vanilla {x}, {y}, {z}"),
			None => "vanilla has no saved spawn".to_string(),
		};
		let (x, y, z) = self.candidate;
		format!("{x}, {y}, {z} (search origin {}, {}): {result}", self.origin.0, self.origin.1)
	}
}

impl SeedReport {
	/// The report as Markdown: a table of the stages for each dimension, then the first
	/// differences of each stage.
	pub fn to_markdown(&self) -> String {
		let mut out = String::new();
		let _ = writeln!(out, "# World generation reference: seed `{}`\n", self.seed_text);
		let _ = writeln!(out, "- Minecraft version: {}", super::TARGET_VERSION);
		let _ = writeln!(out, "- Candidate generator: {}", self.generator);
		let seed_check = match (self.parsed_seed, self.level_seed) {
			(Some(a), Some(b)) if a == b => format!("match ({a})"),
			(a, b) => format!("DIFFERENT: parse_seed gives {a:?}, the world has {b:?}"),
		};
		let _ = writeln!(out, "- Seed text to seed: {seed_check}");
		if let Some(spawn) = &self.spawn {
			let _ = writeln!(out, "- Overworld spawn: {}", spawn.describe());
		}
		let _ = writeln!(out);
		for (dimension, p) in &self.probes {
			let _ = writeln!(out, "## {dimension} router probes\n");
			let _ = writeln!(out, "Point path {}/{} and volume path {}/{} matched (by bits).\n", p.point_same, p.total, p.volume_same, p.volume_total);
			for d in p.differences.iter().take(40) {
				let _ = writeln!(out, "- {d}");
			}
			if p.differences.len() > 40 {
				let _ = writeln!(out, "- ... and {} more", p.differences.len() - 40);
			}
			let _ = writeln!(out);
		}
		for d in &self.dimensions {
			let _ = writeln!(out, "## {}\n", d.dimension);
			let _ = writeln!(out, "{} chunks compared, {} skipped.\n", d.compared, d.skipped.len());
			let _ = writeln!(out, "| Stage | Matched | Total | Percent |");
			let _ = writeln!(out, "|---|---:|---:|---:|");
			for s in d.stages.iter().filter(|s| s.total > 0) {
				let _ = writeln!(out, "| {} | {} | {} | {:.2}% |", s.name, s.matched, s.total, s.percent());
			}
			for s in d.stages.iter().filter(|s| !s.examples.is_empty()) {
				let _ = writeln!(out, "\nFirst differences, {}:\n", s.name);
				for e in &s.examples {
					let _ = writeln!(out, "- {e}");
				}
			}
			if !d.difference_pairs.is_empty() {
				let mut by_reference = BTreeMap::new();
				for ((want, _), count) in &d.difference_pairs {
					*by_reference.entry(want).or_insert(0usize) += count;
				}
				let mut blocks: Vec<_> = by_reference.into_iter().collect();
				blocks.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
				let _ = writeln!(out, "\n| Vanilla block | Different blocks |\n|---|---:|");
				for (want, count) in blocks {
					let _ = writeln!(out, "| `{want}` | {count} |");
				}

				let _ = writeln!(
					out,
					"
| Structure references of the chunk | Different blocks |
|---|---:|"
				);
				for (starts, count) in &d.differences_by_starts {
					let starts = if starts.is_empty() {
						"(none)"
					} else {
						starts
					};
					let _ = writeln!(out, "| {starts} | {count} |");
				}

				let mut pairs: Vec<_> = d.difference_pairs.iter().collect();
				pairs.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
				let _ = writeln!(out, "\nDifferent blocks of the finished chunks by block (reference, candidate):\n");
				for ((want, got), count) in pairs.iter().take(40) {
					let _ = writeln!(out, "- {want}, {got}: {count}");
				}
				if pairs.len() > 40 {
					let _ = writeln!(out, "- ... and {} more pairs", pairs.len() - 40);
				}
			}
			if !d.difference_causes.is_empty() {
				let _ = writeln!(out, "\n| Cause of an explained difference | Blocks |\n|---|---:|");
				for (cause, count) in &d.difference_causes {
					let _ = writeln!(out, "| {cause} | {count} |");
				}
			}
			if !d.skipped.is_empty() {
				let _ = writeln!(out, "\nSkipped chunks:\n");
				for (pos, reason) in &d.skipped {
					let _ = writeln!(out, "- {}, {}: {reason}", pos.x, pos.z);
				}
			}
			let _ = writeln!(out);
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, GRASS_BLOCK, OAK_LEAVES, STONE, WATER};
	use scaffolding_core::instance::generator::{ChunkGenerator, FlatGenerator, FlatLayer, biome_id};

	fn tags() -> BlockTags {
		let mut tags = BlockTags::default();
		tags.add_json("minecraft:blocks_motion_in_heightmap", r##"{"values": ["#minecraft:blocks_motion"]}"##).unwrap();
		tags.add_json("minecraft:blocks_motion_in_heightmap_no_leaves", r##"{"values": ["#minecraft:blocks_motion_no_leaves"]}"##)
			.unwrap();
		tags.add_json("minecraft:blocks_motion", r##"{"values": ["#minecraft:blocks_motion_no_leaves", "#minecraft:leaves"]}"##)
			.unwrap();
		tags.add_json(
			"minecraft:blocks_motion_no_leaves",
			r##"{"values": ["minecraft:stone", "minecraft:bedrock", {"id": "minecraft:grass_block", "required": false}]}"##,
		)
		.unwrap();
		tags.add_json("minecraft:leaves", r##"{"values": ["minecraft:oak_leaves"]}"##).unwrap();
		tags
	}

	#[test]
	fn tags_resolve_nested_tags_and_objects() {
		let blocks = tags().resolve("minecraft:blocks_motion_in_heightmap");
		let mut names: Vec<_> = blocks.into_iter().collect();
		names.sort();
		assert_eq!(names, ["minecraft:bedrock", "minecraft:grass_block", "minecraft:oak_leaves", "minecraft:stone"]);
		assert!(tags().resolve("minecraft:unknown").is_empty());
	}

	#[test]
	fn heightmaps_follow_the_vanilla_rules() {
		let rules = HeightmapRules::new(&tags());
		let dimension = DimensionType::OVERWORLD;
		let mut chunk = Chunk::new(ChunkPos::new(0, 0), &dimension);
		chunk.set_block(0, 10, 0, STONE);
		chunk.set_block(0, 11, 0, WATER);
		chunk.set_block(0, 12, 0, OAK_LEAVES);
		chunk.set_block(1, -64, 0, BEDROCK);
		let maps = rules.heightmaps(&chunk);
		// WORLD_SURFACE, OCEAN_FLOOR, MOTION_BLOCKING, MOTION_BLOCKING_NO_LEAVES.
		assert_eq!([maps[0][0], maps[1][0], maps[2][0], maps[3][0]], [13, 13, 13, 12]);
		assert_eq!([maps[0][1], maps[1][1], maps[2][1], maps[3][1]], [-63; 4]);
		assert_eq!(maps[0][2], -64, "an empty column is at min_y");
	}

	#[test]
	fn heightmaps_unpack_like_vanilla() {
		// 384 high: 9 bits, 7 values per long.
		let dimension = DimensionType::OVERWORLD;
		let values: Vec<u64> = (0..256).map(|i| (i * 3 % 385) as u64).collect();
		let packed: Vec<i64> = values.chunks(7).map(|c| c.iter().enumerate().fold(0u64, |w, (i, v)| w | v << (i * 9)) as i64).collect();
		let heights = unpack_heightmap(&packed, &dimension);
		assert_eq!(heights.len(), 256);
		assert!(heights.iter().zip(&values).all(|(h, v)| *h == *v as i32 - 64));
	}

	#[test]
	fn compare_counts_each_stage() {
		let rules = HeightmapRules::new(&tags());
		let dimension = DimensionType::OVERWORLD;
		let pos = ChunkPos::new(-1, 2);
		let flat = |top| {
			let generator = FlatGenerator::new(&dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 3), FlatLayer::new(top, 1)], "minecraft:plains");
			let mut chunk = Chunk::new(pos, &dimension);
			generator.generate(pos, &mut chunk);
			chunk
		};
		let reference_chunk = flat(GRASS_BLOCK);
		let maps = rules.heightmaps(&reference_chunk);
		let reference = ReferenceChunk {
			heightmaps: HEIGHTMAP_TYPES.iter().zip(maps).map(|(n, m)| (n.to_string(), m.to_vec())).collect(),
			chunk: reference_chunk,
			structure_starts: BTreeSet::from(["minecraft:village_plains".to_string()]),
			structure_references: BTreeMap::new(),
		};

		let mut candidate = flat(AIR);
		candidate.set_biome(0, 0, 0, biome_id("minecraft:desert"));
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		report.compare(&reference, &candidate, &BTreeSet::new(), &rules);

		let stage = |name: &str| report.stages.iter().find(|s| s.name == name).unwrap().clone();
		assert_eq!(stage("biomes").total, 16 * 24 * 4);
		assert_eq!(stage("biomes").total - stage("biomes").matched, 1);
		assert_eq!(stage("block states").total, 16 * 16 * 384);
		assert_eq!(stage("block states").total - stage("block states").matched, 256, "the top layer");
		assert_eq!(stage("terrain shape").total - stage("terrain shape").matched, 256);
		assert_eq!(stage("heightmap WORLD_SURFACE").matched, 0);
		assert!(stage("heightmap rules check").is_exact());
		assert_eq!((stage("structure starts").matched, stage("structure starts").total), (0, 1));
		assert!(stage("structure starts").examples[0].contains("missing minecraft:village_plains"));

		let mut bad_reference = reference;
		bad_reference.heightmaps.get_mut("WORLD_SURFACE").unwrap()[0] += 1;
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		report.compare(&bad_reference, &candidate, &BTreeSet::new(), &rules);
		assert_eq!(report.stages[STAGE_HEIGHTMAPS].total, 0);
		assert_eq!(report.stages[STAGE_HEIGHTMAPS + 1].total, 256);
		assert!(!report.stages[STAGE_RULES].is_exact());

		let text = SeedReport {
			seed_text: "1".into(),
			parsed_seed: Some(1),
			level_seed: Some(1),
			generator: "flat".into(),
			dimensions: vec![report],
			probes: BTreeMap::new(),
			spawn: None,
		}
		.to_markdown();
		assert!(text.contains("| block states | 98048 | 98304 | 99.74% |"), "{text}");
		assert!(text.contains("Seed text to seed: match (1)"));
	}

	/// A stage file for one chunk: the biomes, then the noise stage with stone below Y 0 and
	/// water from Y 0 to 62.
	fn stage_text() -> String {
		let cells = 384 / 4 * 16;
		let below = 64 * 256;
		let water = 63 * 256;
		let air = 384 * 256 - below - water;
		[
			"# StageDump 26.3 seed 1".to_string(),
			"chunk -1 2 biomes".into(),
			"palette minecraft:lush_caves minecraft:ocean".into(),
			format!("data 0*16 1*{}", cells - 16),
			"chunk -1 2 noise".into(),
			"palette minecraft:stone minecraft:water[level=0] minecraft:air".into(),
			format!("data 0*{below} 1*{water} 2*{air}"),
		]
		.join("\n")
	}

	#[test]
	fn stage_files_parse_like_stage_dump_writes_them() {
		let dimension = DimensionType::OVERWORLD;
		let reference = StageReference::parse(&stage_text(), &dimension).unwrap();
		assert_eq!(reference.len(), 2);
		let pos = ChunkPos::new(-1, 2);
		let biomes = reference.chunk(pos, Stage::Biomes).unwrap().unwrap();
		assert_eq!(biomes.biome(15, -64, 15), Some(biome_id("minecraft:lush_caves")));
		assert_eq!(biomes.biome(0, -60, 0), Some(biome_id("minecraft:ocean")));
		let noise = reference.chunk(pos, Stage::Noise).unwrap().unwrap();
		assert_eq!(noise.block(3, -1, 4), Some(STONE));
		assert_eq!(noise.block(3, 0, 4), Some(WATER));
		assert_eq!(noise.block(3, 63, 4), Some(AIR));
		assert_eq!(noise.biome(0, -60, 0), Some(biome_id("minecraft:ocean")), "a block stage keeps the biomes");
		assert!(reference.chunk(pos, Stage::Surface).unwrap().is_none());
		assert!(!reference.has(pos, Stage::Carvers));

		let short = StageReference::parse("chunk 0 0 noise\npalette minecraft:stone\ndata 0*5\n", &dimension).unwrap();
		assert!(short.chunk(ChunkPos::new(0, 0), Stage::Noise).is_err(), "too few blocks");
		let unknown = StageReference::parse("chunk 0 0 biomes\npalette minecraft:nowhere\ndata 0*1536\n", &dimension).unwrap();
		assert!(unknown.chunk(ChunkPos::new(0, 0), Stage::Biomes).is_err(), "unknown biome");
		assert!(StageReference::parse("chunk 0 0 noise\n", &dimension).is_err(), "no palette");
		assert_eq!(parse_block_state("minecraft:water[level=0]").unwrap(), WATER);
		assert_eq!(parse_block_state("minecraft:stone").unwrap(), STONE);
		assert!(parse_block_state("minecraft:stone[level=0]").is_err());
	}

	#[test]
	fn stage_rows_compare_each_stage() {
		let dimension = DimensionType::OVERWORLD;
		let reference = StageReference::parse(&stage_text(), &dimension).unwrap();
		let pos = ChunkPos::new(-1, 2);
		let rules = HeightmapRules::new(&tags());
		let mut report = DimensionReport::new(DimensionKey::OVERWORLD);
		let noise = reference.chunk(pos, Stage::Noise).unwrap().unwrap();
		let mut candidate = noise.clone();
		candidate.set_block(0, 10, 0, STONE);
		report.compare_stage(Stage::Biomes, &reference.chunk(pos, Stage::Biomes).unwrap().unwrap(), &noise, &rules);
		report.compare_stage(Stage::Noise, &noise, &candidate, &rules);
		let row = |name: &str| report.stages.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no row {name}")).clone();
		assert!(row("biomes stage: biomes").is_exact());
		assert_eq!(row("noise stage: block states").total - row("noise stage: block states").matched, 1);
		assert_eq!(row("noise stage: terrain shape").total - row("noise stage: terrain shape").matched, 1);
		assert_eq!(row("noise stage: heightmap WORLD_SURFACE").total, 256);
		assert!(row("noise stage: heightmap WORLD_SURFACE").is_exact(), "water is above the change");
		assert_eq!(report.stages.iter().filter(|s| s.name.starts_with("noise stage:")).count(), 10);
		let solid = row("noise stage: solid blocks of the candidate");
		assert_eq!(solid.total - solid.matched, 1, "the stone at Y 10");
		assert!(row("noise stage: aquifer blocks").is_exact());
	}

	#[test]
	fn probes_parse_float_bits() {
		let probes = parse_probes("# header\nprobe router/depth -1 63 -1 1065353216 -1082130432\n").unwrap();
		assert_eq!(
			probes,
			[Probe {
				function: "router/depth",
				x: -1,
				y: 63,
				z: -1,
				point: 1.0,
				volume: Some(-1.0),
			}]
		);
		let roof = parse_probes("probe router/temperature 4 128 0 0 -\n").unwrap();
		assert_eq!(roof[0].volume, None);
		assert!(parse_probes("probe x 1 2\n").is_err());
	}

	#[test]
	fn areas_cover_negative_chunks_and_neighbors() {
		let area = REFERENCE_AREAS[0];
		let chunks: Vec<_> = area.chunks().collect();
		assert_eq!(chunks.len(), 25);
		assert!(chunks.contains(&ChunkPos::new(-2, -2)) && chunks.contains(&ChunkPos::new(2, 2)));
		assert_eq!(area.block_bounds(), (-32, -32, 47, 47));
		assert!(REFERENCE_AREAS.iter().all(|a| dimension_type(a.dimension).is_some()));
	}
}
