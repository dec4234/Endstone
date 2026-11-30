//! Manual test for the survival rules of `endstone-vanilla` (`SurvivalPlugin`, milestone 14.3).
//!
//! Usage: `cargo run -p endstone-testbeds --bin survival`. Players join in survival mode.
//!
//! The hazard course is north of the spawn (z -4 to -12), from west to east:
//! - A tower (x -12): climb the ladder to the top (10 blocks) and jump off. You take 7 damage
//!   (`ceil(10 - 3)`). A hay bale next to it takes 80% less. The pool at the foot stops the fall.
//! - A deep water pool (x -6): stay under water. The bubbles go down, and at 0 air you take 2
//!   drowning damage each second.
//! - Lava (x 0): 4 damage and 15 seconds of fire. Jump into the water pool to stop the fire.
//! - Fire and soul fire (x 4), a cactus (x 7), sweet berry bushes (x 9; walk through them),
//!   magma blocks (x 12; sneak on them for no damage) and a lit campfire (x 15).
//! - A low ceiling (x 18): stand up in the hole to suffocate.
//! - The void: the edge of the world is far, so use `/void` to fall out of the world.
//!
//! Commands:
//! - `/effect <name> [seconds] [level]`: give yourself an effect (tab-completion shows the
//!   names). `/clear`: remove your effects. Try regeneration, poison, wither, resistance,
//!   absorption, health_boost, fire_resistance, water_breathing, jump_boost, slow_falling,
//!   hunger and saturation.
//! - `/food <food>` and `/saturation <value>`: set your food. `/exhaustion`: show it.
//! - `/foods`: get some vanilla foods (bread, steak, golden apples, stew, honey, milk, pufferfish).
//!   Eat with full food: only golden apples work. Release the button early: no food.
//! - `/difficulty <peaceful|easy|normal|hard>`: the starvation limit and peaceful regeneration.
//! - `/hurt <amount>`: damage yourself twice in one tick, to see the hurt cooldown.
//! - `/heal`, `/survival`, `/creative`, `/void`, `/status`.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::entity::DamageSource;
use endstone::event::{EntityDamage, PlayerJoin, PlayerPreJoin};
use endstone::instance::block::default_state;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};
use endstone::{BlockPos, EntityRef, GameContext, Instance, ItemStack, PlayerId, Plugin, Priority, Server, ServerConfig, TextColor, TextComponent, Vec3};
use endstone_vanilla::effects::{self, Effect, EffectType};
use endstone_vanilla::survival::{Difficulty, SurvivalRules, environment, hunger};
use endstone_vanilla::{BlocksPlugin, DeathPlugin, SurvivalPlugin};
use log::info;

/// The top of the grass.
const GROUND: i32 = -61;

fn set(instance: &mut Instance, x: i32, y: i32, z: i32, name: &str) {
	let state = default_state(name).unwrap_or_else(|| panic!("unknown block {name}"));
	instance.set_block(BlockPos::new(x, y, z), state);
}

/// Fill a box (both corners in the box).
fn fill(instance: &mut Instance, from: (i32, i32, i32), to: (i32, i32, i32), name: &str) {
	for x in from.0.min(to.0)..=from.0.max(to.0) {
		for y in from.1.min(to.1)..=from.1.max(to.1) {
			for z in from.2.min(to.2)..=from.2.max(to.2) {
				set(instance, x, y, z, name);
			}
		}
	}
}

fn build_course(world: &mut Instance) {
	let g = GROUND;
	// The tower: 10 blocks high, with a ladder on the south side and a platform at the top.
	fill(world, (-13, g + 1, -9), (-11, g + 10, -7), "stone_bricks");
	for y in g + 1..=g + 10 {
		set(world, -12, y, -6, "ladder");
	}
	fill(world, (-14, g + 10, -10), (-10, g + 10, -6), "stone_bricks");
	set(world, -12, g + 10, -6, "ladder");
	// A hay bale east of the tower, and a water pool west of it.
	set(world, -9, g, -8, "hay_block");
	fill(world, (-16, g - 1, -9), (-15, g, -7), "water");

	// A deep pool (3 blocks of water).
	fill(world, (-7, g - 2, -10), (-5, g, -8), "water");
	// Lava (one block deep).
	fill(world, (-1, g, -9), (1, g, -8), "lava");
	// Fire and soul fire on netherrack and soul sand.
	set(world, 4, g, -8, "netherrack");
	set(world, 4, g + 1, -8, "fire");
	set(world, 5, g, -8, "soul_sand");
	set(world, 5, g + 1, -8, "soul_fire");
	// A cactus on sand.
	set(world, 7, g, -8, "sand");
	set(world, 7, g + 1, -8, "cactus");
	set(world, 7, g + 2, -8, "cactus");
	// Sweet berry bushes (age 2).
	for z in -9..=-7 {
		let bush = endstone::instance::block::with_property(default_state("sweet_berry_bush").expect("vanilla block"), "age", "2").expect("a valid age");
		world.set_block(BlockPos::new(9, g + 1, z), bush);
	}
	// Magma blocks in the ground.
	fill(world, (12, g, -9), (13, g, -7), "magma_block");
	// A lit campfire (the default state is lit).
	set(world, 15, g + 1, -8, "campfire");
	// A low ceiling: a 1 block high hole under stone. Stand up in it (or walk in sneaking and
	// stop sneaking) to suffocate.
	fill(world, (17, g + 2, -10), (19, g + 3, -6), "stone");
}

fn status(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let env = environment::env_state(ctx, player);
	let active: Vec<String> = effects::effects(ctx, player)
		.iter()
		.map(|e| format!("{} {} ({}s)", e.kind.name().trim_start_matches("minecraft:"), e.amplifier + 1, e.duration / 20))
		.collect();
	p.send_message(format!(
		"Health {:.1}/{:.0} (+{:.0}), food {}, saturation {:.1}, exhaustion {:.2}, air {}, fire {}, effects: {}",
		p.health().current(),
		p.health().max(),
		p.health().absorption(),
		p.food(),
		p.saturation(),
		hunger::exhaustion(ctx, player),
		env.air,
		env.fire_ticks,
		if active.is_empty() {
			"none".to_string()
		} else {
			active.join(", ")
		}
	));
	Ok(())
}

fn give_effect(ctx: &mut GameContext, player: PlayerId, name: &str, seconds: i32, level: i32) -> CommandResult {
	let kind = EffectType::from_name(name).ok_or("Unknown effect")?;
	let duration = if seconds <= 0 {
		effects::INFINITE
	} else {
		seconds * 20
	};
	let added = effects::add_effect(ctx, player, Effect::new(kind, duration, (level - 1).clamp(0, 255) as u8));
	let p = ctx.players.get(player).ok_or("You are not online")?;
	if added {
		p.send_message(format!("You got {name} {level}"));
	} else {
		p.send_message("You kept your stronger effect");
	}
	Ok(())
}

fn register_commands(ctx: &mut GameContext) {
	let effect_arg = || argument("name", ArgumentType::enumeration(EffectType::names().iter().copied()));
	ctx.commands.register(
		literal("effect").then(
			effect_arg().executes(|ctx, cmd| give_effect(ctx, cmd.player()?, cmd.args.string("name").expect("parsed"), 30, 1)).then(
				argument("seconds", ArgumentType::integer_range(0, 100_000))
					.executes(|ctx, cmd| give_effect(ctx, cmd.player()?, cmd.args.string("name").expect("parsed"), cmd.args.integer("seconds").expect("parsed"), 1))
					.then(argument("level", ArgumentType::integer_range(1, 255)).executes(|ctx, cmd| {
						let (name, seconds, level) = (
							cmd.args.string("name").expect("parsed").to_string(),
							cmd.args.integer("seconds").expect("parsed"),
							cmd.args.integer("level").expect("parsed"),
						);
						give_effect(ctx, cmd.player()?, &name, seconds, level)
					})),
			),
		),
	);
	ctx.commands.register(literal("clear").executes(|ctx, cmd| {
		let n = effects::clear_effects(ctx, cmd.player()?);
		ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(format!("Removed {n} effects"));
		Ok(())
	}));
	ctx.commands.register(literal("food").then(argument("food", ArgumentType::integer_range(0, 20)).executes(|ctx, cmd| {
		ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?.set_food(cmd.args.integer("food").expect("parsed"));
		Ok(())
	})));
	ctx.commands
		.register(literal("saturation").then(argument("value", ArgumentType::float_range(0.0, 20.0)).executes(|ctx, cmd| {
			ctx.players
				.get_mut(cmd.player()?)
				.ok_or("You are not online")?
				.set_saturation(cmd.args.float("value").expect("parsed") as f32);
			Ok(())
		})));
	ctx.commands.register(literal("exhaustion").executes(|ctx, cmd| {
		let player = cmd.player()?;
		let value = hunger::exhaustion(ctx, player);
		ctx.players.get(player).ok_or("You are not online")?.send_message(format!("Exhaustion: {value:.3}"));
		Ok(())
	}));
	ctx.commands.register(literal("status").executes(|ctx, cmd| status(ctx, cmd.player()?)));
	ctx.commands.register(literal("foods").executes(|ctx, cmd| {
		let p = ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?;
		for (name, count) in [
			("bread", 16),
			("cooked_beef", 16),
			("golden_apple", 4),
			("enchanted_golden_apple", 1),
			("mushroom_stew", 1),
			("honey_bottle", 2),
			("milk_bucket", 1),
			("pufferfish", 2),
			("rotten_flesh", 8),
			("dried_kelp", 16),
		] {
			if let Some(item) = ItemStack::of(name) {
				p.inventory_mut().add_item(item.with_count(count));
			}
		}
		Ok(())
	}));
	ctx.commands.register(
		literal("difficulty").then(argument("value", ArgumentType::enumeration(["peaceful", "easy", "normal", "hard"])).executes(|ctx, cmd| {
			let difficulty = match cmd.args.string("value").expect("parsed") {
				"peaceful" => Difficulty::Peaceful,
				"easy" => Difficulty::Easy,
				"hard" => Difficulty::Hard,
				_ => Difficulty::Normal,
			};
			SurvivalRules::get_mut(ctx).ok_or("The survival plugin is not enabled")?.difficulty = difficulty;
			ctx.players.broadcast(format!("Difficulty: {difficulty:?}"));
			Ok(())
		})),
	);
	ctx.commands
		.register(literal("hurt").then(argument("amount", ArgumentType::float_range(0.0, 1000.0)).executes(|ctx, cmd| {
			let player = cmd.player()?;
			let amount = cmd.args.float("amount").expect("parsed") as f32;
			let first = ctx.damage(player, amount, DamageSource::generic());
			let second = ctx.damage(player, amount, DamageSource::generic());
			ctx.players
				.get(player)
				.ok_or("You are not online")?
				.send_message(format!("Two hits of {amount}: {first:?} and {second:?} (the second is in the hurt cooldown)"));
			Ok(())
		})));
	ctx.commands.register(literal("heal").executes(|ctx, cmd| {
		ctx.heal(cmd.player()?, 1000.0).ok_or("You are dead")?;
		Ok(())
	}));
	ctx.commands.register(literal("survival").executes(|ctx, cmd| {
		ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?.set_game_mode(GameMode::Survival);
		Ok(())
	}));
	ctx.commands.register(literal("creative").executes(|ctx, cmd| {
		ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?.set_game_mode(GameMode::Creative);
		Ok(())
	}));
	ctx.commands.register(literal("void").executes(|ctx, cmd| {
		let player = cmd.player()?;
		let p = ctx.players.get(player).ok_or("You are not online")?;
		let instance = p.instance();
		ctx.transfer(player, instance, Vec3::new(0.5, -140.0, 0.5));
		Ok(())
	}));
}

struct Survival;

impl Plugin for Survival {
	fn name(&self) -> &str {
		"survival-testbed"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		build_course(ctx.instances.get_mut(world).expect("just added"));
		register_commands(ctx);

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.game_mode = GameMode::Survival;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message(TextComponent::new("The hazard course is north (z -4 to -12). Climb the tower and jump.").color(TextColor::Aqua));
				p.send_message(TextComponent::new("Try /effect, /clear, /foods, /food, /saturation, /exhaustion, /difficulty, /hurt, /status and /void.").color(TextColor::Aqua));
			}
		});
		// Show each damage that a player takes.
		ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
			let EntityRef::Player(player) = e.target else { return };
			let name = ctx.damage_types.name(e.source.damage_type).unwrap_or_default();
			if let Some(p) = ctx.players.get(player) {
				p.send_action_bar(TextComponent::new(format!("{} damage: {:.2}", name.trim_start_matches("minecraft:"), e.amount)).color(TextColor::Red));
				info!("{} took {:.2} {name} damage", p.name, e.amount);
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config)
		.plugin(Survival)
		.plugin(SurvivalPlugin::new())
		.plugin(DeathPlugin::new())
		.plugin(BlocksPlugin)
		.plugin(DebugScoreboardPlugin)
		.plugin(LoggingPlugin)
		.build()
		.run()
		.await
}
