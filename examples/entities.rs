//! Entities: spawn entities, give them equipment and a name, and add a custom behavior.
//!
//! Run: `cargo run --example entities`, then in the game:
//! - A zombie walks in a circle. Right-click it to make it glow. Hit it to see particles.
//! - An armor stand shows a name. A chicken rides a pig.
//! - Physics: cows fall from the sky onto a small hill. Hit a cow to knock it back. The chat
//!   shows the fall distance when a cow lands.

use endstone::entity::Physics;
use endstone::entity::meta::{EntityFlag, Pose};
use endstone::entity::{Animation, EquipmentSlot};
use endstone::event::{EntityLand, PlayerAttackEntity, PlayerPreJoin};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::plugin::DebugScoreboardPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK, STONE_SLAB};
use endstone::{
	BlockPos, Entity, EntityBehavior, EntityId, EntityRef, EntityType, GameContext, Hand, Instance, InstanceId, ItemStack, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3,
};

/// A behavior is optional code for one entity. The server calls `tick` 20 times each second,
/// and calls `interact` and `attack` when a player clicks the entity.
struct WalkInCircle {
	center: Vec3,
	angle: f64,
	hits: i32,
}

impl EntityBehavior for WalkInCircle {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.angle += 0.03;
		let Some(e) = ctx.entities.get_mut(entity) else { return };
		let position = Vec3::new(self.center.x + 5.0 * self.angle.cos(), self.center.y, self.center.z + 5.0 * self.angle.sin());
		// The entity looks in the direction that it walks.
		let yaw = (self.angle.to_degrees() + 180.0) as f32 % 360.0;
		// Setters mark the data as changed. At the end of the tick, the server sends only the
		// changed data to the players that see the entity.
		e.set_position(position);
		e.set_rotation(yaw, 0.0);
		e.set_head_yaw(yaw);
		e.set_on_ground(true);
	}

	fn interact(&mut self, ctx: &mut GameContext, entity: EntityId, _player: PlayerId, _hand: Hand) {
		if let Some(e) = ctx.entities.get_mut(entity) {
			let glowing = e.metadata().has_flag(EntityFlag::GLOWING);
			e.metadata_mut().set_flag(EntityFlag::GLOWING, !glowing);
		}
	}

	fn attack(&mut self, ctx: &mut GameContext, entity: EntityId, _player: PlayerId) {
		if let Some(e) = ctx.entities.get_mut(entity) {
			self.hits += 1;
			e.play_animation(Animation::CriticalHit);
			e.metadata_mut().set_pose(Pose::Dying);
			e.metadata_mut().set_custom_name(Some(TextComponent::new(format!("{}", self.hits)).color(TextColor::Green)));
		}
	}
}

/// Spawn a vanilla entity type by name, for example "pig".
fn spawn(ctx: &mut GameContext, world: InstanceId, name: &str, position: Vec3) -> EntityId {
	let ty = EntityType::from_name(name).expect("a vanilla entity type");
	ctx.spawn_entity(world, Entity::new(ty, position)).expect("the instance exists")
}

struct Entities;

impl Plugin for Entities {
	fn name(&self) -> &str {
		"entities"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));
		// The top of the flat world.
		let y = -60.0;

		// 1. An entity with a behavior and equipment.
		let center = Vec3::new(0.5, y, 10.5);
		let zombie = Entity::new(EntityType::from_name("zombie").expect("a vanilla entity type"), center).with_behavior(WalkInCircle {
			center,
			angle: 0.0,
			hits: 0,
		});
		let zombie = ctx.spawn_entity(world, zombie).expect("the instance exists");
		let zombie = ctx.entities.get_mut(zombie).expect("just spawned");
		zombie.set_equipment(EquipmentSlot::Head, ItemStack::of("golden_helmet"));
		zombie.set_equipment(EquipmentSlot::MainHand, ItemStack::of("iron_sword"));

		// 2. Metadata: a name that is always visible.
		let stand = spawn(ctx, world, "armor_stand", Vec3::new(-3.5, y, 3.5));
		let meta = ctx.entities.get_mut(stand).expect("just spawned").metadata_mut();
		meta.set_custom_name(Some(TextComponent::new("Hello from Endstone").color(TextColor::Gold).bold(true)));
		meta.set_custom_name_visible(true);

		// 3. Passengers: the chicken rides the pig.
		let pig = spawn(ctx, world, "pig", Vec3::new(4.5, y, 3.5));
		let chicken = spawn(ctx, world, "chicken", Vec3::new(4.5, y, 3.5));
		ctx.mount(pig, chicken);

		// 4. Physics is optional for each entity. The zombie above has none: it moves only where
		// its behavior puts it. These cows have physics: they fall, stop on the blocks, walk up
		// slabs and push each other.
		let instance = ctx.instances.get_mut(world).expect("just added");
		for x in -8..-2 {
			for z in 8..14 {
				// A small hill with slabs on the side.
				let top = if (-7..-3).contains(&x) && (9..13).contains(&z) {
					1
				} else {
					0
				};
				for dy in 0..top {
					instance.set_block(BlockPos::new(x, -60 + dy, z), GRASS_BLOCK);
				}
				if top == 0 {
					instance.set_block(BlockPos::new(x, -60, z), STONE_SLAB);
				}
			}
		}
		let cow = EntityType::from_name("cow").expect("a vanilla entity type");
		for i in 0..6 {
			let position = Vec3::new(-7.5 + i as f64, y + 15.0 + i as f64 * 2.0, 10.5);
			ctx.spawn_entity(world, Entity::new(cow, position).with_physics(Physics::for_type(cow)));
		}

		// Knockback: push an entity with physics away from the player that hits it.
		ctx.events.on(|ctx, e: &mut PlayerAttackEntity| {
			let EntityRef::Entity(target) = e.target else { return };
			let Some(yaw) = ctx.players.get(e.player).map(|p| p.yaw.to_radians() as f64) else { return };
			if ctx.entities.get(target).is_some_and(|t| t.physics().is_some()) {
				ctx.push(target, Vec3::new(-yaw.sin() * 0.6, 0.4, yaw.cos() * 0.6));
			}
		});
		// The core does no fall damage. It tells plugins the fall distance.
		ctx.events.on(|ctx, e: &mut EntityLand| {
			if let EntityRef::Entity(_) = e.target {
				ctx.players.broadcast(TextComponent::new(format!("A cow fell {:.1} blocks", e.fall_distance)).color(TextColor::Yellow));
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Entities).plugin(DebugScoreboardPlugin).build().run().await
}
