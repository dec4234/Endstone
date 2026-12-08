//! The game loop. It owns all game state and runs at a fixed tick rate.

mod block;
mod chunk_workers;
mod chunks;
mod damage;
pub(crate) mod entity;
mod inventory;
mod item;
pub(crate) mod join;
pub mod metrics;
pub(crate) mod path;
mod physics;
mod pregen;
mod save;
#[cfg(feature = "timings")]
pub mod timings;
mod ui;

use crate::attachment::Attachments;
use crate::command::{CommandSender, Commands};
use crate::config::ServerConfig;
use crate::entity::Entities;
use crate::entity::damage::DamageTypes;
use crate::entity::path::Pathfinder;
use crate::event::{CookieReceived, Event, EventBus, InstanceTick, PacketIn, PlayerChat, PlayerJoin, PlayerLeave, PlayerMove, PlayerPreJoin, ServerTick};
use crate::game::metrics::TickMetrics;
#[cfg(feature = "timings")]
use crate::game::timings::Timings;
use crate::instance::placement::PlacementRules;
use crate::instance::{InstanceId, Instances};
use crate::network::auth::LoginHooks;
use crate::network::connection::SharedState;
use crate::network::guard::{MAX_HORIZONTAL, MAX_VERTICAL};
use crate::network::{ConnectionHandle, Inbound};
use crate::player::store::SavedAttachments;
use crate::player::{Hand, Location, PlayerId, PlayerSpawn, Players, Vec3};
use crate::plugin::PluginManager;
use crate::scheduler::Scheduler;
use crate::ui::{BossBars, Maps, Scoreboard, TabList, Teams};
use log::{debug, error, info, warn};
use sandstone::protocol::game::player::ClientStatusAction;
use sandstone::protocol::packets::{ClientboundKeepAlivePacket, DisconnectPlayPacket, Packet};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(30);
/// The vanilla limit for the length of a chat message or a command, in characters.
const MAX_CHAT_LENGTH: usize = 256;
/// The number of ticks between two checks for chunks that no player uses.
const CHUNK_UNLOAD_INTERVAL: u64 = 20;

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
	Respawn {
		player: PlayerId,
	},
}

/// The game state that plugins can read and change.
pub struct GameContext {
	pub config: ServerConfig,
	pub players: Players,
	pub instances: Instances,
	/// All entities (not players). Add one with `ctx.spawn_entity`.
	pub entities: Entities,
	/// The listeners. Add listeners with `ctx.events.on` and fire events with `ctx.fire`.
	pub events: EventBus,
	pub scheduler: Scheduler,
	/// The command tree. Add commands with `ctx.commands.register`.
	pub commands: Commands,
	/// Plugin data that is not on one player or one instance (one value for each type).
	pub resources: Attachments,
	/// The placement rules of blocks (walls, fences, stairs). The core has none.
	pub placement_rules: PlacementRules,
	/// The attachment types that player and entity saves preserve.
	pub saved_attachments: SavedAttachments,
	/// The codecs that save plugin-owned entity state with chunks.
	pub entity_persistence: crate::entity::storage::EntityPersistence,
	/// The login hooks: the authenticator (online mode) and the login checks (bans). See
	/// `network::auth`.
	pub login: LoginHooks,
	/// The damage types: the vanilla types and the custom types of the plugins. Add custom types
	/// in `Plugin::enable`.
	pub damage_types: DamageTypes,
	/// The queued path searches. Use `find_path` and `poll_path`.
	pub paths: Pathfinder,
	/// The objectives in the tab list and below the names. For the sidebar, see
	/// `Player::sidebars_mut`.
	pub scoreboard: Scoreboard,
	/// The teams: name colors, prefixes, collision and friendly fire.
	pub teams: Teams,
	/// The boss bars.
	pub boss_bars: BossBars,
	/// The custom entries of the tab list.
	pub tab_list: TabList,
	/// The maps: the pictures of filled map items. See `ui::map`.
	pub maps: Maps,
	pub tick: u64,
	/// The tick times and the packet counts. See `metrics`.
	metrics: TickMetrics,
	/// The network counters that the connection tasks write. See `server_stats`.
	server_stats: Arc<crate::game::metrics::ServerStats>,
	/// The time of each system and listener. See `timings`.
	#[cfg(feature = "timings")]
	pub(crate) timings: Timings,
	queue: Vec<GameCommand>,
	/// The last protocol entity ID.
	next_network_id: i32,
	saves: save::Saves,
	/// The chunk loads and encodes on worker threads. See `chunk_workers`.
	chunk_workers: chunk_workers::ChunkWorkers,
	pregen: Option<pregen::Pregen>,
	/// The messages to remote senders (RCON) while their commands run.
	pub(crate) remote_output: crate::command::RemoteOutput,
	pub(crate) stop_requested: bool,
}

impl GameContext {
	pub(crate) fn new(config: ServerConfig) -> Self {
		let server_stats = Arc::new(crate::game::metrics::ServerStats::default());
		Self {
			#[cfg(feature = "timings")]
			timings: Timings::new(&config.timings, server_stats.clone()),
			server_stats,
			config,
			players: Players::default(),
			instances: Instances::new(),
			entities: Entities::default(),
			events: EventBus::new(),
			scheduler: Scheduler::new(),
			commands: {
				let mut commands = Commands::new();
				crate::command::builtin::register(&mut commands);
				commands
			},
			resources: Attachments::new(),
			placement_rules: PlacementRules::new(),
			saved_attachments: SavedAttachments::new(),
			entity_persistence: Default::default(),
			login: LoginHooks::default(),
			damage_types: DamageTypes::default(),
			paths: Pathfinder::default(),
			scoreboard: Scoreboard::default(),
			teams: Teams::default(),
			boss_bars: BossBars::default(),
			tab_list: TabList::default(),
			maps: Maps::default(),
			tick: 0,
			metrics: TickMetrics::default(),
			queue: Vec::new(),
			next_network_id: 0,
			saves: save::Saves::default(),
			chunk_workers: chunk_workers::ChunkWorkers::default(),
			pregen: None,
			remote_output: Default::default(),
			stop_requested: false,
		}
	}

	/// The time that the game loop used for the previous tick: the inbound packets, the
	/// scheduled tasks, the listeners and the sync. It does not include the wait for the next
	/// tick. If it is more than `1 / config.tps` seconds, the server is late.
	pub fn last_tick_time(&self) -> Duration {
		self.metrics.last_tick_time()
	}

	/// The tick metrics: the mean and the longest tick time, the TPS, the slow ticks and the
	/// received packets.
	pub fn metrics(&self) -> &TickMetrics {
		&self.metrics
	}

	/// The network counters of the whole server: the packets and the bytes in and out, the socket
	/// writes, the encode and write times, and the packets of each type. For one player, see
	/// `player.connection.stats()`.
	pub fn server_stats(&self) -> &crate::game::metrics::ServerStats {
		&self.server_stats
	}

	/// Use the counters that the connection tasks write. The timings start their network numbers
	/// again.
	pub(crate) fn set_server_stats(&mut self, stats: Arc<crate::game::metrics::ServerStats>) {
		#[cfg(feature = "timings")]
		self.timings.set_server_stats(stats.clone());
		self.server_stats = stats;
	}

	/// The time of each game-loop system and each listener (`/timings`).
	#[cfg(feature = "timings")]
	pub fn timings(&self) -> &Timings {
		&self.timings
	}

	#[cfg(feature = "timings")]
	pub fn timings_mut(&mut self) -> &mut Timings {
		&mut self.timings
	}

	/// The time of one tick at `config.tps`.
	pub fn tick_budget(&self) -> Duration {
		Duration::from_secs(1) / self.config.tps.max(1)
	}

	/// Run one system of the tick, and add its time to the timings.
	pub(crate) fn timed(&mut self, system: &'static str, f: impl FnOnce(&mut Self)) {
		#[cfg(feature = "timings")]
		if self.timings.is_enabled() {
			let started = Instant::now();
			f(self);
			self.timings.record_system(system, started.elapsed());
			return;
		}
		#[cfg(not(feature = "timings"))]
		let _ = system;
		f(self);
	}

	/// End the tick for the timings, and add a history entry if one is due.
	#[cfg(feature = "timings")]
	fn end_timings_tick(&mut self, work: Duration, lag_limit: Duration) {
		self.timings.end_tick(work, lag_limit);
		if self.timings.sample_due() {
			let sample = timings::HistorySample {
				players: self.players.len(),
				entities: self.entities.len(),
				chunks: self.instances.iter().map(|(_, i)| i.loaded_chunk_count()).sum(),
				instances: self.instances.len(),
				..Default::default()
			};
			self.timings.push_sample(sample);
		}
	}

	/// A tick that takes longer than this is slow (`ServerConfig::slow_tick_warning_ms`, or the
	/// time of one tick).
	fn slow_tick_limit(&self) -> Duration {
		match self.config.slow_tick_warning_ms {
			0 => self.tick_budget(),
			ms => Duration::from_millis(ms),
		}
	}

	/// Stop the server at the end of the current tick, as Ctrl+C does: the plugins are disabled,
	/// and the players are kicked.
	pub fn shutdown(&mut self) {
		self.stop_requested = true;
	}

	/// Move a player to `position` in `instance`. The player keeps the look direction.
	///
	/// The move happens after the current handler returns. If the player leaves or the instance
	/// does not exist at that time, nothing happens.
	pub fn transfer(&mut self, player: PlayerId, instance: InstanceId, position: Vec3) {
		self.queue.push(GameCommand::Transfer {
			player,
			instance,
			position,
			rotation: None,
		});
	}

	/// The same as `transfer`, but also set the look direction.
	pub fn transfer_with_rotation(&mut self, player: PlayerId, instance: InstanceId, position: Vec3, yaw: f32, pitch: f32) {
		self.queue.push(GameCommand::Transfer {
			player,
			instance,
			position,
			rotation: Some((yaw, pitch)),
		});
	}

	/// Apply the queued commands, in the order that they were queued.
	pub(crate) fn apply_commands(&mut self) {
		while !self.queue.is_empty() {
			for command in std::mem::take(&mut self.queue) {
				match command {
					GameCommand::Transfer {
						player,
						instance,
						position,
						rotation,
					} => join::transfer(self, player, instance, position, rotation),
					GameCommand::Respawn {
						player,
					} => self.apply_respawn(player),
				}
			}
		}
	}

	/// Fire `PacketIn`, then do the default handling of a PLAY packet. Add new packet handlers
	/// here.
	pub(crate) fn handle_packet(&mut self, id: PlayerId, packet: Packet) {
		#[cfg(feature = "timings")]
		if self.timings.is_enabled() && self.timings.is_verbose() {
			let packet_id = packet.packet_id().0;
			// The name comes from the Debug text, so make it only for the first packet of a type.
			let name = (!self.timings.knows_packet(packet_id)).then(|| packet_name(&packet));
			let started = Instant::now();
			self.handle_packet_untimed(id, packet);
			self.timings.record_packet(packet_id, || name.unwrap_or_default(), started.elapsed());
			return;
		}
		self.handle_packet_untimed(id, packet);
	}

	fn handle_packet_untimed(&mut self, id: PlayerId, packet: Packet) {
		let Some(instance) = self.players.get(id).map(|p| p.instance()) else { return };
		let mut event = PacketIn::new(id, instance, packet);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}

		let Some(player) = self.players.get_mut(id) else { return };
		// A dead player cannot attack or use things. The client sends none of these on the death
		// screen.
		if player.is_dead()
			&& matches!(
				event.packet,
				Packet::Attack(_) | Packet::Interact(_) | Packet::UseItem(_) | Packet::UseItemOn(_) | Packet::PlayerAction(_) | Packet::PickItemFromBlock(_)
			) {
			return;
		}
		match event.packet {
			Packet::ServerboundKeepAlive(p) => {
				if let Some((pending, sent)) = player.keep_alive.pending
					&& pending == p.keep_alive_id
				{
					player.keep_alive.pending = None;
					player.set_latency(sent.elapsed().as_millis().min(i32::MAX as u128) as i32);
				}
			}
			Packet::ConfirmTeleport(p) => {
				if player.pending_teleport == Some(p.teleport_id.0) {
					player.pending_teleport = None;
				}
			}
			Packet::SetPlayerPosition(p) => self.handle_move(id, Some(Vec3::new(p.x, p.y, p.z)), None, p.flags.on_ground()),
			Packet::SetPlayerPositionRotation(p) => self.handle_move(id, Some(Vec3::new(p.x, p.y, p.z)), Some((p.yaw, p.pitch)), p.flags.on_ground()),
			Packet::SetPlayerRotation(p) => self.handle_move(id, None, Some((p.yaw, p.pitch)), p.flags.on_ground()),
			Packet::SetPlayerMovementFlags(p) => self.handle_move(id, None, None, p.flags.on_ground()),
			Packet::PlayerAbilitiesServer(p) => {
				player.flying = p.flags.flying();
				if player.flying {
					player.fall_distance = 0.0;
				}
			}
			Packet::ChatMessage(p) => {
				if self.check_chat_text(id, &p.message) {
					self.handle_chat(id, instance, p.message);
				}
			}
			// Signed chat is not supported, so the server uses the text of a signed command and
			// ignores the signatures.
			Packet::ChatCommand(p) => {
				if self.check_chat_text(id, &p.command) {
					self.execute_command_body(CommandSender::Player(id), &p.command);
				}
			}
			Packet::SignedChatCommand(p) => {
				if self.check_chat_text(id, &p.command) {
					self.execute_command_body(CommandSender::Player(id), &p.command);
				}
			}
			Packet::CommandSuggestionsRequest(p) => {
				if p.text.chars().count() <= MAX_CHAT_LENGTH {
					self.send_suggestions(id, p.transaction_id, &p.text);
				}
			}
			Packet::PlayerAction(p) => self.handle_player_action(id, p.status, p.location, p.sequence_id.0),
			Packet::UseItemOn(p) => self.handle_use_item_on(id, p),
			Packet::UseItem(p) => self.handle_use_item(id, p.hand, p.sequence.0),
			Packet::PickItemFromBlock(p) => self.handle_pick_block(id, p.location, p.include_data),
			Packet::ChunkBatchReceived(p) => player.chunks.batch_received(p.rate),
			Packet::SetHeldItemServer(p) => {
				if let Ok(slot) = u8::try_from(p.slot) {
					player.inventory_mut().set_held_slot(slot);
					// Like vanilla, a new held slot stops the item use.
					if player.is_using_item() {
						player.set_using_item(None);
					}
				}
			}
			Packet::SetCreativeModeSlot(p) => self.handle_creative_slot(id, p.slot, &p.clicked_item.0),
			Packet::ChangeGameMode(p) => self.handle_change_game_mode(id, p.gamemode),
			Packet::ClickContainer(p) => self.handle_click(id, p),
			Packet::CloseContainerServer(p) => self.handle_close_window(id, p.window_id.0),
			Packet::Interact(p) => {
				let offset = Vec3::new(p.target_offset.x, p.target_offset.y, p.target_offset.z);
				self.handle_interact(id, instance, p.entity_id.0, p.hand, offset, p.sneak_key_pressed);
			}
			Packet::Attack(p) => self.handle_attack(id, instance, p.entity_id.0),
			Packet::Punch(_) => self.handle_swing(id, instance, Hand::Main),
			Packet::PlayerCommand(p) => self.handle_player_command(id, instance, p.action),
			Packet::PlayerInput(p) => self.handle_player_input(id, instance, p.flags),
			Packet::ClientInformationPlay(p) => {
				let parts = (0..8).filter(|i| p.displayed_skin_parts.flags.get_bit(*i)).fold(0u8, |acc, i| acc | (1 << i));
				player.metadata_mut().set(crate::entity::meta::index::SKIN_PARTS, crate::entity::meta::MetadataValue::Byte(parts));
			}
			Packet::CookieResponsePlay(p) => {
				let payload = p.payload.value().map(|data| data.slice().to_vec());
				self.fire(&mut CookieReceived {
					player: id,
					instance,
					key: p.key.to_string(),
					payload,
				});
			}
			Packet::ClientCommand(p) => {
				if p.action == ClientStatusAction::PerformRespawn && player.is_dead() {
					self.respawn(id);
				}
			}
			Packet::CustomClickAction(p) => self.handle_custom_click(id, instance, p.id.to_string(), p.payload),
			Packet::AcknowledgeMessage(_) | Packet::PlayerSession(_) => {}
			Packet::ClientTickEnd(_) => {}
			other => debug!("Unhandled packet from {}: {other:?}", player.name),
		}
	}

	/// The game mode switcher (F3 + F4). Like vanilla, only a player with permission level 2 or
	/// more can use it, and the player gets the message of `/gamemode`.
	fn handle_change_game_mode(&mut self, id: PlayerId, mode: u8) {
		let Some(player) = self.players.get_mut(id) else { return };
		let Some(mode) = crate::player::gamemode::GameMode::from_id(i32::from(mode)) else { return };
		if player.permission_level() < 2 {
			warn!("{} tried to change the game mode without permission", player.name);
			return;
		}
		if player.game_mode == mode {
			return;
		}
		player.set_game_mode(mode);
		let text = format!("Set own game mode to {}", mode.display_name());
		info!("[{}: {text}]", player.name);
		player.send_message(text);
	}

	/// Like vanilla, kick a player who sends a chat message or a command that is too long or that
	/// has characters that are not allowed. Returns false if the player was kicked.
	fn check_chat_text(&mut self, id: PlayerId, text: &str) -> bool {
		let Some(player) = self.players.get(id) else { return false };
		if text.chars().count() > MAX_CHAT_LENGTH {
			player.kick("Chat message too long");
			return false;
		}
		if text.chars().any(|c| c == '\u{a7}' || c < ' ' || c == '\u{7f}') {
			player.kick("Illegal characters in chat");
			return false;
		}
		true
	}

	/// Fire `PlayerChat`. If no listener cancels it, send the message to the recipients.
	fn handle_chat(&mut self, id: PlayerId, instance: InstanceId, message: String) {
		let recipients = self.players.iter().map(|(id, _)| id).collect();
		let mut event = PlayerChat::new(id, instance, message, recipients);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}
		let Some(player) = self.players.get(id) else { return };
		info!("<{}> {}", player.name, event.message);
		let text = event
			.display
			.unwrap_or_else(|| TextComponent::translatable_with("chat.type.text", [TextComponent::new(player.name.clone()), TextComponent::new(event.message)]));
		for recipient in event.recipients.iter().filter_map(|r| self.players.get(*r)) {
			recipient.send_message(text.clone());
		}
	}

	/// Apply a movement packet. Like vanilla, ignore movement until the client confirms the last
	/// teleport, and kick the player for values that are not valid. Fire `PlayerMove` when the
	/// position or the look direction is in the packet. The chunk view moves at the end of the
	/// tick.
	fn handle_move(&mut self, id: PlayerId, position: Option<Vec3>, rotation: Option<(f32, f32)>, on_ground: bool) {
		let Some(player) = self.players.get_mut(id) else { return };
		if player.pending_teleport.is_some() {
			return;
		}
		// The connection task checks this too (`network::guard`); this check is for packets from
		// other sources (tests, plugins that fire packets).
		if position.is_some_and(|pos| !pos.is_finite() || pos.x.abs() > MAX_HORIZONTAL || pos.z.abs() > MAX_HORIZONTAL || pos.y.abs() > MAX_VERTICAL)
			|| rotation.is_some_and(|(yaw, pitch)| !yaw.is_finite() || !pitch.is_finite())
		{
			player.kick("Invalid move player packet received");
			return;
		}
		if position.is_none() && rotation.is_none() {
			self.update_player_physics(id, 0.0, on_ground);
			return;
		}

		let from = player.location();
		let (yaw, pitch) = rotation.map_or((from.yaw, from.pitch), |(yaw, pitch)| (yaw % 360.0, pitch.clamp(-90.0, 90.0)));
		let to = Location::new(position.unwrap_or(from.position), yaw, pitch);
		let mut event = PlayerMove::new(id, player.instance(), from, to, on_ground);
		self.fire(&mut event);

		let Some(player) = self.players.get_mut(id) else { return };
		if player.pending_teleport.is_some() || player.location() != from {
			// A listener moved the player.
			return;
		}
		if event.is_cancelled() {
			player.teleport(from.position, from.yaw, from.pitch);
		} else if event.to != to {
			let to = event.to;
			player.teleport(to.position, to.yaw, to.pitch);
		} else {
			player.position = to.position;
			player.yaw = to.yaw;
			player.pitch = to.pitch;
			self.update_player_physics(id, to.position.y - from.position.y, on_ground);
		}
		let tick = self.tick;
		if let Some(player) = self.players.get_mut(id)
			&& player.pending_teleport.is_none()
		{
			player.add_movement_sample(tick);
		}
	}
}

/// The name of a packet type from its Debug text: `ChatCommand(ChatCommandPacket { .. })` gives
/// `ChatCommand`.
#[cfg(feature = "timings")]
fn packet_name(packet: &Packet) -> String {
	format!("{} (0x{:02X})", crate::network::stats::packet_type_name(packet), packet.packet_id().0)
}

pub struct Game {
	ctx: GameContext,
	shared: Arc<SharedState>,
	plugins: PluginManager,
	enabled: bool,
}

impl Game {
	pub fn new(config: ServerConfig, shared: Arc<SharedState>, plugins: PluginManager) -> Self {
		let mut ctx = GameContext::new(config);
		ctx.set_server_stats(shared.stats.clone());
		// The connection tasks read the same hooks.
		ctx.login = shared.login.clone();
		ctx.damage_types = shared.damage_types.clone();
		Self {
			ctx,
			shared,
			plugins,
			enabled: false,
		}
	}

	/// Enable the plugins. The server does this before it accepts the first connection, so the
	/// login hooks of the plugins (`ctx.login`) are ready for the first login. `run` does it if
	/// it was not done.
	pub fn enable_plugins(&mut self) {
		if std::mem::replace(&mut self.enabled, true) {
			return;
		}
		self.plugins.enable(&mut self.ctx);
		#[cfg(feature = "timings")]
		self.ctx.timings.set_plugins(self.plugins.names().map(str::to_string).collect());
		// The clients get the registries once, so the types cannot change after this.
		self.ctx.damage_types.freeze();
	}

	/// Run until `shutdown` fires or all connection senders are gone. Then disable the plugins
	/// and kick the players.
	pub async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Inbound>, mut shutdown: oneshot::Receiver<()>) {
		self.enable_plugins();
		self.ctx.apply_commands();
		// No player is online yet, so no player needs the new commands.
		self.ctx.commands.take_dirty();
		if self.ctx.instances.is_empty() {
			warn!("No plugin added an instance, so players cannot join");
		}
		if !self.ctx.events.has_listeners::<PlayerPreJoin>() {
			warn!("No plugin listens for PlayerPreJoin, so players cannot join");
		}

		let mut interval = tokio::time::interval(Duration::from_secs(1) / self.ctx.config.tps.max(1));
		interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

		'run: loop {
			tokio::select! {
				_ = interval.tick() => {}
				_ = &mut shutdown => break 'run,
			}
			let started = Instant::now();
			self.ctx.metrics.start_tick();

			let mut disconnected = false;
			let inbound_started = Instant::now();
			loop {
				match rx.try_recv() {
					Ok(msg) => {
						self.handle_inbound(msg);
						self.ctx.apply_commands();
					}
					Err(mpsc::error::TryRecvError::Empty) => break,
					Err(mpsc::error::TryRecvError::Disconnected) => {
						disconnected = true;
						break;
					}
				}
			}
			#[cfg(feature = "timings")]
			if self.ctx.timings.is_enabled() {
				self.ctx.timings.record_system("inbound packets", inbound_started.elapsed());
			}
			#[cfg(not(feature = "timings"))]
			let _ = inbound_started;
			if disconnected {
				break 'run;
			}

			self.tick();
			let limit = self.ctx.slow_tick_limit();
			let work = started.elapsed();
			self.ctx.metrics.record(started, work, limit);
			#[cfg(feature = "timings")]
			self.ctx.end_timings_tick(work, limit);
			if self.ctx.stop_requested {
				info!("Stopping server");
				break 'run;
			}
		}

		self.stop().await;
	}

	/// The plugins stop while the players are still online. Then the server saves the players
	/// and the instances, the players get "Server closed" (the same message as vanilla), and the
	/// server waits until all saves are on disk.
	async fn stop(&mut self) {
		self.plugins.disable(&mut self.ctx);
		self.ctx.save_all();
		for player in self.ctx.players.values() {
			player.kick("Server closed");
		}
		self.ctx.players.clear();
		self.update_player_count();
		self.ctx.wait_for_saves().await;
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
				self.ctx.inventory_before_leave(player_id);
				if let Some(mut player) = self.ctx.players.remove(player_id) {
					self.update_player_count();
					self.ctx.player_left_entities(&mut player);
					let mut leave = PlayerLeave {
						player,
					};
					self.ctx.fire(&mut leave);
					self.ctx.events.remove_player(player_id);
					self.ctx.save_left_player(&leave.player);
				}
			}
			Inbound::Packet {
				id,
				packet,
			} => {
				self.ctx.metrics.count_packet();
				let Some(player) = self.ctx.players.by_connection(id) else { return };
				self.ctx.handle_packet(player, packet);
			}
			Inbound::Console(line) => {
				let line = line.trim();
				if !line.is_empty() {
					self.ctx.execute_command(CommandSender::Console, line);
				}
			}
			#[cfg(feature = "rcon")]
			Inbound::Remote {
				command,
				reply,
			} => {
				let output = self.ctx.execute_remote_command(command.trim());
				// The client can disconnect before the output is ready.
				let _ = reply.send(output);
			}
			Inbound::Call(call) => (call.0)(&mut self.ctx),
		}
	}

	fn join(&mut self, handle: ConnectionHandle, profile: crate::network::login::GameProfile) {
		let name = profile.name.clone();
		let config = &self.ctx.config;
		let permission_level = if ServerConfig::list_contains(&config.operators, &profile.name, &profile.uuid) {
			config.op_permission_level
		} else {
			0
		};
		let mut pre_join = PlayerPreJoin::new(profile, config.default_gamemode, permission_level);
		if let Some(saved) = self.ctx.load_saved_player(pre_join.profile.uuid, &name) {
			pre_join.instance = saved.instance.as_deref().and_then(|n| self.ctx.instances.by_name(n));
			if pre_join.instance.is_some() {
				pre_join.position = Some(saved.position);
				pre_join.rotation = Some((saved.yaw, saved.pitch));
			}
			pre_join.game_mode = saved.game_mode;
			pre_join.previous_game_mode = saved.previous_game_mode;
			pre_join.saved = Some(saved);
		}
		self.ctx.fire(&mut pre_join);

		let Some(instance) = pre_join.instance.and_then(|id| self.ctx.instances.get(id).map(|i| (id, i))) else {
			warn!("No plugin selected a valid instance for player {name}, so the player is kicked");
			handle.send(DisconnectPlayPacket::new(TextComponent::new("No world is available".to_string())));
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
			permission_level: pre_join.permission_level,
			last_death: pre_join.saved.as_ref().and_then(|s| s.last_death.clone()),
		};

		let saved = pre_join.saved;
		match join::place_new_player(&mut self.ctx, handle.clone(), pre_join.profile, spawn) {
			Ok(player) => {
				if let Some(saved) = saved
					&& let Some(p) = self.ctx.players.get_mut(player)
				{
					p.on_ground = saved.on_ground;
					let inventory = p.inventory_mut();
					for (slot, item) in saved.inventory {
						inventory.set(slot, item);
					}
					inventory.set_held_slot(saved.held_slot);
					p.health_mut().set(saved.health);
					p.health_mut().set_absorption(saved.absorption);
					p.set_food(saved.food);
					p.set_saturation(saved.saturation);
					self.ctx.saved_attachments.load(&saved.attachments, p.attachments_mut());
				}
				// A player who left dead gets the death screen again, like vanilla.
				if self.ctx.players.get(player).is_some_and(|p| p.health().current() <= 0.0) {
					self.ctx.join_dead(player);
				}
				self.update_player_count();
				self.ctx.fire(&mut PlayerJoin {
					player,
					instance: instance_id,
				});
			}
			Err(e) => {
				error!("Cannot place player {name} ({}) in the world: {e}", handle.id);
				handle.disconnect();
			}
		}
	}

	/// One tick: keep-alive, the scheduler, `ServerTick`, `InstanceTick` for each instance, then
	/// the path searches, the entity behaviors, the entity physics, the item entities (despawn and pickup) and the removal of dead entities. At the end: the command queue, the commands, the block changes, the
	/// chunks and the entities (the sync pass needs the chunks that the clients have).
	fn tick(&mut self) {
		self.ctx.tick += 1;
		self.ctx.timed("keep alive", |ctx| Self::keep_alive(&mut ctx.players));
		self.ctx.run_tick();
	}

	fn keep_alive(players: &mut Players) {
		let now = Instant::now();
		for (_, player) in players.iter_mut() {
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
		#[cfg(feature = "rcon")]
		if self.ctx.config.query.enabled {
			self.shared.query.set_player_names(self.ctx.players.values().map(|p| p.name.clone()).collect());
		}
	}
}

impl GameContext {
	/// The game part of one tick (`ctx.tick` is already the new tick): all steps of `Game::tick`
	/// after the keep-alive.
	pub(crate) fn run_tick(&mut self) {
		let ctx = self;
		ctx.timed("scheduler", Self::run_scheduler);
		ctx.timed("entity loading", Self::restore_chunk_entities);
		let tick = ctx.tick;
		ctx.timed("server tick event", |ctx| {
			ctx.fire(&mut ServerTick {
				tick,
			})
		});
		if ctx.events.has_listeners::<InstanceTick>() {
			ctx.timed("instance tick events", |ctx| {
				let instances: Vec<InstanceId> = ctx.instances.iter().map(|(id, _)| id).collect();
				for instance in instances {
					ctx.fire(&mut InstanceTick {
						instance,
						tick,
					});
				}
			});
		}
		ctx.timed("path searches", Self::tick_paths);
		ctx.timed("entity behaviors", Self::tick_entities);
		ctx.timed("entity physics", Self::tick_physics);
		ctx.timed("item entities", Self::tick_items);
		ctx.timed("deaths", Self::tick_deaths);
		ctx.timed("queued commands", Self::apply_commands);
		ctx.timed("respawn screens", Self::sync_respawn_screens);
		ctx.timed("weather", Self::sync_weather);
		ctx.timed("time", Self::sync_time);
		ctx.timed("command tree", Self::sync_commands);
		ctx.timed("block changes", Self::sync_blocks);
		ctx.timed("chunk sending", Self::send_chunks);
		ctx.timed("generated entities", |ctx| {
			ctx.restore_chunk_entities();
			ctx.spawn_generated_entities();
		});
		ctx.timed("inventories", Self::sync_inventories);
		ctx.timed("entity sync", Self::sync_entities);
		ctx.timed("player UI", Self::sync_ui);
		ctx.timed("maps", |ctx| ctx.maps.sync(&ctx.players));
		if tick.is_multiple_of(CHUNK_UNLOAD_INTERVAL) {
			ctx.timed("chunk unloading", Self::unload_unused_chunks);
		}
		ctx.timed("autosave", Self::autosave);
	}
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;
	use crate::event::{Cancellable, Priority};
	use crate::instance::Instance;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::network::ConnectionId;
	use crate::network::Outbound;
	use crate::network::login::GameProfile;
	use crate::player::gamemode::GameMode;
	use sandstone::protocol::game::world::block_states::STONE;
	use sandstone::protocol::packets::packet_parts::PlayerPositionFlags;
	use sandstone::protocol::packets::{ConfirmTeleportPacket, SetPlayerPositionPacket, SetPlayerRotationPacket};
	use sandstone::protocol_types::datatypes::var_types::VarInt;

	fn flat(dimension_type: DimensionType) -> Instance {
		Instance::new(dimension_type, FlatGenerator::new(&dimension_type, &[FlatLayer::new(STONE, 4)], "minecraft:plains"))
	}

	/// A context with one player in a new instance, and the receiver of the packets of the player.
	/// A joining player gets all chunks of its view at once.
	pub(crate) fn setup(view_distance: i32) -> (GameContext, PlayerId, [InstanceId; 3], mpsc::UnboundedReceiver<Outbound>) {
		let mut ctx = GameContext::new(ServerConfig {
			view_distance,
			chunks: crate::config::ChunkSendConfig {
				spawn_radius: view_distance,
				..Default::default()
			},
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
			permission_level: 0,
			last_death: None,
		};
		let player = join::place_new_player(&mut ctx, handle, profile, spawn).unwrap();
		(ctx, player, [a, b, end], rx)
	}

	pub(crate) fn packets(rx: &mut mpsc::UnboundedReceiver<Outbound>) -> Vec<Packet> {
		std::iter::from_fn(|| rx.try_recv().ok()).filter_map(Outbound::into_packet).collect()
	}

	pub(crate) fn count(packets: &[Packet], f: impl Fn(&Packet) -> bool) -> usize {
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
		assert_eq!(p.chunk_view().unwrap().center_x, 6);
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

	/// Confirm the teleport of the join, so that the server accepts movement.
	pub(crate) fn ready(ctx: &mut GameContext, player: PlayerId, rx: &mut mpsc::UnboundedReceiver<Outbound>) {
		let id = ctx.players.get(player).unwrap().pending_teleport.unwrap();
		ctx.handle_packet(player, Packet::ConfirmTeleport(ConfirmTeleportPacket::new(VarInt(id), 0.0, 0.0, 0.0, 0.0, 0.0)));
		assert_eq!(ctx.players.get(player).unwrap().pending_teleport, None);
		packets(rx);
	}

	pub(crate) fn walk(ctx: &mut GameContext, player: PlayerId, x: f64, z: f64) {
		ctx.handle_packet(player, Packet::SetPlayerPosition(SetPlayerPositionPacket::new(x, -60.0, z, PlayerPositionFlags::default())));
	}

	#[test]
	fn move_updates_the_player() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		ctx.events.on(|_, e: &mut PlayerMove| {
			assert!(e.position_changed());
			assert_eq!(e.from.position, Vec3::new(0.5, -60.0, 0.5));
		});

		walk(&mut ctx, player, 3.0, 4.0);
		assert_eq!(ctx.players.get(player).unwrap().position, Vec3::new(3.0, -60.0, 4.0));
		assert!(packets(&mut rx).is_empty());
	}

	#[test]
	fn movement_samples_keep_the_last_accepted_moves() {
		use crate::player::MOVEMENT_SAMPLES;
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		let samples = |ctx: &GameContext| ctx.players.get(player).unwrap().movement_samples().copied().collect::<Vec<_>>();
		assert!(samples(&ctx).is_empty());

		// The first move after the join teleport has `teleport` set, but it is now too old.
		for i in 0..MOVEMENT_SAMPLES + 10 {
			ctx.tick = i as u64;
			walk(&mut ctx, player, 0.5 + 0.1 * i as f64, 0.5);
		}
		let all = samples(&ctx);
		assert_eq!(all.len(), MOVEMENT_SAMPLES);
		assert_eq!(all[0].tick, 10, "the oldest samples are gone");
		assert!(all.windows(2).all(|w| w[0].tick < w[1].tick), "oldest first");
		let last = all.last().unwrap();
		assert_eq!(last.tick, (MOVEMENT_SAMPLES + 9) as u64);
		assert!((last.position.x - (0.5 + 0.1 * (MOVEMENT_SAMPLES + 9) as f64)).abs() < 1e-9);
		assert!(all.iter().all(|s| !s.teleport));

		// A cancelled move adds no sample. The first move after the server teleport has
		// `teleport` set, and the next move does not.
		ctx.events.on(|_, e: &mut PlayerMove| {
			if e.to.position.x > 50.0 {
				e.cancel();
			}
		});
		walk(&mut ctx, player, 60.0, 0.5);
		assert_eq!(samples(&ctx).len(), MOVEMENT_SAMPLES);
		assert_eq!(samples(&ctx).last().unwrap().tick, last.tick);
		ready(&mut ctx, player, &mut rx);
		ctx.tick += 1;
		walk(&mut ctx, player, 5.0, 0.5);
		ctx.tick += 1;
		walk(&mut ctx, player, 5.1, 0.5);
		let all = samples(&ctx);
		let [.., moved, next] = &all[..] else { unreachable!() };
		assert!(moved.teleport && !next.teleport);
		assert_eq!(next.position, Vec3::new(5.1, -60.0, 0.5));
	}

	#[test]
	fn cancelled_move_puts_the_player_back() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		ctx.events.on(|_, e: &mut PlayerMove| {
			if e.to.position.x > 10.0 {
				e.cancel();
			}
		});

		walk(&mut ctx, player, 20.0, 0.5);
		let p = ctx.players.get(player).unwrap();
		assert_eq!(p.position, Vec3::new(0.5, -60.0, 0.5));
		let sent = packets(&mut rx);
		assert!(matches!(&sent[..], [Packet::SyncPlayerPosition(p)] if p.x == 0.5 && p.z == 0.5));

		// The server ignores movement until the client confirms the teleport.
		walk(&mut ctx, player, 5.0, 0.5);
		assert_eq!(ctx.players.get(player).unwrap().position.x, 0.5);
		ready(&mut ctx, player, &mut rx);
		walk(&mut ctx, player, 5.0, 0.5);
		assert_eq!(ctx.players.get(player).unwrap().position.x, 5.0);
	}

	#[test]
	fn changed_move_target_teleports() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		ctx.events.on(|_, e: &mut PlayerMove| e.to.position.y = 100.0);

		walk(&mut ctx, player, 2.0, 2.0);
		assert_eq!(ctx.players.get(player).unwrap().position, Vec3::new(2.0, 100.0, 2.0));
		let sent = packets(&mut rx);
		assert!(matches!(&sent[..], [Packet::SyncPlayerPosition(p)] if p.y == 100.0));
	}

	#[test]
	fn rotation_only_move_keeps_the_position() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		ctx.events.on(|_, e: &mut PlayerMove| assert!(!e.position_changed()));

		ctx.handle_packet(player, Packet::SetPlayerRotation(SetPlayerRotationPacket::new(400.0, 120.0, PlayerPositionFlags::default())));
		let p = ctx.players.get(player).unwrap();
		assert_eq!((p.yaw, p.pitch), (40.0, 90.0));
		assert_eq!(p.position, Vec3::new(0.5, -60.0, 0.5));
	}

	#[test]
	fn cancelled_packet_is_not_handled() {
		let (mut ctx, player, [a, ..], mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		ctx.events.listen::<PacketIn>().priority(Priority::LOW).instance(a).handle(|_, e| {
			if matches!(e.packet, Packet::SetPlayerPosition(_)) {
				e.cancel();
			}
		});
		ctx.events.on(|_, _: &mut PlayerMove| panic!("the packet was cancelled"));

		walk(&mut ctx, player, 3.0, 3.0);
		assert_eq!(ctx.players.get(player).unwrap().position.x, 0.5);
	}

	#[test]
	fn player_filter_gets_only_its_player() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ready(&mut ctx, player, &mut rx);
		let other = PlayerId::default();
		ctx.events.listen::<PlayerMove>().player(other).handle(|_, e| e.cancel());

		walk(&mut ctx, player, 3.0, 3.0);
		assert_eq!(ctx.players.get(player).unwrap().position.x, 3.0);
	}

	fn switch_game_mode(ctx: &mut GameContext, player: PlayerId, mode: GameMode) {
		let packet = sandstone::protocol::packets::ChangeGameModePacket::new(mode.id() as u8);
		ctx.handle_packet(player, Packet::ChangeGameMode(packet));
	}

	#[test]
	fn game_mode_switcher_needs_permission_level_2() {
		let (mut ctx, player, _, mut rx) = setup(1);
		packets(&mut rx);

		switch_game_mode(&mut ctx, player, GameMode::Survival);
		assert_eq!(ctx.players.get(player).unwrap().game_mode, GameMode::Creative);
		assert!(packets(&mut rx).is_empty());

		ctx.set_permission_level(player, 2);
		packets(&mut rx);
		switch_game_mode(&mut ctx, player, GameMode::Survival);
		assert_eq!(ctx.players.get(player).unwrap().game_mode, GameMode::Survival);
		assert_eq!(count(&packets(&mut rx), |p| matches!(p, Packet::GameEvent(_))), 1);
	}
}
