//! Milestone 5 test: entities and visibility.
//!
//! Usage: `cargo run -p endstone-testbeds --bin entities`, then in the game (creative mode):
//! - Two players see each other move, look, sneak, sprint, swing and hold items.
//! - A zombie walks in a circle (an `EntityBehavior`). Right-click it to make it glow. Hit it to
//!   see the critical hit particles.
//! - An armor stand has a name that is always visible. A pig carries a chicken (passengers).
//! - `/spawn <type>`: spawn an entity at your position (tab-completion shows the types).
//! - `/ride`: ride the nearest entity. Sneak or `/dismount` to get off (the core has no vanilla
//!   rules, so the example adds this one).
//! - `/hide <player>` and `/show <player>`: hide a player from you.
//! - `/entities`: the number of entities and the players and entities that you see.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::entity::meta::EntityFlag;
use endstone::entity::{Animation, EquipmentSlot};
use endstone::event::{EntityEnterView, EntityLeaveView, PlayerAttackEntity, PlayerInteractEntity, PlayerJoin, PlayerPreJoin, PlayerToggleSneak};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::player::gamemode::GameMode;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};
use endstone::{Entity, EntityBehavior, EntityId, EntityRef, EntityType, GameContext, Hand, Instance, InstanceId, ItemStack, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};
use log::info;

/// Walk in a circle around a center point.
struct WalkInCircle {
	center: Vec3,
	angle: f64,
}

impl EntityBehavior for WalkInCircle {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.angle += 0.03;
		let Some(e) = ctx.entities.get_mut(entity) else { return };
		let (x, z) = (self.center.x + 5.0 * self.angle.cos(), self.center.z + 5.0 * self.angle.sin());
		// The entity looks in the direction that it walks.
		let yaw = (self.angle.to_degrees() + 180.0) as f32 % 360.0;
		e.set_position(Vec3::new(x, self.center.y, z));
		e.set_rotation(yaw, 0.0);
		e.set_head_yaw(yaw);
		e.set_on_ground(true);
	}

	fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, _player: endstone::PlayerId, _hand: Hand) {
		if let Some(e) = ctx.entities.get_mut(entity) {
			let glowing = e.metadata().has_flag(EntityFlag::GLOWING);
			e.metadata_mut().set_flag(EntityFlag::GLOWING, !glowing);
		}
	}

	fn attack(&mut self, ctx: &mut GameContext, entity: EntityId, _player: endstone::PlayerId) {
		if let Some(e) = ctx.entities.get_mut(entity) {
			e.play_animation(Animation::CriticalHit);
			e.swing(Hand::Main);
		}
	}
}

fn spawn(ctx: &mut GameContext, instance: InstanceId, name: &str, position: Vec3) -> Option<EntityId> {
	ctx.spawn_entity(instance, Entity::new(EntityType::from_name(name)?, position))
}

fn nearest(ctx: &GameContext, player: endstone::PlayerId) -> Option<EntityId> {
	let p = ctx.players.get(player)?;
	let distance = |e: &Entity| {
		let (a, b) = (e.position(), p.position);
		(a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)
	};
	ctx.entities.in_instance(p.instance()).min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b))).map(|(id, _)| id)
}

fn describe(ctx: &GameContext, target: EntityRef) -> String {
	match target {
		EntityRef::Player(id) => ctx.players.get(id).map_or("a player".to_string(), |p| format!("player {}", p.name)),
		EntityRef::Entity(id) => ctx.entities.get(id).map_or("an entity".to_string(), |e| e.entity_type().name().to_string()),
	}
}

fn entities(ctx: &GameContext, player: endstone::PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let visible: Vec<String> = p.visible().map(|t| describe(ctx, t)).collect();
	p.send_message(format!("The server has {} entities. You see {}: {}", ctx.entities.len(), visible.len(), visible.join(", ")));
	Ok(())
}

struct Entities;

impl Plugin for Entities {
	fn name(&self) -> &str {
		"entities"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		let y = -60.0;

		let center = Vec3::new(0.5, y, 10.5);
		let zombie = Entity::new(EntityType::from_name("zombie").expect("vanilla type"), center).with_behavior(WalkInCircle {
			center,
			angle: 0.0,
		});
		let zombie = ctx.spawn_entity(world, zombie).expect("the instance exists");
		let e = ctx.entities.get_mut(zombie).expect("just spawned");
		e.set_equipment(EquipmentSlot::Head, ItemStack::of("minecraft:golden_helmet"));
		e.set_equipment(EquipmentSlot::MainHand, ItemStack::of("minecraft:iron_sword"));

		let stand = spawn(ctx, world, "armor_stand", Vec3::new(-3.5, y, 3.5)).expect("vanilla type");
		let meta = ctx.entities.get_mut(stand).expect("just spawned").metadata_mut();
		meta.set_custom_name(Some(TextComponent::new("Endstone entities").color(TextColor::Gold).bold(true)));
		meta.set_custom_name_visible(true);

		let pig = spawn(ctx, world, "pig", Vec3::new(4.5, y, 3.5)).expect("vanilla type");
		let chicken = spawn(ctx, world, "chicken", Vec3::new(4.5, y, 3.5)).expect("vanilla type");
		ctx.mount(pig, chicken);

		let names: Vec<&str> = EntityType::names().iter().map(|n| n.trim_start_matches("minecraft:")).filter(|n| *n != "player").collect();
		ctx.commands.register(literal("spawn").then(argument("type", ArgumentType::enumeration(names)).executes(|ctx, cmd| {
			let player = cmd.player()?;
			let p = ctx.players.get(player).ok_or("You are not online")?;
			let (instance, position, yaw) = (p.instance(), p.position, p.yaw);
			let name = cmd.args.string("type").expect("checked by the parse");
			let ty = EntityType::from_name(name).ok_or("Unknown type")?;
			ctx.spawn_entity(instance, Entity::new(ty, position).with_rotation(yaw, 0.0)).ok_or("The instance does not exist")?;
			Ok(())
		})));
		ctx.commands.register(literal("ride").executes(|ctx, cmd| {
			let player = cmd.player()?;
			let vehicle = nearest(ctx, player).ok_or("There is no entity")?;
			if !ctx.mount(vehicle, player) {
				return Err("You cannot ride that entity".into());
			}
			Ok(())
		}));
		ctx.commands.register(literal("dismount").executes(|ctx, cmd| {
			if !ctx.dismount(cmd.player()?) {
				return Err("You ride nothing".into());
			}
			Ok(())
		}));
		ctx.commands.register(literal("hide").then(argument("player", ArgumentType::Player).executes(|ctx, cmd| {
			let target = cmd.args.player("player").expect("checked by the parse");
			ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?.hide(target);
			Ok(())
		})));
		ctx.commands.register(literal("show").then(argument("player", ArgumentType::Player).executes(|ctx, cmd| {
			let target = cmd.args.player("player").expect("checked by the parse");
			ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?.show(target);
			Ok(())
		})));
		ctx.commands.register(literal("entities").executes(|ctx, cmd| entities(ctx, cmd.player()?)));

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.game_mode = GameMode::Creative;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message(TextComponent::new("Try /spawn, /ride, /dismount, /hide, /show and /entities. Click the zombie.").color(TextColor::Aqua));
			}
		});
		// Vanilla gets a player off its vehicle when it sneaks.
		ctx.events.on(|ctx, e: &mut PlayerToggleSneak| {
			if e.sneaking {
				ctx.dismount(e.player);
			}
		});
		ctx.events.on(|ctx, e: &mut EntityEnterView| {
			let viewer = ctx.players.get(e.viewer).map_or("?", |p| p.name.as_str());
			info!("{viewer} sees {}", describe(ctx, e.target));
		});
		ctx.events.on(|ctx, e: &mut EntityLeaveView| {
			let viewer = ctx.players.get(e.viewer).map_or("?", |p| p.name.as_str());
			info!("{viewer} does not see {} now", describe(ctx, e.target));
		});
		ctx.events.on(|ctx, e: &mut PlayerInteractEntity| {
			info!("{} right-clicked {}", ctx.players.get(e.player).map_or("?", |p| p.name.as_str()), describe(ctx, e.target));
		});
		ctx.events.on(|ctx, e: &mut PlayerAttackEntity| {
			info!("{} hit {}", ctx.players.get(e.player).map_or("?", |p| p.name.as_str()), describe(ctx, e.target));
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Entities).plugin(LoggingPlugin).build().run().await
}
