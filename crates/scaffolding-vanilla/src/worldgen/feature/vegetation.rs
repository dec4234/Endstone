//! Surface vegetation, plant columns, and features that compose placed features.

use super::placement::{IntProvider, PlacedFeature, Pos, place_nested, weighted};
use super::predicate::{BlockPredicate, BlockSet, Fluid, is_solid};
use super::provider::PlantStateProvider;
use super::{HeightmapType, Region};
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use sandstone::protocol::game::world::block_physics::collision_shape;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::instance::block::{ALL_FACES, block_name, default_state, face_name, face_offset, is_air, opposite, property, with_property};
use scaffolding_core::instance::placement::{can_support_center, is_face_sturdy};
use std::sync::OnceLock;

use BlockFace::{Bottom, East, North, South, Top, West};

pub(super) const HORIZONTAL: [BlockFace; 4] = [North, East, South, West];

pub(super) fn relative((x, y, z): Pos, face: BlockFace) -> Pos {
	let (dx, dy, dz) = face_offset(face);
	(x + dx, y + dy, z + dz)
}

pub(super) fn block(region: &Region, (x, y, z): Pos) -> i32 {
	region.block(x, y, z)
}

pub(super) fn set(region: &mut Region, (x, y, z): Pos, state: i32) -> bool {
	region.set_block(x, y, z, state)
}

pub(super) fn water_at(state: i32) -> bool {
	matches!(Fluid::of(state), Fluid::Water | Fluid::FlowingWater)
}

macro_rules! in_tag {
	($state:expr, $tag:literal) => {{
		static TAG: OnceLock<BlockSet> = OnceLock::new();
		TAG.get_or_init(|| BlockSet::tag(concat!("minecraft:", $tag))).contains($state)
	}};
}

pub(super) fn replaceable(state: i32) -> bool {
	in_tag!(state, "replaceable")
}

pub(super) fn can_survive(state: i32, region: &Region, pos: Pos) -> bool {
	let Some(name) = block_name(state) else { return false };
	let below_pos = relative(pos, Bottom);
	let below = block(region, below_pos);
	let above = block(region, relative(pos, Top));
	if property(state, "half") == Some("upper") {
		return block_name(below) == Some(name) && property(below, "half") == Some("lower");
	}
	match name {
		"minecraft:bamboo" => in_tag!(below, "supports_bamboo"),
		"minecraft:sugar_cane" => {
			block_name(below) == Some(name)
				|| (in_tag!(below, "supports_sugar_cane")
					&& HORIZONTAL.iter().any(|&face| {
						let neighbor = block(region, relative(below_pos, face));
						water_at(neighbor) || in_tag!(neighbor, "supports_sugar_cane_adjacently")
					}))
		}
		"minecraft:cactus" => {
			(block_name(below) == Some(name) || in_tag!(below, "supports_cactus"))
				&& !matches!(block_name(above), Some("minecraft:water" | "minecraft:lava"))
				&& HORIZONTAL.iter().all(|&face| {
					let neighbor = block(region, relative(pos, face));
					!is_solid(neighbor) && !matches!(Fluid::of(neighbor), Fluid::Lava | Fluid::FlowingLava)
				})
		}
		"minecraft:short_dry_grass" | "minecraft:tall_dry_grass" | "minecraft:dead_bush" => in_tag!(below, "supports_dry_vegetation"),
		"minecraft:spore_blossom" => can_support_center(above, Bottom) && !water_at(block(region, pos)),
		"minecraft:hanging_roots" => is_face_sturdy(above, Bottom),
		"minecraft:seagrass" | "minecraft:tall_seagrass" => {
			let floor = is_face_sturdy(below, Top) && !in_tag!(below, "cannot_support_seagrass");
			floor && (name == "minecraft:seagrass" || Fluid::of(block(region, pos)) == Fluid::Water)
		}
		"minecraft:sea_pickle" => collision_shape(below).is_some_and(|boxes| boxes.iter().any(|bounds| bounds[4] >= 1.0)) || is_face_sturdy(below, Top),
		"minecraft:lily_pad" => (Fluid::of(below) == Fluid::Water || in_tag!(below, "supports_lily_pad")) && Fluid::of(block(region, pos)) == Fluid::Empty,
		"minecraft:small_dripleaf" => in_tag!(below, "supports_small_dripleaf") || (Fluid::of(block(region, pos)) == Fluid::Water && in_tag!(below, "supports_vegetation")),
		"minecraft:azalea" | "minecraft:flowering_azalea" => in_tag!(below, "supports_azalea"),
		"minecraft:mangrove_propagule" => {
			if property(state, "hanging") == Some("true") {
				in_tag!(above, "supports_hanging_mangrove_propagule")
			} else {
				in_tag!(below, "supports_mangrove_propagule")
			}
		}
		"minecraft:brown_mushroom" | "minecraft:red_mushroom" => {
			// The uninitialized overworld skylight layer returns 15 during decoration. A dimension
			// with no skylight has a raw brightness of 0 in the unlit chunks, so a mushroom can
			// stand on each solid block there.
			in_tag!(below, "overrides_mushroom_light_requirement") || (!region.has_skylight() && crate::worldgen::structure::piece::is_solid_render(below))
		}
		"minecraft:crimson_fungus" => in_tag!(below, "supports_crimson_fungus"),
		"minecraft:warped_fungus" => in_tag!(below, "supports_warped_fungus"),
		"minecraft:crimson_roots" => in_tag!(below, "supports_crimson_roots"),
		"minecraft:warped_roots" => in_tag!(below, "supports_warped_roots"),
		"minecraft:nether_sprouts" => in_tag!(below, "supports_nether_sprouts"),
		"minecraft:soul_fire" => in_tag!(below, "soul_fire_base_blocks"),
		// `FireBlock.canSurvive` also accepts a flammable neighbor. The Nether fire patches place
		// fire only on netherrack, which is always sturdy.
		"minecraft:fire" => is_face_sturdy(below, Top),
		"minecraft:moss_carpet" | "minecraft:pale_moss_carpet" => !is_air(below),
		"minecraft:leaf_litter" => is_face_sturdy(below, Top),
		"minecraft:pumpkin" | "minecraft:melon" | "minecraft:tuff" | "minecraft:sulfur" | "minecraft:potent_sulfur" | "minecraft:sculk_catalyst" | "minecraft:sculk_shrieker" => true,
		// A full block (for example the basalt of the basalt pillar caps) has no survival rule.
		_ if is_full_cube(state) => true,
		_ => in_tag!(below, "supports_vegetation"),
	}
}

pub(super) fn place_simple_block(provider: &PlantStateProvider, region: &mut Region, random: &mut WorldgenRandom, pos: Pos) -> bool {
	let Some(state) = provider.sample(region, random, pos) else { return false };
	if !can_survive(state, region, pos) {
		return false;
	}
	if property(state, "half") == Some("lower") {
		let upper_pos = relative(pos, Top);
		let upper = block(region, upper_pos);
		if !is_air(upper) && !(Fluid::of(state) == Fluid::of(upper) && replaceable(upper)) {
			return false;
		}
		let lower = with_waterlogged(state, water_at(block(region, pos)));
		let upper = with_waterlogged(with_property(state, "half", "upper").unwrap_or(state), water_at(upper));
		set(region, pos, lower);
		set(region, upper_pos, upper);
	} else if block_name(state) == Some("minecraft:pale_moss_carpet") {
		place_mossy_carpet(region, pos, state);
	} else {
		set(region, pos, state);
	}
	true
}

fn place_mossy_carpet(region: &mut Region, pos: Pos, state: i32) {
	let top_pos = relative(pos, Top);
	let old_top = block(region, top_pos);
	let has_top = block_name(old_top) == block_name(state) && property(old_top, "base") == Some("false");
	let mut base = state;
	for face in HORIZONTAL {
		if is_face_sturdy(block(region, relative(pos, face)), opposite(face)) {
			let name = face_name(face);
			let side = if has_top && property(old_top, name) != Some("none") {
				"tall"
			} else {
				"low"
			};
			base = with_property(base, name, side).unwrap_or(base);
		}
	}
	set(region, pos, base);

	if !has_top && !replaceable(old_top) {
		return;
	}
	let Some(mut topper) = with_property(state, "base", "false") else { return };
	let mut any = false;
	for face in HORIZONTAL {
		let name = face_name(face);
		if property(base, name) != Some("none") && is_face_sturdy(block(region, relative(top_pos, face)), opposite(face)) && region.random().next_bool() {
			topper = with_property(topper, name, "low").unwrap_or(topper);
			any = true;
		}
	}
	if any && topper != old_top {
		set(region, top_pos, topper);
		for face in HORIZONTAL {
			let name = face_name(face);
			if property(base, name) != Some("none") {
				let side = if property(topper, name) == Some("none") {
					"low"
				} else {
					"tall"
				};
				base = with_property(base, name, side).unwrap_or(base);
			}
		}
		set(region, pos, base);
	}
}

pub(super) fn with_waterlogged(state: i32, waterlogged: bool) -> i32 {
	with_property(
		state,
		"waterlogged",
		if waterlogged {
			"true"
		} else {
			"false"
		},
	)
	.unwrap_or(state)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockColumn {
	pub layers: Vec<(IntProvider, PlantStateProvider)>,
	pub direction: BlockFace,
	pub allowed_placement: BlockPredicate,
	pub prioritize_tip: bool,
}

impl BlockColumn {
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, mut pos: Pos) -> bool {
		let mut heights: Vec<_> = self.layers.iter().map(|(height, _)| height.sample(random)).collect();
		let total: i32 = heights.iter().sum();
		if total <= 0 {
			return false;
		}

		// Test one block ahead. A blocked tip truncates layers from either end.
		let mut scan = relative(pos, self.direction);
		for allowed in 0..total {
			if self.allowed_placement.test(region, scan) {
				scan = relative(scan, self.direction);
				continue;
			}
			let mut remove = total - allowed;
			for i in 0..heights.len() {
				let index = if self.prioritize_tip {
					i
				} else {
					heights.len() - 1 - i
				};
				let cut = remove.min(heights[index]);
				heights[index] -= cut;
				remove -= cut;
				if remove == 0 {
					break;
				}
			}
			break;
		}

		for ((_, provider), height) in self.layers.iter().zip(heights) {
			for _ in 0..height {
				if let Some(state) = provider.sample(region, random, pos) {
					set(region, pos, state);
				}
				pos = relative(pos, self.direction);
			}
		}
		true
	}
}

pub(super) fn place_bamboo(region: &mut Region, random: &mut WorldgenRandom, (x, y, z): Pos, podzol_chance: f32) -> bool {
	if !region.is_empty(x, y, z) {
		return false;
	}
	let Some(bamboo) = default_state("minecraft:bamboo") else { return false };
	if !can_survive(bamboo, region, (x, y, z)) {
		return true;
	}
	let trunk = with_property(bamboo, "age", "1").unwrap_or(bamboo);
	let height = random.next_int_bounded(12) + 5;
	if random.next_float() < podzol_chance {
		let radius = random.next_int_bounded(4) + 1;
		if let Some(podzol) = default_state("minecraft:podzol") {
			for dx in -radius..=radius {
				for dz in -radius..=radius {
					if dx * dx + dz * dz > radius * radius {
						continue;
					}
					let ground = region.height_at(HeightmapType::WorldSurface, x + dx, z + dz) - 1;
					if in_tag!(region.block(x + dx, ground, z + dz), "beneath_bamboo_podzol_replaceable") {
						region.set_block(x + dx, ground, z + dz, podzol);
					}
				}
			}
		}
	}
	let mut top = y;
	while top - y < height && region.is_empty(x, top, z) {
		region.set_block(x, top, z, trunk);
		top += 1;
	}
	if top - y >= 3 {
		let large = with_property(trunk, "leaves", "large").unwrap_or(trunk);
		region.set_block(x, top, z, with_property(large, "stage", "1").unwrap_or(large));
		region.set_block(x, top - 1, z, large);
		region.set_block(x, top - 2, z, with_property(trunk, "leaves", "small").unwrap_or(trunk));
	}
	true
}

pub(super) fn place_vines(region: &mut Region, pos: Pos) -> bool {
	if !is_air(block(region, pos)) {
		return false;
	}
	let Some(vine) = default_state("minecraft:vine") else { return false };
	for face in ALL_FACES.into_iter().skip(1) {
		if is_face_sturdy(block(region, relative(pos, face)), opposite(face)) {
			if let Some(state) = with_property(vine, face_name(face), "true") {
				set(region, pos, state);
				return true;
			}
		}
	}
	false
}

#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
	Random { choices: Vec<(PlacedFeature, f32)>, fallback: Box<PlacedFeature> },
	Weighted(Vec<(PlacedFeature, i32)>),
	Uniform(Vec<PlacedFeature>),
	Boolean { yes: Box<PlacedFeature>, no: Box<PlacedFeature> },
	Sequence(Vec<PlacedFeature>),
}

impl Selector {
	pub(super) fn place(&self, region: &mut Region, random: &mut WorldgenRandom, pos: Pos) -> bool {
		let selected = match self {
			Self::Random {
				choices,
				fallback,
			} => Some(choices.iter().find(|(_, chance)| random.next_float() < *chance).map_or(fallback.as_ref(), |(feature, _)| feature)),
			Self::Weighted(choices) => weighted(choices, random),
			Self::Uniform(choices) => (!choices.is_empty()).then(|| &choices[random.next_int_bounded(choices.len() as i32) as usize]),
			Self::Boolean {
				yes,
				no,
			} => Some(if random.next_bool() {
				yes.as_ref()
			} else {
				no.as_ref()
			}),
			Self::Sequence(features) => return features.iter().all(|feature| place_nested(feature, region, random, pos)),
		};
		selected.is_some_and(|feature| place_nested(feature, region, random, pos))
	}
}

/// The collision shape of the state is one full block.
fn is_full_cube(state: i32) -> bool {
	collision_shape(state).is_some_and(|boxes| boxes.len() == 1 && boxes[0] == [0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
}
