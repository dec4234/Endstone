//! The events that the core fires.

use crate::event::{Event, cancellable};
use crate::instance::InstanceId;
use crate::network::login::GameProfile;
use crate::player::gamemode::GameMode;
use crate::player::{Location, Player, PlayerId, Vec3};
use crate::scheduler::TaskId;
use sandstone::protocol::packets::Packet;

/// A player finished login and is not in an instance yet. A listener must select the instance,
/// or the server kicks the player. This is the same as the Minestom
/// `AsyncPlayerConfigurationEvent`.
///
/// All listeners get the event in priority order, so a later listener can change the choice of
/// an earlier listener. The player has no `PlayerId` yet, so player filters do not get it.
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
}

impl PlayerPreJoin {
	pub(crate) fn new(profile: GameProfile, game_mode: GameMode) -> Self {
		Self {
			profile,
			instance: None,
			position: None,
			rotation: None,
			game_mode,
			previous_game_mode: None,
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
/// TODO(plan milestone 3): the default action broadcasts the message. Now nothing happens.
#[derive(Debug, Clone)]
pub struct PlayerChat {
	pub player: PlayerId,
	pub instance: InstanceId,
	pub message: String,
	cancelled: bool,
}

impl PlayerChat {
	pub(crate) fn new(player: PlayerId, instance: InstanceId, message: String) -> Self {
		Self {
			player,
			instance,
			message,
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
