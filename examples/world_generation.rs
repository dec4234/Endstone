//! Vanilla world generation: one instance for each vanilla dimension, made by the vanilla
//! generators of `endstone-vanilla` from one world seed.
//!
//! `endstone_vanilla::vanilla_generator` gives the vanilla terrain for each dimension that
//! Endstone can generate, and flat layers for the others. This example shows each dimension
//! through that function, so a dimension gets its vanilla terrain here when Endstone adds it.
//! Now the End has its vanilla terrain: the main island, the outer islands after 1000 blocks,
//! and the five End biomes. The features (spikes, chorus plants) and structures come later.
//!
//! The example does not save the worlds, so each start shows the generator output.
//! Players join in Creative mode and can double-tap jump to fly.
//!
//! Run: `cargo run --example world_generation -- [seed]`. The seed is a number or a text, as the
//! vanilla `level-seed` (the default is `Endstone`). Then in the game:
//! - `/dimension <overworld|the_nether|the_end>`: go to the spawn point of a dimension.
//! - `/goto <x> <z>`: go to the surface at a block column of your dimension. In the End, try
//!   `/goto 1100 0` for the outer islands.
//! - `/worldgen`: show the seed, your biome, and the generator of each dimension.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::event::PlayerPreJoin;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{ChunkGenerator, biome_name};
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::{BlockPos, GameContext, Instance, InstanceId, PlayerId, Plugin, Server, ServerConfig, Vec3};
use endstone_vanilla::worldgen::seed::parse_seed;
use endstone_vanilla::{has_vanilla_terrain, vanilla_generator};

/// The default seed text, the same as one of the reference worlds of milestone 16.
const DEFAULT_SEED: &str = "Endstone";

/// One vanilla dimension: its name for `/dimension`, its instance, and a second copy of its
/// generator, to find the surface for `/goto`.
struct Dimension {
	name: &'static str,
	dimension: DimensionType,
	instance: InstanceId,
	generator: Box<dyn ChunkGenerator>,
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

	fn by_instance(&self, instance: InstanceId) -> Option<&Dimension> {
		self.dimensions.iter().find(|d| d.instance == instance)
	}
}

struct WorldGeneration {
	seed_text: String,
	seed: i64,
}

impl Plugin for WorldGeneration {
	fn name(&self) -> &str {
		"world_generation"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let mut dimensions = Vec::new();
		for (name, dimension) in [("overworld", DimensionType::OVERWORLD), ("the_nether", DimensionType::THE_NETHER), ("the_end", DimensionType::THE_END)] {
			let mut instance = Instance::new(dimension, vanilla_generator(&dimension, self.seed));
			// A flat world horizon only for the dimensions that still use flat layers.
			instance.flat = !has_vanilla_terrain(&dimension);
			dimensions.push(Dimension {
				name,
				dimension,
				instance: ctx.instances.add(instance),
				generator: vanilla_generator(&dimension, self.seed),
			});
		}
		// New players start in the End, the dimension with vanilla terrain now.
		let start = dimensions.iter().find(|d| has_vanilla_terrain(&d.dimension)).unwrap_or(&dimensions[0]).instance;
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
		ctx.commands.register(
			literal("goto").then(argument("x", ArgumentType::integer()).then(argument("z", ArgumentType::integer()).executes(|ctx, cmd| {
				let x = cmd.args.integer("x").expect("the parse checked the argument");
				let z = cmd.args.integer("z").expect("the parse checked the argument");
				go_to_column(ctx, cmd.player()?, x, z)
			}))),
		);
		ctx.commands.register(literal("worldgen").executes(|ctx, cmd| show_info(ctx, cmd.player()?)));
	}
}

fn go_to_dimension(ctx: &mut GameContext, player: PlayerId, name: &str) -> CommandResult {
	let worlds = ctx.resources.get::<Worlds>().ok_or("The worlds are not ready")?;
	let instance = worlds.by_name(name).ok_or("Unknown dimension")?.instance;
	let spawn = ctx.instances.get(instance).ok_or("The dimension was removed")?.spawn.position();
	ctx.transfer(player, instance, spawn);
	Ok(())
}

fn go_to_column(ctx: &mut GameContext, player: PlayerId, x: i32, z: i32) -> CommandResult {
	let instance = ctx.players.get(player).ok_or("You are not online")?.instance();
	let worlds = ctx.resources.get::<Worlds>().ok_or("The worlds are not ready")?;
	let dimension = worlds.by_instance(instance).ok_or("You are not in a vanilla dimension")?;
	// The generator gives the first free block above the ground (or a Y over the void).
	let y = dimension.generator.surface_y(x, z);
	ctx.transfer(player, instance, Vec3::new(x as f64 + 0.5, y as f64, z as f64 + 0.5));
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
		let kind = if has_vanilla_terrain(&d.dimension) {
			"vanilla terrain"
		} else {
			"flat layers (no vanilla terrain yet)"
		};
		p.send_message(format!("{}: {kind}", d.name));
	}
	Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	let seed_text = std::env::args().nth(1).unwrap_or_else(|| DEFAULT_SEED.to_string());
	// An empty seed text gives a random seed in vanilla. Here it gives seed 0.
	let seed = parse_seed(&seed_text).unwrap_or(0);
	log::info!("World seed: {seed_text} ({seed})");

	Server::builder(config)
		.plugin(WorldGeneration {
			seed_text,
			seed,
		})
		.plugin(LoggingPlugin)
		.plugin(DebugScoreboardPlugin)
		.build()
		.run()
		.await
}
