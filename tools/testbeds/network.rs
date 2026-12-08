//! Manual test for proxy forwarding, packet limits, transfers, cookies and tick metrics.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin network -- [port] [--no-transfers]`. The server
//! reads `scaffolding.toml` (set `[proxy]` there to test Velocity or BungeeCord forwarding), then
//! uses `port` (default: the port in the file). It accepts transfers unless `--no-transfers` is
//! given.
//!
//! In the game:
//! - `/info`: the address (behind a proxy: the forwarded address), the UUID, the skin property,
//!   and if a transfer sent the player.
//! - `/send <host> <port>`: send the player to another server with the Transfer packet.
//! - `/cookie set <text>`, `/cookie get`: store and read the cookie `scaffolding:test`.
//! - `/lag <ms>`: stop the game thread for `ms` milliseconds (the slow tick warning).
//! - `/tps`: the tick metrics (a built-in command).
//!
//! Use `bad_client` to send bad packets.

use scaffolding::command::{ArgumentType, argument, literal};
use scaffolding::event::{CookieReceived, PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use scaffolding::{GameContext, Instance, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;
use std::time::Duration;

const COOKIE: &str = "scaffolding:test";

struct Network;

fn info(ctx: &GameContext, player: PlayerId) -> scaffolding::CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let address = p.connection.address().map_or("?".to_string(), |a| a.ip().to_string());
	let skin = if p.properties.iter().any(|prop| prop.name == "textures") {
		"yes"
	} else {
		"no"
	};
	p.send_message(format!("Address: {address}. UUID: {}. Skin: {skin}. Transferred: {}.", p.uuid, p.was_transferred()));
	Ok(())
}

impl Plugin for Network {
	fn name(&self) -> &str {
		"network"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let dimension = DimensionType::OVERWORLD;
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let lobby = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(lobby));
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let _ = info(ctx, e.player);
		});
		ctx.events.on(|ctx, e: &mut CookieReceived| {
			let Some(p) = ctx.players.get(e.player) else { return };
			match &e.payload {
				Some(data) => p.send_message(format!("Cookie {}: {:?}", e.key, String::from_utf8_lossy(data))),
				None => p.send_message(format!("Cookie {}: none", e.key)),
			}
		});

		ctx.commands.register(literal("info").executes(|ctx, cmd| info(ctx, cmd.player()?)));
		ctx.commands.register(
			literal("send").then(argument("host", ArgumentType::Word).then(argument("port", ArgumentType::integer_range(1, 65535)).executes(|ctx, cmd| {
				let host = cmd.args.string("host").expect("checked by the parse").to_string();
				let port = cmd.args.integer("port").expect("checked by the parse") as u16;
				let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
				p.send_message(TextComponent::new(format!("Sending you to {host}:{port}")).color(TextColor::Yellow));
				p.send_to_server(host, port);
				Ok(())
			}))),
		);
		ctx.commands.register(
			literal("cookie")
				.then(literal("set").then(argument("text", ArgumentType::Greedy).executes(|ctx, cmd| {
					let text = cmd.args.string("text").expect("checked by the parse");
					let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
					p.store_cookie(COOKIE, text.as_bytes()).map_err(|e| e.to_string())?;
					p.send_message(format!("Stored cookie {COOKIE}"));
					Ok(())
				})))
				.then(literal("get").executes(|ctx, cmd| {
					let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
					p.request_cookie(COOKIE).map_err(|e| e.to_string())?;
					Ok(())
				})),
		);
		ctx.commands.register(literal("lag").then(argument("ms", ArgumentType::integer_range(1, 10_000)).executes(|_, cmd| {
			let ms = cmd.args.integer("ms").expect("checked by the parse") as u64;
			std::thread::sleep(Duration::from_millis(ms));
			Ok(())
		})));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let mut config = ServerConfig::load_or_create("scaffolding.toml")?;
	let args: Vec<String> = std::env::args().skip(1).collect();
	if let Some(port) = args.iter().find_map(|a| a.parse::<u16>().ok()) {
		let host = config.bind_address.rsplit_once(':').map_or("0.0.0.0", |(h, _)| h).to_string();
		config.bind_address = format!("{host}:{port}");
	}
	config.accepts_transfers = !args.iter().any(|a| a == "--no-transfers");
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	log::info!("Forwarding: {:?}. Accepts transfers: {}.", config.proxy.forwarding, config.accepts_transfers);
	Server::builder(config).plugin(Network).plugin(ExampleTools::new()).plugin(LoggingPlugin).build().run().await
}
