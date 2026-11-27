//! Templates: load a map one time, make many instances from it, and reset an instance after a
//! game.
//!
//! An instance made from a template shares the blocks of the template until they change (copy on
//! write), so a new instance is fast and costs almost no memory. `Instance::reset` makes the
//! instance the same as its template again, for the next game.
//!
//! Maps are in the Endstone map format (`.emap`), a fast single-file format. Make one from blocks
//! in code, from a Sponge schematic (`Schematic::paste`), from an instance (`from_instance`), or
//! from an Anvil world (`from_loader` with the `endstone-vanilla` `AnvilChunkLoader`).
//!
//! Run: `cargo run --example templates`, then in the game: break some blocks, then `/reset`.
//! `/game <1-3>` moves you to another copy of the map.

use endstone::command::{ArgumentType, argument, literal};
use endstone::event::PlayerPreJoin;
use endstone::instance::block::BlockPos;
use endstone::instance::dimension::DimensionType;
use endstone::instance::template::InstanceTemplate;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::sandstone::protocol::game::world::block_states::{GLASS, STONE};
use endstone::{GameContext, Instance, InstanceId, Plugin, Server, ServerConfig};
use std::sync::Arc;

struct Games(Vec<InstanceId>);

/// Read the map file, or make it the first time.
fn arena() -> anyhow::Result<InstanceTemplate> {
	let path = "maps/example.emap";
	if let Ok(template) = InstanceTemplate::read_map(path, DimensionType::OVERWORLD) {
		return Ok(template);
	}
	let mut template = InstanceTemplate::new(DimensionType::OVERWORLD);
	for x in -20..=20 {
		for z in -20..=20 {
			template.set_block(BlockPos::new(x, 64, z), STONE);
			if x * x + z * z < 9 {
				template.set_block(BlockPos::new(x, 65, z), GLASS);
			}
		}
	}
	template.write_map(path)?;
	Ok(template)
}

struct Templates;

impl Plugin for Templates {
	fn name(&self) -> &str {
		"templates"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		// Share the template with an `Arc`. Each instance keeps a reference to it.
		let template = Arc::new(arena().expect("cannot make the map"));
		let games: Vec<InstanceId> = (0..3).map(|_| ctx.instances.add(Instance::from_template(template.clone()))).collect();
		let first = games[0];
		ctx.resources.insert(Games(games));

		ctx.commands.register(literal("reset").executes(|ctx, cmd| {
			let instance = ctx.players.get(cmd.player()?).ok_or("You are not online")?.instance();
			// The players in the instance see the blocks change back at the end of the tick.
			let changed = ctx.instances.get_mut(instance).ok_or("No instance")?.reset();
			cmd.reply(ctx, format!("{changed} block(s) changed back"));
			Ok(())
		}));
		ctx.commands.register(literal("game").then(argument("number", ArgumentType::integer_range(1, 3)).executes(|ctx, cmd| {
			let number = cmd.args.integer("number").expect("checked by the parse") as usize;
			let target = ctx.resources.get::<Games>().expect("added in on_enable").0[number - 1];
			let spawn = ctx.instances.get(target).ok_or("The game was removed")?.spawn.position();
			ctx.transfer(cmd.player()?, target, spawn);
			Ok(())
		})));
		ctx.events.on(move |_, join: &mut PlayerPreJoin| join.set_instance(first));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Templates).plugin(DebugScoreboardPlugin).build().run().await
}
