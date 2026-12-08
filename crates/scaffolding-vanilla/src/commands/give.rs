use super::target::{describe_players, players, players_argument};
use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, Commands, argument, literal};
use scaffolding_core::entity::item::DroppedItem;
use scaffolding_core::{GameContext, ItemStack, PlayerId};

/// The most items that one `/give` gives to each player, in stacks of the largest size (vanilla:
/// 100 stacks).
const MAX_STACKS: i32 = 100;

pub(super) fn register(commands: &mut Commands) {
	commands.register(
		literal("give").permission(2).then(
			players_argument("targets").then(
				argument("item", ArgumentType::Item)
					.executes(give)
					.then(argument("count", ArgumentType::integer_range(1, i32::MAX)).executes(give)),
			),
		),
	);
}

fn give(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let item = cmd.args.item("item").ok_or("Specify an item")?;
	let stack = ItemStack::new(item).ok_or("That is not an item")?;
	let count = cmd.args.integer("count").unwrap_or(1);
	let limit = stack.max_stack_size().saturating_mul(MAX_STACKS);
	let name = short_name(stack.name());
	if count > limit {
		return Err(format!("Can't give more than {limit} of {name}").into());
	}
	let targets = players(ctx, cmd, "targets")?;
	for &player in &targets {
		give_to(ctx, player, &stack, count);
	}
	cmd.reply(ctx, format!("Gave {count} [{name}] to {}", describe_players(ctx, &targets)));
	Ok(())
}

/// Give `count` items of `stack` to a player, one stack at a time, as vanilla does. The items
/// that do not fit drop at the feet of the player, and any player can pick them up at once.
/// Returns the number of items that dropped.
pub fn give_to(ctx: &mut GameContext, player: PlayerId, stack: &ItemStack, count: i32) -> i32 {
	let max = stack.max_stack_size();
	let mut left = count;
	let mut dropped = 0;
	while left > 0 {
		let size = left.min(max);
		left -= size;
		let Some(p) = ctx.players.get_mut(player) else { return dropped };
		let Some(rest) = p.inventory_mut().add_item(stack.copy_with_count(size)) else { continue };
		let (instance, position) = (p.instance(), p.position);
		dropped += rest.count();
		let item = DroppedItem::new(rest).with_pickup_delay(0).with_thrower(player);
		if ctx.spawn_item(instance, position, item, Default::default()).is_none() {
			log::warn!("Could not drop the items that did not fit in the inventory of a player");
		}
	}
	dropped
}

/// An item name with no `minecraft:` namespace.
pub(super) fn short_name(name: &str) -> &str {
	name.strip_prefix("minecraft:").unwrap_or(name)
}
