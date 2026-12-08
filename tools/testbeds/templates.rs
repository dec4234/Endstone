//! Manual test for map files, instance templates and schematics.
//!
//! At start, the server builds an arena template in code, writes it to `maps/arena.emap`, reads
//! the file back, and makes 50 instances from it. It logs the time of each step. If
//! `maps/arena.schem` is there, it is pasted into the template first (a Sponge schematic from
//! WorldEdit, for example).
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin templates`, then in the game (creative mode):
//! - Break and place blocks, then `/reset`: all changes go away, and the client shows it.
//! - `/arena <1-50>`: go to another copy. Changes in one copy are not in the others.
//! - `/paste <file>`: paste a schematic at your feet (air is skipped). `/reset` removes it.
//! - `/savemap <name>`: write your instance to `maps/<name>.emap`.
//! - `/where`: the arena number and the number of loaded chunks.

use log::{info, warn};
use scaffolding::command::{ArgumentType, CommandResult, argument, literal};
use scaffolding::event::{PlayerJoin, PlayerPreJoin};
use scaffolding::instance::SpawnPoint;
use scaffolding::instance::block::BlockPos;
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::schematic::{PasteOptions, Schematic};
use scaffolding::instance::template::InstanceTemplate;
use scaffolding::player::gamemode::GameMode;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{GLASS, GLOWSTONE, LIGHT_BLUE_WOOL, LIME_WOOL, ORANGE_WOOL, SMOOTH_STONE, STONE_BRICKS, WHITE_WOOL, YELLOW_WOOL};
use scaffolding::{GameContext, InstanceId, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// The arenas, kept in the context resources.
struct Arenas(Vec<InstanceId>);

/// The number of an arena (1 to 50), kept in the instance attachments.
struct ArenaNumber(usize);

const RADIUS: i32 = 40;

/// A floor with a wool pattern, a glass wall, stone brick pillars and lights.
fn build_arena() -> InstanceTemplate {
	let mut template = InstanceTemplate::new(DimensionType::OVERWORLD);
	let colors = [WHITE_WOOL, ORANGE_WOOL, LIGHT_BLUE_WOOL, YELLOW_WOOL, LIME_WOOL];
	for x in -RADIUS..=RADIUS {
		for z in -RADIUS..=RADIUS {
			template.set_block(BlockPos::new(x, 63, z), SMOOTH_STONE);
			let ring = (x.abs().max(z.abs()) / 4) as usize;
			template.set_block(BlockPos::new(x, 64, z), colors[ring % colors.len()]);
			if x.abs() == RADIUS || z.abs() == RADIUS {
				for y in 65..70 {
					template.set_block(BlockPos::new(x, y, z), GLASS);
				}
			}
			if x % 10 == 0 && z % 10 == 0 && (x, z) != (0, 0) {
				for y in 65..69 {
					template.set_block(BlockPos::new(x, y, z), STONE_BRICKS);
				}
				template.set_block(BlockPos::new(x, 69, z), GLOWSTONE);
			}
		}
	}
	template.with_spawn(SpawnPoint {
		x: 0,
		y: 65,
		z: 0,
		yaw: 0.0,
	})
}

fn load_template() -> anyhow::Result<InstanceTemplate> {
	let start = Instant::now();
	let mut template = build_arena();
	info!("Built the arena template ({} chunks) in {:?}", template.chunk_count(), start.elapsed());

	let schematic = Path::new("maps/arena.schem");
	if schematic.exists() {
		let s = Schematic::read(schematic)?;
		let (w, _, l) = s.size();
		let set = s.paste(
			&mut template,
			BlockPos::new(-(w as i32) / 2, 65, -(l as i32) / 2),
			PasteOptions {
				skip_air: true,
				use_offset: false,
			},
		);
		info!("Pasted {} ({:?}, {set} blocks, unknown: {:?})", schematic.display(), s.size(), s.unknown_blocks());
	}

	let path = Path::new("maps/arena.emap");
	let start = Instant::now();
	template.write_map(path)?;
	info!("Wrote {} ({} bytes) in {:?}", path.display(), std::fs::metadata(path)?.len(), start.elapsed());
	let start = Instant::now();
	let template = InstanceTemplate::read_map(path, DimensionType::OVERWORLD)?;
	info!("Read {} ({} chunks) in {:?}", path.display(), template.chunk_count(), start.elapsed());
	Ok(template)
}

fn arena_of(ctx: &GameContext, instance: InstanceId) -> usize {
	ctx.instances.get(instance).and_then(|i| i.get::<ArenaNumber>()).map_or(0, |n| n.0)
}

fn go(ctx: &mut GameContext, cmd: &scaffolding::CommandContext) -> CommandResult {
	let player = cmd.player()?;
	let number = cmd.args.integer("number").expect("checked by the parse") as usize;
	let target = ctx.resources.get::<Arenas>().expect("added in on_enable").0[number - 1];
	let spawn = ctx.instances.get(target).ok_or("The arena was removed")?.spawn.position();
	ctx.transfer(player, target, spawn);
	cmd.reply(ctx, format!("Moving to arena {number}"));
	Ok(())
}

fn reset(ctx: &mut GameContext, cmd: &scaffolding::CommandContext) -> CommandResult {
	let player = cmd.player()?;
	let instance = ctx.players.get(player).ok_or("You are not online")?.instance();
	let start = Instant::now();
	let changed = ctx.instances.get_mut(instance).ok_or("No instance")?.reset();
	let time = start.elapsed();
	let number = arena_of(ctx, instance);
	for p in ctx.players.in_instance(instance) {
		p.send_message(TextComponent::new(format!("Arena {number} reset: {changed} block(s) in {time:?}")).color(TextColor::Green));
	}
	Ok(())
}

fn paste(ctx: &mut GameContext, cmd: &scaffolding::CommandContext) -> CommandResult {
	let player = cmd.player()?;
	let file = cmd.args.string("file").expect("checked by the parse");
	let schematic = Schematic::read(file).map_err(|e| format!("{e:#}"))?;
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let (instance, at) = (p.instance(), p.location().position);
	let origin = BlockPos::containing(at.x, at.y, at.z);
	let start = Instant::now();
	let set = schematic.paste(
		ctx.instances.get_mut(instance).ok_or("No instance")?,
		origin,
		PasteOptions {
			skip_air: true,
			use_offset: false,
		},
	);
	cmd.reply(ctx, format!("Pasted {file}: size {:?}, {set} block(s) in {:?}", schematic.size(), start.elapsed()));
	if !schematic.unknown_blocks().is_empty() {
		cmd.reply(ctx, format!("Unknown blocks (air): {}", schematic.unknown_blocks().join(", ")));
	}
	Ok(())
}

fn save_map(ctx: &mut GameContext, cmd: &scaffolding::CommandContext) -> CommandResult {
	let player = cmd.player()?;
	let name = cmd.args.string("name").expect("checked by the parse");
	let instance = ctx.players.get(player).ok_or("You are not online")?.instance();
	let template = InstanceTemplate::from_instance(ctx.instances.get(instance).ok_or("No instance")?);
	let path = format!("maps/{name}.emap");
	template.write_map(&path).map_err(|e| format!("{e:#}"))?;
	cmd.reply(ctx, format!("Wrote {path} ({} chunks)", template.chunk_count()));
	Ok(())
}

struct Templates;

impl Plugin for Templates {
	fn name(&self) -> &str {
		"templates"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let template = match load_template() {
			Ok(t) => Arc::new(t),
			Err(e) => {
				warn!("Cannot use the map file: {e:#}. The arena is built in memory.");
				Arc::new(build_arena())
			}
		};

		let start = Instant::now();
		let arenas: Vec<InstanceId> = (1..=50)
			.map(|number| {
				let mut instance = scaffolding::Instance::from_template(template.clone());
				instance.attach(ArenaNumber(number));
				ctx.instances.add(instance)
			})
			.collect();
		info!("Made 50 instances from the template in {:?}", start.elapsed());
		let first = arenas[0];
		ctx.resources.insert(Arenas(arenas));

		ctx.commands.register(literal("arena").then(argument("number", ArgumentType::integer_range(1, 50)).executes(go)));
		ctx.commands.register(literal("reset").executes(reset));
		ctx.commands.register(literal("paste").then(argument("file", ArgumentType::Greedy).executes(paste)));
		ctx.commands.register(literal("savemap").then(argument("name", ArgumentType::Word).executes(save_map)));
		ctx.commands.register(literal("where").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let instance = ctx.players.get(player).ok_or("You are not online")?.instance();
			let loaded = ctx.instances.get(instance).map_or(0, |i| i.loaded_chunk_count());
			cmd.reply(ctx, format!("Arena {} with {loaded} loaded chunk(s)", arena_of(ctx, instance)));
			Ok(())
		}));

		ctx.events.on(move |_, join: &mut PlayerPreJoin| {
			join.set_instance(first);
			join.game_mode = GameMode::Creative;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message("Arena 1. Change some blocks, then /reset. Also /arena <1-50>, /paste <file>, /savemap <name>, /where.");
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Templates).plugin(ExampleTools::new()).plugin(LoggingPlugin).build().run().await
}
