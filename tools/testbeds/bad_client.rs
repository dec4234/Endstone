//! Headless client for checking that the server rejects invalid traffic and keeps other players connected.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin bad_client -- <mode> [address] [name] [secret]`
//!
//! Modes that join, then send bad packets (the server must kick):
//! - `flood`: 2000 rotation packets at once.
//! - `nan`: a position with NaN.
//! - `far`: a position 40 000 000 blocks away.
//! - `garbage`: 50 frames with an unknown packet ID.
//! - `big`: a compressed packet that says it is 9 MB.
//! - `bomb`: a compressed packet that expands to more than its length.
//! - `good`: no bad packets; stays for 60 seconds (a control for the other players).
//!
//! Modes for the login:
//! - `slow`: send the handshake, then nothing (the login timeout must close the connection).
//! - `badname`: log in with a name that has a space.
//! - `transfer`: log in with the transfer intent.
//! - `velocity`: act as a Velocity proxy with `secret` (forwarded address 203.0.113.9).
//! - `legacy`: act as a BungeeCord proxy (forwarded address 198.51.100.4).

use flate2::Compression;
use flate2::write::ZlibEncoder;
use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::packets::packet_parts::player::{ChatMode, DisplayedSkinParts, MainHand, ParticleStatus};
use sandstone::protocol::packets::packet_parts::{LoginPluginSpec, PlayerPositionFlags};
use sandstone::protocol::packets::*;
use sandstone::protocol::serialization::{McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use sandstone::util::encryption::aes::generate_shared_secret;
use sandstone::util::encryption::rsa::{decode_public_key, encrypt_with_public_key};
use scaffolding::network::login::{GameProfile, offline_uuid};
use scaffolding::network::proxy;
use std::io::Write;
use std::time::{Duration, Instant};
use uuid::Uuid;

struct Args {
	mode: String,
	address: String,
	name: String,
	secret: String,
}

/// How the login ended.
enum Login {
	Joined(Box<CraftConnection>),
	Refused(String),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	simple_logger::SimpleLogger::new().with_level(log::LevelFilter::Info).init()?;
	let mut args = std::env::args().skip(1);
	let args = Args {
		mode: args.next().unwrap_or_else(|| "good".to_string()),
		address: args.next().unwrap_or_else(|| "127.0.0.1:25565".to_string()),
		name: args.next().unwrap_or_else(|| "BadClient".to_string()),
		secret: args.next().unwrap_or_default(),
	};

	if args.mode == "slow" {
		let mut conn = CraftConnection::connect(&args.address).await?;
		handshake(&mut conn, &args, host(&args.address).to_string(), 2).await?;
		let start = Instant::now();
		// The server closes the connection at the login timeout.
		let result = tokio::time::timeout(Duration::from_secs(120), conn.receive_packet()).await;
		println!("RESULT slow: after {:.1} s: {:?}", start.elapsed().as_secs_f64(), result.map(|r| r.map(|_| "a packet")));
		return Ok(());
	}

	let mut conn = match login(&args).await? {
		Login::Joined(conn) => *conn,
		Login::Refused(reason) => {
			println!("RESULT {}: login refused: {reason}", args.mode);
			return Ok(());
		}
	};
	println!("Joined as {}", args.name);

	// Wait for the first position, so the server has the player in its world.
	let deadline = Instant::now() + Duration::from_secs(10);
	while Instant::now() < deadline {
		if let Some(reason) = poll(&mut conn, Duration::from_millis(100)).await? {
			println!("RESULT {}: kicked before the test: {reason}", args.mode);
			return Ok(());
		}
	}

	// The server can close the connection while the client still sends. Then the kick message can
	// be lost (the server log has the reason).
	if let Err(e) = send_bad_packets(&mut conn, &args.mode).await {
		println!("RESULT {}: connection closed while sending: {e}", args.mode);
		return Ok(());
	}

	let stay = Duration::from_secs(if args.mode == "good" {
		60
	} else {
		10
	});
	let deadline = Instant::now() + stay;
	while Instant::now() < deadline {
		match poll(&mut conn, Duration::from_millis(100)).await {
			Ok(Some(reason)) => {
				println!("RESULT {}: kicked: {reason}", args.mode);
				return Ok(());
			}
			Ok(None) => {}
			Err(e) => {
				println!("RESULT {}: connection closed: {e}", args.mode);
				return Ok(());
			}
		}
	}
	println!("RESULT {}: still connected after {} s", args.mode, stay.as_secs());
	Ok(())
}

async fn send_bad_packets(conn: &mut CraftConnection, mode: &str) -> anyhow::Result<()> {
	let position = |x: f64| Packet::SetPlayerPosition(SetPlayerPositionPacket::new(x, 0.0, 0.0, PlayerPositionFlags::new(true, false)));
	let compression = conn.compression_threshold;
	match mode {
		"flood" => {
			for i in 0..2000 {
				let packet = Packet::SetPlayerRotation(SetPlayerRotationPacket::new((i % 360) as f32, 0.0, PlayerPositionFlags::new(true, false)));
				conn.send_packet(packet).await?;
			}
		}
		"nan" => conn.send_packet(position(f64::NAN)).await?,
		"far" => conn.send_packet(position(4.0e7)).await?,
		"garbage" => {
			for _ in 0..50 {
				// Packet ID 0x7F is not a serverbound PLAY packet.
				write_frame(conn, compression, &[0x7F, 1, 2, 3]).await?;
			}
		}
		"big" => {
			let mut body = McSerializer::new();
			VarInt(9_000_000).mc_serialize(&mut body)?;
			body.output.extend_from_slice(&zlib(&[0; 1000]));
			write_raw_frame(conn, &body.output).await?;
		}
		"bomb" => {
			let mut body = McSerializer::new();
			VarInt(300).mc_serialize(&mut body)?;
			body.output.extend_from_slice(&zlib(&vec![0; 10_000_000]));
			write_raw_frame(conn, &body.output).await?;
		}
		"good" | "velocity" | "legacy" | "transfer" | "badname" => {}
		other => anyhow::bail!("unknown mode {other}"),
	}
	Ok(())
}

fn host(address: &str) -> &str {
	address.rsplit_once(':').map_or(address, |(h, _)| h)
}

async fn handshake(conn: &mut CraftConnection, args: &Args, server_address: String, intent: i32) -> anyhow::Result<()> {
	let port = args.address.rsplit_once(':').map_or(Ok(25565), |(_, p)| p.parse())?;
	conn.send_packet(Packet::Handshaking(HandshakingPacket {
		protocol_version: VarInt(ProtocolVerison::latest().get_version_number() as i32),
		server_address,
		port,
		next_state: VarInt(intent),
	}))
	.await?;
	conn.change_state(PacketState::LOGIN);
	Ok(())
}

/// The profile that the fake proxy forwards.
fn forwarded_profile(name: &str) -> GameProfile {
	GameProfile {
		name: name.to_string(),
		// Not the offline UUID, so the server log shows that the forwarded UUID is used.
		uuid: Uuid::new_v5(&Uuid::NAMESPACE_OID, name.as_bytes()),
		properties: Vec::new(),
	}
}

async fn login(args: &Args) -> anyhow::Result<Login> {
	let mut conn = CraftConnection::connect(&args.address).await?;
	let mut name = args.name.clone();
	let (server_address, intent) = match args.mode.as_str() {
		"legacy" => {
			let profile = forwarded_profile(&name);
			(format!("{}\0198.51.100.4\0{}", host(&args.address), profile.uuid.simple()), 2)
		}
		"transfer" => (host(&args.address).to_string(), 3),
		_ => (host(&args.address).to_string(), 2),
	};
	if args.mode == "badname" {
		name = "Bad Name".to_string();
	}
	handshake(&mut conn, args, server_address, intent).await?;
	conn.send_packet(Packet::LoginStart(LoginStartPacket {
		username: name.clone(),
		uuid: offline_uuid(&name),
	}))
	.await?;
	loop {
		match conn.receive_packet().await? {
			Packet::SetCompression(p) => conn.enable_compression(Some(p.threshold.0 as u32)),
			Packet::LoginPluginRequest(p) => {
				let response = if args.mode == "velocity" && proxy::VELOCITY_CHANNEL.split_once(':') == Some((p.channel.namespace(), p.channel.value())) {
					let data = proxy::encode_velocity(args.secret.as_bytes(), "203.0.113.9".parse()?, &forwarded_profile(&name));
					LoginPluginSpec::new(p.message_id, data)
				} else {
					// A vanilla client does not know the channel.
					LoginPluginSpec::unknown(p.message_id)
				};
				conn.send_packet(Packet::LoginPluginResponse(LoginPluginResponsePacket::new(response))).await?;
			}
			// An offline server can still ask for encryption (Scaffolding does). Answer it, and do not
			// ask Mojang.
			Packet::EncryptionRequest(p) => {
				let key = decode_public_key(p.public_key.slice())?;
				let secret = generate_shared_secret();
				conn.send_packet(Packet::EncryptionResponse(EncryptionResponsePacket::new(
					encrypt_with_public_key(&key, &secret)?.into(),
					encrypt_with_public_key(&key, p.verify_token.slice())?.into(),
				)))
				.await?;
				conn.set_shared_secret(&secret)?;
			}
			Packet::LoginDisconnect(p) => return Ok(Login::Refused(format!("{:?}", p.reason))),
			Packet::LoginSuccess(p) => {
				println!("Login success: {} ({})", p.username, p.uuid);
				break;
			}
			other => anyhow::bail!("Login failed: {other:?}"),
		}
	}
	conn.send_packet(Packet::LoginAcknowledged(LoginAcknowledgedPacket {})).await?;
	conn.change_state(PacketState::CONFIGURATION);
	conn.send_packet(Packet::ClientInformation(ClientInformationPacket {
		locale: "en_us".to_string(),
		view_distance: 4,
		chat_mode: ChatMode::Enabled,
		chat_colors: true,
		displayed_skin_parts: DisplayedSkinParts::new(true, true, true, true, true, true, true),
		main_hand: MainHand::Right,
		enable_text_filtering: false,
		allow_server_listing: true,
		particle_status: ParticleStatus::All,
	}))
	.await?;
	loop {
		match conn.receive_packet().await? {
			Packet::ClientboundKnownPacks(p) => {
				conn.send_packet(Packet::ServerboundKnownPacks(ServerboundKnownPacksPacket {
					entries: p.entries,
				}))
				.await?;
			}
			Packet::FinishConfiguration(_) => break,
			_ => {}
		}
	}
	conn.send_packet(Packet::AcknowledgeFinishConfiguration(AcknowledgeFinishConfigurationPacket {})).await?;
	conn.change_state(PacketState::PLAY);
	Ok(Login::Joined(Box::new(conn)))
}

/// Handle the packets that come in `time`: keep-alive, teleports, chunk batches, messages.
/// Returns the kick reason if the server sent Disconnect.
async fn poll(conn: &mut CraftConnection, time: Duration) -> anyhow::Result<Option<String>> {
	let end = Instant::now() + time;
	loop {
		let left = end.saturating_duration_since(Instant::now());
		if left.is_zero() {
			return Ok(None);
		}
		let packet = match tokio::time::timeout(left, conn.receive_packet()).await {
			Err(_) => return Ok(None),
			Ok(Err(NetworkError::NoDataReceived)) => anyhow::bail!("the server closed the connection"),
			Ok(Err(NetworkError::SerializingErr(_))) => continue,
			Ok(Err(e)) => return Err(e.into()),
			Ok(Ok(packet)) => packet,
		};
		match packet {
			Packet::DisconnectPlay(p) => return Ok(Some(format!("{:?}", p.reason))),
			Packet::SyncPlayerPosition(p) => {
				conn.send_packet(Packet::ConfirmTeleport(ConfirmTeleportPacket::new(p.teleport_id, p.x, p.y, p.z, p.yaw, p.pitch)))
					.await?
			}
			Packet::ClientboundKeepAlive(p) => {
				conn.send_packet(Packet::ServerboundKeepAlive(ServerboundKeepAlivePacket {
					keep_alive_id: p.keep_alive_id,
				}))
				.await?
			}
			Packet::ChunkBatchFinished(_) => {
				conn.send_packet(Packet::ChunkBatchReceived(ChunkBatchReceivedPacket {
					rate: 25.0,
				}))
				.await?
			}
			Packet::SystemChatMessage(p) => println!("Chat: {:?}", p.content),
			_ => {}
		}
	}
}

fn zlib(data: &[u8]) -> Vec<u8> {
	let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
	enc.write_all(data).expect("writes to a Vec do not fail");
	enc.finish().expect("writes to a Vec do not fail")
}

/// Write `body` (packet ID and data) as one frame, uncompressed (Data Length 0 if compression is
/// on).
async fn write_frame(conn: &mut CraftConnection, compression: Option<u32>, body: &[u8]) -> anyhow::Result<()> {
	let mut inner = McSerializer::new();
	if compression.is_some() {
		VarInt(0).mc_serialize(&mut inner)?;
	}
	inner.output.extend_from_slice(body);
	write_raw_frame(conn, &inner.output).await
}

/// Write a length prefix and `frame_body` (everything after the length).
async fn write_raw_frame(conn: &mut CraftConnection, frame_body: &[u8]) -> anyhow::Result<()> {
	let mut frame = McSerializer::new();
	VarInt(frame_body.len() as i32).mc_serialize(&mut frame)?;
	frame.output.extend_from_slice(frame_body);
	conn.send_raw(&frame.output).await?;
	Ok(())
}
