use super::*;
use crate::entity::item::NO_PICKUP;
use crate::event::{Cancellable, PlayerDropItem};
use crate::game::tests::{count, packets, setup};
use crate::instance::block::BlockPos;
use crate::inventory::slot;
use crate::network::Outbound;
use sandstone::protocol::packets::PlayerActionPacket;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use sandstone::protocol::packets::packet_parts::player::PlayerActionStatus;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedReceiver;

fn stone(n: i32) -> ItemStack {
	ItemStack::of("stone").unwrap().with_count(n)
}

#[test]
fn dropped_stack_appearance_uses_relative_capacity() {
	use crate::entity::meta::MetadataValue;

	let mut entity = Entity::new_item(Vec3::default(), stone(1).with_max_stack_size(16));
	for (count, rendered) in [(1, 1), (2, 2), (4, 17), (8, 33), (16, 49)] {
		let stack = stone(count).with_max_stack_size(16);
		assert!(entity.set_item_stack(stack.clone()));
		let mut slot = stack.to_slot();
		slot.item_count.0 = rendered;
		assert_eq!(entity.metadata_mut().get(ITEM_INDEX), Some(&MetadataValue::Slot(slot)));
		assert_eq!(entity.dropped_item().unwrap().stack(), &stack);
	}
}

fn survival() -> (GameContext, PlayerId, InstanceId, UnboundedReceiver<Outbound>) {
	let (mut ctx, player, [a, ..], mut rx) = setup(1);
	ctx.players.get_mut(player).unwrap().game_mode = GameMode::Survival;
	packets(&mut rx);
	(ctx, player, a, rx)
}

fn items(ctx: &GameContext) -> Vec<EntityId> {
	ctx.entities.iter().filter(|(_, e)| e.dropped_item().is_some()).map(|(id, _)| id).collect()
}

fn drop_key(ctx: &mut GameContext, player: PlayerId) {
	let packet = PlayerActionPacket::new(PlayerActionStatus::DropItem, BlockPos::new(0, 0, 0).to_position(), BlockFace::Bottom, VarInt(0));
	ctx.handle_packet(player, Packet::PlayerAction(packet));
}

/// An item at the feet of the player that it can pick up now.
fn item_at_player(ctx: &mut GameContext, player: PlayerId, item: ItemStack) -> EntityId {
	let p = ctx.players.get(player).unwrap();
	let (instance, position) = (p.instance(), p.position);
	ctx.spawn_item(instance, position, DroppedItem::new(item).with_pickup_delay(0), Vec3::default()).unwrap()
}

#[test]
fn drop_key_throws_an_item_entity() {
	let (mut ctx, player, instance, _rx) = survival();
	ctx.instances.get_mut(instance).unwrap().item_lifetime = ItemLifetime::Ticks(100);
	ctx.players.get_mut(player).unwrap().inventory_mut().set(slot::hotbar(0), stone(5));
	drop_key(&mut ctx, player);
	let ids = items(&ctx);
	assert_eq!(ids.len(), 1);
	let entity = ctx.entities.get(ids[0]).unwrap();
	let item = entity.dropped_item().unwrap();
	assert_eq!(item.stack(), &stone(1));
	assert_eq!(item.pickup_delay(), PLAYER_DROP_PICKUP_DELAY);
	assert_eq!(item.lifetime(), Some(ItemLifetime::Ticks(100)));
	assert_eq!(item.thrower(), Some(player));
	assert!(entity.velocity().z > 0.1, "yaw 0 throws to +Z");
	assert!((entity.position().y - (-60.0 + 1.62 - 0.3)).abs() < 1e-9);
}

#[test]
fn a_listener_changes_the_drop_or_cancels_it() {
	let (mut ctx, player, _, _rx) = survival();
	ctx.players.get_mut(player).unwrap().inventory_mut().set(slot::hotbar(0), stone(5));
	let cancel = Arc::new(Mutex::new(false));
	let cancel_in = cancel.clone();
	ctx.events.on(move |_, e: &mut PlayerDropItem| {
		e.lifetime = ItemLifetime::Never;
		e.pickup_delay = 0;
		if *cancel_in.lock().unwrap() {
			e.cancel();
		}
	});
	drop_key(&mut ctx, player);
	let item = ctx.entities.get(items(&ctx)[0]).unwrap().dropped_item().unwrap();
	assert_eq!((item.lifetime(), item.pickup_delay()), (Some(ItemLifetime::Never), 0));

	*cancel.lock().unwrap() = true;
	drop_key(&mut ctx, player);
	assert_eq!(items(&ctx).len(), 1, "a cancelled drop makes no item entity");
	assert_eq!(ctx.players.get(player).unwrap().inventory().get(slot::hotbar(0)), Some(&stone(4)));
}

#[test]
fn the_thrower_picks_up_after_the_delay() {
	let (mut ctx, player, _, _rx) = survival();
	ctx.players.get_mut(player).unwrap().inventory_mut().set(slot::hotbar(0), stone(1));
	drop_key(&mut ctx, player);
	let id = items(&ctx)[0];
	// Hold the item at the player, so that the throw does not move it away.
	let position = ctx.players.get(player).unwrap().position;
	let entity = ctx.entities.get_mut(id).unwrap();
	entity.set_physics(None);
	entity.set_position(position);
	for _ in 0..PLAYER_DROP_PICKUP_DELAY - 1 {
		ctx.tick_items();
	}
	assert!(ctx.entities.contains(id), "no pickup before the delay");
	ctx.tick_items();
	assert!(!ctx.entities.contains(id));
	assert_eq!(ctx.players.get(player).unwrap().inventory().get(slot::hotbar(0)), Some(&stone(1)));
}

#[test]
fn pickup_moves_the_items_and_the_viewers_see_it() {
	let (mut ctx, player, _, mut rx) = survival();
	let id = item_at_player(&mut ctx, player, stone(3));
	ctx.sync_entities();
	packets(&mut rx);
	ctx.tick_items();
	assert!(!ctx.entities.contains(id));
	assert_eq!(ctx.players.get(player).unwrap().inventory().count_items(|s| s.is_similar(&stone(1))), 3);
	let sent = packets(&mut rx);
	assert_eq!(count(&sent, |p| matches!(p, Packet::PickupItem(p) if p.pickup_item_count.0 == 3)), 1);
}

#[test]
fn a_full_inventory_takes_a_part() {
	let (mut ctx, player, _, mut rx) = survival();
	let dirt = ItemStack::of("dirt").unwrap().with_count(64);
	let inventory = ctx.players.get_mut(player).unwrap().inventory_mut();
	for s in slot::HOTBAR.chain(slot::MAIN) {
		inventory.set(s, dirt.clone());
	}
	inventory.set(slot::hotbar(3), stone(62));
	let seen = Arc::new(Mutex::new(None));
	let seen_in = seen.clone();
	ctx.events.on(move |_, e: &mut PlayerPickupItem| *seen_in.lock().unwrap() = Some((e.item.count(), e.remaining)));
	let id = item_at_player(&mut ctx, player, stone(20));
	ctx.sync_entities();
	packets(&mut rx);
	ctx.tick_items();
	ctx.sync_entities();
	assert_eq!(*seen.lock().unwrap(), Some((2, 18)));
	let entity = ctx.entities.get(id).unwrap();
	assert_eq!(entity.dropped_item().unwrap().stack(), &stone(18));
	assert_eq!(ctx.players.get(player).unwrap().inventory().get(slot::hotbar(3)), Some(&stone(64)));
	assert_eq!(count(&packets(&mut rx), |p| matches!(p, Packet::SetEntityMetadata(p) if p.entity_id.0 == entity.network_id())), 1);

	*seen.lock().unwrap() = None;
	ctx.tick_items();
	assert_eq!(*seen.lock().unwrap(), None, "no event when the inventory has no room");
}

#[test]
fn cancel_spectators_and_no_pickup_keep_the_item() {
	let (mut ctx, player, _, _rx) = survival();
	ctx.events.on(|_, e: &mut PlayerPickupItem| {
		if e.item.count() == 2 {
			e.cancel();
		}
	});
	let cancelled = item_at_player(&mut ctx, player, stone(2));
	ctx.tick_items();
	assert!(ctx.entities.contains(cancelled));
	ctx.remove_entity(cancelled);

	let locked = item_at_player(&mut ctx, player, stone(1));
	ctx.entities.get_mut(locked).unwrap().dropped_item_mut().unwrap().set_pickup_delay(NO_PICKUP);
	ctx.tick_items();
	assert!(ctx.entities.contains(locked));
	ctx.remove_entity(locked);

	ctx.players.get_mut(player).unwrap().game_mode = GameMode::Spectator;
	let id = item_at_player(&mut ctx, player, stone(1));
	ctx.tick_items();
	assert!(ctx.entities.contains(id));
	assert_eq!(ctx.players.get(player).unwrap().inventory().count_items(|_| true), 0);
}

#[test]
fn lifetimes_from_zero_to_never() {
	let (mut ctx, _, instance, _rx) = survival();
	let far = Vec3::new(40.5, -60.0, 40.5);
	ctx.instances.get_mut(instance).unwrap().item_lifetime = ItemLifetime::IMMEDIATE;
	let immediate = ctx.spawn_item(instance, far, stone(1), Vec3::default()).unwrap();
	let never = ctx
		.spawn_item(instance, far, DroppedItem::new(stone(1)).with_lifetime(ItemLifetime::from_ticks(-1)), Vec3::default())
		.unwrap();
	let short = ctx.spawn_item(instance, far, DroppedItem::new(stone(1)).with_lifetime(2), Vec3::default()).unwrap();
	ctx.tick_items();
	assert!(!ctx.entities.contains(immediate), "lifetime 0 despawns in the first tick");
	ctx.tick_items();
	assert!(ctx.entities.contains(short));
	ctx.tick_items();
	assert!(!ctx.entities.contains(short));
	for _ in 0..10_000 {
		ctx.tick_items();
	}
	assert!(ctx.entities.contains(never));
	assert_eq!(ctx.entities.get(never).unwrap().dropped_item().unwrap().age(), 10_003);
}

#[test]
fn throw_is_forward_and_up() {
	let mut random = Random::new(7);
	for _ in 0..50 {
		let v = throw_velocity(90.0, 0.0, &mut random);
		assert!(v.x < -0.25 && v.z.abs() < 0.03, "yaw 90 throws to -X: {v:?}");
		assert!((0.0..=0.2).contains(&v.y));
	}
	let down = throw_velocity(0.0, 90.0, &mut random);
	assert!(down.y < -0.1);
}

/// An item at rest at `position`, with no physics, that a player cannot pick up yet.
fn resting_item(ctx: &mut GameContext, instance: InstanceId, position: Vec3, item: impl Into<DroppedItem>) -> EntityId {
	let id = ctx.spawn_item(instance, position, item, Vec3::default()).unwrap();
	let entity = ctx.entities.get_mut(id).unwrap();
	entity.set_physics(None);
	entity.set_on_ground(true);
	id
}

fn stack_of(ctx: &GameContext, id: EntityId) -> Option<i32> {
	ctx.entities.get(id).and_then(|e| e.dropped_item()).map(|d| d.stack().count())
}

#[test]
fn near_items_merge_into_the_larger_stack() {
	let (mut ctx, _, instance, _rx) = survival();
	let far = Vec3::new(40.5, -60.0, 40.5);
	let small = resting_item(&mut ctx, instance, far, DroppedItem::new(stone(3)).with_pickup_delay(20));
	let large = resting_item(&mut ctx, instance, Vec3::new(41.2, -60.0, 40.5), stone(10));
	ctx.entities.get_mut(large).unwrap().dropped_item_mut().unwrap().set_age(100);
	ctx.entities.get_mut(small).unwrap().dropped_item_mut().unwrap().set_age(39);
	ctx.tick_items();
	assert_eq!((stack_of(&ctx, small), stack_of(&ctx, large)), (None, Some(13)));
	let merged = ctx.entities.get(large).unwrap().dropped_item().unwrap();
	assert_eq!(merged.age(), 40, "the smaller age");
	assert_eq!(merged.pickup_delay(), 19, "the larger pickup delay");
}

#[test]
fn a_full_stack_takes_only_the_room_it_has() {
	let (mut ctx, _, instance, _rx) = survival();
	let far = Vec3::new(40.5, -60.0, 40.5);
	let a = resting_item(&mut ctx, instance, far, stone(40));
	let b = resting_item(&mut ctx, instance, far, stone(30));
	ctx.entities.get_mut(a).unwrap().dropped_item_mut().unwrap().set_age(39);
	ctx.tick_items();
	assert_eq!((stack_of(&ctx, a), stack_of(&ctx, b)), (Some(64), Some(6)));
}

#[test]
fn items_that_must_not_merge_stay_apart() {
	let (mut ctx, _, instance, _rx) = survival();
	let at = |x: f64| Vec3::new(x, -60.0, 40.5);
	let pairs = [
		(
			resting_item(&mut ctx, instance, at(40.5), stone(1)),
			resting_item(&mut ctx, instance, at(40.5), ItemStack::of("dirt").unwrap()),
		),
		(resting_item(&mut ctx, instance, at(50.5), stone(1)), resting_item(&mut ctx, instance, at(51.5), stone(1))),
		(
			resting_item(&mut ctx, instance, at(60.5), stone(1)),
			resting_item(&mut ctx, instance, at(60.5), DroppedItem::new(stone(1)).with_merge(false)),
		),
		(
			resting_item(&mut ctx, instance, at(70.5), stone(1)),
			resting_item(&mut ctx, instance, at(70.5), DroppedItem::new(stone(1)).with_pickup_delay(NO_PICKUP)),
		),
		(
			resting_item(&mut ctx, instance, at(80.5), stone(1)),
			resting_item(&mut ctx, instance, at(80.5), DroppedItem::new(stone(1)).with_lifetime(ItemLifetime::Never)),
		),
	];
	for _ in 0..40 {
		ctx.tick_items();
	}
	for (a, b) in pairs {
		assert_eq!((stack_of(&ctx, a), stack_of(&ctx, b)), (Some(1), Some(1)));
	}

	ctx.instances.get_mut(instance).unwrap().merge_items = false;
	let a = resting_item(&mut ctx, instance, at(90.5), stone(1));
	let b = resting_item(&mut ctx, instance, at(90.5), stone(1));
	for _ in 0..40 {
		ctx.tick_items();
	}
	assert_eq!((stack_of(&ctx, a), stack_of(&ctx, b)), (Some(1), Some(1)), "the instance turned merge off");
}

#[test]
fn moving_items_merge_each_two_ticks() {
	let (mut ctx, _, instance, _rx) = survival();
	let far = Vec3::new(40.5, -50.0, 40.5);
	let a = ctx.spawn_item(instance, far, stone(2), Vec3::default()).unwrap();
	let b = ctx.spawn_item(instance, far, stone(1), Vec3::default()).unwrap();
	ctx.entities.get_mut(a).unwrap().set_physics(None);
	ctx.entities.get_mut(b).unwrap().set_physics(None);
	ctx.tick_items();
	assert!(ctx.entities.contains(b), "age 1: no merge");
	ctx.tick_items();
	assert_eq!((stack_of(&ctx, a), stack_of(&ctx, b)), (Some(3), None));
}
