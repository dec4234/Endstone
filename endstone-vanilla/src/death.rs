//! The vanilla rules after the death of a player: the death message in the chat and the items
//! on the ground.
//!
//! The core shows the death screen and fires `EntityDeath` and `PlayerRespawn`. It does not
//! send the message to the chat and does not touch the items. `DeathPlugin` does the vanilla
//! part. A minigame can leave it out, or turn off the parts that it does not want.

use endstone::entity::meta::MetadataValue;
use endstone::event::EntityDeath;
use endstone::inventory::slot;
use endstone::{Entity, EntityBehavior, EntityId, EntityRef, EntityType, GameContext, ItemStack, Plugin, Priority, Vec3};

/// The metadata index of the item of an item entity.
const ITEM_INDEX: u8 = 8;
/// The vanilla time before an item on the ground despawns: 6000 ticks (5 minutes).
pub const ITEM_LIFETIME_TICKS: u64 = 6000;

/// The vanilla rules after the death of a player.
///
/// - `show_death_messages` (vanilla game rule `show_death_messages`, default true): send the
///   death message (`EntityDeath::message`) to the players in the instance of the death.
/// - `keep_inventory` (vanilla game rule `keep_inventory`, default false): when it is false, the
///   items of the dead player fall on the ground as item entities, like vanilla.
///
/// Note: the core has no item pickup yet (the item drop module of milestone 11), so a player
/// cannot pick up the items. They despawn after `ITEM_LIFETIME_TICKS`.
///
/// For instant respawn, set `Instance::immediate_respawn` on each instance.
#[derive(Debug, Clone)]
pub struct DeathPlugin {
	pub show_death_messages: bool,
	pub keep_inventory: bool,
}

impl Default for DeathPlugin {
	fn default() -> Self {
		Self {
			show_death_messages: true,
			keep_inventory: false,
		}
	}
}

impl DeathPlugin {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn show_death_messages(mut self, show: bool) -> Self {
		self.show_death_messages = show;
		self
	}

	pub fn keep_inventory(mut self, keep: bool) -> Self {
		self.keep_inventory = keep;
		self
	}
}

impl Plugin for DeathPlugin {
	fn name(&self) -> &str {
		"vanilla-death"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let rules = self.clone();
		// MONITOR: the other listeners had the last word on the message and the cancel.
		ctx.events.listen::<EntityDeath>().priority(Priority::MONITOR).ignore_cancelled().handle(move |ctx, e| {
			let EntityRef::Player(player) = e.target else { return };
			if rules.show_death_messages
				&& let Some(message) = &e.message
			{
				ctx.players.broadcast_in(e.instance, message.clone());
			}
			if !rules.keep_inventory {
				drop_inventory(ctx, player);
			}
		});
	}
}

/// Take all items of a player (also the cursor and the crafting grid) and drop them at the
/// player as item entities, with the random throw of vanilla (`Player.drop` with
/// `throwRandomly`). Returns the number of item entities.
pub fn drop_inventory(ctx: &mut GameContext, player: endstone::PlayerId) -> usize {
	let Some(p) = ctx.players.get_mut(player) else { return 0 };
	let inventory = p.inventory_mut();
	let mut items: Vec<ItemStack> = (0..slot::COUNT).filter(|s| *s != slot::CRAFT_RESULT).filter_map(|s| inventory.take(s)).collect();
	items.extend(inventory.set_cursor(None));
	let (instance, eyes) = (p.instance(), p.eye_position());
	let mut random = Random::new(ctx.tick ^ eyes.x.to_bits() ^ eyes.z.to_bits().rotate_left(17));
	let mut dropped = 0;
	for item in items {
		let position = Vec3::new(eyes.x, eyes.y - 0.3, eyes.z);
		if spawn_item(ctx, instance, position, item, throw_velocity(&mut random)).is_some() {
			dropped += 1;
		}
	}
	dropped
}

/// Spawn an item entity with physics that despawns after `ITEM_LIFETIME_TICKS`.
pub fn spawn_item(ctx: &mut GameContext, instance: endstone::InstanceId, position: Vec3, item: ItemStack, velocity: Vec3) -> Option<EntityId> {
	let ty = EntityType::from_name("item")?;
	let mut entity = Entity::new(ty, position).with_physics(endstone::entity::Physics::for_type(ty)).with_behavior(Despawn {
		ticks_left: ITEM_LIFETIME_TICKS,
	});
	entity.metadata_mut().set(ITEM_INDEX, MetadataValue::Slot(item.to_slot()));
	entity.set_velocity(velocity);
	ctx.spawn_entity(instance, entity)
}

/// The vanilla random throw: a random direction, up to 0.5 blocks for each tick, and 0.2 up.
fn throw_velocity(random: &mut Random) -> Vec3 {
	let speed = random.next_f64() * 0.5;
	let angle = random.next_f64() * std::f64::consts::TAU;
	Vec3::new(-angle.sin() * speed, 0.2, angle.cos() * speed)
}

/// Removes the entity after a time.
struct Despawn {
	ticks_left: u64,
}

impl EntityBehavior for Despawn {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.ticks_left = self.ticks_left.saturating_sub(1);
		if self.ticks_left == 0 {
			ctx.remove_entity(entity);
		}
	}
}

/// A small random generator (xorshift64*). The throw does not need a good random source.
struct Random(u64);

impl Random {
	fn new(seed: u64) -> Self {
		Self(seed | 1)
	}

	fn next_f64(&mut self) -> f64 {
		self.0 ^= self.0 >> 12;
		self.0 ^= self.0 << 25;
		self.0 ^= self.0 >> 27;
		(self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn throws_are_random_and_in_the_vanilla_range() {
		let mut random = Random::new(42);
		let throws: Vec<Vec3> = (0..100).map(|_| throw_velocity(&mut random)).collect();
		for v in &throws {
			assert_eq!(v.y, 0.2);
			assert!((v.x * v.x + v.z * v.z).sqrt() <= 0.5);
		}
		assert!(throws.windows(2).all(|w| w[0] != w[1]));
	}

	#[test]
	fn defaults_match_vanilla() {
		let rules = DeathPlugin::default();
		assert!(rules.show_death_messages && !rules.keep_inventory);
		assert!(DeathPlugin::new().keep_inventory(true).keep_inventory);
	}
}
