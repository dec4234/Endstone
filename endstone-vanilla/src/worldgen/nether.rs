//! The vanilla Nether biome source and noise stage.

use super::aquifer::{FluidPicker, disabled_substance};
use super::climate::{Parameter, ParameterList, ParameterPoint, TargetPoint};
use super::noise::DensityVolume;
use super::router::{NoiseRouter, nether_compiler};
use super::sampler::{Compiler, Sampler, SamplerContext};
use super::seed::obfuscate_seed;
use super::structure::beardifier::Beardifier;
use super::structure::{BoundingBox, NoiseColumn};
use super::surface::BiomeZoom;
use endstone::instance::dimension::DimensionType;
use endstone::{Chunk, ChunkPos};
use sandstone::protocol::game::world::block_states::{AIR, LAVA, NETHERRACK};
use std::sync::{Arc, OnceLock};

pub const NOISE_MIN_Y: i32 = 0;
pub const NOISE_HEIGHT: i32 = 128;
pub const SEA_LEVEL: i32 = 32;
pub(super) const LEGACY_RANDOM_SOURCE: bool = true;
pub(super) const DEFAULT_BLOCK: i32 = NETHERRACK;
pub(super) const FLUID_PICKER: FluidPicker = FluidPicker::new(SEA_LEVEL, LAVA);

/// `MultiNoiseBiomeSourceParameterList.Preset.NETHER`, in preset order.
pub fn parameter_list() -> &'static ParameterList<&'static str> {
	static LIST: OnceLock<ParameterList<&'static str>> = OnceLock::new();
	LIST.get_or_init(|| {
		let zero = Parameter::point(0.0);
		let point = |temperature, humidity, offset| ParameterPoint::new(Parameter::point(temperature), Parameter::point(humidity), zero, zero, zero, zero, offset);
		ParameterList::new(vec![
			(point(0.0, 0.0, 0.0), "minecraft:nether_wastes"),
			(point(0.0, -0.5, 0.0), "minecraft:soul_sand_valley"),
			(point(0.4, 0.0, 0.0), "minecraft:crimson_forest"),
			(point(0.0, 0.5, 0.375), "minecraft:warped_forest"),
			(point(-0.5, 0.0, 0.175), "minecraft:basalt_deltas"),
		])
	})
}

pub struct NetherBiomeSource {
	temperature: Arc<Sampler>,
	vegetation: Arc<Sampler>,
}

impl NetherBiomeSource {
	fn new(compiler: &mut Compiler, router: &NoiseRouter) -> Self {
		Self {
			temperature: compiler.sampler(&router.temperature),
			vegetation: compiler.sampler(&router.vegetation),
		}
	}

	fn sample(&self, context: &mut SamplerContext, quart_x: i32, quart_z: i32) -> TargetPoint {
		let (x, z) = (quart_x << 2, quart_z << 2);
		TargetPoint::new(self.temperature.sample(context, x, 0, z), self.vegetation.sample(context, x, 0, z), 0.0, 0.0, 0.0, 0.0)
	}

	/// The noise biome at a quart position. The Nether climate is constant along Y.
	pub fn biome_at(&self, quart_x: i32, _quart_y: i32, quart_z: i32) -> &'static str {
		parameter_list().find_value(&self.sample(&mut SamplerContext::uncached(), quart_x, quart_z), &mut None)
	}

	fn chunk_biomes(&self, pos: ChunkPos, height: i32) -> Vec<&'static str> {
		let size_y = height >> 2;
		let mut context = SamplerContext::cached();
		let targets: [TargetPoint; 16] = std::array::from_fn(|i| self.sample(&mut context, pos.x * 4 + (i % 4) as i32, pos.z * 4 + (i / 4) as i32));
		let mut biomes = vec![""; (size_y * 16) as usize];
		let mut last = None;
		let list = parameter_list();
		// Search in vanilla's section order, then X, Y, Z within each section. The
		// previous result can decide an exact tie even though the climate is independent of Y.
		for section in 0..size_y / 4 {
			for x in 0..4 {
				for y in 0..4 {
					for z in 0..4 {
						let quart_y = section * 4 + y;
						let column = (z * 4 + x) as usize;
						biomes[quart_y as usize * 16 + column] = list.find_value(&targets[column], &mut last);
					}
				}
			}
		}
		biomes
	}
}

pub struct NetherGenerator {
	biomes: NetherBiomeSource,
	final_density: Arc<Sampler>,
	zoom_seed: i64,
	dimension: DimensionType,
}

impl NetherGenerator {
	pub fn new(seed: i64, dimension: DimensionType) -> Self {
		let router = NoiseRouter::nether();
		let mut compiler = nether_compiler(seed);
		Self {
			biomes: NetherBiomeSource::new(&mut compiler, &router),
			final_density: compiler.sampler(&router.final_density),
			zoom_seed: obfuscate_seed(seed),
			dimension,
		}
	}

	pub fn biomes(&self) -> &NetherBiomeSource {
		&self.biomes
	}

	pub fn fill_biomes(&self, pos: ChunkPos, chunk: &mut Chunk) {
		super::fill_biomes(chunk, &self.biomes.chunk_biomes(pos, self.dimension.height), self.dimension.min_y);
	}

	/// Block-level biome lookup for a chunk using its neighbors' quart biomes.
	pub fn biome_zoom(&self, pos: ChunkPos) -> BiomeZoom {
		BiomeZoom::new(self.zoom_seed, pos, self.dimension.min_y, self.dimension.height, |p| {
			self.biomes.chunk_biomes(p, self.dimension.height).into()
		})
	}

	fn noise_range(&self) -> (i32, i32) {
		let min_y = NOISE_MIN_Y.max(self.dimension.min_y);
		let max_y = (NOISE_MIN_Y + NOISE_HEIGHT).min(self.dimension.min_y + self.dimension.height);
		(min_y, (max_y - min_y).max(0))
	}

	fn densities(&self, volume: &DensityVolume) -> Vec<f32> {
		let mut densities = vec![0.0; volume.size()];
		self.final_density.sample_volume(&mut SamplerContext::cached(), &mut densities, volume);
		densities
	}

	/// The structure-free noise column from `NoiseBasedChunkGenerator.getBaseColumn`.
	pub fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
		let (min_y, height) = self.noise_range();
		let states = if height == 0 {
			Vec::new()
		} else {
			let volume = DensityVolume::new(1, height, 1, x, min_y, z);
			self.densities(&volume).into_iter().enumerate().map(|(y, density)| substance(x, min_y + y as i32, z, density)).collect()
		};
		NoiseColumn {
			min_y,
			states,
		}
	}

	/// Fill the noise range using the supplied structure terrain adjustment.
	pub fn fill_noise(&self, pos: ChunkPos, chunk: &mut Chunk, beardifier: &Beardifier) {
		let (min_y, height) = self.noise_range();
		if height == 0 {
			return;
		}
		let volume = DensityVolume::new(16, height, 16, pos.x * 16, min_y, pos.z * 16);
		let densities = self.densities(&volume);
		let chunk_box = BoundingBox::new(volume.min_x, min_y, volume.min_z, volume.block_x(15), min_y + height - 1, volume.block_z(15));
		let adapted = !beardifier.is_empty_in(&chunk_box);
		for z in 0..16 {
			let block_z = volume.block_z(z);
			for x in 0..16 {
				let block_x = volume.block_x(x);
				for y in (0..height).rev() {
					let block_y = volume.block_y(y);
					let mut density = densities[volume.index(x, y, z)];
					if adapted {
						density += beardifier.value(block_x, block_y, block_z);
					}
					let state = substance(block_x, block_y, block_z, density);
					if state != AIR {
						chunk.set_block(x as u8, block_y, z as u8, state);
					}
				}
			}
		}
	}
}

fn substance(x: i32, y: i32, z: i32, density: f32) -> i32 {
	disabled_substance(&FLUID_PICKER, x, y, z, density as f64).unwrap_or(DEFAULT_BLOCK)
}
