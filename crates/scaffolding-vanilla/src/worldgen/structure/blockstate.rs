//! `BlockState.rotate` and `BlockState.mirror` of vanilla 26.3, for the structure pieces and the
//! structure templates.
//!
//! Vanilla overrides `rotate` and `mirror` in each block class. This module gives the same result
//! from the properties of the state: `facing`, `axis`, `rotation`, `orientation`, the rail
//! `shape`, the stair `shape`, the door `hinge`, and the four side properties (`north`, `east`,
//! `south`, `west`) of fences, panes, walls, vines, multiface blocks, mushroom blocks, tripwires,
//! and redstone wires. The blocks that vanilla does not rotate (fire and chorus plants) are not
//! changed.

use super::{Mirror, Rotation};
use scaffolding_core::instance::block::{block_name, property, with_property};
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// The horizontal directions in clockwise order.
const CLOCKWISE: [&str; 4] = ["north", "east", "south", "west"];

/// The number of quarter turns clockwise of a rotation.
fn quarter_turns(rotation: Rotation) -> usize {
	match rotation {
		Rotation::None => 0,
		Rotation::Clockwise90 => 1,
		Rotation::Clockwise180 => 2,
		Rotation::Counterclockwise90 => 3,
	}
}

/// `Rotation.rotate(Direction)` on a direction name. Up and down do not change.
pub fn rotate_direction(direction: &str, rotation: Rotation) -> &str {
	match CLOCKWISE.iter().position(|d| *d == direction) {
		Some(i) => CLOCKWISE[(i + quarter_turns(rotation)) % 4],
		None => direction,
	}
}

/// `Mirror.mirror(Direction)` on a direction name.
pub fn mirror_direction(direction: &str, mirror: Mirror) -> &str {
	match (mirror, direction) {
		(Mirror::LeftRight, "north") => "south",
		(Mirror::LeftRight, "south") => "north",
		(Mirror::FrontBack, "east") => "west",
		(Mirror::FrontBack, "west") => "east",
		_ => direction,
	}
}

/// `Mirror.getRotation(Direction)`: a half turn if the direction is on the mirrored axis.
fn mirror_rotation(direction: &str, mirror: Mirror) -> Rotation {
	match (mirror, direction) {
		(Mirror::LeftRight, "north" | "south") | (Mirror::FrontBack, "east" | "west") => Rotation::Clockwise180,
		_ => Rotation::None,
	}
}

/// True for the blocks whose class does not override `rotate` and `mirror` although they have
/// side properties.
fn is_fixed(name: &str) -> bool {
	matches!(name, "minecraft:fire" | "minecraft:chorus_plant")
}

/// The rail shape after a rotation (`BaseRailBlock.rotate`).
fn rotate_rail(shape: &str, rotation: Rotation) -> String {
	if shape == "north_south" || shape == "east_west" {
		return if quarter_turns(rotation) % 2 == 1 {
			if shape == "north_south" {
				"east_west"
			} else {
				"north_south"
			}
			.to_string()
		} else {
			shape.to_string()
		};
	}
	if let Some(direction) = shape.strip_prefix("ascending_") {
		return format!("ascending_{}", rotate_direction(direction, rotation));
	}
	match shape.split_once('_') {
		Some((a, b)) => curve(rotate_direction(a, rotation), rotate_direction(b, rotation)),
		None => shape.to_string(),
	}
}

/// The rail shape after a mirror (`BaseRailBlock.mirror`).
fn mirror_rail(shape: &str, mirror: Mirror) -> String {
	if shape == "north_south" || shape == "east_west" {
		return shape.to_string();
	}
	if let Some(direction) = shape.strip_prefix("ascending_") {
		return format!("ascending_{}", mirror_direction(direction, mirror));
	}
	match shape.split_once('_') {
		Some((a, b)) => curve(mirror_direction(a, mirror), mirror_direction(b, mirror)),
		None => shape.to_string(),
	}
}

/// The name of a curved rail shape from its two directions (`south_east`, `south_west`,
/// `north_west`, `north_east`).
fn curve(a: &str, b: &str) -> String {
	let (z, x) = if a == "north" || a == "south" {
		(a, b)
	} else {
		(b, a)
	};
	format!("{z}_{x}")
}

/// Move the side properties (`north`, `east`, `south`, `west`) of a state with `map`.
fn map_sides(state: i32, map: impl Fn(&str) -> &'static str) -> i32 {
	let values: Vec<(&str, &'static str)> = CLOCKWISE.iter().filter_map(|side| property(state, side).map(|v| (*side, v))).collect();
	if values.len() != 4 {
		return state;
	}
	let mut out = state;
	for (side, value) in values {
		out = with_property(out, map(side), value).unwrap_or(out);
	}
	out
}

/// The static name of a direction.
fn static_direction(direction: &str) -> &'static str {
	match direction {
		"north" => "north",
		"east" => "east",
		"south" => "south",
		"west" => "west",
		"up" => "up",
		_ => "down",
	}
}

/// `BlockState.rotate(rotation)`.
pub fn rotate_state(state: i32, rotation: Rotation) -> i32 {
	if rotation == Rotation::None {
		return state;
	}
	let key = (state, quarter_turns(rotation) as u8);
	if let Some(cached) = cache().read().unwrap_or_else(|e| e.into_inner()).get(&key) {
		return *cached;
	}
	let out = rotate_uncached(state, rotation);
	cache().write().unwrap_or_else(|e| e.into_inner()).insert(key, out);
	out
}

/// The rotated and mirrored states that were already computed: the key is the state and 1 to 3
/// for the rotations, 4 and 5 for the mirrors.
fn cache() -> &'static RwLock<HashMap<(i32, u8), i32>> {
	static CACHE: OnceLock<RwLock<HashMap<(i32, u8), i32>>> = OnceLock::new();
	CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn rotate_uncached(state: i32, rotation: Rotation) -> i32 {
	let Some(name) = block_name(state) else { return state };
	if is_fixed(name) {
		return state;
	}
	let mut out = state;
	if let Some(facing) = property(out, "facing") {
		out = with_property(out, "facing", rotate_direction(facing, rotation)).unwrap_or(out);
	}
	if let Some(axis) = property(out, "axis")
		&& quarter_turns(rotation) % 2 == 1
	{
		let new = match axis {
			"x" => "z",
			"z" => "x",
			other => other,
		};
		out = with_property(out, "axis", new).unwrap_or(out);
	}
	if let Some(value) = property(out, "rotation").and_then(|v| v.parse::<usize>().ok()) {
		let new = (value + quarter_turns(rotation) * 4) % 16;
		out = with_property(out, "rotation", &new.to_string()).unwrap_or(out);
	}
	if let Some(orientation) = property(out, "orientation")
		&& let Some((front, top)) = orientation.split_once('_')
	{
		let new = format!("{}_{}", rotate_direction(front, rotation), rotate_direction(top, rotation));
		out = with_property(out, "orientation", &new).unwrap_or(out);
	}
	if name.ends_with("rail")
		&& let Some(shape) = property(out, "shape")
	{
		out = with_property(out, "shape", &rotate_rail(shape, rotation)).unwrap_or(out);
	}
	map_sides(out, |side| static_direction(rotate_direction(side, rotation)))
}

/// `BlockState.mirror(mirror)`.
pub fn mirror_state(state: i32, mirror: Mirror) -> i32 {
	if mirror == Mirror::None {
		return state;
	}
	let key = (
		state,
		if mirror == Mirror::LeftRight {
			4
		} else {
			5
		},
	);
	if let Some(cached) = cache().read().unwrap_or_else(|e| e.into_inner()).get(&key) {
		return *cached;
	}
	let out = mirror_uncached(state, mirror);
	cache().write().unwrap_or_else(|e| e.into_inner()).insert(key, out);
	out
}

fn mirror_uncached(state: i32, mirror: Mirror) -> i32 {
	let Some(name) = block_name(state) else { return state };
	if is_fixed(name) {
		return state;
	}
	if let Some(facing) = property(state, "facing") {
		let mut out = rotate_state(state, mirror_rotation(facing, mirror));
		if name.ends_with("_stairs")
			&& mirror_rotation(facing, mirror) == Rotation::Clockwise180
			&& let Some(shape) = property(state, "shape")
		{
			// `StairBlock.mirror`: the left and right corners swap on a left-right mirror. On a
			// front-back mirror only the outer corners swap.
			let new = match (mirror, shape) {
				(_, "outer_left") => "outer_right",
				(_, "outer_right") => "outer_left",
				(Mirror::LeftRight, "inner_left") => "inner_right",
				(Mirror::LeftRight, "inner_right") => "inner_left",
				(_, other) => other,
			};
			out = with_property(out, "shape", new).unwrap_or(out);
		}
		if name.ends_with("_door")
			&& let Some(hinge) = property(out, "hinge")
		{
			out = with_property(
				out,
				"hinge",
				if hinge == "left" {
					"right"
				} else {
					"left"
				},
			)
			.unwrap_or(out);
		}
		return out;
	}
	if let Some(value) = property(state, "rotation").and_then(|v| v.parse::<i32>().ok()) {
		// `Mirror.mirror(rotation, 16)`.
		let r = if value > 8 {
			value - 16
		} else {
			value
		};
		let new = match mirror {
			Mirror::FrontBack => (16 - r).rem_euclid(16),
			_ => (8 - r).rem_euclid(16),
		};
		return with_property(state, "rotation", &new.to_string()).unwrap_or(state);
	}
	if let Some(orientation) = property(state, "orientation")
		&& let Some((front, top)) = orientation.split_once('_')
	{
		let new = format!("{}_{}", mirror_direction(front, mirror), mirror_direction(top, mirror));
		return with_property(state, "orientation", &new).unwrap_or(state);
	}
	if name.ends_with("rail")
		&& let Some(shape) = property(state, "shape")
	{
		return with_property(state, "shape", &mirror_rail(shape, mirror)).unwrap_or(state);
	}
	map_sides(state, |side| static_direction(mirror_direction(side, mirror)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::{parse_state, state_string};

	fn s(text: &str) -> i32 {
		parse_state(text).unwrap()
	}

	fn name(state: i32) -> String {
		state_string(state).unwrap()
	}

	#[test]
	fn states_rotate_and_mirror_as_in_vanilla() {
		assert_eq!(rotate_state(s("oak_stairs[facing=north]"), Rotation::Clockwise90), s("oak_stairs[facing=east]"));
		assert_eq!(rotate_state(s("oak_log[axis=x]"), Rotation::Counterclockwise90), s("oak_log[axis=z]"));
		assert_eq!(rotate_state(s("oak_fence[north=true]"), Rotation::Clockwise90), s("oak_fence[east=true]"));
		assert_eq!(rotate_state(s("rail[shape=ascending_east]"), Rotation::Clockwise90), s("rail[shape=ascending_south]"));
		assert_eq!(rotate_state(s("rail[shape=south_east]"), Rotation::Clockwise90), s("rail[shape=south_west]"));
		assert_eq!(rotate_state(s("rail[shape=north_west]"), Rotation::Counterclockwise90), s("rail[shape=south_west]"));
		assert_eq!(rotate_state(s("oak_sign[rotation=14]"), Rotation::Clockwise90), s("oak_sign[rotation=2]"));
		assert_eq!(rotate_state(s("jigsaw[orientation=north_up]"), Rotation::Clockwise180), s("jigsaw[orientation=south_up]"));
		let stairs = s("oak_stairs[facing=north,shape=inner_left]");
		assert_eq!(name(mirror_state(stairs, Mirror::LeftRight)), name(s("oak_stairs[facing=south,shape=inner_right]")));
		assert_eq!(mirror_state(stairs, Mirror::FrontBack), stairs);
		let east = s("oak_stairs[facing=east,shape=inner_left]");
		assert_eq!(mirror_state(east, Mirror::FrontBack), s("oak_stairs[facing=west,shape=inner_left]"));
		assert_eq!(mirror_state(s("oak_door[facing=north,hinge=left]"), Mirror::FrontBack), s("oak_door[facing=north,hinge=right]"));
		assert_eq!(mirror_state(s("rail[shape=south_east]"), Mirror::LeftRight), s("rail[shape=north_east]"));
		assert_eq!(mirror_state(s("oak_sign[rotation=3]"), Mirror::FrontBack), s("oak_sign[rotation=13]"));
		assert_eq!(mirror_state(s("vine[north=true]"), Mirror::LeftRight), s("vine[south=true]"));
	}
}
