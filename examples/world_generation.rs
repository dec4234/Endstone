//! Generate the Overworld, Nether, and End from one world seed.
//!
//! Players start at the vanilla world spawn of the Overworld. The Overworld has the vanilla
//! biomes, terrain, features, and structures. The Nether has its biomes, terrain, features,
//! fortresses, bastions, fossils, and ruined portals. The End has its islands, biomes, features,
//! and end cities. The structures use the vanilla templates that Scaffolding includes.
//!
//! Chunk streaming uses the configured workers for generation. Use `--release`.
//!
//! This example starts with fresh worlds. To persist generated chunks with `/pregen <radius>`,
//! use the `vanilla` example with its Anvil world storage.
//! Players join in Creative mode and can double-tap jump to fly.
//!
//! Run with `cargo run --release --features full --example world_generation -- [seed] [server.jar]`.
//! The seed is a number or text (default `Scaffolding`). A server jar is optional: pass one only to
//! use its templates in place of the built-in templates. Then in the game:
//! - `/dimension <overworld|the_nether|the_end>`: go to the spawn point of a dimension.
//! - In the End, try `/tp 1100 100 0` to fly over the outer islands.
//! - In the Nether, try `/locate biome warped_forest` or `/locate structure fortress`.
//! - `/worldgen`: show the seed, your biome, and the generator of each dimension.
//! - `/locate structure stronghold` or `/locate biome cherry_grove`: find a destination.
//! - Place a bell and run `/locate poi meeting` to find it.
//!
//! Add your Minecraft username to `operators` in `scaffolding.toml` with `op_permission_level`
//! of at least 3 and restart to see `/timings` in-game. Use `/timings report` to write an HTML report.
//! For a clickable link in local play, set `port = "8090"` and `bind_host = "127.0.0.1"` under
//! `[timings]` in `scaffolding.toml` before starting the server.

use scaffolding::command::{ArgumentType, CommandResult, argument, literal};
use scaffolding::event::PlayerPreJoin;
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::biome_name;
use scaffolding::player::gamemode::GameMode;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::vanilla::commands::locate_command;
use scaffolding::vanilla::worldgen::seed::parse_seed;
use scaffolding::vanilla::worldgen::structure::template::StructureTemplates;
use scaffolding::vanilla::{has_vanilla_terrain, vanilla_generator_with_templates};
use scaffolding::{BlockPos, GameContext, Instance, InstanceId, PlayerId, Plugin, Server, ServerConfig};
use scaffolding_example_tools::ExampleTools;
use std::path::Path;
use std::sync::Arc;

/// The default seed text, the same as one of the reference worlds of milestone 16.
const DEFAULT_SEED: &str = "Scaffolding";

struct Dimension {
	name: &'static str,
	terrain: &'static str,
	instance: InstanceId,
}

/// The dimensions and the seed, in `ctx.resources`.
struct Worlds {
	seed_text: String,
	seed: i64,
	dimensions: Vec<Dimension>,
}

impl Worlds {
	fn by_name(&self, name: &str) -> Option<&Dimension> {
		self.dimensions.iter().find(|d| d.name == name)
	}
}

struct WorldGeneration {
	seed_text: String,
	seed: i64,
	templates: Option<Arc<StructureTemplates>>,
}

impl Plugin for WorldGeneration {
	fn name(&self) -> &str {
		"world_generation"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let mut dimensions = Vec::new();
		for (name, dimension) in [("overworld", DimensionType::OVERWORLD), ("the_nether", DimensionType::THE_NETHER), ("the_end", DimensionType::THE_END)] {
			// The instance takes its spawn point from the generator: the vanilla world spawn in the
			// Overworld, and the first place to stand near 0, 0 in the Nether.
			let mut instance = Instance::new(dimension, vanilla_generator_with_templates(&dimension, self.seed, self.templates.clone()));
			instance.flat = !has_vanilla_terrain(&dimension);
			let terrain = if instance.flat {
				"flat layers"
			} else {
				"vanilla terrain, features, and structures"
			};
			dimensions.push(Dimension {
				name,
				terrain,
				instance: ctx.instances.add(instance),
			});
		}
		let start = dimensions[0].instance;
		ctx.resources.insert(Worlds {
			seed_text: self.seed_text.clone(),
			seed: self.seed,
			dimensions,
		});
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(start);
			e.game_mode = GameMode::Creative;
		});

		let names = ArgumentType::enumeration(["overworld", "the_nether", "the_end"]);
		ctx.commands.register(literal("dimension").then(argument("dimension", names).executes(|ctx, cmd| {
			let name = cmd.args.string("dimension").expect("the parse checked the argument");
			go_to_dimension(ctx, cmd.player()?, name)
		})));
		ctx.commands.register(literal("worldgen").executes(|ctx, cmd| show_info(ctx, cmd.player()?)));
		ctx.commands.register(locate_command());
	}
}

fn go_to_dimension(ctx: &mut GameContext, player: PlayerId, name: &str) -> CommandResult {
	let worlds = ctx.resources.get::<Worlds>().ok_or("The worlds are not ready")?;
	let instance = worlds.by_name(name).ok_or("Unknown dimension")?.instance;
	let spawn = ctx.instances.get(instance).ok_or("The dimension was removed")?.spawn.position();
	ctx.transfer(player, instance, spawn);
	Ok(())
}

fn show_info(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let worlds = ctx.resources.get::<Worlds>().ok_or("The worlds are not ready")?;
	let position = p.location().position;
	let block = BlockPos::new(position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
	let biome = ctx.instances.get(p.instance()).and_then(|i| i.biome(block)).and_then(biome_name).unwrap_or("unknown");
	p.send_message(format!("Seed: {} ({})", worlds.seed_text, worlds.seed));
	p.send_message(format!("Biome at {}, {}, {}: {biome}", block.x, block.y, block.z));
	for d in &worlds.dimensions {
		p.send_message(format!("{}: {}", d.name, d.terrain));
	}
	Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	let mut args = std::env::args_os().skip(1);
	let seed_text = args.next().map_or_else(|| DEFAULT_SEED.to_owned(), |seed| seed.to_string_lossy().into_owned());
	let templates = args.next().map(|jar| StructureTemplates::from_jar(Path::new(&jar)).map(Arc::new)).transpose()?;
	// An empty seed text gives a random seed in vanilla. Here it gives seed 0.
	let seed = parse_seed(&seed_text).unwrap_or(0);
	log::info!("World seed: {seed_text} ({seed})");

	Server::builder(config)
		.plugin(WorldGeneration {
			seed_text,
			seed,
			templates,
		})
		.plugin(LoggingPlugin)
		.plugin(ExampleTools)
		.build()
		.run()
		.await
}
