//! The density functions of vanilla 26.3 (`net.minecraft.world.level.levelgen.densityfunction`)
//! as a typed tree. A `DensityFunction` is the definition: the form of the data pack, with
//! references to other registry entries. `sampler::Compiler` makes it into a `Sampler` for one
//! world seed, as `DensityFunctionCompiler` does.
//!
//! Each type has its value range (`range`) and the axes that its value depends on
//! (`domain_axes`), because the compiler uses them, and its data pack form (`to_json`), so that
//! `worldgen_reference check-data` can compare the tree with the vanilla data pack.
//!
//! Only the types of the overworld are here. The End terrain (`end.rs`) is hand-written code.

use super::interval::Interval;
use super::noise::{BlendedNoiseSettings, ShiftKind, java_max, java_min};
use super::noises::NoiseDefinition;
use super::sampler::PreparedCache;
use super::spline::CubicSpline;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The bits of `domainAxes`.
pub const AXIS_X: u8 = 1;
pub const AXIS_Y: u8 = 2;
pub const AXIS_Z: u8 = 4;
pub const ALL_AXES: u8 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
	X,
	Y,
	Z,
}

impl Axis {
	/// `DensityFunction.axesFrom`.
	pub fn bit(self) -> u8 {
		match self {
			Axis::X => AXIS_X,
			Axis::Y => AXIS_Y,
			Axis::Z => AXIS_Z,
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Axis::X => "x",
			Axis::Y => "y",
			Axis::Z => "z",
		}
	}

	/// `Direction.Axis.choose`.
	pub fn choose(self, x: i32, y: i32, z: i32) -> i32 {
		match self {
			Axis::X => x,
			Axis::Y => y,
			Axis::Z => z,
		}
	}
}

/// `BinaryFunction.Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
	Add,
	Sub,
	Mul,
	Div,
	Min,
	Max,
}

impl BinaryOp {
	fn id(self) -> &'static str {
		match self {
			BinaryOp::Add => "minecraft:add",
			BinaryOp::Sub => "minecraft:sub",
			BinaryOp::Mul => "minecraft:mul",
			BinaryOp::Div => "minecraft:div",
			BinaryOp::Min => "minecraft:min",
			BinaryOp::Max => "minecraft:max",
		}
	}
}

/// The `UnaryFunction.Type` values that the overworld uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
	Abs,
	Square,
	Cube,
	HalfNegative,
	QuarterNegative,
	Negate,
	Squeeze,
}

impl UnaryOp {
	fn id(self) -> &'static str {
		match self {
			UnaryOp::Abs => "minecraft:abs",
			UnaryOp::Square => "minecraft:square",
			UnaryOp::Cube => "minecraft:cube",
			UnaryOp::HalfNegative => "minecraft:half_negative",
			UnaryOp::QuarterNegative => "minecraft:quarter_negative",
			UnaryOp::Negate => "minecraft:negate",
			UnaryOp::Squeeze => "minecraft:squeeze",
		}
	}

	/// The value of the operation, in the vanilla float order.
	pub fn apply(self, value: f32) -> f32 {
		match self {
			UnaryOp::Abs => value.abs(),
			UnaryOp::Square => value * value,
			UnaryOp::Cube => value * value * value,
			UnaryOp::HalfNegative => leaky_relu(0.5, value),
			UnaryOp::QuarterNegative => leaky_relu(0.25, value),
			UnaryOp::Negate => -value,
			UnaryOp::Squeeze => squeeze(value),
		}
	}
}

/// `LeakyReLUSampler.apply`.
fn leaky_relu(negative_factor: f32, value: f32) -> f32 {
	if value > 0.0 {
		value
	} else {
		value * negative_factor
	}
}

/// `SqueezeSampler.apply`: `c / 2 - c³ / 24`, with `c` the value clamped to -1..1.
pub fn squeeze(value: f32) -> f32 {
	let c = super::noise::clamp(value, -1.0, 1.0);
	c / 2.0 - c * c * c / 24.0
}

/// A density function definition.
#[derive(Debug, Clone, PartialEq)]
pub enum DensityFunction {
	/// `minecraft:constant`, written as a plain number.
	Constant(f32),
	/// A reference to a registry entry (`HolderHolder`), for example `minecraft:overworld/offset`.
	Reference(String),
	Binary(BinaryOp, Box<DensityFunction>, Box<DensityFunction>),
	Unary(UnaryOp, Box<DensityFunction>),
	Clamp {
		input: Box<DensityFunction>,
		min: f32,
		max: f32,
	},
	Lerp {
		alpha: Box<DensityFunction>,
		first: Box<DensityFunction>,
		second: Box<DensityFunction>,
	},
	/// `minecraft:gradient` with `tiling: clamp_to_edge` (the only tiling that the overworld uses).
	Gradient {
		axis: Axis,
		from_coordinate: i32,
		to_coordinate: i32,
		from_value: f32,
		to_value: f32,
	},
	RangeChoice {
		input: Box<DensityFunction>,
		min_inclusive: f32,
		max_exclusive: f32,
		when_in_range: Box<DensityFunction>,
		when_out_of_range: Box<DensityFunction>,
	},
	IntervalSelect {
		input: Box<DensityFunction>,
		thresholds: Vec<f32>,
		functions: Vec<DensityFunction>,
	},
	Spline(Box<CubicSpline<DensityFunction>>),
	/// `minecraft:noise`. A shift that is the constant 0 is not written.
	Noise {
		noise: NoiseDefinition,
		xz_scale: f64,
		y_scale: f64,
		shift_x: Box<DensityFunction>,
		shift_y: Box<DensityFunction>,
		shift_z: Box<DensityFunction>,
	},
	/// `minecraft:shift`, `minecraft:shift_a`, and `minecraft:shift_b`.
	Shift(ShiftKind, NoiseDefinition),
	/// `minecraft:old_blended_noise`.
	BlendedNoise(BlendedNoiseSettings),
	FindTopSurface {
		density: Box<DensityFunction>,
		upper_bound: Box<DensityFunction>,
		lower_bound: i32,
		cell_height: i32,
	},
	Cache(Box<DensityFunction>),
	Interpolated {
		input: Box<DensityFunction>,
		cell_size_xz: i32,
		cell_size_y: i32,
	},
	BlendDensity(Box<DensityFunction>),
	BlendAlpha,
	BlendOffset,
	Beardifier,
	/// `minecraft:slice`: the input at one coordinate of the axis. The compiler adds these.
	Slice {
		axis: Axis,
		coordinate: i32,
		input: Box<DensityFunction>,
	},
	/// A cache after the compiler made its sampler (`DensityFunctionCompiler.PreparedCache`).
	/// It is not in the data pack.
	Prepared(Arc<PreparedCache>),
}

use DensityFunction as Df;

/// `DensityFunctions.zero()`.
pub fn zero() -> Df {
	Df::Constant(0.0)
}

pub fn constant(value: f32) -> Df {
	Df::Constant(value)
}

pub fn reference(key: &str) -> Df {
	Df::Reference(key.to_string())
}

fn binary(op: BinaryOp, left: Df, right: Df) -> Df {
	Df::Binary(op, Box::new(left), Box::new(right))
}

pub fn add(left: Df, right: Df) -> Df {
	binary(BinaryOp::Add, left, right)
}

pub fn sub(left: Df, right: Df) -> Df {
	binary(BinaryOp::Sub, left, right)
}

pub fn mul(left: Df, right: Df) -> Df {
	binary(BinaryOp::Mul, left, right)
}

pub fn div(left: Df, right: Df) -> Df {
	binary(BinaryOp::Div, left, right)
}

pub fn min(left: Df, right: Df) -> Df {
	binary(BinaryOp::Min, left, right)
}

pub fn max(left: Df, right: Df) -> Df {
	binary(BinaryOp::Max, left, right)
}

pub fn lerp(alpha: Df, first: Df, second: Df) -> Df {
	Df::Lerp {
		alpha: Box::new(alpha),
		first: Box::new(first),
		second: Box::new(second),
	}
}

/// `DensityFunctions.yClampedGradient`.
pub fn y_clamped_gradient(from_y: i32, to_y: i32, from_value: f32, to_value: f32) -> Df {
	Df::Gradient {
		axis: Axis::Y,
		from_coordinate: from_y,
		to_coordinate: to_y,
		from_value,
		to_value,
	}
}

/// `DensityFunctions.noise(noise, xzScale, yScale)`.
pub fn noise(noise: NoiseDefinition, xz_scale: f64, y_scale: f64) -> Df {
	Df::Noise {
		noise,
		xz_scale,
		y_scale,
		shift_x: Box::new(zero()),
		shift_y: Box::new(zero()),
		shift_z: Box::new(zero()),
	}
}

/// `DensityFunctions.shiftedNoise2d`.
pub fn shifted_noise_2d(shift_x: Df, shift_z: Df, xz_scale: f64, noise: NoiseDefinition) -> Df {
	Df::Noise {
		noise,
		xz_scale,
		y_scale: 0.0,
		shift_x: Box::new(shift_x),
		shift_y: Box::new(zero()),
		shift_z: Box::new(shift_z),
	}
}

/// `DensityFunctions.mappedNoise(noise, xzScale, yScale, minTarget, maxTarget)`.
pub fn mapped_noise(definition: NoiseDefinition, xz_scale: f64, y_scale: f64, min_target: f32, max_target: f32) -> Df {
	remap(noise(definition, xz_scale, y_scale), -1.0, 1.0, min_target, max_target)
}

/// `DensityFunctions.remap`: a line through `(from_min, to_min)` and `(from_max, to_max)`.
pub fn remap(input: Df, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> Df {
	let factor = (to_max - to_min) / (from_max - from_min);
	let offset = to_min - from_min * factor;
	if offset == 0.0 {
		input.mul_const(factor)
	} else {
		input.mul_const(factor).add_const(offset)
	}
}

/// `DensityFunctions.clampedMap`.
pub fn clamped_map(input: Df, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> Df {
	remap(input.clamp(from_min, from_max), from_min, from_max, to_min, to_max)
}

pub fn range_choice(input: Df, min_inclusive: f32, max_exclusive: f32, when_in_range: Df, when_out_of_range: Df) -> Df {
	Df::RangeChoice {
		input: Box::new(input),
		min_inclusive,
		max_exclusive,
		when_in_range: Box::new(when_in_range),
		when_out_of_range: Box::new(when_out_of_range),
	}
}

pub fn interval_select(input: Df, thresholds: &[f32], functions: Vec<Df>) -> Df {
	assert_eq!(thresholds.len() + 1, functions.len(), "one more function than thresholds");
	Df::IntervalSelect {
		input: Box::new(input),
		thresholds: thresholds.to_vec(),
		functions,
	}
}

pub fn spline(spline: CubicSpline<Df>) -> Df {
	Df::Spline(Box::new(spline))
}

pub fn cache(input: Df) -> Df {
	Df::Cache(Box::new(input))
}

pub fn interpolated(input: Df, cell_size_xz: i32, cell_size_y: i32) -> Df {
	Df::Interpolated {
		input: Box::new(input),
		cell_size_xz,
		cell_size_y,
	}
}

pub fn blend_density(input: Df) -> Df {
	Df::BlendDensity(Box::new(input))
}

pub fn find_top_surface(density: Df, upper_bound: Df, lower_bound: i32, cell_height: i32) -> Df {
	Df::FindTopSurface {
		density: Box::new(density),
		upper_bound: Box::new(upper_bound),
		lower_bound,
		cell_height,
	}
}

impl DensityFunction {
	pub fn add_const(self, value: f32) -> Df {
		add(self, constant(value))
	}

	pub fn sub_const(self, value: f32) -> Df {
		sub(self, constant(value))
	}

	pub fn mul_const(self, value: f32) -> Df {
		mul(self, constant(value))
	}

	fn unary(self, op: UnaryOp) -> Df {
		Df::Unary(op, Box::new(self))
	}

	pub fn abs(self) -> Df {
		self.unary(UnaryOp::Abs)
	}

	pub fn square(self) -> Df {
		self.unary(UnaryOp::Square)
	}

	pub fn cube(self) -> Df {
		self.unary(UnaryOp::Cube)
	}

	pub fn half_negative(self) -> Df {
		self.unary(UnaryOp::HalfNegative)
	}

	pub fn quarter_negative(self) -> Df {
		self.unary(UnaryOp::QuarterNegative)
	}

	pub fn negate(self) -> Df {
		self.unary(UnaryOp::Negate)
	}

	pub fn squeeze(self) -> Df {
		self.unary(UnaryOp::Squeeze)
	}

	pub fn clamp(self, min: f32, max: f32) -> Df {
		assert!(min <= max, "min ({min}) must be less than or equal to max ({max})");
		Df::Clamp {
			input: Box::new(self),
			min,
			max,
		}
	}

	/// The same function with each direct child changed by `f` (`rewriteChildren`). A reference
	/// and a prepared cache have no children.
	pub fn map_children(&self, f: &mut impl FnMut(&Df) -> Df) -> Df {
		let mut b = |c: &Df| Box::new(f(c));
		match self {
			Df::Constant(_)
			| Df::Reference(_)
			| Df::Gradient {
				..
			}
			| Df::Shift(..)
			| Df::BlendedNoise(_)
			| Df::BlendAlpha
			| Df::BlendOffset
			| Df::Beardifier
			| Df::Prepared(_) => self.clone(),
			Df::Binary(op, l, r) => Df::Binary(*op, b(l), b(r)),
			Df::Unary(op, input) => Df::Unary(*op, b(input)),
			Df::Clamp {
				input,
				min,
				max,
			} => Df::Clamp {
				input: b(input),
				min: *min,
				max: *max,
			},
			Df::Lerp {
				alpha,
				first,
				second,
			} => Df::Lerp {
				alpha: b(alpha),
				first: b(first),
				second: b(second),
			},
			Df::RangeChoice {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => Df::RangeChoice {
				input: b(input),
				min_inclusive: *min_inclusive,
				max_exclusive: *max_exclusive,
				when_in_range: b(when_in_range),
				when_out_of_range: b(when_out_of_range),
			},
			Df::IntervalSelect {
				input,
				thresholds,
				functions,
			} => Df::IntervalSelect {
				input: b(input),
				thresholds: thresholds.clone(),
				functions: functions.iter().map(|c| *b(c)).collect(),
			},
			Df::Spline(spline) => Df::Spline(Box::new(spline.map_coordinates(&mut |c| f(c)))),
			Df::Noise {
				noise,
				xz_scale,
				y_scale,
				shift_x,
				shift_y,
				shift_z,
			} => Df::Noise {
				noise: *noise,
				xz_scale: *xz_scale,
				y_scale: *y_scale,
				shift_x: b(shift_x),
				shift_y: b(shift_y),
				shift_z: b(shift_z),
			},
			Df::FindTopSurface {
				density,
				upper_bound,
				lower_bound,
				cell_height,
			} => Df::FindTopSurface {
				density: b(density),
				upper_bound: b(upper_bound),
				lower_bound: *lower_bound,
				cell_height: *cell_height,
			},
			Df::Cache(input) => Df::Cache(b(input)),
			Df::Interpolated {
				input,
				cell_size_xz,
				cell_size_y,
			} => Df::Interpolated {
				input: b(input),
				cell_size_xz: *cell_size_xz,
				cell_size_y: *cell_size_y,
			},
			Df::BlendDensity(input) => Df::BlendDensity(b(input)),
			Df::Slice {
				axis,
				coordinate,
				input,
			} => Df::Slice {
				axis: *axis,
				coordinate: *coordinate,
				input: b(input),
			},
		}
	}

	/// `range()`. The function must not have references (the compiler inlines them first).
	pub fn range(&self) -> Interval {
		match self {
			Df::Constant(value) => Interval::of_exact(*value),
			Df::Reference(key) => panic!("the range of the reference {key} needs the registry"),
			Df::Binary(op, l, r) => {
				let (l, r) = (l.range(), r.range());
				match op {
					BinaryOp::Add => Interval::add(l, r),
					BinaryOp::Sub => Interval::sub(l, r),
					BinaryOp::Mul => Interval::mul(l, r),
					BinaryOp::Div => Interval::div(l, r),
					BinaryOp::Min => Interval::min_of(l, r),
					BinaryOp::Max => Interval::max_of(l, r),
				}
			}
			Df::Unary(op, input) => {
				let input = input.range();
				match op {
					UnaryOp::Abs => Interval::abs(input),
					UnaryOp::Square => Interval::square(input),
					UnaryOp::Negate => Interval::sub(Interval::of_exact(0.0), input),
					UnaryOp::Cube | UnaryOp::HalfNegative | UnaryOp::QuarterNegative | UnaryOp::Squeeze => Interval::map_monotonic(input, |v| op.apply(v)),
				}
			}
			Df::Clamp {
				input,
				min,
				max,
			} => Interval::clamp(input.range(), *min, *max),
			Df::Lerp {
				alpha,
				first,
				second,
			} => Interval::lerp(alpha.range(), first.range(), second.range()),
			Df::Gradient {
				from_value,
				to_value,
				..
			} => Interval::encapsulating_values(*from_value, *to_value),
			Df::RangeChoice {
				when_in_range,
				when_out_of_range,
				..
			} => Interval::encapsulating(&[when_in_range.range(), when_out_of_range.range()]),
			Df::IntervalSelect {
				functions,
				..
			} => Interval::encapsulating(&functions.iter().map(Df::range).collect::<Vec<_>>()),
			Df::Spline(spline) => spline_range(spline),
			Df::Noise {
				noise,
				..
			} => Interval::of_symmetric(noise.normal_noise().max_value()),
			Df::Shift(_, noise) => Interval::mul(Interval::of_symmetric(noise.normal_noise().max_value()), Interval::of_exact(4.0)),
			Df::BlendedNoise(settings) => settings.range(),
			Df::FindTopSurface {
				upper_bound,
				lower_bound,
				..
			} => Interval::of(*lower_bound as f32, java_max(*lower_bound as f32, upper_bound.range().max())),
			Df::Cache(input)
			| Df::BlendDensity(input)
			| Df::Interpolated {
				input,
				..
			}
			| Df::Slice {
				input,
				..
			} => input.range(),
			Df::BlendAlpha => Interval::of(0.0, 1.0),
			Df::BlendOffset | Df::Beardifier => Interval::INFINITE,
			Df::Prepared(prepared) => prepared.range,
		}
	}

	/// `domainAxes()`: the axes that the value depends on. The function must not have references.
	pub fn domain_axes(&self) -> u8 {
		match self {
			Df::Constant(_) => 0,
			Df::Reference(key) => panic!("the axes of the reference {key} need the registry"),
			Df::Binary(_, l, r) => l.domain_axes() | r.domain_axes(),
			Df::Unary(_, input)
			| Df::Clamp {
				input,
				..
			}
			| Df::Cache(input)
			| Df::BlendDensity(input)
			| Df::Interpolated {
				input,
				..
			} => input.domain_axes(),
			Df::Lerp {
				alpha,
				first,
				second,
			} => alpha.domain_axes() | first.domain_axes() | second.domain_axes(),
			Df::Gradient {
				axis,
				..
			} => axis.bit(),
			Df::RangeChoice {
				input,
				when_in_range,
				when_out_of_range,
				..
			} => input.domain_axes() | when_in_range.domain_axes() | when_out_of_range.domain_axes(),
			Df::IntervalSelect {
				input,
				functions,
				..
			} => functions.iter().fold(input.domain_axes(), |axes, f| axes | f.domain_axes()),
			Df::Spline(spline) => {
				let mut axes = 0;
				spline.for_each_coordinate(&mut |c| axes |= c.domain_axes());
				axes
			}
			Df::Noise {
				xz_scale,
				y_scale,
				shift_x,
				shift_y,
				shift_z,
				..
			} => {
				let mut axes = ALL_AXES;
				if *y_scale == 0.0 {
					axes &= !AXIS_Y;
				}
				if *xz_scale == 0.0 {
					axes &= !(AXIS_X | AXIS_Z);
				}
				axes | shift_x.domain_axes() | shift_y.domain_axes() | shift_z.domain_axes()
			}
			Df::Shift(kind, _) => match kind {
				ShiftKind::Shift => ALL_AXES,
				ShiftKind::ShiftA | ShiftKind::ShiftB => AXIS_X | AXIS_Z,
			},
			Df::BlendedNoise(_) | Df::Beardifier => ALL_AXES,
			Df::FindTopSurface {
				density,
				upper_bound,
				..
			} => (density.domain_axes() | upper_bound.domain_axes()) & !AXIS_Y,
			Df::BlendAlpha | Df::BlendOffset => AXIS_X | AXIS_Z,
			Df::Slice {
				axis,
				input,
				..
			} => input.domain_axes() & !axis.bit(),
			Df::Prepared(prepared) => prepared.axes,
		}
	}

	/// The data pack form (`DensityFunction.CODEC`): a reference is its key, a constant is a
	/// number, and an optional field with its default value is left out.
	pub fn to_json(&self) -> Value {
		let typed = |id: &str, fields: Vec<(&str, Value)>| {
			let mut map = Map::new();
			map.insert("type".into(), Value::String(id.into()));
			for (key, value) in fields {
				map.insert(key.into(), value);
			}
			Value::Object(map)
		};
		match self {
			Df::Constant(value) => float_json(*value),
			Df::Reference(key) => Value::String(key.clone()),
			Df::Binary(op, l, r) => typed(op.id(), vec![("left", l.to_json()), ("right", r.to_json())]),
			Df::Unary(op, input) => typed(op.id(), vec![("input", input.to_json())]),
			Df::Clamp {
				input,
				min,
				max,
			} => typed("minecraft:clamp", vec![("input", input.to_json()), ("min", float_json(*min)), ("max", float_json(*max))]),
			Df::Lerp {
				alpha,
				first,
				second,
			} => typed("minecraft:lerp", vec![("alpha", alpha.to_json()), ("first", first.to_json()), ("second", second.to_json())]),
			Df::Gradient {
				axis,
				from_coordinate,
				to_coordinate,
				from_value,
				to_value,
			} => typed(
				"minecraft:gradient",
				vec![
					("axis", Value::String(axis.name().into())),
					("from_coordinate", (*from_coordinate).into()),
					("to_coordinate", (*to_coordinate).into()),
					("from_value", float_json(*from_value)),
					("to_value", float_json(*to_value)),
				],
			),
			Df::RangeChoice {
				input,
				min_inclusive,
				max_exclusive,
				when_in_range,
				when_out_of_range,
			} => typed(
				"minecraft:range_choice",
				vec![
					("input", input.to_json()),
					("min_inclusive", float_json(*min_inclusive)),
					("max_exclusive", float_json(*max_exclusive)),
					("when_in_range", when_in_range.to_json()),
					("when_out_of_range", when_out_of_range.to_json()),
				],
			),
			Df::IntervalSelect {
				input,
				thresholds,
				functions,
			} => typed(
				"minecraft:interval_select",
				vec![
					("input", input.to_json()),
					("thresholds", Value::Array(thresholds.iter().map(|t| float_json(*t)).collect())),
					("functions", Value::Array(functions.iter().map(Df::to_json).collect())),
				],
			),
			Df::Spline(spline) => typed("minecraft:spline", vec![("spline", spline_json(spline))]),
			Df::Noise {
				noise,
				xz_scale,
				y_scale,
				shift_x,
				shift_y,
				shift_z,
			} => {
				let mut fields = vec![("noise", Value::String(noise.key.into())), ("xz_scale", (*xz_scale).into()), ("y_scale", (*y_scale).into())];
				for (name, shift) in [("shift_x", shift_x), ("shift_y", shift_y), ("shift_z", shift_z)] {
					if !is_zero(shift) {
						fields.push((name, shift.to_json()));
					}
				}
				typed("minecraft:noise", fields)
			}
			Df::Shift(kind, noise) => {
				let id = match kind {
					ShiftKind::Shift => "minecraft:shift",
					ShiftKind::ShiftA => "minecraft:shift_a",
					ShiftKind::ShiftB => "minecraft:shift_b",
				};
				typed(id, vec![("noise", Value::String(noise.key.into()))])
			}
			Df::BlendedNoise(s) => typed(
				"minecraft:old_blended_noise",
				vec![
					("xz_scale", s.xz_scale.into()),
					("y_scale", s.y_scale.into()),
					("xz_factor", s.xz_factor.into()),
					("y_factor", s.y_factor.into()),
					("smear_scale_multiplier", s.smear_scale_multiplier.into()),
				],
			),
			Df::FindTopSurface {
				density,
				upper_bound,
				lower_bound,
				cell_height,
			} => typed(
				"minecraft:find_top_surface",
				vec![
					("density", density.to_json()),
					("upper_bound", upper_bound.to_json()),
					("lower_bound", (*lower_bound).into()),
					("cell_height", (*cell_height).into()),
				],
			),
			Df::Cache(input) => typed("minecraft:cache", vec![("input", input.to_json())]),
			Df::Interpolated {
				input,
				cell_size_xz,
				cell_size_y,
			} => typed(
				"minecraft:interpolated",
				vec![("input", input.to_json()), ("cell_size_xz", (*cell_size_xz).into()), ("cell_size_y", (*cell_size_y).into())],
			),
			Df::BlendDensity(input) => typed("minecraft:blend_density", vec![("input", input.to_json())]),
			Df::BlendAlpha => typed("minecraft:blend_alpha", vec![]),
			Df::BlendOffset => typed("minecraft:blend_offset", vec![]),
			Df::Beardifier => typed("minecraft:beardifier", vec![]),
			Df::Slice {
				axis,
				coordinate,
				input,
			} => typed(
				"minecraft:slice",
				vec![("axis", Value::String(axis.name().into())), ("coordinate", (*coordinate).into()), ("input", input.to_json())],
			),
			Df::Prepared(prepared) => panic!("the prepared cache {} has no data pack form", prepared.id),
		}
	}
}

/// `this.equals(DensityFunctions.zero())`: a constant 0 (`Float.compare`, so not -0).
pub fn is_zero(function: &Df) -> bool {
	matches!(function, Df::Constant(v) if v.to_bits() == 0)
}

/// A `float` as the JSON number that vanilla writes: the shortest decimal form of the float, read
/// back as a double.
pub fn float_json(value: f32) -> Value {
	let parsed: f64 = format!("{value}").parse().expect("a float prints as a number");
	serde_json::Number::from_f64(parsed).map_or(Value::Null, Value::Number)
}

/// The codec form of a spline: a constant is a number, else the coordinate and the points.
fn spline_json(spline: &CubicSpline<Df>) -> Value {
	match spline {
		CubicSpline::Constant(value) => float_json(*value),
		CubicSpline::Multipoint(m) => {
			let points = (0..m.locations.len())
				.map(|i| {
					let mut point = Map::new();
					point.insert("location".into(), float_json(m.locations[i]));
					point.insert("value".into(), spline_json(&m.values[i]));
					point.insert("derivative".into(), float_json(m.derivatives[i]));
					Value::Object(point)
				})
				.collect();
			let mut map = Map::new();
			map.insert("coordinate".into(), m.coordinate.to_json());
			map.insert("points".into(), Value::Array(points));
			Value::Object(map)
		}
	}
}

/// `CubicSpline.range()`: the coordinates are density functions with ranges.
fn spline_range(spline: &CubicSpline<Df>) -> Interval {
	let m = match spline {
		CubicSpline::Constant(value) => return Interval::of_exact(*value),
		CubicSpline::Multipoint(m) => m,
	};
	let last = m.locations.len() - 1;
	let (mut min_value, mut max_value) = (f32::INFINITY, f32::NEG_INFINITY);
	let input = m.coordinate.range();
	if input.is_nai() {
		return input;
	}
	let extend = |input: f32, value: f32, index: usize| {
		let derivative = m.derivatives[index];
		if derivative == 0.0 {
			value
		} else {
			value + derivative * (input - m.locations[index])
		}
	};
	if input.min() < m.locations[0] {
		let first = spline_range(&m.values[0]);
		let (a, b) = (extend(input.min(), first.min(), 0), extend(input.min(), first.max(), 0));
		min_value = java_min(min_value, java_min(a, b));
		max_value = java_max(max_value, java_max(a, b));
	}
	if input.max() > m.locations[last] {
		let end = spline_range(&m.values[last]);
		let (a, b) = (extend(input.max(), end.min(), last), extend(input.max(), end.max(), last));
		min_value = java_min(min_value, java_min(a, b));
		max_value = java_max(max_value, java_max(a, b));
	}
	let ranges: Vec<Interval> = m.values.iter().map(spline_range).collect();
	for range in &ranges {
		min_value = java_min(min_value, range.min());
		max_value = java_max(max_value, range.max());
	}
	for i in 0..last {
		let x_diff = m.locations[i + 1] - m.locations[i];
		let (min1, max1) = (ranges[i].min(), ranges[i].max());
		let (min2, max2) = (ranges[i + 1].min(), ranges[i + 1].max());
		let (d1, d2) = (m.derivatives[i], m.derivatives[i + 1]);
		if d1 != 0.0 || d2 != 0.0 {
			let p1 = d1 * x_diff;
			let p2 = d2 * x_diff;
			let min_lerp1 = java_min(min1, min2);
			let max_lerp1 = java_max(max1, max2);
			let min_a = p1 - max2 + min1;
			let max_a = p1 - min2 + max1;
			let min_b = -p2 + min2 - max1;
			let max_b = -p2 + max2 - min1;
			let min_lerp2 = java_min(min_a, min_b);
			let max_lerp2 = java_max(max_a, max_b);
			min_value = java_min(min_value, min_lerp1 + 0.25 * min_lerp2);
			max_value = java_max(max_value, max_lerp1 + 0.25 * max_lerp2);
		}
	}
	Interval::of(min_value, max_value)
}

/// The registry of density functions (`worldgen/density_function`), by key.
#[derive(Debug, Clone, Default)]
pub struct Registry {
	pub functions: BTreeMap<String, Df>,
}

impl Registry {
	/// `context.register(key, value)`.
	pub fn register(&mut self, key: &str, value: Df) {
		let previous = self.functions.insert(key.to_string(), value);
		assert!(previous.is_none(), "{key} is registered twice");
	}

	/// `registerAndWrap`: register the value and give a reference to it.
	pub fn register_and_wrap(&mut self, key: &str, value: Df) -> Df {
		self.register(key, value);
		reference(key)
	}

	pub fn get(&self, key: &str) -> Option<&Df> {
		self.functions.get(key)
	}
}
