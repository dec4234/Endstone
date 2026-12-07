use super::spawn::horizontal_spiral;

const HORIZONTAL_STEP: i32 = 32;
const VERTICAL_STEP: i32 = 64;
const RADIUS: i32 = 6400;

/// Sample columns in vanilla's spiral order, trying heights from the command origin outward.
pub(super) fn locate(names: &[&str], possible: &[&str], [x, y, z]: [i32; 3], min_y: i32, max_y: i32, mut sample: impl FnMut(i32, i32, i32) -> &'static str) -> Option<(&'static str, [i32; 3])> {
	if !names.iter().any(|name| possible.contains(name)) || min_y >= max_y {
		return None;
	}
	let y = y.clamp(min_y + 1, max_y);
	let steps = (y - min_y - 1).max(max_y - y) / VERTICAL_STEP;
	let heights: Vec<_> = std::iter::once(y)
		.chain((1..=steps).flat_map(|step| [y + step * VERTICAL_STEP, y - step * VERTICAL_STEP]))
		.filter(|height| (min_y + 1..=max_y).contains(height))
		.collect();

	for (dx, dz) in horizontal_spiral(RADIUS / HORIZONTAL_STEP) {
		let (x, z) = (x.checked_add(dx * HORIZONTAL_STEP)?, z.checked_add(dz * HORIZONTAL_STEP)?);
		for &y in &heights {
			let name = sample(x >> 2, y >> 2, z >> 2);
			if names.contains(&name) {
				return Some((name, [x, y, z]));
			}
		}
	}
	None
}
