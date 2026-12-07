//! The packet guard of each connection: the packet rate limit and the checks of strings and
//! numbers in PLAY packets from clients.
//!
//! The guard runs on the connection task, before a packet goes to the game loop, so a client
//! that sends too many packets or bad values uses no game thread time. The limits are in
//! `NetworkLimits`. The checks use the vanilla limits:
//!
//! - **Kick**: values that a vanilla client never sends and that vanilla does not accept (a NaN
//!   or very large position, a string that is longer than the vanilla decoder allows).
//! - **Drop**: values that vanilla ignores (a rename that is too long, a click position outside
//!   the block). A dropped packet counts as an invalid packet.

use crate::config::NetworkLimits;
use sandstone::protocol::packets::Packet;
use std::time::{Duration, Instant};

/// The vanilla limit for horizontal coordinates in movement packets.
pub const MAX_HORIZONTAL: f64 = 3.0e7;
/// The vanilla limit for the Y coordinate in movement packets.
pub const MAX_VERTICAL: f64 = 2.0e7;
/// The vanilla length limits, in characters (UTF-16 units in vanilla; characters here).
const MAX_SIGN_LINE: usize = 384;
const MAX_BOOK_PAGES: usize = 100;
const MAX_BOOK_PAGE: usize = 1024;
const MAX_BOOK_TITLE: usize = 32;
const MAX_RENAME: usize = 50;
const MAX_LOCALE: usize = 16;
const MAX_SUGGESTION_TEXT: usize = 32500;
/// The vanilla limit for the data of a serverbound plugin message, in bytes.
const MAX_PLUGIN_MESSAGE: usize = 32767;
/// The vanilla limit for a cookie, in bytes.
pub const MAX_COOKIE_SIZE: usize = 5120;
/// The length of one rate window.
const WINDOW: Duration = Duration::from_secs(1);

/// What to do with a packet that has a bad value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
	/// Disconnect the client with this reason.
	Kick(&'static str),
	/// Do not give the packet to the game loop.
	Drop(&'static str),
}

/// Check the values of a PLAY packet from a client.
pub fn validate(packet: &Packet) -> Result<(), Invalid> {
	use Invalid::{Drop, Kick};
	let too_long = |s: &str, max: usize| s.len() > max && s.chars().count() > max;
	match packet {
		Packet::SetPlayerPosition(p) => check_move(p.x, p.y, p.z, 0.0, 0.0).map_err(|_| Kick("Invalid move player packet received")),
		Packet::SetPlayerPositionRotation(p) => check_move(p.x, p.y, p.z, p.yaw, p.pitch).map_err(|_| Kick("Invalid move player packet received")),
		Packet::SetPlayerRotation(p) => check_move(0.0, 0.0, 0.0, p.yaw, p.pitch).map_err(|_| Kick("Invalid move player packet received")),
		Packet::MoveVehicleServer(p) => check_move(p.x, p.y, p.z, p.yaw, p.pitch).map_err(|_| Kick("Invalid move vehicle packet received")),
		Packet::UseItemOn(p) => {
			let inside = |c: f32| c.is_finite() && (-1.0e-7..=1.0 + 1.0e-7).contains(&c);
			if inside(p.cursor_position_x) && inside(p.cursor_position_y) && inside(p.cursor_position_z) {
				Ok(())
			} else {
				Err(Drop("click position outside the block"))
			}
		}
		Packet::UseItem(p) if !p.yaw.is_finite() || !p.pitch.is_finite() => Err(Drop("bad use item rotation")),
		Packet::UpdateSign(p) => {
			if [&p.line_1, &p.line_2, &p.line_3, &p.line_4].iter().any(|line| too_long(line, MAX_SIGN_LINE)) {
				Err(Kick("Sign text is too long"))
			} else {
				Ok(())
			}
		}
		Packet::EditBook(p) => {
			let pages = p.entries.slice();
			if pages.len() > MAX_BOOK_PAGES || pages.iter().any(|page| too_long(page, MAX_BOOK_PAGE)) || p.title.value().is_some_and(|t| too_long(t, MAX_BOOK_TITLE)) {
				Err(Kick("Book is too long"))
			} else {
				Ok(())
			}
		}
		Packet::RenameItem(p) if too_long(&p.item_name, MAX_RENAME) => Err(Drop("item name is too long")),
		Packet::ClientInformationPlay(p) if too_long(&p.locale, MAX_LOCALE) => Err(Kick("Invalid client information")),
		Packet::CommandSuggestionsRequest(p) if too_long(&p.text, MAX_SUGGESTION_TEXT) => Err(Kick("Command is too long")),
		Packet::ServerboundPluginMessagePlay(p) if p.data.len() > MAX_PLUGIN_MESSAGE => Err(Kick("Payload may not be larger than 32767 bytes")),
		Packet::CookieResponsePlay(p) if p.payload.value().is_some_and(|data| data.slice().len() > MAX_COOKIE_SIZE) => Err(Kick("Cookie is too large")),
		_ => Ok(()),
	}
}

/// Vanilla `containsInvalidValues` and the coordinate limits.
fn check_move(x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> Result<(), ()> {
	let ok = x.is_finite() && y.is_finite() && z.is_finite() && yaw.is_finite() && pitch.is_finite() && x.abs() <= MAX_HORIZONTAL && z.abs() <= MAX_HORIZONTAL && y.abs() <= MAX_VERTICAL;
	if ok {
		Ok(())
	} else {
		Err(())
	}
}

/// What the connection does with a received packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
	/// Give the packet to the game loop.
	Accept,
	/// Do not give the packet to the game loop. The text is for the log.
	Drop(&'static str),
	/// Disconnect the client with this reason.
	Kick(String),
}

/// The rate limits of one connection. Counts in windows of one second.
#[derive(Debug)]
pub struct PacketGuard {
	limits: NetworkLimits,
	window_start: Instant,
	packets: u32,
	invalid: u32,
}

impl PacketGuard {
	pub fn new(limits: NetworkLimits, now: Instant) -> Self {
		Self {
			limits,
			window_start: now,
			packets: 0,
			invalid: 0,
		}
	}

	fn roll(&mut self, now: Instant) {
		if now.duration_since(self.window_start) >= WINDOW {
			self.window_start = now;
			self.packets = 0;
			self.invalid = 0;
		}
	}

	/// Count and check a packet that was received at `now`.
	pub fn check(&mut self, now: Instant, packet: &Packet) -> Verdict {
		self.roll(now);
		self.packets += 1;
		if self.limits.max_packets_per_second > 0 && self.packets > self.limits.max_packets_per_second {
			return Verdict::Kick("You are sending too many packets".to_string());
		}
		match validate(packet) {
			Ok(()) => Verdict::Accept,
			Err(Invalid::Kick(reason)) => Verdict::Kick(reason.to_string()),
			Err(Invalid::Drop(reason)) => match self.count_invalid(now) {
				Ok(()) => Verdict::Drop(reason),
				Err(kick) => Verdict::Kick(kick),
			},
		}
	}

	/// Count a packet that the server could not read or that was dropped. `Err` is the kick
	/// reason when there are too many.
	pub fn count_invalid(&mut self, now: Instant) -> Result<(), String> {
		self.roll(now);
		self.invalid += 1;
		if self.invalid > self.limits.max_invalid_packets_per_second {
			Err("You are sending too many invalid packets".to_string())
		} else {
			Ok(())
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::packets::packet_parts::PlayerPositionFlags;
	use sandstone::protocol::packets::{RenameItemPacket, SetPlayerPositionPacket, SetPlayerRotationPacket};

	fn position(x: f64, y: f64, z: f64) -> Packet {
		Packet::SetPlayerPosition(SetPlayerPositionPacket::new(x, y, z, PlayerPositionFlags::new(true, false)))
	}

	#[test]
	fn bad_positions_and_rotations_kick() {
		assert_eq!(validate(&position(1.0, 64.0, -5.0)), Ok(()));
		assert!(matches!(validate(&position(f64::NAN, 64.0, 0.0)), Err(Invalid::Kick(_))));
		assert!(matches!(validate(&position(0.0, f64::INFINITY, 0.0)), Err(Invalid::Kick(_))));
		assert!(matches!(validate(&position(3.1e7, 64.0, 0.0)), Err(Invalid::Kick(_))));
		assert!(matches!(validate(&position(0.0, 2.1e7, 0.0)), Err(Invalid::Kick(_))));
		let rotation = Packet::SetPlayerRotation(SetPlayerRotationPacket::new(f32::NAN, 0.0, PlayerPositionFlags::new(true, false)));
		assert!(matches!(validate(&rotation), Err(Invalid::Kick(_))));
	}

	#[test]
	fn long_rename_is_dropped() {
		assert_eq!(validate(&Packet::RenameItem(RenameItemPacket::new("a".repeat(50)))), Ok(()));
		assert!(matches!(validate(&Packet::RenameItem(RenameItemPacket::new("a".repeat(51)))), Err(Invalid::Drop(_))));
		// The limit is in characters, not bytes.
		assert_eq!(validate(&Packet::RenameItem(RenameItemPacket::new("é".repeat(50)))), Ok(()));
	}

	fn limits(packets: u32, invalid: u32) -> NetworkLimits {
		NetworkLimits {
			max_packets_per_second: packets,
			max_invalid_packets_per_second: invalid,
			..Default::default()
		}
	}

	#[test]
	fn too_many_packets_in_one_second_kick() {
		let start = Instant::now();
		let mut guard = PacketGuard::new(limits(10, 5), start);
		let packet = position(0.0, 64.0, 0.0);
		for _ in 0..10 {
			assert_eq!(guard.check(start, &packet), Verdict::Accept);
		}
		assert!(matches!(guard.check(start, &packet), Verdict::Kick(_)));

		// The count starts again in the next window.
		let mut guard = PacketGuard::new(limits(10, 5), start);
		for second in 0..5 {
			let now = start + Duration::from_secs(second);
			for _ in 0..10 {
				assert_eq!(guard.check(now, &packet), Verdict::Accept);
			}
		}
	}

	#[test]
	fn zero_turns_the_rate_limit_off() {
		let start = Instant::now();
		let mut guard = PacketGuard::new(limits(0, 5), start);
		for _ in 0..10_000 {
			assert_eq!(guard.check(start, &position(0.0, 64.0, 0.0)), Verdict::Accept);
		}
	}

	#[test]
	fn too_many_invalid_packets_kick() {
		let start = Instant::now();
		let mut guard = PacketGuard::new(limits(100, 2), start);
		let bad = Packet::RenameItem(RenameItemPacket::new("a".repeat(60)));
		assert!(matches!(guard.check(start, &bad), Verdict::Drop(_)));
		assert!(guard.count_invalid(start).is_ok());
		assert!(matches!(guard.check(start, &bad), Verdict::Kick(_)));
	}
}
