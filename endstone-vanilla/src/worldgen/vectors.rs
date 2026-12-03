//! Checks the ported random sources and seed functions against values from the vanilla 26.3
//! classes. `testdata/Vectors.java` prints `testdata/vectors_26.3.txt`.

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
