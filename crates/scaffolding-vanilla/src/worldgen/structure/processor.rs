//! `StructureTemplate.placeInWorld` of vanilla 26.3 with `StructurePlaceSettings` and the
//! structure processors (`StructureProcessor`): the rule processor and its tests, block rot,
//! block ignore, gravity, the jigsaw replacement, protected blocks, capped, and the processors of
//! the ruined portals.

use super::blockstate::{mirror_state, rotate_state};
use super::piece::st;
use super::template::{BlockInfo, StructureTemplate};
use super::{BoundingBox, Mirror, Rotation, transform};
use crate::worldgen::feature::predicate::BlockSet;
use crate::worldgen::feature::{HeightmapType, Region};
use crate::worldgen::random::{LegacyRandom, RandomSource, position_seed};
use sandstone::protocol::game::world::block_states::{LAVA, WATER};
use scaffolding_core::instance::block::{block_index, block_name, parse_state, property, with_property};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

/// True if the state is in the block tag. The tags are resolved once.
pub fn in_tag(tag: &'static str, state: i32) -> bool {
	static CACHE: OnceLock<RwLock<HashMap<&'static str, BlockSet>>> = OnceLock::new();
	let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
	if let Some(set) = cache.read().unwrap_or_else(|e| e.into_inner()).get(tag) {
		return set.contains(state);
	}
	let set = BlockSet::tag(tag);
	let result = set.contains(state);
	cache.write().unwrap_or_else(|e| e.into_inner()).insert(tag, set);
	result
}

/// True if the two states are of the same block.
fn same_block(a: i32, b: i32) -> bool {
	block_index(a).is_some() && block_index(a) == block_index(b)
}

/// The state of a state string of the data, or air.
fn state_of(text: &'static str) -> i32 {
	st(text)
}

/// A `RuleTest`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RuleTest {
	AlwaysTrue,
	/// `block_match`.
	Block(&'static str),
	/// `blockstate_match`.
	State(&'static str),
	/// `tag_match`.
	Tag(&'static str),
	/// `random_block_match`.
	RandomBlock(&'static str, f32),
	/// `random_blockstate_match`.
	RandomState(&'static str, f32),
}

impl RuleTest {
	pub fn test(&self, state: i32, random: &mut impl RandomSource) -> bool {
		match *self {
			Self::AlwaysTrue => true,
			Self::Block(block) => same_block(state, state_of(block)),
			Self::State(s) => state == state_of(s),
			Self::Tag(tag) => in_tag(tag, state),
			Self::RandomBlock(block, probability) => same_block(state, state_of(block)) && random.next_float() < probability,
			Self::RandomState(s, probability) => state == state_of(s) && random.next_float() < probability,
		}
	}
}

/// A `PosRuleTest`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PosTest {
	AlwaysTrue,
	/// `linear_pos`: the Manhattan distance to the reference.
	Linear {
		min_chance: f32,
		max_chance: f32,
		min_dist: i32,
		max_dist: i32,
	},
	/// `axis_aligned_linear_pos`: the distance on one axis (`x`, `y`, or `z`).
	AxisAligned {
		min_chance: f32,
		max_chance: f32,
		min_dist: i32,
		max_dist: i32,
		axis: char,
	},
}

/// `Mth.clampedLerp(inverseLerp(dist, min_dist, max_dist), min, max)`.
fn chance(dist: i32, min_dist: i32, max_dist: i32, min: f32, max: f32) -> f32 {
	let factor = (dist as f32 - min_dist as f32) / (max_dist as f32 - min_dist as f32);
	if factor < 0.0 {
		min
	} else if factor > 1.0 {
		max
	} else {
		min + factor * (max - min)
	}
}

impl PosTest {
	fn test(&self, world: (i32, i32, i32), reference: (i32, i32, i32), random: &mut impl RandomSource) -> bool {
		match *self {
			Self::AlwaysTrue => true,
			Self::Linear {
				min_chance,
				max_chance,
				min_dist,
				max_dist,
			} => {
				let dist = (world.0 - reference.0).abs() + (world.1 - reference.1).abs() + (world.2 - reference.2).abs();
				random.next_float() <= chance(dist, min_dist, max_dist, min_chance, max_chance)
			}
			Self::AxisAligned {
				min_chance,
				max_chance,
				min_dist,
				max_dist,
				axis,
			} => {
				let delta = match axis {
					'x' => world.0 - reference.0,
					'y' => world.1 - reference.1,
					_ => world.2 - reference.2,
				};
				let dist = (delta.abs() as f32) as i32;
				random.next_float() <= chance(dist, min_dist, max_dist, min_chance, max_chance)
			}
		}
	}
}

/// A `ProcessorRule`. `append_loot` draws a seed from the random of the rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
	pub input: RuleTest,
	pub location: RuleTest,
	pub position: PosTest,
	pub output: &'static str,
	/// The loot table of the `append_loot` block entity modifier of the rule.
	pub append_loot: Option<&'static str>,
}

/// A `StructureProcessor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Processor {
	/// `block_ignore`.
	Ignore(&'static [&'static str]),
	/// `block_rot`: the blocks (a tag, or all) and the integrity.
	Rot { tag: Option<&'static str>, integrity: f32 },
	/// `rule`.
	Rule(&'static [Rule]),
	/// `capped`: the delegate and the limit (a uniform range, or one value).
	Capped { delegate: &'static Processor, min: i32, max: i32 },
	/// `gravity`.
	Gravity { heightmap: HeightmapType, offset: i32 },
	/// `jigsaw_replacement`.
	JigsawReplacement,
	/// `protected_blocks`: the blocks of the world that the piece does not replace.
	Protected(&'static str),
	/// `block_age`.
	Age(f32),
	/// `blackstone_replace`.
	Blackstone,
	/// `lava_submerged_block`.
	LavaSubmerged,
	/// `nop`.
	Nop,
}

/// `BlockIgnoreProcessor.STRUCTURE_BLOCK`.
pub static IGNORE_STRUCTURE_BLOCK: Processor = Processor::Ignore(&["minecraft:structure_block"]);
/// `BlockIgnoreProcessor.STRUCTURE_AND_AIR`.
pub static IGNORE_STRUCTURE_AND_AIR: Processor = Processor::Ignore(&["minecraft:air", "minecraft:structure_block"]);
/// `BlockIgnoreProcessor.AIR`.
pub static IGNORE_AIR: Processor = Processor::Ignore(&["minecraft:air"]);

/// `StructurePlaceSettings`.
#[derive(Debug, Clone)]
pub struct PlaceSettings {
	pub mirror: Mirror,
	pub rotation: Rotation,
	pub pivot: (i32, i32, i32),
	/// The chunk box: only the blocks in it are placed.
	pub bounding_box: Option<BoundingBox>,
	pub processors: Vec<Processor>,
	/// `LiquidSettings.APPLY_WATERLOGGING`.
	pub waterlogging: bool,
	/// `knownShape`: no shape updates after the placement.
	pub known_shape: bool,
	/// `setRandom`: the palette and the random processors use the random of the placement, not
	/// a random from the position of each block.
	pub shared_random: bool,
}

impl Default for PlaceSettings {
	fn default() -> Self {
		Self {
			mirror: Mirror::None,
			rotation: Rotation::None,
			pivot: (0, 0, 0),
			bounding_box: None,
			processors: Vec::new(),
			waterlogging: true,
			known_shape: false,
			shared_random: false,
		}
	}
}

impl PlaceSettings {
	/// `getRandom(pos)`: a new random from the seed of the position.
	pub fn random(pos: (i32, i32, i32)) -> LegacyRandom {
		LegacyRandom::new(position_seed(pos.0, pos.1, pos.2))
	}

	/// `getRandomPalette`: the blocks of the palette that the position selects.
	pub fn palette<'a>(&self, template: &'a StructureTemplate, position: (i32, i32, i32)) -> &'a [BlockInfo] {
		if template.blocks.is_empty() {
			return &[];
		}
		let index = Self::random(position).next_int_bounded(template.blocks.len() as i32) as usize;
		&template.blocks[index]
	}

	/// `calculateRelativePosition` and the offset: the world position of a template position.
	pub fn world_pos(&self, pos: (i32, i32, i32), position: (i32, i32, i32)) -> (i32, i32, i32) {
		let p = transform(pos, self.mirror, self.rotation, self.pivot);
		(p.0 + position.0, p.1 + position.1, p.2 + position.2)
	}
}

/// A block of the processing: the world position, the state, and the block entity data.
#[derive(Debug, Clone, PartialEq)]
pub struct Processed {
	pub pos: (i32, i32, i32),
	pub state: i32,
	pub nbt: Option<Arc<sandstone::protocol_types::datatypes::nbt::NbtCompound>>,
}

/// The block entities with a loot table (`RandomizableContainer`).
fn is_randomizable(state: i32) -> bool {
	matches!(
		block_name(state),
		Some("minecraft:barrel" | "minecraft:chest" | "minecraft:trapped_chest" | "minecraft:crafter" | "minecraft:decorated_pot" | "minecraft:dispenser" | "minecraft:dropper" | "minecraft:hopper")
	) || block_name(state).is_some_and(|n| n.ends_with("shulker_box"))
}

impl Processor {
	/// `evaluatesEntirePieceState`.
	fn entire_piece(&self) -> bool {
		matches!(self, Self::Capped { .. })
	}

	/// `processBlock`. `template_pos` is the position of the block in the template.
	pub fn process<R: RandomSource>(
		&self,
		region: &mut Region,
		_position: (i32, i32, i32),
		reference: (i32, i32, i32),
		template_pos: (i32, i32, i32),
		block: Processed,
		shared: Option<&mut R>,
	) -> Option<Processed> {
		match self {
			Self::Nop
			| Self::Capped {
				..
			} => Some(block),
			Self::Ignore(blocks) => (!blocks.iter().any(|b| same_block(block.state, state_of(b)))).then_some(block),
			Self::Rot {
				tag,
				integrity,
			} => {
				let rots = tag.is_none_or(|t| in_tag(t, block.state));
				if !rots {
					return Some(block);
				}
				let value = match shared {
					Some(random) => random.next_float(),
					None => PlaceSettings::random(block.pos).next_float(),
				};
				(value <= *integrity).then_some(block)
			}
			Self::Rule(rules) => {
				let mut random = PlaceSettings::random(block.pos);
				let world = region.block(block.pos.0, block.pos.1, block.pos.2);
				for rule in rules.iter() {
					if rule.input.test(block.state, &mut random) && rule.location.test(world, &mut random) && rule.position.test(block.pos, reference, &mut random) {
						let nbt = match rule.append_loot {
							// `AppendLoot.apply`: a copy of the data with the loot table and a seed.
							Some(table) => {
								let mut data = block.nbt.as_deref().cloned().unwrap_or_else(sandstone::protocol_types::datatypes::nbt::NbtCompound::new_no_name);
								data.add("LootTable", table);
								data.add("LootTableSeed", sandstone::protocol_types::datatypes::nbt::NbtTag::Long(random.next_long()));
								Some(Arc::new(data))
							}
							None => block.nbt,
						};
						return Some(Processed {
							pos: block.pos,
							state: state_of(rule.output),
							nbt,
						});
					}
				}
				Some(block)
			}
			Self::Gravity {
				heightmap,
				offset,
			} => {
				let height = region.height_at(*heightmap, block.pos.0, block.pos.2) + offset;
				Some(Processed {
					pos: (block.pos.0, height + template_pos.1, block.pos.2),
					..block
				})
			}
			Self::JigsawReplacement => {
				if block_name(block.state) != Some("minecraft:jigsaw") {
					return Some(block);
				}
				let Some(nbt) = &block.nbt else { return Some(block) };
				let final_state = match nbt.get("final_state") {
					Some(sandstone::protocol_types::datatypes::nbt::NbtTag::String(s)) => s.clone(),
					_ => "minecraft:air".to_string(),
				};
				let state = parse_state(&final_state)?;
				if block_name(state) == Some("minecraft:structure_void") {
					return None;
				}
				Some(Processed {
					pos: block.pos,
					state,
					nbt: None,
				})
			}
			Self::Protected(tag) => (!in_tag(tag, region.block(block.pos.0, block.pos.1, block.pos.2))).then_some(block),
			Self::Age(mossiness) => match shared {
				Some(random) => Some(block_age(block, *mossiness, random)),
				None => {
					let mut own = PlaceSettings::random(block.pos);
					Some(block_age(block, *mossiness, &mut own))
				}
			},
			Self::Blackstone => Some(blackstone(block)),
			Self::LavaSubmerged => {
				let was_lava = block_name(region.block(block.pos.0, block.pos.1, block.pos.2)) == Some("minecraft:lava");
				if was_lava && !scaffolding_core::instance::placement::is_full_block(block.state) {
					Some(Processed {
						state: LAVA,
						..block
					})
				} else {
					Some(block)
				}
			}
		}
	}

	/// `finalizeProcessing` (only `capped` changes the list).
	fn finalize<R: RandomSource>(
		&self,
		shared: &mut Option<&mut R>,
		region: &mut Region,
		position: (i32, i32, i32),
		reference: (i32, i32, i32),
		original: &[&BlockInfo],
		mut processed: Vec<Processed>,
	) -> Vec<Processed> {
		let Self::Capped {
			delegate,
			min,
			max,
		} = self
		else {
			return processed;
		};
		if *max == 0 || processed.is_empty() || original.len() != processed.len() {
			return processed;
		}
		let mut random = LegacyRandom::new(region.seed()).fork_positional().at(position.0, position.1, position.2);
		let limit = if min == max {
			*min
		} else {
			random.next_int_between_inclusive(*min, *max)
		};
		let max_to_replace = limit.min(processed.len() as i32);
		if max_to_replace < 1 {
			return processed;
		}
		// `Util.toShuffledList`.
		let mut indices: Vec<usize> = (0..processed.len()).collect();
		for i in (2..=indices.len()).rev() {
			let swap = random.next_int_bounded(i as i32) as usize;
			indices.swap(i - 1, swap);
		}
		let mut replaced = 0;
		for index in indices {
			if replaced >= max_to_replace {
				break;
			}
			let block = processed[index].clone();
			if let Some(altered) = delegate.process(region, position, reference, original[index].pos, block.clone(), shared.as_mut().map(|r| &mut **r))
				&& altered != block
			{
				replaced += 1;
				processed[index] = altered;
			}
		}
		processed
	}
}

/// `BlockAgeProcessor.processBlock`.
fn block_age(block: Processed, mossiness: f32, random: &mut impl RandomSource) -> Processed {
	let state = block.state;
	let name = block_name(state).unwrap_or("");
	// `getRandomFacingStairs`: a random horizontal facing, then a random half.
	let random_stairs = |random: &mut dyn FnMut(i32) -> i32, stairs: &'static str| {
		let facing = ["north", "east", "south", "west"][random(4) as usize];
		let half = ["top", "bottom"][random(2) as usize];
		let s = st(stairs);
		let s = with_property(s, "facing", facing).unwrap_or(s);
		with_property(s, "half", half).unwrap_or(s)
	};
	let new_state = if matches!(name, "minecraft:stone_bricks" | "minecraft:stone" | "minecraft:chiseled_stone_bricks") {
		if random.next_float() >= 0.5 {
			None
		} else {
			let non_mossy = [st("minecraft:cracked_stone_bricks"), random_stairs(&mut |b| random.next_int_bounded(b), "minecraft:stone_brick_stairs")];
			let mossy = [
				st("minecraft:mossy_stone_bricks"),
				random_stairs(&mut |b| random.next_int_bounded(b), "minecraft:mossy_stone_brick_stairs"),
			];
			Some(pick(random, mossiness, &non_mossy, &mossy))
		}
	} else if in_tag("minecraft:stairs", state) {
		if random.next_float() >= 0.5 {
			None
		} else {
			let non_mossy = [st("minecraft:stone_slab"), st("minecraft:stone_brick_slab")];
			let mossy = [copy_properties(st("minecraft:mossy_stone_brick_stairs"), state), st("minecraft:mossy_stone_brick_slab")];
			Some(pick(random, mossiness, &non_mossy, &mossy))
		}
	} else if in_tag("minecraft:slabs", state) {
		(random.next_float() < mossiness).then(|| copy_properties(st("minecraft:mossy_stone_brick_slab"), state))
	} else if in_tag("minecraft:walls", state) {
		(random.next_float() < mossiness).then(|| copy_properties(st("minecraft:mossy_stone_brick_wall"), state))
	} else if name == "minecraft:obsidian" {
		(random.next_float() < 0.15).then(|| st("minecraft:crying_obsidian"))
	} else {
		None
	};
	match new_state {
		Some(state) => Processed {
			state,
			..block
		},
		None => block,
	}
}

/// `BlockAgeProcessor.getRandomBlock`.
fn pick(random: &mut impl RandomSource, mossiness: f32, non_mossy: &[i32], mossy: &[i32]) -> i32 {
	let list = if random.next_float() < mossiness {
		mossy
	} else {
		non_mossy
	};
	list[random.next_int_bounded(list.len() as i32) as usize]
}

/// `withPropertiesOf`: the properties of `from` that the new block has.
fn copy_properties(mut to: i32, from: i32) -> i32 {
	let Some(info) = scaffolding_core::instance::block::block_info(from) else { return to };
	for (name, _) in info.properties {
		if let Some(value) = property(from, name) {
			to = with_property(to, name, value).unwrap_or(to);
		}
	}
	to
}

/// `BlackstoneReplaceProcessor.processBlock`.
fn blackstone(block: Processed) -> Processed {
	let replacement = match block_name(block.state).unwrap_or("") {
		"minecraft:cobblestone" | "minecraft:mossy_cobblestone" => "minecraft:blackstone",
		"minecraft:stone" => "minecraft:polished_blackstone",
		"minecraft:stone_bricks" | "minecraft:mossy_stone_bricks" => "minecraft:polished_blackstone_bricks",
		"minecraft:cobblestone_stairs" | "minecraft:mossy_cobblestone_stairs" => "minecraft:blackstone_stairs",
		"minecraft:stone_stairs" => "minecraft:polished_blackstone_stairs",
		"minecraft:stone_brick_stairs" | "minecraft:mossy_stone_brick_stairs" => "minecraft:polished_blackstone_brick_stairs",
		"minecraft:cobblestone_slab" | "minecraft:mossy_cobblestone_slab" => "minecraft:blackstone_slab",
		"minecraft:smooth_stone_slab" | "minecraft:stone_slab" => "minecraft:polished_blackstone_slab",
		"minecraft:stone_brick_slab" | "minecraft:mossy_stone_brick_slab" => "minecraft:polished_blackstone_brick_slab",
		"minecraft:stone_brick_wall" | "minecraft:mossy_stone_brick_wall" => "minecraft:polished_blackstone_brick_wall",
		"minecraft:cobblestone_wall" | "minecraft:mossy_cobblestone_wall" => "minecraft:blackstone_wall",
		"minecraft:chiseled_stone_bricks" => "minecraft:chiseled_polished_blackstone",
		"minecraft:cracked_stone_bricks" => "minecraft:cracked_polished_blackstone_bricks",
		"minecraft:iron_bars" => "minecraft:iron_chain",
		_ => return block,
	};
	let mut state = st(replacement);
	for name in ["facing", "half", "type"] {
		if (name != "facing" || block_name(block.state).is_some_and(|n| n.ends_with("_stairs")))
			&& let Some(value) = property(block.state, name)
		{
			state = with_property(state, name, value).unwrap_or(state);
		}
	}
	Processed {
		state,
		..block
	}
}

/// `processBlockInfos`: the world position of each block and the processors.
pub fn process_blocks<R: RandomSource>(
	region: &mut Region,
	position: (i32, i32, i32),
	reference: (i32, i32, i32),
	settings: &PlaceSettings,
	blocks: &[BlockInfo],
	mut shared: Option<&mut R>,
) -> Vec<Processed> {
	let only_in_chunk = !settings.processors.iter().any(Processor::entire_piece);
	let mut original: Vec<&BlockInfo> = Vec::new();
	let mut processed: Vec<Processed> = Vec::new();
	for info in blocks {
		let pos = settings.world_pos(info.pos, position);
		if only_in_chunk && settings.bounding_box.is_some_and(|b| !b.is_inside(pos.0, pos.1, pos.2)) {
			continue;
		}
		let mut block = Some(Processed {
			pos,
			state: info.state,
			nbt: info.nbt.clone(),
		});
		for processor in &settings.processors {
			let Some(b) = block else { break };
			block = processor.process(region, position, reference, info.pos, b, shared.as_deref_mut());
		}
		if let Some(b) = block {
			processed.push(b);
			original.push(info);
		}
	}
	for processor in &settings.processors {
		processed = processor.finalize(&mut shared, region, position, reference, &original, processed);
	}
	processed
}

/// The fluid of a state if it is a source (`FluidState.isSource()`): water, a waterlogged
/// block, a block that is always in water, or lava.
fn fluid_source(state: i32) -> Option<i32> {
	if state == WATER
		|| property(state, "waterlogged") == Some("true")
		|| matches!(
			block_name(state),
			Some("minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:bubble_column")
		) {
		Some(WATER)
	} else {
		(state == LAVA).then_some(LAVA)
	}
}

/// `StructureTemplate.placeInWorld`. The result is true if the template has blocks.
pub fn place_in_world<R: RandomSource>(region: &mut Region, template: &StructureTemplate, position: (i32, i32, i32), reference: (i32, i32, i32), settings: &PlaceSettings, random: &mut R) -> bool {
	let blocks = if settings.shared_random {
		if template.blocks.is_empty() {
			return false;
		}
		&template.blocks[random.next_int_bounded(template.blocks.len() as i32) as usize]
	} else {
		settings.palette(template, position)
	};
	if blocks.is_empty() || template.size.0 < 1 || template.size.1 < 1 || template.size.2 < 1 {
		return false;
	}
	let processed = if settings.shared_random {
		process_blocks(region, position, reference, settings, blocks, Some(&mut *random))
	} else {
		process_blocks::<R>(region, position, reference, settings, blocks, None)
	};
	let mut to_fill: Vec<(i32, i32, i32)> = Vec::new();
	let mut locked: Vec<(i32, i32, i32)> = Vec::new();
	let mut placed: Vec<(i32, i32, i32)> = Vec::new();
	for block in &processed {
		let (x, y, z) = block.pos;
		if settings.bounding_box.is_some_and(|b| !b.is_inside(x, y, z)) {
			continue;
		}
		let previous = settings.waterlogging.then(|| region.block(x, y, z));
		let state = rotate_state(mirror_state(block.state, settings.mirror), settings.rotation);
		if !region.set_block(x, y, z, state) {
			continue;
		}
		placed.push(block.pos);
		if let Some(nbt) = &block.nbt
			&& region.block_entity_mut(x, y, z).is_some()
		{
			let mut data = (**nbt).clone();
			for key in ["id", "x", "y", "z"] {
				data.remove(key);
			}
			if is_randomizable(state) {
				let seed = random.next_long();
				if data.get("LootTable").is_some() {
					data.add("LootTableSeed", sandstone::protocol_types::datatypes::nbt::NbtTag::Long(seed));
				}
			}
			if let Some(entity) = region.block_entity_mut(x, y, z) {
				entity.data = data;
			}
		}
		if let Some(previous) = previous {
			if fluid_source(state).is_some() {
				locked.push(block.pos);
			} else if property(state, "waterlogged").is_some() {
				// `SimpleWaterloggedBlock.placeLiquid` with the fluid that was there.
				if fluid_source(previous) == Some(WATER) {
					region.set_block(x, y, z, with_property(state, "waterlogged", "true").unwrap_or(state));
				} else {
					to_fill.push(block.pos);
				}
			}
		}
	}
	let mut filled = true;
	while filled && !to_fill.is_empty() {
		filled = false;
		to_fill.retain(|&(x, y, z)| {
			let state = region.block(x, y, z);
			let mut source = fluid_source(state);
			for (dx, dy, dz) in [(0, 1, 0), (0, 0, -1), (1, 0, 0), (0, 0, 1), (-1, 0, 0)] {
				if source.is_some() {
					break;
				}
				let n = (x + dx, y + dy, z + dz);
				if let Some(fluid) = fluid_source(region.block(n.0, n.1, n.2))
					&& !locked.contains(&n)
				{
					source = Some(fluid);
				}
			}
			if source.is_some() && property(state, "waterlogged").is_some() {
				if source == Some(WATER) && property(state, "waterlogged") == Some("false") {
					region.set_block(x, y, z, with_property(state, "waterlogged", "true").unwrap_or(state));
				}
				filled = true;
				return false;
			}
			true
		});
	}
	if !settings.known_shape {
		update_shapes(region, &placed);
	}
	place_entities(region, template, position, settings);
	true
}

/// The shape updates of a placed template (`updateShapeAtEdge`, then
/// `updateFromNeighbourShapes` for each placed block). Scaffolding updates the whole state of each
/// block, not only the side toward the changed neighbor. The `neighborChanged` updates
/// (`updateNeighborsAt`) are not done.
fn update_shapes(region: &mut Region, placed: &[(i32, i32, i32)]) {
	use crate::worldgen::feature::postprocess::update_from_neighbour_shapes;
	use scaffolding_core::instance::block::{ALL_FACES, face_offset};
	let inside: std::collections::HashSet<(i32, i32, i32)> = placed.iter().copied().collect();
	let update = |region: &mut Region, pos: (i32, i32, i32), known_shape: bool| {
		let state = region.block(pos.0, pos.1, pos.2);
		let new = update_from_neighbour_shapes(region, pos, state);
		if new != state {
			if known_shape {
				region.set_block_known_shape(pos.0, pos.1, pos.2, new);
			} else {
				region.set_block(pos.0, pos.1, pos.2, new);
			}
		}
	};
	for &pos in placed {
		for face in ALL_FACES {
			let (dx, dy, dz) = face_offset(face);
			let outside = (pos.0 + dx, pos.1 + dy, pos.2 + dz);
			if !inside.contains(&outside) {
				update(region, outside, false);
			}
		}
	}
	for &pos in placed {
		update(region, pos, true);
	}
}

/// `placeEntities`: the entities of the template, at their world positions. The yaw turns with the
/// rotation and the mirror. Scaffolding does not run `finalizeSpawn` (the random equipment and
/// variants of the mobs).
fn place_entities(region: &mut Region, template: &StructureTemplate, position: (i32, i32, i32), settings: &PlaceSettings) {
	use sandstone::protocol_types::datatypes::nbt::NbtTag;
	use scaffolding_core::EntityType;
	use scaffolding_core::instance::chunk::GeneratedEntity;
	for info in &template.entities {
		let block_pos = settings.world_pos(info.block_pos, position);
		if settings.bounding_box.is_some_and(|b| !b.is_inside(block_pos.0, block_pos.1, block_pos.2)) {
			continue;
		}
		let Some(NbtTag::String(id)) = info.nbt.get("id") else { continue };
		let Some(kind) = EntityType::from_name(id) else {
			log::debug!("the template entity {id} has no entity type");
			continue;
		};
		let relative = super::transform_exact(info.pos, settings.mirror, settings.rotation, settings.pivot);
		let pos = (relative.0 + f64::from(position.0), relative.1 + f64::from(position.1), relative.2 + f64::from(position.2));
		let (yaw, pitch) = match info.nbt.get("Rotation") {
			Some(NbtTag::List(list)) => match list.list.as_slice() {
				[NbtTag::Float(yaw), NbtTag::Float(pitch)] => (*yaw, *pitch),
				_ => (0.0, 0.0),
			},
			_ => (0.0, 0.0),
		};
		let mut data = (*info.nbt).clone();
		for key in ["id", "Pos", "Rotation", "UUID", "Motion"] {
			data.remove(key);
		}
		if data.get("block_pos").is_some() {
			data.add(
				"block_pos",
				NbtTag::IntArray(sandstone::protocol_types::datatypes::nbt::NbtIntArray::new(vec![block_pos.0, block_pos.1, block_pos.2])),
			);
		}
		let mut entity = GeneratedEntity::new(kind, scaffolding_core::Vec3::new(pos.0, pos.1, pos.2));
		entity.yaw = entity_yaw(yaw, settings.mirror, settings.rotation);
		entity.pitch = pitch;
		entity.data = data;
		region.add_entity(entity);
	}
}

/// `Entity.rotate` and `Entity.mirror` of the yaw (`rotate + mirror - yaw`).
fn entity_yaw(yaw: f32, mirror: Mirror, rotation: Rotation) -> f32 {
	let wrapped = wrap_degrees(yaw);
	let rotated = wrapped
		+ match rotation {
			Rotation::None => 0.0,
			Rotation::Clockwise90 => 90.0,
			Rotation::Clockwise180 => 180.0,
			Rotation::Counterclockwise90 => 270.0,
		};
	let mirrored = match mirror {
		Mirror::None => wrapped,
		Mirror::LeftRight => -wrapped,
		Mirror::FrontBack => 180.0 - wrapped,
	};
	rotated + mirrored - yaw
}

/// `Mth.wrapDegrees`: an angle from -180 to 180.
fn wrap_degrees(angle: f32) -> f32 {
	let mut a = angle % 360.0;
	if a >= 180.0 {
		a -= 360.0;
	}
	if a < -180.0 {
		a += 360.0;
	}
	a
}

/// `filterBlocks`: the blocks of one block type in the palette of the position, at their world
/// positions, with no processors.
pub fn filter_blocks(template: &StructureTemplate, position: (i32, i32, i32), settings: &PlaceSettings, block: &str) -> Vec<Processed> {
	settings
		.palette(template, position)
		.iter()
		.filter(|b| block_name(b.state) == Some(block))
		.map(|b| Processed {
			pos: settings.world_pos(b.pos, position),
			state: b.state,
			nbt: b.nbt.clone(),
		})
		.collect()
}
