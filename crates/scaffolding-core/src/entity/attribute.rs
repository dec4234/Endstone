//! The IDs of the built-in `minecraft:attribute` registry (26.3), for Update Attributes.
//!
//! The core sends the max health (`MAX_HEALTH`). Other plugins send the other attributes, for
//! example the movement speed of the effects in `scaffolding-vanilla`.

pub const AIR_DRAG_MODIFIER: i32 = 0;
pub const ARMOR: i32 = 1;
pub const ARMOR_TOUGHNESS: i32 = 2;
pub const ATTACK_DAMAGE: i32 = 3;
pub const ATTACK_KNOCKBACK: i32 = 4;
pub const ATTACK_SPEED: i32 = 5;
pub const BELOW_NAME_DISTANCE: i32 = 6;
pub const BLOCK_BREAK_SPEED: i32 = 7;
pub const BLOCK_INTERACTION_RANGE: i32 = 8;
pub const BOUNCINESS: i32 = 9;
pub const BURNING_TIME: i32 = 10;
pub const CAMERA_DISTANCE: i32 = 11;
pub const EXPLOSION_KNOCKBACK_RESISTANCE: i32 = 12;
pub const ENTITY_INTERACTION_RANGE: i32 = 13;
pub const FALL_DAMAGE_MULTIPLIER: i32 = 14;
pub const FLYING_SPEED: i32 = 15;
pub const FOLLOW_RANGE: i32 = 16;
pub const FRICTION_MODIFIER: i32 = 17;
pub const GRAVITY: i32 = 18;
pub const JUMP_STRENGTH: i32 = 19;
pub const KNOCKBACK_RESISTANCE: i32 = 20;
pub const LUCK: i32 = 21;
pub const MAX_ABSORPTION: i32 = 22;
pub const MAX_HEALTH: i32 = 23;
pub const MINING_EFFICIENCY: i32 = 24;
pub const MOVEMENT_EFFICIENCY: i32 = 25;
pub const MOVEMENT_SPEED: i32 = 26;
pub const NAME_TAG_DISTANCE: i32 = 27;
pub const OXYGEN_BONUS: i32 = 28;
pub const SAFE_FALL_DISTANCE: i32 = 29;
pub const SCALE: i32 = 30;
pub const SNEAKING_SPEED: i32 = 31;
pub const SPAWN_REINFORCEMENTS: i32 = 32;
pub const STEP_HEIGHT: i32 = 33;
pub const SUBMERGED_MINING_SPEED: i32 = 34;
pub const SWEEPING_DAMAGE_RATIO: i32 = 35;
pub const TEMPT_RANGE: i32 = 36;
pub const WATER_MOVEMENT_EFFICIENCY: i32 = 37;
pub const WAYPOINT_TRANSMIT_RANGE: i32 = 38;
pub const WAYPOINT_RECEIVE_RANGE: i32 = 39;

/// The names of the attributes with no namespace, in ID order.
pub const NAMES: [&str; 40] = [
	"air_drag_modifier",
	"armor",
	"armor_toughness",
	"attack_damage",
	"attack_knockback",
	"attack_speed",
	"below_name_distance",
	"block_break_speed",
	"block_interaction_range",
	"bounciness",
	"burning_time",
	"camera_distance",
	"explosion_knockback_resistance",
	"entity_interaction_range",
	"fall_damage_multiplier",
	"flying_speed",
	"follow_range",
	"friction_modifier",
	"gravity",
	"jump_strength",
	"knockback_resistance",
	"luck",
	"max_absorption",
	"max_health",
	"mining_efficiency",
	"movement_efficiency",
	"movement_speed",
	"name_tag_distance",
	"oxygen_bonus",
	"safe_fall_distance",
	"scale",
	"sneaking_speed",
	"spawn_reinforcements",
	"step_height",
	"submerged_mining_speed",
	"sweeping_damage_ratio",
	"tempt_range",
	"water_movement_efficiency",
	"waypoint_transmit_range",
	"waypoint_receive_range",
];

/// The ID of an attribute, for example `"minecraft:movement_speed"` or `"luck"`.
pub fn by_name(name: &str) -> Option<i32> {
	let name = name.strip_prefix("minecraft:").unwrap_or(name);
	NAMES.iter().position(|n| *n == name).map(|i| i as i32)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ids() {
		assert_eq!(by_name("minecraft:max_health"), Some(MAX_HEALTH));
		assert_eq!(MAX_HEALTH, 23);
		assert_eq!(by_name("movement_speed"), Some(26));
		assert_eq!(by_name("nothing"), None);
	}
}
