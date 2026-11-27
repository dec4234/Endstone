//! Put a player who finished login into the world. This is the same order as vanilla
//! `PlayerList.placeNewPlayer`: load the saved data, send Login (play), the spawn point, the
//! position, then the chunks.

use crate::game::GameContext;
use crate::game::player::{Player, Vec3};
use crate::network::ConnectionHandle;
use crate::network::login::GameProfile;
use crate::storage::player_data::PlayerData;
use crate::world::{World, chunk_coord, send_chunks_around};
use log::{info, warn};
use sandstone::protocol::packets::{LoginInfoPacket, Packet, SetDefaultSpawnPositionPacket};
use sandstone::protocol::serialization::serializer_error::SerializingErr;
use sandstone::protocol::serialization::serializer_types::PrefixedArray;
use sandstone::protocol_types::datatypes::game_types::Position;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The saved data of a player, or new data at the spawn point of the default world.
fn load_player_data(ctx: &GameContext, profile: &GameProfile) -> PlayerData {
	let saved = match ctx.storage.player_data().load(&profile.uuid) {
		Ok(saved) => saved,
		Err(e) => {
			warn!("Cannot read the player data of {} ({}), so the player starts at spawn: {e:#}", profile.name, profile.uuid);
			None
		}
	};

	match saved {
		Some(data) if ctx.worlds.get(&data.dimension).is_some() => data,
		saved => {
			if let Some(data) = &saved {
				warn!("Player {} was in unknown dimension {}, so the player starts at spawn", profile.name, data.dimension);
			}
			let world = ctx.worlds.default_world();
			PlayerData {
				dimension: world.key.clone(),
				position: Vec3 {
					x: world.spawn.x as f64 + 0.5,
					y: world.spawn.y as f64,
					z: world.spawn.z as f64 + 0.5,
				},
				yaw: world.spawn.yaw,
				pitch: 0.0,
				on_ground: false,
				game_mode: saved.as_ref().map_or(ctx.config.default_gamemode, |d| d.game_mode),
				previous_game_mode: saved.and_then(|d| d.previous_game_mode),
			}
		}
	}
}

/// Make the player, send all join packets, and return the player. The caller adds the player to
/// `GameContext::players`.
pub fn place_new_player(ctx: &GameContext, handle: ConnectionHandle, profile: GameProfile) -> Result<Player, SerializingErr> {
	let data = load_player_data(ctx, &profile);
	if ctx.storage.player_data().path(&profile.uuid).exists() {
		info!("Loaded player data of {} in {} at {:?}", profile.name, data.dimension, data.position);
	}

	// The client treats entity ID 0 as "not assigned" and crashes, so start at 1.
	// TODO(plan step 6): use an entity ID allocator.
	let entity_id = handle.id.0 as i32 + 1;
	let mut player = Player::new(handle, entity_id, profile, data);
	let world = ctx.worlds.get(&player.dimension).expect("load_player_data gives a loaded dimension");

	send_login(ctx, &player, world)?;
	send_spawn_point(ctx, &player)?;
	let (position, yaw, pitch) = (player.position, player.yaw, player.pitch);
	player.teleport(position, yaw, pitch);
	send_chunks_around(&player.connection, world, chunk_coord(position.x), chunk_coord(position.z), ctx.config.view_distance);
	Ok(player)
}

fn send_login(ctx: &GameContext, player: &Player, world: &World) -> Result<(), SerializingErr> {
	let config = &ctx.config;
	let dimension_names = ctx.worlds.iter().map(|w| w.key.identifier()).collect::<Result<Vec<_>, _>>()?;
	player.connection.send(Packet::LoginInfo(LoginInfoPacket::new(
		player.entity_id,
		false,
		PrefixedArray::new(dimension_names),
		config.max_players.into(),
		config.view_distance.into(),
		config.simulation_distance.into(),
		false,
		true,
		false,
		VarInt(world.dimension_type.registry_id()),
		world.key.identifier()?,
		0,
		player.game_mode.to_protocol(),
		crate::game::gamemode::GameMode::previous_to_protocol(player.previous_game_mode),
		false,
		true,
		false,
		None,
		None,
		VarInt(0),
		VarInt(world.dimension_type.sea_level),
		config.online_mode,
		false,
	)));
	Ok(())
}

/// The world spawn point (vanilla sends it after Login so the compass points to it).
fn send_spawn_point(ctx: &GameContext, player: &Player) -> Result<(), SerializingErr> {
	let world = ctx.worlds.default_world();
	let spawn = world.spawn;
	player.connection.send(Packet::SetDefaultSpawnPosition(SetDefaultSpawnPositionPacket::new(
		world.key.identifier()?,
		Position::new(spawn.x as i64, spawn.y as i64, spawn.z as i64),
		spawn.yaw,
		0.0,
	)));
	Ok(())
}
