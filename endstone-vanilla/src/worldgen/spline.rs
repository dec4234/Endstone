//! `CubicSpline` of vanilla 26.3 in `float`: the splines of the overworld terrain shape
//! (`TerrainProvider`: `offset`, `factor`, and `jaggedness`).
//!
//! A spline has a coordinate (a value from the input) and points. Each point has a location, a
//! value (a constant or another spline), and a derivative. Between two points the spline is a
//! cubic Hermite curve. Before the first point and after the last point, it is a line with the
//! derivative of the end point.
//!
//! The coordinate type `C` is open: the density function `minecraft:spline` uses density
//! functions, and the tests use an index into a point.

/// `CubicSpline`: a constant or a spline with points.
#[derive(Debug, Clone, PartialEq)]
pub enum CubicSpline<C> {
	Constant(f32),
	Multipoint(Multipoint<C>),
}

/// `CubicSpline.Multipoint`. The three vectors have the same length, and the locations go up.
#[derive(Debug, Clone, PartialEq)]
pub struct Multipoint<C> {
	pub coordinate: C,
	pub locations: Vec<f32>,
	pub values: Vec<CubicSpline<C>>,
	pub derivatives: Vec<f32>,
}

impl<C> CubicSpline<C> {
	/// `CubicSpline.sample`: `coordinate` gives the value of a coordinate for the current input.
	pub fn sample(&self, coordinate: &mut impl FnMut(&C) -> f32) -> f32 {
		match self {
			CubicSpline::Constant(value) => *value,
			CubicSpline::Multipoint(m) => m.sample(coordinate),
		}
	}

	/// Each coordinate of the spline and of its nested splines, in the vanilla order
	/// (`forEachCoordinate`).
	pub fn for_each_coordinate(&self, f: &mut impl FnMut(&C)) {
		if let CubicSpline::Multipoint(m) = self {
			f(&m.coordinate);
			for value in &m.values {
				value.for_each_coordinate(f);
			}
		}
	}

	/// The same spline with each coordinate changed by `f` (`mapCoordinates`).
	pub fn map_coordinates<D>(&self, f: &mut impl FnMut(&C) -> D) -> CubicSpline<D> {
		match self {
			CubicSpline::Constant(value) => CubicSpline::Constant(*value),
			CubicSpline::Multipoint(m) => CubicSpline::Multipoint(Multipoint {
				coordinate: f(&m.coordinate),
				locations: m.locations.clone(),
				values: m.values.iter().map(|v| v.map_coordinates(f)).collect(),
				derivatives: m.derivatives.clone(),
			}),
		}
	}
}

impl<C> Multipoint<C> {
	fn sample(&self, coordinate: &mut impl FnMut(&C) -> f32) -> f32 {
		let input = coordinate(&self.coordinate);
		let start = find_interval_start(&self.locations, input);
		let last = self.locations.len() - 1;
		if start < 0 {
			let value = self.values[0].sample(coordinate);
			return linear_extend(input, &self.locations, value, &self.derivatives, 0);
		}
		let start = start as usize;
		if start == last {
			let value = self.values[last].sample(coordinate);
			return linear_extend(input, &self.locations, value, &self.derivatives, last);
		}
		let x1 = self.locations[start];
		let x2 = self.locations[start + 1];
		let t = (input - x1) / (x2 - x1);
		let d1 = self.derivatives[start];
		let d2 = self.derivatives[start + 1];
		let y1 = self.values[start].sample(coordinate);
		let y2 = self.values[start + 1].sample(coordinate);
		let a = d1 * (x2 - x1) - (y2 - y1);
		let b = -d2 * (x2 - x1) + (y2 - y1);
		lerp(t, y1, y2) + t * (1.0 - t) * lerp(t, a, b)
	}
}

/// `Mth.lerp(float, float, float)`.
fn lerp(t: f32, a: f32, b: f32) -> f32 {
	a + t * (b - a)
}

/// `Multipoint.linearExtend`.
fn linear_extend(input: f32, locations: &[f32], value: f32, derivatives: &[f32], index: usize) -> f32 {
	let derivative = derivatives[index];
	if derivative == 0.0 {
		value
	} else {
		value + derivative * (input - locations[index])
	}
}

/// `findIntervalStart`: the index of the last location at or below `input`, or -1.
/// This is `Mth.binarySearch(0, length, i -> input < locations[i]) - 1`.
fn find_interval_start(locations: &[f32], input: f32) -> i32 {
	let (mut from, mut len) = (0i32, locations.len() as i32);
	while len > 0 {
		let half = len / 2;
		let middle = from + half;
		if input < locations[middle as usize] {
			len = half;
		} else {
			from = middle + 1;
			len -= half + 1;
		}
	}
	from - 1
}

/// `CubicSpline.Builder`: add points in ascending order. A constant value goes through the value
/// transformer first (the identity if there is none).
pub struct SplineBuilder<C> {
	coordinate: C,
	transform: Option<Box<dyn Fn(f32) -> f32>>,
	locations: Vec<f32>,
	values: Vec<CubicSpline<C>>,
	derivatives: Vec<f32>,
}

impl<C> SplineBuilder<C> {
	pub fn new(coordinate: C) -> Self {
		Self {
			coordinate,
			transform: None,
			locations: Vec::new(),
			values: Vec::new(),
			derivatives: Vec::new(),
		}
	}

	/// `builder(coordinate, valueTransformer)`.
	pub fn with_transform(coordinate: C, transform: impl Fn(f32) -> f32 + 'static) -> Self {
		Self {
			transform: Some(Box::new(transform)),
			..Self::new(coordinate)
		}
	}

	/// `addPoint(location, value)`: a constant with derivative 0.
	pub fn point(self, location: f32, value: f32) -> Self {
		self.point_with_derivative(location, value, 0.0)
	}

	/// `addPoint(location, value, derivative)`.
	pub fn point_with_derivative(self, location: f32, value: f32, derivative: f32) -> Self {
		let value = match &self.transform {
			Some(f) => f(value),
			None => value,
		};
		self.add(location, CubicSpline::Constant(value), derivative)
	}

	/// `addPoint(location, spline)`: a nested spline with derivative 0.
	pub fn spline(self, location: f32, spline: CubicSpline<C>) -> Self {
		self.add(location, spline, 0.0)
	}

	fn add(mut self, location: f32, value: CubicSpline<C>, derivative: f32) -> Self {
		if let Some(last) = self.locations.last() {
			assert!(location > *last, "Please register points in ascending order");
		}
		self.locations.push(location);
		self.values.push(value);
		self.derivatives.push(derivative);
		self
	}

	pub fn build(self) -> CubicSpline<C> {
		assert!(!self.locations.is_empty(), "No elements added");
		CubicSpline::Multipoint(Multipoint {
			coordinate: self.coordinate,
			locations: self.locations,
			values: self.values,
			derivatives: self.derivatives,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn interval_start_matches_binary_search() {
		let locations = [-1.0, 0.0, 0.5];
		assert_eq!(find_interval_start(&locations, -2.0), -1);
		assert_eq!(find_interval_start(&locations, -1.0), 0);
		assert_eq!(find_interval_start(&locations, 0.25), 1);
		assert_eq!(find_interval_start(&locations, 0.5), 2);
		assert_eq!(find_interval_start(&locations, 9.0), 2);
	}

	#[test]
	fn ends_extend_with_the_derivative() {
		let spline = SplineBuilder::new(()).point_with_derivative(0.0, 1.0, 2.0).point_with_derivative(1.0, 0.0, -1.0).build();
		assert_eq!(spline.sample(&mut |_| -1.0), -1.0);
		assert_eq!(spline.sample(&mut |_| 3.0), -2.0);
		assert_eq!(spline.sample(&mut |_| 0.0), 1.0);
	}
}
