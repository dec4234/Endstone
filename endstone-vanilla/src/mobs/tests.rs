//! Tests of the vanilla mobs with a game context and a test player (`endstone::testing`).

use super::spawning::{self, spawn_entries};
use super::*;
use crate::survival::SurvivalPlugin;
use endstone::entity::damage::{DamageSource, DamageType};
use endstone::entity::meta::EntityFlag;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK, STONE};
use endstone::testing::{self, TestClient};
use endstone::{ChunkPos, Instance, Lighting, Plugin};

/// The top of the floor (4 layers from y -64).
const FLOOR: f64 = -60.0;

struct World {
	ctx: GameContext,
	instance: InstanceId,
	player: PlayerId,
	_client: TestClient,
}

impl World {
	/// A grass world (stone, dirt, grass) with full light, 9 x 9 loaded chunks, a player at the
	/// center in survival mode, `MobsPlugin` (with no natural spawning) and `SurvivalPlugin`.
	fn new() -> Self {
		Self::with(MobsPlugin::new().natural_spawning(false))
	}

	fn with(mobs: MobsPlugin) -> Self {
		Self::with_lighting(mobs, Lighting::FullBright)
	}

	fn with_lighting(mobs: MobsPlugin, lighting: Lighting) -> Self {
		let mut ctx = testing::context();
		let ty = DimensionType::OVERWORLD;
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 1), FlatLayer::new(DIRT, 1), FlatLayer::new(GRASS_BLOCK, 1)];
		let mut instance = Instance::new(ty, FlatGenerator::new(&ty, &layers, "minecraft:plains")).with_lighting(lighting);
		for x in -4..=4 {
			for z in -4..=4 {
				instance.load_chunk(ChunkPos::new(x, z));
			}
		}
		let instance = ctx.instances.add(instance);
		let (player, client) = testing::add_player(&mut ctx, "Steve", instance, Vec3::new(0.5, FLOOR, 0.5), GameMode::Survival);
		testing::confirm_teleport(&mut ctx, player);
		SurvivalPlugin::new().on_enable(&mut ctx);
		let mut mobs = mobs;
		mobs.on_enable(&mut ctx);
		let mut world = Self {
			ctx,
			instance,
			player,
			_client: client,
		};
		world.ticks(1);
		world
	}

	fn ticks(&mut self, n: u32) {
		for _ in 0..n {
			testing::tick(&mut self.ctx);
		}
	}

	fn spawn(&mut self, kind: MobKind, x: f64, z: f64) -> EntityId {
		spawn(&mut self.ctx, self.instance, kind, Vec3::new(x, FLOOR, z)).unwrap()
	}

	fn health(&self) -> f32 {
		self.ctx.players.get(self.player).unwrap().health().current()
	}

	fn mobs(&self, kind: MobKind) -> Vec<EntityId> {
		self.ctx
			.entities
			.iter()
			.filter(|(_, e)| e.get::<MobState>().is_some_and(|s| s.kind == kind))
			.map(|(id, _)| id)
			.collect()
	}

	fn items(&self) -> Vec<String> {
		let item = EntityType::from_name("item").unwrap();
		self.ctx
			.entities
			.iter()
			.filter(|(_, e)| e.entity_type() == item)
			.filter_map(|(_, e)| match e.metadata().get(8) {
				Some(MetadataValue::Slot(slot)) => endstone::ItemStack::from_slot(slot).map(|i| i.name().to_string()),
				_ => None,
			})
			.collect()
	}
}

#[test]
fn each_kind_has_its_goals_and_state() {
	for kind in MobKind::ALL {
		let e = create(kind, Vec3::default());
		assert_eq!(e.entity_type(), kind.entity_type());
		assert!(e.physics().is_some(), "{kind:?} has physics");
		assert!(e.health().is_some(), "{kind:?} is living");
		assert_eq!(e.get::<MobState>().unwrap().kind, kind);
		assert_eq!(MobKind::from_name(kind.name()), Some(kind));
	}
	let mut skeleton = create(MobKind::Skeleton, Vec3::default());
	assert_eq!(skeleton.equipment().get(endstone::entity::EquipmentSlot::MainHand).map(|i| i.name()), Some("minecraft:bow"));
	assert!(skeleton.ai_mut().unwrap().goals.len() >= 6);
	let baby = create_baby(MobKind::Cow, Vec3::default());
	assert!(baby.get::<MobState>().unwrap().is_baby());
	assert_eq!(baby.metadata().get(index::BABY), Some(&MetadataValue::Boolean(true)));
	assert!(baby.physics().unwrap().height < 1.0);
	// Only animals and zombies have babies.
	assert!(!create_baby(MobKind::Creeper, Vec3::default()).get::<MobState>().unwrap().is_baby());
}

#[test]
fn sheep_colors_are_the_vanilla_natural_colors() {
	let mut counts = [0u32; 16];
	for n in (0..100_000).step_by(7) {
		counts[random_sheep_color(n) as usize] += 1;
	}
	assert!(counts[0] > counts[15] * 10, "most sheep are white");
	assert!(counts[6] > 0, "some sheep are pink");
	assert_eq!(counts.iter().enumerate().filter(|(i, n)| **n > 0 && ![0, 6, 7, 8, 12, 15].contains(i)).count(), 0);
}

#[test]
fn a_zombie_finds_and_hits_the_player() {
	let mut w = World::new();
	let zombie = w.spawn(MobKind::Zombie, 8.5, 0.5);
	w.ticks(200);
	assert!(w.health() <= 17.0, "the zombie hit the player at least once: health {}", w.health());
	let flags = w.ctx.entities.get(zombie).unwrap().metadata().get(index::MOB_FLAGS).cloned();
	assert_eq!(flags, Some(MetadataValue::Byte(AGGRESSIVE)), "the arms go up");
}

#[test]
fn a_creeper_explodes_near_the_player() {
	let mut w = World::new();
	let creeper = w.spawn(MobKind::Creeper, 6.5, 0.5);
	let mut exploded = false;
	for _ in 0..300 {
		w.ticks(1);
		if w.ctx.entities.get(creeper).is_none() {
			exploded = true;
			break;
		}
	}
	assert!(exploded, "the creeper exploded");
	assert!(w.health() < 20.0, "the explosion hurt the player: health {}", w.health());
	let world = w.ctx.instances.get(w.instance).unwrap();
	let holes = (-3..=3)
		.flat_map(|x| (-3..=3).map(move |z| (x, z)))
		.filter(|(x, z)| world.get_block(BlockPos::new(*x, FLOOR as i32 - 1, *z)) == Some(0))
		.count();
	assert!(holes > 0, "the explosion broke blocks");
}

#[test]
fn flint_and_steel_ignites_a_creeper() {
	let mut w = World::new();
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	let creeper = w.spawn(MobKind::Creeper, 10.5, 10.5);
	w.ctx.players.get_mut(w.player).unwrap().inventory_mut().set(36, ItemStack::of("flint_and_steel"));
	w.ctx.entities.get_mut(creeper).unwrap().ai_mut().unwrap();
	ignite_creeper(&mut w.ctx, creeper, w.player, Hand::Main);
	w.ticks(CREEPER_FUSE as u32 + 2);
	assert!(w.ctx.entities.get(creeper).is_none(), "the ignited creeper exploded");
}

#[test]
fn a_skeleton_shoots_arrows() {
	let mut w = World::new();
	w.spawn(MobKind::Skeleton, 10.5, 0.5);
	let arrow = EntityType::from_name("arrow").unwrap();
	let mut arrows = 0;
	for _ in 0..200 {
		w.ticks(1);
		arrows = arrows.max(w.ctx.entities.iter().filter(|(_, e)| e.entity_type() == arrow).count());
	}
	assert!(arrows > 0, "the skeleton shot");
	assert!(w.health() < 20.0, "an arrow hit the player: health {}", w.health());
	let last = w.ctx.players.get(w.player).unwrap().health().last_damage().unwrap().source.damage_type;
	assert_eq!(last, DamageType::ARROW);
}

#[test]
fn undead_mobs_burn_in_the_sun_only_in_the_day() {
	let mut w = World::new();
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	let zombie = w.spawn(MobKind::Zombie, 10.5, 10.5);
	let cow = w.spawn(MobKind::Cow, 12.5, 10.5);
	w.ticks(200);
	let burning = |w: &World, id| w.ctx.entities.get(id).unwrap().metadata().has_flag(EntityFlag::ON_FIRE);
	assert!(burning(&w, zombie), "the zombie burns in the sun");
	assert!(!burning(&w, cow), "a cow does not burn");

	let mut w = World::with(MobsPlugin::new().natural_spawning(false).sky_darkness(11));
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	let zombie = w.spawn(MobKind::Zombie, 10.5, 10.5);
	w.ticks(200);
	assert!(!burning(&w, zombie), "no burn at night");
}

#[test]
fn a_zombie_stays_under_cover_until_it_has_a_helmet() {
	use endstone::entity::EquipmentSlot;

	let mut w = World::with_lighting(MobsPlugin::new().natural_spawning(false), Lighting::Calculated);
	let world = w.ctx.instances.get_mut(w.instance).unwrap();
	for x in 4..=10 {
		for z in -3..=3 {
			world.set_block(BlockPos::new(x, FLOOR as i32 + 3, z), STONE);
		}
	}
	w.ticks(2);
	let world = w.ctx.instances.get(w.instance).unwrap();
	assert!(world.sky_light(BlockPos::new(8, FLOOR as i32 + 1, 0)).is_some_and(|light| light < 15));
	assert_eq!(world.sky_light(BlockPos::new(0, FLOOR as i32 + 1, 0)), Some(15));

	let zombie = w.spawn(MobKind::Zombie, 8.5, 0.5);
	for _ in 0..100 {
		w.ticks(1);
		let pos = w.ctx.entities.get(zombie).unwrap().position();
		let eye = BlockPos::new(pos.x.floor() as i32, FLOOR as i32 + 1, pos.z.floor() as i32);
		assert!(w.ctx.instances.get(w.instance).unwrap().sky_light(eye).is_some_and(|light| light < 15), "{pos:?}");
	}
	assert_eq!(w.health(), 20.0);

	w.ctx.entities.get_mut(zombie).unwrap().set_equipment(EquipmentSlot::Head, ItemStack::of("iron_helmet"));
	w.ticks(100);
	assert!(w.health() < 20.0, "a helmet lets the zombie leave cover and reach the player");
}

#[test]
fn sunlight_burning_interrupts_combat_to_seek_shade() {
	use endstone::entity::ai::Random;

	for kind in [MobKind::Zombie, MobKind::Skeleton] {
		let mut w = World::with_lighting(MobsPlugin::new().natural_spawning(false), Lighting::Calculated);
		let world = w.ctx.instances.get_mut(w.instance).unwrap();
		for x in 11..=15 {
			for z in -4..=4 {
				world.set_block(BlockPos::new(x, FLOOR as i32 + 3, z), STONE);
			}
		}
		w.ticks(2);

		let id = w.spawn(kind, 9.5, 0.5);
		let ai = w.ctx.entities.get_mut(id).unwrap().ai_mut().unwrap();
		ai.mob.random = Random::new(1);
		ai.mob.set_target(Some(w.player.into()));

		let mut reached_cover = false;
		for _ in 0..160 {
			w.ticks(1);
			let mob = w.ctx.entities.get_mut(id).unwrap();
			let p = mob.position();
			if p.x >= 11.0 && p.x < 16.0 && p.z >= -4.0 && p.z < 5.0 {
				assert!(mob.get::<MobState>().unwrap().sun_fire, "{kind:?} caught fire from sunlight");
				assert!(mob.metadata().has_flag(EntityFlag::ON_FIRE), "{kind:?} reached shade while still burning");
				assert_eq!(mob.ai_mut().unwrap().mob.target(), Some(w.player.into()));
				reached_cover = true;
				break;
			}
		}
		assert!(reached_cover, "{kind:?} fled away from the player and under the roof");
	}
}

#[test]
fn animals_breed_and_the_baby_grows_up() {
	let mut w = World::new();
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	let a = w.spawn(MobKind::Cow, 5.5, 5.5);
	let b = w.spawn(MobKind::Cow, 7.5, 5.5);
	// Feed both with wheat.
	w.ctx.players.get_mut(w.player).unwrap().inventory_mut().set(36, ItemStack::of("wheat"));
	interact(&mut w.ctx, a, w.player, Hand::Main, MobKind::Cow.food());
	interact(&mut w.ctx, b, w.player, Hand::Main, MobKind::Cow.food());
	assert!(mob_state(&w.ctx, a).unwrap().love > 0);
	w.ticks(300);
	let cows = w.mobs(MobKind::Cow);
	assert_eq!(cows.len(), 3, "a baby came");
	let baby = cows.into_iter().find(|id| mob_state(&w.ctx, *id).unwrap().is_baby()).unwrap();
	assert!(mob_state(&w.ctx, a).unwrap().age > 0, "the parents wait before they breed again");
	assert_eq!(mob_state(&w.ctx, a).unwrap().love, 0);
	// Food for a cow that waits does nothing.
	interact(&mut w.ctx, a, w.player, Hand::Main, MobKind::Cow.food());
	assert_eq!(mob_state(&w.ctx, a).unwrap().love, 0);

	mob_state_mut(&mut w.ctx, baby).unwrap().age = -2;
	w.ticks(3);
	let e = w.ctx.entities.get(baby).unwrap();
	assert_eq!(e.metadata().get(index::BABY), Some(&MetadataValue::Boolean(false)));
	assert_eq!(e.physics().unwrap().height, MobKind::Cow.entity_type().size().1);
}

#[test]
fn feeding_takes_the_item_in_survival() {
	let mut w = World::new();
	let pig = w.spawn(MobKind::Pig, 10.5, 10.5);
	w.ctx.players.get_mut(w.player).unwrap().inventory_mut().set(36, ItemStack::of("carrot").map(|i| i.with_count(2)));
	interact(&mut w.ctx, pig, w.player, Hand::Main, MobKind::Pig.food());
	let left = w.ctx.players.get(w.player).unwrap().inventory().get(36).map(|i| i.count());
	assert_eq!(left, Some(1));
	// Wheat is not pig food.
	let other = w.spawn(MobKind::Pig, 12.5, 10.5);
	w.ctx.players.get_mut(w.player).unwrap().inventory_mut().set(36, ItemStack::of("wheat"));
	interact(&mut w.ctx, other, w.player, Hand::Main, MobKind::Pig.food());
	assert_eq!(mob_state(&w.ctx, other).unwrap().love, 0);
}

#[test]
fn a_cow_follows_a_player_with_wheat() {
	let mut w = World::new();
	let cow = w.spawn(MobKind::Cow, 7.5, 0.5);
	w.ctx.players.get_mut(w.player).unwrap().inventory_mut().set(36, ItemStack::of("wheat"));
	w.ticks(100);
	let x = w.ctx.entities.get(cow).unwrap().position().x;
	assert!(x < 4.0, "the cow came to the player: x {x}");
}

#[test]
fn shears_and_grass() {
	let mut w = World::new();
	let sheep = w.spawn(MobKind::Sheep, 10.5, 10.5);
	let color = mob_state(&w.ctx, sheep).unwrap().color;
	shear(&mut w.ctx, sheep);
	assert!(mob_state(&w.ctx, sheep).unwrap().sheared);
	assert_eq!(w.ctx.entities.get(sheep).unwrap().metadata().get(index::SHEEP_WOOL), Some(&MetadataValue::Byte(color | 0x10)));
	assert!(w.items().iter().all(|n| n == &format!("minecraft:{}", wool(color))) && !w.items().is_empty());
	// The sheep eats grass in time (a chance of 1 in 1000 in each tick).
	let mut regrown = None;
	for _ in 0..10_000 {
		w.ticks(1);
		if !mob_state(&w.ctx, sheep).unwrap().sheared {
			regrown = Some(w.ctx.entities.get(sheep).unwrap().position());
			break;
		}
	}
	let p = regrown.expect("the wool grew again");
	let world = w.ctx.instances.get(w.instance).unwrap();
	let below = BlockPos::new(p.x.floor() as i32, FLOOR as i32 - 1, p.z.floor() as i32);
	assert_eq!(world.get_block(below), Some(DIRT), "the grass block under the sheep became dirt");
}

#[test]
fn a_chicken_lays_eggs() {
	let mut w = World::new();
	let chicken = w.spawn(MobKind::Chicken, 10.5, 10.5);
	mob_state_mut(&mut w.ctx, chicken).unwrap().egg_time = 5;
	w.ticks(10);
	assert_eq!(w.items(), vec!["minecraft:egg".to_string()]);
	assert!(mob_state(&w.ctx, chicken).unwrap().egg_time >= 5990);
}

#[test]
fn mobs_drop_their_loot() {
	let mut w = World::new();
	let cow = w.spawn(MobKind::Cow, 10.5, 10.5);
	w.ctx.kill(cow, DamageSource::player_attack(w.player));
	w.ticks(1);
	let items = w.items();
	assert!(items.iter().any(|i| i == "minecraft:beef"), "a cow drops beef: {items:?}");
	assert!(items.iter().all(|i| i == "minecraft:beef" || i == "minecraft:leather"));

	let baby = spawn(&mut w.ctx, w.instance, MobKind::Pig, Vec3::new(-10.5, FLOOR, -10.5)).unwrap();
	mob_state_mut(&mut w.ctx, baby).unwrap().age = -100;
	let before = w.items().len();
	w.ctx.kill(baby, DamageSource::generic());
	w.ticks(1);
	assert_eq!(w.items().len(), before, "a baby drops nothing");

	let state = MobState::new(MobKind::Sheep);
	assert!(loot(&state, true, false).iter().any(|(i, _, _)| *i == "cooked_mutton"));
}

#[test]
fn a_spider_climbs_a_wall() {
	let mut w = World::new();
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	for z in -3..=3 {
		for y in FLOOR as i32..FLOOR as i32 + 4 {
			w.ctx.instances.get_mut(w.instance).unwrap().set_block(BlockPos::new(14, y, z), STONE);
		}
	}
	let spider = w.spawn(MobKind::Spider, 11.0, 0.5);
	let mut highest = FLOOR;
	for _ in 0..60 {
		if let Some(e) = w.ctx.entities.get_mut(spider) {
			// Walk into the wall.
			let v = e.velocity();
			e.set_velocity(Vec3::new(0.2, v.y, v.z));
		}
		w.ticks(1);
		highest = highest.max(w.ctx.entities.get(spider).unwrap().position().y);
	}
	assert!(highest > FLOOR + 1.5, "the spider climbed: y {highest}");
}

#[test]
fn explosion_damage_is_vanilla() {
	let mut w = World::new();
	let p = w.ctx.players.get(w.player).unwrap().position;
	// At the feet with nothing between: impact 1, (1 + 1) / 2 * 7 * 6 + 1 = 43.
	let result = crate::explosion::explode(&mut w.ctx, w.instance, p, 3.0, None, false);
	assert_eq!(result.damaged.len(), 1);
	assert!(w.ctx.players.get(w.player).unwrap().is_dead());
	assert!(result.blocks.is_empty());
	assert!(crate::explosion::blast_resistance(STONE) >= 6.0);
	assert!(crate::explosion::blast_resistance(BEDROCK) > 1000.0);
}

#[test]
fn biome_spawn_lists() {
	assert!(!spawn_entries("minecraft:plains", MobCategory::Monster).is_empty());
	assert!(!spawn_entries("minecraft:plains", MobCategory::Creature).is_empty());
	assert!(spawn_entries("minecraft:mushroom_fields", MobCategory::Monster).is_empty());
	assert!(spawn_entries("minecraft:deep_ocean", MobCategory::Creature).is_empty());
	assert!(spawn_entries("minecraft:nether_wastes", MobCategory::Monster).is_empty());
	assert!(spawn_entries("minecraft:desert", MobCategory::Creature).is_empty());
}

#[test]
fn natural_spawning_respects_light_distance_and_caps() {
	// Day: full light, no monsters; creatures spawn on the grass at tick 400.
	let mut w = World::with(MobsPlugin::new());
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	w.ticks(400);
	let monsters = spawning::count(&w.ctx, w.instance, MobCategory::Monster);
	let creatures = spawning::count(&w.ctx, w.instance, MobCategory::Creature);
	assert_eq!(monsters, 0, "no monsters in the day");
	assert!(creatures > 0, "creatures spawned");
	// The player loads 17 x 17 chunks or fewer: a creature cap of 10 at most (the last group can
	// go over it by 3).
	assert!(creatures <= 10 + 3, "creatures {creatures}");

	// Night: monsters spawn, up to the cap (70 for 289 chunks), never near the player.
	let mut w = World::with(MobsPlugin::new().sky_darkness(11));
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Creative);
	let mut seen = std::collections::HashSet::new();
	for _ in 0..300 {
		w.ticks(1);
		for (id, e) in w.ctx.entities.iter().filter(|(_, e)| e.get::<MobState>().is_some()) {
			if seen.insert(id) {
				let p = e.position();
				let d = ((p.x - 0.5).powi(2) + (p.y - FLOOR).powi(2) + (p.z - 0.5).powi(2)).sqrt();
				assert!((23.9..=128.1).contains(&d), "a mob spawned {d} blocks from the player");
				let s = e.get::<MobState>().unwrap();
				assert_eq!(s.persistent, s.kind.is_animal(), "natural monsters can despawn");
			}
		}
	}
	let monsters = spawning::count(&w.ctx, w.instance, MobCategory::Monster);
	assert!(monsters > 0, "monsters spawned at night");
	assert!(monsters <= 70 + 3, "monsters {monsters}");

	// Peaceful: the monsters go away.
	crate::survival::SurvivalRules::get_mut(&mut w.ctx).unwrap().difficulty = Difficulty::Peaceful;
	w.ticks(2);
	assert_eq!(spawning::count(&w.ctx, w.instance, MobCategory::Monster), 0);
}

#[test]
fn far_monsters_despawn() {
	let mut w = World::new();
	let zombie = w.spawn(MobKind::Zombie, 10.5, 10.5);
	mob_state_mut(&mut w.ctx, zombie).unwrap().persistent = false;
	w.ctx.entities.get_mut(zombie).unwrap().teleport(Vec3::new(200.5, FLOOR, 0.5), 0.0, 0.0);
	w.ticks(2);
	assert!(w.ctx.entities.get(zombie).is_none(), "a monster 200 blocks away despawns");
	let persistent = w.spawn(MobKind::Zombie, 10.5, 10.5);
	w.ctx.entities.get_mut(persistent).unwrap().teleport(Vec3::new(200.5, FLOOR, 0.5), 0.0, 0.0);
	w.ticks(2);
	assert!(w.ctx.entities.get(persistent).is_some(), "a persistent monster stays");
}

#[test]
fn creature_spawn_needs_grass() {
	let mut w = World::new();
	let rules = MobRules::default();
	let pos = BlockPos::new(30, FLOOR as i32, 30);
	assert!(spawning::can_spawn_at(&mut w.ctx, w.instance, pos, MobKind::Cow, &rules));
	w.ctx.instances.get_mut(w.instance).unwrap().set_block(BlockPos::new(30, FLOOR as i32 - 1, 30), STONE);
	assert!(!spawning::can_spawn_at(&mut w.ctx, w.instance, pos, MobKind::Cow, &rules));
	// No space for the head.
	w.ctx.instances.get_mut(w.instance).unwrap().set_block(BlockPos::new(31, FLOOR as i32 + 1, 30), STONE);
	assert!(!spawning::can_spawn_at(&mut w.ctx, w.instance, BlockPos::new(31, FLOOR as i32, 30), MobKind::Cow, &rules));
}

#[test]
fn damage_scales_with_difficulty() {
	use super::goals::scale_damage;
	assert_eq!(scale_damage(3.0, Difficulty::Easy), 2.5);
	assert_eq!(scale_damage(3.0, Difficulty::Normal), 3.0);
	assert_eq!(scale_damage(3.0, Difficulty::Hard), 4.5);
	assert_eq!(scale_damage(1.0, Difficulty::Easy), 1.0);
	assert_eq!(scale_damage(3.0, Difficulty::Peaceful), 0.0);
}
