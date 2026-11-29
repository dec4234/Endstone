//! The sensor of a mob: the players and the living entities near it, found with the spatial
//! grid each `interval` ticks, and a line of sight cache for one tick.

use super::{distance_sq, eye_position, line_of_sight};
use crate::entity::{EntityId, EntityRef};
use crate::game::GameContext;
use crate::instance::chunk::ChunkPos;
use crate::player::PlayerId;

/// Finds the players and the living entities near a mob. A scan reads the spatial grid of the
/// instance, so it runs each `interval` ticks only, and the mobs scan in different ticks. The
/// goals then check the current distance of the candidates.
#[derive(Debug, Clone)]
pub struct Sensor {
	/// The scan range in blocks. `AiBehavior` sets it to the largest `Goal::sensor_range` of its
	/// goals. The default is 0 (no scan).
	pub range: f64,
	/// The number of ticks between two scans. The default is 10.
	pub interval: u64,
	next_scan: Option<u64>,
	players: Vec<PlayerId>,
	entities: Vec<EntityId>,
	sight_tick: u64,
	sight: Vec<(EntityRef, bool)>,
}

impl Default for Sensor {
	fn default() -> Self {
		Self::new()
	}
}

impl Sensor {
	pub fn new() -> Self {
		Self {
			range: 0.0,
			interval: 10,
			next_scan: None,
			players: Vec::new(),
			entities: Vec::new(),
			sight_tick: u64::MAX,
			sight: Vec::new(),
		}
	}

	/// The players of the last scan (in range at the time of the scan).
	pub fn players(&self) -> impl Iterator<Item = PlayerId> + '_ {
		self.players.iter().copied()
	}

	/// The living entities of the last scan, not the mob itself.
	pub fn entities(&self) -> impl Iterator<Item = EntityId> + '_ {
		self.entities.iter().copied()
	}

	/// The players and the entities of the last scan.
	pub fn candidates(&self) -> impl Iterator<Item = EntityRef> + '_ {
		self.players().map(EntityRef::Player).chain(self.entities().map(EntityRef::Entity))
	}

	/// Scan in the next tick.
	pub fn scan_now(&mut self) {
		self.next_scan = Some(0);
	}

	pub(crate) fn update(&mut self, ctx: &GameContext, entity: EntityId) {
		if self.range <= 0.0 {
			return;
		}
		let interval = self.interval.max(1);
		// The first scan is in a random tick of the interval, so that mobs that spawn together
		// do not all scan in the same tick.
		let next = *self.next_scan.get_or_insert_with(|| ctx.tick + (entity_hash(entity) % interval));
		if ctx.tick < next {
			return;
		}
		self.next_scan = Some(ctx.tick + interval);
		self.players.clear();
		self.entities.clear();
		let Some(e) = ctx.entities.get(entity) else { return };
		let (position, instance) = (e.position(), e.instance());
		let Some(inst) = ctx.instances.get(instance) else { return };
		let center = ChunkPos::new((position.x.floor() as i32) >> 4, (position.z.floor() as i32) >> 4);
		let radius = (self.range / 16.0).ceil() as i32;
		let range_sq = self.range * self.range;
		for other in inst.entity_grid().near(center, radius) {
			match other {
				EntityRef::Player(id) => {
					if let Some(p) = ctx.players.get(id)
						&& distance_sq(position, p.position) <= range_sq
					{
						self.players.push(id);
					}
				}
				EntityRef::Entity(id) => {
					if id != entity
						&& let Some(o) = ctx.entities.get(id)
						&& o.health().is_some_and(|h| !h.is_dead())
						&& distance_sq(position, o.position()) <= range_sq
					{
						self.entities.push(id);
					}
				}
			}
		}
	}

	/// True if the mob sees the eyes of the other (cached for one tick).
	pub(crate) fn can_see(&mut self, ctx: &GameContext, entity: EntityId, other: EntityRef) -> bool {
		if self.sight_tick != ctx.tick {
			self.sight_tick = ctx.tick;
			self.sight.clear();
		}
		if let Some((_, seen)) = self.sight.iter().find(|(o, _)| *o == other) {
			return *seen;
		}
		let seen = (|| {
			let (instance, _) = ctx.position_of(entity)?;
			let (other_instance, _) = ctx.position_of(other)?;
			if instance != other_instance {
				return Some(false);
			}
			let from = eye_position(ctx, entity.into())?;
			let to = eye_position(ctx, other)?;
			Some(line_of_sight(ctx.instances.get(instance)?, from, to))
		})()
		.unwrap_or(false);
		self.sight.push((other, seen));
		seen
	}
}

fn entity_hash(entity: EntityId) -> u64 {
	use slotmap::Key;
	let v = entity.data().as_ffi();
	(v ^ (v >> 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32
}
