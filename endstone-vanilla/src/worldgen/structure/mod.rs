//! Structure placement and structure starts (milestone F6 of `FEATURES.md`).
//!
//! - `data`: the structure sets, the structures, and the start pools of the data pack, as Rust
//!   tables (`testdata/structures.py` writes them).
//! - `placement`: `StructurePlacement`: `random_spread` with the spread types, the frequency
//!   reducers and the exclusion zone, and `concentric_rings` (the strongholds) with the biome
//!   search of each ring position.
//! - `start`: `Structure.findGenerationPoint` of each structure type and the biome check of the
//!   start (`Structure.generate`).
//! - `mineshaft`: the piece layout of the mineshafts. The start Y of a mineshaft comes from its
//!   pieces.
//! - `template`: the structure templates of the vanilla server jar (the size and the jigsaw
//!   blocks). The jigsaw structures and the ruined portals need them for their start.
//!
//! `StructureState::starts` is `ChunkGenerator.createStructures` for one chunk, and
//! `StructureState::references` is `createReferences`. A generator gives the terrain heights and
//! the biomes through `StructureSource`.
//!
//! Not done yet (milestone F7): the pieces of most structures and their blocks. A start knows the
//! box of its pieces only for the structures that `start` builds in code here: the mineshafts,
//! the desert and jungle temples, the swamp huts, the ocean monuments, and the buried treasures.

pub mod data;
pub mod mineshaft;
pub mod placement;
pub mod start;
pub mod template;

use self::data::{START_POOLS, STRUCTURE_SETS, STRUCTURES};
use self::template::StructureTemplates;
use super::carver::{GenerationContext, UniformHeight};
use super::feature::HeightmapType;
use super::material::VerticalAnchor;
use super::random::{LegacyRandom, Random, RandomSource, WorldgenRandom};
use endstone::ChunkPos;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

/// The radius of `createReferences`, in chunks.
pub const REFERENCE_RADIUS: i32 = 8;

/// `BoundingBox`: a box of blocks, both corners inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoundingBox {
	pub min_x: i32,
	pub min_y: i32,
	pub min_z: i32,
	pub max_x: i32,
	pub max_y: i32,
	pub max_z: i32,
}

impl BoundingBox {
	pub const fn new(min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> Self {
		Self {
			min_x,
			min_y,
			min_z,
			max_x,
			max_y,
			max_z,
		}
	}

	/// `BoundingBox(BlockPos)`: the box of one block.
	pub const fn of_block(x: i32, y: i32, z: i32) -> Self {
		Self::new(x, y, z, x, y, z)
	}

	/// `fromCorners`.
	pub fn from_corners(a: (i32, i32, i32), b: (i32, i32, i32)) -> Self {
		Self::new(a.0.min(b.0), a.1.min(b.1), a.2.min(b.2), a.0.max(b.0), a.1.max(b.1), a.2.max(b.2))
	}

	/// `move`.
	pub fn moved(self, dx: i32, dy: i32, dz: i32) -> Self {
		Self::new(self.min_x + dx, self.min_y + dy, self.min_z + dz, self.max_x + dx, self.max_y + dy, self.max_z + dz)
	}

	/// `intersects(BoundingBox)`: in 3D.
	pub fn intersects(&self, other: &Self) -> bool {
		self.max_x >= other.min_x && self.min_x <= other.max_x && self.max_z >= other.min_z && self.min_z <= other.max_z && self.max_y >= other.min_y && self.min_y <= other.max_y
	}

	/// `intersects(minX, minZ, maxX, maxZ)`: in X and Z only.
	pub fn intersects_xz(&self, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> bool {
		self.max_x >= min_x && self.min_x <= max_x && self.max_z >= min_z && self.min_z <= max_z
	}

	/// `encapsulate(BoundingBox)`.
	pub fn encapsulate(&mut self, other: &Self) {
		self.min_x = self.min_x.min(other.min_x);
		self.min_y = self.min_y.min(other.min_y);
		self.min_z = self.min_z.min(other.min_z);
		self.max_x = self.max_x.max(other.max_x);
		self.max_y = self.max_y.max(other.max_y);
		self.max_z = self.max_z.max(other.max_z);
	}

	/// `inflatedBy(amount)`.
	pub fn inflated(self, amount: i32) -> Self {
		Self::new(
			self.min_x - amount,
			self.min_y - amount,
			self.min_z - amount,
			self.max_x + amount,
			self.max_y + amount,
			self.max_z + amount,
		)
	}

	/// `getCenter`.
	pub fn center(&self) -> (i32, i32, i32) {
		(
			self.min_x + (self.max_x - self.min_x + 1) / 2,
			self.min_y + (self.max_y - self.min_y + 1) / 2,
			self.min_z + (self.max_z - self.min_z + 1) / 2,
		)
	}

	pub fn x_span(&self) -> i32 {
		self.max_x - self.min_x + 1
	}

	pub fn y_span(&self) -> i32 {
		self.max_y - self.min_y + 1
	}

	pub fn z_span(&self) -> i32 {
		self.max_z - self.min_z + 1
	}
}

/// `Direction` on the horizontal plane, in the order of `Direction.Plane.HORIZONTAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
	North,
	East,
	South,
	West,
}

impl Direction {
	/// `Plane.HORIZONTAL.getRandomDirection(random)`.
	pub fn random_horizontal(random: &mut impl RandomSource) -> Self {
		[Self::North, Self::East, Self::South, Self::West][random.next_int_bounded(4) as usize]
	}

	/// True for north and south (`getAxis() == Axis.Z`).
	pub fn is_z_axis(self) -> bool {
		matches!(self, Self::North | Self::South)
	}
}

/// `Rotation`, in the vanilla order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rotation {
	None,
	Clockwise90,
	Clockwise180,
	Counterclockwise90,
}

impl Rotation {
	pub const ALL: [Self; 4] = [Self::None, Self::Clockwise90, Self::Clockwise180, Self::Counterclockwise90];

	/// `Rotation.getRandom(random)` (and `Util.getRandom(Rotation.values(), random)`).
	pub fn random(random: &mut impl RandomSource) -> Self {
		Self::ALL[random.next_int_bounded(4) as usize]
	}
}

/// `Mirror`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mirror {
	None,
	LeftRight,
	FrontBack,
}

/// `StructureTemplate.transform`: a position of a template after the mirror and the rotation
/// around `pivot`.
pub fn transform(pos: (i32, i32, i32), mirror: Mirror, rotation: Rotation, pivot: (i32, i32, i32)) -> (i32, i32, i32) {
	let (mut x, y, mut z) = pos;
	match mirror {
		Mirror::LeftRight => z = -z,
		Mirror::FrontBack => x = -x,
		Mirror::None => {}
	}
	let (px, pz) = (pivot.0, pivot.2);
	match rotation {
		Rotation::Counterclockwise90 => (px - pz + z, y, px + pz - x),
		Rotation::Clockwise90 => (px + pz - z, y, pz - px + x),
		Rotation::Clockwise180 => (px + px - x, y, pz + pz - z),
		Rotation::None => (x, y, z),
	}
}

/// `StructureTemplate.getBoundingBox(position, rotation, pivot, mirror, size)`.
pub fn template_box(position: (i32, i32, i32), rotation: Rotation, pivot: (i32, i32, i32), mirror: Mirror, size: (i32, i32, i32)) -> BoundingBox {
	let a = transform((0, 0, 0), mirror, rotation, pivot);
	let b = transform((size.0 - 1, size.1 - 1, size.2 - 1), mirror, rotation, pivot);
	BoundingBox::from_corners(a, b).moved(position.0, position.1, position.2)
}

/// `RandomSpreadType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadType {
	Linear,
	Triangular,
}

/// `AbstractSpreadingStructurePlacement.FrequencyReductionMethod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequencyReduction {
	Default,
	LegacyType1,
	LegacyType2,
	LegacyType3,
}

/// The type and the parameters of a `StructurePlacement`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlacementKind {
	RandomSpread {
		spacing: i32,
		separation: i32,
		spread_type: SpreadType,
	},
	ConcentricRings {
		distance: i32,
		spread: i32,
		count: i32,
		preferred_biomes: &'static [&'static str],
	},
}

/// `AbstractSpreadingStructurePlacement.ExclusionZone`: no placement within `chunk_count` chunks
/// of a placement chunk of another set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExclusionZone {
	pub other_set: &'static str,
	pub chunk_count: i32,
}

/// A `StructurePlacement` of the data pack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
	pub kind: PlacementKind,
	pub salt: i32,
	pub frequency: f32,
	pub reduction: FrequencyReduction,
	pub exclusion: Option<ExclusionZone>,
	pub locate_offset: (i32, i32, i32),
}

/// A `StructureSet`: a placement and the structures with their weights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StructureSetDef {
	pub name: &'static str,
	pub placement: Placement,
	pub structures: &'static [(&'static str, i32)],
}

/// `TerrainAdjustment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainAdaptation {
	None,
	Bury,
	BeardThin,
	BeardBox,
	Encapsulate,
}

/// `RuinedPortalPiece.VerticalPlacement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalPlacement {
	OnLandSurface,
	PartlyBuried,
	OnOceanFloor,
	InMountain,
	Underground,
	InNether,
}

/// `RuinedPortalStructure.Setup`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuinedPortalSetup {
	pub placement: PortalPlacement,
	pub air_pocket_probability: f32,
	pub mossiness: f32,
	pub overgrown: bool,
	pub vines: bool,
	pub can_be_cold: bool,
	pub replace_with_blackstone: bool,
	pub weight: f32,
}

/// The `start_height` of a jigsaw structure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StartHeight {
	Constant(VerticalAnchor),
	Uniform(UniformHeight),
}

impl StartHeight {
	/// `HeightProvider.sample`.
	pub fn sample(&self, random: &mut impl RandomSource, context: &GenerationContext) -> i32 {
		match self {
			Self::Constant(anchor) => anchor.resolve(context.min_y, context.height),
			Self::Uniform(height) => height.sample(random, context),
		}
	}
}

/// The parameters of a `JigsawStructure` that its start needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JigsawStructure {
	pub start_pool: &'static str,
	pub start_jigsaw_name: Option<&'static str>,
	pub size: i32,
	pub start_height: StartHeight,
	pub project_start_to_heightmap: Option<HeightmapType>,
	/// `max_distance_from_center`: horizontal and vertical.
	pub max_distance_from_center: (i32, i32),
	pub use_expansion_hack: bool,
	/// `dimension_padding`: bottom and top.
	pub dimension_padding: (i32, i32),
}

/// The type of a structure and its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StructureKind {
	BuriedTreasure,
	DesertPyramid,
	EndCity,
	Igloo,
	JungleTemple,
	Mansion,
	Mineshaft { mesa: bool },
	OceanMonument,
	OceanRuin { warm: bool, large_probability: f32, cluster_probability: f32 },
	Shipwreck { beached: bool },
	Stronghold,
	SwampHut,
	RuinedPortal(&'static [RuinedPortalSetup]),
	Jigsaw(JigsawStructure),
	NetherFortress,
	NetherFossil,
}

/// A `Structure` of the data pack. `step` is the index of its `GenerationStep.Decoration`. Two
/// structures are equal if they have the same name.
#[derive(Debug, Clone, Copy)]
pub struct StructureDef {
	pub name: &'static str,
	pub biomes: &'static [&'static str],
	pub step: u8,
	pub terrain_adaptation: TerrainAdaptation,
	pub kind: StructureKind,
}

impl StructureDef {
	/// True if this module builds the pieces of the structure, so that a start knows its box: the
	/// mineshafts, the temples, the swamp huts, the ocean monuments, the buried treasures, and the
	/// ruined portals (with the templates).
	pub fn pieces_box_known(&self) -> bool {
		matches!(
			self.kind,
			StructureKind::BuriedTreasure
				| StructureKind::DesertPyramid
				| StructureKind::JungleTemple
				| StructureKind::SwampHut
				| StructureKind::OceanMonument
				| StructureKind::Mineshaft { .. }
				| StructureKind::RuinedPortal(_)
		)
	}

	/// `Structure.adjustBoundingBox`: the box of the pieces, 12 blocks larger with a terrain
	/// adaptation.
	pub fn adjust_box(&self, pieces: BoundingBox) -> BoundingBox {
		if self.terrain_adaptation == TerrainAdaptation::None {
			pieces
		} else {
			pieces.inflated(12)
		}
	}
}

/// An element of a template pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolElement {
	/// `single_pool_element` or `legacy_single_pool_element`: one template.
	Single {
		location: &'static str,
		legacy: bool,
	},
	Empty,
}

/// A `StructureTemplatePool`: the elements and their weights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TemplatePoolDef {
	pub name: &'static str,
	pub elements: &'static [(PoolElement, i32)],
}

impl TemplatePoolDef {
	/// `getRandomTemplate`: each element is in the list `weight` times.
	pub fn random_template(&self, random: &mut impl RandomSource) -> PoolElement {
		let total: i32 = self.elements.iter().map(|(_, weight)| *weight).sum();
		if total <= 0 {
			return PoolElement::Empty;
		}
		let mut index = random.next_int_bounded(total);
		for (element, weight) in self.elements {
			if index < *weight {
				return *element;
			}
			index -= weight;
		}
		PoolElement::Empty
	}
}

/// The structure set with this name.
pub fn structure_set(name: &str) -> Option<&'static StructureSetDef> {
	STRUCTURE_SETS.iter().find(|s| s.name == name)
}

/// The structure with this name.
pub fn structure(name: &str) -> Option<&'static StructureDef> {
	STRUCTURES.iter().find(|s| s.name == name)
}

/// The start pool with this name.
pub fn start_pool(name: &str) -> Option<&'static TemplatePoolDef> {
	START_POOLS.iter().find(|p| p.name == name)
}

/// The terrain and the biomes of a dimension, as the structure starts read them.
pub trait StructureSource: Sync {
	/// The noise biome at a quart position (`BiomeSource.getNoiseBiome` with the climate of the
	/// world, not the biomes of a chunk).
	fn noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> &'static str;

	/// The noise biomes of a horizontal area of quarts at one quart Y, in the order X, then Z
	/// (X changes fastest). Generators with a volume path can make this faster.
	fn noise_biomes_area(&self, min_quart_x: i32, quart_y: i32, min_quart_z: i32, size_x: i32, size_z: i32) -> Vec<&'static str> {
		let mut out = Vec::with_capacity((size_x * size_z).max(0) as usize);
		for z in 0..size_z {
			for x in 0..size_x {
				out.push(self.noise_biome(min_quart_x + x, quart_y, min_quart_z + z));
			}
		}
		out
	}

	/// The biomes that the biome source can give (`BiomeSource.possibleBiomes`).
	fn possible_biomes(&self) -> &[&'static str];

	/// `NoiseBasedChunkGenerator.getBaseColumn`: the blocks of the noise fill (with the aquifers)
	/// of one column, from `level_min_y`. A Y outside the column is air.
	fn base_column(&self, x: i32, z: i32) -> NoiseColumn;

	/// `getBaseHeight`: the Y above the highest block of the noise fill that the heightmap accepts,
	/// or `level_min_y` if there is none.
	fn base_height(&self, x: i32, z: i32, kind: HeightmapType) -> i32 {
		self.base_column(x, z).height(kind).unwrap_or(self.level_min_y())
	}

	/// `getSeaLevel`.
	fn sea_level(&self) -> i32;

	/// The `WorldGenerationContext`: the minimum Y and the depth of the generator, clamped to the
	/// dimension.
	fn generation_context(&self) -> GenerationContext;

	/// The minimum Y of the dimension (the `LevelHeightAccessor` of the chunk).
	fn level_min_y(&self) -> i32;

	/// The height of the dimension.
	fn level_height(&self) -> i32;

	/// `getMaxY`: the highest Y of the dimension.
	fn level_max_y(&self) -> i32 {
		self.level_min_y() + self.level_height() - 1
	}
}

/// `NoiseColumn`: the blocks of one column from `min_y` up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NoiseColumn {
	pub min_y: i32,
	pub states: Vec<i32>,
}

impl NoiseColumn {
	/// `getBlock`: the block at a Y, or air outside the column.
	pub fn block(&self, y: i32) -> i32 {
		let index = y - self.min_y;
		if index < 0 {
			return sandstone::protocol::game::world::block_states::AIR;
		}
		self.states.get(index as usize).copied().unwrap_or(sandstone::protocol::game::world::block_states::AIR)
	}

	/// The Y above the highest block that the heightmap accepts, if there is one.
	pub fn height(&self, kind: HeightmapType) -> Option<i32> {
		let index = heightmap_index(kind);
		let rules = super::reference::HeightmapRules::vanilla();
		(0..self.states.len()).rev().find(|&i| rules.flags(self.states[i])[index]).map(|i| self.min_y + i as i32 + 1)
	}
}

/// The index in `HeightmapRules::flags` of the rule of a heightmap: `WORLD_SURFACE_WG` takes the
/// rule of `WORLD_SURFACE` (not air), and `OCEAN_FLOOR_WG` the rule of `OCEAN_FLOOR`.
pub fn heightmap_index(kind: HeightmapType) -> usize {
	match kind {
		HeightmapType::WorldSurfaceWg | HeightmapType::WorldSurface => 0,
		HeightmapType::OceanFloorWg | HeightmapType::OceanFloor => 1,
		HeightmapType::MotionBlocking => 2,
		HeightmapType::MotionBlockingNoLeaves => 3,
	}
}

/// The result of one try of a structure in a chunk (`Structure.generate`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryResult {
	/// `findGenerationPoint` gave no stub.
	None,
	/// The stub position is not in a valid biome.
	Biome((i32, i32, i32)),
	/// The stub gave no pieces.
	Empty((i32, i32, i32)),
	/// A valid start at the stub position. The box of the pieces is known only for the structures
	/// that this module builds.
	Valid((i32, i32, i32), Option<BoundingBox>),
	/// The start needs a structure template that is not available.
	NoTemplate(&'static str),
	/// The structure type is not ported (the nether structures).
	Unsupported,
}

/// One try of a structure in a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructureTry {
	pub structure: &'static str,
	pub result: TryResult,
}

/// A valid structure start in a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructureStart {
	pub structure: &'static StructureDef,
	pub chunk: ChunkPos,
	/// The stub position.
	pub position: (i32, i32, i32),
	/// The box of the pieces (`calculateBoundingBox`), if it is known.
	pub pieces_box: Option<BoundingBox>,
}

impl StructureStart {
	/// `StructureStart.getBoundingBox`: the box of the pieces after `adjustBoundingBox`.
	pub fn bounding_box(&self) -> Option<BoundingBox> {
		self.pieces_box.map(|b| self.structure.adjust_box(b))
	}
}

impl PartialEq for StructureDef {
	fn eq(&self, other: &Self) -> bool {
		self.name == other.name
	}
}

impl Eq for StructureDef {}

/// The number of chunks with starts that a `StructureState` keeps.
pub const START_CACHE_CHUNKS: usize = 4096;

/// `ChunkGeneratorStructureState` of one dimension: the world seed, the structure sets of the
/// dimension, and the ring positions of the concentric rings placements.
pub struct StructureState {
	seed: i64,
	/// The structure sets with a structure in a possible biome (`possibleStructureSets`).
	sets: Vec<&'static StructureSetDef>,
	/// The chunks of each concentric rings set with a placeable structure, made at the first use.
	rings: OnceLock<HashMap<&'static str, RingPositions>>,
	templates: Option<Arc<StructureTemplates>>,
	/// The starts of the last chunks.
	cache: Mutex<StartCache>,
}

/// The ring positions of one set, in the vanilla order and as a set.
#[derive(Debug, Clone, Default)]
pub struct RingPositions {
	pub order: Vec<ChunkPos>,
	pub set: HashSet<ChunkPos>,
}

#[derive(Default)]
struct StartCache {
	chunks: HashMap<ChunkPos, Arc<[StructureStart]>>,
	order: VecDeque<ChunkPos>,
}

impl StructureState {
	/// The structure state of a dimension with these possible biomes (`createForNormal`, with the
	/// world seed as the seed of the concentric rings). `templates` are the structure templates
	/// of the vanilla server jar. Without them, the jigsaw structures and the ruined portals do
	/// not start.
	pub fn new(seed: i64, possible_biomes: &[&'static str], templates: Option<Arc<StructureTemplates>>) -> Self {
		let possible: HashSet<&str> = possible_biomes.iter().copied().collect();
		let sets = STRUCTURE_SETS
			.iter()
			.filter(|set| set.structures.iter().filter_map(|(name, _)| structure(name)).any(|s| s.biomes.iter().any(|b| possible.contains(b))))
			.collect();
		Self {
			seed,
			sets,
			rings: OnceLock::new(),
			templates,
			cache: Mutex::new(StartCache::default()),
		}
	}

	pub fn seed(&self) -> i64 {
		self.seed
	}

	/// The structure sets of the dimension.
	pub fn sets(&self) -> &[&'static StructureSetDef] {
		&self.sets
	}

	pub fn templates(&self) -> Option<&StructureTemplates> {
		self.templates.as_deref()
	}

	/// The ring positions of each concentric rings set of the dimension (`generatePositions`).
	pub fn ring_positions(&self, source: &dyn StructureSource) -> &HashMap<&'static str, RingPositions> {
		self.rings.get_or_init(|| {
			let possible: HashSet<&str> = source.possible_biomes().iter().copied().collect();
			let mut rings = HashMap::new();
			for set in &self.sets {
				let PlacementKind::ConcentricRings {
					distance,
					spread,
					count,
					preferred_biomes,
				} = set.placement.kind
				else {
					continue;
				};
				let placeable = set.structures.iter().filter_map(|(name, _)| structure(name)).any(|s| s.biomes.iter().any(|b| possible.contains(b)));
				if placeable {
					let order = placement::ring_positions(source, self.seed, distance, spread, count, preferred_biomes);
					let set_of = order.iter().copied().collect();
					rings.insert(
						set.name,
						RingPositions {
							order,
							set: set_of,
						},
					);
				}
			}
			rings
		})
	}

	/// `StructurePlacement.isStructureChunk` of a set at a chunk.
	pub fn is_structure_chunk(&self, source: &dyn StructureSource, set: &StructureSetDef, chunk_x: i32, chunk_z: i32) -> bool {
		placement::is_structure_chunk(self, source, set, chunk_x, chunk_z)
	}

	/// The tries of `createStructures` in a new chunk: for each set with a placement in the chunk,
	/// its structures in the order of the weighted selection, until one gives a valid start.
	pub fn tries(&self, source: &dyn StructureSource, pos: ChunkPos) -> Vec<StructureTry> {
		let mut tries = Vec::new();
		for set in &self.sets {
			if !self.is_structure_chunk(source, set, pos.x, pos.z) {
				continue;
			}
			if let [(name, _)] = set.structures {
				if let Some(def) = structure(name) {
					tries.push(StructureTry {
						structure: def.name,
						result: start::try_structure(self, source, def, pos),
					});
				}
				continue;
			}
			let mut options: Vec<(&'static str, i32)> = set.structures.to_vec();
			let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
			random.set_large_feature_seed(self.seed, pos.x, pos.z);
			let mut total: i32 = options.iter().map(|(_, w)| *w).sum();
			while !options.is_empty() && total > 0 {
				let mut choice = random.next_int_bounded(total);
				let mut index = 0;
				for (_, weight) in &options {
					choice -= weight;
					if choice < 0 {
						break;
					}
					index += 1;
				}
				let index = index.min(options.len() - 1);
				let (name, weight) = options[index];
				let result = structure(name).map_or(TryResult::Unsupported, |def| start::try_structure(self, source, def, pos));
				tries.push(StructureTry {
					structure: name,
					result,
				});
				if matches!(result, TryResult::Valid(..)) {
					break;
				}
				options.remove(index);
				total -= weight;
			}
		}
		tries
	}

	/// The structure starts of a chunk (`createStructures`). The state keeps the starts of the
	/// last `START_CACHE_CHUNKS` chunks.
	pub fn starts(&self, source: &dyn StructureSource, pos: ChunkPos) -> Arc<[StructureStart]> {
		if let Some(starts) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).chunks.get(&pos) {
			return starts.clone();
		}
		let starts: Arc<[StructureStart]> = self
			.tries(source, pos)
			.into_iter()
			.filter_map(|t| match t.result {
				TryResult::Valid(position, pieces_box) => structure(t.structure).map(|def| StructureStart {
					structure: def,
					chunk: pos,
					position,
					pieces_box,
				}),
				_ => None,
			})
			.collect();
		let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
		if !cache.chunks.contains_key(&pos) {
			if cache.order.len() >= START_CACHE_CHUNKS
				&& let Some(old) = cache.order.pop_front()
			{
				cache.chunks.remove(&old);
			}
			cache.order.push_back(pos);
			cache.chunks.insert(pos, starts.clone());
		}
		starts
	}

	/// `createReferences`: for each structure, the chunks within `REFERENCE_RADIUS` that have a
	/// start of it whose box (after `adjustBoundingBox`) covers this chunk in X and Z. A start
	/// without a known box gives no reference.
	pub fn references(&self, source: &dyn StructureSource, pos: ChunkPos) -> BTreeMap<&'static str, Vec<ChunkPos>> {
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		let mut out: BTreeMap<&'static str, Vec<ChunkPos>> = BTreeMap::new();
		for x in pos.x - REFERENCE_RADIUS..=pos.x + REFERENCE_RADIUS {
			for z in pos.z - REFERENCE_RADIUS..=pos.z + REFERENCE_RADIUS {
				for start in self.starts(source, ChunkPos::new(x, z)).iter() {
					if start.bounding_box().is_some_and(|b| b.intersects_xz(min_x, min_z, min_x + 15, min_z + 15)) {
						out.entry(start.structure.name).or_default().push(start.chunk);
					}
				}
			}
		}
		out
	}
}

#[cfg(test)]
mod tests;
