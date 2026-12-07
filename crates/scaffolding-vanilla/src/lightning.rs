//! Lightning (vanilla `LightningBolt`): a bolt that the players see and hear, 5 damage and 8
//! seconds of fire for the players and the living entities near it, fire on the block, and the
//! vanilla conversions: a creeper becomes a charged creeper, and a villager becomes a witch.
//!
//! ```ignore
//! scaffolding::vanilla::lightning::strike(ctx, instance, position, LightningOptions::default());
//! ```

use crate::mobs::{MobKind, charge_creeper, mob_state};
use crate::survival::environment::set_fire_ticks;
use scaffolding_core::entity::ai::bounding_box;
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::entity::physics::Aabb;
use scaffolding_core::instance::block::{block_name, is_air};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::world::block_states::FIRE;
use scaffolding_core::ui::sound::{Sound, SoundCategory};
use scaffolding_core::{BlockPos, Entity, EntityBehavior, EntityId, EntityRef, EntityType, GameContext, InstanceId, Vec3};

/// The vanilla damage of a lightning bolt.
pub const LIGHTNING_DAMAGE: f32 = 5.0;

/// What a strike does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightningOptions {
	/// The players and the entities take damage and burn, and the conversions happen. False for
	/// a bolt that is only for the look (the vanilla `visual_only`). The default is true.
	pub damage: bool,
	/// Fire on the block of the strike (vanilla in normal and hard difficulty). The default is
	/// true.
	pub fire: bool,
}

impl Default for LightningOptions {
	fn default() -> Self {
		Self {
			damage: true,
			fire: true,
		}
	}
}

/// The bolt entity goes away after a short time.
struct Bolt(u32);

impl EntityBehavior for Bolt {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		self.0 += 1;
		if self.0 >= 10 {
			ctx.remove_entity(entity);
		}
	}
}

/// Strike lightning at a position. Returns the bolt entity, and the players and entities that it
/// hit.
pub fn strike(ctx: &mut GameContext, instance: InstanceId, position: Vec3, options: LightningOptions) -> (Option<EntityId>, Vec<EntityRef>) {
	let bolt = EntityType::from_name("lightning_bolt").and_then(|ty| ctx.spawn_entity(instance, Entity::new(ty, position).with_behavior(Bolt(0))));
	let thunder = Sound::new("minecraft:entity.lightning_bolt.thunder").category(SoundCategory::Weather).volume(10_000.0);
	ctx.play_sound(instance, position, &thunder);
	ctx.play_sound(instance, position, &Sound::new("minecraft:entity.lightning_bolt.impact").category(SoundCategory::Weather).volume(2.0));
	if !options.damage {
		return (bolt, Vec::new());
	}
	if options.fire {
		let pos = BlockPos::new(position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32);
		if let Some(world) = ctx.instances.get_mut(instance)
			&& world.get_block(pos).is_some_and(is_air)
			&& world
				.get_block(BlockPos::new(pos.x, pos.y - 1, pos.z))
				.is_some_and(|s| !is_air(s) && block_name(s) != Some("minecraft:water"))
		{
			world.set_block(pos, FIRE);
		}
	}
	let area = Aabb::new(
		Vec3::new(position.x - 3.0, position.y - 3.0, position.z - 3.0),
		Vec3::new(position.x + 3.0, position.y + 9.0, position.z + 3.0),
	);
	let targets: Vec<EntityRef> = ctx
		.players
		.in_instance(instance)
		.filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator)
		.map(|p| EntityRef::Player(p.id))
		.chain(
			ctx.entities
				.in_instance(instance)
				.filter(|(id, e)| Some(*id) != bolt && e.health().is_some_and(|h| !h.is_dead()))
				.map(|(id, _)| EntityRef::Entity(id)),
		)
		.filter(|t| bounding_box(ctx, *t).is_some_and(|b| b.intersects(&area)))
		.collect();
	for target in &targets {
		if let EntityRef::Entity(id) = *target
			&& let Some(kind) = mob_state(ctx, id).map(|s| s.kind)
		{
			match kind {
				MobKind::Creeper => {
					charge_creeper(ctx, id);
				}
				MobKind::Villager => {
					crate::mobs::convert(ctx, id, "witch");
					continue;
				}
				_ => {}
			}
		}
		set_fire_ticks(ctx, *target, 8 * 20);
		ctx.damage(*target, LIGHTNING_DAMAGE, DamageSource::new(DamageType::LIGHTNING_BOLT).with_position(position));
	}
	(bolt, targets)
}
