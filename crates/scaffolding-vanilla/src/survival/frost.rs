//! Frost Walker: boots with Frost Walker freeze the still water around a player or a mob on the
//! ground into frosted ice, and the ice melts again.
//!
//! The rules are the vanilla `replace_disk` effect of the enchantment: a disk of radius 2 + the
//! level (at most 16) one block below the feet. Only water sources with air above them freeze.
//! Each frosted ice block ages after 3 to 6 seconds, then every 1 to 2 seconds with a chance of
//! 1 in 3 (or always with fewer than 4 frosted ice neighbors), and becomes water after age 3. The
//! light level is not checked, so ice also melts in the dark.

use crate::effects::attachments;
use crate::enchantment;
use crate::survival::environment::armor;
use scaffolding_core::entity::EquipmentSlot;
use scaffolding_core::entity::ai::Random;
use scaffolding_core::instance::block::{block_name, default_state, property, with_property};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::{BlockPos, EntityRef, GameContext, InstanceId, Vec3};
use std::collections::HashMap;

/// The frosted ice that waits to age: the tick of the next step of each block.
#[derive(Debug, Default)]
pub struct FrostedIce {
	blocks: HashMap<(InstanceId, BlockPos), u64>,
}

impl FrostedIce {
	/// The number of frosted ice blocks that wait to melt.
	pub fn len(&self) -> usize {
		self.blocks.len()
	}

	pub fn is_empty(&self) -> bool {
		self.blocks.is_empty()
	}
}

/// The last block position of a target, so the ice forms only when the target moves.
#[derive(Debug, Clone, Copy)]
struct LastFrostPos(BlockPos);

fn is_still_water(state: i32) -> bool {
	block_name(state) == Some("minecraft:water") && property(state, "level") == Some("0")
}

fn is_frosted_ice(state: i32) -> bool {
	block_name(state) == Some("minecraft:frosted_ice")
}

/// Freeze the water around the targets that moved, and melt the ice that is due.
pub(crate) fn tick(ctx: &mut GameContext) {
	let mut walkers: Vec<(EntityRef, InstanceId, Vec3)> = Vec::new();
	for (id, p) in ctx.players.iter() {
		if !p.is_dead() && p.on_ground && p.vehicle().is_none() && p.game_mode != GameMode::Spectator {
			walkers.push((id.into(), p.instance(), p.position));
		}
	}
	for (id, e) in ctx.entities.iter() {
		if e.on_ground() && e.health().is_some_and(|h| !h.is_dead()) && e.equipment().get(EquipmentSlot::Feet).is_some() {
			walkers.push((id.into(), e.instance(), e.position()));
		}
	}
	for (target, instance, position) in walkers {
		let level = armor(ctx, target, EquipmentSlot::Feet).map_or(0, |boots| enchantment::level(boots, enchantment::FROST_WALKER));
		if level <= 0 {
			continue;
		}
		let feet = BlockPos::containing(position.x, position.y, position.z);
		if attachments(ctx, target).and_then(|a| a.get::<LastFrostPos>()).is_some_and(|last| last.0 == feet) {
			continue;
		}
		if let Some(a) = crate::effects::attachments_mut(ctx, target) {
			a.insert(LastFrostPos(feet));
		}
		freeze(ctx, instance, position, (2 + level).min(16));
	}
	melt(ctx);
}

/// The vanilla `replace_disk` of Frost Walker: the water sources with air above them, one block
/// below the feet, in a disk of `radius`, become frosted ice.
pub fn freeze(ctx: &mut GameContext, instance: InstanceId, position: Vec3, radius: i32) {
	let Some(ice) = default_state("frosted_ice") else { return };
	let Some(world) = ctx.instances.get_mut(instance) else { return };
	let center = BlockPos::containing(position.x, position.y - 1.0, position.z);
	let radius_sq = (radius as f64).powi(2);
	let mut random = Random::from_counter();
	let mut placed = Vec::new();
	for x in center.x - radius..=center.x + radius {
		for z in center.z - radius..=center.z + radius {
			let pos = BlockPos::new(x, center.y, z);
			// Vanilla `closerToCenterThan`: the distance from the middle of the block.
			let (dx, dy, dz) = (x as f64 + 0.5 - position.x, center.y as f64 + 0.5 - position.y, z as f64 + 0.5 - position.z);
			if dx * dx + dy * dy + dz * dz >= radius_sq {
				continue;
			}
			let above_air = world.get_block(BlockPos::new(x, center.y + 1, z)).is_some_and(|s| block_name(s) == Some("minecraft:air"));
			if above_air && world.get_block(pos).is_some_and(is_still_water) && world.set_block(pos, ice) {
				placed.push(pos);
			}
		}
	}
	let tick = ctx.tick;
	let frosted = ctx.resources.get_or_insert_with(FrostedIce::default);
	for pos in placed {
		frosted.blocks.insert((instance, pos), tick + 60 + random.below(61) as u64);
	}
}

fn melt(ctx: &mut GameContext) {
	let tick = ctx.tick;
	let Some(frosted) = ctx.resources.get_mut::<FrostedIce>() else { return };
	let due: Vec<(InstanceId, BlockPos)> = frosted.blocks.iter().filter(|(_, at)| **at <= tick).map(|(key, _)| *key).collect();
	if due.is_empty() {
		return;
	}
	let mut random = Random::from_counter();
	let mut next: Vec<((InstanceId, BlockPos), Option<u64>)> = Vec::new();
	for (instance, pos) in due {
		let Some(world) = ctx.instances.get_mut(instance) else {
			next.push(((instance, pos), None));
			continue;
		};
		let Some(state) = world.get_block(pos).filter(|s| is_frosted_ice(*s)) else {
			next.push(((instance, pos), None));
			continue;
		};
		let neighbors = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
			.into_iter()
			.filter(|(x, y, z)| world.get_block(BlockPos::new(pos.x + x, pos.y + y, pos.z + z)).is_some_and(is_frosted_ice))
			.count();
		if random.below(3) == 0 || neighbors < 4 {
			let age: u8 = property(state, "age").and_then(|a| a.parse().ok()).unwrap_or(0);
			if age < 3 {
				if let Some(older) = with_property(state, "age", &(age + 1).to_string()) {
					world.set_block(pos, older);
				}
			} else {
				if let Some(water) = default_state("water") {
					world.set_block(pos, water);
				}
				next.push(((instance, pos), None));
				continue;
			}
		}
		next.push(((instance, pos), Some(tick + 20 + random.below(21) as u64)));
	}
	let Some(frosted) = ctx.resources.get_mut::<FrostedIce>() else { return };
	for (key, at) in next {
		match at {
			Some(at) => {
				frosted.blocks.insert(key, at);
			}
			None => {
				frosted.blocks.remove(&key);
			}
		}
	}
}
