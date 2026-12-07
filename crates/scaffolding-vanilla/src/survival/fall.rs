//! Fall damage, from `EntityLand`.
//!
//! The vanilla rule: `ceil((fall_distance - safe_fall_distance) * multiplier)` damage, with a
//! safe fall distance of 3 blocks (1 more for each level of jump boost). The block under the
//! feet changes the multiplier: hay bales and honey blocks 0.2, beds 0.5, slime blocks 0 (if the
//! target does not sneak). A landing in water and slow falling give no damage. Some mobs take no
//! fall damage (the vanilla tag `fall_damage_immune`).

use crate::effects::{self, EffectType};
use crate::survival::environment::is_water;
use scaffolding_core::entity::damage::DamageSource;
use scaffolding_core::event::EntityLand;
use scaffolding_core::instance::block::block_name;
use scaffolding_core::{BlockPos, EntityRef, EntityType, GameContext, InstanceId, Priority, Vec3};

/// The safe fall distance of players and most mobs (the `safe_fall_distance` attribute).
pub const SAFE_FALL_DISTANCE: f64 = 3.0;

/// The fall distance has small errors (it adds the moves of many packets), so a fall of exactly
/// 10 blocks can be 10.000000001 blocks. The damage ignores an error smaller than this.
const ROUNDING: f64 = 1e-6;

/// The damage of a fall, before the `EntityDamage` listeners.
pub fn fall_damage(fall_distance: f64, safe_fall_distance: f64, multiplier: f64) -> f32 {
	let damage = ((fall_distance - safe_fall_distance) * multiplier - ROUNDING).ceil();
	damage.max(0.0) as f32
}

/// The vanilla mobs that take no fall damage (the `fall_damage_immune` entity type tag).
pub fn is_fall_damage_immune(entity_type: EntityType) -> bool {
	matches!(
		entity_type.name().trim_start_matches("minecraft:"),
		"allay"
			| "bat"
			| "bee"
			| "blaze"
			| "breeze"
			| "cat"
			| "chicken"
			| "ender_dragon"
			| "ghast"
			| "happy_ghast"
			| "iron_golem"
			| "magma_cube"
			| "ocelot"
			| "parrot"
			| "phantom"
			| "shulker"
			| "snow_golem"
			| "vex"
			| "wither"
	)
}

/// The damage multiplier of the block under the feet.
fn block_multiplier(ctx: &GameContext, instance: InstanceId, position: Vec3, sneaking: bool) -> f64 {
	let Some(world) = ctx.instances.get(instance) else { return 1.0 };
	// Vanilla uses the block 0.2 under the feet (`getOnPos`).
	let below = world.get_block(BlockPos::containing(position.x, position.y - 0.2, position.z));
	let name = below.and_then(block_name).unwrap_or("").trim_start_matches("minecraft:");
	match name {
		"hay_block" | "honey_block" => 0.2,
		"slime_block" if !sneaking => 0.0,
		n if n.ends_with("_bed") => 0.5,
		_ => 1.0,
	}
}

/// True if the feet are in water: the water stops the fall.
fn in_water(ctx: &GameContext, instance: InstanceId, position: Vec3) -> bool {
	ctx.instances
		.get(instance)
		.and_then(|i| i.get_block(BlockPos::containing(position.x, position.y, position.z)))
		.is_some_and(is_water)
}

pub(crate) fn listen(ctx: &mut GameContext) {
	// LOW: a plugin at NORMAL can still cancel the damage in EntityDamage.
	ctx.events.listen::<EntityLand>().priority(Priority::LOW).handle(|ctx, e| {
		let (position, sneaking, entity_type) = match e.target {
			EntityRef::Player(id) => {
				let Some(p) = ctx.players.get(id) else { return };
				(p.position, p.is_sneaking(), EntityType::player())
			}
			EntityRef::Entity(id) => {
				let Some(entity) = ctx.entities.get(id).filter(|e| e.health().is_some()) else { return };
				(entity.position(), false, entity.entity_type())
			}
		};
		if is_fall_damage_immune(entity_type) || effects::has_effect(ctx, e.target, EffectType::SLOW_FALLING) || in_water(ctx, e.instance, position) {
			return;
		}
		let safe = SAFE_FALL_DISTANCE + effects::amplifier(ctx, e.target, EffectType::JUMP_BOOST).map_or(0.0, |a| a as f64 + 1.0);
		let damage = fall_damage(e.fall_distance, safe, block_multiplier(ctx, e.instance, position, sneaking));
		if damage > 0.0 {
			ctx.damage(e.target, damage, DamageSource::fall());
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vanilla_fall_damage() {
		assert_eq!(fall_damage(10.0, 3.0, 1.0), 7.0);
		assert_eq!(fall_damage(10.000000001, 3.0, 1.0), 7.0, "a rounding error");
		assert_eq!(fall_damage(3.0, 3.0, 1.0), 0.0);
		assert_eq!(fall_damage(3.5, 3.0, 1.0), 1.0);
		assert_eq!(fall_damage(23.0, 3.0, 0.2), 4.0, "hay bale");
		assert_eq!(fall_damage(10.0, 5.0, 1.0), 5.0, "jump boost II");
		assert_eq!(fall_damage(1.0, 3.0, 1.0), 0.0);
	}

	#[test]
	fn immune_mobs() {
		assert!(is_fall_damage_immune(EntityType::from_name("chicken").unwrap()));
		assert!(!is_fall_damage_immune(EntityType::from_name("zombie").unwrap()));
		assert!(!is_fall_damage_immune(EntityType::player()));
	}
}
