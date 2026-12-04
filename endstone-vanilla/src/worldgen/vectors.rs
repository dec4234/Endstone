//! Checks the ported random sources, seed functions, noises, noise density functions, and splines
//! against values from the vanilla 26.3 classes. `testdata/Vectors.java` prints
//! `testdata/vectors_26.3.txt`. The float values are compared by bits.

use super::random::*;
use super::seed::*;
use std::collections::HashMap;

const VECTORS: &str = include_str!("testdata/vectors_26.3.txt");

/// The lines of one kind (the first word), as the text after the first word.
fn lines(kind: &str) -> Vec<&'static str> {
	VECTORS.lines().filter_map(|l| l.strip_prefix(kind).and_then(|rest| rest.strip_prefix(' '))).collect()
}

/// Split `<seed>: a b c` into the seed and the values.
fn seed_and_values(line: &str) -> (i64, Vec<&str>) {
	let (seed, values) = line.split_once(": ").expect("seed: values");
	(seed.split(' ').next().unwrap().parse().unwrap(), values.split(' ').collect())
}

/// The values that `Vectors.dump` prints, in its call order.
fn dump(r: &mut impl RandomSource) -> HashMap<&'static str, String> {
	let mut v = HashMap::new();
	v.insert("int", r.next_int().to_string());
	v.insert("int100", r.next_int_bounded(100).to_string());
	v.insert("int7", r.next_int_bounded(7).to_string());
	v.insert("intbig", r.next_int_bounded(1 << 30 | 12345).to_string());
	v.insert("long", r.next_long().to_string());
	v.insert("bool", r.next_bool().to_string());
	v.insert("float", (r.next_float().to_bits() as i32).to_string());
	v.insert("double", (r.next_double().to_bits() as i64).to_string());
	v.insert("gauss", (r.next_gaussian().to_bits() as i64).to_string());
	v.insert("gauss2", (r.next_gaussian().to_bits() as i64).to_string());
	r.consume_count(5);
	v.insert("after5", r.next_int().to_string());
	v.insert("between", r.next_int_between_inclusive(-5, 9).to_string());
	let mut fork = r.fork();
	v.insert("fork", fork.next_long().to_string());
	v.insert("afterfork", r.next_long().to_string());
	let p = r.fork_positional();
	v.insert("at", p.at(12, -64, -300).next_long().to_string());
	v.insert("hash", p.from_hash_of("minecraft:offset").next_long().to_string());
	v.insert("fromseed", p.from_seed(-77).next_long().to_string());
	v
}

fn check_dump(kind: &str, make: impl Fn(i64) -> Random) {
	let all = lines(kind);
	assert_eq!(all.len(), 7, "{kind} lines");
	for line in all {
		let (seed, values) = seed_and_values(line);
		let got = dump(&mut make(seed));
		for pair in values {
			let (name, want) = pair.split_once('=').unwrap();
			assert_eq!(got[name], want, "{kind} seed {seed}: {name}");
		}
	}
}

#[test]
fn legacy_random_matches_vanilla() {
	check_dump("legacy", |seed| Random::Legacy(LegacyRandom::new(seed)));
}

#[test]
fn xoroshiro_random_matches_vanilla() {
	check_dump("xoro", |seed| Random::Xoroshiro(XoroshiroRandom::new(seed)));
}

#[test]
fn seed_support_matches_vanilla() {
	for line in lines("upgrade") {
		let (seed, v) = seed_and_values(line);
		assert_eq!(upgrade_seed_to_128bit(seed), Seed128::new(v[0].parse().unwrap(), v[1].parse().unwrap()), "upgrade {seed}");
	}
	for line in lines("stafford") {
		let (seed, v) = seed_and_values(line);
		assert_eq!(mix_stafford13(seed).to_string(), v[0], "stafford {seed}");
	}
	for line in lines("obfuscate") {
		let (seed, v) = seed_and_values(line);
		assert_eq!(obfuscate_seed(seed).to_string(), v[0], "obfuscate {seed}");
	}
	let hash = lines("hashof:")[0].split(' ').map(|v| v.parse().unwrap()).collect::<Vec<i64>>();
	assert_eq!(seed_from_hash_of("minecraft:offset"), Seed128::new(hash[0], hash[1]));
	let positions: Vec<i64> = lines("getseed:")[0].split(' ').map(|v| v.parse().unwrap()).collect();
	assert_eq!([position_seed(0, 0, 0), position_seed(12, -64, -300), position_seed(-30000000, 320, 30000000)].to_vec(), positions);
}

#[test]
fn worldgen_random_matches_vanilla() {
	let lines = lines("worldgen");
	assert_eq!(lines.len(), 7);
	for line in lines {
		let (seed, v) = seed_and_values(line);
		let want: Vec<i64> = v.iter().map(|x| x.parse().unwrap()).collect();

		let mut w = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(987)));
		let deco = w.set_decoration_seed(seed, -96, 160);
		w.set_feature_seed(deco, 3, 9);
		let feat = w.next_long();

		let mut wl = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		let deco_legacy = wl.set_decoration_seed(seed, -96, 160);
		wl.set_feature_seed(deco_legacy, 3, 9);
		let feat_legacy = wl.next_long();
		wl.set_large_feature_seed(seed, -7, 12);
		let large = wl.next_long();
		wl.set_large_feature_with_salt(seed, -7, 12, 10387312);
		let salt = wl.next_int_bounded(24) as i64;
		let count = wl.count() as i64;
		let slime = WorldgenRandom::slime_chunk(-3, 5, seed, 987234911).next_int_bounded(10) as i64;
		let gauss = wl.next_gaussian().to_bits() as i64;
		assert_eq!(vec![deco, feat, deco_legacy, feat_legacy, large, salt, count, slime, gauss], want, "worldgen {seed}");

		// The same values through the stage helpers.
		let seeds = GenerationSeeds::new(seed, false);
		assert_eq!(seeds.feature(-96, 160, 3, 9).next_long(), feat);
		assert_eq!(seeds.structure_start(-7, 12).next_long(), large);
		assert_eq!(seeds.structure_region(-7, 12, 10387312).next_int_bounded(24) as i64, salt);
	}
}

#[test]
fn generation_seeds_match_vanilla() {
	for line in lines("state") {
		let (seed, v) = seed_and_values(line);
		let name = line.split(' ').nth(1).unwrap().trim_end_matches(':');
		let got = GenerationSeeds::new(seed, false).positional(name).at(1, 2, 3).next_long();
		assert_eq!(got.to_string(), v[0], "state {seed} {name}");
	}
	for line in lines("noise") {
		let (seed, v) = seed_and_values(line);
		assert_eq!(GenerationSeeds::new(seed, false).noise("minecraft:temperature").next_long().to_string(), v[0], "noise {seed}");
		assert_eq!(GenerationSeeds::new(seed, true).noise("minecraft:temperature").next_long().to_string(), v[1], "legacy noise {seed}");
	}
}

#[test]
fn seed_text_matches_vanilla() {
	let all = lines("parse");
	assert_eq!(all.len(), 23);
	for line in all {
		let (hex, want) = line.split_once(' ').unwrap();
		let units: Vec<u16> = if hex == "-" {
			vec![]
		} else {
			(0..hex.len()).step_by(4).map(|i| u16::from_str_radix(&hex[i..i + 4], 16).unwrap()).collect()
		};
		let text = String::from_utf16(&units).unwrap();
		let want = if want == "none" {
			None
		} else {
			Some(want.parse::<i64>().unwrap())
		};
		assert_eq!(parse_seed(&text), want, "parse {text:?}");
	}
}

// The noise lines (milestone 16.2, overworld stage O1).

use super::noise::{DensityVolume, NoiseSampler, NoiseStack, PerlinNoise, ShiftKind, ShiftSampler};
use super::noises;
use super::spline::{CubicSpline, SplineBuilder};

/// `Vectors.POINTS`.
const POINTS: [[f64; 3]; 8] = [
	[0.0, 0.0, 0.0],
	[0.5, -0.25, 1.75],
	[-0.001, 2.5, -7.5],
	[123.456, -64.0, -9876.5],
	[-7500000.0, 80.0, 7500000.0],
	[16777215.9, 3.0, -16777216.5],
	[1.0e8, -1.0e8, 5.0e7],
	[-33554432.25, 0.125, 33554431.75],
];
const VOLUME_XZ_SCALE: f64 = 0.7;
const VOLUME_Y_SCALE: f64 = 0.3;
/// `Vectors.BLOCKS`.
const BLOCKS: [[i32; 3]; 7] = [
	[0, 0, 0],
	[-1, -64, -1],
	[15, 319, 15],
	[-593, 100, 830],
	[2885, -40, -3678],
	[-16000, 70, -16000],
	[123456, 200, -654321],
];

fn volume() -> DensityVolume {
	DensityVolume::with_steps(3, 5, 2, -17, -64, 30000, 4, 8, 4)
}

fn block_volume() -> DensityVolume {
	DensityVolume::with_steps(4, 6, 3, -37, -64, 101, 1, 8, 4)
}

fn bits(values: impl IntoIterator<Item = f32>) -> Vec<i32> {
	values.into_iter().map(|v| v.to_bits() as i32).collect()
}

/// The `name=a,b,c` fields of a line, as float bits.
fn fields(line: &str) -> HashMap<&str, Vec<i32>> {
	let (_, values) = line.split_once(": ").expect("key: values");
	values
		.split(' ')
		.map(|field| {
			let (name, list) = field.split_once('=').unwrap();
			(name, list.split(',').map(|v| v.parse().unwrap()).collect())
		})
		.collect()
}

/// The values that `Vectors.noiseValues` prints.
trait TestNoise {
	fn get(&self, x: f64, y: f64, z: f64) -> f32;
	fn get_2d(&self, x: f64, y: f64) -> f32;
	fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz: f64, y: f64, amplitude: f32);
}

impl TestNoise for PerlinNoise {
	fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		PerlinNoise::get(self, x, y, z)
	}

	fn get_2d(&self, x: f64, y: f64) -> f32 {
		PerlinNoise::get_2d(self, x, y)
	}

	fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz: f64, y: f64, amplitude: f32) {
		PerlinNoise::add_to_volume(self, buffer, volume, xz, y, amplitude)
	}
}

impl TestNoise for NoiseStack {
	fn get(&self, x: f64, y: f64, z: f64) -> f32 {
		NoiseStack::get(self, x, y, z)
	}

	fn get_2d(&self, x: f64, y: f64) -> f32 {
		NoiseStack::get_2d(self, x, y)
	}

	fn add_to_volume(&self, buffer: &mut [f32], volume: &DensityVolume, xz: f64, y: f64, amplitude: f32) {
		NoiseStack::add_to_volume(self, buffer, volume, xz, y, amplitude)
	}
}

fn check_noise(label: &str, noise: &impl TestNoise, line: &str) {
	let want = fields(line);
	assert_eq!(bits(POINTS.iter().map(|p| noise.get(p[0], p[1], p[2]))), want["point"], "{label}: point");
	assert_eq!(bits(POINTS.iter().map(|p| noise.get_2d(p[0], p[2]))), want["flat"], "{label}: flat");
	let v = volume();
	let mut buffer = vec![0.0f32; v.size()];
	noise.add_to_volume(&mut buffer, &v, VOLUME_XZ_SCALE, VOLUME_Y_SCALE, 1.5);
	assert_eq!(bits(buffer), want["volume"], "{label}: volume");
}

#[test]
fn perlin_noise_matches_vanilla() {
	for (kind, legacy) in [("perlin", false), ("perlinlegacy", true)] {
		let all = lines(kind);
		assert_eq!(all.len(), 3, "{kind} lines");
		for line in all {
			let seed: i64 = line.split_once(':').unwrap().0.parse().unwrap();
			let noise = if legacy {
				PerlinNoise::new(&mut LegacyRandom::new(seed))
			} else {
				PerlinNoise::new(&mut XoroshiroRandom::new(seed))
			};
			check_noise(&format!("{kind} {seed}"), &noise, line);
		}
	}
}

#[test]
fn normal_noises_match_vanilla() {
	let all = lines("normal");
	assert_eq!(all.len(), 2 * noises::ALL.len(), "a line for each vanilla noise and seed");
	for line in all {
		let (head, _) = line.split_once(": ").unwrap();
		let (seed, key) = head.split_once(' ').unwrap();
		let seed: i64 = seed.parse().unwrap();
		let definition = noises::by_key(key).unwrap_or_else(|| panic!("no Rust noise {key}"));
		// `Noises.instantiate`: `NormalNoise.create` with the source from the hash of the key.
		let noise = definition.normal_noise().create(&mut GenerationSeeds::new(seed, false).root().from_hash_of(key));
		check_noise(&format!("normal {seed} {key}"), &noise, line);
	}
}

#[test]
fn legacy_nether_noises_match_vanilla() {
	let all = lines("nether");
	assert_eq!(all.len(), 4);
	for line in all {
		let (head, _) = line.split_once(": ").unwrap();
		let (seed, key) = head.split_once(' ').unwrap();
		let seed: i64 = seed.parse().unwrap();
		let noise = noises::by_key(key).unwrap().instantiate(&GenerationSeeds::new(seed, false));
		check_noise(&format!("nether {seed} {key}"), &noise, line);
	}
}

/// The volume fill of a test density function.
type VolumeFill = Box<dyn Fn(&mut [f32], &DensityVolume)>;

/// A density function of the `dfnoise` lines: its point value and its volume fill.
struct TestFunction {
	point: Box<dyn Fn(i32, i32, i32) -> f32>,
	volume: VolumeFill,
}

fn shift(kind: ShiftKind, seeds: &GenerationSeeds) -> std::rc::Rc<ShiftSampler> {
	std::rc::Rc::new(ShiftSampler {
		kind,
		noise: noises::SHIFT.instantiate(seeds),
	})
}

fn shift_function(s: std::rc::Rc<ShiftSampler>) -> TestFunction {
	let v = s.clone();
	TestFunction {
		point: Box::new(move |x, y, z| s.sample(x, y, z)),
		volume: Box::new(move |buffer, volume| v.sample_volume(buffer, volume)),
	}
}

/// A noise function with shifts. `shift_y` is `None` for `ShiftedXzSampler`.
fn shifted_function(noise: NoiseSampler, sx: std::rc::Rc<ShiftSampler>, sy: Option<std::rc::Rc<ShiftSampler>>, sz: std::rc::Rc<ShiftSampler>) -> TestFunction {
	let noise = std::rc::Rc::new(noise);
	let (n, sx2, sy2, sz2) = (noise.clone(), sx.clone(), sy.clone(), sz.clone());
	TestFunction {
		point: Box::new(move |x, y, z| noise.sample_shifted(x, y, z, sx.sample(x, y, z), sy.as_ref().map(|s| s.sample(x, y, z)), sz.sample(x, y, z))),
		volume: Box::new(move |buffer, volume| {
			let fill = |s: &ShiftSampler| {
				let mut b = vec![0.0f32; volume.size()];
				s.sample_volume(&mut b, volume);
				b
			};
			let (bx, bz) = (fill(&sx2), fill(&sz2));
			let by = sy2.as_ref().map(|s| fill(s));
			n.sample_shifted_volume(buffer, volume, &bx, by.as_deref(), &bz);
		}),
	}
}

#[test]
fn noise_density_functions_match_vanilla() {
	let all = lines("dfnoise");
	assert_eq!(all.len(), 12);
	for line in all {
		let (head, _) = line.split_once(": ").unwrap();
		let (seed, name) = head.split_once(' ').unwrap();
		let seeds = GenerationSeeds::new(seed.parse().unwrap(), false);
		let function = match name {
			"shift_a" => shift_function(shift(ShiftKind::ShiftA, &seeds)),
			"shift_b" => shift_function(shift(ShiftKind::ShiftB, &seeds)),
			"shift" => shift_function(shift(ShiftKind::Shift, &seeds)),
			"plain" => {
				let n = std::rc::Rc::new(NoiseSampler {
					noise: noises::AQUIFER_BARRIER.instantiate(&seeds),
					xz_scale: 1.0,
					y_scale: 0.5,
				});
				let v = n.clone();
				TestFunction {
					point: Box::new(move |x, y, z| n.sample(x, y, z)),
					volume: Box::new(move |buffer, volume| v.sample_volume(buffer, volume)),
				}
			}
			"shifted_xz" => shifted_function(
				NoiseSampler {
					noise: noises::TEMPERATURE.instantiate(&seeds),
					xz_scale: 0.25,
					y_scale: 0.0,
				},
				shift(ShiftKind::ShiftA, &seeds),
				None,
				shift(ShiftKind::ShiftB, &seeds),
			),
			"shifted_xyz" => shifted_function(
				NoiseSampler {
					noise: noises::CAVE_CHEESE.instantiate(&seeds),
					xz_scale: 0.6666666666666666,
					y_scale: 1.5,
				},
				shift(ShiftKind::ShiftA, &seeds),
				Some(shift(ShiftKind::Shift, &seeds)),
				shift(ShiftKind::ShiftB, &seeds),
			),
			other => panic!("unknown dfnoise {other}"),
		};
		let want = fields(line);
		assert_eq!(bits(BLOCKS.iter().map(|b| (function.point)(b[0], b[1], b[2]))), want["point"], "{head}: point");
		let v = block_volume();
		let mut buffer = vec![0.0f32; v.size()];
		(function.volume)(&mut buffer, &v);
		assert_eq!(bits(buffer), want["volume"], "{head}: volume");
	}
}

/// `Vectors.testSpline`, with the coordinate as an index into the input point.
fn test_spline() -> CubicSpline<usize> {
	let inner = SplineBuilder::new(1)
		.point_with_derivative(-0.85, 0.38, 0.5)
		.point(-0.2, -0.1)
		.point_with_derivative(0.45, 0.12, -1.25)
		.build();
	let inner_transformed = SplineBuilder::with_transform(1, |v| v * 1.5 - 0.03)
		.point(-1.0, 0.1)
		.point_with_derivative(0.0, 0.6, 2.0)
		.point_with_derivative(0.7, 0.25, 0.0)
		.build();
	SplineBuilder::new(0)
		.point(-1.1, 0.044)
		.point(-1.02, -0.2222)
		.point_with_derivative(-0.51, -0.2222, 0.3)
		.spline(-0.44, inner)
		.point_with_derivative(-0.18, -0.12, -0.7)
		.spline(0.03, inner_transformed)
		.point_with_derivative(0.55, 0.9, 0.25)
		.build()
}

#[test]
fn cubic_spline_matches_vanilla() {
	let want: Vec<i32> = lines("spline:")[0].split(' ').map(|v| v.parse().unwrap()).collect();
	let spline = test_spline();
	let c0s = [-2.0f32, -1.1, -1.05, -1.02, -0.7, -0.51, -0.47, -0.44, -0.3, -0.18, -0.05, 0.03, 0.2, 0.55, 0.8];
	let c1s = [-1.5f32, -0.85, -0.5, -0.2, 0.0, 0.3, 0.45, 0.7, 1.2];
	let mut got = Vec::new();
	for c0 in c0s {
		for c1 in c1s {
			let point = [c0, c1];
			got.push(spline.sample(&mut |c: &usize| point[*c]));
		}
	}
	assert_eq!(bits(got), want);
}

#[test]
fn overworld_biome_parameters_match_vanilla() {
	use super::overworld_biomes::{overworld_parameters, parameter_text};
	let vectors = lines("biomeparams:");
	assert_eq!(vectors.len(), 1, "expected one biomeparams vector");
	let line = vectors[0];
	let (count, hash) = line.split_once(' ').unwrap();
	let list = overworld_parameters();
	assert_eq!(list.len(), count.parse::<usize>().unwrap());
	// FNV-1a over the lines `<biome> <parameters>\n`.
	let mut h = 0xcbf2_9ce4_8422_2325u64;
	for (point, biome) in &list {
		for b in format!("{biome} {}\n", parameter_text(point)).bytes() {
			h ^= b as u64;
			h = h.wrapping_mul(0x100_0000_01b3);
		}
	}
	assert_eq!(h as i64, hash.parse::<i64>().unwrap());
}

/// The tree search, with the result of the last search kept between the searches.
#[test]
fn climate_search_matches_vanilla() {
	use super::climate::TargetPoint;
	use super::overworld_biomes::overworld_parameter_list;
	let list = overworld_parameter_list();
	let mut want = Vec::new();
	for line in lines("climate") {
		let (_, names) = line.split_once(": ").unwrap();
		want.extend(names.split(' ').map(|n| format!("minecraft:{n}")));
	}
	assert_eq!(want.len(), 3000);
	let mut r = LegacyRandom::new(42);
	let mut last = None;
	let mut ties = 0;
	for (i, want) in want.iter().enumerate() {
		let [t, h, c, e, d, w] = if i % 3 == 2 {
			let t = r.next_float() * 2.0 - 1.0;
			let h = 0.7 + r.next_float() * 0.3;
			let c = 0.8 + r.next_float() * 0.2;
			let e = r.next_float() * 2.0 - 1.0;
			let d = 0.2 + r.next_float() * 0.7;
			let w = r.next_float() * 2.0 - 1.0;
			[t, h, c, e, d, w]
		} else {
			let mut v = [0.0f32; 6];
			for (k, value) in v.iter_mut().enumerate() {
				*value = if k == 4 {
					r.next_float() * 1.6 - 0.3
				} else {
					r.next_float() * 2.6 - 1.3
				};
			}
			v
		};
		let target = TargetPoint::new(t, h, c, e, d, w);
		let got = *list.find_value(&target, &mut last);
		assert_eq!(got, want, "target {i}: {target:?}");
		if got != *list.find_value_brute_force(&target) {
			ties += 1;
		}
	}
	// Some results are not the first point with the lowest fitness, so the tree order and the
	// last result are necessary.
	assert!(ties > 0);
}
