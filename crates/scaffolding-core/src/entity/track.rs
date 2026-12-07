//! The packets that show a player or an entity to its viewers: the spawn packets for a new
//! viewer, and the update packets (movement, metadata, equipment, animations) for the viewers
//! that already see it.

use crate::entity::{EntityType, SWING_DURATION, SentState, Tracked};
use crate::player::{Hand, Vec3};
use sandstone::protocol::packets::packet_parts::entity::{EntityDeltaMovement, EntityPositionDelta, PositionPath, SwingAnimationType};
use sandstone::protocol::packets::packet_parts::player::UseItemHand;
use sandstone::protocol::packets::{
	EntityAnimationPacket, EntityPositionSyncPacket, Packet, SetEntityMetadataPacket, SetEntityVelocityPacket, SetEquipmentPacket, SetHeadRotationPacket, SpawnEntityPacket, SwingAnimationPacket,
	UpdateEntityPositionPacket, UpdateEntityPostitionRotationPacket, UpdateEntityRotationPacket,
};
use sandstone::protocol_types::datatypes::internal_types::{Angle, LpVec3, TripleDouble};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use uuid::Uuid;

/// An angle in degrees as 1/256 of a turn (vanilla `Mth.packDegrees`).
pub(crate) fn angle(degrees: f32) -> u8 {
	(degrees * 256.0 / 360.0).floor() as i32 as u8
}

/// A coordinate in steps of 1/4096 block (vanilla `VecDeltaCodec`).
fn quantize(value: f64) -> i64 {
	(value * 4096.0).round() as i64
}

fn lp(v: Vec3) -> LpVec3 {
	LpVec3 {
		x: v.x,
		y: v.y,
		z: v.z,
	}
}

/// The position and the look direction of a player or an entity now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub head_yaw: f32,
	pub on_ground: bool,
}

impl Placement {
	pub(crate) fn sent_state(&self) -> SentState {
		SentState {
			pos: [quantize(self.position.x), quantize(self.position.y), quantize(self.position.z)],
			yaw: angle(self.yaw),
			pitch: angle(self.pitch),
			head_yaw: angle(self.head_yaw),
			on_ground: self.on_ground,
		}
	}
}

/// The data of Spawn Entity that is not in `Tracked`.
pub(crate) struct SpawnInfo {
	pub uuid: Uuid,
	pub type_id: i32,
	pub data: i32,
	pub velocity: Vec3,
}

/// The packets that show the entity to a new viewer (without the passengers).
pub(crate) fn spawn_packets(tracked: &Tracked, info: &SpawnInfo, placement: &Placement, out: &mut Vec<Packet>) {
	let id = VarInt(tracked.network_id);
	out.push(Packet::SpawnEntity(SpawnEntityPacket::new(
		id,
		info.uuid,
		VarInt(info.type_id),
		placement.position.x,
		placement.position.y,
		placement.position.z,
		lp(info.velocity),
		Angle {
			angle: angle(placement.pitch),
		},
		Angle {
			angle: angle(placement.yaw),
		},
		Angle {
			angle: angle(placement.head_yaw),
		},
		VarInt(info.data),
	)));
	if let Some(metadata) = tracked.metadata.full() {
		out.push(Packet::SetEntityMetadata(SetEntityMetadataPacket::new(id, metadata)));
	}
	if let Some(equipment) = tracked.equipment.full() {
		out.push(Packet::SetEquipment(SetEquipmentPacket::new(id, equipment)));
	}
}

/// The update packets of one tick.
#[derive(Debug, Default)]
pub(crate) struct Updates {
	/// For the viewers.
	pub viewers: Vec<Packet>,
	/// For the player itself (only metadata), if the target is a player.
	pub own: Vec<Packet>,
}

/// Make the update packets of this tick and clear the changes. A target that no viewer saw yet
/// gets no movement packets: its spawn packets have the current state.
///
/// `is_player`: the target is a player, so it gets its own velocity (knockback) too.
pub(crate) fn take_updates(tracked: &mut Tracked, placement: &Placement, is_player: bool) -> Updates {
	let mut updates = Updates::default();
	let now = placement.sent_state();

	if let Some(old) = tracked.sent.replace(now) {
		let was_predicting = tracked.predicted_motion.take().is_some();
		let force_sync = tracked.force_sync || was_predicting;
		push_movement(&mut updates.viewers, tracked.network_id, placement, old, now, force_sync);
	}
	take_shared_updates(tracked, is_player, updates)
}

/// Vanilla 26.3 tracking intervals for entities that simulate their own motion on the client.
pub(crate) fn prediction_interval(entity_type: EntityType) -> Option<u64> {
	match entity_type.name().trim_start_matches("minecraft:") {
		"item" | "arrow" | "spectral_arrow" | "trident" => Some(20),
		"snowball" | "egg" | "ender_pearl" | "experience_bottle" | "splash_potion" | "lingering_potion" => Some(10),
		_ => None,
	}
}

pub(crate) fn take_predicted_updates(tracked: &mut Tracked, placement: &Placement, velocity: Vec3, tick: u64, interval: u64) -> Updates {
	let mut updates = Updates::default();
	let now = placement.sent_state();
	if let Some(old) = tracked.sent {
		let immediate = tracked.force_sync
			|| tracked.position_changed
			|| tracked.velocity.is_some()
			|| now.on_ground != old.on_ground
			|| now.yaw != old.yaw
			|| now.pitch != old.pitch
			|| now.head_yaw != old.head_yaw;
		let due = tracked
			.predicted_motion
			.is_none_or(|(last_tick, last_velocity)| tick.saturating_sub(last_tick) >= interval && (old != now || last_velocity != velocity));
		if !immediate && !due {
			return take_shared_updates(tracked, false, updates);
		}
		// Viewers can start tracking between corrections and spawn with different positions.
		// An absolute correction gives all of them the same baseline.
		let id = VarInt(tracked.network_id);
		push_position_sync(&mut updates.viewers, id, placement);
		if now.head_yaw != old.head_yaw || tracked.force_sync {
			push_head_rotation(&mut updates.viewers, id, now.head_yaw);
		}
		tracked.velocity = Some(velocity);
	}
	tracked.sent = Some(now);
	tracked.predicted_motion = Some((tick, velocity));
	take_shared_updates(tracked, false, updates)
}

pub(crate) fn push_movement(out: &mut Vec<Packet>, network_id: i32, placement: &Placement, old: SentState, now: SentState, force_sync: bool) {
	let id = VarInt(network_id);
	let delta = [now.pos[0] - old.pos[0], now.pos[1] - old.pos[1], now.pos[2] - old.pos[2]];
	let moved = delta != [0, 0, 0] || now.on_ground != old.on_ground;
	let rotated = now.yaw != old.yaw || now.pitch != old.pitch;
	let short = delta.iter().all(|d| i16::try_from(*d).is_ok());
	let (yaw, pitch) = (
		Angle {
			angle: now.yaw,
		},
		Angle {
			angle: now.pitch,
		},
	);

	if force_sync || (moved && !short) {
		push_position_sync(out, id, placement);
	} else if moved {
		let delta = EntityPositionDelta {
			on_ground: now.on_ground,
			movement: EntityDeltaMovement::Linear {
				delta_x: delta[0] as i16,
				delta_y: delta[1] as i16,
				delta_z: delta[2] as i16,
			},
		};
		out.push(if rotated {
			Packet::UpdateEntityPostitionRotation(UpdateEntityPostitionRotationPacket::new(id, delta, yaw, pitch))
		} else {
			Packet::UpdateEntityPosition(UpdateEntityPositionPacket::new(id, delta))
		});
	} else if rotated {
		out.push(Packet::UpdateEntityRotation(UpdateEntityRotationPacket::new(id, now.on_ground, yaw, pitch)));
	}
	if now.head_yaw != old.head_yaw || force_sync {
		push_head_rotation(out, id, now.head_yaw);
	}
}

fn push_position_sync(out: &mut Vec<Packet>, id: VarInt, placement: &Placement) {
	out.push(Packet::EntityPositionSync(EntityPositionSyncPacket::new(
		id,
		PositionPath::Linear(TripleDouble {
			x: placement.position.x,
			y: placement.position.y,
			z: placement.position.z,
		}),
		placement.yaw,
		placement.pitch,
		placement.on_ground,
	)));
}

fn push_head_rotation(out: &mut Vec<Packet>, id: VarInt, yaw: u8) {
	out.push(Packet::SetHeadRotation(SetHeadRotationPacket::new(
		id,
		Angle {
			angle: yaw,
		},
	)));
}

pub(crate) fn take_shared_updates(tracked: &mut Tracked, is_player: bool, mut updates: Updates) -> Updates {
	let id = VarInt(tracked.network_id);
	tracked.force_sync = false;
	tracked.position_changed = false;

	if let Some(velocity) = tracked.velocity.take() {
		let packet = Packet::SetEntityVelocity(SetEntityVelocityPacket::new(id, lp(velocity)));
		if is_player {
			updates.own.push(packet.clone());
		}
		updates.viewers.push(packet);
	}
	for packet in tracked.events.drain(..) {
		if is_player {
			updates.own.push(packet.clone());
		}
		updates.viewers.push(packet);
	}
	if let Some(metadata) = tracked.metadata.take_changes() {
		let packet = Packet::SetEntityMetadata(SetEntityMetadataPacket::new(id, metadata));
		updates.own.push(packet.clone());
		updates.viewers.push(packet);
	}
	if let Some(equipment) = tracked.equipment.take_changes() {
		updates.viewers.push(Packet::SetEquipment(SetEquipmentPacket::new(id, equipment)));
	}
	for animation in tracked.animations.drain(..) {
		updates.viewers.push(Packet::EntityAnimation(EntityAnimationPacket::new(id, animation as u8)));
	}
	for hand in tracked.swings.drain(..) {
		let hand = match hand {
			Hand::Main => UseItemHand::MainHand,
			Hand::Off => UseItemHand::OffHand,
		};
		updates
			.viewers
			.push(Packet::SwingAnimation(SwingAnimationPacket::new(id, hand, SwingAnimationType::Whack, VarInt(SWING_DURATION))));
	}
	updates
}

#[cfg(test)]
mod tests {
	use super::*;

	fn at(x: f64, yaw: f32) -> Placement {
		Placement {
			position: Vec3::new(x, 0.0, 0.0),
			yaw,
			pitch: 0.0,
			head_yaw: yaw,
			on_ground: true,
		}
	}

	#[test]
	fn angles() {
		assert_eq!(angle(0.0), 0);
		assert_eq!(angle(90.0), 64);
		assert_eq!(angle(-90.0), 192);
		assert_eq!(angle(359.0), 255);
		assert_eq!(angle(720.0), 0);
	}

	#[test]
	fn first_sync_sends_no_movement() {
		let mut t = Tracked::new(8);
		assert!(take_updates(&mut t, &at(0.0, 0.0), false).viewers.is_empty());
		assert!(take_updates(&mut t, &at(0.0, 0.0), false).viewers.is_empty(), "no change, no packet");
	}

	#[test]
	fn predicted_motion_sends_current_velocity_with_position_corrections() {
		for (name, interval) in [("item", 20), ("arrow", 20), ("snowball", 10)] {
			let mut tracked = Tracked::new(8);
			let ty = EntityType::from_name(name).unwrap();
			assert_eq!(prediction_interval(ty), Some(interval));
			let mut placement = Placement {
				on_ground: false,
				..at(0.0, 0.0)
			};
			let velocity = Vec3::new(0.5, -0.25, 0.0);
			let start = take_predicted_updates(&mut tracked, &placement, Vec3::new(0.6, 0.25, 0.0), 0, interval);
			assert!(start.viewers.is_empty());

			placement.position.x = 0.5;
			let next = take_predicted_updates(&mut tracked, &placement, velocity, 1, interval);
			assert!(next.viewers.is_empty(), "{name} moves locally between corrections");

			let correction = take_predicted_updates(&mut tracked, &placement, velocity, interval, interval);
			assert!(matches!(&correction.viewers[..], [Packet::EntityPositionSync(_), Packet::SetEntityVelocity(p)] if p.velocity.x == velocity.x && p.velocity.y == velocity.y));

			placement.on_ground = true;
			let landing = take_predicted_updates(&mut tracked, &placement, Vec3::default(), interval + 1, interval);
			assert!(matches!(&landing.viewers[..], [Packet::EntityPositionSync(p), Packet::SetEntityVelocity(v)] if p.on_ground && v.velocity.y == 0.0));
		}
	}

	#[test]
	fn small_moves_are_deltas_and_far_moves_are_syncs() {
		let mut t = Tracked::new(8);
		take_updates(&mut t, &at(0.0, 0.0), false);
		let u = take_updates(&mut t, &at(0.25, 0.0), false);
		assert!(matches!(&u.viewers[..], [Packet::UpdateEntityPosition(p)] if matches!(p.delta.movement, EntityDeltaMovement::Linear { delta_x: 1024, .. })));

		let u = take_updates(&mut t, &at(0.25, 90.0), false);
		assert!(matches!(&u.viewers[..], [Packet::UpdateEntityRotation(_), Packet::SetHeadRotation(_)]));

		let u = take_updates(&mut t, &at(20.0, 90.0), false);
		assert!(matches!(&u.viewers[..], [Packet::EntityPositionSync(_)]), "more than 8 blocks does not fit in a delta");
	}

	#[test]
	fn deltas_do_not_drift() {
		let mut t = Tracked::new(8);
		take_updates(&mut t, &at(0.0, 0.0), false);
		let mut client = 0i64;
		for i in 1..=1000 {
			let u = take_updates(&mut t, &at(i as f64 * 0.013, 0.0), false);
			if let [Packet::UpdateEntityPosition(p)] = &u.viewers[..]
				&& let EntityDeltaMovement::Linear {
					delta_x,
					..
				} = p.delta.movement
			{
				client += delta_x as i64;
			}
		}
		assert_eq!(client, quantize(13.0));
	}

	#[test]
	fn metadata_goes_to_viewers_and_to_the_player() {
		let mut t = Tracked::new(8);
		t.metadata.set_flag(crate::entity::meta::EntityFlag::GLOWING, true);
		t.swings.push(Hand::Off);
		let u = take_updates(&mut t, &at(0.0, 0.0), false);
		assert_eq!(u.own.len(), 1);
		assert!(matches!(&u.viewers[..], [Packet::SetEntityMetadata(_), Packet::SwingAnimation(_)]));
		assert!(take_updates(&mut t, &at(0.0, 0.0), false).viewers.is_empty());
	}
}
