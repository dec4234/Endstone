//! `Structure.generate` for one structure in one chunk (26.3): `findGenerationPoint` of each
//! structure type, the biome check of the stub position (`findValidGenerationPoint`), and the box
//! of the pieces where this module builds them.

use super::data::REQUIRED_OCEAN_MONUMENT_SURROUNDING;
use super::mineshaft;
use super::{
	BoundingBox, Direction, JigsawStructure, Mirror, PoolElement, PortalPlacement, Rotation, RuinedPortalSetup, StructureDef, StructureKind, StructureSource, StructureState, TryResult, start_pool,
	template_box, transform,
};
use crate::worldgen::feature::HeightmapType;
use crate::worldgen::random::{LegacyRandom, Random, RandomSource, WorldgenRandom};
use endstone::ChunkPos;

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
	/// The box of the pieces.
	Box(BoundingBox),
	/// One `ScatteredFeaturePiece` at the chunk corner and Y 64, with a random direction (made
	/// after the biome check, with the random of the context): width, height, and depth.
	Scattered(i32, i32, i32),
	/// The pieces are milestone F7.
	Unknown,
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

/// `Structure.generate` of one structure in a chunk, as a `TryResult`.
pub fn try_structure(state: &StructureState, source: &dyn StructureSource, def: &'static StructureDef, pos: ChunkPos) -> TryResult {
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
		Ok(None) => return TryResult::None,
		Err(Missing::Template(id)) => return TryResult::NoTemplate(id),
		Err(Missing::Unsupported) => return TryResult::Unsupported,
	};
	if !ctx.is_valid_biome_at(stub.position) {
		return TryResult::Biome(stub.position);
	}
	let pieces_box = match stub.pieces {
		Pieces::Box(b) => Some(b),
		Pieces::Scattered(width, height, depth) => {
			let direction = Direction::random_horizontal(&mut ctx.random);
			let (x, y, z) = (ctx.min_x(), 64, ctx.min_z());
			Some(if direction.is_z_axis() {
				BoundingBox::new(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
			} else {
				BoundingBox::new(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
			})
		}
		Pieces::Unknown => None,
	};
	TryResult::Valid(stub.position, pieces_box)
}

/// `findGenerationPoint` of the structure type.
fn find_generation_point(ctx: &mut Context) -> Result<Option<Stub>, Missing> {
	let ocean_floor = HeightmapType::OceanFloorWg;
	let surface = HeightmapType::WorldSurfaceWg;
	Ok(match ctx.def.kind {
		StructureKind::BuriedTreasure => {
			let b = BoundingBox::of_block(ctx.min_x() + 9, 90, ctx.min_z() + 9);
			ctx.on_top_of_chunk_center(ocean_floor, Pieces::Box(b))
		}
		StructureKind::Igloo => ctx.on_top_of_chunk_center(surface, Pieces::Unknown),
		StructureKind::SwampHut => ctx.on_top_of_chunk_center(surface, Pieces::Scattered(7, 7, 9)),
		StructureKind::OceanRuin {
			..
		} => ctx.on_top_of_chunk_center(ocean_floor, Pieces::Unknown),
		StructureKind::Shipwreck {
			beached,
		} => ctx.on_top_of_chunk_center(
			if beached {
				surface
			} else {
				ocean_floor
			},
			Pieces::Unknown,
		),
		StructureKind::DesertPyramid => single_piece(ctx, 21, 21, Pieces::Scattered(21, 15, 21)),
		StructureKind::JungleTemple => single_piece(ctx, 12, 15, Pieces::Scattered(12, 10, 15)),
		StructureKind::OceanMonument => ocean_monument(ctx),
		StructureKind::EndCity | StructureKind::Mansion => {
			let (x, z) = (ctx.min_x() + 7, ctx.min_z() + 7);
			if !ctx.could_exist_in_terrain_column(x, z) {
				return Ok(None);
			}
			let rotation = Rotation::random(&mut ctx.random);
			let position = ctx.lowest_y_in_5_by_5_box(x, z, rotation);
			(position.1 >= 60).then_some(Stub {
				position,
				pieces: Pieces::Unknown,
			})
		}
		StructureKind::Stronghold => Some(Stub {
			position: (ctx.min_x(), 0, ctx.min_z()),
			pieces: Pieces::Unknown,
		}),
		StructureKind::Mineshaft {
			mesa,
		} => Some(mineshaft_start(ctx, mesa)),
		StructureKind::RuinedPortal(setups) => ruined_portal(ctx, setups)?,
		StructureKind::Jigsaw(jigsaw) => jigsaw_start(ctx, &jigsaw)?,
		StructureKind::NetherFortress | StructureKind::NetherFossil => return Err(Missing::Unsupported),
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
/// be an ocean or a river. The box is the `MonumentBuilding` (58 x 23 x 58 from Y 39).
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
	let (west, north) = (ctx.min_x() - 29, ctx.min_z() - 29);
	let b = BoundingBox::new(west, 39, north, west + 57, 39 + 22, north + 57);
	ctx.on_top_of_chunk_center(HeightmapType::OceanFloorWg, Pieces::Box(b))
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
		pieces: layout.bounding_box().map_or(Pieces::Unknown, Pieces::Box),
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
		pieces: Pieces::Box(template_box(origin, rotation, pivot, mirror, template.size)),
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

/// `JigsawStructure.findGenerationPoint` and the start of `JigsawPlacement.addPieces`: the start
/// piece, its position on the heightmap, and the stub at its center. The other pieces are
/// milestone F7.
fn jigsaw_start(ctx: &mut Context, jigsaw: &JigsawStructure) -> Result<Option<Stub>, Missing> {
	let generation = ctx.source.generation_context();
	let height = jigsaw.start_height.sample(&mut ctx.random, &generation);
	let position = (ctx.min_x(), height, ctx.min_z());
	let rotation = Rotation::random(&mut ctx.random);
	let Some(pool) = start_pool(jigsaw.start_pool) else { return Err(Missing::Unsupported) };
	let PoolElement::Single {
		location,
		..
	} = pool.random_template(&mut ctx.random)
	else {
		return Ok(None);
	};
	let template = ctx.state.templates().and_then(|t| t.get(location)).ok_or(Missing::Template(location))?;
	let anchored = match jigsaw.start_jigsaw_name {
		Some(name) => {
			// `getRandomNamedJigsaw`: the shuffle uses the random, but the vanilla start pools have
			// one jigsaw of each start name, so the order does not change the result.
			let Some(jigsaw_block) = template.jigsaws.iter().find(|j| j.name == name) else {
				return Ok(None);
			};
			let p = transform(jigsaw_block.pos, Mirror::None, rotation, (0, 0, 0));
			(p.0 + position.0, p.1 + position.1, p.2 + position.2)
		}
		None => position,
	};
	let local_anchor = (anchored.0 - position.0, anchored.1 - position.1, anchored.2 - position.2);
	let adjusted = (position.0 - local_anchor.0, position.1 - local_anchor.1, position.2 - local_anchor.2);
	let b = template_box(adjusted, rotation, (0, 0, 0), Mirror::None, template.size);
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
	// `getGroundLevelDelta` of a single pool element is 1.
	let ground_delta = 1;
	let b = b.moved(0, bottom_y - (b.min_y + ground_delta), 0);
	let (bottom, top) = jigsaw.dimension_padding;
	if (bottom, top) != (0, 0) {
		let min = ctx.source.level_min_y() + bottom;
		let max = ctx.source.level_max_y() - top;
		if b.min_y < min || b.max_y > max {
			return Ok(None);
		}
	}
	let center_y = bottom_y + local_anchor.1;
	Ok(Some(Stub {
		position: (center_x, center_y, center_z),
		pieces: Pieces::Unknown,
	}))
}
