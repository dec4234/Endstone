//! A headless bot swarm for the scale benchmark (milestone 22). Each bot joins (offline mode),
//! walks in a small circle, sends a chat message from time to time, and breaks the block below it
//! from time to time. Use it with the `scale` testbed.
//!
//! The swarm records:
//! - the login time (connect to the PLAY state),
//! - the chunk delivery: the time from the PLAY state to the first chunk, to the chunk of the
//!   spawn point, and to all chunks of the view,
//! - the chat latency: the time from a chat message to its echo from the server,
//! - the block latency: the time from a dig to the block change acknowledgement.
//!
//! Every 10 seconds it prints the bots online and the 50th and 95th percentiles and the maximum of
//! the samples of the last 10 seconds. At the end it prints the samples of the whole run.
//!
//! ```sh
//! cargo run --release -p scaffolding-testbeds --bin bot_swarm -- --bots 300 --duration 120
//! ```
//!
//! Options: `--address <host:port>`, `--bots <n>`, `--duration <seconds>` (0 runs until Ctrl+C),
//! `--join-ms <ms between joins>`, `--chat-secs <s>`, `--break-secs <s>`, `--view-distance <n>`
//! (the view distance of the server, for the chunk count), `--prefix <name prefix>`.

use sandstone::network::CraftConnection;
use sandstone::network::network_error::NetworkError;
use sandstone::protocol::packets::packet_definer::PacketState;
use sandstone::protocol::packets::packet_parts::PlayerPositionFlags;
use sandstone::protocol::packets::packet_parts::block::BlockFace;
use sandstone::protocol::packets::packet_parts::player::{ChatMode, DisplayedSkinParts, MainHand, ParticleStatus, PlayerActionStatus};
use sandstone::protocol::packets::*;
use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
use sandstone::protocol_types::datatypes::game_types::Position;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use sandstone::protocol_types::protocol_verison::ProtocolVerison;
use sandstone::util::encryption::aes::generate_shared_secret;
use sandstone::util::encryption::rsa::{decode_public_key, encrypt_with_public_key};
use sandstone::util::java::bitset::BitSet;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const REPORT_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
struct Options {
	address: String,
	bots: usize,
	duration: u64,
	join_ms: u64,
	chat_secs: f64,
	break_secs: f64,
	view_distance: i32,
	prefix: String,
}

impl Options {
	fn parse() -> Self {
		let args: Vec<String> = std::env::args().collect();
		let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
		fn num<T: std::str::FromStr>(v: Option<String>, default: T) -> T {
			v.and_then(|v| v.parse().ok()).unwrap_or(default)
		}
		Self {
			address: value("--address").unwrap_or_else(|| "127.0.0.1:25565".to_string()),
			bots: num(value("--bots"), 300),
			duration: num(value("--duration"), 120),
			join_ms: num(value("--join-ms"), 50),
			chat_secs: num(value("--chat-secs"), 15.0),
			break_secs: num(value("--break-secs"), 2.0),
			view_distance: num(value("--view-distance"), 8),
			prefix: value("--prefix").unwrap_or_else(|| "Bot".to_string()),
		}
	}
}

/// The samples of one measurement, in milliseconds.
#[derive(Default)]
struct Samples {
	recent: Vec<f64>,
	all: Vec<f64>,
}

impl Samples {
	fn add(&mut self, ms: f64) {
		self.recent.push(ms);
		self.all.push(ms);
	}
}

fn summary(values: &mut [f64]) -> String {
	if values.is_empty() {
		return "-".to_string();
	}
	values.sort_by(f64::total_cmp);
	let at = |p: f64| values[((values.len() - 1) as f64 * p).round() as usize];
	format!("p50 {:.1} p95 {:.1} max {:.1} ms (n={})", at(0.5), at(0.95), values[values.len() - 1], values.len())
}

#[derive(Default)]
struct Report {
	login: Samples,
	first_chunk: Samples,
	spawn_chunk: Samples,
	full_view: Samples,
	chat: Samples,
	block: Samples,
}

impl Report {
	fn rows(&mut self) -> [(&'static str, &mut Samples); 6] {
		[
			("login", &mut self.login),
			("first chunk", &mut self.first_chunk),
			("spawn chunk", &mut self.spawn_chunk),
			("full view", &mut self.full_view),
			("chat echo", &mut self.chat),
			("block ack", &mut self.block),
		]
	}
}

/// The state that all bots share.
#[derive(Default)]
struct Swarm {
	report: Mutex<Report>,
	online: AtomicUsize,
	joined: AtomicUsize,
	failed: AtomicUsize,
	packets: AtomicUsize,
	/// The chunks that each online bot has.
	held: Mutex<HashMap<usize, usize>>,
}

impl Swarm {
	fn sample(&self, f: impl FnOnce(&mut Report) -> &mut Samples, ms: f64) {
		f(&mut self.report.lock().unwrap_or_else(|e| e.into_inner())).add(ms);
	}
}

fn millis(since: Instant) -> f64 {
	since.elapsed().as_secs_f64() * 1000.0
}

/// Connect and log in. Returns the connection in the PLAY state.
async fn login(address: &str, name: &str, view_distance: i32) -> anyhow::Result<CraftConnection> {
	let (host, port) = address.rsplit_once(':').unwrap_or((address, "25565"));
	let mut conn = CraftConnection::connect(address).await?;
	conn.send_packet(Packet::Handshaking(HandshakingPacket {
		protocol_version: VarInt(ProtocolVerison::latest().get_version_number() as i32),
		server_address: host.to_string(),
		port: port.parse()?,
		next_state: VarInt(2),
	}))
	.await?;
	conn.change_state(PacketState::LOGIN);
	conn.send_packet(Packet::LoginStart(LoginStartPacket {
		username: name.to_string(),
		uuid: Uuid::nil(),
	}))
	.await?;
	loop {
		match conn.receive_packet().await? {
			Packet::SetCompression(p) => conn.enable_compression(Some(p.threshold.0 as u32)),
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
			Packet::LoginSuccess(_) => break,
			other => anyhow::bail!("Login failed: {other:?}"),
		}
	}
	conn.send_packet(Packet::LoginAcknowledged(LoginAcknowledgedPacket {})).await?;
	conn.change_state(PacketState::CONFIGURATION);
	conn.send_packet(Packet::ClientInformation(ClientInformationPacket {
		locale: "en_us".to_string(),
		view_distance: view_distance.clamp(2, 32) as i8,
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
	Ok(conn)
}

async fn run_bot(index: usize, options: Options, swarm: Arc<Swarm>) -> anyhow::Result<()> {
	let name = format!("{}{index:03}", options.prefix);
	let started = Instant::now();
	let mut conn = login(&options.address, &name, options.view_distance).await?;
	swarm.sample(|r| &mut r.login, millis(started));
	swarm.joined.fetch_add(1, Ordering::Relaxed);
	swarm.online.fetch_add(1, Ordering::Relaxed);
	let result = play(index, &name, &options, &swarm, &mut conn).await;
	swarm.online.fetch_sub(1, Ordering::Relaxed);
	swarm.held.lock().unwrap_or_else(|e| e.into_inner()).remove(&index);
	result
}

async fn play(index: usize, name: &str, options: &Options, swarm: &Swarm, conn: &mut CraftConnection) -> anyhow::Result<()> {
	let play_start = Instant::now();
	let full_view = ((2 * options.view_distance + 1) * (2 * options.view_distance + 1)) as usize;
	let mut chunks = HashSet::new();
	let mut spawn_chunk = None;
	let mut spawn_chunk_done = false;
	let mut full_view_done = false;

	// Each bot walks around its own point on a grid, so the bots of one instance spread out.
	let offset = ((index % 8) as f64 - 3.5) * 4.0;
	let offset_z = (((index / 8) % 8) as f64 - 3.5) * 4.0;
	let mut center = None;
	let mut angle = index as f64;

	let chat_every = Duration::from_secs_f64(options.chat_secs.max(0.1));
	let break_every = Duration::from_secs_f64(options.break_secs.max(0.1));
	// Spread the first chat and dig of the bots over one interval.
	let spread = |every: Duration| every.mul_f64((index as f64 * 0.618_033_988_7).fract());
	let mut next_chat = Instant::now() + chat_every + spread(chat_every);
	let mut next_break = Instant::now() + break_every + spread(break_every);
	let mut chats: HashMap<String, Instant> = HashMap::new();
	let mut chat_seq = 0u64;
	let mut digs: HashMap<i32, Instant> = HashMap::new();
	let mut sequence = 0i32;
	let mut interval = tokio::time::interval(Duration::from_millis(50));
	interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

	loop {
		tokio::select! {
			ready = conn.tcp_stream.readable() => {
				ready?;
				loop {
					let packet = match conn.try_receive_packet() {
						Ok(p) => p,
						Err(NetworkError::IOError(e)) if e.kind() == std::io::ErrorKind::WouldBlock => break,
						Err(e) => anyhow::bail!("{name}: connection error: {e}"),
					};
					swarm.packets.fetch_add(1, Ordering::Relaxed);
					match packet {
						Packet::SyncPlayerPosition(p) => {
							conn.send_packet(Packet::ConfirmTeleport(ConfirmTeleportPacket::new(p.teleport_id, p.x, p.y, p.z, p.yaw, p.pitch))).await?;
							if center.is_none() {
								center = Some((p.x + offset, p.y, p.z + offset_z));
								spawn_chunk = Some(((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4));
								spawn_chunk_done = spawn_chunk.is_some_and(|c| chunks.contains(&c));
								if spawn_chunk_done {
									swarm.sample(|r| &mut r.spawn_chunk, millis(play_start));
								}
							}
						}
						Packet::ClientboundKeepAlive(p) => {
							conn.send_packet(Packet::ServerboundKeepAlive(ServerboundKeepAlivePacket { keep_alive_id: p.keep_alive_id })).await?;
						}
						Packet::ChunkBatchFinished(_) => {
							conn.send_packet(Packet::ChunkBatchReceived(ChunkBatchReceivedPacket { rate: 25.0 })).await?;
						}
						Packet::ChunkDataUpdateLight(p) => {
							if chunks.is_empty() {
								swarm.sample(|r| &mut r.first_chunk, millis(play_start));
							}
							chunks.insert((p.x, p.z));
							if !spawn_chunk_done && spawn_chunk == Some((p.x, p.z)) {
								spawn_chunk_done = true;
								swarm.sample(|r| &mut r.spawn_chunk, millis(play_start));
							}
							if !full_view_done && chunks.len() >= full_view {
								full_view_done = true;
								swarm.sample(|r| &mut r.full_view, millis(play_start));
							}
						}
						Packet::UnloadChunk(p) => {
							chunks.remove(&(p.x, p.z));
						}
						Packet::SystemChatMessage(p) if !chats.is_empty() => {
							let text = format!("{:?}", p.content);
							chats.retain(|token, sent| {
								if text.contains(token.as_str()) {
									swarm.sample(|r| &mut r.chat, millis(*sent));
									false
								} else {
									true
								}
							});
						}
						Packet::AcknowledgeBlockChange(p) => {
							digs.retain(|seq, sent| {
								if *seq <= p.sequence_id.0 {
									swarm.sample(|r| &mut r.block, millis(*sent));
									false
								} else {
									true
								}
							});
						}
						Packet::DisconnectPlay(p) => anyhow::bail!("{name}: disconnected: {:?}", p.reason),
						_ => {}
					}
				}
			}
			_ = interval.tick() => {
				let Some((x, y, z)) = center else { continue };
				swarm.held.lock().unwrap_or_else(|e| e.into_inner()).insert(index, chunks.len());
				angle += 0.1;
				let (px, pz) = (x + 1.5 * angle.cos(), z + 1.5 * angle.sin());
				let yaw = (angle.to_degrees() + 180.0) as f32 % 360.0;
				conn.send_packet(Packet::SetPlayerPositionRotation(SetPlayerPositionRotationPacket::new(px, y, pz, yaw, 30.0, PlayerPositionFlags::new(true, false)))).await?;

				let now = Instant::now();
				if now >= next_chat {
					next_chat = now + chat_every;
					chat_seq += 1;
					let token = format!("{name}-{chat_seq}");
					conn.send_packet(Packet::ChatMessage(ChatMessagePacket::new(format!("swarm {token}"), 0, 0, PrefixedOptional::new(None), VarInt(0), BitSet::new(20), 0))).await?;
					chats.insert(token, now);
				}
				if now >= next_break {
					next_break = now + break_every;
					sequence += 1;
					// The block below the bot.
					let block = Position::new(px.floor() as i64, y.floor() as i64 - 1, pz.floor() as i64);
					conn.send_packet(Packet::PlayerAction(PlayerActionPacket::new(PlayerActionStatus::StartedDigging, block, BlockFace::Top, VarInt(sequence)))).await?;
					conn.send_packet(Packet::Punch(PunchPacket::new())).await?;
					digs.insert(sequence, now);
				}
				// Forget samples that never came back (for example, a chat message that a plugin
				// cancelled).
				chats.retain(|_, sent| sent.elapsed() < Duration::from_secs(30));
				digs.retain(|_, sent| sent.elapsed() < Duration::from_secs(30));
			}
		}
	}
}

fn print_report(swarm: &Swarm, started: Instant, last_packets: &mut usize, final_report: bool) {
	let packets = swarm.packets.load(Ordering::Relaxed);
	let per_second = if final_report {
		packets as f64 / started.elapsed().as_secs_f64().max(0.001)
	} else {
		(packets - *last_packets) as f64 / REPORT_INTERVAL.as_secs_f64()
	};
	*last_packets = packets;
	println!(
		"[{:>5.0} s] online {} joined {} failed {} | {:.0} packets received/s",
		started.elapsed().as_secs_f64(),
		swarm.online.load(Ordering::Relaxed),
		swarm.joined.load(Ordering::Relaxed),
		swarm.failed.load(Ordering::Relaxed),
		per_second
	);
	let held: Vec<usize> = swarm.held.lock().unwrap_or_else(|e| e.into_inner()).values().copied().collect();
	if !held.is_empty() {
		println!(
			"    chunks held  min {} mean {:.0} max {} per bot",
			held.iter().min().unwrap_or(&0),
			held.iter().sum::<usize>() as f64 / held.len() as f64,
			held.iter().max().unwrap_or(&0)
		);
	}
	let mut report = swarm.report.lock().unwrap_or_else(|e| e.into_inner());
	for (label, samples) in report.rows() {
		let values = if final_report {
			&mut samples.all
		} else {
			&mut samples.recent
		};
		println!("    {label:<12} {}", summary(values));
		samples.recent.clear();
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let options = Options::parse();
	println!(
		"Starting {} bots on {} (a join every {} ms, chat every {} s, dig every {} s, view distance {})",
		options.bots, options.address, options.join_ms, options.chat_secs, options.break_secs, options.view_distance
	);
	let swarm = Arc::new(Swarm::default());
	let started = Instant::now();

	let spawner = {
		let (options, swarm) = (options.clone(), swarm.clone());
		tokio::spawn(async move {
			for index in 0..options.bots {
				let (bot_options, swarm) = (options.clone(), swarm.clone());
				tokio::spawn(async move {
					if let Err(e) = run_bot(index, bot_options, swarm.clone()).await {
						swarm.failed.fetch_add(1, Ordering::Relaxed);
						eprintln!("Bot {index}: {e}");
					}
				});
				tokio::time::sleep(Duration::from_millis(options.join_ms)).await;
			}
		})
	};

	let mut last_packets = 0;
	let mut report = tokio::time::interval(REPORT_INTERVAL);
	report.tick().await;
	let end = (options.duration > 0).then(|| tokio::time::Instant::now() + Duration::from_secs(options.duration));
	loop {
		tokio::select! {
			_ = report.tick() => print_report(&swarm, started, &mut last_packets, false),
			_ = async { tokio::time::sleep_until(end.unwrap_or_else(tokio::time::Instant::now)).await }, if end.is_some() => break,
			_ = tokio::signal::ctrl_c() => break,
		}
	}
	spawner.abort();
	println!("Final report (all samples of the run):");
	print_report(&swarm, started, &mut last_packets, true);
	Ok(())
}
