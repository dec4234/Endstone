use super::target::{describe_players, players, players_argument};
use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, Commands, argument, literal};
use scaffolding_core::item::ItemPredicate;
use scaffolding_core::{GameContext, PlayerInventory};

pub(super) fn register(commands: &mut Commands) {
	commands.register(
		literal("clear").permission(2).executes(clear).then(
			players_argument("targets").executes(clear).then(
				argument("item", ArgumentType::ItemPredicate)
					.executes(clear)
					.then(argument("maxCount", ArgumentType::integer_range(0, i32::MAX)).executes(clear)),
			),
		),
	);
}

fn clear(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let predicate = cmd.args.item_predicate("item").unwrap_or(ItemPredicate::Any);
	let max = cmd.args.integer("maxCount");
	let targets = players(ctx, cmd, "targets")?;
	let mut total: i32 = 0;
	for &player in &targets {
		let Some(p) = ctx.players.get_mut(player) else { continue };
		total = total.saturating_add(clear_items(p.inventory_mut(), predicate, max));
	}
	let who = describe_players(ctx, &targets);
	let who = if targets.len() == 1 {
		format!("player {who}")
	} else {
		who
	};
	if total == 0 {
		return Err(format!("No items were found on {who}").into());
	}
	let text = if max == Some(0) {
		format!("Found {total} matching item(s) on {who}")
	} else {
		format!("Removed {total} item(s) from {who}")
	};
	cmd.reply(ctx, text);
	Ok(())
}

/// Remove up to `max` items that match `predicate` (all of them with `None`) from the slots and
/// the cursor of an inventory, as vanilla `/clear` does. With `Some(0)`, count the items and
/// remove none. Returns the number of items removed (or counted).
pub fn clear_items(inventory: &mut PlayerInventory, predicate: ItemPredicate, max: Option<i32>) -> i32 {
	let on_cursor = inventory.cursor().filter(|s| predicate.matches(s)).map_or(0, |s| s.count());
	if max == Some(0) {
		return inventory.count_items(|s| predicate.matches(s)).saturating_add(on_cursor);
	}
	let limit = max.unwrap_or(i32::MAX);
	let mut removed = inventory.remove_items(|s| predicate.matches(s), limit);
	if on_cursor > 0 && removed < limit {
		let n = on_cursor.min(limit - removed);
		removed += n;
		let rest = inventory.cursor().filter(|_| n < on_cursor).map(|s| s.copy_with_count(on_cursor - n));
		inventory.set_cursor(rest);
	}
	removed
}
