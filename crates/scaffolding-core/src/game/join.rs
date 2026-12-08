//! Put a player who finished login into an instance, and move players between instances.
//!
//! The join order is the same as vanilla `PlayerList.placeNewPlayer`: Login (play), the spawn
//! point, the position, then the chunks.

use crate::config::ServerConfig;
use crate::game::GameContext;
use crate::instance::{ChunkView, Instance, InstanceId};
use crate::network::ConnectionHandle;
use crate::network::login::GameProfile;
use crate::player::gamemode::GameMode;
use crate::player::{Player, PlayerId, PlayerSpawn, Vec3};
use log::warn;
use sandstone::protocol::game::player::RespawnKeptData;
use sandstone::protocol::packets::packet_parts::GameEventType;
use sandstone::protocol::packets::{GameEventPacket, LoginInfoPacket, Packet, RespawnPacket, SetDefaultSpawnPositionPacket, SetEntityMetadataPacket, UnloadChunkPacket};
use sandstone::protocol::serialization::serializer_error::SerializingErr;
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::game_types::Position;
use sandstone::protocol_types::datatypes::internal_types::Identifier;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// Make the player, add it to `ctx.players` and send all join packets.
pub(crate) fn place_new_player(ctx: &mut GameContext, handle: ConnectionHandle, profile: GameProfile, spawn: PlayerSpawn) -> Result<PlayerId, SerializingErr> {
	let entity_id = ctx.allocate_network_id();
	let instance = ctx.instances.get(spawn.instance).expect("the caller checks the instance");
	let mut player = Player::new(PlayerId::default(), handle.clone(), entity_id, profile, &spawn);

	send_login(ctx, &player, instance)?;
	player.send_abilities();
	send_spawn_point(&player, instance)?;
	let (position, yaw, pitch) = (player.position, player.yaw, player.pitch);
	player.teleport(position, yaw, pitch);
	let instance = ctx.instances.get_mut(spawn.instance).expect("the caller checks the instance");
	send_view(&ctx.config, &mut player, instance, true);

	let id = ctx.players.insert_with(handle.id, |id| {
		player.id = id;
		player
	});
	ctx.send_player_info_join(id);
	ctx.send_ui_join(id);
	// The requirements of the commands can read the player, so send them after the insert.
	ctx.players.get(id).expect("just added").send_permission_level();
	ctx.update_commands(id);
	Ok(id)
}

fn send_login(ctx: &GameContext, player: &Player, instance: &Instance) -> Result<(), SerializingErr> {
	let config = &ctx.config;
	let dimension_names = ctx.instances.dimension_keys().into_iter().map(|k| k.identifier()).collect::<Result<Vec<_>, _>>()?;
	let death = death_location(player)?;
	player.connection.send(LoginInfoPacket::new(
		player.entity_id(),
		false,
		PrefixedArray::new(dimension_names),
		config.max_players.into(),
		config.view_distance.into(),
		config.simulation_distance.into(),
		false,
		true,
		false,
		VarInt(instance.dimension_type.registry_id()),
		instance.dimension_key.identifier()?,
		0,
		player.game_mode.to_protocol(),
		GameMode::previous_to_protocol(player.previous_game_mode),
		false,
		instance.flat,
		death.is_some(),
		death.as_ref().map(|d| d.0.clone()),
		death.map(|d| d.1),
		VarInt(0),
		VarInt(instance.dimension_type.sea_level),
		ctx.login.authenticator().is_some_and(|a| a.enforces_secure_chat()),
		false,
	));
	Ok(())
}

/// The last death location of a player for Login and Respawn (the recovery compass).
fn death_location(player: &Player) -> Result<Option<(Identifier, Position)>, SerializingErr> {
	let Some(death) = player.last_death_location() else { return Ok(None) };
	let p = death.position;
	Ok(Some((death.dimension.identifier()?, Position::new(p.x as i64, p.y as i64, p.z as i64))))
}

/// `keep_metadata`: the client keeps the metadata of the old player. A respawn after a death
/// does not keep it (like vanilla), so the client does not copy the health of 0.
fn send_respawn(player: &Player, instance: &Instance, keep_metadata: bool) -> Result<(), SerializingErr> {
	let death = death_location(player)?;
	player.connection.send(RespawnPacket::new(
		VarInt(instance.dimension_type.registry_id()),
		instance.dimension_key.identifier()?,
		0,
		player.game_mode.to_protocol(),
		GameMode::previous_to_protocol(player.previous_game_mode),
		false,
		instance.flat,
		death.is_some(),
		death.as_ref().map(|d| d.0.clone()),
		death.map(|d| d.1),
		VarInt(0),
		VarInt(instance.dimension_type.sea_level),
		// The player is the same entity, so the client keeps the attributes (the max health).
		RespawnKeptData {
			keep_attributes: true,
			keep_metadata,
		},
	));
	Ok(())
}

/// The spawn point of the instance (vanilla sends it after Login so the compass points to it).
fn send_spawn_point(player: &Player, instance: &Instance) -> Result<(), SerializingErr> {
	let spawn = instance.spawn;
	player.connection.send(Packet::SetDefaultSpawnPosition(SetDefaultSpawnPositionPacket::new(
		instance.dimension_key.identifier()?,
		Position::new(spawn.x as i64, spawn.y as i64, spawn.z as i64),
		spawn.yaw,
		0.0,
	)));
	Ok(())
}

/// Set the view around the player and send the ready spawn chunks now, in one batch
/// (`ChunkSendConfig::spawn_radius`). The other chunks go out in the next ticks, at the send speed
/// of the client.
///
/// Set `after_respawn` after Login (play) and Respawn. Then the client gets the "start waiting for
/// level chunks" event, and it shows the world when the chunk at its position arrives.
fn send_view(config: &ServerConfig, player: &mut Player, instance: &mut Instance, after_respawn: bool) {
	if after_respawn {
		player.connection.send(Packet::GameEvent(GameEventPacket::new(GameEventType::StartWaitingForLevelChunks, 0.0)));
	}
	let view = ChunkView::around(player.position, config.view_distance);
	player.chunks.set_view(&player.connection, view);
	player
		.chunks
		.send_spawn_area(&player.connection, instance, config.chunks.spawn_radius.max(0), !config.chunks.use_workers());
}

/// Send Respawn, then the position, the chunks and the inventory again. The player must be in
/// `instance` already. See `send_respawn` for `keep_metadata`.
fn respawn(config: &ServerConfig, player: &mut Player, instance: &mut Instance, position: Vec3, yaw: f32, pitch: f32, keep_metadata: bool) -> Result<(), SerializingErr> {
	send_respawn(player, instance, keep_metadata)?;
	player.send_abilities();
	// The client makes a new level with no rain.
	player.client_weather = (false, 0.0, 0.0);
	// The client makes a new level clock.
	player.client_time = None;
	if !keep_metadata && let Some(metadata) = player.tracked.metadata.full() {
		// The client made the player with the default metadata, so send all values again.
		player.connection.send(Packet::SetEntityMetadata(SetEntityMetadataPacket::new(VarInt(player.entity_id()), metadata)));
	}
	// The client makes a new player with an empty inventory and permission level 0, and it can
	// remove all chunks and entities (a new level), like vanilla.
	player.chunks.reset();
	player.resync_window();
	// The client makes a new player with full food. It keeps the attributes and the metadata.
	player.send_health();
	GameContext::forget_visible(player);
	player.teleport(position, yaw, pitch);
	send_view(config, player, instance, true);
	player.send_permission_level();
	Ok(())
}

/// Make the client make the player again, in the same place. The client reads its own skin only
/// when it makes the player, so a skin change needs this.
pub(crate) fn respawn_in_place(ctx: &mut GameContext, player_id: PlayerId) {
	ctx.unmount_all(player_id.into());
	// The client closes its screens when it makes the player.
	ctx.close_menu(player_id);
	let GameContext {
		config,
		players,
		instances,
		..
	} = ctx;
	let Some(player) = players.get_mut(player_id) else { return };
	let Some(instance) = instances.get_mut(player.instance) else { return };
	let (position, yaw, pitch) = (player.position, player.yaw, player.pitch);
	if let Err(e) = respawn(config, player, instance, position, yaw, pitch, true) {
		warn!("Cannot respawn {}: {e}", player.name);
		return;
	}
	if let Err(e) = send_spawn_point(player, instance) {
		warn!("Cannot send the spawn point to {}: {e}", player.name);
	}
}

/// Respawn a dead player (the health is full again) at a position in an instance. The client
/// always gets Respawn, like vanilla, also in the same instance. The viewers remove the dead
/// player and see it again at the new position.
pub(crate) fn respawn_player(ctx: &mut GameContext, player_id: PlayerId, instance_id: InstanceId, position: Vec3, yaw: f32, pitch: f32) {
	ctx.unmount_all(player_id.into());
	ctx.close_menu(player_id);
	ctx.hide_from_viewers(player_id.into());
	let GameContext {
		config,
		players,
		instances,
		..
	} = ctx;
	let Some(player) = players.get_mut(player_id) else { return };
	let Some(instance) = instances.get_mut(instance_id) else { return };
	player.instance = instance_id;
	if let Err(e) = respawn(config, player, instance, position, yaw, pitch, false) {
		warn!("Cannot respawn {}: {e}", player.name);
		return;
	}
	if let Err(e) = send_spawn_point(player, instance) {
		warn!("Cannot send the spawn point to {}: {e}", player.name);
	}
}

/// Move a player to a position in an instance (the same instance or a different one).
///
/// If the dimension type changes, the client must make a new level, so this sends Respawn, the
/// position and then the chunks (the vanilla order). The client shows a loading screen until the
/// chunk at the player arrives.
///
/// If the dimension type does not change, the client keeps its level and shows no loading screen.
/// So this sends the new chunks first (they replace the old chunks at the same positions), then
/// the position, then it unloads the old chunks that are not in the new view. The player is never
/// in a chunk that the client does not have, so the player does not fall.
pub(crate) fn transfer(ctx: &mut GameContext, player_id: PlayerId, instance_id: InstanceId, position: Vec3, rotation: Option<(f32, f32)>) {
	if ctx.instances.contains(instance_id) && position.is_finite() {
		ctx.unmount_all(player_id.into());
		// The client closes its screens when it makes a new level, so close the menu first.
		let new_type = ctx.instances.get(instance_id).map(|i| i.dimension_type);
		let old_type = ctx.players.get(player_id).and_then(|p| ctx.instances.get(p.instance)).map(|i| i.dimension_type);
		if new_type != old_type {
			ctx.close_menu(player_id);
		}
	}
	let GameContext {
		config,
		players,
		instances,
		..
	} = ctx;
	let Some(player) = players.get_mut(player_id) else { return };
	let same_type = match (instances.get(player.instance), instances.get(instance_id)) {
		(Some(old), Some(new)) => old.dimension_type == new.dimension_type,
		_ => false,
	};
	let Some(target) = instances.get_mut(instance_id) else {
		warn!("Cannot move {} to instance {instance_id:?}: the instance does not exist", player.name);
		return;
	};
	if !position.is_finite() {
		warn!("Cannot move {} to a position that is not finite: {position:?}", player.name);
		return;
	}
	let (yaw, pitch) = rotation.unwrap_or((player.yaw, player.pitch));

	if same_type {
		// The old chunks are from the other instance, so the client gets all chunks again.
		let old_chunks = player.chunks.reset();
		player.instance = instance_id;
		player.position = position;
		send_view(config, player, target, false);
		player.teleport(position, yaw, pitch);
		// The client keeps the old chunks that the spawn area did not replace. They are from the
		// other instance, so unload them: the new chunks come in the next ticks.
		for pos in old_chunks.into_iter().filter(|pos| !player.chunks.has(*pos)) {
			player.connection.send(Packet::UnloadChunk(UnloadChunkPacket::new(pos.z, pos.x)));
		}
	} else {
		player.instance = instance_id;
		if let Err(e) = respawn(config, player, target, position, yaw, pitch, true) {
			warn!("Cannot move {} to instance {instance_id:?}: {e}", player.name);
			return;
		}
	}

	if let Err(e) = send_spawn_point(player, target) {
		warn!("Cannot send the spawn point of instance {instance_id:?} to {}: {e}", player.name);
	}
}
