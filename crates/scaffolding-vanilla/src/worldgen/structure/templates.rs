//! `TemplateStructurePiece` of vanilla 26.3 and the template structures: the igloos, the
//! shipwrecks, the ocean ruins, and the ruined portals. `end_city` has the end cities, and
//! `mansion` has the woodland mansions.

use super::blockstate::rotate_state;
use super::piece::{PieceBase, PieceOps, st, with};
use super::processor::{IGNORE_STRUCTURE_AND_AIR, IGNORE_STRUCTURE_BLOCK, PlaceSettings, PosTest, Processor, Rule, RuleTest, filter_blocks, in_tag, place_in_world};
use super::template::{StructureTemplate, StructureTemplates};
use super::{BoundingBox, Direction, Mirror, PortalPlacement, Rotation, template_box, transform};
use crate::worldgen::feature::{HeightmapType, Region};
use crate::worldgen::random::{LegacyRandom, RandomSource};
use sandstone::protocol::game::world::block_states::{AIR, WATER};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use sandstone::protocol_types::datatypes::nbt::NbtTag;
use scaffolding_core::instance::block::{block_name, is_air, parse_state};
use scaffolding_core::instance::placement::is_face_sturdy;
use std::sync::Arc;

/// The kind of a template piece and its own state.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
	Igloo,
	Shipwreck {
		beached: bool,
		height_adjusted: bool,
	},
	OceanRuin {
		large: bool,
	},
	RuinedPortal(PortalProperties),
	/// An end city piece: the template name selects the data markers.
	EndCity,
	/// A woodland mansion piece.
	Mansion,
	/// A Nether fossil (`NetherFossilPiece`).
	NetherFossil,
}

/// `RuinedPortalPiece.Properties` and the vertical placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortalProperties {
	pub placement: PortalPlacement,
	pub cold: bool,
	pub overgrown: bool,
	pub vines: bool,
}

/// A `TemplateStructurePiece`.
#[derive(Debug, Clone)]
pub struct TemplatePiece {
	pub base: PieceBase,
	pub location: String,
	pub template: Arc<StructureTemplate>,
	pub settings: PlaceSettings,
	pub position: (i32, i32, i32),
	pub kind: Kind,
}

impl PartialEq for TemplatePiece {
	fn eq(&self, other: &Self) -> bool {
		self.location == other.location && self.position == other.position && self.base == other.base
	}
}

impl Eq for TemplatePiece {}

impl PieceOps for TemplatePiece {
	fn base(&self) -> &PieceBase {
		&self.base
	}
}

impl TemplatePiece {
	/// A piece of a template at a position (`TemplateStructurePiece`): its box is the box of the
	/// template with the settings.
	pub fn new(location: &str, template: Arc<StructureTemplate>, settings: PlaceSettings, position: (i32, i32, i32), kind: Kind, gen_depth: i32) -> Self {
		let b = template_box(position, settings.rotation, settings.pivot, settings.mirror, template.size);
		Self {
			base: PieceBase::new(gen_depth, b, Some(Direction::North)),
			location: location.to_string(),
			template,
			settings,
			position,
			kind,
		}
	}

	/// The box of the template at its position.
	fn template_box(&self) -> BoundingBox {
		template_box(self.position, self.settings.rotation, self.settings.pivot, self.settings.mirror, self.template.size)
	}

	/// `TemplateStructurePiece.postProcess`: place the template, then the data markers and the
	/// jigsaw blocks.
	fn place_template(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, reference: (i32, i32, i32)) {
		self.settings.bounding_box = Some(*chunk_box);
		self.base.bounding_box = self.template_box();
		if !place_in_world(region, &self.template, self.position, reference, &self.settings, random) {
			return;
		}
		for marker in filter_blocks(&self.template, self.position, &self.settings, "minecraft:structure_block") {
			let Some(nbt) = &marker.nbt else { continue };
			if matches!(nbt.get("mode"), Some(NbtTag::String(mode)) if mode == "DATA") {
				let metadata = match nbt.get("metadata") {
					Some(NbtTag::String(m)) => m.clone(),
					_ => String::new(),
				};
				self.handle_data_marker(&metadata, marker.pos, region, random);
			}
		}
		for jigsaw in filter_blocks(&self.template, self.position, &self.settings, "minecraft:jigsaw") {
			let Some(nbt) = &jigsaw.nbt else { continue };
			let state = match nbt.get("final_state") {
				Some(NbtTag::String(s)) => parse_state(s).unwrap_or(AIR),
				_ => AIR,
			};
			region.set_block(jigsaw.pos.0, jigsaw.pos.1, jigsaw.pos.2, state);
		}
	}

	/// `handleDataMarker`: the loot tables of the chests and the mobs of the markers. The mobs do
	/// not get `finalizeSpawn` (their random equipment).
	fn handle_data_marker(&self, marker: &str, pos: (i32, i32, i32), region: &mut Region, random: &mut impl RandomSource) {
		let (x, y, z) = pos;
		let chest_below = |region: &Region| matches!(block_name(region.block(x, y - 1, z)), Some("minecraft:chest" | "minecraft:trapped_chest" | "minecraft:barrel"));
		match &self.kind {
			Kind::Igloo => {
				if marker == "chest" {
					region.set_block(x, y, z, AIR);
					if block_name(region.block(x, y - 1, z)) == Some("minecraft:chest") {
						region.set_loot_table(x, y - 1, z, random, "minecraft:chests/igloo_chest");
					}
				}
			}
			Kind::Shipwreck {
				..
			} => {
				let table = match marker {
					"map_chest" => Some("minecraft:chests/shipwreck_map"),
					"treasure_chest" => Some("minecraft:chests/shipwreck_treasure"),
					"supply_chest" => Some("minecraft:chests/shipwreck_supply"),
					_ => None,
				};
				if let Some(table) = table
					&& chest_below(region)
				{
					region.set_loot_table(x, y - 1, z, random, table);
				}
			}
			Kind::OceanRuin {
				large,
			} => {
				if marker == "chest" {
					let water = crate::worldgen::reference::has_fluid(region.block(x, y, z)) && !matches!(block_name(region.block(x, y, z)), Some("minecraft:lava"));
					let chest = with(
						st("minecraft:chest"),
						"waterlogged",
						if water {
							"true"
						} else {
							"false"
						},
					);
					if region.set_block(x, y, z, chest) {
						let table = if *large {
							"minecraft:chests/underwater_ruin_big"
						} else {
							"minecraft:chests/underwater_ruin_small"
						};
						region.set_loot_table(x, y, z, random, table);
					}
				} else if marker == "drowned" {
					region.add_entity_of("minecraft:drowned", f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5, true);
					let state = if y > crate::worldgen::overworld::SEA_LEVEL {
						AIR
					} else {
						WATER
					};
					region.set_block(x, y, z, state);
				}
			}
			Kind::EndCity => {
				let chunk_box = self.settings.bounding_box.unwrap_or(BoundingBox::of_block(x, y - 1, z));
				super::end_city::handle_data_marker(marker, pos, self.settings.rotation, region, random, &chunk_box);
			}
			Kind::Mansion => {
				let chunk_box = self.settings.bounding_box.unwrap_or(BoundingBox::of_block(x, y, z));
				super::mansion::handle_data_marker(marker, pos, self.settings.rotation, region, random, &chunk_box);
			}
			Kind::RuinedPortal(_) | Kind::NetherFossil => {}
		}
	}

	/// `postProcess` of the template piece.
	pub fn post_process(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, reference: (i32, i32, i32)) {
		match self.kind.clone() {
			Kind::Igloo => self.igloo(region, random, chunk_box, reference),
			Kind::Shipwreck {
				beached,
				height_adjusted,
			} => {
				if !height_adjusted && !self.too_big() {
					let size = self.template.size;
					let kind = if beached {
						HeightmapType::WorldSurfaceWg
					} else {
						HeightmapType::OceanFloorWg
					};
					let mut min_y = region.min_y() + region.height();
					let mut mean = 0;
					let base = size.0 * size.2;
					if base == 0 {
						mean = region.height_at(kind, self.position.0, self.position.2);
					} else {
						for z in self.position.2..self.position.2 + size.2 {
							for x in self.position.0..self.position.0 + size.0 {
								let h = region.height_at(kind, x, z);
								mean += h;
								min_y = min_y.min(h);
							}
						}
						mean /= base;
					}
					let height = if beached {
						self.beached_position(min_y, random)
					} else {
						mean
					};
					self.adjust_height(height);
				}
				self.place_template(region, random, chunk_box, reference);
			}
			Kind::OceanRuin {
				..
			} => {
				let height = region.height_at(HeightmapType::OceanFloorWg, self.position.0, self.position.2);
				self.position.1 = height;
				let size = self.template.size;
				let c = transform((size.0 - 1, 0, size.2 - 1), Mirror::None, self.settings.rotation, (0, 0, 0));
				let corner = (c.0 + self.position.0, c.1 + self.position.1, c.2 + self.position.2);
				self.position.1 = ocean_ruin_height(region, self.position, corner);
				self.place_template(region, random, chunk_box, reference);
			}
			Kind::RuinedPortal(properties) => self.ruined_portal(region, random, chunk_box, reference, properties),
			Kind::EndCity | Kind::Mansion => self.place_template(region, random, chunk_box, reference),
			Kind::NetherFossil => self.nether_fossil(region, random, chunk_box, reference),
		}
	}

	/// `NetherFossilPiece.postProcess`: the chunk box grows to the whole fossil, so the first chunk
	/// that places the start places all of it in the region. Then a dried ghast may go on the
	/// bottom layer, with a random from the world seed and the center of the fossil.
	fn nether_fossil(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, reference: (i32, i32, i32)) {
		let fossil = self.template_box();
		let mut area = *chunk_box;
		area.encapsulate(&fossil);
		self.place_template(region, random, &area, reference);
		let center = fossil.center();
		let mut positional = LegacyRandom::new(region.seed()).fork_positional().at(center.0, center.1, center.2);
		if positional.next_float() < 0.5 {
			let x = fossil.min_x + positional.next_int_bounded(fossil.x_span());
			let y = fossil.min_y;
			let z = fossil.min_z + positional.next_int_bounded(fossil.z_span());
			if is_air(region.block(x, y, z)) && area.is_inside(x, y, z) {
				let rotation = Rotation::random(&mut positional);
				region.set_block(x, y, z, rotate_state(st("minecraft:dried_ghast"), rotation));
			}
		}
	}

	/// `ShipwreckPiece.isTooBigToFitInWorldGenRegion`.
	pub fn too_big(&self) -> bool {
		self.template.size.0 > 32 || self.template.size.1 > 32
	}

	/// `calculateBeachedPosition`.
	pub fn beached_position(&self, min_y: i32, random: &mut impl RandomSource) -> i32 {
		min_y - self.template.size.1 / 2 - random.next_int_bounded(3)
	}

	/// `adjustPositionHeight`.
	pub fn adjust_height(&mut self, height: i32) {
		if let Kind::Shipwreck {
			height_adjusted,
			..
		} = &mut self.kind
		{
			*height_adjusted = true;
		}
		self.position.1 = height;
	}

	/// `IglooPiece.postProcess`: the template at the height of the entrance, for this placement
	/// only.
	fn igloo(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, reference: (i32, i32, i32)) {
		let (_, offset) = igloo_part(&self.location);
		let p = transform((3 - offset.0, 0, -offset.2), Mirror::None, self.settings.rotation, self.settings.pivot);
		let entrance = (self.position.0 + p.0, self.position.1 + p.1, self.position.2 + p.2);
		let height = region.height_at(HeightmapType::WorldSurfaceWg, entrance.0, entrance.2);
		let old = self.position;
		self.position.1 += height - 90 - 1;
		self.place_template(region, random, chunk_box, reference);
		if self.location == IGLOO_TOP {
			let t = transform((3, 0, 5), Mirror::None, self.settings.rotation, self.settings.pivot);
			let (x, y, z) = (self.position.0 + t.0, self.position.1 + t.1, self.position.2 + t.2);
			let below = region.block(x, y - 1, z);
			if !is_air(below) && block_name(below) != Some("minecraft:ladder") {
				region.set_block(x, y, z, st("minecraft:snow_block"));
			}
		}
		self.position = old;
	}

	/// `RuinedPortalPiece.postProcess`: the whole portal from the chunk with its center.
	fn ruined_portal(&mut self, region: &mut Region, random: &mut impl RandomSource, chunk_box: &BoundingBox, reference: (i32, i32, i32), properties: PortalProperties) {
		let b = self.template_box();
		let center = b.center();
		if !chunk_box.is_inside(center.0, center.1, center.2) {
			return;
		}
		let mut area = *chunk_box;
		area.encapsulate(&b);
		self.place_template(region, random, &area, reference);
		let portal = Portal {
			b: self.base.bounding_box,
			properties,
		};
		portal.spread_netherrack(region, random);
		portal.drip_columns_below(region, random);
		if properties.vines || properties.overgrown {
			let b = self.base.bounding_box;
			for z in b.min_z..=b.max_z {
				for y in b.min_y..=b.max_y {
					for x in b.min_x..=b.max_x {
						if properties.vines {
							portal.maybe_add_vines(region, random, (x, y, z));
						}
						if properties.overgrown {
							portal.maybe_add_leaves_above(region, random, (x, y, z));
						}
					}
				}
			}
		}
	}
}

/// `OceanRuinPiece.getHeight`.
fn ocean_ruin_height(region: &Region, pos: (i32, i32, i32), corner: (i32, i32, i32)) -> i32 {
	let mut new_y = pos.1;
	let mut min_y = 512;
	let top_y = new_y - 1;
	let mut area = 0;
	let (x0, x1) = (pos.0.min(corner.0), pos.0.max(corner.0));
	let (z0, z1) = (pos.2.min(corner.2), pos.2.max(corner.2));
	for z in z0..=z1 {
		for x in x0..=x1 {
			let mut floor_y = pos.1 - 1;
			loop {
				let state = region.block(x, floor_y, z);
				let water = crate::worldgen::reference::has_fluid(state) && block_name(state) != Some("minecraft:lava") && !is_lava_logged(state);
				if !((is_air(state) || water || in_tag("minecraft:ice", state)) && floor_y > region.min_y() + 1) {
					break;
				}
				floor_y -= 1;
			}
			min_y = min_y.min(floor_y);
			if floor_y < top_y - 2 {
				area += 1;
			}
		}
	}
	let width = (pos.0 - corner.0).abs();
	if top_y - min_y > 2 && area > width - 2 {
		new_y = min_y + 1;
	}
	new_y
}

/// A lava state (it has a fluid, but not water).
fn is_lava_logged(state: i32) -> bool {
	block_name(state) == Some("minecraft:lava")
}

/// The igloo templates.
const IGLOO_TOP: &str = "minecraft:igloo/top";
const IGLOO_MIDDLE: &str = "minecraft:igloo/middle";
const IGLOO_BOTTOM: &str = "minecraft:igloo/bottom";

/// The pivot and the offset of an igloo template.
fn igloo_part(location: &str) -> ((i32, i32, i32), (i32, i32, i32)) {
	match location {
		IGLOO_MIDDLE => ((1, 3, 1), (2, -3, 4)),
		IGLOO_BOTTOM => ((3, 6, 7), (0, -3, -2)),
		_ => ((3, 5, 5), (0, 0, 0)),
	}
}

/// The template of a location, or the location as an error if it is missing.
pub fn template(templates: Option<&StructureTemplates>, location: &'static str) -> Result<Arc<StructureTemplate>, &'static str> {
	templates.and_then(|t| t.get(location)).ok_or(location)
}

/// The fossil templates of `NetherFossilPieces`.
const NETHER_FOSSILS: [&str; 14] = [
	"minecraft:nether_fossils/fossil_1",
	"minecraft:nether_fossils/fossil_2",
	"minecraft:nether_fossils/fossil_3",
	"minecraft:nether_fossils/fossil_4",
	"minecraft:nether_fossils/fossil_5",
	"minecraft:nether_fossils/fossil_6",
	"minecraft:nether_fossils/fossil_7",
	"minecraft:nether_fossils/fossil_8",
	"minecraft:nether_fossils/fossil_9",
	"minecraft:nether_fossils/fossil_10",
	"minecraft:nether_fossils/fossil_11",
	"minecraft:nether_fossils/fossil_12",
	"minecraft:nether_fossils/fossil_13",
	"minecraft:nether_fossils/fossil_14",
];

/// `NetherFossilPieces.addPieces`: a random rotation, then a random fossil at the stub position.
pub fn nether_fossil_piece(templates: Option<&StructureTemplates>, random: &mut impl RandomSource, position: (i32, i32, i32)) -> Result<TemplatePiece, &'static str> {
	let rotation = Rotation::random(random);
	let location = NETHER_FOSSILS[random.next_int_bounded(NETHER_FOSSILS.len() as i32) as usize];
	let settings = PlaceSettings {
		rotation,
		processors: vec![IGNORE_STRUCTURE_AND_AIR],
		..PlaceSettings::default()
	};
	Ok(TemplatePiece::new(location, template(templates, location)?, settings, position, Kind::NetherFossil, 0))
}

/// `IglooPieces.addPieces` at the chunk corner and Y 90.
pub fn igloo_pieces(templates: Option<&StructureTemplates>, random: &mut impl RandomSource, x: i32, z: i32) -> Result<Vec<TemplatePiece>, &'static str> {
	let rotation = Rotation::random(random);
	let position = (x, 90, z);
	let piece = |location: &'static str, depth: i32| -> Result<TemplatePiece, &'static str> {
		let (pivot, offset) = igloo_part(location);
		let settings = PlaceSettings {
			rotation,
			pivot,
			processors: vec![IGNORE_STRUCTURE_BLOCK],
			waterlogging: false,
			..PlaceSettings::default()
		};
		let at = (position.0 + offset.0, position.1 + offset.1 - depth, position.2 + offset.2);
		Ok(TemplatePiece::new(location, template(templates, location)?, settings, at, Kind::Igloo, 0))
	};
	let mut pieces = Vec::new();
	if random.next_double() < 0.5 {
		let depth = random.next_int_bounded(8) + 4;
		pieces.push(piece(IGLOO_BOTTOM, depth * 3)?);
		for i in 0..depth - 1 {
			pieces.push(piece(IGLOO_MIDDLE, i * 3)?);
		}
	}
	pieces.push(piece(IGLOO_TOP, 0)?);
	Ok(pieces)
}

const SHIPWRECKS_BEACHED: [&str; 11] = [
	"minecraft:shipwreck/with_mast",
	"minecraft:shipwreck/sideways_full",
	"minecraft:shipwreck/sideways_fronthalf",
	"minecraft:shipwreck/sideways_backhalf",
	"minecraft:shipwreck/rightsideup_full",
	"minecraft:shipwreck/rightsideup_fronthalf",
	"minecraft:shipwreck/rightsideup_backhalf",
	"minecraft:shipwreck/with_mast_degraded",
	"minecraft:shipwreck/rightsideup_full_degraded",
	"minecraft:shipwreck/rightsideup_fronthalf_degraded",
	"minecraft:shipwreck/rightsideup_backhalf_degraded",
];

const SHIPWRECKS_OCEAN: [&str; 20] = [
	"minecraft:shipwreck/with_mast",
	"minecraft:shipwreck/upsidedown_full",
	"minecraft:shipwreck/upsidedown_fronthalf",
	"minecraft:shipwreck/upsidedown_backhalf",
	"minecraft:shipwreck/sideways_full",
	"minecraft:shipwreck/sideways_fronthalf",
	"minecraft:shipwreck/sideways_backhalf",
	"minecraft:shipwreck/rightsideup_full",
	"minecraft:shipwreck/rightsideup_fronthalf",
	"minecraft:shipwreck/rightsideup_backhalf",
	"minecraft:shipwreck/with_mast_degraded",
	"minecraft:shipwreck/upsidedown_full_degraded",
	"minecraft:shipwreck/upsidedown_fronthalf_degraded",
	"minecraft:shipwreck/upsidedown_backhalf_degraded",
	"minecraft:shipwreck/sideways_full_degraded",
	"minecraft:shipwreck/sideways_fronthalf_degraded",
	"minecraft:shipwreck/sideways_backhalf_degraded",
	"minecraft:shipwreck/rightsideup_full_degraded",
	"minecraft:shipwreck/rightsideup_fronthalf_degraded",
	"minecraft:shipwreck/rightsideup_backhalf_degraded",
];

/// `ShipwreckStructure.generatePieces` before the height of a big ship: the piece at the chunk
/// corner and Y 90.
pub fn shipwreck_piece(templates: Option<&StructureTemplates>, random: &mut impl RandomSource, x: i32, z: i32, beached: bool) -> Result<TemplatePiece, &'static str> {
	let rotation = Rotation::random(random);
	let list: &[&'static str] = if beached {
		&SHIPWRECKS_BEACHED
	} else {
		&SHIPWRECKS_OCEAN
	};
	let location = list[random.next_int_bounded(list.len() as i32) as usize];
	let settings = PlaceSettings {
		rotation,
		pivot: (4, 0, 15),
		processors: vec![IGNORE_STRUCTURE_AND_AIR],
		..PlaceSettings::default()
	};
	Ok(TemplatePiece::new(
		location,
		template(templates, location)?,
		settings,
		(x, 90, z),
		Kind::Shipwreck {
			beached,
			height_adjusted: false,
		},
		0,
	))
}

/// `OceanRuinPieces.archyRuleProcessor` for warm and cold ruins.
static WARM_ARCHAEOLOGY: Processor = Processor::Rule(&[Rule {
	input: RuleTest::Block("minecraft:sand"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_sand",
	append_loot: Some("minecraft:archaeology/ocean_ruin_warm"),
}]);
static COLD_ARCHAEOLOGY: Processor = Processor::Rule(&[Rule {
	input: RuleTest::Block("minecraft:gravel"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:suspicious_gravel",
	append_loot: Some("minecraft:archaeology/ocean_ruin_cold"),
}]);

fn numbered(prefix: &str, numbers: &[i32]) -> Vec<String> {
	numbers.iter().map(|n| format!("minecraft:underwater_ruin/{prefix}_{n}")).collect()
}

/// `OceanRuinPieces.addPieces` at the chunk corner and Y 90.
#[allow(clippy::too_many_arguments)]
pub fn ocean_ruin_pieces(
	templates: Option<&StructureTemplates>,
	random: &mut impl RandomSource,
	x: i32,
	z: i32,
	warm: bool,
	large_probability: f32,
	cluster_probability: f32,
) -> Result<Vec<TemplatePiece>, String> {
	let rotation = Rotation::random(random);
	let position = (x, 90, z);
	let mut pieces = Vec::new();
	let large = random.next_float() <= large_probability;
	let integrity = if large {
		0.9
	} else {
		0.8
	};
	add_ruin(templates, &mut pieces, random, position, rotation, warm, large, integrity)?;
	if large && random.next_float() <= cluster_probability {
		// `addClusterRuins`.
		let parent = (x, 90, z);
		let c = transform((15, 0, 15), Mirror::None, rotation, (0, 0, 0));
		let corner = (c.0 + parent.0, c.1 + parent.1, c.2 + parent.2);
		let parent_box = BoundingBox::from_corners(parent, corner);
		let origin = (parent.0.min(corner.0), parent.1, parent.2.min(corner.2));
		let offsets: [((i32, i32, i32), (i32, i32, i32)); 8] = [
			((-16, 1, 8), (16, 1, 7)),
			((-16, 1, 8), (0, 1, 7)),
			((-16, 1, 8), (-16, 4, 8)),
			((0, 1, 7), (16, 1, 7)),
			((0, 1, 7), (-16, 4, 6)),
			((16, 1, 7), (16, 3, 8)),
			((16, 1, 7), (0, 1, 7)),
			((16, 1, 7), (-16, 4, 8)),
		];
		let mut all = Vec::with_capacity(8);
		for ((bx, ax, bx2), (bz, az, bz2)) in offsets {
			let dx = bx + mth_next_int(random, ax, bx2);
			let dz = bz + mth_next_int(random, az, bz2);
			all.push((origin.0 + dx, origin.1, origin.2 + dz));
		}
		let ruins = mth_next_int(random, 4, 8);
		for _ in 0..ruins {
			if all.is_empty() {
				continue;
			}
			let index = random.next_int_bounded(all.len() as i32) as usize;
			let pos = all.remove(index);
			let next_rotation = Rotation::random(random);
			let c = transform((5, 0, 6), Mirror::None, next_rotation, (0, 0, 0));
			let next_box = BoundingBox::from_corners(pos, (c.0 + pos.0, c.1 + pos.1, c.2 + pos.2));
			if !next_box.intersects(&parent_box) {
				add_ruin(templates, &mut pieces, random, pos, next_rotation, warm, false, 0.8)?;
			}
		}
	}
	Ok(pieces)
}

/// `OceanRuinPieces.addPiece`.
#[allow(clippy::too_many_arguments)]
fn add_ruin(
	templates: Option<&StructureTemplates>,
	pieces: &mut Vec<TemplatePiece>,
	random: &mut impl RandomSource,
	position: (i32, i32, i32),
	rotation: Rotation,
	warm: bool,
	large: bool,
	integrity: f32,
) -> Result<(), String> {
	let piece = |location: &str, integrity: f32| -> Result<TemplatePiece, String> {
		let settings = PlaceSettings {
			rotation,
			processors: vec![
				Processor::Rot {
					tag: None,
					integrity,
				},
				IGNORE_STRUCTURE_AND_AIR,
				Processor::Capped {
					delegate: if warm {
						&WARM_ARCHAEOLOGY
					} else {
						&COLD_ARCHAEOLOGY
					},
					min: 5,
					max: 5,
				},
			],
			..PlaceSettings::default()
		};
		let t = templates.and_then(|t| t.get(location)).ok_or_else(|| location.to_string())?;
		Ok(TemplatePiece::new(
			location,
			t,
			settings,
			position,
			Kind::OceanRuin {
				large,
			},
			0,
		))
	};
	if warm {
		let list = if large {
			numbered("big_warm", &[4, 5, 6, 7])
		} else {
			numbered("warm", &[1, 2, 3, 4, 5, 6, 7, 8])
		};
		let location = list[random.next_int_bounded(list.len() as i32) as usize].clone();
		pieces.push(piece(&location, integrity)?);
	} else {
		let n: &[i32] = if large {
			&[1, 2, 3, 8]
		} else {
			&[1, 2, 3, 4, 5, 6, 7, 8]
		};
		let prefix = |p: &str| {
			if large {
				format!("big_{p}")
			} else {
				p.to_string()
			}
		};
		let index = random.next_int_bounded(n.len() as i32) as usize;
		pieces.push(piece(&numbered(&prefix("brick"), n)[index], integrity)?);
		pieces.push(piece(&numbered(&prefix("cracked"), n)[index], 0.7)?);
		pieces.push(piece(&numbered(&prefix("mossy"), n)[index], 0.5)?);
	}
	Ok(())
}

/// The rules of the ruined portals.
static GOLD_TO_AIR: Rule = Rule {
	input: RuleTest::RandomBlock("minecraft:gold_block", 0.3),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:air",
	append_loot: None,
};
static NETHERRACK_TO_MAGMA: Rule = Rule {
	input: RuleTest::RandomBlock("minecraft:netherrack", 0.07),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:magma_block",
	append_loot: None,
};
static LAVA_TO_MAGMA: Rule = Rule {
	input: RuleTest::Block("minecraft:lava"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:magma_block",
	append_loot: None,
};
static LAVA_TO_NETHERRACK: Rule = Rule {
	input: RuleTest::Block("minecraft:lava"),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:netherrack",
	append_loot: None,
};
static LAVA_TO_MAGMA_RANDOM: Rule = Rule {
	input: RuleTest::RandomBlock("minecraft:lava", 0.2),
	location: RuleTest::AlwaysTrue,
	position: PosTest::AlwaysTrue,
	output: "minecraft:magma_block",
	append_loot: None,
};

/// The rule lists of the ruined portals: for a cold portal, the lava rule only; else also the
/// netherrack rule. The index is the lava rule (ocean floor, cold, other).
static PORTAL_RULES: [[&[Rule]; 2]; 3] = [
	[&[GOLD_TO_AIR, LAVA_TO_MAGMA], &[GOLD_TO_AIR, LAVA_TO_MAGMA, NETHERRACK_TO_MAGMA]],
	[&[GOLD_TO_AIR, LAVA_TO_NETHERRACK], &[GOLD_TO_AIR, LAVA_TO_NETHERRACK, NETHERRACK_TO_MAGMA]],
	[&[GOLD_TO_AIR, LAVA_TO_MAGMA_RANDOM], &[GOLD_TO_AIR, LAVA_TO_MAGMA_RANDOM, NETHERRACK_TO_MAGMA]],
];

/// The ruined portal piece (`RuinedPortalPiece` with `makeSettings`).
#[allow(clippy::too_many_arguments)]
pub fn ruined_portal_piece(
	location: &'static str,
	template: Arc<StructureTemplate>,
	origin: (i32, i32, i32),
	rotation: Rotation,
	mirror: Mirror,
	pivot: (i32, i32, i32),
	properties: PortalProperties,
	mossiness: f32,
	air_pocket: bool,
	blackstone: bool,
) -> TemplatePiece {
	let lava = if properties.placement == PortalPlacement::OnOceanFloor {
		0
	} else if properties.cold {
		1
	} else {
		2
	};
	let rules = PORTAL_RULES[lava][usize::from(!properties.cold)];
	let mut processors = vec![
		if air_pocket {
			IGNORE_STRUCTURE_BLOCK
		} else {
			IGNORE_STRUCTURE_AND_AIR
		},
		Processor::Rule(rules),
		Processor::Age(mossiness),
		Processor::Protected("minecraft:features_cannot_replace"),
		Processor::LavaSubmerged,
	];
	if blackstone {
		processors.push(Processor::Blackstone);
	}
	let settings = PlaceSettings {
		rotation,
		mirror,
		pivot,
		processors,
		..PlaceSettings::default()
	};
	TemplatePiece::new(location, template, settings, origin, Kind::RuinedPortal(properties), 0)
}

/// The netherrack, the vines, and the leaves of a ruined portal.
struct Portal {
	b: BoundingBox,
	properties: PortalProperties,
}

impl Portal {
	fn can_replace(&self, state: i32) -> bool {
		!matches!(block_name(state), Some("minecraft:air" | "minecraft:obsidian"))
			&& !in_tag("minecraft:features_cannot_replace", state)
			&& (self.properties.placement == PortalPlacement::InNether || block_name(state) != Some("minecraft:lava"))
	}

	fn place_netherrack_or_magma(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): (i32, i32, i32)) {
		if !self.can_replace(region.block(x, y, z)) {
			return;
		}
		if !self.properties.cold && random.next_float() < 0.07 {
			region.set_block(x, y, z, st("minecraft:magma_block"));
		} else {
			region.set_block(x, y, z, st("minecraft:netherrack"));
		}
	}

	fn drip_column(&self, region: &mut Region, random: &mut impl RandomSource, (x, mut y, z): (i32, i32, i32)) {
		self.place_netherrack_or_magma(region, random, (x, y, z));
		let mut remaining = 8;
		while remaining > 0 && random.next_float() < 0.5 {
			y -= 1;
			remaining -= 1;
			self.place_netherrack_or_magma(region, random, (x, y, z));
		}
	}

	/// `addNetherrackDripColumnsBelowPortal`.
	fn drip_columns_below(&self, region: &mut Region, random: &mut impl RandomSource) {
		for x in self.b.min_x + 1..self.b.max_x {
			for z in self.b.min_z + 1..self.b.max_z {
				if block_name(region.block(x, self.b.min_y, z)) == Some("minecraft:netherrack") {
					self.drip_column(region, random, (x, self.b.min_y - 1, z));
				}
			}
		}
	}

	/// `spreadNetherrack`.
	fn spread_netherrack(&self, region: &mut Region, random: &mut impl RandomSource) {
		let follow_ground = matches!(self.properties.placement, PortalPlacement::OnLandSurface | PortalPlacement::OnOceanFloor);
		let (cx, _, cz) = self.b.center();
		const PROBABILITY: [f32; 14] = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 0.4, 0.2];
		let max_distance = PROBABILITY.len() as i32;
		let average_width = (self.b.x_span() + self.b.z_span()) / 2;
		let adjustment = random.next_int_bounded((8 - average_width / 2).max(1));
		let kind = if self.properties.placement == PortalPlacement::OnOceanFloor {
			HeightmapType::OceanFloorWg
		} else {
			HeightmapType::WorldSurfaceWg
		};
		for x in cx - max_distance..=cx + max_distance {
			for z in cz - max_distance..=cz + max_distance {
				let distance = (x - cx).abs() + (z - cz).abs();
				let adjusted = (distance + adjustment).max(0);
				if adjusted >= max_distance {
					continue;
				}
				if random.next_double() >= PROBABILITY[adjusted as usize] as f64 {
					continue;
				}
				let surface = region.height_at(kind, x, z) - 1;
				let y = if follow_ground {
					surface
				} else {
					self.b.min_y.min(surface)
				};
				if (y - self.b.min_y).abs() <= 3 && self.can_replace(region.block(x, y, z)) {
					self.place_netherrack_or_magma(region, random, (x, y, z));
					if self.properties.overgrown {
						self.maybe_add_leaves_above(region, random, (x, y, z));
					}
					self.drip_column(region, random, (x, y - 1, z));
				}
			}
		}
	}

	fn maybe_add_vines(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): (i32, i32, i32)) {
		let state = region.block(x, y, z);
		if is_air(state) || block_name(state) == Some("minecraft:vine") {
			return;
		}
		let direction = Direction::random_horizontal(random);
		let (dx, dz) = direction.step();
		let (nx, nz) = (x + dx, z + dz);
		if !is_air(region.block(nx, y, nz)) {
			return;
		}
		let face = match direction {
			Direction::North => BlockFace::North,
			Direction::South => BlockFace::South,
			Direction::West => BlockFace::West,
			Direction::East => BlockFace::East,
		};
		if is_face_sturdy(state, face) {
			let side = super::piece::dir_name(direction.opposite());
			region.set_block(nx, y, nz, with(st("minecraft:vine"), side, "true"));
		}
	}

	fn maybe_add_leaves_above(&self, region: &mut Region, random: &mut impl RandomSource, (x, y, z): (i32, i32, i32)) {
		if random.next_float() < 0.5 && block_name(region.block(x, y, z)) == Some("minecraft:netherrack") && is_air(region.block(x, y + 1, z)) {
			region.set_block(x, y + 1, z, st("minecraft:jungle_leaves[persistent=true]"));
		}
	}
}

/// `Mth.nextInt(random, min, max)`.
fn mth_next_int(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
	if min >= max {
		min
	} else {
		random.next_int_bounded(max - min + 1) + min
	}
}
