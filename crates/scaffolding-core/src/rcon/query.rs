//! The query server: the GameSpy 4 protocol over UDP, as vanilla `enable-query` uses it. Server
//! lists use it to get the MOTD, the player count, the player names and the plugins.
//!
//! A client first sends a handshake and gets a challenge token. Then it asks for the basic or
//! the full status with the token. A token is good for 30 seconds.

use crate::network::connection::SharedState;
use log::{debug, warn};
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::task::JoinHandle;

const MAGIC: [u8; 2] = [0xFE, 0xFD];
const TYPE_HANDSHAKE: u8 = 9;
const TYPE_STAT: u8 = 0;
/// A challenge token is good for this time.
const TOKEN_LIFETIME: Duration = Duration::from_secs(30);
/// Keep the tokens of at most this many addresses.
const MAX_TOKENS: usize = 8192;

/// The data of the query responses that only the game loop knows. The game loop updates it.
#[derive(Debug, Default)]
pub(crate) struct QueryInfo {
	player_names: Mutex<Vec<String>>,
	plugins: Mutex<Vec<String>>,
}

impl QueryInfo {
	pub(crate) fn set_player_names(&self, names: Vec<String>) {
		*self.player_names.lock().unwrap_or_else(PoisonError::into_inner) = names;
	}

	pub(crate) fn set_plugins(&self, names: Vec<String>) {
		*self.plugins.lock().unwrap_or_else(PoisonError::into_inner) = names;
	}

	fn player_names(&self) -> Vec<String> {
		self.player_names.lock().unwrap_or_else(PoisonError::into_inner).clone()
	}

	fn plugins(&self) -> Vec<String> {
		self.plugins.lock().unwrap_or_else(PoisonError::into_inner).clone()
	}
}

/// Bind the query socket and start its task.
///
/// # Errors
/// If the socket cannot bind.
pub(crate) async fn start(shared: Arc<SharedState>) -> anyhow::Result<JoinHandle<()>> {
	let address = &shared.config.query.bind_address;
	let socket = UdpSocket::bind(address).await.map_err(|e| anyhow::anyhow!("Cannot bind query to {address}: {e}"))?;
	Ok(tokio::spawn(run(socket, shared)))
}

async fn run(socket: UdpSocket, shared: Arc<SharedState>) {
	let mut tokens = Tokens::default();
	let mut buf = [0u8; 1460];
	loop {
		let (len, addr) = match socket.recv_from(&mut buf).await {
			Ok(received) => received,
			Err(e) => {
				// On Windows, an ICMP "port unreachable" for an earlier response comes as an error.
				debug!("Query receive error: {e}");
				continue;
			}
		};
		let Some(response) = respond(&buf[..len], addr, &mut tokens, &shared, Instant::now()) else {
			continue;
		};
		if let Err(e) = socket.send_to(&response, addr).await {
			warn!("Cannot send a query response to {addr}: {e}");
		}
	}
}

/// The challenge tokens of the clients.
#[derive(Default)]
struct Tokens {
	by_address: HashMap<SocketAddr, (i32, Instant)>,
	random: RandomState,
	counter: u64,
}

impl Tokens {
	/// A new token for the address. Returns `None` if there are too many clients now.
	fn issue(&mut self, addr: SocketAddr, now: Instant) -> Option<i32> {
		if self.by_address.len() >= MAX_TOKENS {
			self.by_address.retain(|_, (_, issued)| now.saturating_duration_since(*issued) < TOKEN_LIFETIME);
			if self.by_address.len() >= MAX_TOKENS {
				return None;
			}
		}
		self.counter = self.counter.wrapping_add(1);
		let mut hasher = self.random.build_hasher();
		hasher.write_u64(self.counter);
		// A positive value, like the vanilla tokens. The client sends it back as a number.
		let token = (hasher.finish() & 0x7FFF_FFFF) as i32;
		self.by_address.insert(addr, (token, now));
		Some(token)
	}

	fn is_valid(&self, addr: SocketAddr, token: i32, now: Instant) -> bool {
		self.by_address
			.get(&addr)
			.is_some_and(|&(t, issued)| t == token && now.saturating_duration_since(issued) < TOKEN_LIFETIME)
	}
}

/// The response to one datagram, or `None` if it gets no response.
fn respond(data: &[u8], addr: SocketAddr, tokens: &mut Tokens, shared: &SharedState, now: Instant) -> Option<Vec<u8>> {
	if data.get(0..2)? != MAGIC {
		return None;
	}
	let kind = *data.get(2)?;
	let session = data.get(3..7)?;
	let mut out = vec![kind];
	out.extend_from_slice(session);
	match kind {
		TYPE_HANDSHAKE => {
			let token = tokens.issue(addr, now)?;
			put_str(&mut out, &token.to_string());
		}
		TYPE_STAT => {
			let token = i32::from_be_bytes(data.get(7..11)?.try_into().ok()?);
			if !tokens.is_valid(addr, token, now) {
				return None;
			}
			let status = Status::of(shared);
			if data.len() >= 15 {
				status.write_full(&mut out);
			} else {
				status.write_basic(&mut out);
			}
		}
		_ => return None,
	}
	Some(out)
}

/// The values of a status response.
struct Status {
	motd: String,
	map: String,
	players: Vec<String>,
	online: usize,
	max_players: i32,
	port: u16,
	ip: String,
	plugins: Vec<String>,
}

impl Status {
	fn of(shared: &SharedState) -> Self {
		let config = &shared.config;
		let bind: Option<SocketAddr> = config.bind_address.parse().ok();
		Self {
			motd: strip_colors(&config.motd),
			map: config.level_name.clone(),
			players: shared.query.player_names(),
			online: shared.online_players.load(Ordering::Relaxed),
			max_players: config.max_players,
			port: bind.map_or(25565, |a| a.port()),
			ip: bind.map_or_else(|| "0.0.0.0".to_string(), |a| a.ip().to_string()),
			plugins: shared.query.plugins(),
		}
	}

	fn write_basic(&self, out: &mut Vec<u8>) {
		put_str(out, &self.motd);
		put_str(out, "SMP");
		put_str(out, &self.map);
		put_str(out, &self.online.to_string());
		put_str(out, &self.max_players.to_string());
		// The only little-endian value of the protocol.
		out.extend_from_slice(&self.port.to_le_bytes());
		put_str(out, &self.ip);
	}

	fn write_full(&self, out: &mut Vec<u8>) {
		out.extend_from_slice(b"splitnum\0\x80\0");
		// The vanilla form of the plugin list: "<server>: <plugin>; <plugin>".
		let mut plugins = format!("Scaffolding {}", env!("CARGO_PKG_VERSION"));
		if !self.plugins.is_empty() {
			plugins.push_str(": ");
			plugins.push_str(&self.plugins.join("; "));
		}
		let values = [
			("hostname", self.motd.clone()),
			("gametype", "SMP".to_string()),
			("game_id", "MINECRAFT".to_string()),
			("version", ProtocolVerison::latest().get_fancy_name()),
			("plugins", plugins),
			("map", self.map.clone()),
			("numplayers", self.online.to_string()),
			("maxplayers", self.max_players.to_string()),
			("hostport", self.port.to_string()),
			("hostip", self.ip.clone()),
		];
		for (key, value) in values {
			put_str(out, key);
			put_str(out, &value);
		}
		out.push(0);
		out.extend_from_slice(b"\x01player_\0\0");
		for name in &self.players {
			put_str(out, name);
		}
		out.push(0);
	}
}

/// Write a string and a 0 byte. A 0 byte in the text would end the string early, so it is
/// removed.
fn put_str(out: &mut Vec<u8>, text: &str) {
	out.extend(text.bytes().filter(|&b| b != 0));
	out.push(0);
}

/// Remove the legacy color codes (`&a` or `§a`) from the MOTD.
fn strip_colors(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut chars = text.chars();
	while let Some(c) = chars.next() {
		if c == '&' || c == '§' {
			match chars.next() {
				Some(code) if code.is_ascii_hexdigit() || "klmnorKLMNOR".contains(code) => {}
				Some(other) => {
					out.push(c);
					out.push(other);
				}
				None => out.push(c),
			}
		} else {
			out.push(c);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;

	const CLIENT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 5000);

	fn shared() -> SharedState {
		let shared = SharedState::new(ServerConfig {
			motd: "&aHello &lworld".into(),
			bind_address: "0.0.0.0:25570".into(),
			..ServerConfig::default()
		});
		shared.online_players.store(2, Ordering::Relaxed);
		shared.query.set_player_names(vec!["Alex".into(), "Steve".into()]);
		shared.query.set_plugins(vec!["Admin".into(), "Vanilla".into()]);
		shared
	}

	fn request(kind: u8, extra: &[u8]) -> Vec<u8> {
		let mut data = vec![0xFE, 0xFD, kind, 0, 0, 0, 1];
		data.extend_from_slice(extra);
		data
	}

	/// The strings of a response, after the type and the session.
	fn strings(response: &[u8]) -> Vec<String> {
		response[5..].split(|&b| b == 0).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
	}

	fn handshake(tokens: &mut Tokens, shared: &SharedState, now: Instant) -> i32 {
		let response = respond(&request(TYPE_HANDSHAKE, &[]), CLIENT, tokens, shared, now).unwrap();
		assert_eq!(&response[..5], &[TYPE_HANDSHAKE, 0, 0, 0, 1]);
		strings(&response)[0].parse().unwrap()
	}

	#[test]
	fn basic_status_after_a_handshake() {
		let shared = shared();
		let mut tokens = Tokens::default();
		let now = Instant::now();
		let token = handshake(&mut tokens, &shared, now);
		let response = respond(&request(TYPE_STAT, &token.to_be_bytes()), CLIENT, &mut tokens, &shared, now).unwrap();
		let values = strings(&response);
		assert_eq!(&values[..5], &["Hello world", "SMP", "world", "2", "20"]);
		// The port (25570, little-endian) comes before the IP.
		let port_at = 5 + values[..5].iter().map(|v| v.len() + 1).sum::<usize>();
		assert_eq!(&response[port_at..port_at + 2], &25570u16.to_le_bytes());
		assert_eq!(&response[port_at + 2..], b"0.0.0.0\0");
	}

	#[test]
	fn full_status_has_the_players_and_plugins() {
		let shared = shared();
		let mut tokens = Tokens::default();
		let now = Instant::now();
		let token = handshake(&mut tokens, &shared, now);
		let mut extra = token.to_be_bytes().to_vec();
		extra.extend_from_slice(&[0; 4]);
		let response = respond(&request(TYPE_STAT, &extra), CLIENT, &mut tokens, &shared, now).unwrap();
		let text = String::from_utf8_lossy(&response);
		assert!(text.contains(&format!("plugins\0Scaffolding {}: Admin; Vanilla\0", env!("CARGO_PKG_VERSION"))));
		assert!(text.contains("numplayers\x002\0"));
		assert!(text.ends_with("\x01player_\0\0Alex\0Steve\0\0"));
	}

	#[test]
	fn a_wrong_or_old_token_gets_no_response() {
		let shared = shared();
		let mut tokens = Tokens::default();
		let now = Instant::now();
		let token = handshake(&mut tokens, &shared, now);
		assert!(respond(&request(TYPE_STAT, &token.wrapping_add(1).to_be_bytes()), CLIENT, &mut tokens, &shared, now).is_none());
		assert!(respond(&request(TYPE_STAT, &token.to_be_bytes()), CLIENT, &mut tokens, &shared, now + TOKEN_LIFETIME).is_none());
		let other = SocketAddr::new(CLIENT.ip(), 5001);
		assert!(respond(&request(TYPE_STAT, &token.to_be_bytes()), other, &mut tokens, &shared, now).is_none());
		assert!(respond(&[0xFE, 0xFD], CLIENT, &mut tokens, &shared, now).is_none());
		assert!(respond(&request(7, &[]), CLIENT, &mut tokens, &shared, now).is_none());
	}

	#[test]
	fn colors_are_removed() {
		assert_eq!(strip_colors("&aA §lB &zC &"), "A B &zC &");
	}
}
