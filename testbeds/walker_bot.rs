//! A headless test client (offline mode only). It joins a server, walks in a circle around its
//! spawn point, sneaks and punches from time to time, and logs the other players that it sees and
//! how many movement packets it gets for them. Use it as the second client of the milestone 5
//! test.
//!
//! Usage: `cargo run -p endstone-testbeds --bin walker_bot -- 127.0.0.1:25565 Walker`

use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::packets::packet_parts::player::{ChatMode, DisplayedSkinParts, MainHand, ParticleStatus};
use sandstone::protocol::packets::packet_parts::{PlayerInputFlags, PlayerPositionFlags};
use sandstone::protocol::packets::*;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use sandstone::util::encryption::aes::generate_shared_secret;
use sandstone::util::encryption::rsa::{decode_public_key, encrypt_with_public_key};
use std::collections::HashMap;
use std::time::Duration;
use uuid::Uuid;

async fn receive(conn: &mut CraftConnection) -> anyhow::Result<Packet> {
	Ok(conn.receive_packet().await?)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let address = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:25565".to_string());
	let name = std::env::args().nth(2).unwrap_or_else(|| "Walker".to_string());
	let (host, port) = address.rsplit_once(':').unwrap_or((&address, "25565"));
	let mut conn = CraftConnection::connect(&address).await?;

	conn.send_packet(Packet::Handshaking(HandshakingPacket {
		protocol_version: VarInt(ProtocolVerison::latest().get_version_number() as i32),
		server_address: host.to_string(),
		port: port.parse()?,
		next_state: VarInt(2),
	}))
	.await?;
	conn.change_state(PacketState::LOGIN);
	conn.send_packet(Packet::LoginStart(LoginStartPacket {
		username: name.clone(),
		uuid: Uuid::nil(),
	}))
	.await?;
	loop {
		match receive(&mut conn).await? {
			Packet::SetCompression(p) => conn.enable_compression(Some(p.threshold.0 as u32)),
			// An offline server can still ask for encryption (Endstone does). Answer it, and do not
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
			Packet::LoginSuccess(p) => {
				println!("Logged in as {} ({})", p.username, p.uuid);
				break;
			}
			other => anyhow::bail!("Login failed: {other:?}"),
		}
	}
	conn.send_packet(Packet::LoginAcknowledged(LoginAcknowledgedPacket {})).await?;
	conn.change_state(PacketState::CONFIGURATION);
	conn.send_packet(Packet::ClientInformation(ClientInformationPacket {
		locale: "en_us".to_string(),
		view_distance: 10,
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
		match receive(&mut conn).await? {
			Packet::ClientboundKnownPacks(p) => {
				// Say that the client has the vanilla core pack, the same as a real client.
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

	let mut my_entity = 0;
	let mut center = None;
	let mut ticks = 0u64;
	let mut angle = 0.0f64;
	// The protocol entity IDs of the players that the bot sees, and the movement packets for each.
	let mut seen: HashMap<i32, u32> = HashMap::new();
	let mut names: HashMap<Uuid, String> = HashMap::new();
	let mut interval = tokio::time::interval(Duration::from_millis(50));

	loop {
		tokio::select! {
			ready = conn.tcp_stream.readable() => {
				ready?;
				loop {
					let packet = match conn.try_receive_packet() {
						Ok(p) => p,
						Err(NetworkError::IOError(e)) if e.kind() == std::io::ErrorKind::WouldBlock => break,
						Err(e) => anyhow::bail!("Connection error: {e}"),
					};
					match packet {
						Packet::LoginInfo(p) => my_entity = p.entity_id,
						Packet::SyncPlayerPosition(p) => {
							conn.send_packet(Packet::ConfirmTeleport(ConfirmTeleportPacket::new(p.teleport_id, p.x, p.y, p.z, p.yaw, p.pitch))).await?;
							center.get_or_insert((p.x, p.y, p.z));
						}
						Packet::ClientboundKeepAlive(p) => {
							conn.send_packet(Packet::ServerboundKeepAlive(ServerboundKeepAlivePacket { keep_alive_id: p.keep_alive_id })).await?;
						}
						Packet::ChunkBatchFinished(_) => {
							conn.send_packet(Packet::ChunkBatchReceived(ChunkBatchReceivedPacket { rate: 25.0 })).await?;
						}
						Packet::PlayerInfoUpdate(p) => {
							for e in &p.data.entries {
								if let Some(add) = &e.actions.add_player {
									names.insert(e.uuid, add.name.clone());
									println!("Player list: {} ({})", add.name, e.uuid);
								}
							}
						}
						Packet::SpawnEntity(p) if p.entity_id.0 != my_entity => {
							let name = names.get(&p.entity_uuid).cloned().unwrap_or_else(|| format!("type {}", p.typ.0));
							println!("Spawn: {name} as entity {} at {:.1}, {:.1}, {:.1}", p.entity_id.0, p.x, p.y, p.z);
							seen.insert(p.entity_id.0, 0);
						}
						Packet::RemoveEntities(p) => {
							for id in p.entities.slice() {
								if let Some(moves) = seen.remove(&id.0) {
									println!("Remove: entity {} after {moves} movement packets", id.0);
								}
							}
						}
						Packet::UpdateEntityPosition(p) => *seen.entry(p.entity_id.0).or_default() += 1,
						Packet::UpdateEntityPostitionRotation(p) => *seen.entry(p.entity_id.0).or_default() += 1,
						Packet::UpdateEntityRotation(p) => *seen.entry(p.entity_id.0).or_default() += 1,
						Packet::EntityPositionSync(p) => *seen.entry(p.entity_id.0).or_default() += 1,
						Packet::SetEntityMetadata(p) if p.entity_id.0 != my_entity && seen.contains_key(&p.entity_id.0) => {
							println!("Metadata of entity {}: {:?}", p.entity_id.0, p.metadata.entries);
						}
						Packet::SwingAnimation(p) => println!("Entity {} swings {:?}", p.entity_id.0, p.hand),
						Packet::DisconnectPlay(p) => anyhow::bail!("Disconnected: {:?}", p.reason),
						_ => {}
					}
				}
			}
			_ = interval.tick() => {
				let Some((x, y, z)) = center else { continue };
				ticks += 1;
				angle += 0.05;
				let (px, pz) = (x + 3.0 * angle.cos(), z + 3.0 * angle.sin());
				let yaw = (angle.to_degrees() + 180.0) as f32 % 360.0;
				conn.send_packet(Packet::SetPlayerPositionRotation(SetPlayerPositionRotationPacket::new(px, y, pz, yaw, 0.0, PlayerPositionFlags::new(true, false)))).await?;
				if ticks.is_multiple_of(40) {
					let mut input = PlayerInputFlags::default();
					input.set_sneaking(ticks.is_multiple_of(80));
					conn.send_packet(Packet::PlayerInput(PlayerInputPacket::new(input))).await?;
					conn.send_packet(Packet::Punch(PunchPacket::new())).await?;
				}
				if ticks.is_multiple_of(200) {
					let moves: Vec<String> = seen.iter().map(|(id, n)| format!("entity {id}: {n}")).collect();
					println!("Movement packets so far: {}", moves.join(", "));
				}
			}
		}
	}
}
