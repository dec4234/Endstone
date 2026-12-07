//! Vanilla experience: the level and the bar of each player, and experience orbs.
//!
//! - `Experience` is an attachment on a player: the level, the points in the level, and the
//!   total. `give_experience` adds points (the level goes up with the vanilla costs) and sends
//!   the bar to the client. `set_experience` sets all values.
//! - `spawn_orbs` splits an amount into orbs with the vanilla sizes (2477, 1237, ..., 3, 1) and
//!   spawns them. An orb flies to the nearest player in 8 blocks, and the player picks it up
//!   when the boxes touch. An orb despawns after 6000 ticks.
//! - `mob_experience` gives the vanilla experience of a mob kill (5 for a monster and 1 to 3 for
//!   an animal, more for each piece of equipment).
//!
//! `MobsPlugin` drops the orbs of mobs that a player killed, and `DeathPlugin` drops the orbs of
//! a dead player (7 for each level, at most 100) when it does not keep its inventory.

use scaffolding_core::entity::meta::MetadataValue;
use scaffolding_core::entity::physics::Aabb;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::packets::{Packet, PickupItemPacket, SetExperiencePacket};
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::ui::sound::Sound;
use scaffolding_core::{Entity, EntityBehavior, EntityId, EntityType, GameContext, InstanceId, PlayerId, Vec3};

/// The metadata index of the orb value (VarInt).
pub const ORB_VALUE_INDEX: u8 = 8;
/// The vanilla orb lifetime: 6000 ticks (5 minutes).
pub const ORB_LIFETIME: u32 = 6000;
/// The vanilla range in which an orb flies to a player.
pub const ORB_FOLLOW_RANGE: f64 = 8.0;

/// The experience of a player (an attachment).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Experience {
	pub level: i32,
	/// The points in the current level (from 0 to `points_for_level(level) - 1`).
	pub points: i32,
	/// All points that the player got since the last death.
	pub total: i32,
}

impl Experience {
	/// The part of the bar that is full, from 0 to 1.
	pub fn progress(&self) -> f32 {
		(self.points as f32 / points_for_level(self.level) as f32).clamp(0.0, 1.0)
	}

	/// Add points. The level goes up when the bar is full.
	pub fn add(&mut self, amount: i32) {
		if amount <= 0 {
			return;
		}
		self.total = self.total.saturating_add(amount);
		self.points = self.points.saturating_add(amount);
		while self.points >= points_for_level(self.level) {
			self.points -= points_for_level(self.level);
			self.level += 1;
		}
	}

	fn packet(&self) -> Packet {
		Packet::SetExperience(SetExperiencePacket::new(self.progress(), VarInt(self.level), VarInt(self.total)))
	}
}

/// The vanilla points to go from `level` to the next level.
pub fn points_for_level(level: i32) -> i32 {
	if level >= 30 {
		112 + (level - 30) * 9
	} else if level >= 15 {
		37 + (level - 15) * 5
	} else {
		7 + level * 2
	}
}

/// The experience of a player (zero if it has none).
pub fn experience(ctx: &GameContext, player: PlayerId) -> Experience {
	ctx.players.get(player).and_then(|p| p.get::<Experience>()).copied().unwrap_or_default()
}

/// Set the experience of a player and send the bar to the client.
pub fn set_experience(ctx: &mut GameContext, player: PlayerId, value: Experience) -> bool {
	let Some(p) = ctx.players.get_mut(player) else { return false };
	p.attach(value);
	p.connection.send(value.packet());
	true
}

/// Give points to a player (see `Experience::add`) and send the bar to the client.
pub fn give_experience(ctx: &mut GameContext, player: PlayerId, amount: i32) -> bool {
	let mut value = experience(ctx, player);
	value.add(amount);
	set_experience(ctx, player, value)
}

/// The vanilla orb size for an amount: the largest of 2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3
/// and 1 that is not more than the amount.
pub fn orb_size(amount: i32) -> i32 {
	const SIZES: [i32; 11] = [2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3, 1];
	SIZES.into_iter().find(|s| amount >= *s).unwrap_or(1)
}

/// Spawn orbs for `amount` points at a position, with small random velocities. Returns the
/// orbs.
pub fn spawn_orbs(ctx: &mut GameContext, instance: InstanceId, position: Vec3, amount: i32) -> Vec<EntityId> {
	let mut random = scaffolding_core::entity::ai::Random::new(ctx.tick ^ position.x.to_bits() ^ position.z.to_bits().rotate_left(7));
	let mut left = amount;
	let mut orbs = Vec::new();
	while left > 0 {
		let value = orb_size(left);
		left -= value;
		let velocity = Vec3::new((random.float() * 0.2 - 0.1) * 2.0, random.float() * 0.2 * 2.0, (random.float() * 0.2 - 0.1) * 2.0);
		if let Some(id) = spawn_orb(ctx, instance, position, value, velocity) {
			orbs.push(id);
		}
	}
	orbs
}

/// Spawn one orb with a value.
pub fn spawn_orb(ctx: &mut GameContext, instance: InstanceId, position: Vec3, value: i32, velocity: Vec3) -> Option<EntityId> {
	let ty = EntityType::from_name("experience_orb")?;
	let mut entity = Entity::new(ty, position).with_physics(scaffolding_core::entity::Physics::for_type(ty)).with_behavior(Orb {
		value,
		age: 0,
		target: None,
	});
	entity.metadata_mut().set(ORB_VALUE_INDEX, MetadataValue::VarInt(VarInt(value)));
	entity.set_velocity(velocity);
	ctx.spawn_entity(instance, entity)
}

/// The value of an orb entity.
pub fn orb_value(ctx: &GameContext, orb: EntityId) -> Option<i32> {
	match ctx.entities.get(orb)?.metadata().get(ORB_VALUE_INDEX)? {
		MetadataValue::VarInt(v) => Some(v.0),
		_ => None,
	}
}

/// The behavior of an orb: it flies to the nearest player and gives it the points.
#[derive(Debug)]
struct Orb {
	value: i32,
	age: u32,
	target: Option<PlayerId>,
}

impl EntityBehavior for Orb {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.age += 1;
		let Some(e) = ctx.entities.get(entity) else { return };
		let (instance, position) = (e.instance(), e.position());
		if self.age >= ORB_LIFETIME {
			ctx.remove_entity(entity);
			return;
		}
		let alive = |ctx: &GameContext, id: PlayerId| {
			ctx.players
				.get(id)
				.filter(|p| p.instance() == instance && !p.is_dead() && p.game_mode != GameMode::Spectator)
				.map(|p| p.position)
		};
		let near = |p: Vec3| (p.x - position.x).powi(2) + (p.y - position.y).powi(2) + (p.z - position.z).powi(2) <= ORB_FOLLOW_RANGE * ORB_FOLLOW_RANGE;
		if self.age % 20 == 1 || self.target.and_then(|t| alive(ctx, t)).is_none_or(|p| !near(p)) {
			self.target = ctx
				.players
				.in_instance(instance)
				.filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator && near(p.position))
				.min_by(|a, b| {
					let d = |p: Vec3| (p.x - position.x).powi(2) + (p.y - position.y).powi(2) + (p.z - position.z).powi(2);
					d(a.position).total_cmp(&d(b.position))
				})
				.map(|p| p.id);
		}
		let Some(target) = self.target else { return };
		let Some(player) = alive(ctx, target) else { return };
		// The vanilla pull: stronger near the player, to the middle of its body.
		let (dx, dy, dz) = (player.x - position.x, player.y + 0.81 - position.y, player.z - position.z);
		let distance = (dx * dx + dy * dy + dz * dz).sqrt();
		if distance > 1.0e-4 && distance < ORB_FOLLOW_RANGE {
			let pull = 1.0 - distance / ORB_FOLLOW_RANGE;
			let k = pull * pull * 0.1 / distance;
			if let Some(e) = ctx.entities.get_mut(entity) {
				let v = e.velocity();
				e.set_velocity(Vec3::new(v.x + dx * k, v.y + dy * k, v.z + dz * k));
			}
		}
		let orb_box = Aabb::of_entity(position, 0.5, 0.5);
		let player_box = Aabb::of_entity(player, 0.6, 1.8).inflate(1.0, 0.5, 1.0);
		if orb_box.intersects(&player_box) {
			pick_up(ctx, entity, target, self.value);
		}
	}
}

/// The player takes the orb: the points, the pickup animation and the sound.
fn pick_up(ctx: &mut GameContext, orb: EntityId, player: PlayerId, value: i32) {
	let Some(network_id) = ctx.entities.get(orb).map(|e| e.network_id()) else { return };
	let Some(collector) = ctx.players.get(player).map(|p| p.entity_id()) else { return };
	let Some(instance) = ctx.players.get(player).map(|p| p.instance()) else { return };
	let packet = Packet::PickupItem(PickupItemPacket::new(VarInt(network_id), VarInt(collector), VarInt(1)));
	for p in ctx.players.in_instance(instance) {
		p.connection.send(packet.clone());
	}
	give_experience(ctx, player, value);
	let pitch = 0.55 + (ctx.tick % 7) as f32 * 0.1;
	ctx.play_sound_from(player, &Sound::new("minecraft:entity.experience_orb.pickup").volume(0.1).pitch(pitch));
	ctx.remove_entity(orb);
}

/// The experience that a dead player drops: 7 for each level, at most 100 (vanilla).
pub fn death_drop(value: &Experience) -> i32 {
	(value.level * 7).clamp(0, 100)
}

/// Drop the experience of a dead player as orbs and clear it (vanilla, with no `keep_inventory`).
pub fn drop_player_experience(ctx: &mut GameContext, player: PlayerId) {
	let Some(p) = ctx.players.get(player) else { return };
	let (instance, position) = (p.instance(), p.position);
	let value = experience(ctx, player);
	let amount = death_drop(&value);
	set_experience(ctx, player, Experience::default());
	if amount > 0 {
		spawn_orbs(ctx, instance, position, amount);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn levels_use_the_vanilla_costs() {
		assert_eq!(points_for_level(0), 7);
		assert_eq!(points_for_level(15), 37);
		assert_eq!(points_for_level(30), 112);
		let mut xp = Experience::default();
		xp.add(7);
		assert_eq!((xp.level, xp.points), (1, 0));
		xp.add(10);
		assert_eq!((xp.level, xp.points, xp.total), (2, 1, 17));
		assert!((xp.progress() - 1.0 / 11.0).abs() < 1e-6);
		// The vanilla total for level 30 is 1395.
		let mut xp = Experience::default();
		xp.add(1395);
		assert_eq!((xp.level, xp.points), (30, 0));
	}

	#[test]
	fn orbs_have_the_vanilla_sizes() {
		assert_eq!(orb_size(5), 3);
		assert_eq!(orb_size(1), 1);
		assert_eq!(orb_size(2500), 2477);
		assert_eq!(
			death_drop(&Experience {
				level: 3,
				..Default::default()
			}),
			21
		);
		assert_eq!(
			death_drop(&Experience {
				level: 30,
				..Default::default()
			}),
			100
		);
	}
}
