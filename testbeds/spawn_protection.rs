//! Milestone 2 test. Keeps players in an area around the spawn point. It uses only the public API: listeners,
//! priorities, cancel, a player filter, attachments and the scheduler.
//!
//! Usage: `cargo run -p endstone-testbeds --bin spawn_protection`, then walk away from the spawn point. At
//! `RADIUS` blocks the server puts you back, and you get a warning in the chat.

use endstone::event::{PlayerChat, PlayerJoin, PlayerMove, PlayerPreJoin};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use endstone::{Cancellable, Event, GameContext, Instance, Plugin, Priority, Server, ServerConfig, Vec3};
use log::info;

/// The horizontal distance from the center that players cannot go past.
const RADIUS: f64 = 16.0;
/// Show the warning at most one time in this number of ticks (2 seconds at 20 TPS).
const WARNING_INTERVAL: u64 = 40;

/// Player data: when the player last got the warning, and the number of blocked moves.
#[derive(Default)]
struct Blocked {
	last_warning: Option<u64>,
	count: u32,
}

struct SpawnProtection;

/// The horizontal distance from `center` to `position`.
fn distance(center: Vec3, position: Vec3) -> f64 {
	(position.x - center.x).hypot(position.z - center.z)
}

impl Plugin for SpawnProtection {
	fn name(&self) -> &str {
		"spawn_protection"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let instance = Instance::new(DimensionType::OVERWORLD, FlatGenerator::new(&DimensionType::OVERWORLD, &layers, "minecraft:plains"));
		let center = instance.spawn.position();
		let spawn = ctx.instances.add(instance);

		ctx.events.on(move |_, join: &mut PlayerPreJoin| join.set_instance(spawn));

		// Block moves that go out of the area. A player who is outside (for example, after a
		// plugin teleport) can still walk back in. Only the protected instance gets the events.
		ctx.events.listen::<PlayerMove>().instance(spawn).handle(move |ctx, e| {
			let to = distance(center, e.to.position);
			if to <= RADIUS || to <= distance(center, e.from.position) {
				return;
			}
			e.cancel();

			let tick = ctx.tick;
			let Some(player) = ctx.players.get_mut(e.player) else { return };
			let blocked = player.attachments_mut().get_or_insert_with(Blocked::default);
			blocked.count += 1;
			if blocked.last_warning.is_none_or(|last| tick - last >= WARNING_INTERVAL) {
				blocked.last_warning = Some(tick);
				player.send_message(format!("You cannot go more than {RADIUS} blocks from spawn"));
			}
		});

		// The monitor runs after all other listeners, so it sees the final result.
		ctx.events.listen::<PlayerMove>().priority(Priority::MONITOR).handle(|ctx, e| {
			if e.is_cancelled()
				&& let Some(p) = ctx.players.get(e.player)
			{
				log::debug!("Blocked a move of {} to {:?}", p.name, e.to.position);
			}
		});

		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let player = e.player;
			// A listener for this player only. The bus removes it when the player leaves.
			ctx.events.listen::<PlayerChat>().player(player).handle(|ctx, chat| {
				if chat.message == "blocked" {
					let p = ctx.players.get(chat.player).expect("the filter is for this player");
					let count = p.get::<Blocked>().map_or(0, |b| b.count);
					p.send_message(format!("The server blocked {count} of your moves"));
					chat.cancel();
				}
			});
			// Wait one second, so that the client shows the message after the world loads.
			ctx.scheduler.run_later(20, move |ctx| {
				if let Some(p) = ctx.players.get(player) {
					p.send_message(format!("You can walk {RADIUS} blocks from spawn. Type \"blocked\" in the chat to see your count."));
				}
			});
		});

		info!("Players cannot go more than {RADIUS} blocks from {center:?}");
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(SpawnProtection).plugin(LoggingPlugin).build().run().await
}
