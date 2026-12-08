//! Events: listeners, cancel, priorities, filters, player data and the scheduler.
//!
//! The plugin keeps players in a circle around the spawn point.
//!
//! Run: `cargo run --example events`, then in the game:
//! - Walk away from the spawn point. At `RADIUS` blocks, the server stops you.
//! - Type `count` in the chat to see how many of your moves the server stopped.

use log::info;
use scaffolding::event::{PlayerChat, PlayerJoin, PlayerMove, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use scaffolding::{Cancellable, Event, GameContext, Instance, Plugin, Priority, Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;

/// Players cannot go farther than this horizontal distance from the spawn point.
const RADIUS: f64 = 16.0;
const WARNING_INTERVAL: u64 = 40;

/// Data for each player. Any type can be an attachment on a player, an entity or an instance.
#[derive(Default)]
struct Stopped {
	count: u32,
	last_warning: Option<u64>,
}

struct Events;

impl Plugin for Events {
	fn name(&self) -> &str {
		"events"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let instance = Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains"));
		let center = instance.spawn.position();
		let world = ctx.instances.add(instance);
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));

		// 1. Cancel an event. `listen` gives a builder: `.instance(world)` is a filter, so the
		//    listener gets only the moves in that instance. A cancelled move puts the player back.
		ctx.events.listen::<PlayerMove>().instance(world).handle(move |ctx, e| {
			let distance = (e.to.position.x - center.x).hypot(e.to.position.z - center.z);
			let previous = (e.from.position.x - center.x).hypot(e.from.position.z - center.z);
			// A player teleported outside the circle can still walk back in.
			if distance <= RADIUS || distance <= previous {
				return;
			}
			e.cancel();

			// 2. Player data. `get_or_insert_with` adds the attachment at the first stop.
			let tick = ctx.tick;
			if let Some(player) = ctx.players.get_mut(e.player) {
				let stopped = player.attachments_mut().get_or_insert_with(Stopped::default);
				stopped.count += 1;
				if stopped.last_warning.is_none_or(|last| tick - last >= WARNING_INTERVAL) {
					stopped.last_warning = Some(tick);
					player.send_action_bar(format!("You cannot go more than {RADIUS} blocks from spawn"));
				}
			}
		});

		// 3. Priorities. A `MONITOR` listener runs after all other listeners, so it sees the final
		//    result. Use it to log. Do not change the event in a monitor.
		ctx.events.listen::<PlayerMove>().priority(Priority::MONITOR).handle(|ctx, e| {
			if e.is_cancelled()
				&& let Some(player) = ctx.players.get(e.player)
			{
				log::debug!("Stopped {} at {:?}", player.name, e.from.position);
			}
		});

		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let player = e.player;

			// 4. A player filter. This listener gets only the chat of this player. The event bus
			//    removes it when the player leaves, so no clean-up is necessary.
			ctx.events.listen::<PlayerChat>().player(player).handle(|ctx, chat| {
				if chat.message == "count" {
					chat.cancel(); // Other players do not see the message.
					if let Some(p) = ctx.players.get(chat.player) {
						let count = p.get::<Stopped>().map_or(0, |s| s.count);
						p.send_message(format!("The server stopped {count} of your moves"));
					}
				}
			});

			// 5. The scheduler. Wait 20 ticks (one second), so the client shows the message after
			//    the world loads. The player can leave in that time, so check again.
			ctx.scheduler.run_later(20, move |ctx| {
				if let Some(p) = ctx.players.get(player) {
					p.send_message(format!("You can walk {RADIUS} blocks from spawn. Type \"count\" in the chat."));
				}
			});
		});

		info!("Players cannot go more than {RADIUS} blocks from {center:?}");
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Events).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
