//! Particles.
//!
//! `Particle` is the sandstone type. It has all particle types, with the options of each type
//! (for example the color and the size of `Dust`). `ParticleEffect` adds the count, the spread
//! and the speed.
//!
//! - `GameContext::spawn_particle`: for the players near a position.
//! - `Player::spawn_particle`: for one player only.
//!
//! ```ignore
//! let dust = ParticleEffect::new(Particle::Dust(0xFF0000, 1.0)).count(10).offset(0.5, 0.5, 0.5);
//! ctx.spawn_particle(instance, position, &dust);
//! ```

use crate::player::Vec3;
use sandstone::protocol::packets::packet_parts::ParticleRandomizationType;
use sandstone::protocol::packets::{Packet, ParticlePacketPacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// A particle type and its options. The sandstone type.
pub use sandstone::protocol::game::effects::particle::{Particle, VibrationSource};

/// Players farther away than this do not get a particle.
pub const VIEW_DISTANCE: f64 = 32.0;
/// The distance for a particle with `force`.
pub const FORCE_VIEW_DISTANCE: f64 = 512.0;

/// A particle, the number of particles, the spread and the speed.
#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEffect {
	pub particle: Particle,
	/// The number of particles. With 0, the client makes one particle and uses `offset` times
	/// `speed` as its velocity.
	pub count: i32,
	/// The spread on each axis: the client adds a random value with this standard deviation to
	/// the position of each particle.
	pub offset: (f32, f32, f32),
	pub speed: f32,
	/// Show the particle when the particle setting of the client is "minimal", and to players
	/// up to 512 blocks away.
	pub force: bool,
}

impl ParticleEffect {
	/// One particle, with no spread and no speed.
	pub fn new(particle: Particle) -> Self {
		Self {
			particle,
			count: 1,
			offset: (0.0, 0.0, 0.0),
			speed: 0.0,
			force: false,
		}
	}

	pub fn count(mut self, count: i32) -> Self {
		self.count = count.max(0);
		self
	}

	pub fn offset(mut self, x: f32, y: f32, z: f32) -> Self {
		self.offset = (x, y, z);
		self
	}

	pub fn speed(mut self, speed: f32) -> Self {
		self.speed = speed;
		self
	}

	pub fn force(mut self, force: bool) -> Self {
		self.force = force;
		self
	}

	/// The distance at which players get the particle.
	pub fn view_distance(&self) -> f64 {
		if self.force {
			FORCE_VIEW_DISTANCE
		} else {
			VIEW_DISTANCE
		}
	}

	pub(crate) fn packet(&self, position: Vec3) -> Packet {
		let (x, y, z) = self.offset;
		ParticlePacketPacket::new(
			self.particle.clone(),
			self.force,
			self.force,
			position.x,
			position.y,
			position.z,
			x,
			y,
			z,
			// 26.3 has a speed for each axis. `/particle` has one speed, so use it on all axes.
			self.speed,
			self.speed,
			self.speed,
			VarInt(self.count),
			ParticleRandomizationType::Default,
		)
		.into()
	}
}

impl From<Particle> for ParticleEffect {
	fn from(particle: Particle) -> Self {
		Self::new(particle)
	}
}
