//! `Structure.generate` for one structure in one chunk (26.3): `findGenerationPoint` of each
//! structure type, the biome check of the stub position (`findValidGenerationPoint`), and the box
//! of the pieces where this module builds them.

use super::data::REQUIRED_OCEAN_MONUMENT_SURROUNDING;
use super::scattered::{BuriedTreasure, DesertPyramid, JungleTemple, SwampHut};
use super::templates::{self, TemplatePiece};
use super::{
	BoundingBox, JigsawStructure, Mirror, Piece, PortalPlacement, Rotation, RuinedPortalSetup, StartHeight, StructureDef, StructureKind, StructureSource, StructureState, TryResult, template_box,
};
use super::{end_city, jigsaw, mansion, mineshaft, monument, stronghold};
use crate::worldgen::feature::HeightmapType;
use crate::worldgen::random::{LegacyRandom, Random, RandomSource, WorldgenRandom};
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding_core::ChunkPos;
use scaffolding_core::instance::block::{block_name, is_air};
use scaffolding_core::instance::placement::is_face_sturdy;

/// The templates of the normal ruined portals (`STRUCTURE_LOCATION_PORTALS`).
const PORTALS: [&str; 10] = [
	"minecraft:ruined_portal/portal_1",
	"minecraft:ruined_portal/portal_2",
	"minecraft:ruined_portal/portal_3",
	"minecraft:ruined_portal/portal_4",
	"minecraft:ruined_portal/portal_5",
	"minecraft:ruined_portal/portal_6",
	"minecraft:ruined_portal/portal_7",
	"minecraft:ruined_portal/portal_8",
	"minecraft:ruined_portal/portal_9",
	"minecraft:ruined_portal/portal_10",
];

/// The templates of the giant ruined portals (`STRUCTURE_LOCATION_GIANT_PORTALS`).
const GIANT_PORTALS: [&str; 3] = [
	"minecraft:ruined_portal/giant_portal_1",
	"minecraft:ruined_portal/giant_portal_2",
	"minecraft:ruined_portal/giant_portal_3",
];

/// `Structure.GenerationContext` of one try.
struct Context<'a> {
	state: &'a StructureState,
	source: &'a dyn StructureSource,
	def: &'static StructureDef,
	pos: ChunkPos,
	random: WorldgenRandom,
}

/// The pieces of a stub, as far as this module knows them.
enum Pieces {
	/// The pieces.
	List(Vec<Piece>),
	/// One `ScatteredFeaturePiece` at the chunk corner and Y 64, with a random direction (made
	/// after the biome check, with the random of the context).
	Scattered(ScatteredKind),
}

/// The single pieces that the start makes after the biome check.
enum ScatteredKind {
	SwampHut,
	DesertPyramid,
	JungleTemple,
	/// The stronghold layout (it reseeds the random for each try).
	Stronghold,
	/// The ocean monument building, 29 blocks from the chunk corner.
	Monument,
	Igloo,
	Shipwreck(bool),
	OceanRuin {
		warm: bool,
		large_probability: f32,
		cluster_probability: f32,
	},
	EndCity((i32, i32, i32), Rotation),
	Mansion((i32, i32, i32), Rotation),
	RuinedPortal(Box<PortalStub>),
	Jigsaw(Box<JigsawStub>),
	NetherFossil,
	Fortress,
}

/// The ruined portal of a stub, for its piece.
struct PortalStub {
	location: &'static str,
	template: std::sync::Arc<super::template::StructureTemplate>,
	origin: (i32, i32, i32),
	rotation: Rotation,
	mirror: Mirror,
	pivot: (i32, i32, i32),
	setup: &'static RuinedPortalSetup,
	air_pocket: bool,
}

/// A template name as a static string (the names are a small fixed set).
fn intern(name: String) -> &'static str {
	use std::collections::HashSet;
	use std::sync::{Mutex, OnceLock};
	static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
	let mut names = NAMES.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|e| e.into_inner());
	if let Some(existing) = names.get(name.as_str()) {
		return existing;
	}
	let leaked: &'static str = Box::leak(name.into_boxed_str());
	names.insert(leaked);
	leaked
}

/// The box of all pieces.
fn pieces_box(pieces: &[Piece]) -> Option<BoundingBox> {
	let mut iter = pieces.iter();
	let mut out = iter.next()?.bounding_box();
	for p in iter {
		out.encapsulate(&p.bounding_box());
	}
	Some(out)
}

/// `Structure.GenerationStub`.
struct Stub {
	position: (i32, i32, i32),
	pieces: Pieces,
}

/// Why a start could not be checked.
enum Missing {
	Template(&'static str),
	Unsupported,
}

impl<'a> Context<'a> {
	fn min_x(&self) -> i32 {
		self.pos.x * 16
	}

	fn min_z(&self) -> i32 {
		self.pos.z * 16
	}

	fn is_valid_biome(&self, biome: &str) -> bool {
		self.def.biomes.contains(&biome)
	}

	/// `isValidBiome`: the noise biome at the stub position.
	fn is_valid_biome_at(&self, (x, y, z): (i32, i32, i32)) -> bool {
		self.is_valid_biome(self.source.noise_biome(x >> 2, y >> 2, z >> 2))
	}

	/// `couldStructureExistInColumn`: a valid biome at a quart of the column.
	fn could_exist_in_column(&self, x: i32, z: i32, min_y: i32, max_y: i32) -> bool {
		let (qx, qz) = (x >> 2, z >> 2);
		((min_y >> 2)..=(max_y >> 2)).any(|qy| self.is_valid_biome(self.source.noise_biome(qx, qy, qz)))
	}

	/// `couldValidBiomeExistInTerrainColumn`.
	fn could_exist_in_terrain_column(&self, x: i32, z: i32) -> bool {
		self.could_exist_in_column(x, z, self.source.level_min_y() - 1, self.source.level_max_y())
	}

	/// `getFirstOccupiedHeight`.
	fn first_occupied_height(&self, x: i32, z: i32, kind: HeightmapType) -> i32 {
		self.source.base_height(x, z, kind) - 1
	}

	/// `onTopOfChunkCenter`.
	fn on_top_of_chunk_center(&self, kind: HeightmapType, pieces: Pieces) -> Option<Stub> {
		let (x, z) = (self.min_x() + 8, self.min_z() + 8);
		if !self.could_exist_in_terrain_column(x, z) {
			return None;
		}
		Some(self.on_top_of_chunk_center_without_biome_check(kind, pieces))
	}

	/// `onTopOfChunkCenterWithoutBiomeCheck`.
	fn on_top_of_chunk_center_without_biome_check(&self, kind: HeightmapType, pieces: Pieces) -> Stub {
		let (x, z) = (self.min_x() + 8, self.min_z() + 8);
		Stub {
			position: (x, self.first_occupied_height(x, z, kind), z),
			pieces,
		}
	}

	/// `getLowestY(context, minX, minZ, sizeX, sizeZ)`: the lowest first occupied height
	/// (`WORLD_SURFACE_WG`) of the four corners.
	fn lowest_y(&self, min_x: i32, min_z: i32, size_x: i32, size_z: i32) -> i32 {
		let kind = HeightmapType::WorldSurfaceWg;
		[(min_x, min_z), (min_x, min_z + size_z), (min_x + size_x, min_z), (min_x + size_x, min_z + size_z)]
			.into_iter()
			.map(|(x, z)| self.first_occupied_height(x, z, kind))
			.min()
			.unwrap_or(0)
	}

	/// `getMeanFirstOccupiedHeight`: the mean first occupied height (`WORLD_SURFACE_WG`) of the
	/// four corners.
	fn mean_first_occupied_height(&self, min_x: i32, min_z: i32, size_x: i32, size_z: i32) -> i32 {
		let kind = HeightmapType::WorldSurfaceWg;
		let sum: i32 = [(min_x, min_z), (min_x, min_z + size_z), (min_x + size_x, min_z), (min_x + size_x, min_z + size_z)]
			.into_iter()
			.map(|(x, z)| self.first_occupied_height(x, z, kind))
			.sum();
		sum / 4
	}

	/// `getLowestYIn5by5Box`.
	fn lowest_y_in_5_by_5_box(&self, x: i32, z: i32, rotation: Rotation) -> (i32, i32, i32) {
		let (dx, dz) = match rotation {
			Rotation::None => (5, 5),
			Rotation::Clockwise90 => (-5, 5),
			Rotation::Clockwise180 => (-5, -5),
			Rotation::Counterclockwise90 => (5, -5),
		};
		(x, self.lowest_y(x, z, dx, dz), z)
	}
}

/// `Structure.generate` of one structure in a chunk, as a `TryResult`, and the pieces of a valid
/// start if this module builds them.
pub fn try_structure(state: &StructureState, source: &dyn StructureSource, def: &'static StructureDef, pos: ChunkPos) -> (TryResult, Option<Vec<Piece>>) {
	let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
	random.set_large_feature_seed(state.seed(), pos.x, pos.z);
	let mut ctx = Context {
		state,
		source,
		def,
		pos,
		random,
	};
	let stub = match find_generation_point(&mut ctx) {
		Ok(Some(stub)) => stub,
		Ok(None) => return (TryResult::None, None),
		Err(Missing::Template(id)) => return (TryResult::NoTemplate(id), None),
		Err(Missing::Unsupported) => return (TryResult::Unsupported, None),
	};
	if !ctx.is_valid_biome_at(stub.position) {
		return (TryResult::Biome(stub.position), None);
	}
	let (x, z) = (ctx.min_x(), ctx.min_z());
	let templates = state.templates();
	let pieces = match stub.pieces {
		Pieces::List(pieces) => pieces,
		Pieces::Scattered(kind) => match build_pieces(&mut ctx, templates, kind, stub.position, x, z) {
			Ok(pieces) => pieces,
			Err(missing) => return (TryResult::NoTemplate(intern(missing)), None),
		},
	};
	match pieces_box(&pieces) {
		Some(b) => (TryResult::Valid(stub.position, Some(b)), Some(pieces)),
		None => (TryResult::Empty(stub.position), None),
	}
}

/// The pieces of a stub that this module makes after the biome check, or the first missing
/// template.
fn build_pieces(ctx: &mut Context, templates: Option<&super::template::StructureTemplates>, kind: ScatteredKind, position: (i32, i32, i32), x: i32, z: i32) -> Result<Vec<Piece>, String> {
	let template_pieces = |pieces: Vec<TemplatePiece>| pieces.into_iter().map(Piece::Template).collect::<Vec<_>>();
	Ok(match kind {
		ScatteredKind::SwampHut => vec![Piece::SwampHut(SwampHut::new(&mut ctx.random, x, z))],
		ScatteredKind::DesertPyramid => vec![Piece::DesertPyramid(DesertPyramid::new(&mut ctx.random, x, z))],
		ScatteredKind::JungleTemple => vec![Piece::JungleTemple(JungleTemple::new(&mut ctx.random, x, z))],
		ScatteredKind::Monument => {
			let direction = super::Direction::random_horizontal(&mut ctx.random);
			vec![Piece::Monument(monument::generate(&mut ctx.random, x - 29, z - 29, direction))]
		}
		ScatteredKind::Stronghold => {
			let min_y = ctx.source.generation_context().min_y;
			stronghold::generate(&mut ctx.random, ctx.state.seed(), ctx.pos.x, ctx.pos.z, ctx.source.sea_level(), min_y)
				.into_iter()
				.map(Piece::Stronghold)
				.collect()
		}
		ScatteredKind::Igloo => template_pieces(templates::igloo_pieces(templates, &mut ctx.random, x, z).map_err(str::to_string)?),
		ScatteredKind::Shipwreck(beached) => {
			let mut piece = templates::shipwreck_piece(templates, &mut ctx.random, x, z, beached).map_err(str::to_string)?;
			if piece.too_big() {
				let b = piece.base.bounding_box;
				let height = if beached {
					let min_y = ctx.lowest_y(b.min_x, b.min_z, b.x_span(), b.z_span());
					piece.beached_position(min_y, &mut ctx.random)
				} else {
					ctx.mean_first_occupied_height(b.min_x, b.min_z, b.x_span(), b.z_span())
				};
				piece.adjust_height(height);
			}
			vec![Piece::Template(piece)]
		}
		ScatteredKind::OceanRuin {
			warm,
			large_probability,
			cluster_probability,
		} => template_pieces(templates::ocean_ruin_pieces(templates, &mut ctx.random, x, z, warm, large_probability, cluster_probability)?),
		ScatteredKind::Fortress => super::fortress::generate(&mut ctx.random, ctx.pos.x, ctx.pos.z).into_iter().map(Piece::Fortress).collect(),
		ScatteredKind::NetherFossil => vec![Piece::Template(templates::nether_fossil_piece(templates, &mut ctx.random, position)?)],
		ScatteredKind::EndCity(origin, rotation) => template_pieces(end_city::generate(templates, origin, rotation, &mut ctx.random)?),
		ScatteredKind::Mansion(origin, rotation) => template_pieces(mansion::generate(templates, origin, rotation, &mut ctx.random)?),
		ScatteredKind::Jigsaw(stub) => {
			let Some(templates) = ctx.state.templates_arc() else { return Ok(Vec::new()) };
			let source = ctx.source;
			let base_height = |x: i32, z: i32| source.base_height(x, z, HeightmapType::WorldSurfaceWg);
			let jctx = jigsaw::JigsawContext {
				templates: &templates,
				aliases: stub.aliases,
				max_depth: stub.max_depth,
				expansion_hack: stub.expansion_hack,
				waterlogging: jigsaw::structure_waterlogging(ctx.def.name),
				base_height: &base_height,
			};
			jigsaw::add_pieces(&jctx, stub.center, stub.root, &mut ctx.random)?.into_iter().map(Piece::Jigsaw).collect()
		}
		ScatteredKind::RuinedPortal(portal) => {
			let (ox, oy, oz) = portal.origin;
			let biome = ctx.source.noise_biome(ox >> 2, oy >> 2, oz >> 2);
			let cold = portal.setup.can_be_cold && crate::worldgen::surface::cold_enough_to_snow(biome, ox, oy, oz, ctx.source.sea_level());
			let properties = templates::PortalProperties {
				placement: portal.setup.placement,
				cold,
				overgrown: portal.setup.overgrown,
				vines: portal.setup.vines,
			};
			let _ = position;
			vec![Piece::Template(templates::ruined_portal_piece(
				portal.location,
				portal.template,
				portal.origin,
				portal.rotation,
				portal.mirror,
				portal.pivot,
				properties,
				portal.setup.mossiness,
				portal.air_pocket,
				portal.setup.replace_with_blackstone,
			))]
		}
	})
}

/// `findGenerationPoint` of the structure type.
fn find_generation_point(ctx: &mut Context) -> Result<Option<Stub>, Missing> {
	let ocean_floor = HeightmapType::OceanFloorWg;
	let surface = HeightmapType::WorldSurfaceWg;
	Ok(match ctx.def.kind {
		StructureKind::BuriedTreasure => {
			let piece = BuriedTreasure::new(ctx.min_x() + 9, 90, ctx.min_z() + 9);
			ctx.on_top_of_chunk_center(ocean_floor, Pieces::List(vec![Piece::BuriedTreasure(piece)]))
		}
		StructureKind::Igloo => ctx.on_top_of_chunk_center(surface, Pieces::Scattered(ScatteredKind::Igloo)),
		StructureKind::SwampHut => ctx.on_top_of_chunk_center(surface, Pieces::Scattered(ScatteredKind::SwampHut)),
		StructureKind::OceanRuin {
			warm,
			large_probability,
			cluster_probability,
		} => ctx.on_top_of_chunk_center(
			ocean_floor,
			Pieces::Scattered(ScatteredKind::OceanRuin {
				warm,
				large_probability,
				cluster_probability,
			}),
		),
		StructureKind::Shipwreck {
			beached,
		} => ctx.on_top_of_chunk_center(
			if beached {
				surface
			} else {
				ocean_floor
			},
			Pieces::Scattered(ScatteredKind::Shipwreck(beached)),
		),
		StructureKind::DesertPyramid => single_piece(ctx, 21, 21, Pieces::Scattered(ScatteredKind::DesertPyramid)),
		StructureKind::JungleTemple => single_piece(ctx, 12, 15, Pieces::Scattered(ScatteredKind::JungleTemple)),
		StructureKind::OceanMonument => ocean_monument(ctx),
		StructureKind::EndCity | StructureKind::Mansion => {
			let (x, z) = (ctx.min_x() + 7, ctx.min_z() + 7);
			if !ctx.could_exist_in_terrain_column(x, z) {
				return Ok(None);
			}
			let rotation = Rotation::random(&mut ctx.random);
			let position = ctx.lowest_y_in_5_by_5_box(x, z, rotation);
			let pieces = if ctx.def.kind == StructureKind::EndCity {
				Pieces::Scattered(ScatteredKind::EndCity(position, rotation))
			} else {
				Pieces::Scattered(ScatteredKind::Mansion(position, rotation))
			};
			(position.1 >= 60).then_some(Stub {
				position,
				pieces,
			})
		}
		StructureKind::Stronghold => Some(Stub {
			position: (ctx.min_x(), 0, ctx.min_z()),
			pieces: Pieces::Scattered(ScatteredKind::Stronghold),
		}),
		StructureKind::Mineshaft {
			mesa,
		} => Some(mineshaft_start(ctx, mesa)),
		StructureKind::RuinedPortal(setups) => ruined_portal(ctx, setups)?,
		StructureKind::Jigsaw(jigsaw) => jigsaw_start(ctx, &jigsaw)?,
		StructureKind::NetherFossil {
			height,
		} => nether_fossil(ctx, height),
		StructureKind::NetherFortress => Some(Stub {
			position: (ctx.min_x(), 64, ctx.min_z()),
			pieces: Pieces::Scattered(ScatteredKind::Fortress),
		}),
	})
}

/// `NetherFossilStructure.findGenerationPoint`: a random column of the chunk and a random height,
/// then down the structure-free noise column to the first air block above soul sand or a block
/// with a sturdy top face. A fossil must stay above the sea level.
fn nether_fossil(ctx: &mut Context, height: StartHeight) -> Option<Stub> {
	let x = ctx.min_x() + ctx.random.next_int_bounded(16);
	let z = ctx.min_z() + ctx.random.next_int_bounded(16);
	let sea_level = ctx.source.sea_level();
	let mut y = height.sample(&mut ctx.random, &ctx.source.generation_context());
	let column = ctx.source.base_column(x, z);
	while y > sea_level {
		let current = column.block(y);
		y -= 1;
		let below = column.block(y);
		if is_air(current) && (block_name(below) == Some("minecraft:soul_sand") || is_face_sturdy(below, BlockFace::Top)) {
			break;
		}
	}
	(y > sea_level).then_some(Stub {
		position: (x, y, z),
		pieces: Pieces::Scattered(ScatteredKind::NetherFossil),
	})
}

/// `SinglePieceStructure.findGenerationPoint`: the four corners of the piece must be at the sea
/// level or higher.
fn single_piece(ctx: &Context, width: i32, depth: i32, pieces: Pieces) -> Option<Stub> {
	if !ctx.could_exist_in_terrain_column(ctx.min_x() + 8, ctx.min_z() + 8) {
		return None;
	}
	if ctx.lowest_y(ctx.min_x(), ctx.min_z(), width, depth) < ctx.source.sea_level() {
		return None;
	}
	Some(ctx.on_top_of_chunk_center_without_biome_check(HeightmapType::WorldSurfaceWg, pieces))
}

/// `OceanMonumentStructure.findGenerationPoint`: each biome within 29 blocks of the center must
/// be an ocean or a river. The piece is the `MonumentBuilding` (58 x 23 x 58 from Y 39), with a
/// random direction after the biome check.
fn ocean_monument(ctx: &Context) -> Option<Stub> {
	let (x, y, z) = (ctx.min_x() + 9, ctx.source.sea_level(), ctx.min_z() + 9);
	let radius = 29;
	for qz in (z - radius) >> 2..=(z + radius) >> 2 {
		for qx in (x - radius) >> 2..=(x + radius) >> 2 {
			for qy in (y - radius) >> 2..=(y + radius) >> 2 {
				if !REQUIRED_OCEAN_MONUMENT_SURROUNDING.contains(&ctx.source.noise_biome(qx, qy, qz)) {
					return None;
				}
			}
		}
	}
	ctx.on_top_of_chunk_center(HeightmapType::OceanFloorWg, Pieces::Scattered(ScatteredKind::Monument))
}

/// `MineshaftStructure.findGenerationPoint`: the pieces, then the move below the sea level (or,
/// for the mesa type, to a random height up to the surface).
fn mineshaft_start(ctx: &mut Context, mesa: bool) -> Stub {
	ctx.random.next_double();
	let (min_x, min_z) = (ctx.min_x(), ctx.min_z());
	let mut layout = mineshaft::generate(&mut ctx.random, min_x + 2, min_z + 2);
	let sea_level = ctx.source.sea_level();
	let dy = if mesa {
		let center = layout.bounding_box().map_or((min_x + 8, 50, min_z + 8), |b| b.center());
		let surface = ctx.source.base_height(center.0, center.2, HeightmapType::WorldSurfaceWg);
		let target = if surface <= sea_level {
			sea_level
		} else {
			ctx.random.next_int_bounded(surface - sea_level + 1) + sea_level
		};
		let dy = target - center.1;
		layout.offset_vertically(dy);
		dy
	} else {
		layout.move_below_sea_level(sea_level, ctx.source.generation_context().min_y, &mut ctx.random, 10)
	};
	Stub {
		position: (min_x + 8, 50 + dy, min_z),
		pieces: Pieces::List(layout.pieces.into_iter().map(|p| Piece::Mineshaft(p, mesa)).collect()),
	}
}

/// `Mth.randomBetweenInclusive`.
fn between_inclusive(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
	random.next_int_bounded(max - min + 1) + min
}

/// `RuinedPortalStructure.findGenerationPoint`.
fn ruined_portal(ctx: &mut Context, setups: &'static [RuinedPortalSetup]) -> Result<Option<Stub>, Missing> {
	let setup = if setups.len() > 1 {
		let total: f32 = setups.iter().map(|s| s.weight).sum();
		let mut pick = ctx.random.next_float();
		let mut chosen = None;
		for s in setups {
			pick -= s.weight / total;
			if pick < 0.0 {
				chosen = Some(s);
				break;
			}
		}
		chosen
	} else {
		setups.first()
	};
	let Some(setup) = setup else { return Err(Missing::Unsupported) };
	// `sample`: no random for a probability of 0 or 1.
	let p = setup.air_pocket_probability;
	let air_pocket = if p == 0.0 {
		false
	} else if p == 1.0 {
		true
	} else {
		ctx.random.next_float() < p
	};
	let location = if ctx.random.next_float() < 0.05 {
		GIANT_PORTALS[ctx.random.next_int_bounded(GIANT_PORTALS.len() as i32) as usize]
	} else {
		PORTALS[ctx.random.next_int_bounded(PORTALS.len() as i32) as usize]
	};
	let template = ctx.state.templates().and_then(|t| t.get(location)).ok_or(Missing::Template(location))?;
	let rotation = Rotation::random(&mut ctx.random);
	let mirror = if ctx.random.next_float() < 0.5 {
		Mirror::None
	} else {
		Mirror::FrontBack
	};
	let pivot = (template.size.0 / 2, 0, template.size.2 / 2);
	let base = (ctx.min_x(), 0, ctx.min_z());
	let b = template_box(base, rotation, pivot, mirror, template.size);
	let center = b.center();
	let kind = if setup.placement == PortalPlacement::OnOceanFloor {
		HeightmapType::OceanFloorWg
	} else {
		HeightmapType::WorldSurfaceWg
	};
	let surface_y = ctx.source.base_height(center.0, center.2, kind) - 1;
	let projected_y = portal_suitable_y(ctx, setup.placement, air_pocket, surface_y, b.y_span(), &b, kind);
	let origin = (base.0, projected_y, base.2);
	Ok(Some(Stub {
		position: origin,
		pieces: Pieces::Scattered(ScatteredKind::RuinedPortal(Box::new(PortalStub {
			location,
			template,
			origin,
			rotation,
			mirror,
			pivot,
			setup,
			air_pocket,
		}))),
	}))
}

/// `RuinedPortalStructure.findSuitableY`.
fn portal_suitable_y(ctx: &mut Context, placement: PortalPlacement, air_pocket: bool, surface_y: i32, y_span: i32, b: &BoundingBox, kind: HeightmapType) -> i32 {
	let min_y = ctx.source.level_min_y() + 15;
	let within = |random: &mut WorldgenRandom, min: i32, max: i32| {
		if min < max {
			between_inclusive(random, min, max)
		} else {
			max
		}
	};
	let new_y = match placement {
		PortalPlacement::InNether => {
			if air_pocket {
				between_inclusive(&mut ctx.random, 32, 100)
			} else if ctx.random.next_float() < 0.5 {
				between_inclusive(&mut ctx.random, 27, 29)
			} else {
				between_inclusive(&mut ctx.random, 29, 100)
			}
		}
		PortalPlacement::InMountain => within(&mut ctx.random, 70, surface_y - y_span),
		PortalPlacement::Underground => within(&mut ctx.random, min_y, surface_y - y_span),
		PortalPlacement::PartlyBuried => surface_y - y_span + between_inclusive(&mut ctx.random, 2, 8),
		PortalPlacement::OnLandSurface | PortalPlacement::OnOceanFloor => surface_y,
	};
	let columns = [(b.min_x, b.min_z), (b.max_x, b.min_z), (b.min_x, b.max_z), (b.max_x, b.max_z)].map(|(x, z)| ctx.source.base_column(x, z));
	let rules = crate::worldgen::reference::HeightmapRules::vanilla();
	let index = super::heightmap_index(kind);
	let mut y = new_y;
	while y > min_y {
		let solid = columns.iter().filter(|c| rules.flags(c.block(y))[index]).count();
		if solid >= 3 {
			return y;
		}
		y -= 1;
	}
	y
}

/// The jigsaw start of a stub, for its children.
struct JigsawStub {
	center: jigsaw::JigsawPiece,
	aliases: std::collections::HashMap<&'static str, &'static str>,
	root: BoundingBox,
	max_depth: i32,
	expansion_hack: bool,
}

/// `JigsawStructure.findGenerationPoint` and the start of `JigsawPlacement.addPieces`: the start
/// piece, its position on the heightmap, and the stub at its center. The children come after
/// the biome check.
fn jigsaw_start(ctx: &mut Context, jigsaw: &JigsawStructure) -> Result<Option<Stub>, Missing> {
	let generation = ctx.source.generation_context();
	let height = jigsaw.start_height.sample(&mut ctx.random, &generation);
	let position = (ctx.min_x(), height, ctx.min_z());
	let Some(templates) = ctx.state.templates_arc() else {
		return Err(Missing::Template(jigsaw.start_pool));
	};
	let aliases = jigsaw::alias_lookup(ctx.def.name, position, ctx.state.seed());
	let rotation = Rotation::random(&mut ctx.random);
	let pool_name = aliases.get(jigsaw.start_pool).copied().unwrap_or(jigsaw.start_pool);
	let Some(pool) = jigsaw::pool(pool_name) else { return Err(Missing::Unsupported) };
	let element = pool.random_template(&mut ctx.random);
	if element == jigsaw::Element::Empty {
		return Ok(None);
	}
	let missing = |name: String| Missing::Template(intern(name));
	let anchored = match jigsaw.start_jigsaw_name {
		Some(name) => match jigsaw::random_named_jigsaw(element, &templates, name, position, rotation, &mut ctx.random).map_err(missing)? {
			Some(p) => p,
			None => return Ok(None),
		},
		None => position,
	};
	let local_anchor = (anchored.0 - position.0, anchored.1 - position.1, anchored.2 - position.2);
	let adjusted = (position.0 - local_anchor.0, position.1 - local_anchor.1, position.2 - local_anchor.2);
	let waterlogging = jigsaw::structure_waterlogging(ctx.def.name);
	let Some(mut center) = jigsaw::center_piece(element, &templates, adjusted, rotation, waterlogging).map_err(missing)? else {
		return Ok(None);
	};
	let b = center.base.bounding_box;
	let center_x = (b.max_x + b.min_x) / 2;
	let center_z = (b.max_z + b.min_z) / 2;
	let bottom_y = match jigsaw.project_start_to_heightmap {
		None => adjusted.1,
		Some(kind) => {
			if !ctx.could_exist_in_column(center_x, center_z, ctx.source.level_min_y(), ctx.source.level_max_y()) {
				return Ok(None);
			}
			position.1 + ctx.source.base_height(center_x, center_z, kind)
		}
	};
	let ground = center.ground_level_delta;
	jigsaw::move_piece(&mut center, bottom_y - (b.min_y + ground));
	let b = center.base.bounding_box;
	let (bottom, top) = jigsaw.dimension_padding;
	let (min_y, max_y) = (ctx.source.level_min_y(), ctx.source.level_max_y());
	if (bottom, top) != (0, 0) && (b.min_y < min_y + bottom || b.max_y > max_y - top) {
		return Ok(None);
	}
	let center_y = bottom_y + local_anchor.1;
	let (h, v) = jigsaw.max_distance_from_center;
	let root = BoundingBox::new(
		center_x - h,
		(center_y - v).max(min_y + bottom),
		center_z - h,
		center_x + h,
		(center_y + v).min(max_y - top),
		center_z + h,
	);
	Ok(Some(Stub {
		position: (center_x, center_y, center_z),
		pieces: Pieces::Scattered(ScatteredKind::Jigsaw(Box::new(JigsawStub {
			center,
			aliases,
			root,
			max_depth: jigsaw.size,
			expansion_hack: jigsaw.use_expansion_hack,
		}))),
	}))
}
