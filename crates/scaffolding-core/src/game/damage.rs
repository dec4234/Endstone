//! Health and damage in the game loop: `GameContext::damage`, `heal` and `kill`, the death
//! message, the health sync at the end of the tick, and the removal of dead entities.

use crate::entity::damage::{CHANGED_ABSORPTION, CHANGED_HEALTH, CHANGED_MAX, DEATH_DURATION, DamageSource, Health, KILL_CREDIT_TICKS};
use crate::entity::meta::{MetadataValue, index};
use crate::entity::{EntityId, EntityRef};
use crate::event::{EntityDamage, EntityDeath, Event, PlayerRespawn};
use crate::game::{GameCommand, GameContext, join};
use crate::player::PlayerId;
use crate::player::Vec3;
use crate::player::gamemode::GameMode;
use crate::text::TextComponent;
use sandstone::protocol::packets::packet_parts::AttributeProperty;
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::packet_parts::WorldClock;
use sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use sandstone::protocol::packets::{DamageEventPacket, EntityEventPacket, GameEventPacket, HurtAnimationPacket, Packet, UpdateAttributesPacket, UpdateTimePacket};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use sandstone::protocol_types::datatypes::game_types::SourcePosition;
use sandstone::protocol_types::datatypes::var_types::{VarInt, VarLong};

/// The ticks between two time updates to all players (vanilla: 20).
const TIME_SYNC_INTERVAL: u64 = 20;

/// The protocol ID of the `minecraft:max_health` attribute (the built-in `minecraft:attribute`
/// registry of 26.3).
const MAX_HEALTH_ATTRIBUTE: i32 = crate::entity::attribute::MAX_HEALTH;

impl GameContext {
	/// The health of a player or a living entity.
	pub fn health(&self, target: impl Into<EntityRef>) -> Option<&Health> {
		match target.into() {
			EntityRef::Player(id) => self.players.get(id).map(|p| &p.health),
			EntityRef::Entity(id) => self.entities.get(id).and_then(|e| e.health.as_ref()),
		}
	}

	/// The health of a player or a living entity, to change it with no events.
	pub fn health_mut(&mut self, target: impl Into<EntityRef>) -> Option<&mut Health> {
		match target.into() {
			EntityRef::Player(id) => self.players.get_mut(id).map(|p| &mut p.health),
			EntityRef::Entity(id) => self.entities.get_mut(id).and_then(|e| e.health.as_mut()),
		}
	}

	/// Damage a player or a living entity. Returns the damage that the target took (from the
	/// absorption and the health), or `None` if it took no damage.
	///
	/// The order: fire `EntityDamage` (the listeners can change the amount or cancel), remove the
	/// absorption and then the health, send the hurt animation (the red flash, the hurt sound
	/// and, for a player, the camera tilt), and fire `EntityDeath` if the health is 0.
	///
	/// The core applies no rules: no armor, no invulnerability time, no knockback. It does not
	/// damage a dead target, or a player in creative or spectator mode (except with a type that
	/// bypasses invulnerability, for example `out_of_world`).
	pub fn damage(&mut self, target: impl Into<EntityRef>, amount: f32, source: DamageSource) -> Option<f32> {
		let target = target.into();
		if !amount.is_finite() || amount <= 0.0 || !self.can_take_damage(target, &source) {
			return None;
		}
		let (instance, _) = self.position_of(target)?;
		let mut event = EntityDamage::new(target, instance, source, amount);
		self.fire(&mut event);
		if event.is_cancelled() || !event.amount.is_finite() || event.amount <= 0.0 || !self.can_take_damage(target, &event.source) {
			return None;
		}
		let (source, amount) = (event.source, event.amount);

		let tick = self.tick;
		let taken = self.health_mut(target)?.apply_damage(amount, source.clone(), tick);
		self.send_hurt(target, &source);
		if self.health(target).is_some_and(|h| h.current() <= 0.0) {
			self.die(target, source);
		}
		Some(taken)
	}

	/// Add health to a player or a living entity, up to the max health. Returns the health that
	/// the target got, or `None` for a dead target or a target with no health. Fires no event.
	pub fn heal(&mut self, target: impl Into<EntityRef>, amount: f32) -> Option<f32> {
		if !amount.is_finite() || amount < 0.0 {
			return None;
		}
		let health = self.health_mut(target).filter(|h| !h.is_dead())?;
		let before = health.current();
		health.set(before + amount);
		Some(health.current() - before)
	}

	/// Kill a player or a living entity, with no `EntityDamage` and with no regard to the game
	/// mode (like `/kill`). Fires `EntityDeath`. Returns true if the target is dead after it.
	pub fn kill(&mut self, target: impl Into<EntityRef>, source: DamageSource) -> bool {
		let target = target.into();
		let tick = self.tick;
		let Some(health) = self.health_mut(target).filter(|h| !h.is_dead()) else {
			return false;
		};
		let amount = health.current() + health.absorption();
		health.apply_damage(amount, source.clone(), tick);
		self.send_hurt(target, &source);
		self.die(target, source);
		self.health(target).is_some_and(Health::is_dead)
	}

	/// The death message of a player or an entity for a damage source, from the damage type:
	/// the vanilla translation (for example "Steve fell from a high place") or the message of a
	/// custom type. If the source has no entity, the last attacker of the target in the last
	/// `KILL_CREDIT_TICKS` ticks is the attacker in the message.
	pub fn death_message(&self, target: impl Into<EntityRef>, source: &DamageSource) -> Option<TextComponent> {
		let target = target.into();
		let info = self.damage_types.info(source.damage_type)?;
		let victim = self.display_name(target)?;
		let source_entity = source.attacker.or(source.direct);
		let attacker = match source_entity {
			Some(attacker) => Some(attacker),
			None => self
				.health(target)
				.and_then(Health::last_attacker)
				.filter(|(_, tick)| self.tick.saturating_sub(*tick) <= KILL_CREDIT_TICKS)
				.map(|(attacker, _)| attacker),
		};
		let attacker_name = attacker.and_then(|a| self.display_name(a));
		Some(info.death_message(&victim, attacker_name.as_ref(), source_entity.is_some()))
	}

	/// The name of a player or an entity in messages: the player name, the custom name of an
	/// entity, the profile name of an NPC, or the name of the entity type.
	pub fn display_name(&self, target: impl Into<EntityRef>) -> Option<TextComponent> {
		match target.into() {
			EntityRef::Player(id) => self.players.get(id).map(|p| TextComponent::new(p.name.clone())),
			EntityRef::Entity(id) => {
				let e = self.entities.get(id)?;
				if let Some(MetadataValue::OptionalTextComponent(name)) = e.metadata().get(index::CUSTOM_NAME)
					&& let Some(name) = name.value()
				{
					return Some(name.clone());
				}
				if let Some(profile) = e.profile()
					&& !profile.name.is_empty()
				{
					return Some(TextComponent::new(profile.name.clone()));
				}
				let ty = e.entity_type().name().replacen(':', ".", 1);
				Some(TextComponent::translatable(format!("entity.{ty}")))
			}
		}
	}

	fn can_take_damage(&self, target: EntityRef, source: &DamageSource) -> bool {
		// A team with no friendly fire protects its members from each other.
		if let (EntityRef::Player(target), Some(EntityRef::Player(attacker))) = (target, source.attacker)
			&& target != attacker
			&& let (Some(t), Some(a)) = (self.players.get(target), self.players.get(attacker))
			&& !self.teams.can_damage(&a.name, &t.name)
		{
			return false;
		}
		match target {
			EntityRef::Player(id) => self
				.players
				.get(id)
				.is_some_and(|p| !p.health.is_dead() && (matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) || source.damage_type.bypasses_invulnerability())),
			EntityRef::Entity(id) => self
				.entities
				.get(id)
				.is_some_and(|e| e.health.as_ref().is_some_and(|h| !h.is_dead()) && (!e.is_invulnerable() || source.damage_type.bypasses_invulnerability())),
		}
	}

	/// The protocol entity ID of a target, plus 1 (0 means "no entity" in Damage Event).
	fn source_id(&self, target: Option<EntityRef>) -> i32 {
		target.and_then(|t| self.tracked(t)).map_or(0, |t| t.network_id + 1)
	}

	/// Queue Damage Event for the viewers (and the player itself), and send Hurt Animation to a
	/// player, with the direction of the attacker for the camera tilt.
	fn send_hurt(&mut self, target: EntityRef, source: &DamageSource) {
		let cause = self.source_id(source.attacker);
		let direct = self.source_id(source.direct);
		let from = source.attacker.or(source.direct).and_then(|a| self.position_of(a)).map(|(_, p)| p).or(source.position);
		let Some(tracked) = self.tracked(target) else { return };
		let packet = Packet::DamageEvent(DamageEventPacket::new(
			VarInt(tracked.network_id),
			VarInt(source.damage_type.id()),
			VarInt(cause),
			VarInt(direct),
			PrefixedOptional::new(source.position.map(|p| SourcePosition::new(p.x, p.y, p.z))),
		));
		self.tracked_mut(target).expect("checked").events.push(packet);

		if let EntityRef::Player(id) = target
			&& let Some(player) = self.players.get(id)
		{
			// The vanilla `ServerPlayer.indicateDamage`: the angle from the player to the attacker,
			// relative to the look direction.
			let yaw = from.map_or(0.0, |from: Vec3| {
				let (dx, dz) = (from.x - player.position.x, from.z - player.position.z);
				(dz.atan2(dx).to_degrees() - player.yaw as f64) as f32
			});
			player.connection.send(Packet::HurtAnimation(HurtAnimationPacket::new(VarInt(player.entity_id()), yaw)));
		}
	}

	/// The health is 0: fire `EntityDeath`. If no listener cancels it, the target is dead, and a
	/// player gets the death screen.
	fn die(&mut self, target: EntityRef, source: DamageSource) {
		let Some((instance, _)) = self.position_of(target) else { return };
		let message = self.death_message(target, &source);
		let mut event = EntityDeath::new(target, instance, source, message);
		self.fire(&mut event);
		let tick = self.tick;
		let Some(health) = self.health_mut(target) else { return };
		if event.is_cancelled() {
			if health.current() <= 0.0 {
				health.set(1.0);
			}
			return;
		}
		health.set_dead(tick);
		let tracked = self.tracked_mut(target).expect("has health");
		// Entity status 3: the death sound. The health of 0 starts the death animation.
		tracked
			.events
			.push(Packet::EntityEvent(EntityEventPacket::new(tracked.network_id, EntityStatusEnum::EggLivingEntitySnowball3)));
		match target {
			EntityRef::Entity(id) => self.unmount_all(id.into()),
			EntityRef::Player(id) => {
				self.stop_using_item(id);
				let dimension = self.instances.get(instance).map(|i| i.dimension_key.clone());
				if let Some(player) = self.players.get_mut(id)
					&& let Some(dimension) = dimension
				{
					let p = player.position;
					player.last_death = Some(crate::player::DeathLocation {
						dimension,
						position: crate::instance::block::BlockPos::containing(p.x, p.y, p.z),
					});
				}
				if let Some(player) = self.players.get(id) {
					player.send_death_screen(event.message.unwrap_or_else(|| TextComponent::new("")));
				}
				// The client closes its screens for the death screen.
				self.close_menu(id);
			}
		}
	}

	/// Respawn a dead player: fire `PlayerRespawn`, then give the player full health and full
	/// food, and move it to the respawn position. The client makes a new player (Respawn). The
	/// respawn happens after the current handler returns. Nothing happens if the player is not
	/// dead at that time.
	///
	/// The server calls this when the client asks to respawn (the respawn button, or at once in
	/// an instance with `Instance::immediate_respawn`). A plugin can call it to respawn a player
	/// with no click, for example at the end of a countdown.
	pub fn respawn(&mut self, player: PlayerId) {
		self.queue.push(GameCommand::Respawn {
			player,
		});
	}

	/// Apply a queued respawn.
	pub(crate) fn apply_respawn(&mut self, id: PlayerId) {
		let Some(player) = self.players.get(id).filter(|p| p.is_dead()) else { return };
		let instance = player.instance();
		let Some(spawn) = self.instances.get(instance).map(|i| i.spawn) else { return };
		let mut event = PlayerRespawn {
			player: id,
			instance,
			respawn_instance: instance,
			position: spawn.position(),
			yaw: spawn.yaw,
			pitch: 0.0,
		};
		self.fire(&mut event);
		let Some(player) = self.players.get_mut(id).filter(|p| p.is_dead()) else { return };
		let target = if self.instances.contains(event.respawn_instance) {
			event.respawn_instance
		} else {
			instance
		};
		let position = if event.position.is_finite() {
			event.position
		} else {
			spawn.position()
		};
		// A new vanilla player: full health, full food, no absorption and no fall distance.
		player.health.revive();
		player.set_food(20);
		player.set_saturation(5.0);
		player.fall_distance = 0.0;
		join::respawn_player(self, id, target, position, event.yaw, event.pitch);
	}

	/// Show the death screen to a player who joins dead (the player left on the death screen).
	pub(crate) fn join_dead(&mut self, id: PlayerId) {
		let tick = self.tick;
		let Some(player) = self.players.get_mut(id) else { return };
		player.health.set_dead(tick);
		let message = self.death_message(id, &DamageSource::generic());
		if let Some(player) = self.players.get(id) {
			player.send_death_screen(message.unwrap_or_else(|| TextComponent::new("")));
		}
	}

	/// Send the health changes: Set Health, the max health attribute and the absorption to a
	/// player, and the health metadata to the viewers. The sync pass calls it first.
	pub(crate) fn sync_health(&mut self) {
		for (_, p) in self.players.iter_mut() {
			let changed = std::mem::take(&mut p.health.changed);
			if changed == 0 {
				continue;
			}
			if changed & CHANGED_MAX != 0 {
				p.connection
					.send(Packet::UpdateAttributes(UpdateAttributesPacket::new(VarInt(p.entity_id()), max_health_attribute(p.health.max()))));
			}
			if changed & CHANGED_HEALTH != 0 {
				p.send_health();
				p.tracked.metadata.set(index::HEALTH, MetadataValue::Float(p.health.current()));
			}
			if changed & CHANGED_ABSORPTION != 0 {
				p.tracked.metadata.set(index::ABSORPTION, MetadataValue::Float(p.health.absorption()));
			}
		}
		for (_, e) in self.entities.iter_mut() {
			let Some(health) = &mut e.health else { continue };
			let changed = std::mem::take(&mut health.changed);
			if changed & CHANGED_HEALTH != 0 {
				e.tracked.metadata.set(index::HEALTH, MetadataValue::Float(health.current()));
			}
			if changed & CHANGED_MAX != 0 {
				let packet = Packet::UpdateAttributes(UpdateAttributesPacket::new(VarInt(e.tracked.network_id), max_health_attribute(health.max())));
				e.tracked.events.push(packet);
			}
		}
	}

	/// Send the instant respawn value of the instance (Game Event 11) to each player whose
	/// client has another value: after a join, a transfer, or a change of
	/// `Instance::immediate_respawn`.
	pub(crate) fn sync_respawn_screens(&mut self) {
		for (_, p) in self.players.iter_mut() {
			let Some(immediate) = self.instances.get(p.instance).map(|i| i.immediate_respawn) else { continue };
			if immediate != p.client_immediate_respawn {
				p.client_immediate_respawn = immediate;
				let value = if immediate {
					1.0
				} else {
					0.0
				};
				p.connection.send(Packet::GameEvent(GameEventPacket::new(GameEventType::EnableRespawnScreen, value)));
			}
		}
	}

	/// Move the weather levels of each instance one step, and send the weather of the instance
	/// to each player whose client has another weather (after a join, a transfer, or a change).
	/// A dimension with no sky light (the nether) has no weather on the client.
	pub(crate) fn sync_weather(&mut self) {
		for (_, instance) in self.instances.iter_mut() {
			instance.weather_mut().tick();
		}
		for (_, p) in self.players.iter_mut() {
			let Some(instance) = self.instances.get(p.instance) else { continue };
			let weather = instance.weather();
			let (raining, rain, thunder) = if instance.dimension_type.has_skylight {
				(weather.is_raining(), weather.rain_level(), weather.thunder_level())
			} else {
				(false, 0.0, 0.0)
			};
			let send = |event: GameEventType, value: f32| p.connection.send(Packet::GameEvent(GameEventPacket::new(event, value)));
			if raining != p.client_weather.0 {
				// The vanilla client sets its rain level to 0 at the start and to 1 at the end.
				if raining {
					send(GameEventType::BeginRaining, 0.0);
					p.client_weather = (true, 0.0, p.client_weather.2);
				} else {
					send(GameEventType::EndRaining, 0.0);
					p.client_weather = (false, 1.0, p.client_weather.2);
				}
			}
			if rain != p.client_weather.1 {
				send(GameEventType::RainLevelChange, rain);
				p.client_weather.1 = rain;
			}
			if thunder != p.client_weather.2 {
				send(GameEventType::ThunderLevelChange, thunder);
				p.client_weather.2 = thunder;
			}
		}
	}

	/// Move the clock of each instance one tick, and send the time to each player whose client
	/// has an old time (after a join, a transfer, or a change by a plugin). Like vanilla, the time
	/// also goes again to all players every `TIME_SYNC_INTERVAL` ticks, so that the clients do
	/// not drift. A dimension with no clock (the nether) gets only the world age.
	pub(crate) fn sync_time(&mut self) {
		for (_, instance) in self.instances.iter_mut() {
			instance.time_mut().tick();
		}
		let periodic = self.tick.is_multiple_of(TIME_SYNC_INTERVAL);
		for (_, p) in self.players.iter_mut() {
			let Some(instance) = self.instances.get(p.instance) else { continue };
			let time = instance.time();
			if !periodic && p.client_time == Some(time.revision()) {
				continue;
			}
			p.client_time = Some(time.revision());
			let clocks = instance
				.dimension_type
				.clock_id()
				.map(|id| WorldClock {
					clock_id: VarInt(id),
					time: VarLong(time.time()),
					fractional_time: time.fraction(),
					rate: time.rate(),
				})
				.into_iter()
				.collect();
			p.connection.send(Packet::UpdateTime(UpdateTimePacket::new(time.age(), PrefixedArray::new(clocks))));
		}
	}

	/// Show the death smoke of the entities that died `DEATH_DURATION` ticks ago, and remove the
	/// entities that died before.
	pub(crate) fn tick_deaths(&mut self) {
		let tick = self.tick;
		let mut removed: Vec<EntityId> = Vec::new();
		for (id, e) in self.entities.iter_mut() {
			let Some(health) = &e.health else { continue };
			if !health.is_dead() {
				continue;
			}
			let age = tick.saturating_sub(health.death_tick);
			if age == DEATH_DURATION {
				// Entity status 60: the smoke particles of a death.
				let network_id = e.tracked.network_id;
				e.tracked.events.push(Packet::EntityEvent(EntityEventPacket::new(network_id, EntityStatusEnum::LivingEntity60)));
			} else if age > DEATH_DURATION {
				removed.push(id);
			}
		}
		for id in removed {
			self.remove_entity(id);
		}
	}
}

fn max_health_attribute(max: f32) -> PrefixedArray<AttributeProperty> {
	PrefixedArray::new(vec![AttributeProperty {
		id: VarInt(MAX_HEALTH_ATTRIBUTE),
		value: max as f64,
		modifiers: PrefixedArray::new(vec![]),
	}])
}

#[cfg(test)]
mod tests {
	use crate::entity::damage::{DEATH_DURATION, DamageSource, DamageType, DamageTypeInfo};
	use crate::entity::{Entity, EntityRef, EntityType};
	use crate::event::{Cancellable, EntityDamage, EntityDeath, PlayerRespawn};
	use crate::game::GameContext;
	use crate::game::tests::{count, packets, setup};
	use crate::instance::InstanceId;
	use crate::player::gamemode::GameMode;
	use crate::player::{PlayerId, Vec3};
	use crate::text::TextComponent;
	use sandstone::protocol::game::player::ClientStatusAction;
	use sandstone::protocol::packets::Packet;
	use sandstone::protocol::packets::packet_parts::GameEventType;
	use sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
	use sandstone::protocol::packets::{AttackPacket, ClientCommandPacket};
	use sandstone::protocol_types::datatypes::var_types::VarInt;
	use std::sync::{Arc, Mutex};

	fn zombie(ctx: &mut GameContext, x: f64) -> crate::entity::EntityId {
		let instance = ctx.players.values().next().unwrap().instance();
		ctx.spawn_entity(instance, Entity::new(EntityType::from_name("zombie").unwrap(), Vec3::new(x, -60.0, 0.5))).unwrap()
	}

	fn survival(ctx: &mut GameContext, player: PlayerId) {
		ctx.players.get_mut(player).unwrap().set_game_mode(GameMode::Survival);
	}

	#[test]
	fn living_entities_have_health() {
		let (mut ctx, ..) = setup(1);
		let z = zombie(&mut ctx, 2.0);
		assert_eq!(ctx.health(z).unwrap().current(), 20.0);
		let instance = ctx.entities.get(z).unwrap().instance();
		let item = ctx.spawn_entity(instance, Entity::new(EntityType::from_name("item").unwrap(), Vec3::default())).unwrap();
		assert!(ctx.health(item).is_none());
		assert_eq!(ctx.damage(item, 5.0, DamageSource::generic()), None);
		let big = Entity::new(EntityType::from_name("zombie").unwrap(), Vec3::default()).with_max_health(40.0);
		assert_eq!(big.health().unwrap().current(), 40.0);
	}

	#[test]
	fn damage_fires_the_event_and_the_viewers_see_it() {
		let (mut ctx, player, _, mut rx) = setup(1);
		let z = zombie(&mut ctx, 2.0);
		ctx.sync_entities();
		packets(&mut rx);
		ctx.events.on(|_, e: &mut EntityDamage| e.amount *= 2.0);

		let taken = ctx.damage(z, 3.0, DamageSource::player_attack(player));
		assert_eq!(taken, Some(6.0));
		let health = ctx.health(z).unwrap();
		assert_eq!(health.current(), 14.0);
		assert_eq!(health.last_attacker().unwrap().0, EntityRef::Player(player));

		ctx.sync_entities();
		let sent = packets(&mut rx);
		let player_id = ctx.players.get(player).unwrap().entity_id();
		let zombie_id = ctx.entities.get(z).unwrap().network_id();
		assert!(sent.iter().any(|p| matches!(p, Packet::DamageEvent(d)
			if d.entity_id.0 == zombie_id && d.source_type_id.0 == DamageType::PLAYER_ATTACK.id() && d.source_cause_id.0 == player_id + 1 && d.source_direct_id.0 == player_id + 1)));
		assert_eq!(count(&sent, |p| matches!(p, Packet::SetEntityMetadata(m) if m.entity_id.0 == zombie_id)), 1);
	}

	#[test]
	fn cancelled_damage_does_nothing() {
		let (mut ctx, ..) = setup(1);
		let z = zombie(&mut ctx, 2.0);
		ctx.events.on(|_, e: &mut EntityDamage| e.cancel());
		assert_eq!(ctx.damage(z, 3.0, DamageSource::generic()), None);
		assert_eq!(ctx.health(z).unwrap().current(), 20.0);
		assert_eq!(ctx.damage(z, -1.0, DamageSource::generic()), None);
		assert_eq!(ctx.damage(z, f32::NAN, DamageSource::generic()), None);
	}

	#[test]
	fn players_in_creative_take_only_void_damage() {
		let (mut ctx, player, _, mut rx) = setup(1);
		packets(&mut rx);
		assert_eq!(ctx.damage(player, 5.0, DamageSource::generic()), None);
		assert_eq!(ctx.damage(player, 5.0, DamageSource::out_of_world()), Some(5.0));

		survival(&mut ctx, player);
		ctx.players.get_mut(player).unwrap().health_mut().set_absorption(4.0);
		assert_eq!(ctx.damage(player, 6.0, DamageSource::fall()), Some(6.0));
		let p = ctx.players.get(player).unwrap();
		assert_eq!((p.health().current(), p.health().absorption()), (13.0, 0.0));

		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::HurtAnimation(_))), 2);
		assert!(sent.iter().any(|p| matches!(p, Packet::SetHealth(h) if h.health == 13.0 && h.food.0 == 20)));
		assert_eq!(count(&sent, |p| matches!(p, Packet::DamageEvent(_))), 2, "the player gets its own damage events");
	}

	#[test]
	fn hurt_animation_points_to_the_attacker() {
		let (mut ctx, player, _, mut rx) = setup(1);
		survival(&mut ctx, player);
		packets(&mut rx);
		// The player looks with yaw 0. The attacker is at +Z: atan2(3, 0) - 0 = 90 degrees.
		let instance = ctx.players.get(player).unwrap().instance();
		let z = ctx.spawn_entity(instance, Entity::new(EntityType::from_name("zombie").unwrap(), Vec3::new(0.5, -60.0, 3.5))).unwrap();
		ctx.damage(player, 1.0, DamageSource::mob_attack(z));
		let sent = packets(&mut rx);
		assert!(sent.iter().any(|p| matches!(p, Packet::HurtAnimation(h) if (h.yaw - 90.0).abs() < 0.01)), "{sent:?}");
	}

	#[test]
	fn death_removes_the_entity_after_the_animation() {
		let (mut ctx, _, _, mut rx) = setup(1);
		let z = zombie(&mut ctx, 2.0);
		ctx.sync_entities();
		packets(&mut rx);
		let deaths = Arc::new(Mutex::new(Vec::new()));
		let d = deaths.clone();
		ctx.events.on(move |_, e: &mut EntityDeath| d.lock().unwrap().push((e.target, e.source.damage_type)));

		assert_eq!(ctx.damage(z, 50.0, DamageSource::generic()), Some(20.0));
		assert!(ctx.entities.get(z).unwrap().is_dead());
		assert_eq!(*deaths.lock().unwrap(), vec![(EntityRef::Entity(z), DamageType::GENERIC)]);
		assert_eq!(ctx.damage(z, 1.0, DamageSource::generic()), None, "a dead entity takes no damage");
		assert_eq!(ctx.heal(z, 1.0), None);
		ctx.sync_entities();
		let sent = packets(&mut rx);
		assert_eq!(
			count(&sent, |p| matches!(p, Packet::EntityEvent(e) if e.entity_status == EntityStatusEnum::EggLivingEntitySnowball3)),
			1
		);

		for _ in 0..DEATH_DURATION {
			ctx.tick += 1;
			ctx.tick_deaths();
		}
		assert!(ctx.entities.contains(z));
		ctx.sync_entities();
		assert_eq!(
			count(&packets(&mut rx), |p| matches!(p, Packet::EntityEvent(e) if e.entity_status == EntityStatusEnum::LivingEntity60)),
			1
		);
		ctx.tick += 1;
		ctx.tick_deaths();
		assert!(!ctx.entities.contains(z));
	}

	#[test]
	fn cancelled_death_keeps_the_target_alive() {
		let (mut ctx, player, _, _rx) = setup(1);
		survival(&mut ctx, player);
		ctx.events.on(|_, e: &mut EntityDeath| e.cancel());
		ctx.damage(player, 100.0, DamageSource::generic());
		let p = ctx.players.get(player).unwrap();
		assert!(!p.is_dead());
		assert_eq!(p.health().current(), 1.0);
	}

	#[test]
	fn kill_and_heal() {
		let (mut ctx, player, _, _rx) = setup(1);
		survival(&mut ctx, player);
		ctx.damage(player, 5.0, DamageSource::generic());
		assert_eq!(ctx.heal(player, 2.0), Some(2.0));
		assert_eq!(ctx.heal(player, 10.0), Some(3.0));
		assert_eq!(ctx.players.get(player).unwrap().health().current(), 20.0);

		ctx.players.get_mut(player).unwrap().set_game_mode(GameMode::Creative);
		assert!(ctx.kill(player, DamageSource::generic_kill()));
		assert!(ctx.players.get(player).unwrap().is_dead());
		assert!(!ctx.kill(player, DamageSource::generic_kill()));
		ctx.players.get_mut(player).unwrap().health_mut().revive();
		assert_eq!(ctx.players.get(player).unwrap().health().current(), 20.0);
	}

	#[test]
	fn death_messages_use_the_attacker_and_the_kill_credit() {
		let (mut ctx, player, _, _rx) = setup(1);
		survival(&mut ctx, player);
		let z = zombie(&mut ctx, 2.0);
		let text = |ctx: &GameContext, source: &DamageSource| format!("{:?}", ctx.death_message(player, source).unwrap());

		let mob = DamageSource::mob_attack(z);
		let msg = text(&ctx, &mob);
		assert!(msg.contains("death.attack.mob") && msg.contains("Tester") && msg.contains("entity.minecraft.zombie"), "{msg}");

		assert!(text(&ctx, &DamageSource::fall()).contains("death.fell.accident.generic"));
		ctx.damage(player, 1.0, mob);
		assert!(text(&ctx, &DamageSource::fall()).contains("death.fell.assist"), "the zombie hit the player before the fall");
		ctx.tick += 200;
		assert!(text(&ctx, &DamageSource::fall()).contains("death.fell.accident.generic"), "the kill credit ends");
	}

	fn request_respawn(ctx: &mut GameContext, player: PlayerId) {
		ctx.handle_packet(player, Packet::ClientCommand(ClientCommandPacket::new(ClientStatusAction::PerformRespawn)));
		ctx.apply_commands();
	}

	#[test]
	fn a_dead_player_gets_the_death_screen() {
		let (mut ctx, player, _, mut rx) = setup(1);
		survival(&mut ctx, player);
		packets(&mut rx);
		ctx.damage(player, 100.0, DamageSource::fall());
		let sent = packets(&mut rx);
		let id = ctx.players.get(player).unwrap().entity_id();
		let death = sent.iter().find_map(|p| match p {
			Packet::CombatDeath(d) => Some(d),
			_ => None,
		});
		let death = death.expect("a Combat Death packet");
		assert_eq!(death.id.0, id);
		assert!(format!("{:?}", death.message).contains("death.fell.accident.generic"));
	}

	#[test]
	fn a_listener_changes_the_death_message() {
		let (mut ctx, player, _, mut rx) = setup(1);
		survival(&mut ctx, player);
		packets(&mut rx);
		ctx.events.on(|_, e: &mut EntityDeath| e.message = Some(TextComponent::new("Game over")));
		ctx.damage(player, 100.0, DamageSource::generic());
		assert!(packets(&mut rx).iter().any(|p| matches!(p, Packet::CombatDeath(d) if format!("{:?}", d.message).contains("Game over"))));
	}

	#[test]
	fn the_respawn_button_respawns_at_the_spawn_point() {
		let (mut ctx, player, [a, ..], mut rx) = setup(1);
		survival(&mut ctx, player);
		ctx.players.get_mut(player).unwrap().set_food(3);
		request_respawn(&mut ctx, player);
		assert!(packets(&mut rx).iter().all(|p| !matches!(p, Packet::Respawn(_))), "a player who is alive does not respawn");

		ctx.damage(player, 100.0, DamageSource::generic());
		let events = Arc::new(Mutex::new(0));
		let e = events.clone();
		ctx.events.on(move |_, r: &mut PlayerRespawn| {
			*e.lock().unwrap() += 1;
			assert_eq!(r.position, Vec3::new(0.5, -60.0, 0.5));
		});
		packets(&mut rx);
		request_respawn(&mut ctx, player);
		assert_eq!(*events.lock().unwrap(), 1);

		let p = ctx.players.get(player).unwrap();
		assert!(!p.is_dead());
		assert_eq!((p.health().current(), p.food(), p.instance()), (20.0, 20, a));
		let sent = packets(&mut rx);
		let respawn = sent.iter().position(|p| matches!(p, Packet::Respawn(r) if !r.data_kept.keep_metadata)).expect("a Respawn");
		let health = sent.iter().position(|p| matches!(p, Packet::SetHealth(h) if h.health == 20.0)).expect("Set Health");
		assert!(respawn < health);
		assert!(sent.iter().any(|p| matches!(p, Packet::SyncPlayerPosition(s) if s.y == -60.0)));

		request_respawn(&mut ctx, player);
		assert_eq!(*events.lock().unwrap(), 1, "a second request does nothing");
	}

	#[test]
	fn a_listener_selects_the_respawn_instance() {
		let (mut ctx, player, [_, _, end], mut rx) = setup(1);
		let first = Arc::new(Mutex::new(true));
		ctx.events.on(move |_, r: &mut PlayerRespawn| {
			// The first time the end, then an instance that does not exist.
			r.respawn_instance = if std::mem::replace(&mut *first.lock().unwrap(), false) {
				end
			} else {
				InstanceId::default()
			};
			r.position = Vec3::new(5.5, 70.0, 5.5);
		});
		ctx.kill(player, DamageSource::generic_kill());
		ctx.respawn(player);
		ctx.apply_commands();
		let p = ctx.players.get(player).unwrap();
		assert_eq!((p.instance(), p.position), (end, Vec3::new(5.5, 70.0, 5.5)));
		packets(&mut rx);

		// A respawn instance that does not exist gives the instance of the death.
		ctx.kill(player, DamageSource::generic_kill());
		ctx.respawn(player);
		ctx.apply_commands();
		assert_eq!(ctx.players.get(player).unwrap().instance(), end);
	}

	#[test]
	fn a_player_who_joins_dead_gets_the_death_screen() {
		let (mut ctx, player, _, mut rx) = setup(1);
		packets(&mut rx);
		ctx.players.get_mut(player).unwrap().health_mut().set(0.0);
		ctx.join_dead(player);
		assert!(ctx.players.get(player).unwrap().is_dead());
		assert!(packets(&mut rx).iter().any(|p| matches!(p, Packet::CombatDeath(_))));
		request_respawn(&mut ctx, player);
		assert_eq!(ctx.players.get(player).unwrap().health().current(), 20.0);
	}

	#[test]
	fn a_dead_player_cannot_attack() {
		let (mut ctx, player, _, _rx) = setup(1);
		let z = zombie(&mut ctx, 2.0);
		ctx.kill(player, DamageSource::generic_kill());
		let network_id = ctx.entities.get(z).unwrap().network_id();
		ctx.handle_packet(player, Packet::Attack(AttackPacket::new(VarInt(network_id))));
		assert_eq!(ctx.health(z).unwrap().current(), 20.0);
		assert!(ctx.health(z).unwrap().last_damage().is_none());
	}

	#[test]
	fn instant_respawn_follows_the_instance() {
		let (mut ctx, player, [a, b, _], mut rx) = setup(1);
		packets(&mut rx);
		let screen = |sent: &[Packet]| {
			sent.iter()
				.filter_map(|p| match p {
					Packet::GameEvent(g) if g.event == GameEventType::EnableRespawnScreen => Some(g.value),
					_ => None,
				})
				.collect::<Vec<_>>()
		};
		ctx.sync_respawn_screens();
		assert!(screen(&packets(&mut rx)).is_empty(), "Login has the default");

		ctx.instances.get_mut(a).unwrap().immediate_respawn = true;
		ctx.sync_respawn_screens();
		ctx.sync_respawn_screens();
		assert_eq!(screen(&packets(&mut rx)), vec![1.0]);

		ctx.transfer(player, b, Vec3::new(0.5, -60.0, 0.5));
		ctx.apply_commands();
		ctx.sync_respawn_screens();
		assert_eq!(screen(&packets(&mut rx)), vec![0.0]);
	}

	#[test]
	fn custom_damage_types_have_their_own_id_and_message() {
		let (mut ctx, player, _, mut rx) = setup(1);
		survival(&mut ctx, player);
		let laser = ctx
			.damage_types
			.register(DamageTypeInfo::new("test:laser").with_death_message(|victim, _| victim.clone().append(" was cut by a laser")))
			.unwrap();
		packets(&mut rx);
		ctx.damage(player, 2.0, DamageSource::new(laser));
		ctx.sync_entities();
		assert!(packets(&mut rx).iter().any(|p| matches!(p, Packet::DamageEvent(d) if d.source_type_id.0 == laser.id())));
		let msg = format!("{:?}", ctx.death_message(player, &DamageSource::new(laser)).unwrap());
		assert!(msg.contains("was cut by a laser"), "{msg}");
	}
}
