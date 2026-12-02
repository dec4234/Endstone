//! Helpers for the tests of plugins (the `testing` feature): a game context with no network,
//! test players that record the packets they get, and one game tick.
//!
//! ```ignore
//! let mut ctx = testing::context();
//! let instance = ctx.instances.add(my_instance());
//! let (player, mut client) = testing::add_player(&mut ctx, "Steve", instance, Vec3::new(0.5, 64.0, 0.5), GameMode::Survival);
//! MyPlugin::default().on_enable(&mut ctx);
//! testing::tick(&mut ctx);
//! assert!(client.packets().iter().any(|p| matches!(p, Packet::SetHealth(_))));
//! ```

use crate::config::ServerConfig;
use crate::game::{GameContext, join};
use crate::instance::InstanceId;
use crate::network::login::GameProfile;
use crate::network::{ConnectionHandle, ConnectionId, Outbound};
use crate::player::gamemode::GameMode;
use crate::player::{PlayerId, PlayerSpawn, Vec3};
use sandstone::protocol::packets::Packet;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

/// The packets that a test player got.
pub struct TestClient {
	rx: mpsc::UnboundedReceiver<Outbound>,
	disconnected: bool,
}

impl TestClient {
	/// The packets since the last call.
	pub fn packets(&mut self) -> Vec<Packet> {
		let mut packets = Vec::new();
		while let Ok(o) = self.rx.try_recv() {
			match o {
				Outbound::Disconnect => self.disconnected = true,
				other => packets.extend(other.into_packet()),
			}
		}
		packets
	}

	/// True after the server closed the connection (for example a kick).
	pub fn is_disconnected(&mut self) -> bool {
		let _ = self.packets();
		self.disconnected
	}
}

/// A game context with the default configuration and no instances.
pub fn context() -> GameContext {
	GameContext::new(ServerConfig::default())
}

/// Add a player to an instance that exists, like a join with no `PlayerPreJoin` and no
/// `PlayerJoin` event.
pub fn add_player(ctx: &mut GameContext, name: &str, instance: InstanceId, position: Vec3, game_mode: GameMode) -> (PlayerId, TestClient) {
	static NEXT: AtomicU64 = AtomicU64::new(1_000_000);
	assert!(ctx.instances.contains(instance), "the instance must exist");
	let n = NEXT.fetch_add(1, Ordering::Relaxed);
	let (tx, rx) = mpsc::unbounded_channel();
	let profile = GameProfile {
		name: name.to_string(),
		uuid: uuid::Uuid::from_u128(n as u128),
		properties: vec![],
	};
	let spawn = PlayerSpawn {
		instance,
		position,
		yaw: 0.0,
		pitch: 0.0,
		game_mode,
		previous_game_mode: None,
		permission_level: 0,
		last_death: None,
	};
	let player = join::place_new_player(ctx, ConnectionHandle::new(ConnectionId(n), tx), profile, spawn).expect("the login packets serialize");
	(
		player,
		TestClient {
			rx,
			disconnected: false,
		},
	)
}

/// Run one game tick (no keep-alive): `ctx.tick` goes up by 1, then the scheduler, the tick
/// events, the entities, the command queue and the sync pass.
pub fn tick(ctx: &mut GameContext) {
	ctx.tick += 1;
	ctx.run_tick();
}

/// Handle a PLAY packet from a player, like the game loop does, then apply the queued commands.
pub fn receive(ctx: &mut GameContext, player: PlayerId, packet: Packet) {
	ctx.handle_packet(player, packet);
	ctx.apply_commands();
}

/// Confirm the last teleport of a player (the server ignores movement packets until the client
/// confirms it). A new test player has one teleport to confirm.
pub fn confirm_teleport(ctx: &mut GameContext, player: PlayerId) {
	use sandstone::protocol::packets::ConfirmTeleportPacket;
	use sandstone::protocol_types::datatypes::var_types::VarInt;
	if let Some(id) = ctx.players.get(player).and_then(|p| p.pending_teleport) {
		receive(ctx, player, Packet::ConfirmTeleport(ConfirmTeleportPacket::new(VarInt(id), 0.0, 0.0, 0.0, 0.0, 0.0)));
	}
}
