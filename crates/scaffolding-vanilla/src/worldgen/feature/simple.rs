//! Disks, springs, boulders, underwater magma, blue ice, and surface snow and ice.

use super::placement::{IntProvider, Pos};
use super::predicate::{BlockPredicate, BlockSet, Fluid};
use super::provider::{PlantStateProvider, rule_state};
use super::{HeightmapType, Region};
use crate::worldgen::overworld::SEA_LEVEL;
use crate::worldgen::random::RandomSource;
use crate::worldgen::spawn::is_top_face_full;
use crate::worldgen::surface::biome_temperature;
use sandstone::protocol::game::world::block_physics::{light_dampening, light_occlusion};
use sandstone::protocol::game::world::block_states::{AIR, BLUE_ICE, COMPOSTER, ICE, MAGMA_BLOCK, PACKED_ICE, TINTED_GLASS};
use scaffolding_core::instance::block::{block_name, default_state, is_air, property, with_property};
use scaffolding_core::instance::generator::biome_name;
use std::sync::OnceLock;

/// The constant and rule-based state providers used by disks and lakes.
#[derive(Debug, Clone, PartialEq)]
pub struct StateProvider {
	pub fallback: i32,
	pub rules: Vec<(BlockPredicate, i32)>,
}

impl StateProvider {
	pub fn state(&self, region: &Region, pos: Pos) -> i32 {
		rule_state(&self.rules, region, pos).unwrap_or(self.fallback)
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Disk {
	pub state: StateProvider,
	pub target: BlockPredicate,
	pub radius: IntProvider,
	pub half_height: i32,
}

impl Disk {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): Pos) -> bool {
		let radius = self.radius.sample(random);
		let mut placed = false;
		for dz in -radius..=radius {
			for dx in -radius..=radius {
				if dx * dx + dz * dz > radius * radius {
					continue;
				}
				for py in (y - self.half_height..=y + self.half_height).rev() {
					let pos = (x + dx, py, z + dz);
					if self.target.test(region, pos) {
						let state = self.state.state(region, pos);
						region.set_block(pos.0, pos.1, pos.2, state);
						region.mark_above_for_post_processing(pos.0, pos.1, pos.2);
						placed = true;
					}
				}
			}
		}
		placed
	}
}

pub(super) const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

#[derive(Debug, Clone, PartialEq)]
pub struct Spring {
	pub state: i32,
	pub requires_block_below: bool,
	pub rock_count: usize,
	pub hole_count: usize,
	pub valid_blocks: BlockSet,
}

impl Spring {
	pub(super) fn place(&self, region: &mut Region, (x, y, z): Pos) -> bool {
		let below = region.block(x, y - 1, z);
		if !self.valid_blocks.contains(region.block(x, y + 1, z)) || (self.requires_block_below && !self.valid_blocks.contains(below)) {
			return false;
		}
		let current = region.block(x, y, z);
		if !is_air(current) && !self.valid_blocks.contains(current) {
			return false;
		}

		let neighbors = SIDES.map(|(dx, dz)| region.block(x + dx, y, z + dz));
		let states = neighbors.into_iter().chain([below]);
		if states.clone().filter(|&state| self.valid_blocks.contains(state)).count() != self.rock_count || states.filter(|&state| is_air(state)).count() != self.hole_count {
			return false;
		}
		region.set_block(x, y, z, self.state);
		region.schedule_fluid_tick(x, y, z);
		true
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockBlob {
	pub state: i32,
	pub can_place_on: BlockPredicate,
}

impl BlockBlob {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, (mut x, mut y, mut z): Pos) -> bool {
		let bottom = region.min_y() + 3;
		while y > bottom && !self.can_place_on.test(region, (x, y - 1, z)) {
			y -= 1;
		}
		if y <= bottom {
			return false;
		}
		for _ in 0..3 {
			let xr = random.next_int_bounded(2);
			let yr = random.next_int_bounded(2);
			let zr = random.next_int_bounded(2);
			let radius = (xr + yr + zr) as f32 * 0.333 + 0.5;
			for dz in -zr..=zr {
				for dy in -yr..=yr {
					for dx in -xr..=xr {
						if (dx * dx + dy * dy + dz * dz) as f32 <= radius * radius {
							region.set_block(x + dx, y + dy, z + dz, self.state);
						}
					}
				}
			}
			x += random.next_int_bounded(2) - 1;
			y -= random.next_int_bounded(2);
			z += random.next_int_bounded(2) - 1;
		}
		true
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnderwaterMagma {
	pub floor_search_range: i32,
	pub radius: i32,
	pub probability: f32,
}

fn is_water(state: i32) -> bool {
	block_name(state) == Some("minecraft:water")
}

impl UnderwaterMagma {
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): Pos) -> bool {
		if !is_water(region.block(x, y, z)) {
			return false;
		}
		// Only the floor of Column.scan is used. Its limit includes the origin.
		let Some(floor) = (1..self.floor_search_range).map(|offset| y - offset).find(|&y| !is_water(region.block(x, y, z))) else {
			return false;
		};
		let mut placed = false;
		for z in z - self.radius..=z + self.radius {
			for y in floor - self.radius..=floor + self.radius {
				for x in x - self.radius..=x + self.radius {
					if random.next_float() < self.probability && Self::valid_position(region, (x, y, z)) {
						region.set_block(x, y, z, MAGMA_BLOCK);
						placed = true;
					}
				}
			}
		}
		placed
	}

	fn valid_position(region: &Region, (x, y, z): Pos) -> bool {
		let state = region.block(x, y, z);
		!is_air(state)
			&& !is_water(state)
			&& full_occlusion_face(region.block(x, y - 1, z), 1)
			&& [((-1, 0), 5), ((1, 0), 4), ((0, -1), 3), ((0, 1), 2)]
				.into_iter()
				.all(|((dx, dz), face)| full_occlusion_face(region.block(x + dx, y, z + dz), face))
	}
}

fn full_occlusion_face(state: i32, face: usize) -> bool {
	// The light masks and dampening give the full upward and horizontal faces, with two
	// exceptions in 26.3: tinted glass blocks light without occluding and composters have full sides.
	match state {
		TINTED_GLASS => false,
		COMPOSTER..=COMPOSTER_LAST => face >= 2,
		_ => light_dampening(state) == Some(15) || light_occlusion(state).and_then(|faces| faces.get(face)) == Some(&[u64::MAX; 4]),
	}
}

const COMPOSTER_LAST: i32 = COMPOSTER + 8;

pub(super) fn place_blue_ice(region: &mut Region, random: &mut impl RandomSource, (x, y, z): Pos) -> bool {
	const NEIGHBORS: [Pos; 6] = [(0, 1, 0), (-1, 0, 0), (1, 0, 0), (0, 0, -1), (0, 0, 1), (0, -1, 0)];
	if y >= SEA_LEVEL || (!is_water(region.block(x, y, z)) && !is_water(region.block(x, y - 1, z))) || !NEIGHBORS[..5].iter().any(|&(dx, dy, dz)| region.block(x + dx, y + dy, z + dz) == PACKED_ICE) {
		return false;
	}
	region.set_block(x, y, z, BLUE_ICE);
	for _ in 0..200 {
		let dy = random.next_int_bounded(5) - random.next_int_bounded(6);
		let spread = if dy < 2 {
			3 + dy / 2
		} else {
			3
		};
		if spread < 1 {
			continue;
		}
		let dx = random.next_int_bounded(spread) - random.next_int_bounded(spread);
		let dz = random.next_int_bounded(spread) - random.next_int_bounded(spread);
		let (px, py, pz) = (x + dx, y + dy, z + dz);
		let state = region.block(px, py, pz);
		if (is_air(state) || is_water(state) || matches!(state, PACKED_ICE | ICE)) && NEIGHBORS.iter().any(|&(dx, dy, dz)| region.block(px + dx, py + dy, pz + dz) == BLUE_ICE) {
			region.set_block(px, py, pz, BLUE_ICE);
		}
	}
	true
}

/// The biomes with `has_precipitation: false` in the 26.3 data pack.
const NO_PRECIPITATION: [&str; 18] = [
	"minecraft:badlands",
	"minecraft:basalt_deltas",
	"minecraft:crimson_forest",
	"minecraft:desert",
	"minecraft:end_barrens",
	"minecraft:end_highlands",
	"minecraft:end_midlands",
	"minecraft:eroded_badlands",
	"minecraft:nether_wastes",
	"minecraft:savanna",
	"minecraft:savanna_plateau",
	"minecraft:small_end_islands",
	"minecraft:soul_sand_valley",
	"minecraft:the_end",
	"minecraft:the_void",
	"minecraft:warped_forest",
	"minecraft:windswept_savanna",
	"minecraft:wooded_badlands",
];

/// `Biome.warmEnoughToRain`.
fn warm_enough_to_rain(biome: &str, x: i32, y: i32, z: i32) -> bool {
	biome_temperature(biome, x, y, z, SEA_LEVEL).is_some_and(|t| t >= 0.15)
}

/// `Biome.shouldFreeze(level, pos, false)`: a water block (not a waterlogged block) in a cold
/// biome. The block light is 0 during generation.
pub(super) fn should_freeze(region: &Region, biome: &str, x: i32, y: i32, z: i32) -> bool {
	if warm_enough_to_rain(biome, x, y, z) || y < region.min_y() || y >= region.min_y() + region.height() {
		return false;
	}
	let state = region.block(x, y, z);
	Fluid::of(state) == Fluid::Water && block_name(state) == Some("minecraft:water")
}

struct SnowRules {
	cannot_support: BlockSet,
	support_override: BlockSet,
}

fn snow_rules() -> &'static SnowRules {
	static RULES: OnceLock<SnowRules> = OnceLock::new();
	RULES.get_or_init(|| SnowRules {
		cannot_support: BlockSet::tag("minecraft:cannot_support_snow_layer"),
		support_override: BlockSet::tag("minecraft:support_override_snow_layer"),
	})
}

/// `SnowLayerBlock.canSurvive` for a snow layer at a position.
fn snow_can_survive(region: &Region, x: i32, y: i32, z: i32) -> bool {
	let below = region.block(x, y - 1, z);
	let rules = snow_rules();
	if rules.cannot_support.contains(below) {
		return false;
	}
	if rules.support_override.contains(below) {
		return true;
	}
	is_top_face_full(below) || (block_name(below) == Some("minecraft:snow") && property(below, "layers") == Some("8"))
}

/// `Biome.shouldSnow`: a biome with snow, and an empty block (or snow) that snow can stay on.
fn should_snow(region: &Region, biome: &str, x: i32, y: i32, z: i32) -> bool {
	if NO_PRECIPITATION.contains(&biome) || warm_enough_to_rain(biome, x, y, z) {
		return false;
	}
	if y < region.min_y() || y >= region.min_y() + region.height() {
		return false;
	}
	let state = region.block(x, y, z);
	(scaffolding_core::instance::block::is_air(state) || block_name(state) == Some("minecraft:snow")) && snow_can_survive(region, x, y, z)
}

/// `SnowAndFreezeFeature.place`: ice on cold water and snow on the top of each column of the
/// chunk.
pub fn place_freeze_top_layer(region: &mut Region, origin: (i32, i32, i32)) -> bool {
	let ice = default_state("minecraft:ice").unwrap_or(AIR);
	let snow = default_state("minecraft:snow").unwrap_or(AIR);
	for dx in 0..16 {
		for dz in 0..16 {
			let (x, z) = (origin.0 + dx, origin.2 + dz);
			let y = region.height_at(HeightmapType::MotionBlocking, x, z);
			let Some(biome) = biome_name(region.biome(x, y, z)) else { continue };
			if should_freeze(region, biome, x, y - 1, z) {
				region.set_block(x, y - 1, z, ice);
			}
			if should_snow(region, biome, x, y, z) {
				region.set_block(x, y, z, snow);
				let below = region.block(x, y - 1, z);
				if let Some(snowy) = with_property(below, "snowy", "true") {
					region.set_block(x, y - 1, z, snowy);
				}
			}
		}
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::WATER;

	#[test]
	fn the_snow_tags_are_known() {
		let rules = snow_rules();
		assert!(rules.cannot_support.contains(default_state("minecraft:ice").unwrap()));
		assert!(rules.support_override.contains(default_state("minecraft:soul_sand").unwrap()));
		assert!(!rules.cannot_support.contains(WATER));
	}
}

/// `random_neighbor_spread`: a block at the origin, then blocks at random places near it that touch
/// exactly one accepted neighbor, as glowstone and nether wart blocks grow.
#[derive(Debug, Clone, PartialEq)]
pub struct NeighborSpread {
	pub block: PlantStateProvider,
	pub accepted_neighbors: BlockSet,
	pub can_replace: BlockPredicate,
	pub attempts: IntProvider,
	pub xz_offset: IntProvider,
	pub y_offset: IntProvider,
}

impl NeighborSpread {
	/// `RandomNeighborSpreadFeature.place`.
	pub(super) fn place(&self, region: &mut Region, random: &mut impl RandomSource, origin: Pos) -> bool {
		if let Some(state) = self.block.sample(region, random, origin) {
			region.set_block(origin.0, origin.1, origin.2, state);
		}
		let attempts = self.attempts.sample(random);
		for _ in 0..attempts {
			let dx = self.xz_offset.sample(random);
			let dy = self.y_offset.sample(random);
			let dz = self.xz_offset.sample(random);
			let pos = (origin.0 + dx, origin.1 + dy, origin.2 + dz);
			if !self.can_replace.test(region, pos) {
				continue;
			}
			let mut neighbors = 0;
			for (nx, ny, nz) in [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)] {
				if self.accepted_neighbors.contains(region.block(pos.0 + nx, pos.1 + ny, pos.2 + nz)) {
					neighbors += 1;
				}
				if neighbors > 1 {
					break;
				}
			}
			if neighbors == 1
				&& let Some(state) = self.block.sample(region, random, pos)
			{
				region.set_block(pos.0, pos.1, pos.2, state);
			}
		}
		true
	}
}
