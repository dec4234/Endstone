//! The vanilla 26.3 climate parameters and the biome search (`Climate`): `Parameter`,
//! `ParameterPoint`, `TargetPoint`, the quantization, `RTree`, and `ParameterList`.
//!
//! The search is a port of `Climate.RTree`, with the same tree and the same order of nodes. A
//! plain nearest search can give a different biome when two parameter points have the same
//! distance to a target. Some points overlap (for example `lush_caves` and `dripstone_caves`),
//! so these ties occur. At a tie, vanilla keeps the result of the last search (`lastResult`), so
//! `RTree::search` takes this result too.

/// `Climate.PARAMETER_COUNT`: temperature, humidity, continentalness, erosion, depth, weirdness,
/// and the offset.
pub const PARAMETER_COUNT: usize = 7;

/// `RTree.CHILDREN_PER_NODE`.
const CHILDREN_PER_NODE: usize = 19;

/// `Climate.quantizeCoord`: the value times 10000 in `float`, then to `long`.
pub fn quantize(value: f32) -> i64 {
	(value * 10000.0f32) as i64
}

/// `Climate.unquantizeCoord`.
pub fn unquantize(value: i64) -> f32 {
	value as f32 / 10000.0f32
}

/// `Climate.Parameter`: a range of quantized values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Parameter {
	pub min: i64,
	pub max: i64,
}

impl Parameter {
	pub const fn new(min: i64, max: i64) -> Self {
		Self {
			min,
			max,
		}
	}

	/// `Parameter.point`.
	pub fn point(value: f32) -> Self {
		Self::span(value, value)
	}

	/// `Parameter.span(float, float)`.
	pub fn span(min: f32, max: f32) -> Self {
		assert!(min <= max, "min > max: {min} {max}");
		Self::new(quantize(min), quantize(max))
	}

	/// `Parameter.span(Parameter, Parameter)`: from the min of `min` to the max of `max`.
	pub fn join(min: Parameter, max: Parameter) -> Self {
		assert!(min.min <= max.max, "min > max: {min:?} {max:?}");
		Self::new(min.min, max.max)
	}

	/// `Parameter.distance`: 0 in the range, else the distance to the nearest end.
	pub fn distance(self, target: i64) -> i64 {
		let above = target.wrapping_sub(self.max);
		let below = self.min.wrapping_sub(target);
		if above > 0 {
			above
		} else {
			below.max(0)
		}
	}

	/// `Parameter.span(Parameter)`: the range that holds both ranges.
	pub fn span_with(self, other: Option<Parameter>) -> Self {
		match other {
			None => self,
			Some(o) => Self::new(self.min.min(o.min), self.max.max(o.max)),
		}
	}
}

/// `Climate.ParameterPoint`: the parameter ranges of one biome entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParameterPoint {
	pub temperature: Parameter,
	pub humidity: Parameter,
	pub continentalness: Parameter,
	pub erosion: Parameter,
	pub depth: Parameter,
	pub weirdness: Parameter,
	pub offset: i64,
}

impl ParameterPoint {
	/// `Climate.parameters(Parameter, ..., float)`.
	pub fn new(temperature: Parameter, humidity: Parameter, continentalness: Parameter, erosion: Parameter, depth: Parameter, weirdness: Parameter, offset: f32) -> Self {
		Self {
			temperature,
			humidity,
			continentalness,
			erosion,
			depth,
			weirdness,
			offset: quantize(offset),
		}
	}

	/// `ParameterPoint.fitness`: the squared distance to a target.
	pub fn fitness(&self, target: &TargetPoint) -> i64 {
		square(self.temperature.distance(target.temperature))
			.wrapping_add(square(self.humidity.distance(target.humidity)))
			.wrapping_add(square(self.continentalness.distance(target.continentalness)))
			.wrapping_add(square(self.erosion.distance(target.erosion)))
			.wrapping_add(square(self.depth.distance(target.depth)))
			.wrapping_add(square(self.weirdness.distance(target.weirdness)))
			.wrapping_add(square(self.offset))
	}

	/// `ParameterPoint.parameterSpace`: the 7 ranges, with the offset as a point.
	pub fn parameter_space(&self) -> [Parameter; PARAMETER_COUNT] {
		[
			self.temperature,
			self.humidity,
			self.continentalness,
			self.erosion,
			self.depth,
			self.weirdness,
			Parameter::new(self.offset, self.offset),
		]
	}
}

/// `Mth.square(long)`.
fn square(value: i64) -> i64 {
	value.wrapping_mul(value)
}

/// `Climate.TargetPoint`: the quantized climate at one position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TargetPoint {
	pub temperature: i64,
	pub humidity: i64,
	pub continentalness: i64,
	pub erosion: i64,
	pub depth: i64,
	pub weirdness: i64,
}

impl TargetPoint {
	/// `Climate.target`: quantize the six router values.
	pub fn new(temperature: f32, humidity: f32, continentalness: f32, erosion: f32, depth: f32, weirdness: f32) -> Self {
		Self {
			temperature: quantize(temperature),
			humidity: quantize(humidity),
			continentalness: quantize(continentalness),
			erosion: quantize(erosion),
			depth: quantize(depth),
			weirdness: quantize(weirdness),
		}
	}

	/// `TargetPoint.toParameterArray`: the six values and an offset of 0.
	pub fn to_parameter_array(&self) -> [i64; PARAMETER_COUNT] {
		[self.temperature, self.humidity, self.continentalness, self.erosion, self.depth, self.weirdness, 0]
	}
}

/// A node of `Climate.RTree`: a leaf (an index in the value list) or a subtree.
#[derive(Debug, Clone)]
enum Node {
	Leaf { space: [Parameter; PARAMETER_COUNT], value: usize },
	SubTree { space: [Parameter; PARAMETER_COUNT], children: Vec<Node> },
}

impl Node {
	fn space(&self) -> &[Parameter; PARAMETER_COUNT] {
		match self {
			Node::Leaf {
				space,
				..
			}
			| Node::SubTree {
				space,
				..
			} => space,
		}
	}

	/// `Node.distance`: the squared distance from the parameter space to a target.
	fn distance(&self, target: &[i64; PARAMETER_COUNT]) -> i64 {
		space_distance(self.space(), target)
	}

	/// `SubTree.search` (and `Leaf.search`): the value index of the nearest leaf. `last` is the
	/// leaf of the last search (each leaf has a different value index, so the index names it).
	/// `leaves` has the parameter space of each leaf by value index.
	fn search(&self, target: &[i64; PARAMETER_COUNT], last: Option<usize>, leaves: &[[Parameter; PARAMETER_COUNT]]) -> usize {
		let children = match self {
			Node::Leaf {
				value,
				..
			} => return *value,
			Node::SubTree {
				children,
				..
			} => children,
		};
		let leaf_distance = |value: usize| space_distance(&leaves[value], target);
		let mut best_distance = match last {
			None => i64::MAX,
			Some(leaf) => leaf_distance(leaf),
		};
		let mut best = last;
		for child in children {
			let child_distance = child.distance(target);
			if best_distance > child_distance {
				let leaf = child.search(target, best, leaves);
				let is_child = matches!(child, Node::Leaf { value, .. } if *value == leaf);
				let distance = if is_child {
					child_distance
				} else {
					leaf_distance(leaf)
				};
				if best_distance > distance {
					best_distance = distance;
					best = Some(leaf);
				}
			}
		}
		best.expect("a subtree with children finds a leaf")
	}
}

/// `Node.distance` of a parameter space.
fn space_distance(space: &[Parameter; PARAMETER_COUNT], target: &[i64; PARAMETER_COUNT]) -> i64 {
	let mut sum = 0i64;
	for i in 0..PARAMETER_COUNT {
		sum = sum.wrapping_add(square(space[i].distance(target[i])));
	}
	sum
}

/// `RTree.buildParameterSpace`: the range of each parameter over the nodes.
fn build_parameter_space(nodes: &[&Node]) -> [Parameter; PARAMETER_COUNT] {
	assert!(!nodes.is_empty(), "SubTree needs at least one child");
	let mut space: [Option<Parameter>; PARAMETER_COUNT] = [None; PARAMETER_COUNT];
	for node in nodes {
		for (i, s) in space.iter_mut().enumerate() {
			*s = Some(node.space()[i].span_with(*s));
		}
	}
	space.map(|s| s.expect("a parameter"))
}

fn sub_tree(children: Vec<Node>) -> Node {
	let refs: Vec<&Node> = children.iter().collect();
	Node::SubTree {
		space: build_parameter_space(&refs),
		children,
	}
}

/// `RTree.comparator`: the middle of one parameter (with Java `long` division), or its absolute
/// value.
fn middle(space: &[Parameter; PARAMETER_COUNT], index: usize, absolute: bool) -> i64 {
	let p = space[index];
	let m = p.min.wrapping_add(p.max) / 2;
	if absolute {
		m.wrapping_abs()
	} else {
		m
	}
}

/// `RTree.sort`: a stable sort by the middle of the parameter `index`, then of the next
/// parameters in a cycle.
fn sort_by_middle<T>(items: &mut [T], space: impl Fn(&T) -> [Parameter; PARAMETER_COUNT], dimensions: usize, index: usize, absolute: bool) {
	items.sort_by(|a, b| {
		let (sa, sb) = (space(a), space(b));
		for i in 0..dimensions {
			let d = (index + i) % dimensions;
			let order = middle(&sa, d, absolute).cmp(&middle(&sb, d, absolute));
			if order.is_ne() {
				return order;
			}
		}
		std::cmp::Ordering::Equal
	});
}

/// `RTree.bucketize`: the size of each bucket (the last bucket can be smaller).
fn bucket_size(count: usize, children_per_node: usize) -> usize {
	let per_node = children_per_node as f64;
	per_node.powf(((count as f64 - 0.01).ln() / per_node.ln()).floor()) as usize
}

/// `RTree.cost`.
fn cost(space: &[Parameter; PARAMETER_COUNT]) -> i64 {
	space.iter().fold(0i64, |sum, p| sum.wrapping_add(p.max.wrapping_sub(p.min).wrapping_abs()))
}

/// `RTree.build`.
fn build(dimensions: usize, mut children: Vec<Node>, children_per_node: usize) -> Node {
	assert!(!children.is_empty(), "Need at least one child to build a node");
	if children.len() == 1 {
		return children.pop().expect("one child");
	}
	if children.len() <= children_per_node {
		children.sort_by_key(|n| {
			let space = n.space();
			(0..dimensions).fold(0i64, |sum, d| sum.wrapping_add(middle(space, d, true)))
		});
		return sub_tree(children);
	}

	// Sort an index list in place for each dimension, as vanilla sorts the child list, and keep
	// the order with the lowest bucket cost.
	let size = bucket_size(children.len(), children_per_node);
	let mut order: Vec<usize> = (0..children.len()).collect();
	let mut best_cost = i64::MAX;
	let mut best: Option<(usize, Vec<usize>)> = None;
	for i in 0..dimensions {
		sort_by_middle(&mut order, |&k| *children[k].space(), dimensions, i, false);
		let mut total = 0i64;
		for bucket in order.chunks(size) {
			let refs: Vec<&Node> = bucket.iter().map(|&k| &children[k]).collect();
			total = total.wrapping_add(cost(&build_parameter_space(&refs)));
		}
		if best_cost > total {
			best_cost = total;
			best = Some((i, order.clone()));
		}
	}
	let (best_index, best_order) = best.expect("a dimension");

	let mut slots: Vec<Option<Node>> = children.into_iter().map(Some).collect();
	let mut buckets: Vec<([Parameter; PARAMETER_COUNT], Vec<Node>)> = best_order
		.chunks(size)
		.map(|bucket| {
			let nodes: Vec<Node> = bucket.iter().map(|&k| slots[k].take().expect("each child once")).collect();
			let refs: Vec<&Node> = nodes.iter().collect();
			(build_parameter_space(&refs), nodes)
		})
		.collect();
	sort_by_middle(&mut buckets, |b| b.0, dimensions, best_index, true);
	sub_tree(buckets.into_iter().map(|(_, nodes)| build(dimensions, nodes, children_per_node)).collect())
}

/// `Climate.RTree`: the search tree of a parameter list.
#[derive(Debug, Clone)]
pub struct RTree {
	root: Node,
	/// The parameter space of each leaf, by value index.
	leaves: Vec<[Parameter; PARAMETER_COUNT]>,
}

impl RTree {
	/// `RTree.create` with 19 children for each node.
	pub fn new(points: &[ParameterPoint]) -> Self {
		Self::with_children_per_node(points, CHILDREN_PER_NODE)
	}

	pub fn with_children_per_node(points: &[ParameterPoint], children_per_node: usize) -> Self {
		assert!(!points.is_empty(), "Need at least one value to build the search tree.");
		let nodes = points
			.iter()
			.enumerate()
			.map(|(value, p)| Node::Leaf {
				space: p.parameter_space(),
				value,
			})
			.collect();
		Self {
			root: build(PARAMETER_COUNT, nodes, children_per_node),
			leaves: points.iter().map(ParameterPoint::parameter_space).collect(),
		}
	}

	/// `RTree.search`: the index of the nearest point. `last` is the index that the last search
	/// gave (vanilla keeps it for each thread), and the search sets it to the new result.
	pub fn search(&self, target: &TargetPoint, last: &mut Option<usize>) -> usize {
		let value = self.root.search(&target.to_parameter_array(), *last, &self.leaves);
		*last = Some(value);
		value
	}
}

/// `Climate.ParameterList`: the parameter points with their values, and the search tree.
#[derive(Debug, Clone)]
pub struct ParameterList<T> {
	values: Vec<(ParameterPoint, T)>,
	index: RTree,
}

impl<T> ParameterList<T> {
	pub fn new(values: Vec<(ParameterPoint, T)>) -> Self {
		let points: Vec<ParameterPoint> = values.iter().map(|(p, _)| *p).collect();
		Self {
			index: RTree::new(&points),
			values,
		}
	}

	pub fn values(&self) -> &[(ParameterPoint, T)] {
		&self.values
	}

	/// `findValue` (the tree search). See `RTree::search` for `last`.
	pub fn find_value(&self, target: &TargetPoint, last: &mut Option<usize>) -> &T {
		&self.values[self.index.search(target, last)].1
	}

	/// `findValueBruteForce`: the first point with the lowest fitness.
	pub fn find_value_brute_force(&self, target: &TargetPoint) -> &T {
		let mut best = &self.values[0];
		let mut best_fitness = best.0.fitness(target);
		for entry in &self.values[1..] {
			let fitness = entry.0.fitness(target);
			if fitness < best_fitness {
				best_fitness = fitness;
				best = entry;
			}
		}
		&best.1
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn quantize_uses_float_math() {
		assert_eq!(quantize(-0.45), -4500);
		assert_eq!(quantize(0.93333334), 9333);
		assert_eq!(quantize(-1.2), -12000);
		assert_eq!(quantize(f32::NAN), 0);
	}

	#[test]
	fn parameter_distance() {
		let p = Parameter::span(-0.5, 0.5);
		assert_eq!(p.distance(0), 0);
		assert_eq!(p.distance(6000), 1000);
		assert_eq!(p.distance(-7000), 2000);
	}

	#[test]
	fn the_tree_finds_the_nearest_point() {
		let mut values = Vec::new();
		for i in 0..200 {
			let t = -1.0 + i as f32 * 0.01;
			let p = ParameterPoint::new(
				Parameter::span(t, t + 0.01),
				Parameter::point(0.0),
				Parameter::point((i % 7) as f32 * 0.1),
				Parameter::point(0.0),
				Parameter::point(0.0),
				Parameter::point(0.0),
				0.0,
			);
			values.push((p, i));
		}
		let list = ParameterList::new(values);
		let mut last = None;
		for k in 0..50 {
			let target = TargetPoint::new(-1.0 + k as f32 * 0.037, 0.0, (k % 5) as f32 * 0.13, 0.0, 0.0, 0.0);
			let want = list.find_value_brute_force(&target);
			let got = list.find_value(&target, &mut last);
			let fitness = |v: &i32| list.values()[*v as usize].0.fitness(&target);
			assert_eq!(fitness(got), fitness(want), "target {target:?}");
		}
	}
}
