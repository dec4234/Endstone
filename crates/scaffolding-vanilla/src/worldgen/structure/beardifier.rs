//! `Beardifier` of vanilla 26.3: the density that the structures with a terrain adaptation add to
//! the noise fill (`final_density` adds it to the rest of the router, per block).

use super::jigsaw::Projection;
use super::{BoundingBox, Piece, StructureStart, TerrainAdaptation};
use std::sync::OnceLock;

/// A piece with a terrain adaptation (`Beardifier.Rigid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rigid {
	b: BoundingBox,
	adaptation: TerrainAdaptation,
	ground_level_delta: i32,
}

/// A jigsaw junction near the chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Junction {
	x: i32,
	ground_y: i32,
	z: i32,
}

/// The beardifier of one chunk.
#[derive(Debug, Clone, Default)]
pub struct Beardifier {
	rigids: Vec<Rigid>,
	junctions: Vec<Junction>,
	affected: Option<BoundingBox>,
}

/// `BEARD_KERNEL`: `exp(-distance² / 16)` on a 24 x 24 x 24 grid, by Z, X, and Y.
fn kernel() -> &'static [f32] {
	static KERNEL: OnceLock<Vec<f32>> = OnceLock::new();
	KERNEL.get_or_init(|| {
		let mut out = vec![0.0f32; 24 * 24 * 24];
		for zi in 0..24 {
			for xi in 0..24 {
				for yi in 0..24 {
					let (dx, dy, dz) = ((xi - 12) as f64, (yi - 12) as f64 + 0.5, (zi - 12) as f64);
					let distance = dx * dx + dy * dy + dz * dz;
					out[(zi * 24 * 24 + xi * 24 + yi) as usize] = (std::f64::consts::E.powf(-distance / 16.0)) as f32;
				}
			}
		}
		out
	})
}

/// `Mth.fastInvSqrt(double)`.
fn fast_inv_sqrt(x: f64) -> f64 {
	let half = 0.5 * x;
	let mut i = x.to_bits() as i64;
	i = 0x5FE6_EB50_C7B5_37AA - (i >> 1);
	let y = f64::from_bits(i as u64);
	y * (1.5 - half * y * y)
}

/// `getBuryContribution`.
fn bury(dx: f32, dy: f32, dz: f32) -> f32 {
	let distance = dx * dx + dy * dy + dz * dz;
	if distance >= 36.0 {
		0.0
	} else {
		1.0 - distance.sqrt() / 6.0
	}
}

/// `getBeardContribution`.
fn beard(dx: i32, dy: i32, dz: i32, to_ground: i32) -> f32 {
	let (xi, yi, zi) = (dx + 12, dy + 12, dz + 12);
	if !(0..24).contains(&xi) || !(0..24).contains(&yi) || !(0..24).contains(&zi) {
		return 0.0;
	}
	let offset = to_ground as f32 + 0.5;
	let distance = dx as f32 * dx as f32 + offset * offset + dz as f32 * dz as f32;
	let value = -offset * fast_inv_sqrt((distance / 2.0) as f64) as f32 / 2.0;
	value * kernel()[(zi * 24 * 24 + xi * 24 + yi) as usize]
}

impl Beardifier {
	/// The terrain adjustment of a single rigid piece with no jigsaw junctions.
	pub fn for_rigid_piece(b: BoundingBox, adaptation: TerrainAdaptation, ground_level_delta: i32) -> Self {
		Self {
			rigids: vec![Rigid {
				b,
				adaptation,
				ground_level_delta,
			}],
			junctions: Vec::new(),
			affected: Some(b.inflated(24)),
		}
	}

	/// `forStructuresInChunk`: the pieces and the junctions of the starts with a terrain
	/// adaptation within 12 blocks of the chunk. `starts` are the starts that reference the chunk.
	pub fn for_chunk(starts: &[StructureStart], chunk_x: i32, chunk_z: i32) -> Self {
		let (min_x, min_z) = (chunk_x * 16, chunk_z * 16);
		let mut out = Self::default();
		let include = |b: BoundingBox, out: &mut Self| match &mut out.affected {
			Some(a) => a.encapsulate(&b),
			None => out.affected = Some(b),
		};
		for start in starts.iter().filter(|s| s.structure.terrain_adaptation != TerrainAdaptation::None) {
			let adaptation = start.structure.terrain_adaptation;
			let Some(pieces) = &start.pieces else { continue };
			let pieces = pieces.lock().unwrap_or_else(|e| e.into_inner());
			for piece in pieces.iter() {
				let b = piece.bounding_box();
				if !b.is_close_to_chunk(chunk_x, chunk_z, 12) {
					continue;
				}
				match piece {
					Piece::Jigsaw(j) => {
						if j.element.projection() == Projection::Rigid {
							out.rigids.push(Rigid {
								b,
								adaptation,
								ground_level_delta: j.ground_level_delta,
							});
							include(b, &mut out);
						}
						for junction in &j.junctions {
							let (x, z) = (junction.source_x, junction.source_z);
							if x > min_x - 12 && z > min_z - 12 && x < min_x + 15 + 12 && z < min_z + 15 + 12 {
								out.junctions.push(Junction {
									x,
									ground_y: junction.source_ground_y,
									z,
								});
								include(BoundingBox::of_block(x, junction.source_ground_y, z), &mut out);
							}
						}
					}
					_ => {
						out.rigids.push(Rigid {
							b,
							adaptation,
							ground_level_delta: 0,
						});
						include(b, &mut out);
					}
				}
			}
		}
		out.affected = out.affected.map(|b| b.inflated(24));
		out
	}

	/// True if no block of the box has a value.
	pub fn is_empty_in(&self, b: &BoundingBox) -> bool {
		self.affected.is_none_or(|a| !a.intersects(b))
	}

	/// `sampleValue`.
	pub fn value(&self, x: i32, y: i32, z: i32) -> f32 {
		match self.affected {
			Some(a) if a.is_inside(x, y, z) => self.value_unchecked(x, y, z),
			_ => 0.0,
		}
	}

	/// `sampleValueUnchecked`.
	fn value_unchecked(&self, x: i32, y: i32, z: i32) -> f32 {
		let mut value = 0.0f32;
		for rigid in &self.rigids {
			let b = &rigid.b;
			let dx = 0.max((b.min_x - x).max(x - b.max_x));
			let dz = 0.max((b.min_z - z).max(z - b.max_z));
			let ground_y = b.min_y + rigid.ground_level_delta;
			let to_ground = y - ground_y;
			let dy = match rigid.adaptation {
				TerrainAdaptation::None => 0,
				TerrainAdaptation::Bury | TerrainAdaptation::BeardThin => to_ground,
				TerrainAdaptation::BeardBox => 0.max((ground_y - y).max(y - b.max_y)),
				TerrainAdaptation::Encapsulate => 0.max((b.min_y - y).max(y - b.max_y)),
			};
			value += match rigid.adaptation {
				TerrainAdaptation::None => 0.0,
				TerrainAdaptation::Bury => bury(dx as f32, dy as f32 / 2.0, dz as f32),
				TerrainAdaptation::BeardThin | TerrainAdaptation::BeardBox => beard(dx, dy, dz, to_ground) * 0.8,
				TerrainAdaptation::Encapsulate => bury(dx as f32 / 2.0, dy as f32 / 2.0, dz as f32 / 2.0) * 0.8,
			};
		}
		for junction in &self.junctions {
			let (dx, dy, dz) = (x - junction.x, y - junction.ground_y, z - junction.z);
			value += beard(dx, dy, dz, dy) * 0.4;
		}
		value
	}
}
