//! `EndCityPieces` of vanilla 26.3: the section generators of the end cities (the house tower,
//! the tower, the bridges, and the fat tower), with the collision check of `recursiveChildren`.
//! The shulkers and the elytra item frame are entities (milestone F8).

use super::processor::{IGNORE_STRUCTURE_AND_AIR, IGNORE_STRUCTURE_BLOCK, PlaceSettings};
use super::template::StructureTemplates;
use super::templates::{Kind, TemplatePiece};
use super::{BoundingBox, Direction, Rotation, transform};
use crate::worldgen::feature::Region;
use crate::worldgen::random::RandomSource;
use scaffolding_core::instance::block::block_name;

/// The section generators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Generator {
	HouseTower,
	Tower,
	TowerBridge,
	FatTower,
}

/// The template manager and the state of one generation.
struct Context<'a> {
	templates: &'a StructureTemplates,
	/// `TOWER_BRIDGE_GENERATOR.shipCreated`.
	ship_created: bool,
	/// The first template that is missing.
	missing: Option<String>,
}

impl Context<'_> {
	/// `new EndCityPiece(name, position, rotation, overwrite)`.
	fn piece(&mut self, name: &str, position: (i32, i32, i32), rotation: Rotation, overwrite: bool) -> TemplatePiece {
		let location = format!("minecraft:end_city/{name}");
		let settings = PlaceSettings {
			rotation,
			processors: vec![if overwrite {
				IGNORE_STRUCTURE_BLOCK
			} else {
				IGNORE_STRUCTURE_AND_AIR
			}],
			..PlaceSettings::default()
		};
		let template = match self.templates.get(&location) {
			Some(t) => t,
			None => {
				self.missing.get_or_insert(location.clone());
				std::sync::Arc::new(super::template::StructureTemplate {
					size: (1, 1, 1),
					blocks: Vec::new(),
					palettes: 0,
					jigsaws: Vec::new(),
					palette_jigsaws: Vec::new(),
					entities: Vec::new(),
				})
			}
		};
		TemplatePiece::new(&location, template, settings, position, Kind::EndCity, 0)
	}

	/// `addPiece`: a child at the connection of its parent.
	fn add(&mut self, parent: &TemplatePiece, offset: (i32, i32, i32), name: &str, rotation: Rotation, overwrite: bool) -> TemplatePiece {
		let mut child = self.piece(name, parent.position, rotation, overwrite);
		let a = transform(offset, parent.settings.mirror, parent.settings.rotation, parent.settings.pivot);
		let b = transform((0, 0, 0), child.settings.mirror, child.settings.rotation, child.settings.pivot);
		let (dx, dy, dz) = (a.0 - b.0, a.1 - b.1, a.2 - b.2);
		child.base.bounding_box = child.base.bounding_box.moved(dx, dy, dz);
		child.position = (child.position.0 + dx, child.position.1 + dy, child.position.2 + dz);
		child
	}

	/// `recursiveChildren`.
	fn recursive_children(&mut self, generator: Generator, depth: i32, parent: &TemplatePiece, offset: (i32, i32, i32), pieces: &mut Vec<TemplatePiece>, random: &mut impl RandomSource) -> bool {
		if depth > 8 {
			return false;
		}
		let mut children = Vec::new();
		if !self.generate(generator, depth, parent, offset, &mut children, random) {
			return false;
		}
		let tag = random.next_int();
		let mut collision = false;
		for child in &mut children {
			child.base.gen_depth = tag;
			if let Some(hit) = pieces.iter().find(|p| p.base.bounding_box.intersects(&child.base.bounding_box))
				&& hit.base.gen_depth != parent.base.gen_depth
			{
				collision = true;
				break;
			}
		}
		if collision {
			return false;
		}
		pieces.extend(children);
		true
	}

	/// `SectionGenerator.generate`.
	fn generate(&mut self, generator: Generator, depth: i32, parent: &TemplatePiece, offset: (i32, i32, i32), pieces: &mut Vec<TemplatePiece>, random: &mut impl RandomSource) -> bool {
		let rotation = parent.settings.rotation;
		match generator {
			Generator::HouseTower => {
				if depth > 8 {
					return false;
				}
				let mut last = self.add(parent, offset, "base_floor", rotation, true);
				pieces.push(last.clone());
				match random.next_int_bounded(3) {
					0 => pieces.push(self.add(&last, (-1, 4, -1), "base_roof", rotation, true)),
					1 => {
						last = self.add(&last, (-1, 0, -1), "second_floor_2", rotation, false);
						pieces.push(last.clone());
						last = self.add(&last, (-1, 8, -1), "second_roof", rotation, false);
						pieces.push(last.clone());
						self.recursive_children(Generator::Tower, depth + 1, &last, (0, 0, 0), pieces, random);
					}
					_ => {
						last = self.add(&last, (-1, 0, -1), "second_floor_2", rotation, false);
						pieces.push(last.clone());
						last = self.add(&last, (-1, 4, -1), "third_floor_2", rotation, false);
						pieces.push(last.clone());
						last = self.add(&last, (-1, 8, -1), "third_roof", rotation, true);
						pieces.push(last.clone());
						self.recursive_children(Generator::Tower, depth + 1, &last, (0, 0, 0), pieces, random);
					}
				}
				true
			}
			Generator::Tower => {
				let dx = 3 + random.next_int_bounded(2);
				let dz = 3 + random.next_int_bounded(2);
				let mut last = self.add(parent, (dx, -3, dz), "tower_base", rotation, true);
				pieces.push(last.clone());
				last = self.add(&last, (0, 7, 0), "tower_piece", rotation, true);
				pieces.push(last.clone());
				let mut bridge = (random.next_int_bounded(3) == 0).then(|| last.clone());
				let height = 1 + random.next_int_bounded(3);
				for i in 0..height {
					last = self.add(&last, (0, 4, 0), "tower_piece", rotation, true);
					pieces.push(last.clone());
					if i < height - 1 && random.next_bool() {
						bridge = Some(last.clone());
					}
				}
				if let Some(bridge) = bridge {
					for (turn, at) in [
						(Rotation::None, (1, -1, 0)),
						(Rotation::Clockwise90, (6, -1, 1)),
						(Rotation::Counterclockwise90, (0, -1, 5)),
						(Rotation::Clockwise180, (5, -1, 6)),
					] {
						if random.next_bool() {
							let start = self.add(&bridge, at, "bridge_end", rotation.then(turn), true);
							pieces.push(start.clone());
							self.recursive_children(Generator::TowerBridge, depth + 1, &start, (0, 0, 0), pieces, random);
						}
					}
					pieces.push(self.add(&last, (-1, 4, -1), "tower_top", rotation, true));
				} else {
					if depth != 7 {
						return self.recursive_children(Generator::FatTower, depth + 1, &last, (0, 0, 0), pieces, random);
					}
					pieces.push(self.add(&last, (-1, 4, -1), "tower_top", rotation, true));
				}
				true
			}
			Generator::TowerBridge => {
				let length = random.next_int_bounded(4) + 1;
				let mut last = self.add(parent, (0, 0, -4), "bridge_piece", rotation, true);
				last.base.gen_depth = -1;
				pieces.push(last.clone());
				let mut next_y = 0;
				for _ in 0..length {
					if random.next_bool() {
						last = self.add(&last, (0, next_y, -4), "bridge_piece", rotation, true);
						pieces.push(last.clone());
						next_y = 0;
					} else {
						last = if random.next_bool() {
							self.add(&last, (0, next_y, -4), "bridge_steep_stairs", rotation, true)
						} else {
							self.add(&last, (0, next_y, -8), "bridge_gentle_stairs", rotation, true)
						};
						pieces.push(last.clone());
						next_y = 4;
					}
				}
				if !self.ship_created && random.next_int_bounded(10 - depth) == 0 {
					let x = -8 + random.next_int_bounded(8);
					let z = -70 + random.next_int_bounded(10);
					pieces.push(self.add(&last, (x, next_y, z), "ship", rotation, true));
					self.ship_created = true;
				} else if !self.recursive_children(Generator::HouseTower, depth + 1, &last, (-3, next_y + 1, -11), pieces, random) {
					return false;
				}
				let mut end = self.add(&last, (4, next_y, 0), "bridge_end", rotation.then(Rotation::Clockwise180), true);
				end.base.gen_depth = -1;
				pieces.push(end);
				true
			}
			Generator::FatTower => {
				let mut last = self.add(parent, (-3, 4, -3), "fat_tower_base", rotation, true);
				pieces.push(last.clone());
				last = self.add(&last, (0, 4, 0), "fat_tower_middle", rotation, true);
				pieces.push(last.clone());
				let mut i = 0;
				while i < 2 && random.next_int_bounded(3) != 0 {
					last = self.add(&last, (0, 8, 0), "fat_tower_middle", rotation, true);
					pieces.push(last.clone());
					for (turn, at) in [
						(Rotation::None, (4, -1, 0)),
						(Rotation::Clockwise90, (12, -1, 4)),
						(Rotation::Counterclockwise90, (0, -1, 8)),
						(Rotation::Clockwise180, (8, -1, 12)),
					] {
						if random.next_bool() {
							let start = self.add(&last, at, "bridge_end", rotation.then(turn), true);
							pieces.push(start.clone());
							self.recursive_children(Generator::TowerBridge, depth + 1, &start, (0, 0, 0), pieces, random);
						}
					}
					i += 1;
				}
				pieces.push(self.add(&last, (-2, 8, -2), "fat_tower_top", rotation, true));
				true
			}
		}
	}
}

/// `EndCityPieces.startHouseTower`. The error is the first missing template.
pub fn generate(templates: Option<&StructureTemplates>, origin: (i32, i32, i32), rotation: Rotation, random: &mut impl RandomSource) -> Result<Vec<TemplatePiece>, String> {
	let Some(templates) = templates else {
		return Err("minecraft:end_city/base_floor".to_string());
	};
	let mut ctx = Context {
		templates,
		ship_created: false,
		missing: None,
	};
	let mut pieces = Vec::new();
	let mut last = ctx.piece("base_floor", origin, rotation, true);
	pieces.push(last.clone());
	last = ctx.add(&last, (-1, 0, -1), "second_floor_1", rotation, false);
	pieces.push(last.clone());
	last = ctx.add(&last, (-1, 4, -1), "third_floor_1", rotation, false);
	pieces.push(last.clone());
	last = ctx.add(&last, (-1, 8, -1), "third_roof", rotation, true);
	pieces.push(last.clone());
	ctx.recursive_children(Generator::Tower, 1, &last, (0, 0, 0), &mut pieces, random);
	match ctx.missing {
		Some(missing) => Err(missing),
		None => Ok(pieces),
	}
}

/// `EndCityPiece.handleDataMarker`: the loot table of a chest in the chunk box, the shulkers,
/// and the item frame with the elytra.
pub fn handle_data_marker(marker: &str, (x, y, z): (i32, i32, i32), rotation: Rotation, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox) {
	if marker.starts_with("Chest") {
		if chunk_box.is_inside(x, y - 1, z)
			&& matches!(
				block_name(region.block(x, y - 1, z)),
				Some("minecraft:chest" | "minecraft:trapped_chest" | "minecraft:barrel" | "minecraft:shulker_box")
			) {
			region.set_loot_table(x, y - 1, z, random, "minecraft:chests/end_city_treasure");
		}
	} else if chunk_box.is_inside(x, y, z) {
		if marker.starts_with("Sentry") {
			region.add_entity_of("minecraft:shulker", f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5, false);
		} else if marker.starts_with("Elytra")
			&& let Some(frame) = elytra_frame((x, y, z), rotation.rotate(Direction::South))
		{
			region.add_entity(frame);
		}
	}
}

/// `new ItemFrame(level, pos, facing)` with an elytra: the frame hangs on the block behind it, at
/// the center of the block face.
fn elytra_frame((x, y, z): (i32, i32, i32), facing: Direction) -> Option<scaffolding_core::instance::chunk::GeneratedEntity> {
	use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtIntArray, NbtTag};
	let (dx, dz) = facing.step();
	// `HangingEntity.recalculateBoundingBox`: the center moves 0.5 toward the wall, less half of
	// the depth of the frame (1/16).
	let offset = 0.5 - 1.0 / 32.0;
	let position = scaffolding_core::Vec3::new(f64::from(x) + 0.5 - f64::from(dx) * offset, f64::from(y) + 0.5, f64::from(z) + 0.5 - f64::from(dz) * offset);
	let mut entity = scaffolding_core::instance::chunk::GeneratedEntity::new(scaffolding_core::EntityType::from_name("minecraft:item_frame")?, position);
	// `Direction.toYRot` and `Direction.get3DDataValue`.
	let (yaw, data_3d) = match facing {
		Direction::South => (0.0, 3),
		Direction::West => (90.0, 4),
		Direction::North => (180.0, 2),
		Direction::East => (270.0, 5),
	};
	entity.yaw = yaw;
	let mut item = NbtCompound::new_no_name();
	item.add("id", "minecraft:elytra");
	item.add("count", NbtTag::Int(1));
	entity.data.add("Item", item);
	entity.data.add("Facing", NbtTag::Byte(data_3d));
	entity.data.add("block_pos", NbtTag::IntArray(NbtIntArray::new(vec![x, y, z])));
	Some(entity)
}
