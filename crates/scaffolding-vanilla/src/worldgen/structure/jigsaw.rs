//! The jigsaw structures of vanilla 26.3: the template pools and their elements,
//! `JigsawPlacement.addPieces` (the placer with the free space of each piece, the placement
//! priorities, and the expansion hack), the pool aliases, `PoolElementStructurePiece`, and the
//! jigsaw junctions of the beardifier.

use super::piece::{PieceBase, PieceOps};
use super::pools::{POOL_ALIASES, POOLS};
use super::processor::{IGNORE_STRUCTURE_AND_AIR, IGNORE_STRUCTURE_BLOCK, PlaceSettings, Processor, place_in_world};
use super::template::{JigsawBlock, StructureTemplate, StructureTemplates};
use super::{BoundingBox, Mirror, Rotation, template_box, transform};
use crate::worldgen::feature::{HeightmapType, Region};
use crate::worldgen::random::{LegacyRandom, RandomSource};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, OnceLock};

/// `StructureTemplatePool.Projection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
	Rigid,
	TerrainMatching,
}

/// `GravityProcessor(WORLD_SURFACE_WG, -1)` of the terrain matching projection.
static TERRAIN_MATCHING: Processor = Processor::Gravity {
	heightmap: HeightmapType::WorldSurfaceWg,
	offset: -1,
};

/// A `StructurePoolElement`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Element {
	Empty,
	/// `single_pool_element` or `legacy_single_pool_element`. `waterlogging` overrides the liquid
	/// settings of the structure.
	Single {
		location: &'static str,
		processors: &'static [Processor],
		projection: Projection,
		legacy: bool,
		waterlogging: Option<bool>,
	},
	/// `feature_pool_element`: a placed feature.
	Feature {
		feature: &'static str,
		projection: Projection,
	},
	/// `list_pool_element`.
	List {
		elements: &'static [Element],
		projection: Projection,
	},
}

/// A `StructureTemplatePool`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pool {
	pub name: &'static str,
	pub fallback: &'static str,
	pub elements: &'static [(Element, i32)],
}

/// A `PoolAliasBinding`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alias {
	Direct(&'static str, &'static str),
	Random(&'static str, &'static [(&'static str, i32)]),
	RandomGroup(&'static [(&'static [Alias], i32)]),
}

/// The pool with this name.
pub fn pool(name: &str) -> Option<&'static Pool> {
	static INDEX: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
	let index = INDEX.get_or_init(|| POOLS.iter().enumerate().map(|(i, p)| (p.name, i)).collect());
	index.get(name).map(|i| &POOLS[*i])
}

/// The jigsaw structures that ignore the waterlogging (`liquid_settings`).
const IGNORE_WATERLOGGING: [&str; 1] = ["minecraft:trial_chambers"];

/// True if the structure applies the waterlogging to its pieces.
pub fn structure_waterlogging(structure: &str) -> bool {
	!IGNORE_WATERLOGGING.contains(&structure)
}

/// The weighted choice of `WeightedList.getRandom`.
fn weighted<T: Copy>(items: &[(T, i32)], random: &mut impl RandomSource) -> Option<T> {
	let total: i32 = items.iter().map(|(_, w)| *w).sum();
	if total <= 0 {
		return None;
	}
	let mut choice = random.next_int_bounded(total);
	for (item, weight) in items {
		if choice < *weight {
			return Some(*item);
		}
		choice -= weight;
	}
	None
}

/// `PoolAliasLookup.create`: the aliases of a structure at its start position.
pub fn alias_lookup(structure: &str, start: (i32, i32, i32), seed: i64) -> HashMap<&'static str, &'static str> {
	let mut out = HashMap::new();
	let Some((_, bindings)) = POOL_ALIASES.iter().find(|(name, _)| *name == structure) else {
		return out;
	};
	let mut random = LegacyRandom::new(seed).fork_positional().at(start.0, start.1, start.2);
	fn resolve(binding: &Alias, random: &mut impl RandomSource, out: &mut HashMap<&'static str, &'static str>) {
		match binding {
			Alias::Direct(alias, target) => {
				out.entry(alias).or_insert(target);
			}
			Alias::Random(alias, targets) => {
				if let Some(target) = weighted(targets, random) {
					out.entry(alias).or_insert(target);
				}
			}
			Alias::RandomGroup(groups) => {
				if let Some(group) = weighted(groups, random) {
					for b in group {
						resolve(b, random, out);
					}
				}
			}
		}
	}
	for binding in bindings.iter() {
		resolve(binding, &mut random, &mut out);
	}
	out
}

/// `Util.shuffle`.
pub fn shuffle<T>(list: &mut [T], random: &mut impl RandomSource) {
	for i in (2..=list.len()).rev() {
		let swap = random.next_int_bounded(i as i32) as usize;
		list.swap(i - 1, swap);
	}
}

impl Pool {
	/// The elements, each `weight` times (`templates`).
	fn templates(&self) -> Vec<Element> {
		self.elements.iter().flat_map(|(e, w)| std::iter::repeat_n(*e, (*w).max(0) as usize)).collect()
	}

	/// `size`.
	pub fn size(&self) -> usize {
		self.elements.iter().map(|(_, w)| (*w).max(0) as usize).sum()
	}

	/// `getRandomTemplate`.
	pub fn random_template(&self, random: &mut impl RandomSource) -> Element {
		let templates = self.templates();
		if templates.is_empty() {
			return Element::Empty;
		}
		templates[random.next_int_bounded(templates.len() as i32) as usize]
	}

	/// `getShuffledTemplates`.
	fn shuffled(&self, random: &mut impl RandomSource) -> Vec<Element> {
		let mut templates = self.templates();
		shuffle(&mut templates, random);
		templates
	}
}

/// A jigsaw block of an element, in the world (`JigsawBlockInfo` after the rotation).
#[derive(Debug, Clone)]
pub struct Jigsaw {
	pub pos: (i32, i32, i32),
	pub front: &'static str,
	pub top: &'static str,
	pub block: JigsawBlock,
}

/// The step of a direction name.
fn step(direction: &str) -> (i32, i32, i32) {
	match direction {
		"north" => (0, 0, -1),
		"south" => (0, 0, 1),
		"west" => (-1, 0, 0),
		"east" => (1, 0, 0),
		"up" => (0, 1, 0),
		_ => (0, -1, 0),
	}
}

fn opposite(direction: &str) -> &'static str {
	match direction {
		"north" => "south",
		"south" => "north",
		"west" => "east",
		"east" => "west",
		"up" => "down",
		_ => "up",
	}
}

fn static_direction(direction: &str) -> &'static str {
	opposite(opposite(direction))
}

/// The name of the jigsaw of a feature element: null in vanilla, so it matches each target of a
/// source jigsaw.
const NULL_NAME: &str = "<null>";

/// `JigsawBlock.canAttach`.
fn can_attach(source: &Jigsaw, target: &Jigsaw) -> bool {
	source.front == opposite(target.front) && (source.block.rollable || source.top == target.top) && (target.block.name == NULL_NAME || source.block.target == target.block.name)
}

/// The templates that the jigsaw code reads.
pub struct Templates<'a>(pub &'a StructureTemplates);

impl Templates<'_> {
	/// The template of a location. A template that the jar does not have is empty, as
	/// `StructureTemplateManager.getOrCreate` makes it (an ancient city pool names one).
	fn get(&self, location: &str) -> Result<Arc<StructureTemplate>, String> {
		static EMPTY: OnceLock<Arc<StructureTemplate>> = OnceLock::new();
		Ok(self.0.get(location).unwrap_or_else(|| {
			EMPTY
				.get_or_init(|| {
					Arc::new(StructureTemplate {
						size: (0, 0, 0),
						blocks: Vec::new(),
						palettes: 0,
						jigsaws: Vec::new(),
						palette_jigsaws: Vec::new(),
						entities: Vec::new(),
					})
				})
				.clone()
		}))
	}
}

impl Element {
	pub fn projection(&self) -> Projection {
		match self {
			Self::Empty => Projection::TerrainMatching,
			Self::Single {
				projection,
				..
			}
			| Self::Feature {
				projection,
				..
			}
			| Self::List {
				projection,
				..
			} => *projection,
		}
	}

	/// `getBoundingBox`, or `None` for the empty element.
	pub fn bounding_box(&self, templates: &Templates, pos: (i32, i32, i32), rotation: Rotation) -> Result<Option<BoundingBox>, String> {
		Ok(match self {
			Self::Empty => None,
			Self::Single {
				location,
				..
			} => {
				let t = templates.get(location)?;
				Some(template_box(pos, rotation, (0, 0, 0), Mirror::None, t.size))
			}
			Self::Feature {
				..
			} => Some(BoundingBox::of_block(pos.0, pos.1, pos.2)),
			Self::List {
				elements,
				..
			} => {
				let mut out: Option<BoundingBox> = None;
				for e in elements.iter().filter(|e| **e != Self::Empty) {
					if let Some(b) = e.bounding_box(templates, pos, rotation)? {
						match &mut out {
							Some(o) => o.encapsulate(&b),
							None => out = Some(b),
						}
					}
				}
				out
			}
		})
	}

	/// `getJigsaws` (before the shuffle): the jigsaw blocks of the palette of the position.
	fn jigsaws(&self, templates: &Templates, pos: (i32, i32, i32), rotation: Rotation) -> Result<Vec<Jigsaw>, String> {
		match self {
			Self::Empty => Ok(Vec::new()),
			Self::Single {
				location,
				..
			} => {
				let t = templates.get(location)?;
				if t.palette_jigsaws.is_empty() {
					return Ok(Vec::new());
				}
				let index = PlaceSettings::random(pos).next_int_bounded(t.palette_jigsaws.len() as i32) as usize;
				Ok(t.palette_jigsaws[index]
					.iter()
					.map(|j| {
						let p = transform(j.pos, Mirror::None, rotation, (0, 0, 0));
						let (front, top) = j.orientation.split_once('_').unwrap_or(("north", "up"));
						Jigsaw {
							pos: (p.0 + pos.0, p.1 + pos.1, p.2 + pos.2),
							front: static_direction(super::blockstate::rotate_direction(front, rotation)),
							top: static_direction(super::blockstate::rotate_direction(top, rotation)),
							block: j.clone(),
						}
					})
					.collect())
			}
			Self::Feature {
				..
			} => Ok(vec![Jigsaw {
				pos,
				front: "down",
				top: "south",
				block: JigsawBlock {
					pos: (0, 0, 0),
					name: NULL_NAME.to_string(),
					target: "minecraft:empty".to_string(),
					pool: "minecraft:empty".to_string(),
					final_state: "minecraft:air".to_string(),
					rollable: true,
					placement_priority: 0,
					selection_priority: 0,
					orientation: "down_south".to_string(),
				},
			}]),
			Self::List {
				elements,
				..
			} => elements.first().map_or(Ok(Vec::new()), |e| e.jigsaws(templates, pos, rotation)),
		}
	}

	/// `getShuffledJigsawBlocks`: shuffled, then by selection priority (a stable sort).
	fn shuffled_jigsaws(&self, templates: &Templates, pos: (i32, i32, i32), rotation: Rotation, random: &mut impl RandomSource) -> Result<Vec<Jigsaw>, String> {
		let mut jigsaws = self.jigsaws(templates, pos, rotation)?;
		match self {
			Self::Single {
				..
			} => {
				shuffle(&mut jigsaws, random);
				jigsaws.sort_by_key(|j| std::cmp::Reverse(j.block.selection_priority));
			}
			Self::List {
				elements,
				..
			} => {
				if let Some(first) = elements.first() {
					return first.shuffled_jigsaws(templates, pos, rotation, random);
				}
			}
			_ => {}
		}
		Ok(jigsaws)
	}

	/// `place`: the template (or the feature) of the element in the chunk box.
	#[allow(clippy::too_many_arguments)]
	fn place(
		&self,
		region: &mut Region,
		templates: &Templates,
		pos: (i32, i32, i32),
		reference: (i32, i32, i32),
		rotation: Rotation,
		chunk_box: &BoundingBox,
		random: &mut crate::worldgen::random::WorldgenRandom,
		waterlogging: bool,
	) -> bool {
		match self {
			Self::Empty => true,
			Self::Single {
				location,
				processors,
				projection,
				legacy,
				waterlogging: own,
			} => {
				let Ok(template) = templates.get(location) else { return false };
				let mut list = Vec::with_capacity(processors.len() + 3);
				if !legacy {
					list.push(IGNORE_STRUCTURE_BLOCK);
				}
				list.push(Processor::JigsawReplacement);
				list.extend(processors.iter().copied());
				if *projection == Projection::TerrainMatching {
					list.push(TERRAIN_MATCHING);
				}
				if *legacy {
					list.push(IGNORE_STRUCTURE_AND_AIR);
				}
				let settings = PlaceSettings {
					rotation,
					bounding_box: Some(*chunk_box),
					processors: list,
					waterlogging: own.unwrap_or(waterlogging),
					known_shape: true,
					..PlaceSettings::default()
				};
				place_in_world(region, &template, pos, reference, &settings, random)
			}
			Self::Feature {
				feature,
				..
			} => {
				let Some(placed) = crate::worldgen::feature::overworld::overworld_placed_features().iter().find(|f| f.key == *feature) else {
					return false;
				};
				crate::worldgen::feature::placement::place_nested(placed, region, random, pos)
			}
			Self::List {
				elements,
				..
			} => {
				for e in elements.iter() {
					if !e.place(region, templates, pos, reference, rotation, chunk_box, random, waterlogging) {
						return false;
					}
				}
				true
			}
		}
	}
}

/// `JigsawJunction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Junction {
	pub source_x: i32,
	pub source_ground_y: i32,
	pub source_z: i32,
	pub delta_y: i32,
	pub dest_projection: Projection,
}

/// `PoolElementStructurePiece`.
#[derive(Clone)]
pub struct JigsawPiece {
	pub base: PieceBase,
	pub element: Element,
	pub position: (i32, i32, i32),
	pub ground_level_delta: i32,
	pub rotation: Rotation,
	pub junctions: Vec<Junction>,
	pub waterlogging: bool,
	pub templates: Arc<StructureTemplates>,
}

impl std::fmt::Debug for JigsawPiece {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("JigsawPiece")
			.field("element", &self.element)
			.field("position", &self.position)
			.field("rotation", &self.rotation)
			.finish()
	}
}

impl PartialEq for JigsawPiece {
	fn eq(&self, other: &Self) -> bool {
		self.element == other.element && self.position == other.position && self.rotation == other.rotation && self.base == other.base
	}
}

impl Eq for JigsawPiece {}

impl PieceOps for JigsawPiece {
	fn base(&self) -> &PieceBase {
		&self.base
	}
}

impl JigsawPiece {
	/// `move`.
	fn moved(&mut self, dx: i32, dy: i32, dz: i32) {
		self.base.bounding_box = self.base.bounding_box.moved(dx, dy, dz);
		self.position = (self.position.0 + dx, self.position.1 + dy, self.position.2 + dz);
	}

	/// `postProcess`.
	pub fn post_process(&mut self, region: &mut Region, random: &mut crate::worldgen::random::WorldgenRandom, chunk_box: &BoundingBox, reference: (i32, i32, i32)) {
		let templates = Templates(&self.templates);
		self.element.place(region, &templates, self.position, reference, self.rotation, chunk_box, random, self.waterlogging);
	}
}

/// The free space of the children of a piece: a box minus the boxes of the placed children.
#[derive(Debug, Clone)]
struct Free {
	outer: BoundingBox,
	holes: Vec<BoundingBox>,
}

impl Free {
	/// `!joinIsNotEmpty(free, deflated child, ONLY_SECOND)`: the child is in the free space.
	fn contains(&self, b: &BoundingBox) -> bool {
		let o = &self.outer;
		b.min_x >= o.min_x && b.max_x <= o.max_x && b.min_y >= o.min_y && b.max_y <= o.max_y && b.min_z >= o.min_z && b.max_z <= o.max_z && !self.holes.iter().any(|h| h.intersects(b))
	}
}

/// The parameters of `JigsawPlacement.addPieces` that the children need.
pub struct JigsawContext<'a> {
	pub templates: &'a Arc<StructureTemplates>,
	pub aliases: HashMap<&'static str, &'static str>,
	pub max_depth: i32,
	pub expansion_hack: bool,
	pub waterlogging: bool,
	/// `getFirstFreeHeight(x, z, WORLD_SURFACE_WG)` of the generator.
	pub base_height: &'a dyn Fn(i32, i32) -> i32,
}

impl JigsawContext<'_> {
	fn lookup<'s>(&self, name: &'s str) -> &'s str {
		self.aliases.get(name).copied().unwrap_or(name)
	}
}

/// The center piece of a jigsaw start: the element and its piece, before the children.
pub fn center_piece(element: Element, templates: &Arc<StructureTemplates>, position: (i32, i32, i32), rotation: Rotation, waterlogging: bool) -> Result<Option<JigsawPiece>, String> {
	let t = Templates(templates);
	let Some(b) = element.bounding_box(&t, position, rotation)? else { return Ok(None) };
	Ok(Some(JigsawPiece {
		base: PieceBase::new(0, b, Some(super::Direction::North)),
		element,
		position,
		ground_level_delta: 1,
		rotation,
		junctions: Vec::new(),
		waterlogging,
		templates: templates.clone(),
	}))
}

/// `getRandomNamedJigsaw`: the position of the first jigsaw with this name after the shuffle.
pub fn random_named_jigsaw(
	element: Element,
	templates: &Arc<StructureTemplates>,
	name: &str,
	position: (i32, i32, i32),
	rotation: Rotation,
	random: &mut impl RandomSource,
) -> Result<Option<(i32, i32, i32)>, String> {
	let t = Templates(templates);
	Ok(element.shuffled_jigsaws(&t, position, rotation, random)?.into_iter().find(|j| j.block.name == name).map(|j| j.pos))
}

/// Move the center piece by `dy` (`centerPiece.move`).
pub fn move_piece(piece: &mut JigsawPiece, dy: i32) {
	piece.moved(0, dy, 0);
}

/// `SequencedPriorityIterator`: the highest priority first, in the order of insertion.
#[derive(Default)]
struct PriorityQueue {
	queues: Vec<(i32, VecDeque<(usize, usize, i32)>)>,
}

impl PriorityQueue {
	fn add(&mut self, item: (usize, usize, i32), priority: i32) {
		match self.queues.iter_mut().find(|(p, _)| *p == priority) {
			Some((_, q)) => q.push_back(item),
			None => self.queues.push((priority, VecDeque::from([item]))),
		}
	}

	fn next(&mut self) -> Option<(usize, usize, i32)> {
		let (_, queue) = self.queues.iter_mut().filter(|(_, q)| !q.is_empty()).max_by_key(|(p, _)| *p)?;
		queue.pop_front()
	}
}

/// The children of a jigsaw start (`JigsawPlacement.addPieces` after the center piece). The
/// result has the center piece first. The error is the first missing template.
#[allow(clippy::too_many_arguments)]
pub fn add_pieces(ctx: &JigsawContext, center: JigsawPiece, root: BoundingBox, random: &mut impl RandomSource) -> Result<Vec<JigsawPiece>, String> {
	let mut pieces = vec![center];
	if ctx.max_depth <= 0 {
		return Ok(pieces);
	}
	let mut frees = vec![Free {
		outer: root,
		holes: vec![pieces[0].base.bounding_box],
	}];
	let mut queue = PriorityQueue::default();
	try_placing_children(ctx, &mut pieces, &mut frees, &mut queue, 0, 0, 0, random)?;
	while let Some((piece, free, depth)) = queue.next() {
		try_placing_children(ctx, &mut pieces, &mut frees, &mut queue, piece, free, depth, random)?;
	}
	Ok(pieces)
}

/// The largest Y span of the elements of a pool (`getMaxSize`), with the empty elements left out.
fn max_size(ctx: &JigsawContext, pool: &Pool) -> Result<i32, String> {
	let t = Templates(ctx.templates);
	let mut max = 0;
	for (e, _) in pool.elements.iter().filter(|(e, w)| *e != Element::Empty && *w > 0) {
		if let Some(b) = e.bounding_box(&t, (0, 0, 0), Rotation::None)? {
			max = max.max(b.y_span());
		}
	}
	Ok(max)
}

/// `Placer.tryPlacingChildren`.
#[allow(clippy::too_many_arguments)]
fn try_placing_children(
	ctx: &JigsawContext,
	pieces: &mut Vec<JigsawPiece>,
	frees: &mut Vec<Free>,
	queue: &mut PriorityQueue,
	source_index: usize,
	context_free: usize,
	depth: i32,
	random: &mut impl RandomSource,
) -> Result<(), String> {
	let t = Templates(ctx.templates);
	let source = pieces[source_index].clone();
	let source_rigid = source.element.projection() == Projection::Rigid;
	let source_box = source.base.bounding_box;
	let source_box_y = source_box.min_y;
	let mut source_free: Option<usize> = None;
	'jigsaws: for source_jigsaw in source.element.shuffled_jigsaws(&t, source.position, source.rotation, random)? {
		let (sx, sy, sz) = step(source_jigsaw.front);
		let target_jigsaw_pos = (source_jigsaw.pos.0 + sx, source_jigsaw.pos.1 + sy, source_jigsaw.pos.2 + sz);
		let source_local_y = source_jigsaw.pos.1 - source_box_y;
		let mut base_height = i32::MIN;
		let pool_name = ctx.lookup(&source_jigsaw.block.pool);
		let Some(target_pool) = pool(pool_name) else { continue };
		if target_pool.size() == 0 && target_pool.name != "minecraft:empty" {
			continue;
		}
		let Some(fallback) = pool(target_pool.fallback) else { continue };
		if fallback.size() == 0 && fallback.name != "minecraft:empty" {
			continue;
		}
		let inside = source_box.is_inside(target_jigsaw_pos.0, target_jigsaw_pos.1, target_jigsaw_pos.2);
		let children_free = if inside {
			*source_free.get_or_insert_with(|| {
				frees.push(Free {
					outer: source_box,
					holes: Vec::new(),
				});
				frees.len() - 1
			})
		} else {
			context_free
		};
		let mut targets = Vec::new();
		if depth != ctx.max_depth {
			targets.extend(target_pool.shuffled(random));
		}
		targets.extend(fallback.shuffled(random));
		let placement_priority = source_jigsaw.block.placement_priority;
		for target in targets {
			if target == Element::Empty {
				break;
			}
			let mut rotations = Rotation::ALL;
			shuffle(&mut rotations, random);
			for rotation in rotations {
				let target_jigsaws = target.shuffled_jigsaws(&t, (0, 0, 0), rotation, random)?;
				let Some(hack_box) = target.bounding_box(&t, (0, 0, 0), rotation)? else { continue };
				let expand_to = if ctx.expansion_hack && hack_box.y_span() <= 16 {
					let mut max = 0;
					for j in &target_jigsaws {
						let (dx, dy, dz) = step(j.front);
						if !hack_box.is_inside(j.pos.0 + dx, j.pos.1 + dy, j.pos.2 + dz) {
							continue;
						}
						let child = pool(ctx.lookup(&j.block.pool));
						let size = match child {
							Some(p) => max_size(ctx, p)?,
							None => 0,
						};
						let fallback_size = match child.and_then(|p| pool(p.fallback)) {
							Some(p) => max_size(ctx, p)?,
							None => 0,
						};
						max = max.max(size.max(fallback_size));
					}
					max
				} else {
					0
				};
				for target_jigsaw in &target_jigsaws {
					if !can_attach(&source_jigsaw, target_jigsaw) {
						continue;
					}
					let local = target_jigsaw.pos;
					let raw_pos = (target_jigsaw_pos.0 - local.0, target_jigsaw_pos.1 - local.1, target_jigsaw_pos.2 - local.2);
					let Some(raw_box) = target.bounding_box(&t, raw_pos, rotation)? else { continue };
					let raw_y = raw_box.min_y;
					let target_rigid = target.projection() == Projection::Rigid;
					let target_local_y = local.1;
					let delta_y = source_local_y - target_local_y + step(source_jigsaw.front).1;
					let target_box_y = if source_rigid && target_rigid {
						source_box_y + delta_y
					} else {
						if base_height == i32::MIN {
							base_height = (ctx.base_height)(source_jigsaw.pos.0, source_jigsaw.pos.2);
						}
						base_height - target_local_y
					};
					let y_offset = target_box_y - raw_y;
					let mut target_box = raw_box.moved(0, y_offset, 0);
					let target_pos = (raw_pos.0, raw_pos.1 + y_offset, raw_pos.2);
					if expand_to > 0 {
						let new_size = (expand_to + 1).max(target_box.max_y - target_box.min_y);
						target_box.encapsulate(&BoundingBox::of_block(target_box.min_x, target_box.min_y + new_size, target_box.min_z));
					}
					if !frees[children_free].contains(&target_box) {
						continue;
					}
					frees[children_free].holes.push(target_box);
					let source_ground = source.ground_level_delta;
					let target_ground = if target_rigid {
						source_ground - delta_y
					} else {
						1
					};
					let junction_y = if source_rigid {
						source_box_y + source_local_y
					} else if target_rigid {
						target_box_y + target_local_y
					} else {
						if base_height == i32::MIN {
							base_height = (ctx.base_height)(source_jigsaw.pos.0, source_jigsaw.pos.2);
						}
						base_height + delta_y / 2
					};
					pieces[source_index].junctions.push(Junction {
						source_x: target_jigsaw_pos.0,
						source_ground_y: junction_y - source_local_y + source_ground,
						source_z: target_jigsaw_pos.2,
						delta_y,
						dest_projection: target.projection(),
					});
					let child = JigsawPiece {
						base: PieceBase::new(0, target_box, Some(super::Direction::North)),
						element: target,
						position: target_pos,
						ground_level_delta: target_ground,
						rotation,
						junctions: vec![Junction {
							source_x: source_jigsaw.pos.0,
							source_ground_y: junction_y - target_local_y + target_ground,
							source_z: source_jigsaw.pos.2,
							delta_y: -delta_y,
							dest_projection: source.element.projection(),
						}],
						waterlogging: ctx.waterlogging,
						templates: ctx.templates.clone(),
					};
					pieces.push(child);
					if depth < ctx.max_depth {
						queue.add((pieces.len() - 1, children_free, depth + 1), placement_priority);
					}
					continue 'jigsaws;
				}
			}
		}
	}
	Ok(())
}
