//! Item entities: stacks of items on the ground.
//!
//! An item entity is an `Entity` of the `minecraft:item` type with a `DroppedItem`. Make one
//! with `GameContext::spawn_item`, or with `Entity::new_item` and `GameContext::spawn_entity`.
//! A player drop (`PlayerDropItem`) makes one too.
//!
//! Each tick, the server makes the item older and makes its pickup delay smaller. When the age
//! gets to the lifetime, the server removes the item. A player who touches an item with no
//! pickup delay picks it up (`PlayerPickupItem`).
//!
//! Item entities near each other merge into one stack, as vanilla does: the items of the smaller
//! stack go into the larger stack (up to the max stack size). Only items with the same item and
//! components, the same lifetime and a pickup delay other than `NO_PICKUP` merge. Turn it off
//! for one item with `DroppedItem::with_merge`, or for an instance with `Instance::merge_items`.
//!
//! An `item` entity with no `DroppedItem` (from `Entity::new`) shows its metadata only: it does
//! not despawn and players cannot pick it up.

use super::meta::MetadataValue;
use crate::item::ItemStack;
use crate::player::PlayerId;

/// The metadata index of the item of an item entity (Slot).
pub const ITEM_INDEX: u8 = 8;
/// The vanilla time before an item on the ground despawns: 6000 ticks (5 minutes).
pub const VANILLA_LIFETIME_TICKS: u64 = 6000;
/// The vanilla pickup delay of an item that a player drops or throws, in ticks.
pub const PLAYER_DROP_PICKUP_DELAY: u32 = 40;
/// The vanilla pickup delay of other items (for example block drops), in ticks.
pub const DEFAULT_PICKUP_DELAY: u32 = 10;
/// A pickup delay that does not decrease: players cannot pick up the item.
pub const NO_PICKUP: u32 = u32::MAX;

pub(super) fn render_stack(stack: &ItemStack) -> MetadataValue {
	let mut slot = stack.to_slot();
	let count = stack.count();
	let capacity = stack.max_stack_size();
	// The client adds copies at counts 2, 17, 33 and 49. Reach the higher
	// tiers sooner based on how full the stack is, including small-capacity items.
	let render_count = match count {
		1 => 1,
		_ if count * 2 > capacity => 49,
		_ if count * 4 > capacity => 33,
		_ if count * 8 > capacity => 17,
		_ => 2,
	};
	slot.item_count.0 = count.max(render_count);
	MetadataValue::Slot(slot)
}

/// How long an item stays on the ground before it despawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemLifetime {
	/// The item despawns after this number of ticks. 0 removes it in the tick of its spawn, so
	/// no player sees it.
	Ticks(u64),
	/// The item never despawns.
	Never,
}

impl ItemLifetime {
	/// The vanilla lifetime: 6000 ticks (5 minutes).
	pub const VANILLA: Self = Self::Ticks(VANILLA_LIFETIME_TICKS);
	/// The item despawns at once.
	pub const IMMEDIATE: Self = Self::Ticks(0);

	/// A lifetime from a signed tick count, as in a config file: a negative value (for example
	/// -1) means `Never`.
	pub fn from_ticks(ticks: i64) -> Self {
		u64::try_from(ticks).map_or(Self::Never, Self::Ticks)
	}

	/// The number of ticks, or `None` for `Never`.
	pub fn ticks(self) -> Option<u64> {
		match self {
			Self::Ticks(t) => Some(t),
			Self::Never => None,
		}
	}

	/// True if an item of this age must despawn.
	pub fn is_expired(self, age: u64) -> bool {
		self.ticks().is_some_and(|t| age >= t)
	}
}

impl Default for ItemLifetime {
	fn default() -> Self {
		Self::VANILLA
	}
}

impl From<u64> for ItemLifetime {
	fn from(ticks: u64) -> Self {
		Self::Ticks(ticks)
	}
}

/// `None` means `Never`.
impl From<Option<u64>> for ItemLifetime {
	fn from(ticks: Option<u64>) -> Self {
		ticks.map_or(Self::Never, Self::Ticks)
	}
}

/// The state of an item entity: the stack, the pickup delay, the age and the lifetime.
#[derive(Debug, Clone)]
pub struct DroppedItem {
	pub(crate) stack: ItemStack,
	pub(crate) pickup_delay: u32,
	/// `None` until the spawn: then the instance default (`Instance::item_lifetime`).
	pub(crate) lifetime: Option<ItemLifetime>,
	pub(crate) age: u64,
	pub(crate) thrower: Option<PlayerId>,
	pub(crate) merge: bool,
}

impl DroppedItem {
	/// An item with `DEFAULT_PICKUP_DELAY` and the lifetime of its instance.
	pub fn new(stack: ItemStack) -> Self {
		Self {
			stack,
			pickup_delay: DEFAULT_PICKUP_DELAY,
			lifetime: None,
			age: 0,
			thrower: None,
			merge: true,
		}
	}

	/// The ticks before a player can pick up the item. `NO_PICKUP` stops all pickups.
	pub fn with_pickup_delay(mut self, ticks: u32) -> Self {
		self.pickup_delay = ticks;
		self
	}

	/// The lifetime of this item. Without it, the item gets `Instance::item_lifetime`.
	pub fn with_lifetime(mut self, lifetime: impl Into<ItemLifetime>) -> Self {
		self.lifetime = Some(lifetime.into());
		self
	}

	/// The player who dropped the item.
	pub fn with_thrower(mut self, player: PlayerId) -> Self {
		self.thrower = Some(player);
		self
	}

	/// Let this item merge with item entities near it (the default is true).
	pub fn with_merge(mut self, merge: bool) -> Self {
		self.merge = merge;
		self
	}

	/// True if this item can merge with item entities near it. See `with_merge`.
	pub fn merges(&self) -> bool {
		self.merge
	}

	/// See `with_merge`.
	pub fn set_merge(&mut self, merge: bool) {
		self.merge = merge;
	}

	/// The items on the ground. Use `Entity::set_item_stack` to change them.
	pub fn stack(&self) -> &ItemStack {
		&self.stack
	}

	pub fn pickup_delay(&self) -> u32 {
		self.pickup_delay
	}

	/// See `with_pickup_delay`.
	pub fn set_pickup_delay(&mut self, ticks: u32) {
		self.pickup_delay = ticks;
	}

	/// The lifetime. `None` before the spawn if `with_lifetime` was not used: the item then gets
	/// the lifetime of its instance.
	pub fn lifetime(&self) -> Option<ItemLifetime> {
		self.lifetime
	}

	/// Change the lifetime. The age does not change, so a lifetime less than the age removes the
	/// item in the next tick.
	pub fn set_lifetime(&mut self, lifetime: impl Into<ItemLifetime>) {
		self.lifetime = Some(lifetime.into());
	}

	/// The number of ticks on the ground.
	pub fn age(&self) -> u64 {
		self.age
	}

	pub fn set_age(&mut self, age: u64) {
		self.age = age;
	}

	pub fn thrower(&self) -> Option<PlayerId> {
		self.thrower
	}

	pub fn set_thrower(&mut self, player: Option<PlayerId>) {
		self.thrower = player;
	}

	/// True if this item can take or give items in a merge now: merge is on, players can pick it
	/// up some time, it is not expired, and the stack is not full.
	pub(crate) fn can_merge(&self, instance_default: ItemLifetime) -> bool {
		self.merge && self.pickup_delay != NO_PICKUP && !self.lifetime.unwrap_or(instance_default).is_expired(self.age) && self.stack.count() > 0 && self.stack.count() < self.stack.max_stack_size()
	}

	/// One tick: true if the item must despawn now. Else the age and the pickup delay change.
	pub(crate) fn tick(&mut self, instance_default: ItemLifetime) -> bool {
		if self.lifetime.unwrap_or(instance_default).is_expired(self.age) {
			return true;
		}
		self.age += 1;
		if self.pickup_delay != NO_PICKUP {
			self.pickup_delay = self.pickup_delay.saturating_sub(1);
		}
		false
	}
}

impl From<ItemStack> for DroppedItem {
	fn from(stack: ItemStack) -> Self {
		Self::new(stack)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn stone() -> ItemStack {
		ItemStack::of("stone").unwrap()
	}

	#[test]
	fn lifetime_from_ticks() {
		assert_eq!(ItemLifetime::from_ticks(-1), ItemLifetime::Never);
		assert_eq!(ItemLifetime::from_ticks(0), ItemLifetime::IMMEDIATE);
		assert_eq!(ItemLifetime::from_ticks(6000), ItemLifetime::VANILLA);
		assert_eq!(ItemLifetime::from(None), ItemLifetime::Never);
		assert_eq!(ItemLifetime::default(), ItemLifetime::VANILLA);
	}

	#[test]
	fn zero_lifetime_despawns_in_the_first_tick() {
		let mut item = DroppedItem::new(stone()).with_lifetime(0);
		assert!(item.tick(ItemLifetime::VANILLA));
	}

	#[test]
	fn lifetime_counts_ticks() {
		let mut item = DroppedItem::new(stone()).with_lifetime(3);
		assert!(!item.tick(ItemLifetime::IMMEDIATE));
		assert!(!item.tick(ItemLifetime::IMMEDIATE));
		assert!(!item.tick(ItemLifetime::IMMEDIATE));
		assert!(item.tick(ItemLifetime::IMMEDIATE));
	}

	#[test]
	fn never_and_instance_default() {
		let mut item = DroppedItem::new(stone()).with_lifetime(ItemLifetime::Never);
		item.set_age(u64::MAX - 1);
		assert!(!item.tick(ItemLifetime::IMMEDIATE));
		let mut item = DroppedItem::new(stone());
		assert!(item.tick(ItemLifetime::IMMEDIATE), "no own lifetime: the instance default");
	}

	#[test]
	fn pickup_delay_counts_down_except_no_pickup() {
		let mut item = DroppedItem::new(stone()).with_pickup_delay(1).with_lifetime(ItemLifetime::Never);
		item.tick(ItemLifetime::VANILLA);
		item.tick(ItemLifetime::VANILLA);
		assert_eq!(item.pickup_delay(), 0);
		item.set_pickup_delay(NO_PICKUP);
		item.tick(ItemLifetime::VANILLA);
		assert_eq!(item.pickup_delay(), NO_PICKUP);
	}
}
