use super::target::{command_origin, entity_location, one_entity, select};
use scaffolding_core::command::{ArgumentType, CommandNode, Commands, argument, literal};
use scaffolding_core::entity::ai::{eye_height, yaw_of};
use scaffolding_core::sandstone::game::command::Coordinates;
use scaffolding_core::{CommandContext, CommandError, CommandResult, CommandSender, EntityRef, GameContext, InstanceId, Location, Vec3};

pub(super) fn register(commands: &mut Commands) {
	for name in ["tp", "teleport"] {
		commands.register(teleport_command(name));
	}
}

/// Build the Java Edition teleport command tree for either `tp` or `teleport`. The command
/// needs permission level 2 (operator), as in vanilla.
pub fn teleport_command(name: &str) -> CommandNode {
	let to_pos = |ctx: &mut GameContext, cmd: &CommandContext| teleport_to_position(ctx, cmd, false);
	let to_ent = |ctx: &mut GameContext, cmd: &CommandContext| to_entity(ctx, cmd);
	let facing_entity = entity_argument("facing_entity", true)
		.executes(to_pos)
		.then(literal("feet").executes(to_pos))
		.then(literal("eyes").executes(move |ctx, cmd| teleport_to_position(ctx, cmd, true)));
	let location = argument("location", ArgumentType::Coordinates)
		.executes(to_pos)
		.then(argument("rotation", ArgumentType::Rotation).executes(to_pos))
		.then(
			literal("facing")
				.then(argument("facing_location", ArgumentType::Coordinates).executes(to_pos))
				.then(literal("entity").then(facing_entity)),
		);
	literal(name)
		.then(argument("location", ArgumentType::Coordinates).executes(to_pos))
		.then(
			entity_argument("targets", false)
				.executes(to_ent)
				.then(entity_argument("destination", true).executes(to_ent))
				.then(location),
		)
		.permission(2)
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

fn to_entity(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let (targets, destination) = match cmd.args.entity("destination") {
		Some(destination) => (targets(ctx, cmd)?, destination),
		None => (vec![cmd.player()?.into()], cmd.args.entity("targets").ok_or("Specify a destination")?),
	};
	let destination = one_entity(ctx, cmd.sender, destination)?;
	let (instance, location) = entity_location(ctx, destination).ok_or("The destination entity is gone")?;
	for target in targets {
		teleport(ctx, target, instance, location)?;
	}
	reply(ctx, cmd, instance, location.position)
}

fn teleport_to_position(ctx: &mut GameContext, cmd: &CommandContext, face_eyes: bool) -> CommandResult {
	let (instance, origin) = command_origin(ctx, cmd.sender).ok_or("There is no instance for this command")?;
	let position = resolve_position(cmd.args.coordinates("location").ok_or("Specify a position")?, origin);
	let targets = targets(ctx, cmd)?;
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

fn resolve_position(coordinates: &Coordinates, origin: Location) -> Vec3 {
	let Vec3 {
		x,
		y,
		z,
	} = origin.position;
	let [x, y, z] = coordinates.resolve([x, y, z], origin.yaw, origin.pitch);
	Vec3::new(x, y, z)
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
