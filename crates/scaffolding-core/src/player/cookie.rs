//! The Transfer and Cookie API: send a player to another server, and keep small data on the
//! client between servers.
//!
//! A cookie is data that the client keeps for the server (at most 5120 bytes for each key). The
//! client keeps its cookies through a transfer, so a server can give data to the next server: for
//! example, the game that the player wants to join. The client can change a cookie, so sign the
//! data (for example with an HMAC) if the next server must trust it.
//!
//! The answer to `Player::request_cookie` comes later as the `CookieReceived` event.

use crate::network::guard::MAX_COOKIE_SIZE;
use crate::player::Player;
use sandstone::protocol::packets::{CookieRequestPlayPacket, StoreCookiePacket, TransferPacket};
use sandstone::protocol_types::datatypes::internal_types::Identifier;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::fmt::{Display, Formatter};

/// A cookie that the server cannot send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookieError {
	/// The key is not a valid resource location (`namespace:path`).
	BadKey(String),
	/// The data is larger than 5120 bytes.
	TooLarge(usize),
}

impl Display for CookieError {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		match self {
			CookieError::BadKey(key) => write!(f, "{key:?} is not a valid cookie key"),
			CookieError::TooLarge(size) => write!(f, "a cookie has at most {MAX_COOKIE_SIZE} bytes, not {size}"),
		}
	}
}

impl std::error::Error for CookieError {}

fn key(key: &str) -> Result<Identifier, CookieError> {
	key.parse().map_err(|_| CookieError::BadKey(key.to_string()))
}

impl Player {
	/// Send the player to another server with the Transfer packet. The client disconnects, then
	/// joins `host:port`, and keeps its cookies. The other server must accept transfers (on
	/// Scaffolding and vanilla: `accepts_transfers`). The `PlayerLeave` event fires when the
	/// connection closes.
	pub fn send_to_server(&self, host: impl Into<String>, port: u16) {
		self.connection.send(TransferPacket::new(host.into(), VarInt(port as i32)));
	}

	/// True if a Transfer packet of another server sent the player here.
	pub fn was_transferred(&self) -> bool {
		self.connection.transferred()
	}

	/// Store a cookie on the client. `key` is a resource location, for example
	/// `"mygame:ticket"`. The client keeps the cookie until it closes the game.
	pub fn store_cookie(&self, key: &str, payload: &[u8]) -> Result<(), CookieError> {
		if payload.len() > MAX_COOKIE_SIZE {
			return Err(CookieError::TooLarge(payload.len()));
		}
		self.connection.send(StoreCookiePacket::new(self::key(key)?, payload.to_vec().into()));
		Ok(())
	}

	/// Ask the client for the cookie with `key`. The `CookieReceived` event fires with the
	/// answer. A client with no cookie for the key answers with no data.
	pub fn request_cookie(&self, key: &str) -> Result<(), CookieError> {
		self.connection.send(CookieRequestPlayPacket::new(self::key(key)?));
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use crate::game::tests::{packets, setup};
	use sandstone::protocol::packets::Packet;

	#[test]
	fn cookies_and_transfer_send_packets() {
		let (ctx, player, _, mut rx) = setup(2);
		packets(&mut rx);
		let p = ctx.players.get(player).unwrap();
		p.store_cookie("test:ticket", b"abc").unwrap();
		p.request_cookie("test:ticket").unwrap();
		p.send_to_server("lobby.example.com", 25566);
		let sent = packets(&mut rx);
		assert!(matches!(&sent[0], Packet::StoreCookie(c) if c.key.namespace() == "test" && c.key.value() == "ticket" && c.payload.slice() == b"abc"));
		assert!(matches!(&sent[1], Packet::CookieRequestPlay(_)));
		assert!(matches!(&sent[2], Packet::Transfer(t) if t.host == "lobby.example.com" && t.port.0 == 25566));

		assert!(p.store_cookie("test:big", &[0; 5121]).is_err());
		assert!(p.request_cookie("Not A Key").is_err());
		assert!(!p.was_transferred());
	}
}
