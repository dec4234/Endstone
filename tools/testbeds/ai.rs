//! Manual test for entity AI (milestones 15.2 and 15.3): goals, the controls, and the standard
//! goals. It uses `SurvivalPlugin` and `PvpPlugin` from `scaffolding-vanilla`, so that you can hit
//! the mobs and they can hurt you.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin ai`, then in the game (survival mode):
//! - Three guides stand in front of spawn. "Guide" keeps its body facing spawn, "TurningGuide"
//!   turns to follow the nearest player, and "PersonalGuide" faces each nearby viewer on their own
//!   client. Leave their range to see their idle facing. Right-click any of them for help.
//! - "Shop" (a `PlayerNpc`, milestone 15.5) has the skin of the Mojang account "Notch" (the
//!   server must reach the Mojang API). It looks at the nearest player, it is not in the tab
//!   list, and a right or left click opens a menu. Hits do not hurt it.
//! - "Banker" has a text display name tag with two colored lines, and "Guard" has the team prefix
//!   "[Guard]" and a suffix (milestone 15, `NpcNameTag`). Walk around them: the tags stay above
//!   their heads.
//! - A pool south of spawn and a stone tower with a ladder west of spawn (milestone 15):
//!   `/fish` makes a cod in the pool that follows you while you swim, `/swimmer` a villager that
//!   swims across the pool after you, `/bee` a bee that flies after you (also over the tower),
//!   and `/climber` a villager that climbs the ladder after you. The server log shows each target
//!   change of a mob (`MobTargetChange`).
//! - `/zombies [count]`: hostile zombies 12 blocks away. They stroll and look around until they
//!   see you, then they walk to you and hit you once a second (3 damage and knockback). Hit one:
//!   the zombies near it attack you too. Go behind a wall: after 3 seconds they forget you.
//! - `/skeletons [count]`: skeletons that keep a distance of 10 blocks and throw snowballs at you
//!   (2 damage).
//! - `/pet`: a wolf that follows you. Walk away more than 5 blocks: it follows. Run or fly more
//!   than 16 blocks away: it teleports to you.
//! - `/pen`: a pen of 9 x 9 blocks with 5 sheep that stroll and never leave it, and 5 chickens
//!   outside that run from you (in survival mode).
//! - `/come`: all mobs walk to your position now, then swing an arm and say so in the chat.
//! - `/mode`: creative or survival mode. Mobs do not attack a player in creative mode.
//! - `/heal`, `/ai` (the tick time, the mobs and their goals) and `/clearmobs`.

use scaffolding::command::{ArgumentType, CommandContext, CommandResult, argument, literal};
use scaffolding::entity::ai::Float;
use scaffolding::entity::ai::{
	Ai, AiBehavior, Flee, Follow, HurtByTarget, LookAtPlayer, MeleeAttack, MoveTo, NearestAttackableTarget, RandomLookAround, RandomStroll, RangedAttack, TargetFilter, bounding_box, eye_position,
};
use scaffolding::entity::damage::{DamageSource, DamageType};
use scaffolding::entity::npc::NpcNameTag;
use scaffolding::entity::{Aabb, Physics};
use scaffolding::event::{MobTargetChange, PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::player::gamemode::GameMode;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK, LADDER, OAK_FENCE, STONE_BRICKS, WATER};
use scaffolding::vanilla::{PvpPlugin, SurvivalPlugin};
use scaffolding::{
	BlockPos, Entity, EntityBehavior, EntityId, EntityProfile, EntityRef, EntityType, GameContext, Hand, Instance, InstanceId, ItemStack, Menu, PerViewerFacing, PlayerNpc, Plugin, Server,
	ServerConfig, TextColor, TextComponent, Vec3,
};
use scaffolding_example_tools::ExampleTools;

/// The top of the ground: the first block above the grass.
const TOP: i32 = -60;

fn ty(name: &str) -> EntityType {
	EntityType::from_name(name).expect("vanilla type")
}

fn player_position(ctx: &GameContext, cmd: &CommandContext) -> Result<(InstanceId, Vec3, f32), scaffolding::CommandError> {
	let p = ctx.players.get(cmd.player()?).ok_or("You are not online")?;
	Ok((p.instance(), p.position, p.yaw))
}

/// `count` points on a circle of `radius` around a position.
fn around(center: Vec3, radius: f64, count: usize) -> impl Iterator<Item = Vec3> {
	(0..count).map(move |i| {
		let angle = i as f64 / count as f64 * std::f64::consts::TAU;
		Vec3::new(center.x + radius * angle.cos(), center.y, center.z + radius * angle.sin())
	})
}

fn zombie(position: Vec3) -> Entity {
	let ai = AiBehavior::new(ty("zombie"))
		.goal(2, MeleeAttack::new(1.0, 3.0))
		.goal(7, RandomStroll::new(1.0))
		.goal(8, LookAtPlayer::new(8.0))
		.goal(8, RandomLookAround::new())
		.target_goal(1, HurtByTarget::new().alerting_others())
		.target_goal(2, NearestAttackableTarget::players(35.0));
	Entity::new(ty("zombie"), position).with_ai(ai)
}

/// A snowball that hurts the first player or living entity that it hits (not its owner).
struct Snowball {
	owner: EntityId,
	age: u32,
}

impl EntityBehavior for Snowball {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.age += 1;
		let Some(e) = ctx.entities.get(entity) else { return };
		let (position, instance, velocity, stopped) = (e.position(), e.instance(), e.velocity(), e.on_ground() || e.physics().is_some_and(|p| p.collided_horizontally()));
		if self.age > 100 || (self.age > 1 && stopped) {
			ctx.remove_entity(entity);
			return;
		}
		// The way of this tick, in 4 steps.
		let hit = ctx.instances.get(instance).and_then(|inst| {
			inst.entity_grid()
				.near(scaffolding::ChunkPos::new((position.x.floor() as i32) >> 4, (position.z.floor() as i32) >> 4), 1)
				.filter(|other| *other != EntityRef::Entity(entity) && *other != EntityRef::Entity(self.owner))
				.find(|other| {
					let Some(b) = bounding_box(ctx, *other) else { return false };
					let b = Aabb::new(Vec3::new(b.min.x - 0.3, b.min.y - 0.3, b.min.z - 0.3), Vec3::new(b.max.x + 0.3, b.max.y + 0.3, b.max.z + 0.3));
					(0..=4).any(|i| {
						let t = i as f64 / 4.0;
						let p = Vec3::new(position.x + velocity.x * t, position.y + velocity.y * t, position.z + velocity.z * t);
						p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y && p.z >= b.min.z && p.z <= b.max.z
					})
				})
		});
		if let Some(target) = hit {
			ctx.damage(target, 2.0, DamageSource::indirect(DamageType::MOB_PROJECTILE, entity, Some(self.owner.into())));
			ctx.remove_entity(entity);
		}
	}
}

/// Throw a snowball at the target, like a snow golem: aim a bit higher for a target that is far.
fn throw_snowball(ai: &mut Ai, target: EntityRef, _power: f32) {
	let (Some(from), Some(to)) = (eye_position(ai.ctx, ai.entity.into()), eye_position(ai.ctx, target)) else {
		return;
	};
	let start = Vec3::new(from.x, from.y - 0.1, from.z);
	let (dx, dz) = (to.x - start.x, to.z - start.z);
	// Like the vanilla snow golem: aim at the eyes minus 1.1, higher for a target that is far.
	let dy = to.y - 1.1 - start.y;
	let horizontal = (dx * dx + dz * dz).sqrt();
	let (dx, dy, dz) = (dx, dy + horizontal * 0.2, dz);
	let length = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
	let speed = 1.6;
	let velocity = Vec3::new(dx / length * speed, dy / length * speed, dz / length * speed);
	let snowball_type = ty("snowball");
	let mut ball = Entity::new(snowball_type, start).with_physics(Physics::for_type(snowball_type)).with_behavior(Snowball {
		owner: ai.entity,
		age: 0,
	});
	ball.set_velocity(velocity);
	let instance = ai.instance();
	ai.ctx.spawn_entity(instance, ball);
	if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
		e.swing(Hand::Main);
	}
}

fn skeleton(position: Vec3) -> Entity {
	let ai = AiBehavior::new(ty("skeleton"))
		.goal(2, RangedAttack::new(1.0, 20, 10.0, throw_snowball).with_interval(20, 40))
		.goal(7, RandomStroll::new(1.0))
		.goal(8, LookAtPlayer::new(8.0))
		.target_goal(1, HurtByTarget::new())
		.target_goal(2, NearestAttackableTarget::players(16.0));
	let mut e = Entity::new(ty("skeleton"), position).with_ai(ai);
	e.set_equipment(scaffolding::entity::EquipmentSlot::MainHand, ItemStack::of("snowball"));
	e
}

fn spawn_ring(ctx: &mut GameContext, cmd: &CommandContext, count: usize, make: fn(Vec3) -> Entity) -> CommandResult {
	let (instance, position, _) = player_position(ctx, cmd)?;
	for at in around(position, 12.0, count) {
		ctx.spawn_entity(instance, make(Vec3::new(at.x, TOP as f64, at.z))).ok_or("No instance")?;
	}
	Ok(())
}

/// The pen east of the spawn: x 10 to 18, z -4 to 4, with a fence around it.
fn build_pen(instance: &mut Instance) -> Aabb {
	for x in 9..=19 {
		for z in -5..=5 {
			if x == 9 || x == 19 || z == -5 || z == 5 {
				instance.set_block(BlockPos::new(x, TOP, z), OAK_FENCE);
			}
		}
	}
	Aabb::new(Vec3::new(10.0, TOP as f64 - 1.0, -4.0), Vec3::new(19.0, TOP as f64 + 3.0, 5.0))
}

struct AiTestbed;

impl Plugin for AiTestbed {
	fn name(&self) -> &str {
		"ai-testbed"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		let inst = ctx.instances.get_mut(world).expect("just added");
		let pen = build_pen(inst);
		// A wall to hide behind, west of the spawn.
		for z in -6..=6 {
			for y in TOP..TOP + 3 {
				inst.set_block(BlockPos::new(-8, y, z), STONE_BRICKS);
			}
		}

		// Compare the two AI goals with client-side facing.
		let npc_type = EntityType::player();
		for (name, x, look) in [
			("Guide", 0.5, Some(LookAtPlayer::always(10.0).with_spawn_snapback())),
			("TurningGuide", 3.5, Some(LookAtPlayer::always(10.0).with_body_turn().with_snapback(180.0, 10.0))),
			("PersonalGuide", -2.5, None),
		] {
			let guide = AiBehavior::new(npc_type).on_interact(move |ctx, _, player, hand| {
				// The client sends one click for each hand.
				if hand == Hand::Main
					&& let Some(p) = ctx.players.get(player)
				{
					p.send_message(TextComponent::new(format!("{name}: Hello, {}! Try /zombies, /skeletons, /pet, /pen and /come.", p.name)).color(TextColor::Gold));
				}
			});
			let npc = Entity::new(npc_type, Vec3::new(x, TOP as f64, 5.5))
				.with_rotation(180.0, 0.0)
				.with_profile(EntityProfile::new(name))
				.with_physics(Physics::for_type(npc_type).with_pushable(false));
			let npc = match look {
				Some(goal) => npc.with_ai(guide.goal(1, goal)),
				None => npc.with_per_viewer_facing(PerViewerFacing::new(10.0)).with_ai(guide),
			};
			ctx.spawn_entity(world, npc);
		}

		build_water_and_tower(ctx.instances.get_mut(world).expect("just added"));

		// Name tags with a text display and with a team (milestone 15).
		PlayerNpc::new("Banker", Vec3::new(9.5, TOP as f64, 5.5))
			.rotation(180.0, 0.0)
			.name_tag(NpcNameTag::text(
				TextComponent::new("Banker\n")
					.color(TextColor::Gold)
					.append(TextComponent::new("Right-click to deposit").color(TextColor::Gray)),
			))
			.spawn(ctx, world);
		PlayerNpc::new("Guard", Vec3::new(12.5, TOP as f64, 5.5))
			.rotation(180.0, 0.0)
			.name_tag(NpcNameTag::prefixed(
				TextComponent::new("[Guard] ").color(TextColor::Red),
				TextComponent::new(" Lv. 5").color(TextColor::Gray),
			))
			.spawn(ctx, world);
		ctx.events.on(|ctx, e: &mut MobTargetChange| {
			let name = ctx.entities.get(e.entity).map(|m| m.entity_type().name()).unwrap_or("?");
			log::info!("{name} {:?}: target {:?} -> {:?} ({:?})", e.entity, e.previous, e.target, e.reason);
		});

		// A lobby NPC that opens a menu (milestone 15.5).
		let shop = PlayerNpc::new("§6Shop", Vec3::new(6.5, TOP as f64, 5.5))
			.rotation(180.0, 0.0)
			.opens_menu(|ctx, _, player| {
				let name = ctx.players.get(player)?.name.clone();
				let mut menu = Menu::chest(3, format!("Shop for {name}")).read_only();
				for (slot, item) in [(11, "diamond_sword"), (13, "golden_apple"), (15, "bow")] {
					menu.set(slot, ItemStack::of(item));
				}
				Some(menu.on_click(|ctx, click| {
					if let Some(p) = ctx.players.get_mut(click.player) {
						p.send_message(TextComponent::new(format!("Shop: you clicked slot {}.", click.slot)).color(TextColor::Gold));
						if let Some(it) = click.item.clone() {
							p.inventory_mut().add_item(it);
						}
					}
				}))
			})
			.spawn(ctx, world)
			.expect("the world exists");
		scaffolding::skins::set_skin_from_account(ctx, shop, "Notch", |_, result| {
			if let Err(e) = result {
				log::warn!("The shop NPC has no skin: {e}");
			}
		});

		ctx.commands.register(
			literal("zombies")
				.executes(|ctx, cmd| spawn_ring(ctx, cmd, 5, zombie))
				.then(argument("count", ArgumentType::integer_range(1, 300)).executes(|ctx, cmd| spawn_ring(ctx, cmd, cmd.args.integer("count").expect("parsed") as usize, zombie))),
		);
		ctx.commands.register(
			literal("skeletons")
				.executes(|ctx, cmd| spawn_ring(ctx, cmd, 3, skeleton))
				.then(argument("count", ArgumentType::integer_range(1, 100)).executes(|ctx, cmd| spawn_ring(ctx, cmd, cmd.args.integer("count").expect("parsed") as usize, skeleton))),
		);
		ctx.commands.register(literal("pet").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let (instance, position, _) = player_position(ctx, cmd)?;
			let wolf = ty("wolf");
			let ai = AiBehavior::new(wolf)
				.goal(1, Follow::new(player, 1.0).with_teleport(16.0))
				.goal(8, LookAtPlayer::new(8.0))
				.goal(9, RandomLookAround::new());
			ctx.spawn_entity(instance, Entity::new(wolf, Vec3::new(position.x + 2.0, TOP as f64, position.z)).with_ai(ai));
			Ok(())
		}));
		ctx.commands.register(literal("fish").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let cod = ty("cod");
			let ai = AiBehavior::new(cod).goal(1, Follow::new(player, 1.0).with_distances(3.0, 1.5)).goal(5, RandomStroll::new(1.0));
			ctx.spawn_entity(
				cmd_world(ctx, cmd)?,
				Entity::new(cod, Vec3::new(POOL.0 as f64 + 4.5, TOP as f64 - 2.0, POOL.1 as f64 + 4.5)).with_ai(ai),
			);
			Ok(())
		}));
		ctx.commands.register(literal("swimmer").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let villager = ty("villager");
			let ai = AiBehavior::new(villager).goal(0, Float).goal(1, Follow::new(player, 1.0).with_distances(3.0, 1.5));
			ctx.spawn_entity(cmd_world(ctx, cmd)?, Entity::new(villager, Vec3::new(POOL.0 as f64 - 2.5, TOP as f64, POOL.1 as f64 + 4.5)).with_ai(ai));
			Ok(())
		}));
		ctx.commands.register(literal("bee").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let (instance, position, _) = player_position(ctx, cmd)?;
			let bee = ty("bee");
			let ai = AiBehavior::new(bee).goal(1, Follow::new(player, 1.0).with_distances(4.0, 2.0)).goal(8, LookAtPlayer::new(8.0));
			ctx.spawn_entity(instance, Entity::new(bee, Vec3::new(position.x + 2.0, position.y + 2.0, position.z)).with_ai(ai));
			Ok(())
		}));
		ctx.commands.register(literal("climber").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let villager = ty("villager");
			let ai = AiBehavior::new(villager).with_climbing(true).goal(1, Follow::new(player, 1.0).with_distances(3.0, 1.5));
			ctx.spawn_entity(
				cmd_world(ctx, cmd)?,
				Entity::new(villager, Vec3::new(TOWER.0 as f64 + 4.5, TOP as f64, TOWER.1 as f64 + 0.5)).with_ai(ai),
			);
			Ok(())
		}));
		ctx.commands.register(literal("pen").executes(move |ctx, _| {
			for i in 0..5 {
				let sheep = ty("sheep");
				let ai = AiBehavior::new(sheep)
					.goal(5, RandomStroll::new(1.0).within(pen).with_interval(40))
					.goal(7, LookAtPlayer::new(6.0))
					.goal(8, RandomLookAround::new());
				ctx.spawn_entity(world, Entity::new(sheep, Vec3::new(11.5 + i as f64 * 1.5, TOP as f64, 0.5)).with_ai(ai));
				let chicken = ty("chicken");
				let ai = AiBehavior::new(chicken)
					.goal(1, Flee::new(TargetFilter::players(), 8.0, 1.0, 1.6))
					.goal(5, RandomStroll::new(1.0))
					.goal(7, LookAtPlayer::new(6.0));
				ctx.spawn_entity(world, Entity::new(chicken, Vec3::new(12.5 + i as f64 * 1.5, TOP as f64, 9.5)).with_ai(ai));
			}
			Ok(())
		}));
		ctx.commands.register(literal("come").executes(|ctx, cmd| {
			let (_, position, _) = player_position(ctx, cmd)?;
			let mut count = 0;
			for (_, e) in ctx.entities.iter_mut() {
				if e.profile().is_some() {
					continue;
				}
				if let Some(ai) = e.ai_mut() {
					ai.add_goal(
						0,
						MoveTo::new(position, 1.2, |ai| {
							if let Some(e) = ai.ctx.entities.get_mut(ai.entity) {
								e.swing(Hand::Main);
							}
							let name = ai.ctx.entities.get(ai.entity).map(|e| e.entity_type().name()).unwrap_or("?");
							ai.ctx.players.broadcast(TextComponent::new(format!("A {name} is here.")).color(TextColor::Green));
						})
						.with_reach(2.0)
						.with_timeout(600)
						.on_fail(|ai| ai.ctx.players.broadcast(TextComponent::new("A mob could not get to you.").color(TextColor::Red))),
					);
					count += 1;
				}
			}
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(format!("{count} mobs walk to you."));
			Ok(())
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
		ctx.commands.register(literal("ai").executes(|ctx, cmd| {
			let (mean, max, tps) = {
				let m = ctx.metrics();
				(m.mean_tick_time(), m.max_tick_time(), m.tps().unwrap_or(20.0))
			};
			let mut mobs = 0;
			let mut targets = 0;
			let mut goals: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
			for (_, e) in ctx.entities.iter_mut() {
				if let Some(ai) = e.ai_mut() {
					mobs += 1;
					targets += ai.mob.target().is_some() as usize;
					for name in ai.goals.running().chain(ai.targets.running()) {
						*goals.entry(name.rsplit("::").next().unwrap_or(name)).or_default() += 1;
					}
				}
			}
			let goals: Vec<String> = goals.into_iter().map(|(name, n)| format!("{name} {n}")).collect();
			let text = format!(
				"Mean tick {mean:?}, longest {max:?}, TPS {tps:.1}. {mobs} mobs with AI, {targets} with a target. Running goals: {}.",
				goals.join(", ")
			);
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(text);
			Ok(())
		}));
		ctx.commands.register(literal("clearmobs").executes(|ctx, cmd| {
			let ids: Vec<EntityId> = ctx.entities.iter().filter(|(_, e)| e.profile().is_none()).map(|(id, _)| id).collect();
			for id in &ids {
				ctx.remove_entity(*id);
			}
			ctx.players.get(cmd.player()?).ok_or("You are not online")?.send_message(format!("Removed {} entities", ids.len()));
			Ok(())
		}));

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.position = Some(Vec3::new(0.5, TOP as f64, 0.5));
			e.game_mode = GameMode::Survival;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get_mut(e.player) {
				p.inventory_mut().set(36, ItemStack::of("iron_sword"));
				p.send_message(
					TextComponent::new(
						"Talk to Guide, TurningGuide, or PersonalGuide near spawn. Commands: /zombies, /skeletons, /pet, /pen, /fish, /swimmer, /bee, /climber, /come, /mode, /heal, /ai, /clearmobs.",
					)
					.color(TextColor::Aqua),
				);
			}
		});
	}
}

/// The north-west corner of the pool (8 x 8, 3 deep).
const POOL: (i32, i32) = (16, -16);
/// The tower (5 wide, 6 high) with a ladder on its east side at z 0.
const TOWER: (i32, i32) = (-16, 0);

fn cmd_world(ctx: &GameContext, cmd: &CommandContext) -> Result<InstanceId, scaffolding::CommandError> {
	Ok(player_position(ctx, cmd)?.0)
}

fn build_water_and_tower(instance: &mut Instance) {
	for x in POOL.0..POOL.0 + 8 {
		for z in POOL.1..POOL.1 + 8 {
			for y in TOP - 3..TOP {
				instance.set_block(BlockPos::new(x, y, z), WATER);
			}
		}
	}
	for z in TOWER.1 - 2..=TOWER.1 + 2 {
		for x in TOWER.0 - 2..=TOWER.0 {
			for y in TOP..TOP + 6 {
				instance.set_block(BlockPos::new(x, y, z), STONE_BRICKS);
			}
		}
	}
	let ladder = scaffolding::instance::block::with_property(LADDER, "facing", "east").expect("a ladder state");
	for y in TOP..TOP + 6 {
		instance.set_block(BlockPos::new(TOWER.0 + 1, y, TOWER.1), ladder);
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config)
		.plugin(AiTestbed)
		.plugin(SurvivalPlugin::new())
		.plugin(PvpPlugin::default())
		.plugin(ExampleTools::new())
		.plugin(LoggingPlugin)
		.build()
		.run()
		.await
}
