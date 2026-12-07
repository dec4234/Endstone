//! `Interval` of vanilla 26.3 (`net.minecraft.util.Interval`): the value range of a density
//! function. The density function compiler uses the ranges to choose the samplers of `min` and
//! `max`, so the ranges must be the same as in vanilla.
//!
//! Only the operations that the overworld functions use are here.

use super::noise::{java_max, java_min};

/// A closed range of `float` values, or `NaI` ("not an interval", both bounds NaN).
#[derive(Debug, Clone, Copy)]
pub struct Interval {
	min: f32,
	max: f32,
}

impl PartialEq for Interval {
	fn eq(&self, other: &Self) -> bool {
		(self.is_nai() && other.is_nai()) || (self.min == other.min && self.max == other.max)
	}
}

// The operations have the names of the vanilla static methods.
#[allow(clippy::should_implement_trait)]
impl Interval {
	pub const NAI: Interval = Interval {
		min: f32::NAN,
		max: f32::NAN,
	};
	pub const INFINITE: Interval = Interval {
		min: f32::NEG_INFINITY,
		max: f32::INFINITY,
	};

	/// `Interval.of`: `max` must not be less than `min`, and the bounds must not be NaN.
	pub fn of(min: f32, max: f32) -> Self {
		assert!(!min.is_nan() && !max.is_nan(), "Bounds cannot include NaN [{min}; {max}]: use Interval.NaI explicitly");
		assert!(max >= min, "max ({max}) < min ({min})");
		Self {
			min,
			max,
		}
	}

	pub fn of_symmetric(range: f32) -> Self {
		Self::of(-range, range)
	}

	pub fn of_exact(value: f32) -> Self {
		Self::of(value, value)
	}

	pub fn is_nai(&self) -> bool {
		self.min.is_nan()
	}

	pub fn min(&self) -> f32 {
		self.min
	}

	pub fn max(&self) -> f32 {
		self.max
	}

	pub fn contains(&self, value: f32) -> bool {
		value >= self.min && value <= self.max
	}

	/// `encapsulating(List)`: the smallest interval that has each interval that is not NaI.
	pub fn encapsulating(intervals: &[Interval]) -> Self {
		assert!(!intervals.is_empty(), "At least one interval required");
		let (mut min, mut max) = (f32::INFINITY, f32::NEG_INFINITY);
		for interval in intervals.iter().filter(|i| !i.is_nai()) {
			min = java_min(interval.min, min);
			max = java_max(interval.max, max);
		}
		if max < min {
			Self::NAI
		} else {
			Self::of(min, max)
		}
	}

	/// `encapsulating(float, float)`.
	pub fn encapsulating_values(first: f32, second: f32) -> Self {
		match (first.is_nan(), second.is_nan()) {
			(true, true) => Self::NAI,
			(true, false) => Self::of_exact(second),
			(false, true) => Self::of_exact(first),
			(false, false) => Self::of(java_min(first, second), java_max(first, second)),
		}
	}

	pub fn add(left: Self, right: Self) -> Self {
		let min = left.min + right.min;
		let max = left.max + right.max;
		if min.is_nan() || max.is_nan() {
			Self::NAI
		} else {
			Self::of(min, max)
		}
	}

	pub fn sub(left: Self, right: Self) -> Self {
		let min = left.min - right.max;
		let max = left.max - right.min;
		if min.is_nan() || max.is_nan() {
			Self::NAI
		} else {
			Self::of(min, max)
		}
	}

	pub fn mul(left: Self, right: Self) -> Self {
		if left.is_nai() || right.is_nai() {
			return Self::NAI;
		}
		let a = mul_bound(left.min, right.min);
		let b = mul_bound(left.min, right.max);
		let c = mul_bound(left.max, right.min);
		let d = mul_bound(left.max, right.max);
		Self::of(java_min(java_min(a, b), java_min(c, d)), java_max(java_max(a, b), java_max(c, d)))
	}

	pub fn reciprocal(input: Self) -> Self {
		if input.is_nai() || (input.min == 0.0 && input.max == 0.0) {
			return Self::NAI;
		}
		if !input.contains(0.0) {
			Self::of(1.0 / input.max, 1.0 / input.min)
		} else if input.max == 0.0 {
			Self::of(f32::NEG_INFINITY, 1.0 / input.min)
		} else if input.min == 0.0 {
			Self::of(1.0 / input.max, f32::INFINITY)
		} else {
			Self::INFINITE
		}
	}

	pub fn div(left: Self, right: Self) -> Self {
		Self::mul(left, Self::reciprocal(right))
	}

	pub fn min_of(left: Self, right: Self) -> Self {
		if left.is_nai() || right.is_nai() {
			Self::NAI
		} else {
			Self::of(java_min(left.min, right.min), java_min(left.max, right.max))
		}
	}

	pub fn max_of(left: Self, right: Self) -> Self {
		if left.is_nai() || right.is_nai() {
			Self::NAI
		} else {
			Self::of(java_max(left.min, right.min), java_max(left.max, right.max))
		}
	}

	pub fn clamp(input: Self, min: f32, max: f32) -> Self {
		assert!(min <= max, "min ({min}) > max ({max})");
		if input.is_nai() {
			Self::NAI
		} else if input.min >= max {
			Self::of(max, max)
		} else if input.max <= min {
			Self::of(min, min)
		} else {
			Self::of(java_max(input.min, min), java_min(input.max, max))
		}
	}

	pub fn abs(input: Self) -> Self {
		if input.is_nai() {
			return Self::NAI;
		}
		let max = java_max(input.min.abs(), input.max.abs());
		if input.contains(0.0) {
			Self::of(0.0, max)
		} else {
			Self::of(java_min(input.min.abs(), input.max.abs()), max)
		}
	}

	pub fn square(input: Self) -> Self {
		if input.is_nai() {
			return Self::NAI;
		}
		let (a, b) = (input.min * input.min, input.max * input.max);
		let max = java_max(a, b);
		if input.contains(0.0) {
			Self::of(0.0, max)
		} else {
			Self::of(java_min(a, b), max)
		}
	}

	/// `mapMonotonic`: the interval of a monotonic function of the input.
	pub fn map_monotonic(input: Self, f: impl Fn(f32) -> f32) -> Self {
		if input.is_nai() {
			return Self::NAI;
		}
		let (a, b) = (f(input.min), f(input.max));
		assert!(!a.is_nan() && !b.is_nan(), "Monotonic operator should not produce NaN");
		Self::of(java_min(a, b), java_max(a, b))
	}

	/// `lerp(Interval, Interval, Interval)`.
	pub fn lerp(alpha: Self, first: Self, second: Self) -> Self {
		if alpha.is_nai() || first.is_nai() || second.is_nai() {
			return Self::NAI;
		}
		Self::encapsulating(&[
			Self::lerp_values(alpha, first.min, second.min),
			Self::lerp_values(alpha, first.max, second.min),
			Self::lerp_values(alpha, first.min, second.max),
			Self::lerp_values(alpha, first.max, second.max),
		])
	}

	/// `lerp(Interval, float, float)`.
	pub fn lerp_values(alpha: Self, first: f32, second: f32) -> Self {
		if alpha.is_nai() || first.is_nan() || second.is_nan() {
			return Self::NAI;
		}
		if first.is_finite() && second.is_finite() {
			let bound = |a: f32| first + mul_bound(a, second - first);
			Self::encapsulating_values(bound(alpha.min), bound(alpha.max))
		} else if first == second {
			Self::of_exact(first)
		} else {
			let bound = |a: f32| {
				let first_part = mul_bound(1.0 - a, first);
				let second_part = mul_bound(a, second);
				if first_part.is_infinite() && second_part.is_infinite() {
					if a <= 0.0 {
						if second > first {
							f32::NEG_INFINITY
						} else {
							f32::INFINITY
						}
					} else if a >= 1.0 {
						if second > first {
							f32::INFINITY
						} else {
							f32::NEG_INFINITY
						}
					} else {
						f32::NAN
					}
				} else {
					first_part + second_part
				}
			};
			let (min, max) = (bound(alpha.min), bound(alpha.max));
			if min.is_nan() || max.is_nan() {
				Self::NAI
			} else {
				Self::encapsulating_values(min, max)
			}
		}
	}
}

/// `Interval.mulBound`: a bound times 0 is 0, also for an infinite bound.
fn mul_bound(left: f32, right: f32) -> f32 {
	if left != 0.0 && right != 0.0 {
		left * right
	} else {
		0.0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn arithmetic_follows_vanilla() {
		let a = Interval::of(-1.0, 2.0);
		let b = Interval::of(0.5, 3.0);
		assert_eq!(Interval::add(a, b), Interval::of(-0.5, 5.0));
		assert_eq!(Interval::sub(a, b), Interval::of(-4.0, 1.5));
		assert_eq!(Interval::mul(a, b), Interval::of(-3.0, 6.0));
		assert_eq!(Interval::abs(a), Interval::of(0.0, 2.0));
		assert_eq!(Interval::square(a), Interval::of(0.0, 4.0));
		assert_eq!(Interval::clamp(a, 0.0, 1.0), Interval::of(0.0, 1.0));
		assert_eq!(Interval::div(Interval::of_exact(1.0), Interval::of(0.0, 2.0)), Interval::of(0.5, f32::INFINITY));
		assert!(Interval::encapsulating(&[Interval::NAI]).is_nai());
		assert_eq!(Interval::lerp_values(Interval::of(0.0, 1.0), f32::NEG_INFINITY, f32::INFINITY), Interval::INFINITE);
	}
}
