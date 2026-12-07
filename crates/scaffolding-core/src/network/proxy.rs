//! Player data forwarding from a proxy: Velocity modern forwarding and the legacy BungeeCord
//! format. See `ProxyConfig`.
//!
//! A proxy checks the account of the player, then connects to this server in offline mode. It
//! gives the real address, the UUID and the skin of the player to this server:
//!
//! - **Legacy (BungeeCord)**: the server address of the handshake is
//!   `host\0address\0uuid\0properties`. The properties are JSON. Nothing signs this data, so
//!   the server must accept connections only from the proxy.
//! - **Velocity modern**: after Login Start, the server sends a Login Plugin Request on the
//!   `velocity:player_info` channel. The proxy answers with the data and an HMAC-SHA256
//!   signature that uses the forwarding secret.

use crate::network::login::{GameProfile, ProfileProperty};
#[cfg(feature = "velocity")]
use hmac::{Hmac, KeyInit, Mac};
#[cfg(feature = "velocity")]
use sandstone::protocol::packets::packet_parts::ProtocolPropertyElement;
#[cfg(feature = "velocity")]
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
#[cfg(feature = "velocity")]
use sandstone::protocol::serialization::{McDeserialize, McDeserializer, McSerialize, McSerializer};
#[cfg(feature = "velocity")]
use sandstone::protocol_types::datatypes::var_types::VarInt;
use serde::Deserialize;
#[cfg(feature = "velocity")]
use sha2::Sha256;
use std::net::IpAddr;
use uuid::Uuid;

/// The channel of the Velocity login plugin message.
pub const VELOCITY_CHANNEL: &str = "velocity:player_info";
/// The Velocity forwarding version that Scaffolding asks for (`MODERN_DEFAULT`). Later versions add
/// chat signing keys, which Scaffolding does not use.
pub const VELOCITY_VERSION: u8 = 1;
/// The length of the HMAC-SHA256 signature at the start of the Velocity data.
#[cfg(feature = "velocity")]
const SIGNATURE_LENGTH: usize = 32;

/// The player data that a proxy forwarded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forwarded {
	/// The address of the player (not of the proxy).
	pub address: IpAddr,
	/// The profile that the proxy checked.
	pub profile: GameProfile,
}

/// The JSON form of a property in the legacy format.
#[derive(Deserialize)]
struct JsonProperty {
	name: String,
	value: String,
	signature: Option<String>,
}

/// Read the legacy (BungeeCord) data in the server address of the handshake. `username` is the
/// name from Login Start, because the legacy data has no name.
pub fn parse_legacy(server_address: &str, username: &str) -> Result<Forwarded, String> {
	let parts: Vec<&str> = server_address.split('\0').collect();
	if parts.len() != 3 && parts.len() != 4 {
		return Err("the handshake has no forwarded data".to_string());
	}
	let address = parse_address(parts[1])?;
	let uuid = Uuid::parse_str(parts[2]).map_err(|e| format!("bad forwarded UUID: {e}"))?;
	let properties = match parts.get(3) {
		None => Vec::new(),
		Some(json) => serde_json::from_str::<Vec<JsonProperty>>(json)
			.map_err(|e| format!("bad forwarded properties: {e}"))?
			.into_iter()
			.map(|p| ProfileProperty {
				name: p.name,
				value: p.value,
				signature: p.signature,
			})
			.collect(),
	};
	Ok(Forwarded {
		address,
		profile: GameProfile {
			name: username.to_string(),
			uuid,
			properties,
		},
	})
}

/// The data of the Velocity Login Plugin Request: the highest forwarding version that the server
/// can read.
pub fn velocity_request_data() -> Vec<u8> {
	vec![VELOCITY_VERSION]
}

/// Check the signature of the Velocity data with `secret`, then read it.
#[cfg(feature = "velocity")]
pub fn parse_velocity(secret: &[u8], data: &[u8]) -> Result<Forwarded, String> {
	if data.len() < SIGNATURE_LENGTH {
		return Err("the forwarded data is too short".to_string());
	}
	let (signature, payload) = data.split_at(SIGNATURE_LENGTH);
	let mut mac = Hmac::<Sha256>::new_from_slice(secret).map_err(|e| e.to_string())?;
	mac.update(payload);
	if mac.verify_slice(signature).is_err() {
		return Err("the forwarding secret is not the same as the secret of the proxy".to_string());
	}

	let mut d = McDeserializer::new(payload);
	let read_err = |e| format!("bad forwarded data: {e}");
	let version = VarInt::mc_deserialize(&mut d).map_err(read_err)?.0;
	if version < 1 {
		return Err(format!("unknown forwarding version {version}"));
	}
	let address = parse_address(&String::mc_deserialize(&mut d).map_err(read_err)?)?;
	let uuid = Uuid::mc_deserialize(&mut d).map_err(read_err)?;
	let name = String::mc_deserialize(&mut d).map_err(read_err)?;
	let properties = PrefixedArray::<ProtocolPropertyElement>::mc_deserialize(&mut d).map_err(read_err)?;
	// A later version has more data (chat keys) after the properties. Scaffolding does not use it.
	Ok(Forwarded {
		address,
		profile: GameProfile {
			name,
			uuid,
			properties: properties
				.slice()
				.iter()
				.map(|p| ProfileProperty {
					name: p.name.clone(),
					value: p.value.clone(),
					signature: p.signature.clone().into(),
				})
				.collect(),
		},
	})
}

/// Make the Velocity data that a proxy sends, signed with `secret`. For tests and test clients.
#[cfg(feature = "velocity")]
pub fn encode_velocity(secret: &[u8], address: IpAddr, profile: &GameProfile) -> Vec<u8> {
	let mut s = McSerializer::new();
	let properties = PrefixedArray::new(
		profile
			.properties
			.iter()
			.map(|p| ProtocolPropertyElement {
				name: p.name.clone(),
				value: p.value.clone(),
				signature: p.signature.clone().into(),
			})
			.collect(),
	);
	// These serializers cannot fail for these types.
	let _ = VarInt(VELOCITY_VERSION as i32).mc_serialize(&mut s);
	let _ = address.to_string().mc_serialize(&mut s);
	let _ = profile.uuid.mc_serialize(&mut s);
	let _ = profile.name.mc_serialize(&mut s);
	let _ = properties.mc_serialize(&mut s);

	let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC takes a key of any length");
	mac.update(&s.output);
	let mut data = mac.finalize().into_bytes().to_vec();
	data.extend_from_slice(&s.output);
	data
}

/// An IP address, also in brackets (`[::1]`).
fn parse_address(text: &str) -> Result<IpAddr, String> {
	text.trim_start_matches('[').trim_end_matches(']').parse().map_err(|_| format!("bad forwarded address {text:?}"))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn profile() -> GameProfile {
		GameProfile {
			name: "Alice".to_string(),
			uuid: Uuid::parse_str("069a79f4-44e9-4726-a5be-fca90e38aaf5").unwrap(),
			properties: vec![ProfileProperty {
				name: "textures".to_string(),
				value: "abc".to_string(),
				signature: Some("sig".to_string()),
			}],
		}
	}

	#[cfg(feature = "velocity")]
	#[test]
	fn velocity_round_trip() {
		let address: IpAddr = "203.0.113.7".parse().unwrap();
		let data = encode_velocity(b"secret", address, &profile());
		let forwarded = parse_velocity(b"secret", &data).unwrap();
		assert_eq!(forwarded.address, address);
		assert_eq!(forwarded.profile, profile());
	}

	#[cfg(feature = "velocity")]
	#[test]
	fn velocity_refuses_a_wrong_secret_or_changed_data() {
		let data = encode_velocity(b"secret", "::1".parse().unwrap(), &profile());
		assert!(parse_velocity(b"other", &data).unwrap_err().contains("secret"));
		let mut changed = data.clone();
		*changed.last_mut().unwrap() ^= 1;
		assert!(parse_velocity(b"secret", &changed).is_err());
		assert!(parse_velocity(b"secret", &data[..10]).is_err());
	}

	#[test]
	fn legacy_format() {
		let address = "play.example.com\x00198.51.100.4\x00069a79f444e94726a5befca90e38aaf5\x00[{\"name\":\"textures\",\"value\":\"abc\",\"signature\":\"sig\"}]";
		let forwarded = parse_legacy(address, "Alice").unwrap();
		assert_eq!(forwarded.address, "198.51.100.4".parse::<IpAddr>().unwrap());
		assert_eq!(forwarded.profile, profile());

		// No properties.
		let forwarded = parse_legacy("host\x00::1\x00069a79f444e94726a5befca90e38aaf5", "Alice").unwrap();
		assert!(forwarded.profile.properties.is_empty());

		// A direct connection has no forwarded data.
		assert!(parse_legacy("localhost", "Alice").is_err());
		assert!(parse_legacy("host\x00not-an-ip\x00069a79f444e94726a5befca90e38aaf5", "Alice").is_err());
	}
}
