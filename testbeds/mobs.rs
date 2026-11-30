//! Manual test for the vanilla mobs (milestone 15.4): the goal sets of the zombie, skeleton,
//! creeper, spider, cow, pig, sheep and chicken, their drops, and natural spawning. It uses
//! `MobsPlugin`, `SurvivalPlugin`, `PvpPlugin` and `DeathPlugin` from `endstone-vanilla`.
//!
//! Usage: `cargo run -p endstone-testbeds --bin mobs`, then in the game (survival mode):
//! - `/zombie`, `/skeleton`, `/creeper`, `/spider`, `/cow`, `/pig`, `/sheep`, `/chicken`, each
//!   with an optional count: the mobs 6 blocks away. Zombies and skeletons burn in the sun (use
//!   `/night`). A spider attacks only in the dark, and climbs the wall of the shelter.
//! - `/kit`: wheat, carrots, seeds, shears, a bucket, flint and steel, a sword, a bow and arrows.
//!   Hold the food: the animals follow you. Right-click two adults of one kind with their food:
//!   hearts, then a baby. Shear a sheep, milk a cow, ignite a creeper.
//! - `/babies`: two babies of each animal. They follow the adults and grow up in 20 minutes.
//! - `/night` and `/day`: the sky darkness of the mob rules (the client sky does not change).
//! - `/spawning`: natural spawning on or off (on at the start). In the day, monsters spawn only
//!   in the dark shelter east of the spawn; at night they spawn on the grass too. Creatures spawn
//!   each 20 seconds on the grass, at least 24 blocks from you.
//! - `/difficulty`: peaceful, easy, normal, hard (peaceful removes the monsters).
//! - `/mode`, `/heal`, `/count` (the mobs, the caps and the tick time) and `/clearmobs`.

use endstone::command::{ArgumentType, CommandContext, CommandResult, argument, literal};
use endstone::event::{PlayerJoin, PlayerPreJoin};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK, STONE_BRICKS, WATER};
use endstone::{BlockPos, EntityId, GameContext, Instance, InstanceId, ItemStack, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};
use endstone_vanilla::mobs::spawning::count;
use endstone_vanilla::mobs::{MobCategory, MobKind, MobRules, MobState, create_baby, spawn};
use endstone_vanilla::survival::{Difficulty, SurvivalRules};
use endstone_vanilla::{BlocksPlugin, DeathPlugin, MobsPlugin, PvpPlugin, SurvivalPlugin};

/// The top of the ground: the first block above the grass.
const TOP: i32 = -60;

fn player_position(ctx: &GameContext, cmd: &CommandContext) -> Result<(InstanceId, Vec3), endstone::CommandError> {
	let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
	Ok((p.instance(), p.position))
}

fn tell(ctx: &GameContext, cmd: &CommandContext, text: impl Into<TextComponent>) -> CommandResult {
	ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(text);
	Ok(())
}

fn spawn_ring(ctx: &mut GameContext, cmd: &CommandContext, kind: MobKind, n: usize) -> CommandResult {
	let (instance, position) = player_position(ctx, cmd)?;
	for i in 0..n {
		let angle = i as f64 / n as f64 * std::f64::consts::TAU;
		let at = Vec3::new(position.x + 6.0 * angle.cos(), TOP as f64, position.z + 6.0 * angle.sin());
		spawn(ctx, instance, kind, at).ok_or("No instance")?;
	}
	Ok(())
}

/// A dark shelter east of the spawn (x 20 to 30, z -5 to 5) with a door gap, some short grass
/// on the west side for the sheep, and a water pool in the north.
fn build(instance: &mut Instance) {
	let grass = endstone::instance::block::default_state("short_grass").expect("vanilla block");
	for x in 20..=30 {
		for z in -5..=5 {
			let wall = x == 20 || x == 30 || z == -5 || z == 5;
			let door = x == 20 && (z == 0 || z == 1);
			for y in TOP..TOP + 3 {
				if wall && !(door && y < TOP + 2) {
					instance.set_block(BlockPos::new(x, y, z), STONE_BRICKS);
				}
			}
			instance.set_block(BlockPos::new(x, TOP + 3, z), STONE_BRICKS);
		}
	}
	for x in -12..=-4 {
		for z in -4..=4 {
			instance.set_block(BlockPos::new(x, TOP, z), grass);
		}
	}
	for x in -4..=4 {
		for z in -20..=-14 {
			for y in TOP - 2..TOP {
				instance.set_block(BlockPos::new(x, y, z), WATER);
			}
		}
	}
}

struct MobsTestbed;

impl Plugin for MobsTestbed {
	fn name(&self) -> &str {
		"mobs-testbed"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		build(ctx.instances.get_mut(world).expect("just added"));

		for kind in MobKind::ALL {
			ctx.commands.register(
				literal(kind.name())
					.executes(move |ctx, cmd| spawn_ring(ctx, cmd, kind, 1))
					.then(argument("count", ArgumentType::integer_range(1, 200)).executes(move |ctx, cmd| spawn_ring(ctx, cmd, kind, cmd.args.integer("count").expect("parsed") as usize))),
			);
		}
		ctx.commands.register(literal("babies").executes(|ctx, cmd| {
			let (instance, position) = player_position(ctx, cmd)?;
			for (i, kind) in [MobKind::Cow, MobKind::Pig, MobKind::Sheep, MobKind::Chicken].into_iter().enumerate() {
				for j in 0..2 {
					let at = Vec3::new(position.x + 3.0 + j as f64, TOP as f64, position.z - 3.0 + i as f64 * 2.0);
					ctx.spawn_entity(instance, create_baby(kind, at));
				}
			}
			Ok(())
		}));
		ctx.commands.register(literal("kit").executes(|ctx, cmd| {
			let p = ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?;
			let items = [
				("wheat", 64),
				("carrot", 64),
				("wheat_seeds", 64),
				("shears", 1),
				("bucket", 1),
				("flint_and_steel", 1),
				("iron_sword", 1),
				("bow", 1),
				("arrow", 64),
			];
			for (i, (name, n)) in items.into_iter().enumerate() {
				p.inventory_mut().set(36 + i, ItemStack::of(name).map(|s| s.with_count(n)));
			}
			Ok(())
		}));
		for (name, darkness) in [("night", 11u8), ("day", 0)] {
			ctx.commands.register(literal(name).executes(move |ctx, cmd| {
				MobRules::get_mut(ctx).ok_or("No MobsPlugin")?.sky_darkness = darkness;
				tell(ctx, cmd, format!("Sky darkness {darkness}."))
			}));
		}
		ctx.commands.register(literal("spawning").executes(|ctx, cmd| {
			let rules = MobRules::get_mut(ctx).ok_or("No MobsPlugin")?;
			rules.natural_spawning = !rules.natural_spawning;
			let on = rules.natural_spawning;
			tell(ctx, cmd, format!("Natural spawning: {on}."))
		}));
		ctx.commands.register(literal("difficulty").executes(|ctx, cmd| {
			let rules = SurvivalRules::get_mut(ctx).ok_or("No SurvivalPlugin")?;
			rules.difficulty = match rules.difficulty {
				Difficulty::Peaceful => Difficulty::Easy,
				Difficulty::Easy => Difficulty::Normal,
				Difficulty::Normal => Difficulty::Hard,
				Difficulty::Hard => Difficulty::Peaceful,
			};
			let d = rules.difficulty;
			tell(ctx, cmd, format!("Difficulty: {d:?}."))
		}));
		ctx.commands.register(literal("mode").executes(|ctx, cmd| {
			let p = ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?;
			let mode = if p.game_mode == GameMode::Creative {
				GameMode::Survival
			} else {
				GameMode::Creative
			};
			p.set_game_mode(mode);
			p.send_message(format!("Game mode: {mode:?}"));
			Ok(())
		}));
		ctx.commands.register(literal("heal").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let max = ctx.players.get(player).ok_or("You are not online")?.health().max();
			ctx.heal(player, max);
			Ok(())
		}));
		ctx.commands.register(literal("count").executes(|ctx, cmd| {
			let (instance, _) = player_position(ctx, cmd)?;
			let (mean, max) = {
				let m = ctx.metrics();
				(m.mean_tick_time(), m.max_tick_time())
			};
			let mut kinds: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
			for (_, e) in ctx.entities.in_instance(instance) {
				if let Some(s) = e.get::<MobState>() {
					*kinds.entry(s.kind.name()).or_default() += 1;
				}
			}
			let rules = MobRules::get(ctx);
			let text = format!(
				"Monsters {} (cap {} for 289 chunks), creatures {} (cap {}). {:?}. Mean tick {mean:?}, longest {max:?}.",
				count(ctx, instance, MobCategory::Monster),
				rules.monster_cap,
				count(ctx, instance, MobCategory::Creature),
				rules.creature_cap,
				kinds
			);
			tell(ctx, cmd, text)
		}));
		ctx.commands.register(literal("clearmobs").executes(|ctx, cmd| {
			let ids: Vec<EntityId> = ctx.entities.iter().map(|(id, _)| id).collect();
			for id in &ids {
				ctx.remove_entity(*id);
			}
			tell(ctx, cmd, format!("Removed {} entities", ids.len()))
		}));

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.position = Some(Vec3::new(0.5, TOP as f64, 0.5));
			e.game_mode = GameMode::Survival;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message(
					TextComponent::new(
						"Mobs: /zombie /skeleton /creeper /spider /cow /pig /sheep /chicken [count], /kit, /babies, /night, /day, /spawning, /difficulty, /mode, /heal, /count, /clearmobs.",
					)
					.color(TextColor::Aqua),
				);
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config)
		.plugin(MobsTestbed)
		.plugin(SurvivalPlugin::new())
		.plugin(PvpPlugin::default())
		.plugin(DeathPlugin::new())
		.plugin(MobsPlugin::new())
		.plugin(BlocksPlugin)
		.plugin(DebugScoreboardPlugin)
		.plugin(LoggingPlugin)
		.build()
		.run()
		.await
}
