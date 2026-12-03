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
//! - `heightmap rules check`: the heightmaps from the reference blocks against the saved reference
//!   heightmaps. This checks the comparison itself, so it must be 100%.

use endstone::instance::block::{block_info, is_air, is_fluid};
use endstone::instance::dimension::{DimensionKey, DimensionType};
use endstone::{Chunk, ChunkPos};
use sandstone::protocol::game::world::anvil::{self, BlockState, Dimension, vanilla_biomes};
use sandstone::protocol_types::datatypes::nbt::NbtTag;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

/// The seed texts of the reference worlds. The server reads each as `level-seed`, so they also
/// check `parse_seed`: a number, a negative number, and a text seed.
pub const REFERENCE_SEEDS: &[&str] = &["12345", "-8712331004995642117", "Endstone"];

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

	/// The four flags of a state, in the order of `HEIGHTMAP_TYPES`.
	fn flags(&self, state: i32) -> [bool; 4] {
		let name = block_info(state).map_or("", |b| b.name);
		let fluid = is_fluid(state) || ALWAYS_WATER.contains(&name);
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
		}
	}

	/// Compare one candidate chunk with its reference chunk. `candidate_starts` are the structures
	/// that the candidate generator starts in this chunk.
	pub fn compare(&mut self, reference: &ReferenceChunk, candidate: &Chunk, candidate_starts: &BTreeSet<String>, rules: &HeightmapRules) {
		self.compared += 1;
		let r = &reference.chunk;
		let pos = r.pos();
		let (base_x, base_z) = (pos.x * 16, pos.z * 16);

		// Biomes: one check per 4 x 4 x 4 cell.
		for y in (r.min_y()..r.max_y()).step_by(4) {
			for z in (0..16u8).step_by(4) {
				for x in (0..16u8).step_by(4) {
					let (want, got) = (r.biome(x, y, z), candidate.biome(x, y, z));
					self.stages[STAGE_BIOMES].check(want == got, || {
						format!("cell at {}, {y}, {}: want {}, got {}", base_x + x as i32, base_z + z as i32, biome(want), biome(got))
					});
				}
			}
		}

		// Heightmaps.
		let candidate_heights = rules.heightmaps(candidate);
		let reference_heights = rules.heightmaps(r);
		for (i, name) in HEIGHTMAP_TYPES.iter().enumerate() {
			let Some(saved) = reference.heightmaps.get(*name) else { continue };
			for (column, want) in saved.iter().enumerate() {
				let (x, z) = (base_x + (column % 16) as i32, base_z + (column / 16) as i32);
				let got = candidate_heights[i][column];
				self.stages[STAGE_HEIGHTMAPS + i].check(*want == got, || format!("column {x}, {z}: want {want}, got {got}"));
				let own = reference_heights[i][column];
				self.stages[STAGE_RULES].check(*want == own, || format!("{name} column {x}, {z}: saved {want}, from blocks {own}"));
			}
		}

		// Blocks.
		for y in r.min_y()..r.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					let want = r.block(x, y, z).unwrap_or(0);
					let got = candidate.block(x, y, z).unwrap_or(0);
					let at = || format!("{}, {y}, {}", base_x + x as i32, base_z + z as i32);
					self.stages[STAGE_SHAPE].check(block_class(want) == block_class(got), || format!("{}: want {}, got {}", at(), block_class(want), block_class(got)));
					self.stages[STAGE_BLOCKS].check(want == got, || format!("{}: want {}, got {}", at(), state_name(want), state_name(got)));
				}
			}
		}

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

	pub fn skip(&mut self, pos: ChunkPos, reason: impl Into<String>) {
		self.skipped.push((pos, reason.into()));
	}
}

fn biome(id: Option<i32>) -> &'static str {
	id.and_then(endstone::instance::generator::biome_name).unwrap_or("?")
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
		let _ = writeln!(out, "- Seed text to seed: {seed_check}\n");
		for d in &self.dimensions {
			let _ = writeln!(out, "## {}\n", d.dimension);
			let _ = writeln!(out, "{} chunks compared, {} skipped.\n", d.compared, d.skipped.len());
			let _ = writeln!(out, "| Stage | Matched | Total | Percent |");
			let _ = writeln!(out, "|---|---:|---:|---:|");
			for s in &d.stages {
				let _ = writeln!(out, "| {} | {} | {} | {:.2}% |", s.name, s.matched, s.total, s.percent());
			}
			for s in d.stages.iter().filter(|s| !s.examples.is_empty()) {
				let _ = writeln!(out, "\nFirst differences, {}:\n", s.name);
				for e in &s.examples {
					let _ = writeln!(out, "- {e}");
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
	use endstone::instance::generator::{ChunkGenerator, FlatGenerator, FlatLayer, biome_id};
	use sandstone::protocol::game::world::block_states::{AIR, BEDROCK, GRASS_BLOCK, OAK_LEAVES, STONE, WATER};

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

		let text = SeedReport {
			seed_text: "1".into(),
			parsed_seed: Some(1),
			level_seed: Some(1),
			generator: "flat".into(),
			dimensions: vec![report],
		}
		.to_markdown();
		assert!(text.contains("| block states | 98048 | 98304 | 99.74% |"), "{text}");
		assert!(text.contains("Seed text to seed: match (1)"));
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
