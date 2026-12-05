//! The vanilla 26.3 overworld biomes: a port of `OverworldBiomeBuilder` (the parameter list of
//! the preset `minecraft:overworld`) and of the chunk path of `MultiNoiseBiomeSource`.
//!
//! The data pack names only the preset, so the parameters come from this code. The list has 7594
//! entries, in the vanilla order. The order is important, because the search tree and the result
//! at a tie depend on it. A unit test checks the list against a hash of the vanilla list
//! (`biomeparams` in `vectors_26.3.txt`).
//!
//! `OverworldBiomeSource` makes the biomes of a chunk as `ChunkGenerator.doCreateBiomes` does: it
//! samples the six climate functions of the router with the volume path, at each 4 x 4 x 4 cell
//! of the chunk (the quart positions), with one caching context. Then it searches the biome of
//! each cell, section by section, in the order X, Y, Z (Z changes fastest).

use super::climate::{Parameter, ParameterList, ParameterPoint, TargetPoint};
use super::noise::DensityVolume;
use super::router::{OverworldNoise, OverworldPreset};
use super::sampler::{Sampler, SamplerContext};
use endstone::instance::generator::biome_id;
use endstone::{Chunk, ChunkPos};
use std::sync::{Arc, OnceLock};

/// The overworld biome keys.
pub mod biomes {
	pub const BADLANDS: &str = "minecraft:badlands";
	pub const BAMBOO_JUNGLE: &str = "minecraft:bamboo_jungle";
	pub const BEACH: &str = "minecraft:beach";
	pub const BIRCH_FOREST: &str = "minecraft:birch_forest";
	pub const CHERRY_GROVE: &str = "minecraft:cherry_grove";
	pub const COLD_OCEAN: &str = "minecraft:cold_ocean";
	pub const DAPPLED_FOREST: &str = "minecraft:dappled_forest";
	pub const DARK_FOREST: &str = "minecraft:dark_forest";
	pub const DEEP_COLD_OCEAN: &str = "minecraft:deep_cold_ocean";
	pub const DEEP_DARK: &str = "minecraft:deep_dark";
	pub const DEEP_FROZEN_OCEAN: &str = "minecraft:deep_frozen_ocean";
	pub const DEEP_LUKEWARM_OCEAN: &str = "minecraft:deep_lukewarm_ocean";
	pub const DEEP_OCEAN: &str = "minecraft:deep_ocean";
	pub const DESERT: &str = "minecraft:desert";
	pub const DRIPSTONE_CAVES: &str = "minecraft:dripstone_caves";
	pub const ERODED_BADLANDS: &str = "minecraft:eroded_badlands";
	pub const FLOWER_FOREST: &str = "minecraft:flower_forest";
	pub const FOREST: &str = "minecraft:forest";
	pub const FROZEN_OCEAN: &str = "minecraft:frozen_ocean";
	pub const FROZEN_PEAKS: &str = "minecraft:frozen_peaks";
	pub const FROZEN_RIVER: &str = "minecraft:frozen_river";
	pub const GROVE: &str = "minecraft:grove";
	pub const ICE_SPIKES: &str = "minecraft:ice_spikes";
	pub const JAGGED_PEAKS: &str = "minecraft:jagged_peaks";
	pub const JUNGLE: &str = "minecraft:jungle";
	pub const LUKEWARM_OCEAN: &str = "minecraft:lukewarm_ocean";
	pub const LUSH_CAVES: &str = "minecraft:lush_caves";
	pub const MANGROVE_SWAMP: &str = "minecraft:mangrove_swamp";
	pub const MEADOW: &str = "minecraft:meadow";
	pub const MUSHROOM_FIELDS: &str = "minecraft:mushroom_fields";
	pub const OCEAN: &str = "minecraft:ocean";
	pub const OLD_GROWTH_BIRCH_FOREST: &str = "minecraft:old_growth_birch_forest";
	pub const OLD_GROWTH_PINE_TAIGA: &str = "minecraft:old_growth_pine_taiga";
	pub const OLD_GROWTH_SPRUCE_TAIGA: &str = "minecraft:old_growth_spruce_taiga";
	pub const PALE_GARDEN: &str = "minecraft:pale_garden";
	pub const PLAINS: &str = "minecraft:plains";
	pub const RIVER: &str = "minecraft:river";
	pub const SAVANNA: &str = "minecraft:savanna";
	pub const SAVANNA_PLATEAU: &str = "minecraft:savanna_plateau";
	pub const SNOWY_BEACH: &str = "minecraft:snowy_beach";
	pub const SNOWY_PLAINS: &str = "minecraft:snowy_plains";
	pub const SNOWY_SLOPES: &str = "minecraft:snowy_slopes";
	pub const SNOWY_TAIGA: &str = "minecraft:snowy_taiga";
	pub const SPARSE_JUNGLE: &str = "minecraft:sparse_jungle";
	pub const STONY_PEAKS: &str = "minecraft:stony_peaks";
	pub const STONY_SHORE: &str = "minecraft:stony_shore";
	pub const SULFUR_CAVES: &str = "minecraft:sulfur_caves";
	pub const SUNFLOWER_PLAINS: &str = "minecraft:sunflower_plains";
	pub const SWAMP: &str = "minecraft:swamp";
	pub const TAIGA: &str = "minecraft:taiga";
	pub const WARM_OCEAN: &str = "minecraft:warm_ocean";
	pub const WINDSWEPT_FOREST: &str = "minecraft:windswept_forest";
	pub const WINDSWEPT_GRAVELLY_HILLS: &str = "minecraft:windswept_gravelly_hills";
	pub const WINDSWEPT_HILLS: &str = "minecraft:windswept_hills";
	pub const WINDSWEPT_SAVANNA: &str = "minecraft:windswept_savanna";
	pub const WOODED_BADLANDS: &str = "minecraft:wooded_badlands";
}

use biomes::*;

type Biome = &'static str;
type Table = [[Option<Biome>; 5]; 5];

/// A table row with a biome in each cell.
const fn all(row: [Biome; 5]) -> [Option<Biome>; 5] {
	[Some(row[0]), Some(row[1]), Some(row[2]), Some(row[3]), Some(row[4])]
}

const OCEANS: [[Biome; 5]; 2] = [
	[DEEP_FROZEN_OCEAN, DEEP_COLD_OCEAN, DEEP_OCEAN, DEEP_LUKEWARM_OCEAN, WARM_OCEAN],
	[FROZEN_OCEAN, COLD_OCEAN, OCEAN, LUKEWARM_OCEAN, WARM_OCEAN],
];

const MIDDLE_BIOMES: [[Biome; 5]; 5] = [
	[SNOWY_PLAINS, SNOWY_PLAINS, SNOWY_PLAINS, SNOWY_TAIGA, TAIGA],
	[PLAINS, PLAINS, FOREST, TAIGA, OLD_GROWTH_SPRUCE_TAIGA],
	[FLOWER_FOREST, PLAINS, FOREST, BIRCH_FOREST, DARK_FOREST],
	[SAVANNA, SAVANNA, FOREST, JUNGLE, JUNGLE],
	[DESERT, DESERT, DESERT, DESERT, DESERT],
];

const MIDDLE_BIOMES_VARIANT: Table = [
	[Some(ICE_SPIKES), None, Some(SNOWY_TAIGA), None, None],
	[Some(DAPPLED_FOREST), None, None, None, Some(OLD_GROWTH_PINE_TAIGA)],
	[Some(SUNFLOWER_PLAINS), None, None, Some(OLD_GROWTH_BIRCH_FOREST), None],
	[None, None, Some(PLAINS), Some(SPARSE_JUNGLE), Some(BAMBOO_JUNGLE)],
	[None, None, None, None, None],
];

const PLATEAU_BIOMES: [[Biome; 5]; 5] = [
	[SNOWY_PLAINS, SNOWY_PLAINS, SNOWY_PLAINS, SNOWY_TAIGA, SNOWY_TAIGA],
	[MEADOW, MEADOW, FOREST, TAIGA, OLD_GROWTH_SPRUCE_TAIGA],
	[MEADOW, MEADOW, MEADOW, MEADOW, PALE_GARDEN],
	[SAVANNA_PLATEAU, SAVANNA_PLATEAU, FOREST, FOREST, JUNGLE],
	[BADLANDS, BADLANDS, BADLANDS, WOODED_BADLANDS, WOODED_BADLANDS],
];

const PLATEAU_BIOMES_VARIANT: Table = [
	[Some(ICE_SPIKES), None, None, None, None],
	[Some(CHERRY_GROVE), None, Some(MEADOW), Some(MEADOW), Some(OLD_GROWTH_PINE_TAIGA)],
	[Some(CHERRY_GROVE), Some(CHERRY_GROVE), Some(FOREST), Some(BIRCH_FOREST), None],
	[None, None, None, None, None],
	[Some(ERODED_BADLANDS), Some(ERODED_BADLANDS), None, None, None],
];

const SHATTERED_BIOMES: Table = [
	all([WINDSWEPT_GRAVELLY_HILLS, WINDSWEPT_GRAVELLY_HILLS, WINDSWEPT_HILLS, WINDSWEPT_FOREST, WINDSWEPT_FOREST]),
	all([WINDSWEPT_GRAVELLY_HILLS, WINDSWEPT_GRAVELLY_HILLS, WINDSWEPT_HILLS, WINDSWEPT_FOREST, WINDSWEPT_FOREST]),
	all([WINDSWEPT_HILLS, WINDSWEPT_HILLS, WINDSWEPT_HILLS, WINDSWEPT_FOREST, WINDSWEPT_FOREST]),
	[None, None, None, None, None],
	[None, None, None, None, None],
];

type Entry = (ParameterPoint, Biome);

/// `OverworldBiomeBuilder`: the parameter ranges and the biome tables.
struct Builder {
	full_range: Parameter,
	temperatures: [Parameter; 5],
	humidities: [Parameter; 5],
	erosions: [Parameter; 7],
	frozen_range: Parameter,
	unfrozen_range: Parameter,
	mushroom_fields_continentalness: Parameter,
	deep_ocean_continentalness: Parameter,
	ocean_continentalness: Parameter,
	coast_continentalness: Parameter,
	inland_continentalness: Parameter,
	near_inland_continentalness: Parameter,
	mid_inland_continentalness: Parameter,
	far_inland_continentalness: Parameter,
	out: Vec<Entry>,
}

fn span(min: f32, max: f32) -> Parameter {
	Parameter::span(min, max)
}

fn join(min: Parameter, max: Parameter) -> Parameter {
	Parameter::join(min, max)
}

impl Builder {
	fn new() -> Self {
		let temperatures = [span(-1.0, -0.45), span(-0.45, -0.15), span(-0.15, 0.2), span(0.2, 0.55), span(0.55, 1.0)];
		Self {
			full_range: span(-1.0, 1.0),
			temperatures,
			humidities: [span(-1.0, -0.35), span(-0.35, -0.1), span(-0.1, 0.1), span(0.1, 0.3), span(0.3, 1.0)],
			erosions: [
				span(-1.0, -0.78),
				span(-0.78, -0.375),
				span(-0.375, -0.2225),
				span(-0.2225, 0.05),
				span(0.05, 0.45),
				span(0.45, 0.55),
				span(0.55, 1.0),
			],
			frozen_range: temperatures[0],
			unfrozen_range: join(temperatures[1], temperatures[4]),
			mushroom_fields_continentalness: span(-1.2, -1.05),
			deep_ocean_continentalness: span(-1.05, -0.455),
			ocean_continentalness: span(-0.455, -0.19),
			coast_continentalness: span(-0.19, -0.11),
			inland_continentalness: span(-0.11, 0.55),
			near_inland_continentalness: span(-0.11, 0.03),
			mid_inland_continentalness: span(0.03, 0.3),
			far_inland_continentalness: span(0.3, 1.0),
			out: Vec::new(),
		}
	}

	/// `addBiomes` (without the debug biomes).
	fn add_biomes(mut self) -> Vec<Entry> {
		self.add_off_coast_biomes();
		self.add_inland_biomes();
		self.add_underground_biomes();
		self.out
	}

	fn add_off_coast_biomes(&mut self) {
		let f = self.full_range;
		self.add_surface_biome(f, f, self.mushroom_fields_continentalness, f, f, 0.0, MUSHROOM_FIELDS);
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			self.add_surface_biome(temperature, f, self.deep_ocean_continentalness, f, f, 0.0, OCEANS[0][i]);
			self.add_surface_biome(temperature, f, self.ocean_continentalness, f, f, 0.0, OCEANS[1][i]);
		}
	}

	fn add_inland_biomes(&mut self) {
		self.add_mid_slice(span(-1.0, -0.93333334));
		self.add_high_slice(span(-0.93333334, -0.7666667));
		self.add_peaks(span(-0.7666667, -0.56666666));
		self.add_high_slice(span(-0.56666666, -0.4));
		self.add_mid_slice(span(-0.4, -0.26666668));
		self.add_low_slice(span(-0.26666668, -0.05));
		self.add_valleys(span(-0.05, 0.05));
		self.add_low_slice(span(0.05, 0.26666668));
		self.add_mid_slice(span(0.26666668, 0.4));
		self.add_high_slice(span(0.4, 0.56666666));
		self.add_peaks(span(0.56666666, 0.7666667));
		self.add_high_slice(span(0.7666667, 0.93333334));
		self.add_mid_slice(span(0.93333334, 1.0));
	}

	fn add_peaks(&mut self, weirdness: Parameter) {
		let (coast, near, mid, far) = (
			self.coast_continentalness,
			self.near_inland_continentalness,
			self.mid_inland_continentalness,
			self.far_inland_continentalness,
		);
		let e = self.erosions;
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			for j in 0..self.humidities.len() {
				let humidity = self.humidities[j];
				let middle = self.pick_middle_biome(i, j, weirdness);
				let middle_or_badlands_if_hot = self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness);
				let middle_or_badlands_if_hot_or_slope_if_cold = self.pick_middle_biome_or_badlands_if_hot_or_slope_if_cold(i, j, weirdness);
				let plateau = self.pick_plateau_biome(i, j, weirdness);
				let shattered = self.pick_shattered_biome(i, j, weirdness);
				let windswept_savanna = self.maybe_pick_windswept_savanna_biome(i, j, weirdness, shattered);
				let peak = self.pick_peak_biome(i, j, weirdness);
				let mut add = |c: Parameter, er: Parameter, biome: Biome| self.add_surface_biome(temperature, humidity, c, er, weirdness, 0.0, biome);
				add(join(coast, far), e[0], peak);
				add(join(coast, near), e[1], middle_or_badlands_if_hot_or_slope_if_cold);
				add(join(mid, far), e[1], peak);
				add(join(coast, near), join(e[2], e[3]), middle);
				add(join(mid, far), e[2], plateau);
				add(mid, e[3], middle_or_badlands_if_hot);
				add(far, e[3], plateau);
				add(join(coast, far), e[4], middle);
				add(join(coast, near), e[5], windswept_savanna);
				add(join(mid, far), e[5], shattered);
				add(join(coast, far), e[6], middle);
			}
		}
	}

	fn add_high_slice(&mut self, weirdness: Parameter) {
		let (coast, near, mid, far) = (
			self.coast_continentalness,
			self.near_inland_continentalness,
			self.mid_inland_continentalness,
			self.far_inland_continentalness,
		);
		let e = self.erosions;
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			for j in 0..self.humidities.len() {
				let humidity = self.humidities[j];
				let middle = self.pick_middle_biome(i, j, weirdness);
				let middle_or_badlands_if_hot = self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness);
				let middle_or_badlands_if_hot_or_slope_if_cold = self.pick_middle_biome_or_badlands_if_hot_or_slope_if_cold(i, j, weirdness);
				let plateau = self.pick_plateau_biome(i, j, weirdness);
				let shattered = self.pick_shattered_biome(i, j, weirdness);
				let windswept_savanna = self.maybe_pick_windswept_savanna_biome(i, j, weirdness, middle);
				let slope = self.pick_slope_biome(i, j, weirdness);
				let peak = self.pick_peak_biome(i, j, weirdness);
				let mut add = |c: Parameter, er: Parameter, biome: Biome| self.add_surface_biome(temperature, humidity, c, er, weirdness, 0.0, biome);
				add(coast, join(e[0], e[1]), middle);
				add(near, e[0], slope);
				add(join(mid, far), e[0], peak);
				add(near, e[1], middle_or_badlands_if_hot_or_slope_if_cold);
				add(join(mid, far), e[1], slope);
				add(join(coast, near), join(e[2], e[3]), middle);
				add(join(mid, far), e[2], plateau);
				add(mid, e[3], middle_or_badlands_if_hot);
				add(far, e[3], plateau);
				add(join(coast, far), e[4], middle);
				add(join(coast, near), e[5], windswept_savanna);
				add(join(mid, far), e[5], shattered);
				add(join(coast, far), e[6], middle);
			}
		}
	}

	fn add_mid_slice(&mut self, weirdness: Parameter) {
		let (coast, near, mid, far) = (
			self.coast_continentalness,
			self.near_inland_continentalness,
			self.mid_inland_continentalness,
			self.far_inland_continentalness,
		);
		let e = self.erosions;
		let t = self.temperatures;
		let f = self.full_range;
		self.add_surface_biome(f, f, coast, join(e[0], e[2]), weirdness, 0.0, STONY_SHORE);
		self.add_surface_biome(join(t[1], t[2]), f, join(near, far), e[6], weirdness, 0.0, SWAMP);
		self.add_surface_biome(join(t[3], t[4]), f, join(near, far), e[6], weirdness, 0.0, MANGROVE_SWAMP);
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			for j in 0..self.humidities.len() {
				let humidity = self.humidities[j];
				let middle = self.pick_middle_biome(i, j, weirdness);
				let middle_or_badlands_if_hot = self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness);
				let middle_or_badlands_if_hot_or_slope_if_cold = self.pick_middle_biome_or_badlands_if_hot_or_slope_if_cold(i, j, weirdness);
				let shattered = self.pick_shattered_biome(i, j, weirdness);
				let plateau = self.pick_plateau_biome(i, j, weirdness);
				let beach = self.pick_beach_biome(i, j);
				let windswept_savanna = self.maybe_pick_windswept_savanna_biome(i, j, weirdness, middle);
				let shattered_coast = self.pick_shattered_coast_biome(i, j, weirdness);
				let slope = self.pick_slope_biome(i, j, weirdness);
				let mut add = |c: Parameter, er: Parameter, biome: Biome| self.add_surface_biome(temperature, humidity, c, er, weirdness, 0.0, biome);
				add(join(near, far), e[0], slope);
				add(join(near, mid), e[1], middle_or_badlands_if_hot_or_slope_if_cold);
				add(
					far,
					e[1],
					if i == 0 {
						slope
					} else {
						plateau
					},
				);
				add(near, e[2], middle);
				add(mid, e[2], middle_or_badlands_if_hot);
				add(far, e[2], plateau);
				add(join(coast, near), e[3], middle);
				add(join(mid, far), e[3], middle_or_badlands_if_hot);
				if weirdness.max < 0 {
					add(coast, e[4], beach);
					add(join(near, far), e[4], middle);
				} else {
					add(join(coast, far), e[4], middle);
				}
				add(coast, e[5], shattered_coast);
				add(near, e[5], windswept_savanna);
				add(join(mid, far), e[5], shattered);
				if weirdness.max < 0 {
					add(coast, e[6], beach);
				} else {
					add(coast, e[6], middle);
				}
				if i == 0 {
					add(join(near, far), e[6], middle);
				}
			}
		}
	}

	fn add_low_slice(&mut self, weirdness: Parameter) {
		let (coast, near, mid, far) = (
			self.coast_continentalness,
			self.near_inland_continentalness,
			self.mid_inland_continentalness,
			self.far_inland_continentalness,
		);
		let e = self.erosions;
		let t = self.temperatures;
		let f = self.full_range;
		self.add_surface_biome(f, f, coast, join(e[0], e[2]), weirdness, 0.0, STONY_SHORE);
		self.add_surface_biome(join(t[1], t[2]), f, join(near, far), e[6], weirdness, 0.0, SWAMP);
		self.add_surface_biome(join(t[3], t[4]), f, join(near, far), e[6], weirdness, 0.0, MANGROVE_SWAMP);
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			for j in 0..self.humidities.len() {
				let humidity = self.humidities[j];
				let middle = self.pick_middle_biome(i, j, weirdness);
				let middle_or_badlands_if_hot = self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness);
				let middle_or_badlands_if_hot_or_slope_if_cold = self.pick_middle_biome_or_badlands_if_hot_or_slope_if_cold(i, j, weirdness);
				let beach = self.pick_beach_biome(i, j);
				let windswept_savanna = self.maybe_pick_windswept_savanna_biome(i, j, weirdness, middle);
				// New in 26.x: the coast at erosion 5 takes the shattered coast biome (it was the
				// beach).
				let shattered_coast = self.pick_shattered_coast_biome(i, j, weirdness);
				let mut add = |c: Parameter, er: Parameter, biome: Biome| self.add_surface_biome(temperature, humidity, c, er, weirdness, 0.0, biome);
				add(near, join(e[0], e[1]), middle_or_badlands_if_hot);
				add(join(mid, far), join(e[0], e[1]), middle_or_badlands_if_hot_or_slope_if_cold);
				add(near, join(e[2], e[3]), middle);
				add(join(mid, far), join(e[2], e[3]), middle_or_badlands_if_hot);
				add(coast, join(e[3], e[4]), beach);
				add(join(near, far), e[4], middle);
				add(coast, e[5], shattered_coast);
				add(near, e[5], windswept_savanna);
				add(join(mid, far), e[5], middle);
				add(coast, e[6], beach);
				if i == 0 {
					add(join(near, far), e[6], middle);
				}
			}
		}
	}

	fn add_valleys(&mut self, weirdness: Parameter) {
		let (coast, inland, near, mid, far) = (
			self.coast_continentalness,
			self.inland_continentalness,
			self.near_inland_continentalness,
			self.mid_inland_continentalness,
			self.far_inland_continentalness,
		);
		let e = self.erosions;
		let t = self.temperatures;
		let (f, frozen, unfrozen) = (self.full_range, self.frozen_range, self.unfrozen_range);
		let shore = weirdness.max < 0;
		self.add_surface_biome(
			frozen,
			f,
			coast,
			join(e[0], e[1]),
			weirdness,
			0.0,
			if shore {
				STONY_SHORE
			} else {
				FROZEN_RIVER
			},
		);
		self.add_surface_biome(
			unfrozen,
			f,
			coast,
			join(e[0], e[1]),
			weirdness,
			0.0,
			if shore {
				STONY_SHORE
			} else {
				RIVER
			},
		);
		self.add_surface_biome(frozen, f, near, join(e[0], e[1]), weirdness, 0.0, FROZEN_RIVER);
		self.add_surface_biome(unfrozen, f, near, join(e[0], e[1]), weirdness, 0.0, RIVER);
		self.add_surface_biome(frozen, f, join(coast, far), join(e[2], e[5]), weirdness, 0.0, FROZEN_RIVER);
		self.add_surface_biome(unfrozen, f, join(coast, far), join(e[2], e[5]), weirdness, 0.0, RIVER);
		self.add_surface_biome(frozen, f, coast, e[6], weirdness, 0.0, FROZEN_RIVER);
		self.add_surface_biome(unfrozen, f, coast, e[6], weirdness, 0.0, RIVER);
		self.add_surface_biome(join(t[1], t[2]), f, join(inland, far), e[6], weirdness, 0.0, SWAMP);
		self.add_surface_biome(join(t[3], t[4]), f, join(inland, far), e[6], weirdness, 0.0, MANGROVE_SWAMP);
		self.add_surface_biome(frozen, f, join(inland, far), e[6], weirdness, 0.0, FROZEN_RIVER);
		for i in 0..self.temperatures.len() {
			let temperature = self.temperatures[i];
			for j in 0..self.humidities.len() {
				let humidity = self.humidities[j];
				let middle_or_badlands_if_hot = self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness);
				self.add_surface_biome(temperature, humidity, join(mid, far), join(e[0], e[1]), weirdness, 0.0, middle_or_badlands_if_hot);
			}
		}
	}

	fn add_underground_biomes(&mut self) {
		let f = self.full_range;
		let e = self.erosions;
		self.add_underground_biome(f, f, span(0.8, 1.0), f, f, 0.0, DRIPSTONE_CAVES);
		self.add_underground_biome(f, span(0.7, 1.0), f, f, f, 0.0, LUSH_CAVES);
		self.add_underground_biome(
			f,
			f,
			join(self.coast_continentalness, self.inland_continentalness),
			join(e[5], e[6]),
			span(-1.1, -0.85),
			0.0,
			SULFUR_CAVES,
		);
		self.add_bottom_biome(f, f, f, join(e[0], e[1]), f, 0.0, DEEP_DARK);
	}

	fn pick_middle_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if weirdness.max < 0 {
			MIDDLE_BIOMES[i][j]
		} else {
			MIDDLE_BIOMES_VARIANT[i][j].unwrap_or(MIDDLE_BIOMES[i][j])
		}
	}

	fn pick_middle_biome_or_badlands_if_hot(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if i == 4 {
			self.pick_badlands_biome(j, weirdness)
		} else {
			self.pick_middle_biome(i, j, weirdness)
		}
	}

	fn pick_middle_biome_or_badlands_if_hot_or_slope_if_cold(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if i == 0 {
			self.pick_slope_biome(i, j, weirdness)
		} else {
			self.pick_middle_biome_or_badlands_if_hot(i, j, weirdness)
		}
	}

	fn maybe_pick_windswept_savanna_biome(&self, i: usize, j: usize, weirdness: Parameter, underlying: Biome) -> Biome {
		if i > 1 && j < 4 && weirdness.max >= 0 {
			WINDSWEPT_SAVANNA
		} else {
			underlying
		}
	}

	fn pick_shattered_coast_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		let beach_or_middle = if weirdness.max >= 0 {
			self.pick_middle_biome(i, j, weirdness)
		} else {
			self.pick_beach_biome(i, j)
		};
		self.maybe_pick_windswept_savanna_biome(i, j, weirdness, beach_or_middle)
	}

	fn pick_beach_biome(&self, i: usize, _j: usize) -> Biome {
		match i {
			0 => SNOWY_BEACH,
			4 => DESERT,
			_ => BEACH,
		}
	}

	fn pick_badlands_biome(&self, j: usize, weirdness: Parameter) -> Biome {
		if j < 2 {
			if weirdness.max < 0 {
				BADLANDS
			} else {
				ERODED_BADLANDS
			}
		} else if j < 3 {
			BADLANDS
		} else {
			WOODED_BADLANDS
		}
	}

	fn pick_plateau_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if weirdness.max >= 0
			&& let Some(variant) = PLATEAU_BIOMES_VARIANT[i][j]
		{
			return variant;
		}
		PLATEAU_BIOMES[i][j]
	}

	fn pick_peak_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if i <= 2 {
			if weirdness.max < 0 {
				JAGGED_PEAKS
			} else {
				FROZEN_PEAKS
			}
		} else if i == 3 {
			STONY_PEAKS
		} else {
			self.pick_badlands_biome(j, weirdness)
		}
	}

	fn pick_slope_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		if i >= 3 {
			self.pick_plateau_biome(i, j, weirdness)
		} else if j <= 1 {
			SNOWY_SLOPES
		} else {
			GROVE
		}
	}

	fn pick_shattered_biome(&self, i: usize, j: usize, weirdness: Parameter) -> Biome {
		SHATTERED_BIOMES[i][j].unwrap_or_else(|| self.pick_middle_biome(i, j, weirdness))
	}

	/// `addSurfaceBiome`: one entry at depth 0 and one at depth 1.
	#[allow(clippy::too_many_arguments)]
	fn add_surface_biome(&mut self, temperature: Parameter, humidity: Parameter, continentalness: Parameter, erosion: Parameter, weirdness: Parameter, offset: f32, biome: Biome) {
		for depth in [0.0, 1.0] {
			self.out
				.push((ParameterPoint::new(temperature, humidity, continentalness, erosion, Parameter::point(depth), weirdness, offset), biome));
		}
	}

	/// `addUndergroundBiome`: depth 0.2 to 0.9.
	#[allow(clippy::too_many_arguments)]
	fn add_underground_biome(&mut self, temperature: Parameter, humidity: Parameter, continentalness: Parameter, erosion: Parameter, weirdness: Parameter, offset: f32, biome: Biome) {
		self.out
			.push((ParameterPoint::new(temperature, humidity, continentalness, erosion, span(0.2, 0.9), weirdness, offset), biome));
	}

	/// `addBottomBiome`: depth 1.1.
	#[allow(clippy::too_many_arguments)]
	fn add_bottom_biome(&mut self, temperature: Parameter, humidity: Parameter, continentalness: Parameter, erosion: Parameter, weirdness: Parameter, offset: f32, biome: Biome) {
		self.out
			.push((ParameterPoint::new(temperature, humidity, continentalness, erosion, Parameter::point(1.1), weirdness, offset), biome));
	}
}

/// The entries of the preset `minecraft:overworld`, in the vanilla order.
pub fn overworld_parameters() -> Vec<(ParameterPoint, &'static str)> {
	Builder::new().add_biomes()
}

/// The parameter list of the preset `minecraft:overworld` with its search tree (made once).
pub fn overworld_parameter_list() -> &'static Arc<ParameterList<&'static str>> {
	static LIST: OnceLock<Arc<ParameterList<&'static str>>> = OnceLock::new();
	LIST.get_or_init(|| Arc::new(ParameterList::new(overworld_parameters())))
}

/// The six climate functions of the router (`NoiseRouter.createClimateSampler`).
struct ClimateSamplers {
	temperature: Arc<Sampler>,
	humidity: Arc<Sampler>,
	continentalness: Arc<Sampler>,
	erosion: Arc<Sampler>,
	depth: Arc<Sampler>,
	weirdness: Arc<Sampler>,
}

impl ClimateSamplers {
	fn all(&self) -> [&Arc<Sampler>; 6] {
		[&self.temperature, &self.humidity, &self.continentalness, &self.erosion, &self.depth, &self.weirdness]
	}
}

/// The overworld biome source (`MultiNoiseBiomeSource` with the preset `minecraft:overworld`) for
/// one world seed.
pub struct OverworldBiomeSource {
	samplers: ClimateSamplers,
	list: Arc<ParameterList<&'static str>>,
}

impl OverworldBiomeSource {
	pub fn new(noise: &mut OverworldNoise) -> Self {
		let router = noise.router.clone();
		Self {
			samplers: ClimateSamplers {
				temperature: noise.sampler(&router.temperature),
				humidity: noise.sampler(&router.vegetation),
				continentalness: noise.sampler(&router.continents),
				erosion: noise.sampler(&router.erosion),
				depth: noise.sampler(&router.depth),
				weirdness: noise.sampler(&router.ridges),
			},
			list: overworld_parameter_list().clone(),
		}
	}

	/// A biome source for the default overworld preset of a seed.
	pub fn for_seed(seed: i64) -> Self {
		Self::new(&mut OverworldNoise::new(seed, OverworldPreset::Default))
	}

	/// `Climate.Sampler.sample`: the climate at a quart position, with the point path.
	pub fn sample(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> TargetPoint {
		self.sample_with_context(&mut SamplerContext::uncached(), quart_x, quart_y, quart_z)
	}

	fn sample_with_context(&self, context: &mut SamplerContext, quart_x: i32, quart_y: i32, quart_z: i32) -> TargetPoint {
		let (x, y, z) = (quart_x << 2, quart_y << 2, quart_z << 2);
		let [t, h, c, e, d, w] = self.samplers.all().map(|s| s.sample(context, x, y, z));
		TargetPoint::new(t, h, c, e, d, w)
	}

	/// Keep the density caches and climate tree's last result for a single biome search.
	pub(super) fn locate_sampler(&self) -> impl FnMut(i32, i32, i32) -> &'static str + '_ {
		let mut context = SamplerContext::cached();
		let mut last = None;
		move |x, y, z| self.list.find_value(&self.sample_with_context(&mut context, x, y, z), &mut last)
	}

	/// `MultiNoiseBiomeSource.getNoiseBiome(TargetPoint)`.
	pub fn biome(&self, target: &TargetPoint) -> &'static str {
		self.list.find_value(target, &mut None)
	}

	/// The biome at a quart position, with the point path (the path of `getNoiseBiome` outside
	/// chunk generation, for example `/locate biome`).
	pub fn biome_at(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> &'static str {
		self.biome(&self.sample(quart_x, quart_y, quart_z))
	}

	/// The biomes of a horizontal area of quarts at one quart Y, in the order X, then Z (X changes
	/// fastest), with the volume path. The volume path gives the same climate as the point path.
	///
	/// The tree search keeps its last result through the area, as one vanilla search on one thread
	/// does (`Climate.RTree.lastResult`): a point at the same distance from two biomes gets the last
	/// one. The ring positions of the strongholds need this.
	pub fn biomes_area(&self, min_quart_x: i32, quart_y: i32, min_quart_z: i32, size_x: i32, size_z: i32) -> Vec<&'static str> {
		if size_x <= 0 || size_z <= 0 {
			return Vec::new();
		}
		let volume = DensityVolume::with_steps(size_x, 1, size_z, min_quart_x << 2, quart_y << 2, min_quart_z << 2, 4, 4, 4);
		let mut context = SamplerContext::cached();
		let buffers = self.samplers.all().map(|s| {
			let mut buffer = vec![0.0f32; volume.size()];
			s.sample_volume(&mut context, &mut buffer, &volume);
			buffer
		});
		let mut out = Vec::with_capacity(volume.size());
		let mut last = None;
		for z in 0..size_z {
			for x in 0..size_x {
				let index = volume.index(x, 0, z);
				let [t, h, c, e, d, w] = buffers.each_ref().map(|b| b[index]);
				out.push(*self.list.find_value(&TargetPoint::new(t, h, c, e, d, w), &mut last));
			}
		}
		out
	}

	/// The biomes that the source can give (`possibleBiomes`), each one time.
	pub fn possible_biomes(&self) -> &'static [&'static str] {
		static BIOMES: OnceLock<Vec<&'static str>> = OnceLock::new();
		BIOMES.get_or_init(|| {
			let mut out: Vec<&'static str> = Vec::new();
			for (_, biome) in overworld_parameter_list().values() {
				if !out.contains(biome) {
					out.push(biome);
				}
			}
			out
		})
	}

	/// The biomes of a chunk (`ChunkGenerator.doCreateBiomes`), as one name for each 4 x 4 x 4
	/// cell in the order Y, Z, X (X changes fastest), from `min_y` up. `height` is the height of
	/// the dimension (a multiple of 16).
	pub fn chunk_biomes(&self, pos: ChunkPos, min_y: i32, height: i32) -> Vec<&'static str> {
		let (min_qx, min_qy, min_qz) = (pos.x * 4, min_y >> 2, pos.z * 4);
		let size_y = height >> 2;
		let volume = DensityVolume::with_steps(4, size_y, 4, min_qx << 2, min_qy << 2, min_qz << 2, 4, 4, 4);
		let mut context = SamplerContext::cached();
		let buffers = self.samplers.all().map(|s| {
			let mut buffer = vec![0.0f32; volume.size()];
			s.sample_volume(&mut context, &mut buffer, &volume);
			buffer
		});

		let mut out = vec![""; (16 * size_y) as usize];
		// Reuse the previous search within the column. Starting each column fresh keeps
		// tie results independent of the other chunks scheduled on this worker.
		let mut last = None;
		// `ChunkAccess.fillBiomesFromNoise`: each section from the bottom, and in a section the
		// order X, Y, Z.
		for section in 0..size_y / 4 {
			for dx in 0..4 {
				for dy in 0..4 {
					for dz in 0..4 {
						let qy = section * 4 + dy;
						let index = volume.index(dx, qy, dz);
						let [t, h, c, e, d, w] = buffers.each_ref().map(|b| b[index]);
						let biome = self.list.find_value(&TargetPoint::new(t, h, c, e, d, w), &mut last);
						out[((qy * 4 + dz) * 4 + dx) as usize] = biome;
					}
				}
			}
		}
		out
	}

	/// Set the biomes of a chunk. The chunk must start at a multiple of 16 on Y.
	pub fn fill_chunk(&self, pos: ChunkPos, chunk: &mut Chunk, min_y: i32, height: i32) {
		let biomes = self.chunk_biomes(pos, min_y, height);
		let mut ids = std::collections::HashMap::new();
		for (i, name) in biomes.iter().enumerate() {
			let i = i as i32;
			let (qx, qz, qy) = (i & 3, (i >> 2) & 3, i >> 4);
			let id = *ids.entry(*name).or_insert_with(|| biome_id(name));
			chunk.set_biome((qx * 4) as u8, min_y + qy * 4, (qz * 4) as u8, id);
		}
	}
}

/// An entry as `<min> <max>` of each parameter and the offset (the form of `biomeparams`).
pub fn parameter_text(p: &ParameterPoint) -> String {
	let mut s = String::new();
	for r in [p.temperature, p.humidity, p.continentalness, p.erosion, p.depth, p.weirdness] {
		s.push_str(&format!("{} {} ", r.min, r.max));
	}
	s.push_str(&p.offset.to_string());
	s
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The biomes stage of `StageDump.java` for the seed 12345, at the center chunk of each
	/// overworld reference area: `chunk <x> <z> biomes`, `palette <biome> ...`, and
	/// `data <index>[*<count>] ...` (the cells in the order Y, Z, X).
	const BIOMES: &str = include_str!("testdata/biomes_26.3_12345.txt");

	#[test]
	fn chunk_biomes_match_vanilla() {
		let source = OverworldBiomeSource::for_seed(12345);
		let mut lines = BIOMES.lines();
		let mut chunks = 0;
		while let Some(head) = lines.next() {
			let words: Vec<&str> = head.split(' ').collect();
			let pos = ChunkPos::new(words[1].parse().unwrap(), words[2].parse().unwrap());
			let palette: Vec<&str> = lines.next().unwrap().strip_prefix("palette ").unwrap().split(' ').collect();
			let mut want = Vec::new();
			for token in lines.next().unwrap().strip_prefix("data ").unwrap().split(' ') {
				let (index, count) = token.split_once('*').unwrap_or((token, "1"));
				want.extend(std::iter::repeat_n(palette[index.parse::<usize>().unwrap()], count.parse().unwrap()));
			}
			assert_eq!(source.chunk_biomes(pos, -64, 384), want, "chunk {pos:?}");
			chunks += 1;
		}
		assert_eq!(chunks, 13);
	}

	#[test]
	fn the_list_has_each_overworld_biome() {
		let list = overworld_parameters();
		assert_eq!(list.len(), 7594);
		let names: std::collections::HashSet<_> = list.iter().map(|(_, b)| *b).collect();
		assert_eq!(names.len(), 56);
		for name in names {
			assert_eq!(endstone::instance::generator::biome_name(biome_id(name)), Some(name), "{name} is not in the biome registry");
		}
		// When the `biomeparams` hash does not match, write the list to a file and compare it
		// with a dump of the vanilla list (the same line form).
		if let Ok(path) = std::env::var("ENDSTONE_DUMP_BIOME_PARAMETERS") {
			let text: String = list
				.iter()
				.map(|(p, b)| {
					format!(
						"{b} {}
",
						parameter_text(p)
					)
				})
				.collect();
			std::fs::write(path, text).unwrap();
		}
	}
}
