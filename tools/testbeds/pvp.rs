//! Manual test for melee, projectiles and defensive gear with `scaffolding-vanilla`'s `PvpPlugin`.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin pvp`. Add `-- --legacy` to test legacy combat.
//! Connect to `127.0.0.1:25565` in either mode. Players join in survival mode on an offline server.
//!
//! - Hit the three iron golems in front of spawn with the sword or axe. Compare rapid hits with
//!   fully charged attacks in modern mode.
//! - Try the bow, crossbow, trident and ender pearls. Arrows are in your inventory.
//! - Throw snowballs and eggs at the golems. Look for impact particles while the golems stay still
//!   and take no damage. Eggs can hatch on impact.
//! - Join with a second player to test shield blocking and the offhand totem of undying.
//! - Watch the chat for the damage type and amount after each uncancelled hit.
use scaffolding::event::{EntityDamage, PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::player::gamemode::GameMode;
use scaffolding::sandstone::protocol::game::world::block_states::STONE;
use scaffolding::vanilla::{CombatStyle, PvpPlugin, SurvivalPlugin};
use scaffolding::{Entity, EntityType, GameContext, Instance, ItemStack, Plugin, Priority, Server, ServerConfig, Vec3};
use scaffolding_example_tools::ExampleTools;

struct Arena;

impl Plugin for Arena {
	fn name(&self) -> &str {
		"pvp-testbed"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let dimension = DimensionType::OVERWORLD;
		let world = ctx
			.instances
			.add(Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(STONE, 4)], "minecraft:plains")));
		let y = ctx.instances.get(world).unwrap().spawn.y as f64;
		for z in [3.5, 8.5, 13.5] {
			ctx.spawn_entity(world, Entity::new(EntityType::from_name("iron_golem").unwrap(), Vec3::new(0.5, y, z)));
		}
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.position = Some(Vec3::new(0.5, y, 0.5));
			e.game_mode = GameMode::Survival;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let p = ctx.players.get_mut(e.player).unwrap();
			for (slot, name, count) in [
				(36, "diamond_sword", 1),
				(37, "bow", 1),
				(38, "crossbow", 1),
				(39, "trident", 1),
				(40, "snowball", 16),
				(41, "egg", 16),
				(42, "ender_pearl", 16),
				(43, "diamond_axe", 1),
				(44, "shield", 1),
				(45, "totem_of_undying", 1),
				(9, "arrow", 64),
			] {
				p.inventory_mut().set(slot, ItemStack::of(name).unwrap().with_count(count));
			}
		});
		ctx.events.listen::<EntityDamage>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
			let kind = ctx.damage_types.name(e.source.damage_type).unwrap_or_default().to_owned();
			let line = format!("{} damage {:.2}", kind, e.amount);
			for p in ctx.players.in_instance(e.instance) {
				p.send_message(line.as_str());
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let legacy = std::env::args().any(|arg| arg == "--legacy");
	let config = ServerConfig {
		bind_address: "127.0.0.1:25565".into(),
		view_distance: 4,
		..ServerConfig::default()
	};
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	let style = if legacy {
		CombatStyle::Legacy
	} else {
		CombatStyle::Modern
	};
	Server::builder(config)
		.plugin(Arena)
		.plugin(ExampleTools::new())
		.plugin(SurvivalPlugin::new())
		.plugin(PvpPlugin {
			style,
			..PvpPlugin::default()
		})
		.build()
		.run()
		.await
}
