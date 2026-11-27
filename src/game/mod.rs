//! The game loop. It owns all game state and runs at a fixed tick rate.

pub mod player;

use crate::config::ServerConfig;
use crate::game::player::Player;
use crate::network::connection::SharedState;
use crate::network::{ConnectionId, Inbound};
use crate::plugin::{EventResult, Plugin};
use crate::world::{ChunkProvider, SuperflatProvider, send_spawn_chunks};
use log::{debug, info, warn};
use sandstone::protocol::packets::{ClientboundKeepAlivePacket, Packet};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(30);

/// The game state that plugins can read and change.
pub struct GameContext {
	pub config: ServerConfig,
	pub players: HashMap<ConnectionId, Player>,
	pub world: Box<dyn ChunkProvider>,
	pub tick: u64,
}

pub struct Game {
	ctx: GameContext,
	shared: Arc<SharedState>,
	plugins: Vec<Box<dyn Plugin>>,
}

impl Game {
	pub fn new(config: ServerConfig, shared: Arc<SharedState>, plugins: Vec<Box<dyn Plugin>>) -> Self {
		Self {
			ctx: GameContext { config, players: HashMap::new(), world: Box::new(SuperflatProvider::new()), tick: 0 },
			shared,
			plugins,
		}
	}

	pub async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Inbound>) {
		for plugin in &mut self.plugins {
			plugin.on_enable(&mut self.ctx);
			info!("Enabled plugin {}", plugin.name());
		}

		let mut interval = tokio::time::interval(Duration::from_secs(1) / self.ctx.config.tps.max(1));
		interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

		loop {
			interval.tick().await;

			// Handle all messages that came in since the last tick.
			loop {
				match rx.try_recv() {
					Ok(msg) => self.handle_inbound(msg),
					Err(mpsc::error::TryRecvError::Empty) => break,
					Err(mpsc::error::TryRecvError::Disconnected) => return,
				}
			}

			self.tick();
		}
	}

	fn handle_inbound(&mut self, msg: Inbound) {
		match msg {
			Inbound::Joined { handle, profile } => {
				let id = handle.id;
				send_spawn_chunks(&handle, self.ctx.world.as_ref(), self.ctx.config.view_distance);
				self.ctx.players.insert(id, Player::new(handle, profile));
				self.update_player_count();
				for plugin in &mut self.plugins {
					plugin.on_player_join(&mut self.ctx, id);
				}
			}
			Inbound::Left { id } => {
				if let Some(player) = self.ctx.players.remove(&id) {
					self.update_player_count();
					for plugin in &mut self.plugins {
						plugin.on_player_leave(&mut self.ctx, id, &player);
					}
				}
			}
			Inbound::Packet { id, packet } => {
				for plugin in &mut self.plugins {
					if plugin.on_packet(&mut self.ctx, id, &packet) == EventResult::Cancel {
						return;
					}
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
			Packet::ClientTickEnd(_) => {}
			other => debug!("Unhandled packet from {id}: {other:?}"),
		}
	}

	fn tick(&mut self) {
		self.ctx.tick += 1;
		self.keep_alive();
		for plugin in &mut self.plugins {
			plugin.on_tick(&mut self.ctx);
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
