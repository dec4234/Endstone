//! `/time`: set, add to and query the clock of the sky.
//!
//! As in vanilla, `set` and `add` change the clock of all instances that have one (the nether
//! has no clock). `query` reads the instance of the sender (the console uses the default
//! instance of `LevelPlugin`, or the first instance with a clock).
//!
//! Without a daylight cycle (`scaffolding-daylight`) the clock does not move, so the time stays
//! at the value that `/time` sets.

use super::tell;
use crate::VanillaLevel;
use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, Commands, argument, literal};
use scaffolding_core::instance::time::{DAY_LENGTH, MIDNIGHT, NOON};
use scaffolding_core::{CommandSender, GameContext, InstanceId};

/// The vanilla `/time set day` value.
pub const DAY: i64 = 1000;
/// The vanilla `/time set night` value.
pub const NIGHT: i64 = 13000;

pub(super) fn register(commands: &mut Commands) {
	let mut set = literal("set");
	for (name, time) in [("day", DAY), ("noon", NOON), ("night", NIGHT), ("midnight", MIDNIGHT)] {
		set = set.then(literal(name).executes(move |ctx, cmd| set_time(ctx, cmd, time)));
	}
	set = set.then(argument("time", ArgumentType::time()).executes(|ctx, cmd| {
		let time = cmd.args.integer("time").ok_or("Specify a time")?;
		set_time(ctx, cmd, i64::from(time))
	}));

	let add = argument("time", ArgumentType::time()).executes(|ctx, cmd| {
		let time = cmd.args.integer("time").ok_or("Specify a time")?;
		add_time(ctx, cmd, i64::from(time))
	});

	let mut query = literal("query");
	for name in ["daytime", "gametime", "day"] {
		query = query.then(literal(name).executes(move |ctx, cmd| query_time(ctx, cmd, name)));
	}

	commands.register(literal("time").permission(2).then(set).then(literal("add").then(add)).then(query));
}

/// The instances that have a clock.
fn clock_instances(ctx: &GameContext) -> Vec<InstanceId> {
	ctx.instances.iter().filter(|(_, i)| i.dimension_type.clock_id().is_some()).map(|(id, _)| id).collect()
}

fn set_time(ctx: &mut GameContext, cmd: &CommandContext, time: i64) -> CommandResult {
	for id in clock_instances(ctx) {
		if let Some(instance) = ctx.instances.get_mut(id) {
			instance.time_mut().set_time(time);
		}
	}
	tell(ctx, cmd, format!("Set the time to {time}"));
	Ok(())
}

fn add_time(ctx: &mut GameContext, cmd: &CommandContext, ticks: i64) -> CommandResult {
	for id in clock_instances(ctx) {
		if let Some(instance) = ctx.instances.get_mut(id) {
			let time = instance.time_mut();
			time.set_time(time.time().saturating_add(ticks));
		}
	}
	let instance = query_instance(ctx, cmd).ok_or("There is no world with a clock")?;
	let day_time = ctx.instances.get(instance).map_or(0, |i| i.time().time_of_day());
	tell(ctx, cmd, format!("Set the time to {day_time}"));
	Ok(())
}

fn query_time(ctx: &mut GameContext, cmd: &CommandContext, what: &str) -> CommandResult {
	let instance = query_instance(ctx, cmd).ok_or("There is no world with a clock")?;
	let time = ctx.instances.get(instance).ok_or("The world is unavailable")?.time();
	let value = match what {
		"daytime" => time.time_of_day(),
		"gametime" => time.age().rem_euclid(i64::from(i32::MAX)),
		_ => time.time().div_euclid(DAY_LENGTH).rem_euclid(i64::from(i32::MAX)),
	};
	cmd.reply(ctx, format!("The time is {value}"));
	Ok(())
}

/// The instance that `query` reads: the instance of the player, or for the console the default
/// instance, or the first instance with a clock.
fn query_instance(ctx: &GameContext, cmd: &CommandContext) -> Option<InstanceId> {
	if let CommandSender::Player(id) = cmd.sender
		&& let Some(player) = ctx.players.get(id)
	{
		return Some(player.instance());
	}
	VanillaLevel::get(ctx).and_then(VanillaLevel::default_instance).or_else(|| clock_instances(ctx).first().copied())
}
