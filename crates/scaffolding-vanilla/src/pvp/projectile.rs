use super::gear::enchantment;
use scaffolding_core::entity::ai::Random;
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::meta::MetadataValue;
use scaffolding_core::entity::physics::{Aabb, Physics};
use scaffolding_core::event::{ItemUse, PlayerReleaseItem, ServerTick};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::effects::particle::Particle;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::StructuredComponent;
use scaffolding_core::sandstone::protocol::game::player::inventory::slotdata::ItemStackTemplate;
use scaffolding_core::sandstone::protocol::game::world::block_physics::collision_shape;
use scaffolding_core::sandstone::protocol::packets::packet_parts::ParticleRandomizationType;
use scaffolding_core::sandstone::protocol::packets::{Packet, ParticlePacketPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{BlockPos, Entity, EntityId, EntityRef, EntityType, GameContext, Hand, InstanceId, ItemStack, PlayerId, Priority, Vec3};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
	Arrow,
	Trident,
	Snowball,
	Egg,
	Pearl,
	SplashPotion,
	LingeringPotion,
}

struct Flight {
	owner: EntityRef,
	kind: Kind,
	damage: f32,
	expires: u64,
	item: ItemStack,
	/// A critical arrow (a bow at full power): more random damage, and the viewers see the crit
	/// particles.
	critical: bool,
}

#[derive(Default)]
struct Flights(Vec<EntityId>);

/// The metadata index of the item of a thrown item projectile (Slot).
const THROWN_ITEM: u8 = 8;

pub(super) fn listen(ctx: &mut GameContext) {
	start_flights(ctx);
	ctx.events.listen::<ItemUse>().priority(Priority::MONITOR).ignore_cancelled().handle(use_item);
	ctx.events.on(release);
}

/// Start the projectile step in each tick, once (`PvpPlugin` and `MobsPlugin` both use it).
pub(crate) fn start_flights(ctx: &mut GameContext) {
	if ctx.resources.get::<Flights>().is_none() {
		ctx.resources.insert(Flights::default());
		ctx.events.on(|ctx, _: &mut ServerTick| tick(ctx));
	}
}

/// Shoot an arrow from a mob (for example a skeleton): an arrow entity at `from` with the
/// velocity `velocity`. On a hit, the damage is `damage` times the speed (rounded up), like a
/// player arrow. The arrow moves only while `PvpPlugin` or `MobsPlugin` is enabled.
#[cfg(feature = "mobs")]
pub fn shoot_arrow(ctx: &mut GameContext, owner: EntityId, from: Vec3, velocity: Vec3, damage: f32) -> Option<EntityId> {
	let instance = ctx.entities.get(owner)?.instance();
	let ty = EntityType::from_name("arrow")?;
	let horizontal = velocity.x.hypot(velocity.z);
	let yaw = (velocity.z.atan2(velocity.x).to_degrees() - 90.0) as f32;
	let pitch = -(velocity.y.atan2(horizontal).to_degrees() as f32);
	let network_id = ctx.entities.get(owner)?.network_id();
	let mut entity = Entity::new(ty, from)
		.with_rotation(yaw, pitch)
		.with_data(network_id)
		.with_physics(Physics::for_type(ty).with_pushable(false).with_step_height(0.0));
	entity.set_velocity(velocity);
	let id = ctx.spawn_entity(instance, entity)?;
	ctx.entities.get_mut(id)?.attach(Flight {
		owner: owner.into(),
		kind: Kind::Arrow,
		damage,
		expires: ctx.tick.saturating_add(1200),
		item: ItemStack::of("arrow")?,
		critical: false,
	});
	ctx.resources.get_or_insert_with(Flights::default).0.push(id);
	Some(id)
}

fn ammo(ctx: &GameContext, id: PlayerId) -> Option<(usize, ItemStack)> {
	let p = ctx.players.get(id)?;
	let inventory = p.inventory();
	[45].into_iter()
		.chain(9..45)
		.find_map(|slot| {
			let item = inventory.get(slot)?;
			(item.name() == "minecraft:arrow").then(|| (slot, item.copy_with_count(1)))
		})
		.or_else(|| (p.game_mode == GameMode::Creative).then(|| (45, ItemStack::of("arrow").unwrap())))
}

fn consume(ctx: &mut GameContext, id: PlayerId, slot: usize) {
	let Some(p) = ctx.players.get_mut(id).filter(|p| p.game_mode != GameMode::Creative) else { return };
	let remainder = p.inventory().get(slot).filter(|item| item.count() > 1).map(|item| item.copy_with_count(item.count() - 1));
	p.inventory_mut().set(slot, remainder);
}

fn use_item(ctx: &mut GameContext, e: &mut ItemUse) {
	let Some(p) = ctx.players.get(e.player).filter(|p| !p.is_dead() && !p.is_using_item() && p.game_mode != GameMode::Spectator) else {
		return;
	};
	let slot = p.hand_slot(e.hand);
	let kind = match e.item.name() {
		"minecraft:snowball" => Kind::Snowball,
		"minecraft:egg" | "minecraft:brown_egg" | "minecraft:blue_egg" => Kind::Egg,
		"minecraft:ender_pearl" if !super::combat_tagged(ctx, e.player) => Kind::Pearl,
		"minecraft:splash_potion" => Kind::SplashPotion,
		"minecraft:lingering_potion" => Kind::LingeringPotion,
		"minecraft:trident" => {
			ctx.start_using_item(e.player, e.hand);
			return;
		}
		"minecraft:bow" | "minecraft:crossbow" => {
			if let Some(StructuredComponent::ChargedProjectiles(items)) = e.item.component(51)
				&& e.item.name() == "minecraft:crossbow"
				&& !items.slice().is_empty()
			{
				let mut fired = false;
				let count = items.slice().len();
				for (index, stack) in items.slice().iter().enumerate() {
					if let Some(arrow) = ItemStack::from_slot(stack).filter(|i| i.name() == "minecraft:arrow") {
						let offset = if count == 3 {
							(index as f64 - 1.0) * 10.0
						} else {
							0.0
						};
						fired |= launch(ctx, e.player, Kind::Arrow, arrow, 3.15, 2.0, offset);
					}
				}
				if fired && let Some(p) = ctx.players.get_mut(e.player) {
					p.inventory_mut().set(slot, e.item.clone().with_component(StructuredComponent::ChargedProjectiles(Vec::new().into())));
				}
			} else if ammo(ctx, e.player).is_some() {
				ctx.start_using_item(e.player, e.hand);
			}
			return;
		}
		_ => return,
	};
	// Vanilla throws a potion slower and 20 degrees higher.
	let speed = if matches!(kind, Kind::SplashPotion | Kind::LingeringPotion) {
		0.5
	} else {
		1.5
	};
	if launch(ctx, e.player, kind, e.item.copy_with_count(1), speed, 0.0, 0.0) {
		consume(ctx, e.player, slot);
	}
}

fn release(ctx: &mut GameContext, e: &mut PlayerReleaseItem) {
	let Some(item) = e.item.as_ref() else { return };
	let Some(p) = ctx.players.get(e.player).filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator) else {
		return;
	};
	let slot = p.hand_slot(e.hand);
	match item.name() {
		"minecraft:bow" => {
			let f = e.ticks_used as f64 / 20.0;
			let power = ((f * f + f * 2.0) / 3.0).min(1.0);
			if power < 0.1 {
				return;
			}
			let Some((ammo_slot, arrow)) = ammo(ctx, e.player) else { return };
			let level = enchantment(item, 26);
			let damage = 2.0
				+ if level > 0 {
					0.5 * (level + 1) as f32
				} else {
					0.0
				};
			let Some(id) = launch_entity(ctx, e.player, Kind::Arrow, arrow, 3.0 * power, damage, 0.0) else {
				return;
			};
			// Vanilla: an arrow at full power is critical.
			if power >= 1.0 {
				set_critical(ctx, id);
			}
			if enchantment(item, 16) == 0 {
				consume(ctx, e.player, ammo_slot);
			}
		}
		"minecraft:crossbow" if e.ticks_used >= (25 - 5 * enchantment(item, 30)).max(1) as u64 => {
			load_crossbow(ctx, e.player, e.hand, item);
		}
		"minecraft:trident" if e.ticks_used >= 10 && launch(ctx, e.player, Kind::Trident, item.copy_with_count(1), 2.5, 8.0, 0.0) => {
			consume(ctx, e.player, slot);
		}
		_ => {}
	}
}

fn load_crossbow(ctx: &mut GameContext, id: PlayerId, hand: Hand, item: &ItemStack) {
	if matches!(item.component(51), Some(StructuredComponent::ChargedProjectiles(items)) if !items.slice().is_empty()) {
		return;
	}
	let Some((ammo_slot, arrow)) = ammo(ctx, id) else { return };
	let count = if enchantment(item, 24) > 0 {
		3
	} else {
		1
	};
	let charged = item
		.clone()
		.with_component(StructuredComponent::ChargedProjectiles(vec![ItemStack::slot_data(Some(&arrow)); count].into()));
	consume(ctx, id, ammo_slot);
	if let Some(p) = ctx.players.get_mut(id) {
		let slot = p.hand_slot(hand);
		p.inventory_mut().set(slot, charged);
	}
}

/// The metadata index of the flags of an arrow (Byte, 0x01: critical).
const ARROW_FLAGS: u8 = 8;

fn set_critical(ctx: &mut GameContext, id: EntityId) {
	let Some(e) = ctx.entities.get_mut(id) else { return };
	e.metadata_mut().set(ARROW_FLAGS, MetadataValue::Byte(0x01));
	if let Some(flight) = e.get_mut::<Flight>() {
		flight.critical = true;
	}
}

fn launch(ctx: &mut GameContext, owner: PlayerId, kind: Kind, item: ItemStack, speed: f64, damage: f32, yaw_offset: f64) -> bool {
	launch_entity(ctx, owner, kind, item, speed, damage, yaw_offset).is_some()
}

fn launch_entity(ctx: &mut GameContext, owner: PlayerId, kind: Kind, item: ItemStack, speed: f64, damage: f32, yaw_offset: f64) -> Option<EntityId> {
	let p = ctx.players.get(owner)?;
	let name = match kind {
		Kind::Arrow => "arrow",
		Kind::Trident => "trident",
		Kind::Snowball => "snowball",
		Kind::Egg => "egg",
		Kind::Pearl => "ender_pearl",
		Kind::SplashPotion => "splash_potion",
		Kind::LingeringPotion => "lingering_potion",
	};
	let ty = EntityType::from_name(name)?;
	let pitch_offset = if matches!(kind, Kind::SplashPotion | Kind::LingeringPotion) {
		-20.0
	} else {
		0.0
	};
	let yaw = (p.yaw as f64 + yaw_offset).to_radians();
	let pitch = (p.pitch as f64 + pitch_offset).to_radians();
	let mut position = p.eye_position();
	position.y -= 0.1;
	let velocity = Vec3::new(-yaw.sin() * pitch.cos() * speed, -pitch.sin() * speed, yaw.cos() * pitch.cos() * speed);
	let instance = p.instance();
	let mut entity = Entity::new(ty, position)
		.with_rotation(p.yaw + yaw_offset as f32, p.pitch)
		.with_data(p.entity_id())
		.with_physics(Physics::for_type(ty).with_pushable(false).with_step_height(0.0));
	entity.set_velocity(velocity);
	if matches!(kind, Kind::SplashPotion | Kind::LingeringPotion) {
		// The item of a thrown item: the client shows the color of the potion.
		entity.metadata_mut().set(THROWN_ITEM, MetadataValue::Slot(item.to_slot()));
	}
	let id = ctx.spawn_entity(instance, entity)?;
	ctx.entities.get_mut(id)?.attach(Flight {
		owner: owner.into(),
		kind,
		damage,
		expires: ctx.tick.saturating_add(1200),
		item,
		critical: false,
	});
	ctx.resources.get_or_insert_with(Flights::default).0.push(id);
	Some(id)
}

pub(super) fn targets(ctx: &GameContext, instance: InstanceId) -> impl Iterator<Item = EntityRef> + '_ {
	ctx.players
		.in_instance(instance)
		.filter(|p| !p.is_dead() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure))
		.map(|p| EntityRef::Player(p.id))
		.chain(
			ctx.entities
				.in_instance(instance)
				.filter(|(_, e)| e.health().is_some_and(|h| !h.is_dead()))
				.map(|(id, _)| EntityRef::Entity(id)),
		)
}

pub(super) fn bounds(ctx: &GameContext, target: EntityRef) -> Option<Aabb> {
	match target {
		EntityRef::Player(id) => {
			let p = ctx.players.get(id)?;
			Some(Aabb::of_entity(
				p.position,
				0.6,
				if p.is_sneaking() {
					1.5
				} else {
					1.8
				},
			))
		}
		EntityRef::Entity(id) => {
			let e = ctx.entities.get(id)?;
			let (width, height) = e.entity_type().size();
			Some(e.physics().map_or_else(|| Aabb::of_entity(e.position(), width, height), |p| p.bounding_box(e.position())))
		}
	}
}

pub(super) fn distance_squared(p: Vec3, b: Aabb) -> f64 {
	(p.x - p.x.clamp(b.min.x, b.max.x)).powi(2) + (p.y - p.y.clamp(b.min.y, b.max.y)).powi(2) + (p.z - p.z.clamp(b.min.z, b.max.z)).powi(2)
}

fn ray(origin: Vec3, velocity: Vec3, b: Aabb) -> Option<f64> {
	let (mut near, mut far) = (0.0_f64, 1.0_f64);
	for (o, d, min, max) in [
		(origin.x, velocity.x, b.min.x, b.max.x),
		(origin.y, velocity.y, b.min.y, b.max.y),
		(origin.z, velocity.z, b.min.z, b.max.z),
	] {
		if d.abs() < 1e-9 {
			if !(min..=max).contains(&o) {
				return None;
			}
		} else {
			let (lo, hi) = ((min - o) / d, (max - o) / d);
			near = near.max(lo.min(hi));
			far = far.min(lo.max(hi));
			if near > far {
				return None;
			}
		}
	}
	Some(near)
}

fn at(from: Vec3, delta: Vec3, t: f64) -> Vec3 {
	Vec3::new(from.x + delta.x * t, from.y + delta.y * t, from.z + delta.z * t)
}

fn block_hit(ctx: &GameContext, instance: InstanceId, from: Vec3, delta: Vec3) -> Option<f64> {
	let world = ctx.instances.get(instance)?;
	let end = at(from, delta, 1.0);
	let mut nearest: Option<f64> = None;
	for x in from.x.min(end.x).floor() as i32..=from.x.max(end.x).floor() as i32 {
		for y in from.y.min(end.y).floor() as i32..=from.y.max(end.y).floor() as i32 {
			for z in from.z.min(end.z).floor() as i32..=from.z.max(end.z).floor() as i32 {
				let Some(shapes) = world.get_block(BlockPos::new(x, y, z)).and_then(collision_shape) else {
					continue;
				};
				let offset = Vec3::new(x as f64, y as f64, z as f64);
				for &[x0, y0, z0, x1, y1, z1] in shapes {
					let b = Aabb::new(Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1)).offset(offset);
					if let Some(time) = ray(from, delta, b) {
						nearest = Some(nearest.map_or(time, |old| old.min(time)));
					}
				}
			}
		}
	}
	nearest
}

fn tick(ctx: &mut GameContext) {
	let Some(flights) = ctx.resources.get_mut::<Flights>() else { return };
	let mut active = std::mem::take(&mut flights.0);
	active.retain(|&id| step(ctx, id));
	ctx.resources.get_mut::<Flights>().unwrap().0.extend(active);
}

fn impact_particles(ctx: &GameContext, instance: InstanceId, impact: Vec3, particle: Particle) {
	let packet = Packet::ParticlePacket(ParticlePacketPacket::new(
		particle,
		false,
		false,
		impact.x,
		impact.y,
		impact.z,
		0.0,
		0.0,
		0.0,
		0.08,
		0.08,
		0.08,
		VarInt(8),
		ParticleRandomizationType::Default,
	));
	for p in ctx
		.players
		.in_instance(instance)
		.filter(|p| (p.position.x - impact.x).powi(2) + (p.position.y - impact.y).powi(2) + (p.position.z - impact.z).powi(2) <= 32.0_f64.powi(2))
	{
		p.connection.send(packet.clone());
	}
}

fn step(ctx: &mut GameContext, id: EntityId) -> bool {
	let Some(e) = ctx.entities.get(id) else { return false };
	let Some(flight) = e.get::<Flight>() else { return false };
	let (from, instance, owner, kind) = (e.position(), e.instance(), flight.owner, flight.kind);
	if ctx.tick >= flight.expires || ctx.position_of(owner).is_none_or(|(i, _)| i != instance) {
		ctx.remove_entity(id);
		return false;
	}
	// Vanilla uses the speed before the gravity of this tick for the arrow damage.
	let velocity = e.velocity();
	let mut delta = velocity;
	delta.y -= e.physics().map_or(0.0, |p| p.gravity);
	let block = block_hit(ctx, instance, from, delta);
	let target = targets(ctx, instance)
		.filter(|&target| target != owner)
		.filter_map(|target| {
			// Vanilla: a projectile hits a box that is larger by 0.3 on each side.
			let b = bounds(ctx, target)?;
			let b = Aabb::new(Vec3::new(b.min.x - 0.3, b.min.y - 0.3, b.min.z - 0.3), Vec3::new(b.max.x + 0.3, b.max.y + 0.3, b.max.z + 0.3));
			let time = ray(from, delta, b)?;
			(block.is_none_or(|block| time < block)).then_some((time, target))
		})
		.min_by(|a, b| a.0.total_cmp(&b.0));
	let Some(time) = target.map(|(time, _)| time).or(block).or_else(|| e.on_ground().then_some(0.0)) else {
		return true;
	};
	let impact = at(from, delta, (time - 1e-3).max(0.0));
	let item = flight.item.clone();
	let damage = flight.damage;
	let critical = flight.critical;
	match kind {
		Kind::Pearl if owner.as_player().is_none_or(|owner| super::combat_tagged(ctx, owner)) => {}
		Kind::Pearl => {
			let owner = owner.as_player().expect("checked above");
			if let Some(p) = ctx.players.get_mut(owner).filter(|p| !p.is_dead()) {
				p.teleport(impact, p.yaw, p.pitch);
				p.set_fall_distance(0.0);
				ctx.damage(owner, 5.0, DamageSource::new(DamageType::ENDER_PEARL));
			}
		}
		Kind::Arrow | Kind::Trident => {
			if let Some((_, victim)) = target {
				let (ty, amount) = if kind == Kind::Arrow {
					let mut amount = (damage * velocity.x.hypot(velocity.y).hypot(velocity.z) as f32).ceil();
					// Vanilla: a critical arrow adds a random 0 to amount / 2 + 1.
					if critical {
						amount += Random::from_counter().below(amount as u32 / 2 + 2) as f32;
					}
					(DamageType::ARROW, amount)
				} else {
					(DamageType::TRIDENT, damage)
				};
				ctx.damage(victim, amount, DamageSource::indirect(ty, id, Some(owner)).with_position(from));
			}
			if kind == Kind::Trident && owner.as_player().and_then(|owner| ctx.players.get(owner)).is_some_and(|p| p.game_mode != GameMode::Creative) {
				crate::death::spawn_item(ctx, instance, impact, item, Vec3::default());
			}
		}
		Kind::Snowball => {
			impact_particles(ctx, instance, impact, Particle::ItemSnowball);
			if let Some((_, EntityRef::Entity(victim))) = target
				&& ctx.entities.get(victim).is_some_and(|e| e.entity_type().name() == "minecraft:blaze")
			{
				ctx.damage(victim, 3.0, DamageSource::indirect(DamageType::THROWN, id, Some(owner)).with_position(from));
			}
		}
		Kind::SplashPotion => {
			crate::potion::splash(ctx, instance, impact, &item, target.map(|(_, t)| t), Some(owner));
		}
		Kind::LingeringPotion => {
			crate::potion::linger(ctx, instance, impact, &item, Some(owner));
		}
		Kind::Egg => {
			let slot = item.to_slot();
			let particle = Particle::Item(ItemStackTemplate {
				item_id: VarInt(item.item()),
				item_count: slot.item_count,
				components_to_add: slot.components_to_add,
				components_to_remove: slot.components_to_remove,
			});
			impact_particles(ctx, instance, impact, particle);
			if (ctx.tick.wrapping_mul(31).wrapping_add(from.x.to_bits() ^ from.z.to_bits())) % 8 == 0
				&& let Some(ty) = EntityType::from_name("chicken")
			{
				ctx.spawn_entity(instance, Entity::new(ty, impact).with_physics(Physics::for_type(ty)));
			}
		}
	}
	ctx.remove_entity(id);
	false
}
