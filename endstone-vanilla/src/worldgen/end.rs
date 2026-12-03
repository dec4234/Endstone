//! The vanilla 26.3 End terrain and biomes (milestone 16.2): the noise settings `minecraft:end`
//! and the biome source `minecraft:the_end`.
//!
//! The density functions come from the 26.3 data pack. The noise router is small, so this file
//! has it as code, in the same operation order as the compiled vanilla samplers:
//!
//! ```text
//! islands       = max((clamp(100 - distance_xz(0, 0), -100, 80) - 8) / 128, end_outer_islands)
//! sloped_cheese = islands + old_blended_noise(0.25, 0.25, 80, 160, smear 4)
//! final_density = squeeze(interpolated(0.64 * lerp(y_gradient(4..32), -0.234375,
//!                     lerp(y_gradient(56..312, 1 to 0), -23.4375, sloped_cheese)))) + beardifier
//! ```
//!
//! The noise cells are 8 x 4 x 8 blocks, from Y 0 to 128. A block with a density above 0 is end
//! stone, and each other block is air (the End has no aquifers, no fluid, no carvers, and its
//! surface rule gives end stone). The beardifier is 0, because no End structure changes the
//! terrain.
//!
//! The features (the spikes, chorus plants, end gateways, the small islands of
//! `minecraft:end_island_decorated`) and the structures (end cities) come in milestone 16.3.

use super::noise::{BlendedNoise, BlendedNoiseSettings, SimplexNoise, clamp, java_max, lerp, lerp_density, sqrt};
use super::random::RandomSource;
use super::seed::{BLENDED_NOISE_SEED, GenerationSeeds};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{ChunkGenerator, biome_id};
use endstone::{Chunk, ChunkPos};
use sandstone::protocol::game::world::block_states::END_STONE;

/// `minecraft:end/base_3d_noise`.
pub const END_BASE_3D_NOISE: BlendedNoiseSettings = BlendedNoiseSettings {
	xz_scale: 0.25,
	y_scale: 0.25,
	xz_factor: 80.0,
	y_factor: 160.0,
	smear_scale_multiplier: 4.0,
};

/// The noise settings `minecraft:end`: the noise starts at Y 0 and is 128 blocks high.
pub const NOISE_MIN_Y: i32 = 0;
pub const NOISE_HEIGHT: i32 = 128;
/// `cell_size_xz` and `cell_size_y` of the `interpolated` function.
const CELL_XZ: i32 = 8;
const CELL_Y: i32 = 4;

/// The End biomes, in the order of `TheEndBiomeSource`.
pub const THE_END: &str = "minecraft:the_end";
pub const END_HIGHLANDS: &str = "minecraft:end_highlands";
pub const END_MIDLANDS: &str = "minecraft:end_midlands";
pub const SMALL_END_ISLANDS: &str = "minecraft:small_end_islands";
pub const END_BARRENS: &str = "minecraft:end_barrens";

/// The End noise router for one world seed.
#[derive(Debug, Clone)]
pub struct EndNoise {
	island_noise: SimplexNoise,
	base_3d: BlendedNoise,
}

impl EndNoise {
	pub fn new(seed: i64) -> Self {
		// The End noise settings use `legacy_random_source: true`.
		let seeds = GenerationSeeds::new(seed, true);
		let mut island_random = seeds.end_islands();
		island_random.consume_count(17292);
		Self {
			island_noise: SimplexNoise::new(&mut island_random, true),
			base_3d: BlendedNoise::new(END_BASE_3D_NOISE, &mut seeds.named(BLENDED_NOISE_SEED)),
		}
	}

	/// `EndIslandFunction.getHeightValue`: the height of the outer islands near a point of the
	/// 8 block grid. Vanilla starts at -100 and takes the highest island around.
	fn outer_island_height(&self, x: i32, z: i32) -> f32 {
		let (cx, cz) = (x / 2, z / 2);
		let (rx, rz) = (x % 2, z % 2);
		let mut height = -100.0f32;
		for m in -12..=12 {
			for n in -12..=12 {
				let ix = cx.wrapping_add(m) as i64;
				let iz = cz.wrapping_add(n) as i64;
				if ix * ix + iz * iz > 4096 && self.island_noise.get(ix as f64, iz as f64) < -0.9f32 {
					let size = ((ix as f32).abs() * 3439.0 + (iz as f32).abs() * 147.0) % 13.0 + 9.0;
					let dx = (rx - m * 2) as f32;
					let dz = (rz - n * 2) as f32;
					let island = clamp(100.0 - sqrt(dx * dx + dz * dz) * size, -100.0, 80.0);
					height = java_max(height, island);
				}
			}
		}
		height
	}

	/// `minecraft:end_outer_islands` at a block column.
	fn outer_islands(&self, x: i32, z: i32) -> f32 {
		(self.outer_island_height(x / 8, z / 8) - 8.0) / 128.0
	}

	/// `minecraft:end/islands` at a block column (it is a slice at Y 0, so Y has no effect): the
	/// main island around 0, 0, or the outer islands.
	pub fn islands(&self, x: i32, z: i32) -> f32 {
		// distance_to_point (euclidean) to 0, 0, 0 at Y 0.
		let dx = 0i32.wrapping_sub(x) as f32;
		let dz = 0i32.wrapping_sub(z) as f32;
		let distance = sqrt(dx * dx + 0.0 * 0.0 + dz * dz);
		let main = (clamp(100.0 - distance, -100.0, 80.0) - 8.0) * 0.0078125;
		java_max(main, self.outer_islands(x, z))
	}

	/// The input of the `interpolated` function at a block: everything in `final_density` below
	/// the interpolation. `islands` is the value of `islands(x, z)`.
	fn cell_corner(&self, x: i32, y: i32, z: i32, islands: f32) -> f32 {
		let sloped_cheese = islands + self.base_3d.sample(x, y, z);
		// gradient Y 56 (1.0) to 312 (0.0).
		let top = 1.0f32 + (y.clamp(56, 312) - 56) as f32 * ((0.0f32 - 1.0) / (312 - 56) as f32);
		let upper = lerp_density(top, -23.4375, sloped_cheese);
		// gradient Y 4 (0.0) to 32 (1.0).
		let bottom = 0.0f32 + (y.clamp(4, 32) - 4) as f32 * ((1.0f32 - 0.0) / (32 - 4) as f32);
		let lower = lerp_density(bottom, -0.234375, upper);
		// blend_density gives its input when there is no blending, then mul 0.64.
		lower * 0.64
	}

	/// The `final_density` of each block of a chunk from `NOISE_MIN_Y` up, as `[x][y][z]` with Y
	/// relative to `NOISE_MIN_Y`.
	pub fn chunk_densities(&self, pos: ChunkPos) -> Vec<f32> {
		let (min_x, min_z) = (pos.x * 16, pos.z * 16);
		let cells_xz = (16 / CELL_XZ) as usize;
		let cells_y = (NOISE_HEIGHT / CELL_Y) as usize;
		let (cx_count, cy_count, cz_count) = (cells_xz + 1, cells_y + 1, cells_xz + 1);

		// The interpolated function samples its input at each cell corner.
		let mut corners = vec![0.0f32; cx_count * cy_count * cz_count];
		let corner_index = |cx: usize, cy: usize, cz: usize| (cx * cz_count + cz) * cy_count + cy;
		for cx in 0..cx_count {
			for cz in 0..cz_count {
				let x = min_x + cx as i32 * CELL_XZ;
				let z = min_z + cz as i32 * CELL_XZ;
				let islands = self.islands(x, z);
				for cy in 0..cy_count {
					let y = NOISE_MIN_Y + cy as i32 * CELL_Y;
					corners[corner_index(cx, cy, cz)] = self.cell_corner(x, y, z, islands);
				}
			}
		}

		// `InterpolatedFunction.fillCell`: Z, then X, then Y, and Y adds one step for each block.
		let height = NOISE_HEIGHT as usize;
		let mut out = vec![0.0f32; 16 * height * 16];
		let cell_xz_inv = 1.0f32 / CELL_XZ as f32;
		let cell_y_inv = 1.0f32 / CELL_Y as f32;
		for cz in 0..cells_xz {
			for cx in 0..cells_xz {
				for cy in 0..cells_y {
					let v = |dx: usize, dy: usize, dz: usize| corners[corner_index(cx + dx, cy + dy, cz + dz)];
					for dz in 0..CELL_XZ as usize {
						let tz = dz as f32 * cell_xz_inv;
						let x0y0 = lerp(tz, v(0, 0, 0), v(0, 0, 1));
						let x0y1 = lerp(tz, v(0, 1, 0), v(0, 1, 1));
						let x1y0 = lerp(tz, v(1, 0, 0), v(1, 0, 1));
						let x1y1 = lerp(tz, v(1, 1, 0), v(1, 1, 1));
						for dx in 0..CELL_XZ as usize {
							let tx = dx as f32 * cell_xz_inv;
							let y0 = lerp(tx, x0y0, x1y0);
							let y1 = lerp(tx, x0y1, x1y1);
							let step = (y1 - y0) * cell_y_inv;
							let mut value = y0 + step * 0.0;
							let bx = cx * CELL_XZ as usize + dx;
							let bz = cz * CELL_XZ as usize + dz;
							for dy in 0..CELL_Y as usize {
								let by = cy * CELL_Y as usize + dy;
								// squeeze, then add the beardifier (0).
								out[(bx * height + by) * 16 + bz] = squeeze(value) + 0.0;
								value += step;
							}
						}
					}
				}
			}
		}
		out
	}

	/// `TheEndBiomeSource.getNoiseBiome`. The biome depends on the chunk only: the main island
	/// within 64 chunks of 0, 0, else the `islands` value at the center of the chunk.
	pub fn biome(&self, chunk_x: i32, chunk_z: i32) -> &'static str {
		let (sx, sz) = (chunk_x as i64, chunk_z as i64);
		if sx * sx + sz * sz <= 4096 {
			return THE_END;
		}
		let x = (chunk_x.wrapping_mul(2).wrapping_add(1)).wrapping_mul(8);
		let z = (chunk_z.wrapping_mul(2).wrapping_add(1)).wrapping_mul(8);
		let erosion = self.islands(x, z) as f64;
		if erosion > 0.25 {
			END_HIGHLANDS
		} else if erosion >= -0.0625 {
			END_MIDLANDS
		} else if erosion < -0.21875 {
			SMALL_END_ISLANDS
		} else {
			END_BARRENS
		}
	}
}

/// The `squeeze` density function: `c / 2 - c³ / 24`, with `c` the value clamped to -1..1.
fn squeeze(value: f32) -> f32 {
	let c = clamp(value, -1.0, 1.0);
	c / 2.0 - c * c * c / 24.0
}

/// The vanilla End terrain as a `ChunkGenerator`: the main island, the outer islands, and the
/// five End biomes. It does not make features or structures yet (milestone 16.3).
#[derive(Debug, Clone)]
pub struct EndGenerator {
	noise: EndNoise,
	dimension: DimensionType,
}

impl EndGenerator {
	/// A generator for the End of the world with this seed. `dimension` is the End dimension type
	/// (or another type that has Y 0 to 128).
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		Self {
			noise: EndNoise::new(seed),
			dimension,
		}
	}

	pub fn noise(&self) -> &EndNoise {
		&self.noise
	}
}

impl ChunkGenerator for EndGenerator {
	fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
		chunk.fill_biome(biome_id(self.noise.biome(pos.x, pos.z)));
		let densities = self.noise.chunk_densities(pos);
		let height = NOISE_HEIGHT as usize;
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		for x in 0..16usize {
			for z in 0..16usize {
				for y in min_y..max_y {
					let by = (y - NOISE_MIN_Y) as usize;
					if densities[(x * height + by) * 16 + z] > 0.0 {
						chunk.set_block(x as u8, y, z as u8, END_STONE);
					}
				}
			}
		}
	}

	/// The Y above the highest end stone of the column, or Y 64 over the void.
	fn surface_y(&self, x: i32, z: i32) -> i32 {
		let densities = self.noise.chunk_densities(ChunkPos::of_block(x, z));
		let (bx, bz) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
		let height = NOISE_HEIGHT as usize;
		(0..height).rev().find(|by| densities[(bx * height + by) * 16 + bz] > 0.0).map_or(64, |by| NOISE_MIN_Y + by as i32 + 1)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_main_island_is_at_the_origin() {
		let generator = EndGenerator::new(12345, DimensionType::THE_END);
		let top = generator.surface_y(0, 0);
		assert!((40..90).contains(&top), "the main island top at 0, 0 is {top}");
		// The void between the main island and the outer islands.
		assert_eq!(generator.surface_y(400, 400), 64);
		let mut chunk = Chunk::new(ChunkPos::new(0, 0), &DimensionType::THE_END);
		generator.generate(ChunkPos::new(0, 0), &mut chunk);
		assert_eq!(chunk.block(0, top - 1, 0), Some(END_STONE));
		assert_eq!(chunk.biome(0, 64, 0), Some(biome_id(THE_END)));
	}

	#[test]
	fn outer_biomes_follow_the_islands_value() {
		let noise = EndNoise::new(12345);
		assert_eq!(noise.biome(64, 0), THE_END);
		assert_eq!(noise.biome(-40, 45), THE_END, "40² + 45² <= 4096");
		let outer: Vec<_> = (100..140).map(|x| noise.biome(x, 7)).collect();
		assert!(outer.iter().all(|b| *b != THE_END));
		assert!(outer.contains(&SMALL_END_ISLANDS), "{outer:?}");
	}

	#[test]
	fn squeeze_matches_vanilla() {
		assert_eq!(squeeze(0.0), 0.0);
		assert_eq!(squeeze(5.0), 0.5 - 1.0 / 24.0);
		assert_eq!(squeeze(-1.0), -0.5 + 1.0 / 24.0);
	}
}
