//! The game loop. It owns all game state and runs at a fixed tick rate.

pub mod gamemode;
pub mod join;
pub mod player;

use crate::config::ServerConfig;
use crate::game::player::{Player, Vec3};
use crate::network::connection::SharedState;
use crate::network::{ConnectionId, Inbound};
use crate::plugin::{EventResult, PluginManager};
use crate::storage::LevelStorage;
use crate::world::Worlds;
use log::{debug, error, info, warn};
use sandstone::protocol::packets::{ClientboundKeepAlivePacket, Packet};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// Vanilla saves every 6000 ticks (5 minutes at 20 TPS).
const AUTOSAVE_INTERVAL_TICKS: u64 = 6000;
/// The vanilla limit for coordinates in movement packets.
const MAX_COORDINATE: f64 = 3.0e7;

/// The game state that plugins can read and change.
pub struct GameContext {
	pub config: ServerConfig,
	pub players: HashMap<ConnectionId, Player>,
	pub worlds: Worlds,
	pub storage: LevelStorage,
	pub tick: u64,
}

impl GameContext {
	/// Save the data of one player. Errors go to the log, the same as vanilla.
	pub fn save_player(&self, player: &Player) {
		if let Err(e) = self.storage.player_data().save(&player.uuid, &player.data()) {
			error!("Cannot save the player data of {} ({}): {e:#}", player.name, player.uuid);
		}
	}

	/// Save all players that are online.
	/// TODO(plan step 5): save changed chunks of all worlds.
	pub fn save_all(&self) {
		for player in self.players.values() {
			self.save_player(player);
		}
	}
}

pub struct Game {
	ctx: GameContext,
	shared: Arc<SharedState>,
	plugins: PluginManager,
}

impl Game {
	pub fn new(config: ServerConfig, shared: Arc<SharedState>, worlds: Worlds, plugins: PluginManager) -> Self {
		assert!(!worlds.is_empty(), "the server needs at least one world");
		let storage = LevelStorage::new(&config.level_name);
		Self {
			ctx: GameContext {
				config,
				players: HashMap::new(),
				worlds,
				storage,
				tick: 0,
			},
			shared,
			plugins,
		}
	}

	/// Run until `shutdown` fires or all connection senders are gone. Then kick the players, save,
	/// and disable the plugins.
	pub async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Inbound>, mut shutdown: oneshot::Receiver<()>) {
		info!("Worlds: {}", self.ctx.worlds.iter().map(|w| w.key.as_str()).collect::<Vec<_>>().join(", "));
		info!("Saving to {}", self.ctx.storage.root().display());
		self.plugins.enable(&mut self.ctx);

		let mut interval = tokio::time::interval(Duration::from_secs(1) / self.ctx.config.tps.max(1));
		interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

		'run: loop {
			tokio::select! {
				_ = interval.tick() => {}
				_ = &mut shutdown => break 'run,
			}

			// Handle all messages that came in since the last tick.
			loop {
				match rx.try_recv() {
					Ok(msg) => self.handle_inbound(msg),
					Err(mpsc::error::TryRecvError::Empty) => break,
					Err(mpsc::error::TryRecvError::Disconnected) => break 'run,
				}
			}

			self.tick();
		}

		self.stop();
	}

	/// Vanilla order: save players, kick them with "Server closed", then save the worlds.
	fn stop(&mut self) {
		info!("Saving players");
		self.ctx.save_all();
		for player in self.ctx.players.values() {
			player.kick("Server closed");
		}
		self.plugins.disable(&mut self.ctx);
		self.ctx.players.clear();
		self.update_player_count();
	}

	fn handle_inbound(&mut self, msg: Inbound) {
		match msg {
			Inbound::Joined {
				handle,
				profile,
			} => {
				let id = handle.id;
				let name = profile.name.clone();
				match join::place_new_player(&self.ctx, handle.clone(), profile) {
					Ok(player) => {
						self.ctx.players.insert(id, player);
						self.update_player_count();
						self.plugins.player_join(&mut self.ctx, id);
					}
					Err(e) => {
						error!("Cannot place player {name} ({id}) in the world: {e}");
						handle.disconnect();
					}
				}
			}
			Inbound::Left {
				id,
			} => {
				if let Some(player) = self.ctx.players.remove(&id) {
					self.update_player_count();
					self.plugins.player_leave(&mut self.ctx, id, &player);
					self.ctx.save_player(&player);
				}
			}
			Inbound::Packet {
				id,
				packet,
			} => {
				if self.plugins.packet(&mut self.ctx, id, &packet) == EventResult::Cancel {
					return;
				}
				self.handle_packet(id, packet);
			}
		}
	}

	/// The default handling for PLAY packets. Add new packet handlers here (plan step 4 and later).
	fn handle_packet(&mut self, id: ConnectionId, packet: Packet) {
		let Some(player) = self.ctx.players.get_mut(&id) else { return };
		match packet {
			Packet::ServerboundKeepAlive(p) => {
				if matches!(player.keep_alive.pending, Some((pending, _)) if pending == p.keep_alive_id) {
					player.keep_alive.pending = None;
				}
			}
			Packet::ConfirmTeleport(p) => {
				if player.pending_teleport == Some(p.teleport_id.0) {
					player.pending_teleport = None;
				}
			}
			Packet::SetPlayerPosition(p) => handle_move(
				player,
				Some(Vec3 {
					x: p.x,
					y: p.y,
					z: p.z,
				}),
				None,
				p.flags.on_ground(),
			),
			Packet::SetPlayerPositionRotation(p) => handle_move(
				player,
				Some(Vec3 {
					x: p.x,
					y: p.y,
					z: p.z,
				}),
				Some((p.yaw, p.pitch)),
				p.flags.on_ground(),
			),
			Packet::SetPlayerRotation(p) => handle_move(player, None, Some((p.yaw, p.pitch)), p.flags.on_ground()),
			Packet::SetPlayerMovementFlags(p) => handle_move(player, None, None, p.flags.on_ground()),
			Packet::ClientTickEnd(_) => {}
			other => debug!("Unhandled packet from {id}: {other:?}"),
		}
	}

	fn tick(&mut self) {
		self.ctx.tick += 1;
		self.keep_alive();
		self.plugins.tick(&mut self.ctx);
		if self.ctx.tick.is_multiple_of(AUTOSAVE_INTERVAL_TICKS) {
			debug!("Autosave");
			self.ctx.save_all();
		}
	}

	fn keep_alive(&mut self) {
		let now = Instant::now();
		for (id, player) in &mut self.ctx.players {
			let ka = &mut player.keep_alive;
			if let Some((_, sent)) = ka.pending {
				if now - sent > KEEP_ALIVE_TIMEOUT {
					warn!("Player {} ({id}) timed out", player.name);
					player.kick("Timed out");
				}
			} else if now - ka.last_sent >= KEEP_ALIVE_INTERVAL {
				let ka_id = ka.next_id;
				ka.next_id += 1;
				ka.pending = Some((ka_id, now));
				ka.last_sent = now;
				player.connection.send(Packet::ClientboundKeepAlive(ClientboundKeepAlivePacket::new(ka_id)));
			}
		}
	}

	fn update_player_count(&self) {
		self.shared.online_players.store(self.ctx.players.len(), Ordering::Relaxed);
	}
}

/// Apply a movement packet. Like vanilla, ignore movement until the client confirms the last
/// teleport, and kick the player for values that are not valid.
///
/// TODO(plan step 4): speed checks, and chunk loading when the player moves to a new chunk.
fn handle_move(player: &mut Player, position: Option<Vec3>, rotation: Option<(f32, f32)>, on_ground: bool) {
	if player.pending_teleport.is_some() {
		return;
	}
	if let Some(pos) = position {
		if !pos.is_finite() || pos.x.abs() > MAX_COORDINATE || pos.z.abs() > MAX_COORDINATE {
			player.kick("Invalid move player packet received");
			return;
		}
		player.position = pos;
	}
	if let Some((yaw, pitch)) = rotation {
		if !yaw.is_finite() || !pitch.is_finite() {
			player.kick("Invalid move player packet received");
			return;
		}
		player.yaw = yaw % 360.0;
		player.pitch = pitch.clamp(-90.0, 90.0);
	}
	player.on_ground = on_ground;
}
