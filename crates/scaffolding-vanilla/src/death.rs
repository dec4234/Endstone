//! The vanilla rules after the death of a player: the death message in the chat and the items
//! on the ground.
//!
//! The core shows the death screen and fires `EntityDeath` and `PlayerRespawn`. It does not
//! send the message to the chat and does not touch the items. `DeathPlugin` does the vanilla
//! part. A minigame can leave it out, or turn off the parts that it does not want.

use scaffolding_core::entity::DroppedItem;
use scaffolding_core::entity::item::PLAYER_DROP_PICKUP_DELAY;
use scaffolding_core::event::EntityDeath;
use scaffolding_core::inventory::slot;
use scaffolding_core::{EntityId, EntityRef, GameContext, ItemStack, Plugin, Priority, Vec3};

/// The vanilla time before an item on the ground despawns: 6000 ticks (5 minutes).
pub const ITEM_LIFETIME_TICKS: u64 = scaffolding_core::entity::item::VANILLA_LIFETIME_TICKS;

/// The vanilla rules after the death of a player.
///
/// - `show_death_messages` (vanilla game rule `show_death_messages`, default true): send the
///   death message (`EntityDeath::message`) to the players in the instance of the death.
/// - `keep_inventory` (vanilla game rule `keep_inventory`, default false): when it is false, the
///   items of the dead player fall on the ground as item entities, and its experience drops as
///   orbs (7 for each level, at most 100), like vanilla.
///
/// Dropped items are core item entities: they despawn after the item lifetime of the instance
/// (`Instance::item_lifetime`), and players can pick them up.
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
				crate::experience::drop_player_experience(ctx, player);
			}
		});
	}
}

/// Take all items of a player (also the cursor and the crafting grid) and drop them at the
/// player as item entities, with the random throw of vanilla (`Player.drop` with
/// `throwRandomly`). Returns the number of item entities.
pub fn drop_inventory(ctx: &mut GameContext, player: scaffolding_core::PlayerId) -> usize {
	let Some(p) = ctx.players.get_mut(player) else { return 0 };
	let inventory = p.inventory_mut();
	let mut items: Vec<ItemStack> = (0..slot::COUNT).filter(|s| *s != slot::CRAFT_RESULT).filter_map(|s| inventory.take(s)).collect();
	items.extend(inventory.set_cursor(None));
	let (instance, eyes) = (p.instance(), p.eye_position());
	let mut random = Random::new(ctx.tick ^ eyes.x.to_bits() ^ eyes.z.to_bits().rotate_left(17));
	let mut dropped = 0;
	for item in items {
		let position = Vec3::new(eyes.x, eyes.y - 0.3, eyes.z);
		let item = DroppedItem::new(item).with_pickup_delay(PLAYER_DROP_PICKUP_DELAY).with_thrower(player);
		if ctx.spawn_item(instance, position, item, throw_velocity(&mut random)).is_some() {
			dropped += 1;
		}
	}
	dropped
}

/// Spawn an item entity (see `GameContext::spawn_item`): it despawns after the item lifetime of
/// the instance, and players can pick it up.
pub fn spawn_item(ctx: &mut GameContext, instance: scaffolding_core::InstanceId, position: Vec3, item: ItemStack, velocity: Vec3) -> Option<EntityId> {
	ctx.spawn_item(instance, position, item, velocity)
}

/// The vanilla random throw: a random direction, up to 0.5 blocks for each tick, and 0.2 up.
fn throw_velocity(random: &mut Random) -> Vec3 {
	let speed = random.next_f64() * 0.5;
	let angle = random.next_f64() * std::f64::consts::TAU;
	Vec3::new(-angle.sin() * speed, 0.2, angle.cos() * speed)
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
