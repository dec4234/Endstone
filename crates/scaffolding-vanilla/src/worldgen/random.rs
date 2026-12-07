//! The random sources of vanilla world generation (Java Edition 26.3).
//!
//! Each type gives the same values, in the same order, as the vanilla class with the same name:
//!
//! - `LegacyRandom` is `LegacyRandomSource`: the 48 bit linear congruential generator of
//!   `java.util.Random`.
//! - `XoroshiroRandom` is `XoroshiroRandomSource`: Xoroshiro128++ with a seed that
//!   `upgrade_seed_to_128bit` makes from a 64 bit seed.
//! - `WorldgenRandom` is `WorldgenRandom`: a legacy random interface over one of the two sources,
//!   with the seed derivations for decoration, features, and structures.
//! - `PositionalRandom` is `PositionalRandomFactory`: it makes a new source for a block position or
//!   a name, without a change to the source that made it.
//!
//! The arithmetic uses wrapping `i64` and `i32` operations, as Java does. The test vectors in the
//! tests come from the vanilla 26.3 classes.

/// `RandomSupport.GOLDEN_RATIO_64`.
pub const GOLDEN_RATIO_64: i64 = -7046029254386353131;
/// `RandomSupport.SILVER_RATIO_64`.
pub const SILVER_RATIO_64: i64 = 7640891576956012809;

const FLOAT_MULTIPLIER: f32 = 1.0 / (1u32 << 24) as f32;
const DOUBLE_MULTIPLIER: f64 = 1.0 / (1u64 << 53) as f64;

/// A 128 bit seed for `XoroshiroRandom` (`RandomSupport.Seed128bit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed128 {
	pub lo: i64,
	pub hi: i64,
}

impl Seed128 {
	pub const fn new(lo: i64, hi: i64) -> Self {
		Self {
			lo,
			hi,
		}
	}

	pub const fn xor(self, lo: i64, hi: i64) -> Self {
		Self::new(self.lo ^ lo, self.hi ^ hi)
	}

	/// Apply `mix_stafford13` to both halves.
	pub const fn mixed(self) -> Self {
		Self::new(mix_stafford13(self.lo), mix_stafford13(self.hi))
	}
}

/// `RandomSupport.mixStafford13`: the Stafford variant 13 of the SplitMix64 finalizer.
pub const fn mix_stafford13(seed: i64) -> i64 {
	let mut s = seed as u64;
	s = (s ^ (s >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
	s = (s ^ (s >> 27)).wrapping_mul(0x94D049BB133111EB);
	(s ^ (s >> 31)) as i64
}

/// `RandomSupport.upgradeSeedTo128bitUnmixed`.
pub const fn upgrade_seed_to_128bit_unmixed(seed: i64) -> Seed128 {
	let lo = seed ^ SILVER_RATIO_64;
	Seed128::new(lo, lo.wrapping_add(GOLDEN_RATIO_64))
}

/// `RandomSupport.upgradeSeedTo128bit`: the 128 bit seed that `XoroshiroRandom::new` uses.
pub const fn upgrade_seed_to_128bit(seed: i64) -> Seed128 {
	upgrade_seed_to_128bit_unmixed(seed).mixed()
}

/// `RandomSupport.seedFromHashOf`: the MD5 hash of the UTF-8 text, as two big-endian longs.
pub fn seed_from_hash_of(text: &str) -> Seed128 {
	use md5::Digest;
	let hash = md5::Md5::digest(text.as_bytes());
	let lo = i64::from_be_bytes(hash[0..8].try_into().expect("8 bytes"));
	let hi = i64::from_be_bytes(hash[8..16].try_into().expect("8 bytes"));
	Seed128::new(lo, hi)
}

/// `Mth.getSeed(x, y, z)`: the seed of a block position for `PositionalRandom::at`. The first
/// product is an `int` product, as in vanilla.
pub const fn position_seed(x: i32, y: i32, z: i32) -> i64 {
	let mut l = (x.wrapping_mul(3129871) as i64) ^ (z as i64).wrapping_mul(116129781) ^ (y as i64);
	l = l.wrapping_mul(l).wrapping_mul(42317861).wrapping_add(l.wrapping_mul(11));
	l >> 16
}

/// The operations of the vanilla `RandomSource` interface.
pub trait RandomSource {
	fn set_seed(&mut self, seed: i64);
	fn next_int(&mut self) -> i32;
	/// A value in `0..bound`. `bound` must be positive.
	fn next_int_bounded(&mut self, bound: i32) -> i32;
	fn next_long(&mut self) -> i64;
	fn next_bool(&mut self) -> bool;
	fn next_float(&mut self) -> f32;
	fn next_double(&mut self) -> f64;
	fn next_gaussian(&mut self) -> f64;
	/// A new source, seeded from this one (`fork`).
	fn fork(&mut self) -> Random;
	/// A new positional factory, seeded from this one (`forkPositional`).
	fn fork_positional(&mut self) -> PositionalRandom;

	/// Skip `count` values (`consumeCount`).
	fn consume_count(&mut self, count: i32) {
		for _ in 0..count {
			self.next_int();
		}
	}

	/// A value in `min..=max` (`nextIntBetweenInclusive`).
	fn next_int_between_inclusive(&mut self, min: i32, max: i32) -> i32 {
		self.next_int_bounded(max.wrapping_sub(min).wrapping_add(1)).wrapping_add(min)
	}

	/// A value in `min..max` (`nextInt(int, int)`). `min` must be less than `max`.
	fn next_int_range(&mut self, min: i32, max: i32) -> i32 {
		assert!(min < max, "min must be less than max");
		min.wrapping_add(self.next_int_bounded(max.wrapping_sub(min)))
	}

	/// `triangle(mode, deviation)`: `mode + deviation * (nextDouble() - nextDouble())`.
	fn triangle(&mut self, mode: f64, deviation: f64) -> f64 {
		mode + deviation * (self.next_double() - self.next_double())
	}
}

/// The `BitRandomSource` methods, from a source of `next(bits)` values.
trait BitSource {
	fn next(&mut self, bits: u32) -> i32;
}

fn bit_next_int_bounded(r: &mut impl BitSource, bound: i32) -> i32 {
	assert!(bound > 0, "bound must be positive");
	if bound & (bound - 1) == 0 {
		return ((bound as i64).wrapping_mul(r.next(31) as i64) >> 31) as i32;
	}
	loop {
		let j = r.next(31);
		let k = j % bound;
		if j.wrapping_sub(k).wrapping_add(bound - 1) >= 0 {
			return k;
		}
	}
}

fn bit_next_long(r: &mut impl BitSource) -> i64 {
	let hi = r.next(32) as i64;
	let lo = r.next(32) as i64;
	(hi << 32).wrapping_add(lo)
}

fn bit_next_float(r: &mut impl BitSource) -> f32 {
	r.next(24) as f32 * FLOAT_MULTIPLIER
}

fn bit_next_double(r: &mut impl BitSource) -> f64 {
	let i = r.next(26) as i64;
	let j = r.next(27) as i64;
	((i << 27) + j) as f64 * DOUBLE_MULTIPLIER
}

/// `MarsagliaPolarGaussian`: the second value of each pair waits for the next call.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Gaussian {
	next: Option<f64>,
}

impl Gaussian {
	fn next(&mut self, mut next_double: impl FnMut() -> f64) -> f64 {
		if let Some(value) = self.next.take() {
			return value;
		}
		loop {
			let a = 2.0 * next_double() - 1.0;
			let b = 2.0 * next_double() - 1.0;
			let s = a * a + b * b;
			if s < 1.0 && s != 0.0 {
				let scale = (-2.0 * s.ln() / s).sqrt();
				self.next = Some(b * scale);
				return a * scale;
			}
		}
	}
}

/// `LegacyRandomSource`: the generator of `java.util.Random`.
#[derive(Debug, Clone, PartialEq)]
pub struct LegacyRandom {
	seed: i64,
	gaussian: Gaussian,
}

impl LegacyRandom {
	const MULTIPLIER: i64 = 0x5DEECE66D;
	const MASK: i64 = (1 << 48) - 1;

	pub fn new(seed: i64) -> Self {
		Self {
			seed: (seed ^ Self::MULTIPLIER) & Self::MASK,
			gaussian: Gaussian::default(),
		}
	}

	/// `next(bits)`: the top `bits` bits of the next 48 bit state.
	pub fn next_bits(&mut self, bits: u32) -> i32 {
		self.seed = self.seed.wrapping_mul(Self::MULTIPLIER).wrapping_add(11) & Self::MASK;
		(self.seed >> (48 - bits)) as i32
	}
}

impl BitSource for LegacyRandom {
	fn next(&mut self, bits: u32) -> i32 {
		self.next_bits(bits)
	}
}

impl RandomSource for LegacyRandom {
	fn set_seed(&mut self, seed: i64) {
		*self = Self::new(seed);
	}

	fn next_int(&mut self) -> i32 {
		self.next(32)
	}

	fn next_int_bounded(&mut self, bound: i32) -> i32 {
		bit_next_int_bounded(self, bound)
	}

	fn next_long(&mut self) -> i64 {
		bit_next_long(self)
	}

	fn next_bool(&mut self) -> bool {
		self.next(1) != 0
	}

	fn next_float(&mut self) -> f32 {
		bit_next_float(self)
	}

	fn next_double(&mut self) -> f64 {
		bit_next_double(self)
	}

	fn next_gaussian(&mut self) -> f64 {
		let mut gaussian = self.gaussian;
		let value = gaussian.next(|| self.next_double());
		self.gaussian = gaussian;
		value
	}

	fn fork(&mut self) -> Random {
		Random::Legacy(Self::new(self.next_long()))
	}

	fn fork_positional(&mut self) -> PositionalRandom {
		PositionalRandom::Legacy {
			seed: self.next_long(),
		}
	}
}

/// `XoroshiroRandomSource`: Xoroshiro128++.
#[derive(Debug, Clone, PartialEq)]
pub struct XoroshiroRandom {
	lo: i64,
	hi: i64,
	gaussian: Gaussian,
}

impl XoroshiroRandom {
	/// A source from a 64 bit seed, through `upgrade_seed_to_128bit`.
	pub fn new(seed: i64) -> Self {
		Self::from_seed128(upgrade_seed_to_128bit(seed))
	}

	pub fn from_seed128(seed: Seed128) -> Self {
		Self::from_parts(seed.lo, seed.hi)
	}

	/// A source with this exact state. A state of zero uses the two ratio constants, as vanilla does.
	pub fn from_parts(lo: i64, hi: i64) -> Self {
		let (lo, hi) = if lo | hi == 0 {
			(GOLDEN_RATIO_64, SILVER_RATIO_64)
		} else {
			(lo, hi)
		};
		Self {
			lo,
			hi,
			gaussian: Gaussian::default(),
		}
	}

	fn next_bits(&mut self, bits: u32) -> i64 {
		((self.next_long() as u64) >> (64 - bits)) as i64
	}
}

impl RandomSource for XoroshiroRandom {
	fn set_seed(&mut self, seed: i64) {
		*self = Self::new(seed);
	}

	fn next_int(&mut self) -> i32 {
		self.next_long() as i32
	}

	fn next_int_bounded(&mut self, bound: i32) -> i32 {
		assert!(bound > 0, "bound must be positive");
		let bound64 = bound as u64;
		let mut m = (self.next_int() as u32 as u64).wrapping_mul(bound64);
		let mut n = m & 0xFFFF_FFFF;
		if n < bound64 {
			let threshold = (bound.wrapping_neg() as u32 % bound as u32) as u64;
			while n < threshold {
				m = (self.next_int() as u32 as u64).wrapping_mul(bound64);
				n = m & 0xFFFF_FFFF;
			}
		}
		(m >> 32) as i32
	}

	fn next_long(&mut self) -> i64 {
		let l = self.lo as u64;
		let mut m = self.hi as u64;
		let result = l.wrapping_add(m).rotate_left(17).wrapping_add(l);
		m ^= l;
		self.lo = (l.rotate_left(49) ^ m ^ (m << 21)) as i64;
		self.hi = m.rotate_left(28) as i64;
		result as i64
	}

	fn next_bool(&mut self) -> bool {
		self.next_long() & 1 != 0
	}

	fn next_float(&mut self) -> f32 {
		self.next_bits(24) as f32 * FLOAT_MULTIPLIER
	}

	fn next_double(&mut self) -> f64 {
		self.next_bits(53) as f64 * DOUBLE_MULTIPLIER
	}

	fn next_gaussian(&mut self) -> f64 {
		let mut gaussian = self.gaussian;
		let value = gaussian.next(|| self.next_double());
		self.gaussian = gaussian;
		value
	}

	fn consume_count(&mut self, count: i32) {
		for _ in 0..count {
			self.next_long();
		}
	}

	fn fork(&mut self) -> Random {
		let lo = self.next_long();
		let hi = self.next_long();
		Random::Xoroshiro(Self::from_parts(lo, hi))
	}

	fn fork_positional(&mut self) -> PositionalRandom {
		let lo = self.next_long();
		let hi = self.next_long();
		PositionalRandom::Xoroshiro {
			lo,
			hi,
		}
	}
}

/// A legacy or a Xoroshiro source, for the places where vanilla selects the algorithm from the
/// settings (`WorldgenRandom.Algorithm`).
#[derive(Debug, Clone, PartialEq)]
pub enum Random {
	Legacy(LegacyRandom),
	Xoroshiro(XoroshiroRandom),
}

/// `WorldgenRandom.Algorithm`: `legacy_random_source` in the noise settings selects `Legacy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RandomAlgorithm {
	Legacy,
	Xoroshiro,
}

impl RandomAlgorithm {
	/// `newInstance(seed)`.
	pub fn new_instance(self, seed: i64) -> Random {
		match self {
			Self::Legacy => Random::Legacy(LegacyRandom::new(seed)),
			Self::Xoroshiro => Random::Xoroshiro(XoroshiroRandom::new(seed)),
		}
	}
}

macro_rules! delegate {
	($self:ident, $r:ident => $e:expr) => {
		match $self {
			Random::Legacy($r) => $e,
			Random::Xoroshiro($r) => $e,
		}
	};
}

impl RandomSource for Random {
	fn set_seed(&mut self, seed: i64) {
		delegate!(self, r => r.set_seed(seed))
	}
	fn next_int(&mut self) -> i32 {
		delegate!(self, r => r.next_int())
	}
	fn next_int_bounded(&mut self, bound: i32) -> i32 {
		delegate!(self, r => r.next_int_bounded(bound))
	}
	fn next_long(&mut self) -> i64 {
		delegate!(self, r => r.next_long())
	}
	fn next_bool(&mut self) -> bool {
		delegate!(self, r => r.next_bool())
	}
	fn next_float(&mut self) -> f32 {
		delegate!(self, r => r.next_float())
	}
	fn next_double(&mut self) -> f64 {
		delegate!(self, r => r.next_double())
	}
	fn next_gaussian(&mut self) -> f64 {
		delegate!(self, r => r.next_gaussian())
	}
	fn fork(&mut self) -> Random {
		delegate!(self, r => r.fork())
	}
	fn fork_positional(&mut self) -> PositionalRandom {
		delegate!(self, r => r.fork_positional())
	}
	fn consume_count(&mut self, count: i32) {
		delegate!(self, r => r.consume_count(count))
	}
}

/// `PositionalRandomFactory`: makes a source for a position, a name, or a seed. The factory
/// does not change, so the same input always gives the same source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PositionalRandom {
	Legacy { seed: i64 },
	Xoroshiro { lo: i64, hi: i64 },
}

impl PositionalRandom {
	/// `at(x, y, z)`.
	pub fn at(&self, x: i32, y: i32, z: i32) -> Random {
		let position = position_seed(x, y, z);
		match *self {
			Self::Legacy {
				seed,
			} => Random::Legacy(LegacyRandom::new(position ^ seed)),
			Self::Xoroshiro {
				lo,
				hi,
			} => Random::Xoroshiro(XoroshiroRandom::from_parts(position ^ lo, hi)),
		}
	}

	/// `fromHashOf(name)`. Legacy factories use the Java `String.hashCode`, Xoroshiro factories
	/// use MD5. A resource location must be in its full form, for example `minecraft:offset`.
	pub fn from_hash_of(&self, name: &str) -> Random {
		match *self {
			Self::Legacy {
				seed,
			} => Random::Legacy(LegacyRandom::new(java_string_hash(name) as i64 ^ seed)),
			Self::Xoroshiro {
				lo,
				hi,
			} => Random::Xoroshiro(XoroshiroRandom::from_seed128(seed_from_hash_of(name).xor(lo, hi))),
		}
	}

	/// `fromSeed(seed)`.
	pub fn from_seed(&self, seed: i64) -> Random {
		match *self {
			Self::Legacy {
				..
			} => Random::Legacy(LegacyRandom::new(seed)),
			Self::Xoroshiro {
				lo,
				hi,
			} => Random::Xoroshiro(XoroshiroRandom::from_parts(seed ^ lo, seed ^ hi)),
		}
	}
}

/// `String.hashCode`: the hash of the UTF-16 code units.
pub fn java_string_hash(text: &str) -> i32 {
	text.encode_utf16().fold(0i32, |h, unit| h.wrapping_mul(31).wrapping_add(unit as i32))
}

/// `WorldgenRandom`: a legacy random interface over another source, with the seed derivations of
/// the generation stages. It counts the `next(bits)` calls, as vanilla does for debugging.
///
/// Vanilla makes it a subclass of `LegacyRandomSource`, so `next_int`, `next_long`, and the other
/// values come from `next(bits)`. With a Xoroshiro source, `next(bits)` is the top bits of
/// `next_long` of the source.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldgenRandom {
	source: Random,
	count: i32,
	gaussian: Gaussian,
}

impl WorldgenRandom {
	pub fn new(source: Random) -> Self {
		Self {
			source,
			count: 0,
			gaussian: Gaussian::default(),
		}
	}

	/// The number of `next(bits)` calls since this random was made.
	pub fn count(&self) -> i32 {
		self.count
	}

	/// `setDecorationSeed(levelSeed, minBlockX, minBlockZ)`: the seed of the features of one chunk.
	/// It returns the decoration seed for `set_feature_seed`.
	pub fn set_decoration_seed(&mut self, level_seed: i64, min_block_x: i32, min_block_z: i32) -> i64 {
		self.set_seed(level_seed);
		let a = self.next_long() | 1;
		let b = self.next_long() | 1;
		let seed = (min_block_x as i64).wrapping_mul(a).wrapping_add((min_block_z as i64).wrapping_mul(b)) ^ level_seed;
		self.set_seed(seed);
		seed
	}

	/// `setFeatureSeed(decorationSeed, index, step)`: the seed of one placed feature in a step.
	pub fn set_feature_seed(&mut self, decoration_seed: i64, index: i32, step: i32) {
		let seed = decoration_seed.wrapping_add(index as i64).wrapping_add(10000i32.wrapping_mul(step) as i64);
		self.set_seed(seed);
	}

	/// `setLargeFeatureSeed(levelSeed, chunkX, chunkZ)`: the seed of carvers and structure starts.
	pub fn set_large_feature_seed(&mut self, level_seed: i64, chunk_x: i32, chunk_z: i32) {
		self.set_seed(level_seed);
		let a = self.next_long();
		let b = self.next_long();
		let seed = (chunk_x as i64).wrapping_mul(a) ^ (chunk_z as i64).wrapping_mul(b) ^ level_seed;
		self.set_seed(seed);
	}

	/// `setLargeFeatureWithSalt(levelSeed, regionX, regionZ, salt)`: the seed of a structure
	/// placement region.
	pub fn set_large_feature_with_salt(&mut self, level_seed: i64, x: i32, z: i32, salt: i32) {
		let seed = (x as i64)
			.wrapping_mul(341873128712)
			.wrapping_add((z as i64).wrapping_mul(132897987541))
			.wrapping_add(level_seed)
			.wrapping_add(salt as i64);
		self.set_seed(seed);
	}

	/// `seedSlimeChunk(chunkX, chunkZ, levelSeed, salt)`.
	pub fn slime_chunk(chunk_x: i32, chunk_z: i32, level_seed: i64, salt: i64) -> LegacyRandom {
		let seed = level_seed
			.wrapping_add(chunk_x.wrapping_mul(chunk_x).wrapping_mul(4987142) as i64)
			.wrapping_add(chunk_x.wrapping_mul(5947611) as i64)
			.wrapping_add((chunk_z.wrapping_mul(chunk_z) as i64).wrapping_mul(4392871))
			.wrapping_add(chunk_z.wrapping_mul(389711) as i64)
			^ salt;
		LegacyRandom::new(seed)
	}
}

impl BitSource for WorldgenRandom {
	fn next(&mut self, bits: u32) -> i32 {
		self.count = self.count.wrapping_add(1);
		match &mut self.source {
			Random::Legacy(r) => r.next_bits(bits),
			Random::Xoroshiro(r) => ((r.next_long() as u64) >> (64 - bits)) as i32,
		}
	}
}

impl RandomSource for WorldgenRandom {
	/// Seeds the source. Unlike `LegacyRandom`, this does not clear the waiting Gaussian value.
	fn set_seed(&mut self, seed: i64) {
		self.source.set_seed(seed);
	}

	fn next_int(&mut self) -> i32 {
		self.next(32)
	}

	fn next_int_bounded(&mut self, bound: i32) -> i32 {
		bit_next_int_bounded(self, bound)
	}

	fn next_long(&mut self) -> i64 {
		bit_next_long(self)
	}

	fn next_bool(&mut self) -> bool {
		self.next(1) != 0
	}

	fn next_float(&mut self) -> f32 {
		bit_next_float(self)
	}

	fn next_double(&mut self) -> f64 {
		bit_next_double(self)
	}

	fn next_gaussian(&mut self) -> f64 {
		let mut gaussian = self.gaussian;
		let value = gaussian.next(|| self.next_double());
		self.gaussian = gaussian;
		value
	}

	fn fork(&mut self) -> Random {
		self.source.fork()
	}

	fn fork_positional(&mut self) -> PositionalRandom {
		self.source.fork_positional()
	}
}
