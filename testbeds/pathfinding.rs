//! Manual test for pathfinding (milestone 15.1).
//!
//! Usage: `cargo run -p endstone-testbeds --bin pathfinding`, then in the game (creative mode):
//! - East of the spawn (x 5 to 35, z 5 to 35) is a maze with walls of 3 blocks. West of the spawn
//!   (x -6 to -30) is a course: a step of one block, slabs up to a platform, a fall of 3, a strip
//!   of lava with a bridge, and a wall with an oak door.
//! - `/mobs [count]`: spawn `count` zombies (200 by default) in the maze. Each zombie has a
//!   `Navigator` and follows the nearest player. They must go around the walls, never walk through
//!   a block, and jump only one block. Watch `/paths`: the tick must stay below 50 ms.
//! - `/course`: spawn 5 zombies at the start of the course. Stand at the end (x = -30): the
//!   zombies jump the step, walk up the slabs, use the bridge (not the lava), and open the door.
//! - `/stay`: the zombies go to your position now and stay there (on again: follow you).
//! - `/paths`: the tick time, the searches that wait or run off the game thread, and the nodes
//!   of the last tick. `/budget <nodes>`: the path budget of the instance for each tick.
//! - Put a block on the way of a zombie: it searches again. Break a maze wall: the zombies use
//!   the new way.
//! - `/clearmobs`: remove all zombies.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::entity::path::{NodeKind, wants_jump};
use endstone::entity::{Navigator, Physics};
use endstone::event::{PlayerJoin, PlayerPreJoin};
use endstone::instance::block::{block_name, property, with_property};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{AIR, BEDROCK, DIRT, GRASS_BLOCK, LAVA, OAK_DOOR, OAK_PLANKS, OAK_SLAB, STONE, STONE_BRICKS};
use endstone::{BlockPos, Entity, EntityBehavior, EntityId, EntityType, GameContext, Instance, InstanceId, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};

/// The top of the ground: the first block above the grass.
const TOP: i32 = -60;
/// The number of maze cells on each side.
const CELLS: i32 = 15;
const MAZE_X: i32 = 5;
const MAZE_Z: i32 = 5;
/// The walk speed of the zombies, in blocks for each tick.
const SPEED: f64 = 0.18;

/// Where the zombies go.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
	Follow,
	Stay(Vec3),
}

struct Settings {
	mode: Mode,
}

/// Follow the nearest player with a navigator, and walk to the next node with physics. This is
/// a simple mover for the test: milestone 15.2 adds the move, look and jump controls.
struct Follower {
	nav: Navigator,
}

impl EntityBehavior for Follower {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		let Some(e) = ctx.entities.get(entity) else { return };
		let (position, instance) = (e.position(), e.instance());
		let goal = match ctx.resources.get::<Settings>().map(|s| s.mode) {
			Some(Mode::Stay(goal)) => Some(goal),
			_ => ctx
				.players
				.iter()
				.filter(|(_, p)| p.instance() == instance)
				.map(|(_, p)| p.position)
				.min_by(|a, b| distance_sq(*a, position).total_cmp(&distance_sq(*b, position))),
		};
		match goal {
			Some(goal) => self.nav.set_goal(goal),
			None => self.nav.stop(),
		}
		let target = self.nav.tick(ctx, entity);
		let next = self.nav.next_node().copied();
		if let Some(node) = next
			&& node.kind == NodeKind::Door
		{
			open_door(ctx, instance, node.pos, position);
		}

		let wants_jump = match (target, ctx.instances.get(instance)) {
			(Some(t), Some(inst)) => wants_jump(inst, position, t, &self.nav.options),
			_ => false,
		};

		let Some(e) = ctx.entities.get_mut(entity) else { return };
		let v = e.velocity();
		let Some(t) = target else {
			e.set_velocity(Vec3::new(0.0, v.y, 0.0));
			return;
		};
		let (dx, dz) = (t.x - position.x, t.z - position.z);
		let d = (dx * dx + dz * dz).sqrt();
		if d < 1e-3 {
			return;
		}
		let speed = SPEED.min(d);
		let vy = if e.on_ground() && wants_jump {
			0.42
		} else {
			v.y
		};
		e.set_velocity(Vec3::new(dx / d * speed, vy, dz / d * speed));
		let yaw = (-dx).atan2(dz).to_degrees() as f32;
		e.set_rotation(yaw, 0.0);
		e.set_head_yaw(yaw);
	}
}

fn distance_sq(a: Vec3, b: Vec3) -> f64 {
	(a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)
}

/// Open the two halves of a closed door when the zombie is near it.
fn open_door(ctx: &mut GameContext, instance: InstanceId, pos: BlockPos, position: Vec3) {
	let center = Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
	if distance_sq(center, position) > 2.5 * 2.5 {
		return;
	}
	let Some(inst) = ctx.instances.get_mut(instance) else { return };
	for y in [pos.y, pos.y + 1] {
		let at = BlockPos::new(pos.x, y, pos.z);
		if let Some(state) = inst.get_block(at)
			&& block_name(state).is_some_and(|n| n.ends_with("_door"))
			&& property(state, "open") == Some("false")
			&& let Some(open) = with_property(state, "open", "true")
		{
			inst.set_block(at, open);
		}
	}
}

fn zombie(position: Vec3) -> Entity {
	let ty = EntityType::from_name("zombie").expect("vanilla type");
	let physics = Physics::for_type(ty);
	let mut nav = Navigator::for_type(ty);
	nav.options.open_doors = true;
	nav.options.reach = 1.5;
	Entity::new(ty, position).with_physics(physics).with_behavior(Follower {
		nav,
	})
}

fn set_box(instance: &mut Instance, from: BlockPos, to: BlockPos, state: i32) {
	for x in from.x..=to.x {
		for y in from.y..=to.y {
			for z in from.z..=to.z {
				instance.set_block(BlockPos::new(x, y, z), state);
			}
		}
	}
}

/// A depth-first maze of `CELLS` x `CELLS` cells with walls of 3 blocks. Returns the cell
/// centers.
fn build_maze(instance: &mut Instance, seed: u64) -> Vec<Vec3> {
	let size = 2 * CELLS;
	set_box(instance, BlockPos::new(MAZE_X, TOP, MAZE_Z), BlockPos::new(MAZE_X + size, TOP + 2, MAZE_Z + size), STONE_BRICKS);
	let mut seed = seed | 1;
	let mut random = move |n: usize| {
		seed ^= seed << 13;
		seed ^= seed >> 7;
		seed ^= seed << 17;
		(seed % n as u64) as usize
	};
	let mut seen = vec![false; (CELLS * CELLS) as usize];
	let mut stack = vec![(0, 0)];
	seen[0] = true;
	let cell = |cx: i32, cz: i32| BlockPos::new(MAZE_X + 2 * cx + 1, TOP, MAZE_Z + 2 * cz + 1);
	set_box(instance, cell(0, 0), cell(0, 0).offset(0, 2, 0), AIR);
	while let Some(&(cx, cz)) = stack.last() {
		let next: Vec<(i32, i32)> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
			.into_iter()
			.map(|(dx, dz)| (cx + dx, cz + dz))
			.filter(|&(x, z)| (0..CELLS).contains(&x) && (0..CELLS).contains(&z) && !seen[(x * CELLS + z) as usize])
			.collect();
		if next.is_empty() {
			stack.pop();
			continue;
		}
		let (nx, nz) = next[random(next.len())];
		seen[(nx * CELLS + nz) as usize] = true;
		let (a, b) = (cell(cx, cz), cell(nx, nz));
		let wall = BlockPos::new((a.x + b.x) / 2, TOP, (a.z + b.z) / 2);
		set_box(instance, wall, wall.offset(0, 2, 0), AIR);
		set_box(instance, b, b.offset(0, 2, 0), AIR);
		stack.push((nx, nz));
	}
	// Doors in the outer wall, in the middle of each side.
	let mid = MAZE_Z + CELLS / 2 * 2 + 1;
	set_box(instance, BlockPos::new(MAZE_X, TOP, mid), BlockPos::new(MAZE_X, TOP + 1, mid), AIR);
	set_box(instance, BlockPos::new(MAZE_X + size, TOP, mid), BlockPos::new(MAZE_X + size, TOP + 1, mid), AIR);
	(0..CELLS)
		.flat_map(|x| (0..CELLS).map(move |z| (x, z)))
		.map(|(x, z)| cell(x, z))
		.map(|p| Vec3::new(p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5))
		.collect()
}

/// The course west of the spawn, from x = -6 to x = -30, at z -3 to 3.
fn build_course(instance: &mut Instance) {
	let (z0, z1) = (-3, 3);
	// A step of one block at x = -8.
	set_box(instance, BlockPos::new(-8, TOP, z0), BlockPos::new(-8, TOP, z1), STONE);
	// Slabs and blocks up to a platform 3 high (x -15 and -16): a slab, one block, one block and a
	// slab, two blocks, then a jump to the platform.
	set_box(instance, BlockPos::new(-11, TOP, z0), BlockPos::new(-11, TOP, z1), OAK_SLAB);
	set_box(instance, BlockPos::new(-13, TOP, z0), BlockPos::new(-12, TOP, z1), STONE);
	set_box(instance, BlockPos::new(-13, TOP + 1, z0), BlockPos::new(-13, TOP + 1, z1), OAK_SLAB);
	set_box(instance, BlockPos::new(-14, TOP, z0), BlockPos::new(-14, TOP + 1, z1), STONE);
	set_box(instance, BlockPos::new(-16, TOP, z0), BlockPos::new(-15, TOP + 2, z1), STONE);
	// The zombies fall 3 blocks at x = -17. Then a strip of lava at x -19 and -18, with a stone
	// bridge at z = 3.
	set_box(instance, BlockPos::new(-19, TOP - 1, z0), BlockPos::new(-18, TOP - 1, z1 - 1), LAVA);
	// Walls on the sides of the course, so that the zombies cannot walk around it.
	set_box(instance, BlockPos::new(-30, TOP, z0 - 1), BlockPos::new(-6, TOP + 5, z0 - 1), STONE_BRICKS);
	set_box(instance, BlockPos::new(-30, TOP, z1 + 1), BlockPos::new(-6, TOP + 5, z1 + 1), STONE_BRICKS);
	// A wall with an oak door at x = -23.
	set_box(instance, BlockPos::new(-23, TOP, z0), BlockPos::new(-23, TOP + 3, z1), OAK_PLANKS);
	let door = with_property(OAK_DOOR, "facing", "west").expect("a door property");
	instance.set_block(BlockPos::new(-23, TOP, 0), door);
	instance.set_block(BlockPos::new(-23, TOP + 1, 0), with_property(door, "half", "upper").expect("a door property"));
}

fn spawn_mobs(ctx: &mut GameContext, world: InstanceId, cells: &[Vec3], count: usize) -> CommandResult {
	for i in 0..count {
		let at = cells[(i * 37) % cells.len()];
		ctx.spawn_entity(world, zombie(at)).ok_or("The instance does not exist")?;
	}
	ctx.players
		.broadcast(TextComponent::new(format!("{count} zombies in the maze. Use /paths to see the tick time.")).color(TextColor::Aqua));
	Ok(())
}

struct Pathfinding;

impl Plugin for Pathfinding {
	fn name(&self) -> &str {
		"pathfinding"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		let inst = ctx.instances.get_mut(world).expect("just added");
		let cells = build_maze(inst, 0x2545_f491_4f6c_dd1d);
		build_course(inst);
		ctx.resources.insert(Settings {
			mode: Mode::Follow,
		});

		let maze_cells = cells.clone();
		ctx.commands.register(
			literal("mobs").executes(move |ctx, _| spawn_mobs(ctx, world, &maze_cells, 200)).then(
				argument("count", ArgumentType::integer_range(1, 1000)).executes(move |ctx, cmd| spawn_mobs(ctx, world, &cells, cmd.args.integer("count").expect("checked by the parse") as usize)),
			),
		);
		ctx.commands.register(literal("course").executes(move |ctx, _| {
			for i in 0..5 {
				ctx.spawn_entity(world, zombie(Vec3::new(-6.5, TOP as f64, -2.5 + i as f64))).ok_or("The instance does not exist")?;
			}
			Ok(())
		}));
		ctx.commands.register(literal("stay").executes(|ctx, cmd| {
			let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
			let position = p.position;
			let settings = ctx.resources.get_or_insert_with(|| Settings {
				mode: Mode::Follow,
			});
			settings.mode = match settings.mode {
				Mode::Follow => Mode::Stay(position),
				Mode::Stay(_) => Mode::Follow,
			};
			let text = match settings.mode {
				Mode::Follow => "The zombies follow the nearest player.",
				Mode::Stay(_) => "The zombies go to this position and stay.",
			};
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(text);
			Ok(())
		}));
		ctx.commands.register(literal("paths").executes(move |ctx, cmd| {
			let m = ctx.metrics();
			let budget = ctx.instances.get(world).map_or(0, |i| i.path_budget());
			let text = format!(
				"Mean tick {:?}, longest {:?}, TPS {:.1}. {} entities. Searches: {} queued, {} off the game thread. Nodes in the last tick: {} (budget {budget}).",
				m.mean_tick_time(),
				m.max_tick_time(),
				m.tps().unwrap_or(20.0),
				ctx.entities.len(),
				ctx.paths.pending() - ctx.paths.running_async(),
				ctx.paths.running_async(),
				ctx.paths.nodes_last_tick(),
			);
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(text);
			Ok(())
		}));
		ctx.commands
			.register(literal("budget").then(argument("nodes", ArgumentType::integer_range(1, 1_000_000)).executes(move |ctx, cmd| {
				let nodes = cmd.args.integer("nodes").expect("checked by the parse") as usize;
				ctx.instances.get_mut(world).ok_or("No instance")?.set_path_budget(nodes);
				ctx.players
					.get(cmd.player()?)
					.ok_or("You are not online")?
					.send_message(format!("Path budget: {nodes} nodes for each tick"));
				Ok(())
			})));
		ctx.commands.register(literal("clearmobs").executes(|ctx, cmd| {
			let ids: Vec<EntityId> = ctx.entities.iter().map(|(id, _)| id).collect();
			for id in &ids {
				ctx.remove_entity(*id);
			}
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(format!("Removed {} entities", ids.len()));
			Ok(())
		}));

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.position = Some(Vec3::new(0.5, TOP as f64, 0.5));
			e.game_mode = GameMode::Creative;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message(TextComponent::new("Maze: east (x 5 to 35). Course: west (x -6 to -30).").color(TextColor::Aqua));
				p.send_message(TextComponent::new("Try /mobs, /course, /stay, /paths, /budget and /clearmobs.").color(TextColor::Aqua));
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(DebugScoreboardPlugin).plugin(Pathfinding).plugin(LoggingPlugin).build().run().await
}
