//! Target selection shared by the vanilla commands: player names, UUIDs and the `@p`, `@a`,
//! `@r`, `@s`, `@e` and `@n` selectors with the `limit`, `sort` and `type` options.

use scaffolding_core::command::{ArgumentType, CommandNode, argument};
use scaffolding_core::entity::ai::Random;
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::sandstone::game::command::EntitySelector;
use scaffolding_core::{CommandContext, CommandError, CommandSender, EntityRef, GameContext, InstanceId, Location, PlayerId, Vec3};

/// The players of the argument `name` (an `ArgumentType::Players` or `Entity` argument). Without
/// the argument, the target is the player who sent the command. Gives an error if no player
/// matches.
pub(crate) fn players(ctx: &GameContext, cmd: &CommandContext, name: &str) -> Result<Vec<PlayerId>, CommandError> {
	let Some(selector) = cmd.args.entity(name) else {
		return Ok(vec![cmd.player()?]);
	};
	let players: Vec<PlayerId> = matching(ctx, cmd.sender, selector)?
		.into_iter()
		.filter_map(|target| match target {
			EntityRef::Player(id) => Some(id),
			EntityRef::Entity(_) => None,
		})
		.collect();
	if players.is_empty() {
		return Err("No player was found".into());
	}
	Ok(players)
}

/// The name of one player, or the number of players, for a command reply.
pub(crate) fn describe_players(ctx: &GameContext, players: &[PlayerId]) -> String {
	match players {
		[one] => ctx.players.get(*one).map_or_else(|| "a player".to_string(), |p| p.name.clone()),
		_ => format!("{} players", players.len()),
	}
}

/// The instance and location where a command runs: the player who sent it, or the spawn of the
/// overworld (or of the first instance) for the console.
pub(crate) fn command_origin(ctx: &GameContext, sender: CommandSender) -> Option<(InstanceId, Location)> {
	if let Some(player) = sender.player() {
		return entity_location(ctx, player.into());
	}
	let (id, world) = ctx
		.instances
		.iter()
		.find(|(_, world)| world.dimension_type == DimensionType::OVERWORLD)
		.or_else(|| ctx.instances.iter().next())?;
	Some((id, Location::new(world.spawn.position(), world.spawn.yaw, 0.0)))
}

/// The instance and location of a player or an entity.
pub(crate) fn entity_location(ctx: &GameContext, entity: EntityRef) -> Option<(InstanceId, Location)> {
	match entity {
		EntityRef::Player(id) => {
			let player = ctx.players.get(id)?;
			Some((player.instance(), player.location()))
		}
		EntityRef::Entity(id) => {
			let entity = ctx.entities.get(id)?;
			Some((entity.instance(), Location::new(entity.position(), entity.yaw(), entity.pitch())))
		}
	}
}

pub(crate) fn one_entity(ctx: &GameContext, sender: CommandSender, selector: &EntitySelector) -> Result<EntityRef, CommandError> {
	match select(ctx, sender, selector)?.as_slice() {
		[entity] => Ok(*entity),
		_ => Err("Specify a single destination entity".into()),
	}
}

/// The entities and players that `selector` matches. Gives an error if none match.
pub(crate) fn select(ctx: &GameContext, sender: CommandSender, selector: &EntitySelector) -> Result<Vec<EntityRef>, CommandError> {
	let matched = matching(ctx, sender, selector)?;
	if matched.is_empty() {
		return Err("No entities matched".into());
	}
	Ok(matched)
}

/// The entities and players that `selector` matches. The list can be empty.
fn matching(ctx: &GameContext, sender: CommandSender, selector: &EntitySelector) -> Result<Vec<EntityRef>, CommandError> {
	Ok(match selector {
		EntitySelector::Name(name) => ctx.players.by_name(name).map(|p| p.id.into()).into_iter().collect(),
		EntitySelector::Uuid(uuid) => ctx
			.players
			.values()
			.find(|p| p.uuid == *uuid)
			.map(|p| p.id.into())
			.or_else(|| ctx.entities.iter().find(|(_, e)| e.uuid() == *uuid).map(|(id, _)| id.into()))
			.into_iter()
			.collect(),
		EntitySelector::Selector {
			kind,
			options,
		} => select_many(ctx, sender, *kind, options)?,
	})
}

fn select_many(ctx: &GameContext, sender: CommandSender, kind: char, options: &[(String, String)]) -> Result<Vec<EntityRef>, CommandError> {
	let player = sender.player().and_then(|id| ctx.players.get(id));
	let origin = command_origin(ctx, sender).map_or(Vec3::default(), |(_, origin)| origin.position);
	let mut matches: Vec<EntityRef> = if kind == 's' {
		player.map(|p| p.id.into()).into_iter().collect()
	} else {
		ctx.players.values().map(|p| p.id.into()).collect()
	};
	if matches!(kind, 'e' | 'n') {
		matches.extend(ctx.entities.iter().map(|(id, _)| EntityRef::from(id)));
	}
	let mut limit = if matches!(kind, 'p' | 'r' | 's' | 'n') {
		1
	} else {
		usize::MAX
	};
	let mut order = match kind {
		'p' | 'n' => "nearest",
		'r' => "random",
		_ => "arbitrary",
	};
	for (key, value) in options {
		match key.as_str() {
			"limit" => limit = value.parse::<usize>().ok().filter(|n| *n > 0).ok_or("Selector limit must be a positive integer")?,
			"sort" => order = value,
			"type" => {
				let (name, negated) = value.strip_prefix('!').map_or((value.as_str(), false), |name| (name, true));
				let name = name.strip_prefix("minecraft:").unwrap_or(name);
				matches.retain(|target| {
					let entity_type = match target {
						EntityRef::Player(_) => Some("player"),
						EntityRef::Entity(id) => ctx.entities.get(*id).map(|e| e.entity_type().name()),
					};
					entity_type.is_some_and(|ty| ty.strip_prefix("minecraft:").unwrap_or(ty) == name) != negated
				});
			}
			_ => return Err(format!("Unsupported selector option: {key}").into()),
		}
	}
	let distance = |target| {
		ctx.position_of(target)
			.map_or(f64::INFINITY, |(_, point)| (point.x - origin.x).powi(2) + (point.y - origin.y).powi(2) + (point.z - origin.z).powi(2))
	};
	match order {
		"nearest" => matches.sort_by(|a, b| distance(*a).total_cmp(&distance(*b))),
		"furthest" => matches.sort_by(|a, b| distance(*b).total_cmp(&distance(*a))),
		"random" => {
			let mut random = Random::from_counter();
			matches.sort_by_cached_key(|_| random.next_u64());
		}
		"arbitrary" => {}
		_ => return Err("Unknown selector sort order".into()),
	}
	matches.truncate(limit);
	Ok(matches)
}

/// An `ArgumentType::Players` argument that suggests the names of the online players.
pub(crate) fn players_argument(name: &str) -> CommandNode {
	argument(name, ArgumentType::Players).suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
}
