//! The game loop. It owns all game state and runs at a fixed tick rate.

mod join;

use crate::config::ServerConfig;
use crate::instance::{InstanceId, Instances};
use crate::network::connection::SharedState;
use crate::network::{ConnectionHandle, Inbound};
use crate::player::{PlayerId, PlayerPreJoin, PlayerSpawn, Players, Vec3};
use crate::plugin::{EventResult, PluginManager};
use log::{debug, error, warn};
use sandstone::protocol::packets::{ClientboundKeepAlivePacket, DisconnectPlayPacket, Packet};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// The vanilla limit for coordinates in movement packets.
const MAX_COORDINATE: f64 = 3.0e7;

/// An action that changes the structure of the game state. Handlers queue it with a
/// `GameContext` method, and the game loop applies it after the handler returns.
#[derive(Debug, Clone)]
enum GameCommand {
	Transfer {
		player: PlayerId,
		instance: InstanceId,
		position: Vec3,
		rotation: Option<(f32, f32)>,
	},
}

/// The game state that plugins can read and change.
pub struct GameContext {
	pub config: ServerConfig,
	pub players: Players,
	pub instances: Instances,
	pub tick: u64,
	commands: Vec<GameCommand>,
}

impl GameContext {
	fn new(config: ServerConfig) -> Self {
		Self {
			config,
			players: Players::default(),
			instances: Instances::new(),
			tick: 0,
			commands: Vec::new(),
		}
	}

	/// Move a player to `position` in `instance`. The player keeps the look direction.
	///
	/// The move happens after the current handler returns. If the player leaves or the instance
	/// does not exist at that time, nothing happens.
	pub fn transfer(&mut self, player: PlayerId, instance: InstanceId, position: Vec3) {
		self.commands.push(GameCommand::Transfer {
			player,
			instance,
			position,
			rotation: None,
		});
	}

	/// The same as `transfer`, but also set the look direction.
	pub fn transfer_with_rotation(&mut self, player: PlayerId, instance: InstanceId, position: Vec3, yaw: f32, pitch: f32) {
		self.commands.push(GameCommand::Transfer {
			player,
			instance,
			position,
			rotation: Some((yaw, pitch)),
		});
	}

	/// Apply the queued commands, in the order that they were queued.
	fn apply_commands(&mut self) {
		while !self.commands.is_empty() {
			for command in std::mem::take(&mut self.commands) {
				match command {
					GameCommand::Transfer {
						player,
						instance,
						position,
						rotation,
					} => join::transfer(self, player, instance, position, rotation),
				}
			}
		}
	}
}

pub struct Game {
	ctx: GameContext,
	shared: Arc<SharedState>,
	plugins: PluginManager,
}

impl Game {
	pub fn new(config: ServerConfig, shared: Arc<SharedState>, plugins: PluginManager) -> Self {
		Self {
			ctx: GameContext::new(config),
			shared,
			plugins,
		}
	}

	/// Run until `shutdown` fires or all connection senders are gone. Then disable the plugins
	/// and kick the players.
	pub async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Inbound>, mut shutdown: oneshot::Receiver<()>) {
		self.plugins.enable(&mut self.ctx);
		self.ctx.apply_commands();
		if self.ctx.instances.is_empty() {
			warn!("No plugin added an instance, so players cannot join");
		}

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
					Ok(msg) => {
						self.handle_inbound(msg);
						self.ctx.apply_commands();
					}
					Err(mpsc::error::TryRecvError::Empty) => break,
					Err(mpsc::error::TryRecvError::Disconnected) => break 'run,
				}
			}

			self.tick();
			self.ctx.apply_commands();
		}

		self.stop();
	}

	/// The plugins save their data while the players are still online, then the players get
	/// "Server closed" (the same message as vanilla).
	fn stop(&mut self) {
		self.plugins.disable(&mut self.ctx);
		for player in self.ctx.players.values() {
			player.kick("Server closed");
		}
		self.ctx.players.clear();
		self.update_player_count();
	}

	fn handle_inbound(&mut self, msg: Inbound) {
		match msg {
			Inbound::Joined {
				handle,
				profile,
			} => self.join(handle, profile),
			Inbound::Left {
				id,
			} => {
				let Some(player_id) = self.ctx.players.by_connection(id) else { return };
				if let Some(player) = self.ctx.players.remove(player_id) {
					self.update_player_count();
					self.plugins.player_leave(&mut self.ctx, &player);
				}
			}
			Inbound::Packet {
				id,
				packet,
			} => {
				let Some(player) = self.ctx.players.by_connection(id) else { return };
				if self.plugins.packet(&mut self.ctx, player, &packet) == EventResult::Cancel {
					return;
				}
				self.handle_packet(player, packet);
			}
		}
	}

	fn join(&mut self, handle: ConnectionHandle, profile: crate::network::login::GameProfile) {
		let name = profile.name.clone();
		let mut pre_join = PlayerPreJoin::new(profile, self.ctx.config.default_gamemode);
		self.plugins.player_pre_join(&mut self.ctx, &mut pre_join);

		let Some(instance) = pre_join.instance.and_then(|id| self.ctx.instances.get(id).map(|i| (id, i))) else {
			warn!("No plugin selected a valid instance for player {name}, so the player is kicked");
			handle.send(Packet::DisconnectPlay(DisconnectPlayPacket::new(TextComponent::new("No world is available".to_string()))));
			handle.disconnect();
			return;
		};
		let (instance_id, instance) = instance;
		let (yaw, pitch) = pre_join.rotation.unwrap_or((instance.spawn.yaw, 0.0));
		let spawn = PlayerSpawn {
			instance: instance_id,
			position: pre_join.position.filter(Vec3::is_finite).unwrap_or_else(|| instance.spawn.position()),
			yaw,
			pitch,
			game_mode: pre_join.game_mode,
			previous_game_mode: pre_join.previous_game_mode,
		};

		match join::place_new_player(&mut self.ctx, handle.clone(), pre_join.profile, spawn) {
			Ok(player) => {
				self.update_player_count();
				self.plugins.player_join(&mut self.ctx, player);
			}
			Err(e) => {
				error!("Cannot place player {name} ({}) in the world: {e}", handle.id);
				handle.disconnect();
			}
		}
	}

	/// The default handling for PLAY packets. Add new packet handlers here.
	fn handle_packet(&mut self, id: PlayerId, packet: Packet) {
		let Some(player) = self.ctx.players.get_mut(id) else { return };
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
			Packet::SetPlayerPosition(p) => handle_move(player, Some(Vec3::new(p.x, p.y, p.z)), None, p.flags.on_ground()),
			Packet::SetPlayerPositionRotation(p) => handle_move(player, Some(Vec3::new(p.x, p.y, p.z)), Some((p.yaw, p.pitch)), p.flags.on_ground()),
			Packet::SetPlayerRotation(p) => handle_move(player, None, Some((p.yaw, p.pitch)), p.flags.on_ground()),
			Packet::SetPlayerMovementFlags(p) => handle_move(player, None, None, p.flags.on_ground()),
			Packet::ClientTickEnd(_) => {}
			other => debug!("Unhandled packet from {}: {other:?}", player.name),
		}
	}

	fn tick(&mut self) {
		self.ctx.tick += 1;
		self.keep_alive();
		self.plugins.tick(&mut self.ctx);
	}

	fn keep_alive(&mut self) {
		let now = Instant::now();
		for (_, player) in self.ctx.players.iter_mut() {
			let ka = &mut player.keep_alive;
			if let Some((_, sent)) = ka.pending {
				if now - sent > KEEP_ALIVE_TIMEOUT {
					warn!("Player {} ({}) timed out", player.name, player.connection.id);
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
/// TODO(plan milestone 4): chunk loading when the player moves to a new chunk.
fn handle_move(player: &mut crate::player::Player, position: Option<Vec3>, rotation: Option<(f32, f32)>, on_ground: bool) {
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

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::Instance;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::network::ConnectionId;
	use crate::network::Outbound;
	use crate::network::login::GameProfile;
	use crate::player::gamemode::GameMode;
	use sandstone::protocol::game::world::block_states::STONE;

	fn flat(dimension_type: DimensionType) -> Instance {
		Instance::new(dimension_type, FlatGenerator::new(&dimension_type, &[FlatLayer::new(STONE, 4)], "minecraft:plains"))
	}

	/// A context with one player in a new instance, and the receiver of the packets of the player.
	fn setup(view_distance: i32) -> (GameContext, PlayerId, [InstanceId; 3], mpsc::UnboundedReceiver<Outbound>) {
		let mut ctx = GameContext::new(ServerConfig {
			view_distance,
			..Default::default()
		});
		let a = ctx.instances.add(flat(DimensionType::OVERWORLD));
		let b = ctx.instances.add(flat(DimensionType::OVERWORLD));
		let end = ctx.instances.add(flat(DimensionType::THE_END));

		let (tx, rx) = mpsc::unbounded_channel();
		let handle = ConnectionHandle::new(ConnectionId(0), tx);
		let profile = GameProfile {
			name: "Tester".into(),
			uuid: uuid::Uuid::from_u128(1),
			properties: vec![],
		};
		let spawn = PlayerSpawn {
			instance: a,
			position: Vec3::new(0.5, -60.0, 0.5),
			yaw: 0.0,
			pitch: 0.0,
			game_mode: GameMode::Creative,
			previous_game_mode: None,
		};
		let player = join::place_new_player(&mut ctx, handle, profile, spawn).unwrap();
		(ctx, player, [a, b, end], rx)
	}

	fn packets(rx: &mut mpsc::UnboundedReceiver<Outbound>) -> Vec<Packet> {
		std::iter::from_fn(|| rx.try_recv().ok())
			.filter_map(|o| match o {
				Outbound::Packet(p) => Some(p),
				Outbound::Disconnect => None,
			})
			.collect()
	}

	fn count(packets: &[Packet], f: impl Fn(&Packet) -> bool) -> usize {
		packets.iter().filter(|p| f(p)).count()
	}

	#[test]
	fn join_sends_login_then_chunks() {
		let (ctx, player, [a, ..], mut rx) = setup(1);
		let sent = packets(&mut rx);
		assert!(matches!(sent[0], Packet::LoginInfo(_)));
		assert_eq!(count(&sent, |p| matches!(p, Packet::ChunkDataUpdateLight(_))), 9);
		assert_eq!(ctx.players.get(player).unwrap().instance(), a);
		assert_eq!(ctx.players.by_connection(ConnectionId(0)), Some(player));
	}

	#[test]
	fn transfer_to_same_dimension_type_resends_chunks() {
		let (mut ctx, player, [a, b, _], mut rx) = setup(1);
		packets(&mut rx);

		ctx.transfer(player, b, Vec3::new(100.0, -60.0, 100.0));
		assert_eq!(ctx.players.get(player).unwrap().instance(), a, "the move waits for the queue");
		ctx.apply_commands();

		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::Respawn(_))), 0);
		assert_eq!(count(&sent, |p| matches!(p, Packet::UnloadChunk(_))), 9);
		// The chunks come before the position, so the player never stands in a missing chunk.
		let last_chunk = sent.iter().rposition(|p| matches!(p, Packet::ChunkDataUpdateLight(_))).unwrap();
		let teleport = sent.iter().position(|p| matches!(p, Packet::SyncPlayerPosition(_))).unwrap();
		let first_unload = sent.iter().position(|p| matches!(p, Packet::UnloadChunk(_))).unwrap();
		assert!(last_chunk < teleport && teleport < first_unload);
		assert_eq!(count(&sent, |p| matches!(p, Packet::SyncPlayerPosition(_))), 1);
		assert_eq!(count(&sent, |p| matches!(p, Packet::ChunkDataUpdateLight(_))), 9);
		let p = ctx.players.get(player).unwrap();
		assert_eq!(p.instance(), b);
		assert_eq!(p.position, Vec3::new(100.0, -60.0, 100.0));
		assert_eq!(p.chunk_view.unwrap().center_x, 6);
	}

	#[test]
	fn transfer_to_same_chunks_unloads_nothing() {
		let (mut ctx, player, [_, b, _], mut rx) = setup(1);
		packets(&mut rx);

		ctx.transfer(player, b, Vec3::new(8.0, -60.0, 8.0));
		ctx.apply_commands();

		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::UnloadChunk(_))), 0);
		assert_eq!(count(&sent, |p| matches!(p, Packet::ChunkDataUpdateLight(_))), 9);
	}

	#[test]
	fn transfer_to_other_dimension_type_sends_respawn() {
		let (mut ctx, player, [_, _, end], mut rx) = setup(1);
		packets(&mut rx);

		ctx.transfer(player, end, Vec3::new(0.5, 4.0, 0.5));
		ctx.apply_commands();

		let sent = packets(&mut rx);
		let respawn = sent.iter().position(|p| matches!(p, Packet::Respawn(_))).expect("a Respawn packet");
		let teleport = sent.iter().position(|p| matches!(p, Packet::SyncPlayerPosition(_))).unwrap();
		assert!(respawn < teleport);
		assert_eq!(count(&sent, |p| matches!(p, Packet::UnloadChunk(_))), 0);
		assert_eq!(count(&sent, |p| matches!(p, Packet::ChunkDataUpdateLight(_))), 9);
		assert_eq!(ctx.players.get(player).unwrap().instance(), end);
	}

	#[test]
	fn transfer_to_removed_player_or_missing_instance_does_nothing() {
		let (mut ctx, player, [a, ..], mut rx) = setup(1);
		packets(&mut rx);

		ctx.transfer(player, InstanceId::default(), Vec3::default());
		ctx.apply_commands();
		assert!(packets(&mut rx).is_empty());
		assert_eq!(ctx.players.get(player).unwrap().instance(), a);

		ctx.players.remove(player);
		ctx.transfer(player, a, Vec3::default());
		ctx.apply_commands();
		assert!(packets(&mut rx).is_empty());
	}
}
