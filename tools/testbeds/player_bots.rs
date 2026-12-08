//! Load test with server-side player NPCs walking, jumping, sneaking, sprinting and swinging.
//!
//! Run with `cargo run --release -p scaffolding-testbeds --bin player_bots` and join the server to fly over the
//! crowd in creative mode. The Scaffolding Debug sidebar shows the server's TPS, tick time, RAM
//! and CPU usage. The server starts with 1,024 bots. Use `/bots <count>` in game or
//! `bots <count>` in the server console to set the count from 0 to 16,384.

use std::f64::consts::TAU;

use scaffolding::command::{ArgumentType, argument, literal};
use scaffolding::entity::meta::{EntityFlag, Pose};
use scaffolding::event::PlayerPreJoin;
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::player::gamemode::GameMode;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use scaffolding::{Entity, EntityBehavior, EntityId, EntityProfile, EntityType, GameContext, Hand, Instance, InstanceId, Plugin, Server, ServerConfig, Vec3};
use scaffolding_example_tools::ExampleTools;

const GRID_SIDE: usize = 32;
const BOTS_PER_GRID: usize = GRID_SIDE * GRID_SIDE;
const GRID_OFFSETS: [f64; 4] = [0.0, 1.0, -1.0, 2.0];
const MAX_BOTS: i32 = (BOTS_PER_GRID * GRID_OFFSETS.len() * GRID_OFFSETS.len()) as i32;
const SPACING: f64 = 6.0;
const GROUND_Y: f64 = -60.0;
const WALK_RADIUS: f64 = 2.5;
const CYCLE_TICKS: usize = 120;
const JUMP_TICKS: usize = 12;

struct BotWalk {
	center: Vec3,
	angle: f64,
	phase: usize,
}

impl EntityBehavior for BotWalk {
	fn tick(&mut self, ctx: &mut GameContext, id: EntityId) {
		let Some(bot) = ctx.entities.get_mut(id) else { return };
		self.phase = (self.phase + 1) % CYCLE_TICKS;
		let sneaking = (60..80).contains(&self.phase);
		let sprinting = self.phase < 24;
		let speed = match (sneaking, sprinting) {
			(true, _) => 0.03,
			(_, true) => 0.12,
			_ => 0.08,
		};
		self.angle = (self.angle + speed) % TAU;

		// A parabolic jump reaches its peak halfway through the jump window.
		let progress = (self.phase as f64 / JUMP_TICKS as f64).min(1.0);
		let height = 4.0 * 1.25 * progress * (1.0 - progress);
		bot.set_position(Vec3::new(
			self.center.x + WALK_RADIUS * self.angle.cos(),
			self.center.y + height,
			self.center.z + WALK_RADIUS * self.angle.sin(),
		));
		let yaw = self.angle.to_degrees() as f32;
		bot.set_rotation(yaw, 0.0);
		bot.set_head_yaw(yaw);
		bot.set_on_ground(height == 0.0);

		let metadata = bot.metadata_mut();
		metadata.set_flag(EntityFlag::SNEAKING, sneaking);
		metadata.set_flag(EntityFlag::SPRINTING, sprinting);
		metadata.set_pose(if sneaking {
			Pose::Sneaking
		} else {
			Pose::Standing
		});
		if self.phase == 95 {
			bot.swing(Hand::Main);
		}
	}
}

struct BotCrowd {
	world: InstanceId,
	bots: Vec<EntityId>,
}

impl BotCrowd {
	fn resize(&mut self, ctx: &mut GameContext, count: usize) {
		for bot in self.bots.drain(count.min(self.bots.len())..) {
			ctx.remove_entity(bot);
		}

		for index in self.bots.len()..count {
			// Fill the central grid first, then add adjacent grids without moving existing bots.
			let grid = index / BOTS_PER_GRID;
			let cell = index % BOTS_PER_GRID;
			let x = cell % GRID_SIDE;
			let z = cell / GRID_SIDE;
			let grid_x = GRID_OFFSETS[grid % GRID_OFFSETS.len()];
			let grid_z = GRID_OFFSETS[grid / GRID_OFFSETS.len()];
			let cell_center = |cell, grid_offset| (cell as f64 + 0.5 + (grid_offset - 0.5) * GRID_SIDE as f64) * SPACING;
			let center = Vec3::new(cell_center(x, grid_x), GROUND_Y, cell_center(z, grid_z));
			let bot = Entity::new(EntityType::player(), Vec3::new(center.x + WALK_RADIUS, center.y, center.z))
				.with_profile(EntityProfile::new(format!("Bot{:04}", index + 1)))
				.with_behavior(BotWalk {
					center,
					angle: 0.0,
					phase: index * 17 % CYCLE_TICKS,
				});
			self.bots.push(ctx.spawn_entity(self.world, bot).expect("the instance exists"));
		}
	}
}

struct PlayerBots;

impl Plugin for PlayerBots {
	fn name(&self) -> &str {
		"player_bots"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, event: &mut PlayerPreJoin| {
			event.set_instance(world);
			event.position = Some(Vec3::new(0.5, GROUND_Y + 12.0, -12.5));
			event.rotation = Some((0.0, 35.0));
			event.game_mode = GameMode::Creative;
		});

		let mut crowd = BotCrowd {
			world,
			bots: Vec::new(),
		};
		crowd.resize(ctx, BOTS_PER_GRID);
		ctx.resources.insert(crowd);
		log::info!("Spawned {BOTS_PER_GRID} player bots");

		ctx.commands
			.register(literal("bots").then(argument("count", ArgumentType::integer_range(0, MAX_BOTS)).executes(|ctx, cmd| {
				let count = cmd.args.integer("count").expect("the parser checked the bot count") as usize;
				let mut crowd = ctx.resources.remove::<BotCrowd>().expect("the bot crowd is initialized");
				crowd.resize(ctx, count);
				ctx.resources.insert(crowd);
				cmd.reply(ctx, format!("Bot count set to {count}."));
				Ok(())
			})));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(PlayerBots).plugin(ExampleTools::new()).build().run().await
}
