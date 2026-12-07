//! The vanilla 26.3 Nether biomes: the parameter list of the preset `minecraft:nether`
//! (`MultiNoiseBiomeSourceParameterList.Preset.NETHER`) and the chunk path of
//! `MultiNoiseBiomeSource`.
//!
//! The Nether climate has only the temperature and the vegetation, and it does not change along
//! Y. `NetherBiomeSource` samples the two climate functions of the router at each column of 4 x 4
//! cells, then searches the biome of each cell in vanilla's order.

use super::climate::{Parameter, ParameterList, ParameterPoint, TargetPoint};
use super::router::NoiseRouter;
use super::sampler::{Compiler, Sampler, SamplerContext};
use scaffolding_core::ChunkPos;
use std::sync::{Arc, OnceLock};

/// `MultiNoiseBiomeSourceParameterList.Preset.NETHER`, in preset order.
pub fn nether_parameter_list() -> &'static ParameterList<&'static str> {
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

/// The Nether biome source (`MultiNoiseBiomeSource` with the preset `minecraft:nether`) for one
/// world seed.
pub struct NetherBiomeSource {
	temperature: Arc<Sampler>,
	vegetation: Arc<Sampler>,
}

impl NetherBiomeSource {
	pub(super) fn new(compiler: &mut Compiler, router: &NoiseRouter) -> Self {
		Self {
			temperature: compiler.sampler(&router.temperature),
			vegetation: compiler.sampler(&router.vegetation),
		}
	}

	fn sample(&self, context: &mut SamplerContext, quart_x: i32, quart_z: i32) -> TargetPoint {
		let (x, z) = (quart_x << 2, quart_z << 2);
		TargetPoint::new(self.temperature.sample(context, x, 0, z), self.vegetation.sample(context, x, 0, z), 0.0, 0.0, 0.0, 0.0)
	}

	/// The biome search of `/locate biome`: one caching context, and the last result decides an
	/// exact tie as in vanilla.
	pub(super) fn locate_sampler(&self) -> impl FnMut(i32, i32, i32) -> &'static str + '_ {
		let mut context = SamplerContext::cached();
		let mut last = None;
		move |x, _y, z| nether_parameter_list().find_value(&self.sample(&mut context, x, z), &mut last)
	}

	/// Each biome that the preset can give, in preset order.
	pub fn possible_biomes(&self) -> &'static [&'static str] {
		static BIOMES: OnceLock<Vec<&'static str>> = OnceLock::new();
		BIOMES.get_or_init(|| nether_parameter_list().values().iter().map(|(_, biome)| *biome).collect())
	}

	/// The noise biome at a quart position. The Nether climate is constant along Y.
	///
	/// Vanilla's `RTree` keeps the last result of each thread, and that result decides an exact
	/// tie of two biomes. This lookup also keeps the last result of the thread, so a sequence of
	/// lookups on one thread (such as the structure biome checks) gives the vanilla biomes.
	pub fn biome_at(&self, quart_x: i32, _quart_y: i32, quart_z: i32) -> &'static str {
		thread_local! {
			static LAST: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
		}
		let target = self.sample(&mut SamplerContext::uncached(), quart_x, quart_z);
		LAST.with(|cell| {
			let mut last = cell.get();
			let biome = nether_parameter_list().find_value(&target, &mut last);
			cell.set(last);
			biome
		})
	}

	/// The biome of each 4 x 4 x 4 cell of a chunk, in the order of `fill_biomes`.
	pub(super) fn chunk_biomes(&self, pos: ChunkPos, height: i32) -> Vec<&'static str> {
		let size_y = height >> 2;
		let mut context = SamplerContext::cached();
		let targets: [TargetPoint; 16] = std::array::from_fn(|i| self.sample(&mut context, pos.x * 4 + (i % 4) as i32, pos.z * 4 + (i / 4) as i32));
		let mut biomes = vec![""; (size_y * 16) as usize];
		let mut last = None;
		let list = nether_parameter_list();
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
