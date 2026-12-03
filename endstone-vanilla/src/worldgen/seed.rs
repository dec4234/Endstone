//! World seeds as vanilla Java Edition 26.3 reads and uses them.
//!
//! - `parse_seed` is `WorldOptions.parseSeed`: the `level-seed` text of `server.properties` and the
//!   seed field of the world creation screen.
//! - `obfuscate_seed` is `BiomeManager.obfuscateSeed`: the hashed seed that the server sends to the
//!   client for biome zoom.
//! - `GenerationSeeds` is the seed part of `RandomState`: the random sources that each generation
//!   stage takes from the world seed.

use super::random::{LegacyRandom, PositionalRandom, Random, RandomAlgorithm, RandomSource, WorldgenRandom, XoroshiroRandom};

/// `WorldOptions.parseSeed`: the seed for a seed text, or `None` for a random seed.
///
/// The text is trimmed as Java `String.trim` does (each char at or below U+0020). Empty text gives
/// `None`. Text that `Long.parseLong` accepts gives that number, so `-5` and `+5` are numbers, and
/// a number out of the 64 bit range is text. Other text gives its Java `String.hashCode`, which is
/// a 32 bit value.
pub fn parse_seed(text: &str) -> Option<i64> {
	let trimmed = java_trim(text);
	if trimmed.is_empty() {
		return None;
	}
	Some(java_parse_long(trimmed).unwrap_or_else(|| super::random::java_string_hash(trimmed) as i64))
}

/// `String.trim`: remove each leading and trailing char at or below U+0020.
fn java_trim(text: &str) -> &str {
	text.trim_matches(|c: char| c <= ' ')
}

/// `Long.parseLong(text, 10)`. Java accepts each Unicode decimal digit of the Basic Multilingual
/// Plane, not only `0` to `9`.
fn java_parse_long(text: &str) -> Option<i64> {
	let (negative, digits) = match text.chars().next()? {
		'-' => (true, &text[1..]),
		'+' => (false, &text[1..]),
		_ => (false, text),
	};
	if digits.is_empty() {
		return None;
	}
	// Collect as a negative value, as Java does, so that i64::MIN fits.
	let mut value: i64 = 0;
	for c in digits.chars() {
		let digit = java_decimal_digit(c)? as i64;
		value = value.checked_mul(10)?.checked_sub(digit)?;
	}
	if negative {
		Some(value)
	} else {
		value.checked_neg()
	}
}

/// The first code point (the zero) of each run of ten decimal digits that
/// `Character.digit(char, 10)` accepts. Made from Java 26 (`Character.digit` for each char).
const DIGIT_ZEROS: [u32; 37] = [
	0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
	0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
];

/// `Character.digit(c, 10)` for a char of the Basic Multilingual Plane. A char outside it is two
/// UTF-16 units in Java, and neither unit is a digit.
fn java_decimal_digit(c: char) -> Option<u32> {
	let code = c as u32;
	DIGIT_ZEROS.iter().find(|zero| (**zero..**zero + 10).contains(&code)).map(|zero| code - zero)
}

/// `BiomeManager.obfuscateSeed`: the first 8 bytes (little-endian) of the SHA-256 hash of the
/// seed's 8 little-endian bytes. The Login (play) and Respawn packets carry this value as the
/// hashed seed.
pub fn obfuscate_seed(seed: i64) -> i64 {
	use sha2::Digest;
	let hash = sha2::Sha256::digest(seed.to_le_bytes());
	i64::from_le_bytes(hash[0..8].try_into().expect("8 bytes"))
}

/// The noise key that vanilla seeds with a legacy source at `seed + 0` (`Noises.TEMPERATURE_NETHER`).
pub const NETHER_TEMPERATURE_NOISE: &str = "minecraft:nether/temperature";
/// The noise key that vanilla seeds with a legacy source at `seed + 1` (`Noises.VEGETATION_NETHER`).
pub const NETHER_VEGETATION_NOISE: &str = "minecraft:nether/vegetation";
/// `BlendedNoise.NOISE_SEED`: the legacy terrain noise uses the plain seed with legacy settings.
pub const BLENDED_NOISE_SEED: &str = "minecraft:terrain";
/// The positional random of the aquifers (`NoiseChunk`).
pub const AQUIFER_RANDOM: &str = "minecraft:aquifer";

/// The random sources that the generation stages of one dimension take from the world seed (the
/// seed part of `RandomState`). The noise settings select the algorithm with
/// `legacy_random_source`: in 26.3 the overworld uses Xoroshiro, and the nether and the end use
/// the legacy source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerationSeeds {
	seed: i64,
	algorithm: RandomAlgorithm,
	root: PositionalRandom,
}

impl GenerationSeeds {
	pub fn new(seed: i64, legacy_random_source: bool) -> Self {
		let algorithm = if legacy_random_source {
			RandomAlgorithm::Legacy
		} else {
			RandomAlgorithm::Xoroshiro
		};
		Self {
			seed,
			algorithm,
			root: algorithm.new_instance(seed).fork_positional(),
		}
	}

	pub fn seed(&self) -> i64 {
		self.seed
	}

	pub fn algorithm(&self) -> RandomAlgorithm {
		self.algorithm
	}

	/// `RandomState.random`: the positional factory that the other sources come from.
	pub fn root(&self) -> PositionalRandom {
		self.root
	}

	/// The source that a `NormalNoise` with this key starts from (`createNoiseSampler`). The two
	/// nether biome noises use legacy sources at `seed` and `seed + 1`; each other noise hashes its key.
	pub fn noise(&self, key: &str) -> Random {
		match key {
			NETHER_TEMPERATURE_NOISE => Random::Legacy(LegacyRandom::new(self.seed)),
			NETHER_VEGETATION_NOISE => Random::Legacy(LegacyRandom::new(self.seed.wrapping_add(1))),
			_ => self.root.from_hash_of(key),
		}
	}

	/// The source of a density function that names its own seed (`createRandom`), for example the
	/// blended terrain noise.
	pub fn named(&self, id: &str) -> Random {
		if self.algorithm == RandomAlgorithm::Legacy && id == BLENDED_NOISE_SEED {
			return Random::Legacy(LegacyRandom::new(self.seed));
		}
		self.root.from_hash_of(id)
	}

	/// `getOrCreateRandomFactory(id)`: a positional factory for a stage, for example
	/// `AQUIFER_RANDOM`.
	pub fn positional(&self, id: &str) -> PositionalRandom {
		self.root.from_hash_of(id).fork_positional()
	}

	/// `createEndIslandRandom`: the legacy source of the end island density.
	pub fn end_islands(&self) -> LegacyRandom {
		LegacyRandom::new(self.seed)
	}

	/// The random of the structure starts of one chunk (`setLargeFeatureSeed` on a legacy source).
	pub fn structure_start(&self, chunk_x: i32, chunk_z: i32) -> WorldgenRandom {
		let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		random.set_large_feature_seed(self.seed, chunk_x, chunk_z);
		random
	}

	/// The random of carver `index` (its place in the biome's carver list) for the chunk at
	/// `chunk_x, chunk_z`. Vanilla uses a legacy source and `setLargeFeatureSeed(seed + index, ...)`.
	pub fn carver(&self, index: i32, chunk_x: i32, chunk_z: i32) -> WorldgenRandom {
		let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		random.set_large_feature_seed(self.seed.wrapping_add(index as i64), chunk_x, chunk_z);
		random
	}

	/// The random of one placed feature: `index` in the decoration `step` of the chunk with this
	/// minimum block corner (`setDecorationSeed`, then `setFeatureSeed`). Vanilla uses a Xoroshiro
	/// source here for every preset.
	pub fn feature(&self, min_block_x: i32, min_block_z: i32, index: i32, step: i32) -> WorldgenRandom {
		let mut random = WorldgenRandom::new(Random::Xoroshiro(XoroshiroRandom::new(0)));
		let decoration = random.set_decoration_seed(self.seed, min_block_x, min_block_z);
		random.set_feature_seed(decoration, index, step);
		random
	}

	/// The random of the mobs that a new chunk spawns with (`spawnOriginalMobs`): a legacy source
	/// with the decoration seed.
	pub fn original_mobs(&self, min_block_x: i32, min_block_z: i32) -> WorldgenRandom {
		let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		random.set_decoration_seed(self.seed, min_block_x, min_block_z);
		random
	}

	/// The random of a structure placement region (`setLargeFeatureWithSalt` on a legacy source).
	pub fn structure_region(&self, region_x: i32, region_z: i32, salt: i32) -> WorldgenRandom {
		let mut random = WorldgenRandom::new(Random::Legacy(LegacyRandom::new(0)));
		random.set_large_feature_with_salt(self.seed, region_x, region_z, salt);
		random
	}
}
