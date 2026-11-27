//! Two flat instances with the same dimension type, and a command that moves a player between
//! them. A third instance with the end dimension type shows a move that needs a Respawn packet.
//!
//! Usage: `cargo run --example two_instances`, then in the game:
//! - `/go a` and `/go b`: the two overworld-type instances (grass and stone).
//! - `/go end`: the end-type instance.
//! - `/where`: show the instance and the visit count (plugin data in `Attachments`).
//!
//! TODO(plan milestone 3): use the command system when it exists. Now the plugin reads the raw
//! Chat Command packet in a `PacketIn` listener.

use endstone::event::{PacketIn, PlayerJoin, PlayerPreJoin};
use endstone::instance::dimension::{DimensionKey, DimensionType};
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, END_STONE, GRASS_BLOCK, STONE};
use endstone::sandstone::protocol::packets::Packet;
use endstone::{Cancellable, GameContext, Instance, InstanceId, PlayerId, Plugin, Server, ServerConfig};

/// The name of an instance, kept in the instance attachments.
struct InstanceName(&'static str);

/// The number of moves of a player, kept in the player attachments.
#[derive(Default)]
struct Visits(u32);

/// The instances of the example by name, kept in the context resources.
struct Names(Vec<(&'static str, InstanceId)>);

struct TwoInstances;

fn flat(name: &'static str, dimension_type: DimensionType, top: i32, biome: &str) -> Instance {
	let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(top, 3)];
	let mut instance = Instance::new(dimension_type, FlatGenerator::new(&dimension_type, &layers, biome));
	instance.attach(InstanceName(name));
	instance
}

fn go(ctx: &mut GameContext, player: PlayerId, target: &str) {
	let names = &ctx.resources.get::<Names>().expect("added in on_enable").0;
	let Some(&(_, instance)) = names.iter().find(|(n, _)| *n == target) else {
		let names: Vec<_> = names.iter().map(|(n, _)| *n).collect();
		if let Some(p) = ctx.players.get(player) {
			p.send_message(format!("Unknown instance {target}. Use one of: {}", names.join(", ")));
		}
		return;
	};
	let spawn = ctx.instances.get(instance).expect("the plugin made it").spawn.position();
	let Some(p) = ctx.players.get_mut(player) else { return };
	p.attachments_mut().get_or_insert_with(Visits::default).0 += 1;
	p.send_message(format!("Moving to {target}"));
	ctx.transfer(player, instance, spawn);
}

fn where_am_i(ctx: &GameContext, player: PlayerId) {
	let Some(p) = ctx.players.get(player) else { return };
	let name = ctx.instances.get(p.instance()).and_then(|i| i.get::<InstanceName>()).map_or("?", |n| n.0);
	let visits = p.get::<Visits>().map_or(0, |v| v.0);
	let here = ctx.players.in_instance(p.instance()).count();
	p.send_message(format!("You are in {name} with {here} player(s). You moved {visits} time(s)."));
}

impl Plugin for TwoInstances {
	fn name(&self) -> &str {
		"two_instances"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let a = flat("a", DimensionType::OVERWORLD, GRASS_BLOCK, "minecraft:plains");
		let b = flat("b", DimensionType::OVERWORLD, STONE, "minecraft:desert");
		let end = flat("end", DimensionType::THE_END, END_STONE, "minecraft:the_end").with_key(DimensionKey::new("example:end"));
		let first = ctx.instances.add(a);
		ctx.resources.insert(Names(vec![("a", first), ("b", ctx.instances.add(b)), ("end", ctx.instances.add(end))]));

		ctx.events.on(move |_, join: &mut PlayerPreJoin| join.set_instance(first));
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message("Use /go a, /go b, /go end and /where");
			}
		});
		ctx.events.on(|ctx, e: &mut PacketIn| {
			let Packet::ChatCommand(p) = &e.packet else { return };
			let mut args = p.command.split_whitespace();
			match (args.next(), args.next()) {
				(Some("go"), Some(target)) => go(ctx, e.player, target),
				(Some("go"), None) => {
					if let Some(p) = ctx.players.get(e.player) {
						p.send_message("Usage: /go <a|b|end>");
					}
				}
				(Some("where"), _) => where_am_i(ctx, e.player),
				_ => return,
			}
			e.cancel();
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(TwoInstances).plugin(LoggingPlugin).build().run().await
}
