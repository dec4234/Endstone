//! The Source RCON packet format. All integers are little-endian i32:
//!
//! | field  | value                                                  |
//! |--------|--------------------------------------------------------|
//! | length | the size of the rest of the packet                     |
//! | id     | the request ID; the response has the same ID           |
//! | type   | 3 login, 2 command or login response, 0 command output |
//! | body   | the text, then a 0 byte, then a 0 byte for the padding |

use std::io;
use tokio::io::{AsyncRead, AsyncReadExt};

/// The output of a command.
pub(crate) const TYPE_RESPONSE: i32 = 0;
/// A command from the client, or the response to a login from the server.
pub(crate) const TYPE_COMMAND: i32 = 2;
pub(crate) const TYPE_AUTH_RESPONSE: i32 = 2;
/// A login with the password.
pub(crate) const TYPE_LOGIN: i32 = 3;

/// The ID of the response to a wrong password.
pub(crate) const AUTH_FAILED_ID: i32 = -1;

/// The smallest length: the ID, the type and the two 0 bytes.
const MIN_LENGTH: i32 = 10;
/// The largest length of a client packet. Vanilla reads at most 1460 bytes.
const MAX_REQUEST_LENGTH: i32 = 1460;
/// The most body bytes in one response packet (the vanilla value). Longer output goes in more
/// packets with the same ID.
pub(crate) const MAX_RESPONSE_BODY: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RconPacket {
	pub id: i32,
	pub kind: i32,
	pub body: String,
}

/// Read one client packet. Returns `None` if the client closed the connection before a new
/// packet.
///
/// # Errors
/// If the read fails, the connection closes in a packet, or the length is not valid.
pub(crate) async fn read_packet<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Option<RconPacket>> {
	read_limited(reader, MAX_REQUEST_LENGTH).await
}

/// Read one packet that has a length of at most `max_length`.
pub(crate) async fn read_limited<R: AsyncRead + Unpin>(reader: &mut R, max_length: i32) -> io::Result<Option<RconPacket>> {
	let mut length = [0u8; 4];
	match reader.read_exact(&mut length).await {
		Ok(_) => {}
		Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
		Err(e) => return Err(e),
	}
	let length = i32::from_le_bytes(length);
	if !(MIN_LENGTH..=max_length).contains(&length) {
		return Err(io::Error::new(io::ErrorKind::InvalidData, format!("bad packet length {length}")));
	}
	// The range check makes the length positive.
	let mut data = vec![0u8; length as usize];
	reader.read_exact(&mut data).await?;
	decode(&data).map(Some).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad packet"))
}

/// Read the part of a packet after the length.
fn decode(data: &[u8]) -> Option<RconPacket> {
	let id = i32::from_le_bytes(data.get(0..4)?.try_into().ok()?);
	let kind = i32::from_le_bytes(data.get(4..8)?.try_into().ok()?);
	let rest = data.get(8..)?;
	// The body stops at the first 0 byte. Some clients send no padding byte.
	let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
	let body = String::from_utf8_lossy(&rest[..end]).into_owned();
	Some(RconPacket {
		id,
		kind,
		body,
	})
}

/// Write a packet. The body must be at most `MAX_RESPONSE_BODY` bytes.
pub(crate) fn encode(id: i32, kind: i32, body: &str) -> Vec<u8> {
	let body = body.as_bytes();
	let length = 4 + 4 + body.len() + 2;
	let mut out = Vec::with_capacity(4 + length);
	// The caller keeps the body small, so the length fits.
	out.extend_from_slice(&(length as i32).to_le_bytes());
	out.extend_from_slice(&id.to_le_bytes());
	out.extend_from_slice(&kind.to_le_bytes());
	out.extend_from_slice(body);
	out.extend_from_slice(&[0, 0]);
	out
}

/// Split the output of a command into bodies of at most `MAX_RESPONSE_BODY` bytes. A split never
/// cuts a UTF-8 character. Empty output gives one empty body, so the client gets a response.
pub(crate) fn fragments(text: &str) -> Vec<&str> {
	let mut parts = Vec::new();
	let mut rest = text;
	while rest.len() > MAX_RESPONSE_BODY {
		let mut cut = MAX_RESPONSE_BODY;
		while !rest.is_char_boundary(cut) {
			cut -= 1;
		}
		let (part, tail) = rest.split_at(cut);
		parts.push(part);
		rest = tail;
	}
	parts.push(rest);
	parts
}

#[cfg(test)]
mod tests {
	use super::*;

	#[tokio::test]
	async fn reads_what_encode_writes() {
		let bytes = encode(7, TYPE_COMMAND, "list");
		assert_eq!(bytes.len(), 4 + 4 + 4 + 4 + 2);
		let packet = read_packet(&mut bytes.as_slice()).await.unwrap().unwrap();
		assert_eq!(
			packet,
			RconPacket {
				id: 7,
				kind: TYPE_COMMAND,
				body: "list".into()
			}
		);
	}

	#[tokio::test]
	async fn end_of_stream_is_none_and_bad_lengths_are_errors() {
		assert!(read_packet(&mut [].as_slice()).await.unwrap().is_none());
		let mut small = 4i32.to_le_bytes().to_vec();
		small.extend_from_slice(&[0; 4]);
		assert!(read_packet(&mut small.as_slice()).await.is_err());
		let large = 100_000i32.to_le_bytes();
		assert!(read_packet(&mut large.as_slice()).await.is_err());
		let negative = (-5i32).to_le_bytes();
		assert!(read_packet(&mut negative.as_slice()).await.is_err());
		// The length says 20 bytes, but only 10 come.
		let mut short = 20i32.to_le_bytes().to_vec();
		short.extend_from_slice(&[0; 10]);
		assert!(read_packet(&mut short.as_slice()).await.is_err());
	}

	#[test]
	fn long_output_is_split_on_character_boundaries() {
		assert_eq!(fragments(""), vec![""]);
		assert_eq!(fragments("abc"), vec!["abc"]);
		let text = "é".repeat(MAX_RESPONSE_BODY);
		let parts = fragments(&text);
		assert_eq!(parts.len(), 2);
		assert!(parts.iter().all(|p| p.len() <= MAX_RESPONSE_BODY));
		assert_eq!(parts.concat(), text);
	}
}
