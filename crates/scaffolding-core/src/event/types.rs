//! The events that the core fires.

use crate::entity::{DamageSource, EntityId, EntityRef, ItemLifetime};
use crate::event::{Event, cancellable};
use crate::instance::InstanceId;
use crate::instance::block::BlockPos;
use crate::inventory::ClickType;
use crate::inventory::click::menu_window_slot;
use crate::item::ItemStack;
use crate::network::login::GameProfile;
use crate::player::gamemode::GameMode;
use crate::player::store::SavedPlayer;
use crate::player::{Hand, Location, Player, PlayerId, Vec3};
use crate::scheduler::TaskId;
use crate::text::TextComponent;
use sandstone::protocol::packets::Packet;
use sandstone::protocol::packets::packet_parts::block::BlockFace;

/// A player finished login and is not in an instance yet. A listener must select the instance,
/// or the server kicks the player. This is the same as the Minestom
/// `AsyncPlayerConfigurationEvent`.
///
/// All listeners get the event in priority order, so a later listener can change the choice of
/// an earlier listener. The player has no `PlayerId` yet, so player filters do not get it.
///
/// If the server has a `PlayerStore` with data for the player, the event starts with that data:
/// the instance (if an instance has the saved name), the position, the look direction and the
/// game mode. `saved` holds all of it.
#[derive(Debug)]
pub struct PlayerPreJoin {
	pub profile: GameProfile,
	/// The instance for the player. There is no default.
	pub instance: Option<InstanceId>,
	/// The position of the feet. `None` gives the spawn point of the instance.
	pub position: Option<Vec3>,
	/// The look direction (yaw, pitch). `None` gives the yaw of the spawn point and pitch 0.
	pub rotation: Option<(f32, f32)>,
	pub game_mode: GameMode,
	pub previous_game_mode: Option<GameMode>,
	/// The permission level for commands (0 to 4, like vanilla operator levels). The default is
	/// `ServerConfig::op_permission_level` for the players in `ServerConfig::operators`, else 0.
	pub permission_level: u8,
	/// The data from the player store, or `None` for a new player or a server with no store.
	/// The saved attachments are added to the player after this event.
	pub saved: Option<SavedPlayer>,
}

impl PlayerPreJoin {
	pub(crate) fn new(profile: GameProfile, game_mode: GameMode, permission_level: u8) -> Self {
		Self {
			profile,
			instance: None,
			position: None,
			rotation: None,
			game_mode,
			previous_game_mode: None,
			permission_level,
			saved: None,
		}
	}

	/// Put the player in `instance`, at its spawn point.
	pub fn set_instance(&mut self, instance: InstanceId) {
		self.instance = Some(instance);
	}
}

impl Event for PlayerPreJoin {
	fn instance(&self) -> Option<InstanceId> {
		self.instance
	}
}

/// The player is in its instance and has the chunks.
#[derive(Debug, Clone, Copy)]
pub struct PlayerJoin {
	pub player: PlayerId,
	pub instance: InstanceId,
}

impl Event for PlayerJoin {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// The player left. It is already removed from `ctx.players`, so the event holds it. After this
/// event, the bus removes the listeners with a filter for the player.
pub struct PlayerLeave {
	pub player: Player,
}

impl Event for PlayerLeave {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player.id)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.player.instance())
	}
}

/// The client moved or turned. The player still has the old location while the event runs.
///
/// - Cancel the event to put the player back at `from`.
/// - Change `to` to put the player at another location in the same instance.
/// - If a listener teleports or moves the player, the server does not change the location.
#[derive(Debug, Clone, Copy)]
pub struct PlayerMove {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub from: Location,
	pub to: Location,
	pub on_ground: bool,
	cancelled: bool,
}

impl PlayerMove {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, from: Location, to: Location, on_ground: bool) -> Self {
		Self {
			player,
			instance,
			from,
			to,
			on_ground,
			cancelled: false,
		}
	}

	/// True if the position changed (not only the look direction).
	pub fn position_changed(&self) -> bool {
		self.from.position != self.to.position
	}
}

impl Event for PlayerMove {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerMove);

/// The player sent a chat message (not a command). Signed chat is not supported, so the
/// signature is not kept.
///
/// If no listener cancels the event, the server sends `display` to each player in `recipients`.
#[derive(Debug, Clone)]
pub struct PlayerChat {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub message: String,
	/// The players that get the message. The default is all online players.
	pub recipients: Vec<PlayerId>,
	/// The text that the recipients see. `None` gives the vanilla format, `<name> message`, with
	/// the final value of `message`.
	pub display: Option<TextComponent>,
	cancelled: bool,
}

impl PlayerChat {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, message: String, recipients: Vec<PlayerId>) -> Self {
		Self {
			player,
			instance,
			message,
			recipients,
			display: None,
			cancelled: false,
		}
	}
}

impl Event for PlayerChat {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerChat);

/// The player sent a command, before the server reads it. Cancel the event to stop the command,
/// or change `command` to run another command.
#[derive(Debug, Clone)]
pub struct PlayerCommand {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The command body, excluding the leading command delimiter.
	pub command: String,
	cancelled: bool,
}

impl PlayerCommand {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, command: String) -> Self {
		Self {
			player,
			instance,
			command,
			cancelled: false,
		}
	}
}

impl Event for PlayerCommand {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerCommand);

/// A raw PLAY packet from a client, before the server handles it. Cancel the event to stop the
/// server from handling the packet. This is for advanced use: use the typed events when they
/// exist.
#[derive(Debug)]
pub struct PacketIn {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub packet: Packet,
	cancelled: bool,
}

impl PacketIn {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, packet: Packet) -> Self {
		Self {
			player,
			instance,
			packet,
			cancelled: false,
		}
	}
}

impl Event for PacketIn {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PacketIn);

/// Fired one time for each instance in each tick, after `ServerTick`.
#[derive(Debug, Clone, Copy)]
pub struct InstanceTick {
	pub instance: InstanceId,
	pub tick: u64,
}

impl Event for InstanceTick {
	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// Fired one time in each tick, after the scheduled tasks.
#[derive(Debug, Clone, Copy)]
pub struct ServerTick {
	pub tick: u64,
}

impl Event for ServerTick {}

/// The result of a future from `Scheduler::spawn_async`. Listen for `AsyncComplete<T>` with the
/// output type of the future.
#[derive(Debug)]
pub struct AsyncComplete<T> {
	pub task: TaskId,
	pub output: T,
}

impl<T: Send + 'static> Event for AsyncComplete<T> {}

/// A player broke a block. In creative mode this is at the start of the dig. In survival mode it
/// is when the client says that the dig is done.
///
/// Cancel the event to keep the block. The server sends the block to the client again, so the
/// client does not show a hole.
#[derive(Debug, Clone, Copy)]
pub struct BlockBreak {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub position: BlockPos,
	/// The state of the block.
	pub block: i32,
	cancelled: bool,
}

impl BlockBreak {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, position: BlockPos, block: i32) -> Self {
		Self {
			player,
			instance,
			position,
			block,
			cancelled: false,
		}
	}
}

impl Event for BlockBreak {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(BlockBreak);

/// A player places a block. The event comes after the placement rule of the block.
///
/// Change `block` to place another state. Cancel the event to place nothing. The server sends
/// the old blocks to the client again, so the client does not show a block that is not there.
///
/// A block with more than one part (a door, a bed, a tall flower) fires one event. `block` is
/// the part at `position`, and `other_parts` has the other parts.
#[derive(Debug, Clone)]
pub struct BlockPlace {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The position of the new block.
	pub position: BlockPos,
	/// The block that the player clicked.
	pub against: BlockPos,
	/// The face of `against` that the player clicked.
	pub face: BlockFace,
	/// The position of the crosshair on the face, from 0 to 1 on each axis.
	pub cursor: Vec3,
	pub hand: Hand,
	/// The item in the hand. In survival and adventure mode, one item is removed after the
	/// event if no listener cancelled it.
	pub item: ItemStack,
	/// The state to place.
	pub block: i32,
	/// The other blocks that the placement rule places with `block`, for example the upper half
	/// of a door. The server checked that each position had air, water or lava.
	pub other_parts: Vec<(BlockPos, i32)>,
	cancelled: bool,
}

impl BlockPlace {
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new(
		player: PlayerId,
		instance: InstanceId,
		position: BlockPos,
		against: BlockPos,
		face: BlockFace,
		cursor: Vec3,
		hand: Hand,
		item: ItemStack,
		block: i32,
		other_parts: Vec<(BlockPos, i32)>,
	) -> Self {
		Self {
			player,
			instance,
			position,
			against,
			face,
			cursor,
			hand,
			item,
			block,
			other_parts,
			cancelled: false,
		}
	}
}

impl Event for BlockPlace {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(BlockPlace);

/// A player right-clicked a block. The event comes first, before the block uses the click
/// (`BlockUse`) and before the player places the item in the hand (`BlockPlace`).
///
/// Cancel the event when a plugin uses the click (for example a bed that sets the respawn
/// point). Then the block does not use it, the player does not place the item, and the server
/// sends the block and the item to the client again.
#[derive(Debug, Clone)]
pub struct PlayerInteractBlock {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub position: BlockPos,
	/// The face that the player clicked.
	pub face: BlockFace,
	/// The position of the crosshair on the face, from 0 to 1 on each axis.
	pub cursor: Vec3,
	pub hand: Hand,
	/// The state of the block.
	pub block: i32,
	/// The item in the hand, if any.
	pub item: Option<ItemStack>,
	cancelled: bool,
}

impl PlayerInteractBlock {
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new(player: PlayerId, instance: InstanceId, position: BlockPos, face: BlockFace, cursor: Vec3, hand: Hand, block: i32, item: Option<ItemStack>) -> Self {
		Self {
			player,
			instance,
			position,
			face,
			cursor,
			hand,
			block,
			item,
			cancelled: false,
		}
	}
}

impl Event for PlayerInteractBlock {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerInteractBlock);

/// A player uses (right clicks) a block that has a placement rule with `block_use`, for example
/// a door, a trapdoor or a fence gate. The event comes after the rule.
///
/// Change `new_block` to set another state. Cancel the event to keep the block. The server sends
/// the block to the client again, because the client can show the change before the server.
/// The player does not place the item in the hand, also when the event is cancelled.
#[derive(Debug, Clone, Copy)]
pub struct BlockUse {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub position: BlockPos,
	/// The face that the player clicked.
	pub face: BlockFace,
	/// The position of the crosshair on the face, from 0 to 1 on each axis.
	pub cursor: Vec3,
	pub hand: Hand,
	/// The state before the use.
	pub block: i32,
	/// The state after the use.
	pub new_block: i32,
	cancelled: bool,
}

impl BlockUse {
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn new(player: PlayerId, instance: InstanceId, position: BlockPos, face: BlockFace, cursor: Vec3, hand: Hand, block: i32, new_block: i32) -> Self {
		Self {
			player,
			instance,
			position,
			face,
			cursor,
			hand,
			block,
			new_block,
			cancelled: false,
		}
	}
}

impl Event for BlockUse {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(BlockUse);

/// An instance starts a full save (`ctx.save_instance`, `ctx.save_all`, an autosave or the
/// shutdown). The chunks are copied after this event, so a listener can still change blocks.
/// Save plugin data of the instance here. The save of chunks at unload does not fire this event.
#[derive(Debug, Clone, Copy)]
pub struct InstanceSave {
	pub instance: InstanceId,
}

impl Event for InstanceSave {
	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// The chunks of a full save are on disk (or failed). `chunks` is the number of chunks in the
/// save, and `failed` is the number that did not save. They keep their save flag, so the next
/// save tries again.
#[derive(Debug, Clone, Copy)]
pub struct InstanceSaved {
	pub instance: InstanceId,
	pub chunks: usize,
	pub failed: usize,
}

impl Event for InstanceSaved {
	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// The game loop spawned an entity that a generator made with a chunk (see
/// `instance::chunk::GeneratedEntity`), for example an end crystal or a mob of a structure. The
/// entity is a plain `Entity` of its type, with no behavior. A listener can give it a behavior,
/// change it or remove it.
#[derive(Debug, Clone)]
pub struct GeneratedEntitySpawn {
	pub entity: EntityId,
	pub instance: InstanceId,
	/// The chunk that the generator made the entity with.
	pub chunk: crate::instance::chunk::ChunkPos,
	/// The other data of the generated entity (see `GeneratedEntity::data`).
	pub data: sandstone::protocol_types::datatypes::nbt::NbtCompound,
}

impl Event for GeneratedEntitySpawn {
	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player or an entity came into the view of a player: the client got its spawn packets at the
/// end of the tick.
#[derive(Debug, Clone, Copy)]
pub struct EntityEnterView {
	pub viewer: PlayerId,
	pub target: EntityRef,
	pub instance: InstanceId,
}

impl Event for EntityEnterView {
	fn player(&self) -> Option<PlayerId> {
		Some(self.viewer)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player or an entity went out of the view of a player (it moved away, it was removed, it
/// left or it was hidden). The client removed it at the end of the tick. The player filter
/// gets the viewer.
#[derive(Debug, Clone, Copy)]
pub struct EntityLeaveView {
	pub viewer: PlayerId,
	pub target: EntityRef,
	pub instance: InstanceId,
}

impl Event for EntityLeaveView {
	fn player(&self) -> Option<PlayerId> {
		Some(self.viewer)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// The physics step moved an entity (see `Entity::with_physics`). Entities with no physics and
/// players do not fire it (players fire `PlayerMove`). A listener can move the entity again.
#[derive(Debug, Clone, Copy)]
pub struct EntityMove {
	pub entity: EntityId,
	pub instance: InstanceId,
	pub from: Vec3,
	pub to: Vec3,
}

impl Event for EntityMove {
	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// Why the target of a mob changes (see `MobTargetChange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetReason {
	/// The mob took damage from the target (`HurtByTarget`).
	HurtBy,
	/// A mob of the same type near the mob took damage from the target (`HurtByTarget` with
	/// `alert_others`).
	Alerted,
	/// The target is the nearest one (`NearestAttackableTarget`).
	Closest,
	/// The target goal stopped: the target went too far, or the mob did not see it for a long
	/// time.
	Forgotten,
	/// The target died, left the game, or went to another instance.
	TargetLost,
	/// A goal of a plugin (`Ai::set_target`).
	Custom,
}

/// The target of a mob with AI changes. Target goals and `Ai::set_target` fire it before the
/// change. A listener can change `target`, or cancel the event so that the mob keeps
/// `previous`. A `TargetReason::TargetLost` change cannot be cancelled: the target is gone.
///
/// The mob is in its AI tick: `Entity::ai_mut` of the mob gives `None` in the listeners.
#[derive(Debug, Clone)]
pub struct MobTargetChange {
	pub entity: EntityId,
	pub instance: InstanceId,
	/// The target before the change.
	pub previous: Option<EntityRef>,
	/// The new target. `None`: the mob has no target.
	pub target: Option<EntityRef>,
	pub reason: TargetReason,
	cancelled: bool,
}

impl MobTargetChange {
	pub fn new(entity: EntityId, instance: InstanceId, previous: Option<EntityRef>, target: Option<EntityRef>, reason: TargetReason) -> Self {
		Self {
			entity,
			instance,
			previous,
			target,
			reason,
			cancelled: false,
		}
	}
}

impl Event for MobTargetChange {
	fn player(&self) -> Option<PlayerId> {
		self.target.and_then(player_of)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(MobTargetChange);

/// A player or an entity with physics touched the ground after a fall. The core does no fall
/// damage: a plugin uses `fall_distance` for it.
///
/// For an entity, the physics step fires it. For a player, the movement packets fire it (the
/// client moves the player). A flying player has no fall distance.
#[derive(Debug, Clone, Copy)]
pub struct EntityLand {
	pub target: EntityRef,
	pub instance: InstanceId,
	/// The distance of the fall, in blocks.
	pub fall_distance: f64,
}

impl Event for EntityLand {
	fn player(&self) -> Option<PlayerId> {
		match self.target {
			EntityRef::Player(id) => Some(id),
			EntityRef::Entity(_) => None,
		}
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

fn player_of(target: EntityRef) -> Option<PlayerId> {
	match target {
		EntityRef::Player(id) => Some(id),
		EntityRef::Entity(_) => None,
	}
}

/// A player or a living entity takes damage (`GameContext::damage`). Listeners can change the
/// amount and the source. If a listener cancels the event, or the amount is not more than 0, the
/// target takes no damage.
///
/// The core fires it for all damage, also for players in creative mode with a type that
/// bypasses invulnerability. It does not fire it for a dead target or for a player in creative or
/// spectator mode (with other types).
#[derive(Debug, Clone)]
pub struct EntityDamage {
	pub target: EntityRef,
	pub instance: InstanceId,
	pub source: DamageSource,
	/// The damage, before the absorption.
	pub amount: f32,
	cancelled: bool,
}

impl EntityDamage {
	pub(crate) fn new(target: EntityRef, instance: InstanceId, source: DamageSource, amount: f32) -> Self {
		Self {
			target,
			instance,
			source,
			amount,
			cancelled: false,
		}
	}
}

impl Event for EntityDamage {
	fn player(&self) -> Option<PlayerId> {
		player_of(self.target)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(EntityDamage);

/// The health of a player or a living entity is 0 after damage, or `GameContext::kill` killed
/// it.
///
/// If a listener cancels the event, the target stays alive (for example a totem of undying). The
/// listener sets the health; if it is still 0, the health becomes 1.
///
/// If no listener cancels it, the target is dead (`Health::is_dead`): the viewers see the death
/// animation, and the server removes a dead entity `damage::DEATH_DURATION` ticks later. A dead
/// player gets the death screen (Combat Death) with `message`, and stays dead until it respawns
/// (`PlayerRespawn`, `GameContext::respawn`).
///
/// The core does not send the message to the chat and does not drop the items. The
/// `DeathPlugin` of `scaffolding-vanilla` does that.
#[derive(Debug, Clone)]
pub struct EntityDeath {
	pub target: EntityRef,
	pub instance: InstanceId,
	/// The source of the last damage.
	pub source: DamageSource,
	/// The death message (`GameContext::death_message`). A dead player sees it on the death
	/// screen. A listener can change it. `None` shows the death screen with no message.
	pub message: Option<TextComponent>,
	cancelled: bool,
}

impl EntityDeath {
	pub(crate) fn new(target: EntityRef, instance: InstanceId, source: DamageSource, message: Option<TextComponent>) -> Self {
		Self {
			target,
			instance,
			source,
			message,
			cancelled: false,
		}
	}
}

impl Event for EntityDeath {
	fn player(&self) -> Option<PlayerId> {
		player_of(self.target)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(EntityDeath);

/// A dead player respawns: the client pressed the respawn button (or the instance has instant
/// respawn), or a plugin called `GameContext::respawn`.
///
/// The listeners select where the player appears. The default is the spawn point of the
/// instance where the player died. After the event, the player has full health, full food and
/// no fall distance, and the client makes a new player (Respawn). The items stay: a plugin
/// changes them in `EntityDeath` (for example `DeathPlugin` of `scaffolding-vanilla`).
#[derive(Debug, Clone)]
pub struct PlayerRespawn {
	pub player: PlayerId,
	/// The instance where the player died.
	pub instance: InstanceId,
	/// The instance where the player appears. If it does not exist, the player appears in
	/// `instance`.
	pub respawn_instance: InstanceId,
	/// The position of the feet.
	pub position: Vec3,
	pub yaw: f32,
	pub pitch: f32,
}

impl Event for PlayerRespawn {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player right-clicked a player or an entity. If no listener cancels the event, the
/// `EntityBehavior::interact` of the entity runs.
#[derive(Debug, Clone)]
pub struct PlayerInteractEntity {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub target: EntityRef,
	pub hand: Hand,
	/// The point that the player clicked, relative to the position of the target.
	pub offset: Vec3,
	/// The sneak key was down.
	pub sneaking: bool,
	cancelled: bool,
}

impl PlayerInteractEntity {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, target: EntityRef, hand: Hand, offset: Vec3, sneaking: bool) -> Self {
		Self {
			player,
			instance,
			target,
			hand,
			offset,
			sneaking,
			cancelled: false,
		}
	}
}

impl Event for PlayerInteractEntity {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerInteractEntity);

/// A player left-clicked (attacked) a player or an entity. The core does no damage. If no
/// listener cancels the event, the `EntityBehavior::attack` of the entity runs.
#[derive(Debug, Clone)]
pub struct PlayerAttackEntity {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub target: EntityRef,
	cancelled: bool,
}

impl PlayerAttackEntity {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, target: EntityRef) -> Self {
		Self {
			player,
			instance,
			target,
			cancelled: false,
		}
	}
}

impl Event for PlayerAttackEntity {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerAttackEntity);

/// A player swung an arm (the client sent Punch). If no listener cancels the event, the other
/// players see the swing.
#[derive(Debug, Clone, Copy)]
pub struct PlayerSwing {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub hand: Hand,
	cancelled: bool,
}

impl PlayerSwing {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, hand: Hand) -> Self {
		Self {
			player,
			instance,
			hand,
			cancelled: false,
		}
	}
}

impl Event for PlayerSwing {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerSwing);

/// A player pressed or released the sneak key. The metadata (flag and pose) already changed.
#[derive(Debug, Clone, Copy)]
pub struct PlayerToggleSneak {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub sneaking: bool,
}

impl Event for PlayerToggleSneak {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player started or stopped sprinting. The metadata flag already changed.
#[derive(Debug, Clone, Copy)]
pub struct PlayerToggleSprint {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub sprinting: bool,
}

impl Event for PlayerToggleSprint {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player clicked in an inventory window: the player inventory or a menu. The event comes
/// before the server does the click. A cancelled click changes nothing, and the client gets all
/// slots of the window again.
///
/// The slot numbers are the slots of the window: in a menu, the menu slots come first and the
/// player main and hotbar slots follow (see `menu_slot` and `player_slot`).
#[derive(Debug, Clone)]
pub struct InventoryClick {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The number of menu slots at the top of the window, or `None` in the player inventory.
	pub menu_size: Option<usize>,
	/// The clicked window slot. `None` for a click outside the window and for a drag.
	pub slot: Option<usize>,
	pub click: ClickType,
	/// The item in the slot before the click.
	pub item: Option<ItemStack>,
	/// The item on the cursor before the click.
	pub cursor: Option<ItemStack>,
	cancelled: bool,
}

impl InventoryClick {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, menu_size: Option<usize>, slot: Option<usize>, click: ClickType, item: Option<ItemStack>, cursor: Option<ItemStack>) -> Self {
		Self {
			player,
			instance,
			menu_size,
			slot,
			click,
			item,
			cursor,
			cancelled: false,
		}
	}

	/// The menu slot of the click, if the click is on a menu slot.
	pub fn menu_slot(&self) -> Option<usize> {
		self.slot.filter(|s| self.menu_size.is_some_and(|size| *s < size))
	}

	/// The player inventory slot (see `inventory::slot`) of the click, if the click is on a slot
	/// of the player inventory.
	pub fn player_slot(&self) -> Option<usize> {
		let slot = self.slot?;
		match self.menu_size {
			None => Some(slot),
			Some(size) => (crate::inventory::slot::MAIN.start..crate::inventory::slot::HOTBAR.end).find(|p| menu_window_slot(size, *p) == Some(slot)),
		}
	}
}

impl Event for InventoryClick {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(InventoryClick);

/// A player used the item in a hand (a right click) on the air, or on a block or entity that did
/// not use the click. A right click that places a block fires `BlockPlace`, not this event.
///
/// The core does nothing after this event. A cancelled event sends the hand slot to the client
/// again, in case the client changed it.
#[derive(Debug, Clone)]
pub struct ItemUse {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub hand: Hand,
	pub item: ItemStack,
	cancelled: bool,
}

impl ItemUse {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, hand: Hand, item: ItemStack) -> Self {
		Self {
			player,
			instance,
			hand,
			item,
			cancelled: false,
		}
	}
}

impl Event for ItemUse {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(ItemUse);

/// A player released the use key while it used an item (`GameContext::start_using_item`), for
/// example to shoot a bow before the end of a meal. The item use stops after the event.
///
/// The core does not fire it when a plugin stops the use (`GameContext::stop_using_item`), or
/// when the use stops because the player changed the held item or died.
#[derive(Debug, Clone)]
pub struct PlayerReleaseItem {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub hand: Hand,
	/// The item in the hand now (`None` if the hand is empty).
	pub item: Option<ItemStack>,
	/// The number of ticks from the start of the use.
	pub ticks_used: u64,
}

impl Event for PlayerReleaseItem {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A player pressed the swap-hands key (F by default) outside a window. The swap-hands key in
/// a window is an `InventoryClick` with `ClickType::OffHandSwap`.
///
/// If no listener cancels the event, `main_hand` goes into the held slot and `off_hand` goes
/// into the off hand. A listener can change them. The swap stops an item use
/// (`GameContext::start_using_item`). A cancelled swap changes nothing and sends the two slots
/// to the client again.
///
/// The core does not fire it for players in spectator mode.
#[derive(Debug, Clone)]
pub struct PlayerSwapHands {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The item that goes into the held slot: the off hand item before the swap.
	pub main_hand: Option<ItemStack>,
	/// The item that goes into the off hand: the held item before the swap.
	pub off_hand: Option<ItemStack>,
	cancelled: bool,
}

impl PlayerSwapHands {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, main_hand: Option<ItemStack>, off_hand: Option<ItemStack>) -> Self {
		Self {
			player,
			instance,
			main_hand,
			off_hand,
			cancelled: false,
		}
	}
}

impl Event for PlayerSwapHands {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerSwapHands);

/// A player drops items: the drop key, a click outside a window, a drop click in a window, or
/// items that have no room in the inventory when a window closes. The items are already out of
/// the inventory in the event.
///
/// After the event, the core throws an item entity with `item` from the eyes of the player, as
/// vanilla does (see `GameContext::drop_item`). A cancelled drop makes no item entity and gives
/// the items back.
#[derive(Debug, Clone)]
pub struct PlayerDropItem {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The items of the item entity. A listener can change them.
	pub item: ItemStack,
	/// The lifetime of the item entity. It starts as `Instance::item_lifetime`.
	pub lifetime: ItemLifetime,
	/// The ticks before a player can pick up the item. It starts as
	/// `entity::item::PLAYER_DROP_PICKUP_DELAY` (40, the same as vanilla).
	pub pickup_delay: u32,
	cancelled: bool,
}

impl PlayerDropItem {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, item: ItemStack, lifetime: ItemLifetime) -> Self {
		Self {
			player,
			instance,
			item,
			lifetime,
			pickup_delay: crate::entity::item::PLAYER_DROP_PICKUP_DELAY,
			cancelled: false,
		}
	}
}

impl Event for PlayerDropItem {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerDropItem);

/// A player touches an item entity that it can pick up. The inventory has room for `item`.
///
/// If no listener cancels the event, `item` goes into the inventory and leaves the item entity.
/// The item entity despawns when it has no items left. The core reads only the cancel: to
/// give other items, cancel the event and change the inventory and the item entity.
///
/// Players in spectator mode and dead players do not pick up items.
#[derive(Debug, Clone)]
pub struct PlayerPickupItem {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The item entity.
	pub entity: EntityId,
	/// The items that the player gets: all items of the entity, or the part that has room in
	/// the inventory.
	pub item: ItemStack,
	/// The number of items that stay on the ground after the pickup.
	pub remaining: i32,
	cancelled: bool,
}

impl PlayerPickupItem {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, entity: EntityId, item: ItemStack, remaining: i32) -> Self {
		Self {
			player,
			instance,
			entity,
			item,
			remaining,
			cancelled: false,
		}
	}
}

impl Event for PlayerPickupItem {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerPickupItem);

/// A player used the pick block key (the middle mouse button) on a block. The block is loaded
/// and in the reach of the player. Players in spectator mode and dead players do not pick
/// blocks.
///
/// The core does nothing more. The `BlocksPlugin` of `scaffolding-vanilla` selects the item of
/// the block, and in creative mode gives it. Cancel the event to stop the listeners that come
/// after.
#[derive(Debug, Clone)]
pub struct PlayerPickBlock {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub position: BlockPos,
	/// The state of the block.
	pub block: i32,
	/// True if the player held the control key: vanilla then copies the data of the block entity
	/// into the item (creative mode only).
	pub include_data: bool,
	cancelled: bool,
}

impl PlayerPickBlock {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, position: BlockPos, block: i32, include_data: bool) -> Self {
		Self {
			player,
			instance,
			position,
			block,
			include_data,
			cancelled: false,
		}
	}
}

impl Event for PlayerPickBlock {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(PlayerPickBlock);

/// The answer of a client to `Player::request_cookie`. `payload` is `None` if the client has no
/// cookie with this key. The client can change its cookies, so do not trust the data unless it
/// is signed.
#[derive(Debug, Clone)]
pub struct CookieReceived {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The key, for example `mygame:ticket`.
	pub key: String,
	pub payload: Option<Vec<u8>>,
}

impl Event for CookieReceived {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}
}

/// A client sent a `minecraft:custom` click: a click on a text component with a custom click
/// event, or on a dialog button with a custom action. The `on_click` buttons of
/// `GameContext::show_dialog` send one too; their handler runs after this event, if no listener
/// cancels it.
#[derive(Debug, Clone)]
pub struct CustomClick {
	pub player: PlayerId,
	pub instance: InstanceId,
	/// The ID of the click action, for example `mygame:vote`.
	pub id: String,
	/// The data of the click. For a dialog button, the values of the inputs.
	pub payload: sandstone::protocol_types::datatypes::nbt::NbtCompound,
	cancelled: bool,
}

impl CustomClick {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, id: String, payload: sandstone::protocol_types::datatypes::nbt::NbtCompound) -> Self {
		Self {
			player,
			instance,
			id,
			payload,
			cancelled: false,
		}
	}
}

impl Event for CustomClick {
	fn player(&self) -> Option<PlayerId> {
		Some(self.player)
	}

	fn instance(&self) -> Option<InstanceId> {
		Some(self.instance)
	}

	fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
cancellable!(CustomClick);
