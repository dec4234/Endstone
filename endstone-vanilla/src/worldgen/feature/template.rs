//! The features that place structure templates: `fossil` (`FossilFeature`) and `template`
//! (`TemplateFeature`, the desert well and the sulfur springs). The templates come from the
//! generator (`Region::templates`). Without them, these features draw their first random values
//! and place nothing.
//!
//! Both features give the placement their own random (`StructurePlaceSettings.setRandom`), so
//! the palette, the processors, and the loot seeds draw from the random of the feature.

use super::{HeightmapType, Region};
use crate::worldgen::random::{RandomSource, WorldgenRandom};
use crate::worldgen::structure::pools::PROCESSOR_LISTS;
use crate::worldgen::structure::processor::{PlaceSettings, Processor, place_in_world};
use crate::worldgen::structure::template::StructureTemplate;
use crate::worldgen::structure::{BoundingBox, Direction, Mirror, Rotation, template_box};
use endstone::instance::block::{block_name, is_air};

/// A processor list of the data pack by name. A name that is not in the list gives no
/// processors.
pub fn processor_list(name: &str) -> &'static [Processor] {
	PROCESSOR_LISTS.iter().find(|(n, _)| *n == name).map_or(&[], |(_, list)| *list)
}

/// `StructureTemplate.getSize(rotation)`.
fn rotated_size(template: &StructureTemplate, rotation: Rotation) -> (i32, i32, i32) {
	let (x, y, z) = template.size;
	match rotation {
		Rotation::Clockwise90 | Rotation::Counterclockwise90 => (z, y, x),
		Rotation::None | Rotation::Clockwise180 => (x, y, z),
	}
}

/// `StructureTemplate.getZeroPositionWithTransform(pos, mirror, rotation, sizeX, sizeZ)`.
fn zero_position(pos: (i32, i32, i32), mirror: Mirror, rotation: Rotation, size_x: i32, size_z: i32) -> (i32, i32, i32) {
	let (size_x, size_z) = (size_x - 1, size_z - 1);
	let mx = if mirror == Mirror::FrontBack {
		size_x
	} else {
		0
	};
	let mz = if mirror == Mirror::LeftRight {
		size_z
	} else {
		0
	};
	let (dx, dz) = match rotation {
		Rotation::None => (mx, mz),
		Rotation::Clockwise90 => (size_z - mz, mx),
		Rotation::Clockwise180 => (size_x - mx, size_z - mz),
		Rotation::Counterclockwise90 => (mz, size_x - mx),
	};
	(pos.0 + dx, pos.1, pos.2 + dz)
}

/// `FossilFeature.countEmptyCorners`: the corners of the box that are air, water, or lava.
fn count_empty_corners(region: &Region, b: &BoundingBox) -> i32 {
	let mut count = 0;
	for x in [b.min_x, b.max_x] {
		for y in [b.min_y, b.max_y] {
			for z in [b.min_z, b.max_z] {
				let state = region.block(x, y, z);
				if is_air(state) || matches!(block_name(state), Some("minecraft:water" | "minecraft:lava")) {
					count += 1;
				}
			}
		}
	}
	count
}

/// `fossil`: a fossil template and its overlay (the ores) in the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Fossil {
	/// `fossil_structures`.
	pub fossils: Vec<&'static str>,
	/// `overlay_structures`, one for each fossil.
	pub overlays: Vec<&'static str>,
	pub fossil_processors: &'static [Processor],
	pub overlay_processors: &'static [Processor],
	/// `max_empty_corners_allowed`.
	pub max_empty_corners: i32,
}

impl Fossil {
	/// `FossilFeature.place`.
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
		let rotation = Rotation::random(random);
		if self.fossils.is_empty() {
			return false;
		}
		let index = random.next_int_bounded(self.fossils.len() as i32) as usize;
		let Some(templates) = region.templates() else { return false };
		let (Some(fossil), Some(overlay)) = (templates.get(self.fossils[index]), self.overlays.get(index).and_then(|o| templates.get(o))) else {
			return false;
		};
		let (chunk_x, chunk_z) = (origin.0 >> 4, origin.2 >> 4);
		let chunk_box = BoundingBox::new(
			chunk_x * 16 - 16,
			region.min_y(),
			chunk_z * 16 - 16,
			chunk_x * 16 + 15 + 16,
			region.min_y() + region.height() - 1,
			chunk_z * 16 + 15 + 16,
		);
		let size = rotated_size(&fossil, rotation);
		let start = (origin.0 - size.0 / 2, origin.1, origin.2 - size.2 / 2);
		let mut y = origin.1;
		for dx in 0..size.0 {
			for dz in 0..size.2 {
				y = y.min(region.height_at(HeightmapType::OceanFloorWg, start.0 + dx, start.2 + dz));
			}
		}
		let y = (y - 15 - random.next_int_bounded(10)).max(region.min_y() + 10);
		let zero = zero_position((start.0, y, start.2), Mirror::None, rotation, fossil.size.0, fossil.size.2);
		let mut settings = PlaceSettings {
			rotation,
			bounding_box: Some(chunk_box),
			shared_random: true,
			..PlaceSettings::default()
		};
		let fossil_box = template_box(zero, rotation, settings.pivot, settings.mirror, fossil.size);
		if count_empty_corners(region, &fossil_box) > self.max_empty_corners {
			return false;
		}
		settings.processors = self.fossil_processors.to_vec();
		place_in_world(region, &fossil, zero, zero, &settings, random);
		settings.processors = self.overlay_processors.to_vec();
		place_in_world(region, &overlay, zero, zero, &settings, random);
		true
	}
}

/// A template of a `template` feature (`TemplateEntry`): the location and the rotations that
/// it can have.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateEntry {
	pub location: &'static str,
	pub rotations: Vec<Rotation>,
	pub weight: i32,
}

/// `template`: one template of a weighted list, centered on the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
	pub templates: Vec<TemplateEntry>,
	pub processors: &'static [Processor],
}

/// `TemplateFeature.getRotatedOffset`: half the size on the axis, toward the negative side of
/// the axis after the rotation.
fn rotated_offset(rotation: Rotation, negative: Direction, half: i32) -> (i32, i32) {
	let (dx, dz) = rotation.rotate(negative).step();
	(dx * half, dz * half)
}

impl Template {
	/// `WeightedList.getRandomOrThrow`.
	fn pick(&self, random: &mut impl RandomSource) -> Option<&TemplateEntry> {
		let total: i32 = self.templates.iter().map(|t| t.weight).sum();
		if total <= 0 {
			return None;
		}
		let mut selection = random.next_int_bounded(total);
		for entry in &self.templates {
			if selection < entry.weight {
				return Some(entry);
			}
			selection -= entry.weight;
		}
		None
	}

	/// `TemplateFeature.place`.
	pub fn place(&self, region: &mut Region, random: &mut WorldgenRandom, origin: (i32, i32, i32)) -> bool {
		let Some(entry) = self.pick(random) else { return false };
		if entry.rotations.is_empty() {
			return false;
		}
		let rotation = entry.rotations[random.next_int_bounded(entry.rotations.len() as i32) as usize];
		let Some(template) = region.templates().and_then(|t| t.get(entry.location)) else {
			return false;
		};
		let (xx, xz) = rotated_offset(rotation, Direction::West, template.size.0 / 2);
		let (zx, zz) = rotated_offset(rotation, Direction::North, template.size.2 / 2);
		let pos = (origin.0 + xx + zx, origin.1, origin.2 + xz + zz);
		let settings = PlaceSettings {
			rotation,
			shared_random: true,
			processors: self.processors.to_vec(),
			..PlaceSettings::default()
		};
		place_in_world(region, &template, pos, pos, &settings, random)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn zero_position_matches_vanilla() {
		// `getZeroPositionWithTransform` with a 5 x 7 template and no mirror.
		let pos = (10, 20, 30);
		assert_eq!(zero_position(pos, Mirror::None, Rotation::None, 5, 7), (10, 20, 30));
		assert_eq!(zero_position(pos, Mirror::None, Rotation::Clockwise90, 5, 7), (16, 20, 30));
		assert_eq!(zero_position(pos, Mirror::None, Rotation::Clockwise180, 5, 7), (14, 20, 36));
		assert_eq!(zero_position(pos, Mirror::None, Rotation::Counterclockwise90, 5, 7), (10, 20, 34));
	}

	#[test]
	fn rotated_offset_points_to_the_negative_side() {
		assert_eq!(rotated_offset(Rotation::None, Direction::West, 2), (-2, 0));
		assert_eq!(rotated_offset(Rotation::Clockwise90, Direction::West, 2), (0, -2));
		assert_eq!(rotated_offset(Rotation::Clockwise180, Direction::North, 3), (0, 3));
	}

	/// The fossils and the desert well on a flat world (stone, or sand for the desert well, below
	/// Y 64 and air above), placed at (8, 64, 8) with 3 seeds: the result, the count and the FNV
	/// hash of the changed blocks, and the next random value. The vanilla values come from
	/// `TemplateOracle.java` (the harness of the F5 cave oracle with a structure template manager).
	/// The test needs the vanilla server jar of `worldgen_reference fetch`.
	#[test]
	#[ignore]
	fn template_features_match_vanilla() {
		use crate::worldgen::carver::GenerationContext;
		use crate::worldgen::feature::{ProtoChunk, overworld::overworld_placed_features};
		use crate::worldgen::random::{Random, XoroshiroRandom};
		use crate::worldgen::structure::template::StructureTemplates;
		use endstone::instance::block::default_state;
		use endstone::instance::dimension::DimensionType;
		use endstone::{Chunk, ChunkPos};

		let jar = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/worldgen-reference/26.3/server.jar");
		let templates = StructureTemplates::from_jar(&jar).expect("the vanilla server jar");
		let cases: [(&str, &str, [(bool, i32, u64, i32); 3]); 3] = [
			(
				"minecraft:fossil_upper",
				"minecraft:stone",
				[
					(true, 114, 0x6e47c7583b5dffbb, 591038567),
					(true, 88, 0x35d0712d83141bff, 635045445),
					(true, 29, 0xfe6dabb997bb72d0, -1424893584),
				],
			),
			(
				"minecraft:fossil_lower",
				"minecraft:stone",
				[
					(true, 114, 0xa521ddb62423070b, 591038567),
					(true, 88, 0x9ea8ab6e725150b7, 635045445),
					(true, 29, 0x023b227ea48b5ac8, -1424893584),
				],
			),
			(
				"minecraft:desert_well",
				"minecraft:sand",
				[
					(true, 108, 0x40d1a95414a23a16, 1276054256),
					(true, 108, 0x412a5196ee7568be, -1199690356),
					(true, 108, 0xcdaec40f75ae81db, -1396342099),
				],
			),
		];
		for (key, ground, expected) in cases {
			let ground = default_state(ground).expect("ground block");
			let air = default_state("minecraft:air").unwrap_or(0);
			let base = |y: i32| {
				if y < 64 {
					ground
				} else {
					air
				}
			};
			let mut chunks = Vec::new();
			for cz in -1..=1 {
				for cx in -1..=1 {
					let mut chunk = Chunk::new(
						ChunkPos {
							x: cx,
							z: cz,
						},
						&DimensionType::OVERWORLD,
					);
					for z in 0..16 {
						for x in 0..16 {
							for y in -64..64 {
								chunk.set_block(x, y, z, ground);
							}
						}
					}
					chunks.push(chunk);
				}
			}
			let feature = overworld_placed_features().iter().find(|f| f.key == key).expect("placed feature");
			for (seed, expected) in [12345, 1001, -42].into_iter().zip(expected) {
				let mut random = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(seed)));
				let mut region = Region {
					center: ChunkPos {
						x: 0,
						z: 0,
					},
					chunks: chunks.iter().cloned().map(ProtoChunk::new).collect(),
					seed: 0,
					zoom_seed: 0,
					min_y: -64,
					height: 384,
					context: GenerationContext {
						min_y: -64,
						height: 384,
					},
					uncached_biome: &|_, _, _| 0,
					random: None,
					templates: Some(&templates),
				};
				let result = feature.feature.place(&mut region, &mut random, (8, 64, 8));
				let mut hash = 0xcbf29ce484222325u64;
				let mut count = 0;
				for x in -16..32 {
					for y in -64..320 {
						for z in -16..32 {
							let state = region.block(x, y, z);
							if state != base(y) {
								count += 1;
								for value in [x, y, z, state] {
									hash = (hash ^ value as u64).wrapping_mul(0x100000001b3);
								}
							}
						}
					}
				}
				assert_eq!((result, count, hash, random.next_int()), expected, "{key}, seed {seed}");
			}
		}
	}

	#[test]
	fn fossil_processor_lists_exist() {
		for name in ["minecraft:fossil_rot", "minecraft:fossil_coal", "minecraft:fossil_diamonds"] {
			assert!(!processor_list(name).is_empty(), "{name}");
		}
		assert!(processor_list("minecraft:missing").is_empty());
	}
}
