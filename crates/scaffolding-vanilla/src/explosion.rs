//! Vanilla explosions (for example a creeper): the blocks break, the players and the living
//! entities near the center take damage and get knockback, and the players near the center see
//! the particles and hear the sound.
//!
//! The block part uses the vanilla rays: 1352 rays from the center, each with an intensity of
//! `power * (0.7 to 1.3)` that the blocks on the way make smaller (by their blast resistance).
//! The entity part uses the vanilla damage: `(impact^2 + impact) / 2 * 7 * 2 * power + 1`, where
//! `impact` is `(1 - distance / (2 * power))` times the part of the entity that the center sees.
//!
//! Each broken block drops its item (`block_drops::block_drop`) with a chance of `1 / power`,
//! like the vanilla explosion decay (so a creeper drops a third of the blocks). Use
//! `explode_with` and `ExplosionOptions` to change that.

use scaffolding_core::entity::ai::{Random, bounding_box, eye_position, line_of_sight};
use scaffolding_core::entity::damage::{DamageSource, DamageType};
use scaffolding_core::instance::block::block_name;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::effects::particle::Particle;
use scaffolding_core::sandstone::protocol::game::effects::sound::SoundEvent;
use scaffolding_core::sandstone::protocol::game::world::block_physics::hardness;
use scaffolding_core::sandstone::protocol::packets::{ExplosionPacket, Packet};
use scaffolding_core::sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use scaffolding_core::sandstone::protocol_types::datatypes::internal_types::{IDorX, Identifier};
use scaffolding_core::{BlockPos, EntityId, EntityRef, GameContext, InstanceId, Vec3};

/// The block state of air.
const AIR: i32 = 0;

/// The result of an explosion.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExplosionResult {
	/// The blocks that broke.
	pub blocks: Vec<BlockPos>,
	/// The players and the entities that took damage, and the damage.
	pub damaged: Vec<(EntityRef, f32)>,
}

/// The vanilla blast resistance of a block state (approximate: the core has the hardness of each
/// block, but not the blast resistance). Blocks that cannot be broken give a very large value.
pub fn blast_resistance(state: i32) -> f32 {
	let name = block_name(state).unwrap_or("").trim_start_matches("minecraft:");
	let hard = hardness(state).unwrap_or(0.0);
	if hard < 0.0 {
		return 3_600_000.0;
	}
	if name.contains("air") {
		return 0.0;
	}
	if matches!(name, "water" | "lava" | "bubble_column") {
		return 100.0;
	}
	if name.contains("obsidian")
		|| name.starts_with("anvil")
		|| name.ends_with("_anvil")
		|| matches!(name, "netherite_block" | "ancient_debris" | "respawn_anchor" | "enchanting_table" | "reinforced_deepslate")
	{
		return 1200.0;
	}
	if name == "end_stone" || name.starts_with("end_stone_brick") {
		return 9.0;
	}
	let stone_like = [
		"stone",
		"brick",
		"cobble",
		"deepslate",
		"andesite",
		"diorite",
		"granite",
		"tuff",
		"blackstone",
		"basalt",
		"prismarine",
		"purpur",
	];
	if !name.contains("sandstone") && !name.contains("button") && !name.contains("pressure_plate") && stone_like.iter().any(|s| name.contains(s)) {
		return 6.0;
	}
	if matches!(name, "iron_block" | "gold_block" | "diamond_block" | "emerald_block" | "copper_block") {
		return 6.0;
	}
	hard
}

/// What an explosion does to blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionOptions {
	/// The blocks break (the vanilla game rule `mob_griefing` for mobs). The default is true.
	pub break_blocks: bool,
	/// The broken blocks drop their items, each with a chance of `1 / power` (vanilla). The
	/// default is true.
	pub drop_blocks: bool,
}

impl Default for ExplosionOptions {
	fn default() -> Self {
		Self {
			break_blocks: true,
			drop_blocks: true,
		}
	}
}

/// An explosion of `power` at `center` (a creeper: 3, a charged creeper: 6, TNT: 4). `cause` is the
/// entity that exploded (it gets the kill credit and takes no damage). With `break_blocks`, the
/// blocks break (the vanilla game rule `mob_griefing` for mobs) and drop their items with a
/// chance of `1 / power`.
pub fn explode(ctx: &mut GameContext, instance: InstanceId, center: Vec3, power: f32, cause: Option<EntityId>, break_blocks: bool) -> ExplosionResult {
	explode_with(
		ctx,
		instance,
		center,
		power,
		cause,
		ExplosionOptions {
			break_blocks,
			drop_blocks: true,
		},
	)
}

/// An explosion with options (see `explode`).
pub fn explode_with(ctx: &mut GameContext, instance: InstanceId, center: Vec3, power: f32, cause: Option<EntityId>, options: ExplosionOptions) -> ExplosionResult {
	let break_blocks = options.break_blocks;
	let mut random = Random::new(ctx.tick ^ center.x.to_bits().rotate_left(17) ^ center.z.to_bits());
	let mut result = ExplosionResult::default();
	if power <= 0.0 || !ctx.instances.contains(instance) {
		return result;
	}

	// The blocks.
	if break_blocks {
		let mut broken = std::collections::HashSet::new();
		let world = ctx.instances.get(instance).expect("checked above");
		for i in 0..16 {
			for j in 0..16 {
				for k in 0..16 {
					if i != 0 && i != 15 && j != 0 && j != 15 && k != 0 && k != 15 {
						continue;
					}
					let mut d = [i as f64 / 15.0 * 2.0 - 1.0, j as f64 / 15.0 * 2.0 - 1.0, k as f64 / 15.0 * 2.0 - 1.0];
					let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
					for v in &mut d {
						*v /= length;
					}
					let mut intensity = power * (0.7 + random.float() as f32 * 0.6);
					let mut p = [center.x, center.y, center.z];
					while intensity > 0.0 {
						let pos = BlockPos::new(p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32);
						let Some(state) = world.get_block(pos) else { break };
						if state != AIR {
							intensity -= (blast_resistance(state) + 0.3) * 0.3;
							if intensity > 0.0 {
								broken.insert(pos);
							}
						}
						for a in 0..3 {
							p[a] += d[a] * 0.3;
						}
						intensity -= 0.225_000_01;
					}
				}
			}
		}
		let world = ctx.instances.get_mut(instance).expect("checked above");
		let mut drops = Vec::new();
		let mut broken: Vec<BlockPos> = broken.into_iter().collect();
		broken.sort_unstable_by_key(|p| (p.x, p.y, p.z));
		for pos in broken {
			let Some(state) = world.get_block(pos) else { continue };
			if world.set_block(pos, AIR) {
				result.blocks.push(pos);
				if options.drop_blocks
					&& random.float() < 1.0 / power.max(1.0) as f64
					&& let Some(item) = crate::block_drops::block_drop(state)
				{
					drops.push((pos, item));
				}
			}
		}
		for (pos, item) in drops {
			let at = Vec3::new(pos.x as f64 + 0.5, pos.y as f64 + 0.25, pos.z as f64 + 0.5);
			let v = Vec3::new(random.range(-0.1, 0.1), 0.2, random.range(-0.1, 0.1));
			crate::death::spawn_item(ctx, instance, at, item, v);
		}
	}

	// The players and the entities.
	let radius = power as f64 * 2.0;
	let targets: Vec<EntityRef> = ctx
		.players
		.in_instance(instance)
		.filter(|p| !p.is_dead() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure))
		.map(|p| EntityRef::Player(p.id))
		.chain(
			ctx.entities
				.in_instance(instance)
				.filter(|(_, e)| e.health().is_some_and(|h| !h.is_dead()))
				.map(|(id, _)| EntityRef::Entity(id)),
		)
		.filter(|t| Some(*t) != cause.map(EntityRef::Entity))
		.collect();
	for target in targets {
		let (Some((_, feet)), Some(eye)) = (ctx.position_of(target), eye_position(ctx, target)) else {
			continue;
		};
		let distance = distance(feet, center) / radius;
		if distance > 1.0 {
			continue;
		}
		let (dx, dy, dz) = (eye.x - center.x, eye.y - center.y, eye.z - center.z);
		let length = (dx * dx + dy * dy + dz * dz).sqrt();
		if length == 0.0 {
			continue;
		}
		let exposure = ctx.instances.get(instance).zip(bounding_box(ctx, target)).map_or(0.0, |(world, b)| {
			// The vanilla seen percent: a grid of points on the box, and the part of them that the
			// center sees.
			let step = |size: f64| 1.0 / (size * 2.0 + 1.0);
			let (sx, sy, sz) = (step(b.max.x - b.min.x), step(b.max.y - b.min.y), step(b.max.z - b.min.z));
			let (mut seen, mut all) = (0u32, 0u32);
			let mut fx = 0.0;
			while fx <= 1.0 {
				let mut fy = 0.0;
				while fy <= 1.0 {
					let mut fz = 0.0;
					while fz <= 1.0 {
						let point = Vec3::new(b.min.x + (b.max.x - b.min.x) * fx, b.min.y + (b.max.y - b.min.y) * fy, b.min.z + (b.max.z - b.min.z) * fz);
						if line_of_sight(world, point, center) {
							seen += 1;
						}
						all += 1;
						fz += sz;
					}
					fy += sy;
				}
				fx += sx;
			}
			if all == 0 {
				0.0
			} else {
				seen as f64 / all as f64
			}
		});
		let impact = (1.0 - distance) * exposure;
		let damage = ((impact * impact + impact) / 2.0 * 7.0 * radius + 1.0) as f32;
		let source = match cause {
			Some(cause) => DamageSource::indirect(DamageType::EXPLOSION, cause, Some(cause.into())),
			None => DamageSource::new(DamageType::EXPLOSION),
		}
		.with_position(center);
		if let Some(taken) = ctx.damage(target, damage, source) {
			result.damaged.push((target, taken));
		}
		let k = impact / length;
		ctx.push(target, Vec3::new(dx * k, dy * k, dz * k));
	}

	// The particles and the sound, for the players in 64 blocks.
	let particle = if power >= 2.0 && break_blocks {
		Particle::ExplosionEmitter
	} else {
		Particle::Explosion
	};
	let sound = Identifier::try_from("minecraft:entity.generic.explode").expect("a valid identifier");
	let packet = Packet::Explosion(Box::new(ExplosionPacket::new(
		center.x,
		center.y,
		center.z,
		power,
		result.blocks.len() as i32,
		PrefixedOptional::new(None),
		particle,
		IDorX::Inline(SoundEvent {
			name: sound,
			has_fixed_range: false,
			fixed_range: None,
		}),
		PrefixedArray::new(Vec::new()),
		true,
	)));
	for p in ctx.players.in_instance(instance).filter(|p| distance(p.position, center) <= 64.0) {
		p.connection.send(packet.clone());
	}
	result
}

fn distance(a: Vec3, b: Vec3) -> f64 {
	((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}
