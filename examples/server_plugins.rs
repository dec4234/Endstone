//! The plugin crates: the vanilla operator commands (`scaffolding-vanilla`), the other operator
//! commands (`scaffolding-admin`), online mode (`scaffolding-online`) and skins
//! (`scaffolding-skins`), with an NPC that has a skin.
//!
//! Run: `cargo run --features full --example server_plugins` (offline mode) or
//! `cargo run --features full --example server_plugins -- --online` (online mode: only real Minecraft accounts
//! can join). Put your name in `ops.json` with `/op <name>` from the console. Then in the game:
//! - `/gamemode creative`, `/tp ~ ~10 ~`, `/say hello`, `/broadcast Restart in 5 minutes`.
//! - `/ban <player> [reason]`, `/tempban <player> 1h`, `/pardon <player>`, `/banlist`.
//! - `/whitelist on`, `/whitelist add <player>`, `/op <player>`, `/deop <player>`.
//! - `/skin set Notch`, `/skin reset`.
//! - Right-click the NPC "Guide": it takes the skin of your account.
//!
//! In offline mode, each player gets the Mojang skin of the account with the same name.

use scaffolding::admin::AdminPlugin;
use scaffolding::event::PlayerPreJoin;
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::online::OnlineModePlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use scaffolding::skins::SkinsPlugin;
use scaffolding::vanilla::VanillaCommandsPlugin;
use scaffolding::{Entity, EntityBehavior, EntityId, EntityProfile, EntityType, GameContext, Hand, Instance, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};
use scaffolding_example_tools::ExampleTools;

/// The NPC: a right-click gives it the skin of the account of the player.
struct Guide;

impl EntityBehavior for Guide {
	fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, player: PlayerId, _hand: Hand) {
		let Some(name) = ctx.players.get(player).map(|p| p.name.clone()) else { return };
		scaffolding::skins::set_skin_from_account(ctx, entity, name.clone(), move |ctx, result| {
			let Some(p) = ctx.players.get(player) else { return };
			match result {
				Ok(_) => p.send_message(TextComponent::new(format!("The guide now looks like {name}")).color(TextColor::Green)),
				Err(e) => p.send_message(TextComponent::new(e).color(TextColor::Red)),
			}
		});
	}
}

struct World;

impl Plugin for World {
	fn name(&self) -> &str {
		"world"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));

		// An entity of the `player` type with a profile is an NPC. The server sends its player
		// list entry (hidden from the tab list) before the entity, so the client shows the skin.
		let guide = Entity::new(EntityType::player(), Vec3::new(0.5, -60.0, 4.5))
			.with_rotation(180.0, 0.0)
			.with_profile(EntityProfile::new("Guide"))
			.with_behavior(Guide);
		let guide = ctx.spawn_entity(world, guide).expect("the instance exists");
		// Get a skin from Mojang. The NPC has the default skin until it arrives.
		scaffolding::skins::set_skin_from_account(ctx, guide, "Notch", |_, result| {
			if let Err(e) = result {
				log::warn!("The guide has no skin: {e}");
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	let online = std::env::args().any(|a| a == "--online");

	let mut server = Server::builder(config)
		.plugin(ExampleTools)
		.plugin(World)
		.plugin(VanillaCommandsPlugin::new())
		.plugin(AdminPlugin::new())
		.plugin(SkinsPlugin::new());
	if online {
		server = server.plugin(OnlineModePlugin::new());
	}
	server.build().run().await
}
