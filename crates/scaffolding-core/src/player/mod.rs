//! Server-side player state.

pub mod cookie;
pub mod gamemode;
pub mod store;

use crate::attachment::{Attachments, impl_attachments};
use crate::entity::damage::{CHANGED_HEALTH, Health};
use crate::entity::meta::{EntityFlag, MetadataValue, Pose, index};
use crate::entity::{Animation, EntityId, EntityRef, Equipment, PLAYER_VIEW_DISTANCE, SentState, Tracked};
use crate::instance::block::BlockPos;
use crate::instance::dimension::DimensionKey;
use crate::instance::view::ChunkTracker;
use crate::instance::{ChunkView, InstanceId};
use crate::inventory::sync::WindowSync;
use crate::inventory::{Menu, PlayerInventory, slot};
use crate::item::ItemStack;
use crate::network::login::{GameProfile, ProfileProperty};
use crate::network::{ConnectionHandle, ConnectionId};
use crate::player::gamemode::GameMode;
use crate::skin::{Skin, set_skin_property};
use crate::text::TextComponent;
use crate::ui::dialog::OpenDialog;
use crate::ui::tablist::{INFO_DISPLAY_NAME, INFO_GAME_MODE, INFO_LATENCY, INFO_LISTED, INFO_ORDER};
use crate::ui::{ParticleEffect, Sidebars, Sound, SoundCategory, Title};
use sandstone::protocol::packets::packet_parts::entity::EntityStatusEnum;
use sandstone::protocol::packets::packet_parts::player::TeleportFlags;
use sandstone::protocol::packets::packet_parts::{GameEventType, PlayerAbilityFlags};
use sandstone::protocol::packets::{
	ClearTitlesPacket, CombatDeathPacket, DisconnectPlayPacket, EntityEventPacket, GameEventPacket, Packet, PlayerAbilitiesPacket, SetActionBarTextPacket, SetHealthPacket, SetHeldItemPacket,
	SetTabListHeaderAndFooterPacket, SyncPlayerPositionPacket, SystemChatMessagePacket,
};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use slotmap::{SlotMap, new_key_type};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;
use uuid::Uuid;

new_key_type! {
	/// The ID of an online player. It is a generational key: after the player leaves, the ID
	/// gives `None`, also if a new player joins on the same slot.
	pub struct PlayerId;
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

impl Vec3 {
	pub const fn new(x: f64, y: f64, z: f64) -> Self {
		Self {
			x,
			y,
			z,
		}
	}

	pub fn is_finite(&self) -> bool {
		self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
	}
}

/// One of the two hands of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hand {
	Main,
	Off,
}

/// A position and a look direction.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Location {
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
}

impl Location {
	pub const fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
		Self {
			position,
			yaw,
			pitch,
		}
	}
}

pub struct Player {
	pub id: PlayerId,
	pub connection: ConnectionHandle,
	pub name: String,
	/// The Mojang UUID in online mode, or the offline UUID in offline mode.
	pub uuid: Uuid,
	/// Profile properties from login. The `textures` property holds the skin. Use `set_skin` to
	/// change the skin: a change here is not sent to the clients.
	pub properties: Vec<ProfileProperty>,

	/// The instance that the player is in. Use `GameContext::transfer` to change it.
	pub(crate) instance: InstanceId,
	/// The position of the feet.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	/// The distance that the player fell since it was last on the ground, from the movement
	/// packets. See `fall_distance`.
	pub(crate) fall_distance: f64,
	/// The client says that the player flies (creative mode or `allow_flying`).
	pub(crate) flying: bool,
	flight_speed_multiplier: f32,
	/// The hand that uses an item (eats, drinks, draws a bow, blocks with a shield) and the tick
	/// when the use started. See `GameContext::start_using_item`.
	pub(crate) using_item: Option<(Hand, u64)>,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	/// The health, the max health and the absorption. See `health`.
	pub(crate) health: Health,
	/// The food level (0 to 20) and the saturation. The core only stores them and sends them
	/// with the health (Set Health).
	food: i32,
	saturation: f32,
	/// The permission level for commands (0 to 4). Use `GameContext::set_permission_level` to
	/// change it.
	permission_level: u8,
	/// The instant respawn value that the client has (Login sends false). The sync pass sends
	/// the value of the instance when it is different.
	pub(crate) client_immediate_respawn: bool,
	/// The weather that the client has: raining, the rain level and the thunder level. Login and
	/// Respawn make a new level with no rain. The sync pass sends the weather of the instance.
	pub(crate) client_weather: (bool, f32, f32),
	/// The time revision of the instance (`WorldTime::revision`) that the client has. `None`
	/// after Login and Respawn. The sync pass sends the time when it is different.
	pub(crate) client_time: Option<u64>,
	/// The place of the last death. See `last_death_location`.
	pub(crate) last_death: Option<DeathLocation>,
	/// The last accepted movements, oldest first. See `movement_samples`.
	pub(crate) movement_samples: VecDeque<MovementSample>,
	/// The server moved the player after the last sample: the next sample has `teleport` set.
	moved_by_server: bool,

	/// The chunks that the client has and the chunks that wait to be sent.
	pub(crate) chunks: ChunkTracker,
	/// The items, the cursor and the selected hotbar slot.
	pub(crate) inventory: PlayerInventory,
	/// The menu that the player has open. Use `GameContext::open_menu` and
	/// `GameContext::close_menu` to change it.
	pub(crate) menu: Option<Menu>,
	/// The slots of the open window that the client has.
	pub(crate) window: WindowSync,
	/// The highest block change sequence that the server must acknowledge at the end of the tick.
	pub(crate) block_ack: Option<i32>,
	/// The ID of the last Synchronize Player Position that the client did not confirm. Vanilla
	/// ignores movement packets until the client confirms the teleport.
	pub pending_teleport: Option<i32>,
	next_teleport_id: i32,
	pub keep_alive: KeepAliveState,
	/// The time of the last keep-alive answer, in milliseconds.
	latency: i32,
	/// The name in the player list. `None` shows the player name.
	list_name: Option<TextComponent>,
	/// The Player Info Update actions that changed (game mode, latency, display name).
	pub(crate) info_changes: u8,
	/// The state that the viewers of this player get.
	pub(crate) tracked: Tracked,
	/// The players and entities that the client has, with their protocol entity IDs.
	pub(crate) visible: HashMap<EntityRef, i32>,
	pub(crate) per_viewer_sent: HashMap<EntityRef, SentState>,
	/// The players and entities that this player must not see.
	hidden: HashSet<EntityRef>,
	/// The player list entries of the NPCs (player-type entities) that the client has.
	pub(crate) npc_infos: HashMap<EntityId, Uuid>,
	/// The skin changed. The sync pass shows the new skin to all clients.
	pub(crate) skin_changed: bool,
	/// The order in the tab list (higher is higher in the list).
	list_order: i32,
	/// False hides the player from the tab list of all players.
	listed: bool,
	/// The latency that the tab list shows. `None` shows the real latency.
	list_latency: Option<i32>,
	/// The header and the footer of the tab list.
	tab_list: (TextComponent, TextComponent),
	/// The sidebars. The sync pass sends the changes.
	pub(crate) sidebars: Sidebars,
	/// The button handlers of the dialog that is open.
	pub(crate) dialog: Option<OpenDialog>,
	/// The number of dialogs that the player got. It makes the click IDs of each dialog
	/// different.
	pub(crate) dialog_count: u64,
	attachments: Attachments,
}

impl_attachments!(Player);

impl Player {
	pub(crate) fn new(id: PlayerId, connection: ConnectionHandle, entity_id: i32, profile: GameProfile, spawn: &PlayerSpawn) -> Self {
		let mut tracked = Tracked::new(PLAYER_VIEW_DISTANCE);
		tracked.network_id = entity_id;
		// Vanilla clients show all skin parts by default. Client Information changes it.
		tracked.metadata.set(index::SKIN_PARTS, MetadataValue::Byte(0x7F));
		Self {
			id,
			connection,
			name: profile.name,
			uuid: profile.uuid,
			properties: profile.properties,
			instance: spawn.instance,
			position: spawn.position,
			yaw: spawn.yaw,
			pitch: spawn.pitch,
			on_ground: false,
			fall_distance: 0.0,
			flying: spawn.game_mode == GameMode::Spectator,
			flight_speed_multiplier: 1.0,
			using_item: None,
			game_mode: spawn.game_mode,
			previous_game_mode: spawn.previous_game_mode,
			health: Health::default(),
			food: 20,
			saturation: 5.0,
			permission_level: spawn.permission_level.min(4),
			client_immediate_respawn: false,
			client_weather: (false, 0.0, 0.0),
			client_time: None,
			last_death: spawn.last_death.clone(),
			movement_samples: VecDeque::with_capacity(MOVEMENT_SAMPLES),
			moved_by_server: true,
			chunks: ChunkTracker::new(),
			inventory: PlayerInventory::new(),
			menu: None,
			window: WindowSync::default(),
			block_ack: None,
			pending_teleport: None,
			next_teleport_id: 1,
			keep_alive: KeepAliveState::new(),
			latency: 0,
			list_name: None,
			info_changes: 0,
			tracked,
			visible: HashMap::new(),
			per_viewer_sent: HashMap::new(),
			hidden: HashSet::new(),
			npc_infos: HashMap::new(),
			skin_changed: false,
			list_order: 0,
			listed: true,
			list_latency: None,
			tab_list: (TextComponent::new(""), TextComponent::new("")),
			sidebars: Sidebars::default(),
			dialog: None,
			dialog_count: 0,
			attachments: Attachments::new(),
		}
	}

	/// The skin (the `textures` profile property). `None` shows a default skin.
	pub fn skin(&self) -> Option<Skin> {
		Skin::from_properties(&self.properties)
	}

	/// Change the skin. `None` shows a default skin. At the end of the tick, the other clients
	/// see the new skin, and this player gets a Respawn in the same place, because a client reads
	/// its own skin only when it makes the player.
	pub fn set_skin(&mut self, skin: Option<Skin>) {
		if self.skin() == skin {
			return;
		}
		set_skin_property(&mut self.properties, skin.as_ref());
		self.skin_changed = true;
	}

	/// The address of the client. `None` for a test connection.
	pub fn address(&self) -> Option<std::net::SocketAddr> {
		self.connection.address()
	}

	/// The entity ID of the protocol. Other players see this player with this ID.
	pub fn entity_id(&self) -> i32 {
		self.tracked.network_id
	}

	/// The metadata that other players see (flags, pose, skin parts).
	pub fn metadata(&self) -> &crate::entity::meta::Metadata {
		&self.tracked.metadata
	}

	/// Change the metadata. The player and the viewers get the changed values at the end of the
	/// tick.
	pub fn metadata_mut(&mut self) -> &mut crate::entity::meta::Metadata {
		&mut self.tracked.metadata
	}

	pub fn is_sneaking(&self) -> bool {
		self.tracked.metadata.has_flag(EntityFlag::SNEAKING)
	}

	pub fn is_sprinting(&self) -> bool {
		self.tracked.metadata.has_flag(EntityFlag::SPRINTING)
	}

	pub(crate) fn set_sneaking(&mut self, sneaking: bool) {
		let metadata = &mut self.tracked.metadata;
		metadata.set_flag(EntityFlag::SNEAKING, sneaking);
		metadata.set_pose(if sneaking {
			Pose::Sneaking
		} else {
			Pose::Standing
		});
	}

	pub(crate) fn set_sprinting(&mut self, sprinting: bool) {
		self.tracked.metadata.set_flag(EntityFlag::SPRINTING, sprinting);
	}

	/// The items that other players see on this player.
	pub fn equipment(&self) -> &Equipment {
		&self.tracked.equipment
	}

	/// Swing an arm for the other players that see this player.
	pub fn swing(&mut self, hand: Hand) {
		self.tracked.swings.push(hand);
	}

	/// Play an animation for the other players that see this player.
	pub fn play_animation(&mut self, animation: Animation) {
		self.tracked.animations.push(animation);
	}

	/// The players and entities that ride this player. Use `GameContext::mount` to change them.
	pub fn passengers(&self) -> &[EntityRef] {
		&self.tracked.passengers
	}

	/// The entity or player that this player rides.
	pub fn vehicle(&self) -> Option<EntityRef> {
		self.tracked.vehicle
	}

	/// The players and entities that the client has now.
	pub fn visible(&self) -> impl Iterator<Item = EntityRef> + '_ {
		self.visible.keys().copied()
	}

	pub fn can_see(&self, target: impl Into<EntityRef>) -> bool {
		self.visible.contains_key(&target.into())
	}

	/// Do not show a player or an entity to this player, also when it is near. The change
	/// happens at the end of the tick.
	pub fn hide(&mut self, target: impl Into<EntityRef>) {
		self.hidden.insert(target.into());
	}

	/// Undo `hide`.
	pub fn show(&mut self, target: impl Into<EntityRef>) {
		self.hidden.remove(&target.into());
	}

	pub fn is_hidden(&self, target: impl Into<EntityRef>) -> bool {
		self.hidden.contains(&target.into())
	}

	/// The time of the last keep-alive answer, in milliseconds.
	pub fn latency(&self) -> i32 {
		self.latency
	}

	pub(crate) fn set_latency(&mut self, ms: i32) {
		if ms != self.latency {
			self.latency = ms;
			if self.list_latency.is_none() {
				self.info_changes |= INFO_LATENCY;
			}
		}
	}

	/// The latency that the tab list of all players shows for this player.
	pub fn shown_latency(&self) -> i32 {
		self.list_latency.unwrap_or(self.latency)
	}

	/// Show another latency icon in the tab list. `None` shows the real latency. See
	/// `ui::tablist::latency` for the values of each icon.
	pub fn set_list_latency(&mut self, ms: Option<i32>) {
		if ms != self.list_latency {
			self.list_latency = ms;
			self.info_changes |= INFO_LATENCY;
		}
	}

	/// The order in the tab list. A higher order is higher in the list (0 by default).
	pub fn list_order(&self) -> i32 {
		self.list_order
	}

	pub fn set_list_order(&mut self, order: i32) {
		if order != self.list_order {
			self.list_order = order;
			self.info_changes |= INFO_ORDER;
		}
	}

	/// False if the tab list of the players does not show this player.
	pub fn is_listed(&self) -> bool {
		self.listed
	}

	pub fn set_listed(&mut self, listed: bool) {
		if listed != self.listed {
			self.listed = listed;
			self.info_changes |= INFO_LISTED;
		}
	}

	/// The header and the footer of the tab list of this player.
	pub fn tab_list(&self) -> (&TextComponent, &TextComponent) {
		(&self.tab_list.0, &self.tab_list.1)
	}

	/// Set the header and the footer of the tab list of this player. An empty text hides it.
	pub fn set_tab_list(&mut self, header: impl Into<TextComponent>, footer: impl Into<TextComponent>) {
		self.tab_list = (header.into(), footer.into());
		self.connection.send(SetTabListHeaderAndFooterPacket::new(self.tab_list.0.clone(), self.tab_list.1.clone()));
	}

	/// The sidebars of this player.
	pub fn sidebars(&self) -> &Sidebars {
		&self.sidebars
	}

	/// Change the sidebars of this player. The client gets the changes at the end of the tick.
	pub fn sidebars_mut(&mut self) -> &mut Sidebars {
		&mut self.sidebars
	}

	/// Show a title at once.
	pub fn show_title(&self, title: &Title) {
		for packet in title.packets() {
			self.connection.send(packet);
		}
	}

	/// Hide the title that is shown now.
	pub fn clear_title(&self) {
		self.connection.send(ClearTitlesPacket::new(false));
	}

	/// Hide the title and set the fade times back to the vanilla times.
	pub fn reset_title(&self) {
		self.connection.send(ClearTitlesPacket::new(true));
	}

	/// Play a sound for this player only, at its position.
	pub fn play_sound(&self, sound: &Sound) {
		self.play_sound_at(sound, self.eye_position());
	}

	/// Play a sound for this player only, at a position.
	pub fn play_sound_at(&self, sound: &Sound, position: Vec3) {
		if let Some(packet) = sound.at(position) {
			self.connection.send(packet);
		}
	}

	/// Stop the sounds of a category (all if `None`) with a name (all if `None`).
	pub fn stop_sound(&self, category: Option<SoundCategory>, name: Option<&str>) {
		if let Some(packet) = crate::ui::sound::stop_packet(category, name) {
			self.connection.send(packet);
		}
	}

	/// Show particles to this player only.
	pub fn spawn_particle(&self, position: Vec3, effect: &ParticleEffect) {
		self.connection.send(effect.packet(position));
	}

	/// The name in the player list. `None` shows the player name.
	pub fn list_name(&self) -> Option<&TextComponent> {
		self.list_name.as_ref()
	}

	/// Set the name in the player list of all players.
	pub fn set_list_name(&mut self, name: Option<TextComponent>) {
		self.list_name = name;
		self.info_changes |= INFO_DISPLAY_NAME;
	}

	pub fn instance(&self) -> InstanceId {
		self.instance
	}

	/// The position and the look direction.
	pub fn location(&self) -> Location {
		Location::new(self.position, self.yaw, self.pitch)
	}

	/// Move the player in the current instance. The client must confirm it.
	///
	/// This does not send chunks. To move far, or to another instance, use
	/// `GameContext::transfer`.
	pub fn teleport(&mut self, position: Vec3, yaw: f32, pitch: f32) {
		let id = self.next_teleport_id;
		self.next_teleport_id = self.next_teleport_id.wrapping_add(1);
		self.position = position;
		self.yaw = yaw;
		self.pitch = pitch;
		self.fall_distance = 0.0;
		self.pending_teleport = Some(id);
		self.moved_by_server = true;
		self.connection.send(Packet::SyncPlayerPosition(SyncPlayerPositionPacket::new(
			VarInt(id),
			position.x,
			position.y,
			position.z,
			0.0,
			0.0,
			0.0,
			yaw,
			pitch,
			TeleportFlags::default(),
		)));
	}

	/// The chunks around the player that the client has or will get. `None` before join and
	/// while the client makes a new level.
	pub fn chunk_view(&self) -> Option<ChunkView> {
		self.chunks.view()
	}

	/// The distance that the player fell since it was last on the ground, in blocks. The server
	/// gets it from the movement packets (the client moves the player). It is 0 while the player
	/// flies, and a teleport sets it to 0.
	pub fn fall_distance(&self) -> f64 {
		self.fall_distance
	}

	pub fn set_fall_distance(&mut self, distance: f64) {
		if distance.is_finite() {
			self.fall_distance = distance.max(0.0);
		}
	}

	/// Where the player last died, if the player died. The server sets it at each death. The
	/// client gets it in Login and Respawn (the recovery compass), and the player store saves
	/// it.
	pub fn last_death_location(&self) -> Option<&DeathLocation> {
		self.last_death.as_ref()
	}

	/// Change the last death location. The client gets the change at the next Respawn (a
	/// respawn or a move to another dimension type).
	pub fn set_last_death_location(&mut self, location: Option<DeathLocation>) {
		self.last_death = location;
	}

	/// The last movements that the server accepted (at most `MOVEMENT_SAMPLES`), oldest first.
	/// Validation plugins can use them to check the speed, the flight and the ground state.
	/// The first sample after a teleport has `teleport` set.
	pub fn movement_samples(&self) -> impl DoubleEndedIterator<Item = &MovementSample> + ExactSizeIterator {
		self.movement_samples.iter()
	}

	/// Add a sample of the current location.
	pub(crate) fn add_movement_sample(&mut self, tick: u64) {
		let sample = MovementSample {
			tick,
			position: self.position,
			yaw: self.yaw,
			pitch: self.pitch,
			on_ground: self.on_ground,
			teleport: std::mem::take(&mut self.moved_by_server),
		};
		if self.movement_samples.len() >= MOVEMENT_SAMPLES {
			self.movement_samples.pop_front();
		}
		self.movement_samples.push_back(sample);
	}

	/// True if the client says that the player flies.
	pub fn is_flying(&self) -> bool {
		self.flying
	}

	/// The hand that uses an item now (eats, drinks, draws a bow, blocks with a shield). See
	/// `GameContext::start_using_item`.
	pub fn active_hand(&self) -> Option<Hand> {
		self.using_item.map(|(hand, _)| hand)
	}

	pub fn is_using_item(&self) -> bool {
		self.using_item.is_some()
	}

	/// The server tick (`ctx.tick`) when the current item use started.
	pub fn item_use_start(&self) -> Option<u64> {
		self.using_item.map(|(_, tick)| tick)
	}

	/// Set the item use state and the hand state metadata (the viewers see the eat or the draw
	/// animation).
	pub(crate) fn set_using_item(&mut self, using: Option<(Hand, u64)>) {
		self.using_item = using;
		let flags = match using {
			None => 0,
			Some((Hand::Main, _)) => 0x01,
			Some((Hand::Off, _)) => 0x03,
		};
		self.tracked.metadata.set(index::LIVING_FLAGS, MetadataValue::Byte(flags));
	}

	/// Set the velocity of the player on the client (Set Entity Velocity), in blocks for each
	/// tick, for example for knockback. The client moves the player, so the server does not keep
	/// the velocity. The other players see the velocity too.
	pub fn set_velocity(&mut self, velocity: Vec3) {
		if velocity.is_finite() {
			self.tracked.velocity = Some(velocity);
		}
	}

	/// The health, the max health and the absorption.
	pub fn health(&self) -> &Health {
		&self.health
	}

	/// Change the health with no events. The client gets the new values at the end of the tick
	/// (Set Health, the max health attribute and the absorption metadata).
	pub fn health_mut(&mut self) -> &mut Health {
		&mut self.health
	}

	/// True after the death of the player (`EntityDeath` was not cancelled).
	pub fn is_dead(&self) -> bool {
		self.health.is_dead()
	}

	/// Show the death screen (Combat Death) with a death message.
	pub(crate) fn send_death_screen(&self, message: TextComponent) {
		self.connection.send(CombatDeathPacket::new(VarInt(self.entity_id()), message));
	}

	/// Send Set Health (the health, the food and the saturation) now.
	pub(crate) fn send_health(&self) {
		self.connection.send(Packet::SetHealth(SetHealthPacket::new(self.health.current(), VarInt(self.food), self.saturation)));
	}

	/// The food level (0 to 20, the client default is 20).
	pub fn food(&self) -> i32 {
		self.food
	}

	/// Set the food level (clamped to 0 to 20). The client gets it at the end of the tick.
	pub fn set_food(&mut self, food: i32) {
		let food = food.clamp(0, 20);
		if food != self.food {
			self.food = food;
			self.health.changed |= CHANGED_HEALTH;
		}
	}

	/// The food saturation (0 to the food level, the client default is 5).
	pub fn saturation(&self) -> f32 {
		self.saturation
	}

	pub fn set_saturation(&mut self, saturation: f32) {
		if saturation.is_finite() && saturation != self.saturation {
			self.saturation = saturation.max(0.0);
			self.health.changed |= CHANGED_HEALTH;
		}
	}

	/// The position of the eyes.
	pub fn eye_position(&self) -> Vec3 {
		Vec3::new(self.position.x, self.position.y + 1.62, self.position.z)
	}

	/// The items of the player. A change goes to the client at the end of the tick.
	pub fn inventory(&self) -> &PlayerInventory {
		&self.inventory
	}

	pub fn inventory_mut(&mut self) -> &mut PlayerInventory {
		&mut self.inventory
	}

	/// The menu that the player has open.
	pub fn menu(&self) -> Option<&Menu> {
		self.menu.as_ref()
	}

	/// Change the items of the open menu. The player gets the changes at the end of the tick.
	pub fn menu_mut(&mut self) -> Option<&mut Menu> {
		self.menu.as_mut()
	}

	/// The selected hotbar slot (0 to 8).
	pub fn held_slot(&self) -> u8 {
		self.inventory.held_slot()
	}

	/// Select a hotbar slot (0 to 8) and tell the client. Other values do nothing.
	pub fn set_held_slot(&mut self, slot: u8) {
		if slot < 9 {
			self.inventory.set_held_slot(slot);
			self.connection.send(Packet::SetHeldItem(SetHeldItemPacket::new(VarInt(slot as i32))));
		}
	}

	/// The item in a hand.
	pub fn item_in_hand(&self, hand: Hand) -> Option<&ItemStack> {
		match hand {
			Hand::Main => self.inventory.main_hand(),
			Hand::Off => self.inventory.off_hand(),
		}
	}

	/// The window slot of a hand.
	pub fn hand_slot(&self, hand: Hand) -> usize {
		match hand {
			Hand::Main => slot::hotbar(self.held_slot()),
			Hand::Off => slot::OFF_HAND,
		}
	}

	/// Make the client get a player inventory slot again at the end of the tick, after an action
	/// that the client predicted and that the server did not do.
	pub(crate) fn resync_slot(&mut self, player_slot: usize) {
		let menu_size = self.menu.as_ref().map(Menu::size);
		self.window.forget_player_slot(player_slot, menu_size);
		self.inventory.changed = true;
	}

	/// Send all slots of the open window again at the end of the tick.
	pub(crate) fn resync_window(&mut self) {
		self.window.needs_full = true;
	}

	/// Acknowledge a block change sequence at the end of the tick.
	pub(crate) fn ack_block_change(&mut self, sequence: i32) {
		self.block_ack = Some(self.block_ack.map_or(sequence, |s| s.max(sequence)));
	}

	/// Change the game mode and tell the client.
	pub fn set_game_mode(&mut self, mode: GameMode) {
		if mode == self.game_mode {
			return;
		}
		self.previous_game_mode = Some(self.game_mode);
		self.game_mode = mode;
		self.flying = mode == GameMode::Spectator || (mode == GameMode::Creative && self.flying);
		if self.flying {
			self.fall_distance = 0.0;
		}
		self.info_changes |= INFO_GAME_MODE;
		self.connection.send(Packet::GameEvent(GameEventPacket::new(GameEventType::ChangeGameMode, mode.id() as f32)));
		self.send_abilities();
	}

	/// Set the flight speed relative to normal creative flight. A multiplier of 1 restores the
	/// default. The setting only affects flight in creative and spectator modes.
	///
	/// Returns an error if the multiplier is negative or not finite.
	pub fn set_flight_speed_multiplier(&mut self, multiplier: f32) -> Result<(), &'static str> {
		if !multiplier.is_finite() || multiplier < 0.0 {
			return Err("Flight speed multiplier must be finite and nonnegative");
		}
		self.flight_speed_multiplier = multiplier;
		self.send_abilities();
		Ok(())
	}

	pub(crate) fn send_abilities(&self) {
		let creative = self.game_mode == GameMode::Creative;
		let spectator = self.game_mode == GameMode::Spectator;
		let can_fly = creative || spectator;
		let flags = PlayerAbilityFlags::new(can_fly, spectator || (creative && self.flying), can_fly, creative);
		self.connection.send(PlayerAbilitiesPacket::new(flags, 0.05 * self.flight_speed_multiplier, 0.1));
	}

	/// Show a system message in the chat.
	pub fn send_message(&self, text: impl Into<TextComponent>) {
		self.connection.send(SystemChatMessagePacket::new(text.into(), false));
	}

	/// Show a message above the hotbar (the action bar).
	pub fn send_action_bar(&self, text: impl Into<TextComponent>) {
		self.connection.send(SetActionBarTextPacket::new(text.into()));
	}

	/// Show `reason` to the player and close the connection.
	pub fn kick(&self, reason: impl Into<TextComponent>) {
		self.connection.send(DisconnectPlayPacket::new(reason.into()));
		self.connection.disconnect();
	}

	/// The permission level for commands (0 to 4).
	pub fn permission_level(&self) -> u8 {
		self.permission_level
	}

	/// Set the level and tell the client (the client uses it for the game mode switcher and for
	/// some command checks). `GameContext::set_permission_level` also sends the new commands.
	pub(crate) fn set_permission_level(&mut self, level: u8) {
		self.permission_level = level.min(4);
		self.send_permission_level();
	}

	pub(crate) fn send_permission_level(&self) {
		let status = match self.permission_level {
			0 => EntityStatusEnum::Player24,
			1 => EntityStatusEnum::Player25,
			2 => EntityStatusEnum::Player26,
			3 => EntityStatusEnum::Player27,
			_ => EntityStatusEnum::Player28,
		};
		self.connection.send(Packet::EntityEvent(EntityEventPacket::new(self.entity_id(), status)));
	}
}

/// Where a new player appears. Listeners set it in the `PlayerPreJoin` event.
#[derive(Debug, Clone)]
pub struct PlayerSpawn {
	pub instance: InstanceId,
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	pub permission_level: u8,
	/// The place of the last death (from the saved data). The client gets it in Login.
	pub last_death: Option<DeathLocation>,
}

/// Where a player died: the dimension key of the instance and the block. The client gets it in
/// Login and Respawn, and a recovery compass points to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathLocation {
	pub dimension: DimensionKey,
	pub position: BlockPos,
}

/// The number of movement samples that a player keeps (`Player::movement_samples`): 2 seconds at
/// 20 TPS.
pub const MOVEMENT_SAMPLES: usize = 40;

/// One accepted movement of a player, for validation plugins (speed, flight and reach checks).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementSample {
	/// The server tick of the movement packet.
	pub tick: u64,
	/// The position of the feet after the movement.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
	pub on_ground: bool,
	/// The server moved the player (a teleport, or a listener changed the movement). The
	/// distance from the sample before is not a movement of the client.
	pub teleport: bool,
}

/// All online players.
#[derive(Default)]
pub struct Players {
	map: SlotMap<PlayerId, Player>,
	by_connection: HashMap<ConnectionId, PlayerId>,
}

impl Players {
	pub fn get(&self, id: PlayerId) -> Option<&Player> {
		self.map.get(id)
	}

	pub fn get_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
		self.map.get_mut(id)
	}

	/// Mutable references to two or more different players at the same time. Returns `None` if
	/// a player is not online or if an ID is in the list two times.
	pub fn get_disjoint_mut<const N: usize>(&mut self, ids: [PlayerId; N]) -> Option<[&mut Player; N]> {
		self.map.get_disjoint_mut(ids)
	}

	pub fn by_connection(&self, connection: ConnectionId) -> Option<PlayerId> {
		self.by_connection.get(&connection).copied()
	}

	/// Find an online player by name. Case is ignored.
	pub fn by_name(&self, name: &str) -> Option<&Player> {
		self.map.values().find(|p| p.name.eq_ignore_ascii_case(name))
	}

	pub fn contains(&self, id: PlayerId) -> bool {
		self.map.contains_key(id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
		self.map.iter()
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (PlayerId, &mut Player)> {
		self.map.iter_mut()
	}

	pub fn values(&self) -> impl Iterator<Item = &Player> {
		self.map.values()
	}

	/// Send a system message to all online players.
	pub fn broadcast(&self, text: impl Into<TextComponent>) {
		let text = text.into();
		for player in self.map.values() {
			player.send_message(text.clone());
		}
	}

	/// Send a system message to all players in one instance.
	pub fn broadcast_in(&self, instance: InstanceId, text: impl Into<TextComponent>) {
		let text = text.into();
		for player in self.in_instance(instance) {
			player.send_message(text.clone());
		}
	}

	/// The players in one instance.
	pub fn in_instance(&self, instance: InstanceId) -> impl Iterator<Item = &Player> {
		self.map.values().filter(move |p| p.instance == instance)
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	pub(crate) fn insert_with(&mut self, connection: ConnectionId, f: impl FnOnce(PlayerId) -> Player) -> PlayerId {
		let id = self.map.insert_with_key(f);
		self.by_connection.insert(connection, id);
		id
	}

	pub(crate) fn remove(&mut self, id: PlayerId) -> Option<Player> {
		let player = self.map.remove(id)?;
		self.by_connection.remove(&player.connection.id);
		Some(player)
	}

	pub(crate) fn clear(&mut self) {
		self.map.clear();
		self.by_connection.clear();
	}
}

pub struct KeepAliveState {
	/// The ID that we sent and that the client has not answered yet, and when we sent it.
	pub pending: Option<(i64, Instant)>,
	pub last_sent: Instant,
	pub next_id: i64,
}

impl KeepAliveState {
	fn new() -> Self {
		Self {
			pending: None,
			last_sent: Instant::now(),
			next_id: 1,
		}
	}
}
