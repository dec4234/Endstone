use scaffolding_core::command::{ArgumentType, CommandNode, Commands, argument, literal};
use scaffolding_core::entity::ai::{Random, eye_height, yaw_of};
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::sandstone::game::command::{Coordinates, EntitySelector};
use scaffolding_core::{CommandContext, CommandError, CommandResult, CommandSender, EntityRef, GameContext, InstanceId, Location, Vec3};

pub(super) fn register(commands: &mut Commands) {
	for name in ["tp", "teleport"] {
		commands.register(command(name, true).permission(2));
	}
}

/// Build the Java Edition teleport command tree for either `tp` or `teleport`.
/// Apply the root permission before registering the command on an operator-only server.
pub fn teleport_command(name: &str) -> CommandNode {
	command(name, false)
}

fn command(name: &str, respect_combat: bool) -> CommandNode {
	let to_pos = move |ctx: &mut GameContext, cmd: &CommandContext| teleport_to_position(ctx, cmd, false, respect_combat);
	let to_ent = move |ctx: &mut GameContext, cmd: &CommandContext| to_entity(ctx, cmd, respect_combat);
	let facing_entity = entity_argument("facing_entity", true)
		.executes(to_pos)
		.then(literal("feet").executes(to_pos))
		.then(literal("eyes").executes(move |ctx, cmd| teleport_to_position(ctx, cmd, true, respect_combat)));
	let location = argument("location", ArgumentType::Coordinates)
		.executes(to_pos)
		.then(argument("rotation", ArgumentType::Rotation).executes(to_pos))
		.then(
			literal("facing")
				.then(argument("facing_location", ArgumentType::Coordinates).executes(to_pos))
				.then(literal("entity").then(facing_entity)),
		);
	literal(name).then(argument("location", ArgumentType::Coordinates).executes(to_pos)).then(
		entity_argument("targets", false)
			.executes(to_ent)
			.then(entity_argument("destination", true).executes(to_ent))
			.then(location),
	)
}

fn entity_argument(name: &str, single: bool) -> CommandNode {
	argument(
		name,
		ArgumentType::Entity {
			single,
		},
	)
	.suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
}

fn to_entity(ctx: &mut GameContext, cmd: &CommandContext, respect_combat: bool) -> CommandResult {
	let (targets, destination) = match cmd.args.entity("destination") {
		Some(destination) => (targets(ctx, cmd)?, destination),
		None => (vec![cmd.player()?.into()], cmd.args.entity("targets").ok_or("Specify a destination")?),
	};
	check_combat(ctx, &targets, respect_combat)?;
	let destination = one_entity(ctx, cmd.sender, destination)?;
	let (instance, location) = entity_location(ctx, destination).ok_or("The destination entity is gone")?;
	for target in targets {
		teleport(ctx, target, instance, location)?;
	}
	reply(ctx, cmd, instance, location.position)
}

fn teleport_to_position(ctx: &mut GameContext, cmd: &CommandContext, face_eyes: bool, respect_combat: bool) -> CommandResult {
	let (instance, origin) = command_origin(ctx, cmd.sender).ok_or("There is no instance for this command")?;
	let position = resolve_position(cmd.args.coordinates("location").ok_or("Specify a position")?, origin);
	let targets = targets(ctx, cmd)?;
	check_combat(ctx, &targets, respect_combat)?;
	let facing = if let Some(selector) = cmd.args.entity("facing_entity") {
		let target = one_entity(ctx, cmd.sender, selector)?;
		let (_, location) = entity_location(ctx, target).ok_or("The entity to face is gone")?;
		let point = match target {
			EntityRef::Player(id) if face_eyes => ctx.players.get(id).ok_or("The player is gone")?.eye_position(),
			EntityRef::Entity(id) if face_eyes => {
				let entity = ctx.entities.get(id).ok_or("The entity is gone")?;
				Vec3::new(location.position.x, location.position.y + eye_height(entity.entity_type()), location.position.z)
			}
			_ => location.position,
		};
		Some(point)
	} else {
		cmd.args.coordinates("facing_location").map(|point| resolve_position(point, origin))
	};

	let moves = targets
		.into_iter()
		.map(|target| {
			let (_, old) = entity_location(ctx, target).ok_or("A target entity is gone")?;
			let (yaw, pitch) = if let Some(point) = facing {
				let (dx, dy, dz) = (point.x - position.x, point.y - position.y, point.z - position.z);
				(yaw_of(dx, dz), -(dy.atan2(dx.hypot(dz)).to_degrees() as f32))
			} else if let Some(rotation) = cmd.args.rotation("rotation") {
				let (yaw, pitch) = rotation.split_once(' ').ok_or("Specify both yaw and pitch")?;
				(angle(yaw, old.yaw)?, angle(pitch, old.pitch)?.clamp(-90.0, 90.0))
			} else {
				(old.yaw, old.pitch)
			};
			Ok((target, Location::new(position, yaw, pitch)))
		})
		.collect::<Result<Vec<_>, CommandError>>()?;

	for (target, location) in moves {
		teleport(ctx, target, instance, location)?;
	}
	reply(ctx, cmd, instance, position)
}

fn check_combat(ctx: &GameContext, targets: &[EntityRef], respect_combat: bool) -> CommandResult {
	// Without the `pvp` feature, no player has a combat tag.
	#[cfg(feature = "pvp")]
	if respect_combat && targets.iter().any(|target| matches!(target, EntityRef::Player(id) if crate::pvp::combat_tagged(ctx, *id))) {
		return Err("That player is in combat".into());
	}
	#[cfg(not(feature = "pvp"))]
	let _ = (ctx, targets, respect_combat);
	Ok(())
}

fn resolve_position(coordinates: &Coordinates, origin: Location) -> Vec3 {
	let Vec3 {
		x,
		y,
		z,
	} = origin.position;
	let [x, y, z] = coordinates.resolve([x, y, z], origin.yaw, origin.pitch);
	Vec3::new(x, y, z)
}

fn command_origin(ctx: &GameContext, sender: CommandSender) -> Option<(InstanceId, Location)> {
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

fn angle(text: &str, base: f32) -> Result<f32, CommandError> {
	let (text, offset) = match text.strip_prefix('~') {
		Some("") => return Ok(base),
		Some(text) => (text, base),
		None => (text, 0.0),
	};
	let angle = text.parse::<f32>().map_err(|_| "Use a number or a relative angle such as ~15")? + offset;
	if !angle.is_finite() {
		return Err("The rotation must be finite".into());
	}
	Ok((angle + 180.0).rem_euclid(360.0) - 180.0)
}

fn entity_location(ctx: &GameContext, entity: EntityRef) -> Option<(InstanceId, Location)> {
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

fn teleport(ctx: &mut GameContext, target: EntityRef, instance: InstanceId, location: Location) -> CommandResult {
	let Location {
		position,
		yaw,
		pitch,
	} = location;
	if !position.is_finite() || !yaw.is_finite() || !pitch.is_finite() || position.x.abs() >= 30_000_000.0 || position.y.abs() >= 20_000_000.0 || position.z.abs() >= 30_000_000.0 {
		return Err("The destination is outside the world or has an invalid rotation".into());
	}
	match target {
		EntityRef::Player(id) => ctx.transfer_with_rotation(id, instance, position, yaw, pitch),
		EntityRef::Entity(id) => {
			if !ctx.transfer_entity(id, instance, position) {
				return Err("The entity or instance is gone".into());
			}
			ctx.entities.get_mut(id).ok_or("The entity is gone")?.set_rotation(yaw, pitch);
		}
	}
	Ok(())
}

fn reply(ctx: &GameContext, cmd: &CommandContext, instance: InstanceId, position: Vec3) -> CommandResult {
	let dimension = &ctx.instances.get(instance).ok_or("The destination instance is gone")?.dimension_key;
	let text = format!("Teleported to {:.2}, {:.2}, {:.2} in {dimension}", position.x, position.y, position.z);
	if cmd.sender != CommandSender::Console {
		log::info!("[{}: {text}]", cmd.sender.name(ctx));
	}
	cmd.reply(ctx, text);
	Ok(())
}

fn targets(ctx: &GameContext, cmd: &CommandContext) -> Result<Vec<EntityRef>, CommandError> {
	match cmd.args.entity("targets") {
		Some(selector) => select(ctx, cmd.sender, selector),
		None => Ok(vec![cmd.player()?.into()]),
	}
}

fn one_entity(ctx: &GameContext, sender: CommandSender, selector: &EntitySelector) -> Result<EntityRef, CommandError> {
	match select(ctx, sender, selector)?.as_slice() {
		[entity] => Ok(*entity),
		_ => Err("Specify a single destination entity".into()),
	}
}

fn select(ctx: &GameContext, sender: CommandSender, selector: &EntitySelector) -> Result<Vec<EntityRef>, CommandError> {
	let matched = match selector {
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
	};
	if matched.is_empty() {
		return Err("No entities matched".into());
	}
	Ok(matched)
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
