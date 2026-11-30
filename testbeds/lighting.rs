//! Manual test for block light and skylight.
//!
//! Usage: `cargo run -p endstone-testbeds --bin lighting`, then in the game (creative mode):
//! - `/room`: go into a closed stone room. It is dark (sky light 0).
//! - Place a torch (by hand or with `/torch`). The room gets light. Break it: the room is dark again.
//! - `/light`: the sky light and block light that the server has at your feet. Compare with the
//!   light that the client shows on the F3 screen.
//! - Rejoin, or press F3 + A: the client shows the same light (the server sends its light with
//!   the chunks).
//! - Outside: the stone roof at Y -50 east of the spawn makes a shadow (sky light 14), the glass
//!   roof next to it does not.
//! - `/go bright` and `/go calc`: the same map with `Lighting::FullBright` (everything at full
//!   light, also in the room) and with `Lighting::Calculated`.

use endstone::command::{ArgumentType, CommandResult, argument, literal};
use endstone::event::{PlayerJoin, PlayerPreJoin};
use endstone::instance::block::default_state;
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{AIR, BEDROCK, DIRT, GLASS, GRASS_BLOCK, STONE};
use endstone::{BlockPos, GameContext, Instance, InstanceId, Lighting, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};

/// The floor of the map: the first block above the grass.
const FLOOR: i32 = -58;
/// The room: stone walls from 4 to 12 on X and Z, from the floor to its roof at `FLOOR + 5`.
const ROOM: (i32, i32) = (4, 12);

/// A flat map with the room, a stone roof and a glass roof.
fn map(lighting: Lighting) -> Instance {
	let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 2), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
	let mut instance = Instance::new(DimensionType::OVERWORLD, FlatGenerator::new(&DimensionType::OVERWORLD, &layers, "minecraft:plains")).with_lighting(lighting);
	let (min, max) = ROOM;
	for x in min..=max {
		for z in min..=max {
			for y in FLOOR..=FLOOR + 5 {
				if x == min || x == max || z == min || z == max || y == FLOOR + 5 {
					instance.set_block(BlockPos::new(x, y, z), STONE);
				}
			}
		}
	}
	// Two roofs on the east side of the spawn, 8 blocks above the floor.
	for x in 20..26 {
		for z in -3..3 {
			instance.set_block(BlockPos::new(x, FLOOR + 8, z), STONE);
			instance.set_block(BlockPos::new(x, FLOOR + 8, z + 8), GLASS);
		}
	}
	instance
}

struct Maps {
	calc: InstanceId,
	bright: InstanceId,
}

fn feet(ctx: &GameContext, player: PlayerId) -> Result<(InstanceId, BlockPos), String> {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let at = p.location().position;
	Ok((p.instance(), BlockPos::containing(at.x, at.y, at.z)))
}

fn light(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let (instance, pos) = feet(ctx, player)?;
	let instance = ctx.instances.get(instance).ok_or("No instance")?;
	let show = |v: Option<u8>| v.map_or("not lit".to_string(), |v| v.to_string());
	let text = format!(
		"At {} {} {}: sky light {}, block light {} ({:?})",
		pos.x,
		pos.y,
		pos.z,
		show(instance.sky_light(pos)),
		show(instance.block_light(pos)),
		instance.lighting()
	);
	ctx.players.get(player).ok_or("You are not online")?.send_message(text);
	Ok(())
}

fn torch(ctx: &mut GameContext, player: PlayerId) -> CommandResult {
	let (instance, pos) = feet(ctx, player)?;
	let instance = ctx.instances.get_mut(instance).ok_or("No instance")?;
	if instance.get_block(pos) != Some(AIR) {
		return Err("There is a block at your feet".into());
	}
	instance.set_block(pos, default_state("torch").expect("torch is a block"));
	Ok(())
}

fn teleport(ctx: &mut GameContext, player: PlayerId, x: f64, z: f64) -> CommandResult {
	let p = ctx.players.get_mut(player).ok_or("You are not online")?;
	p.teleport(Vec3::new(x, FLOOR as f64, z), -45.0, 20.0);
	Ok(())
}

fn go(ctx: &mut GameContext, player: PlayerId, target: &str) -> CommandResult {
	let maps = ctx.resources.get::<Maps>().ok_or("No maps")?;
	let instance = if target == "bright" {
		maps.bright
	} else {
		maps.calc
	};
	let position = ctx.players.get(player).ok_or("You are not online")?.location().position;
	ctx.transfer(player, instance, position);
	Ok(())
}

struct Lights;

impl Plugin for Lights {
	fn name(&self) -> &str {
		"lighting"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let calc = ctx.instances.add(map(Lighting::Calculated));
		let bright = ctx.instances.add(map(Lighting::FullBright));
		ctx.resources.insert(Maps {
			calc,
			bright,
		});

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(calc);
			e.game_mode = GameMode::Creative;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message(TextComponent::new("Lighting test. ").append(TextComponent::new("/room /out /torch /light /go <calc|bright>").color(TextColor::Aqua)));
			}
		});
		let center = (ROOM.0 + ROOM.1) as f64 / 2.0 + 0.5;
		ctx.commands.register(literal("room").executes(move |ctx, cmd| teleport(ctx, cmd.player()?, center, center)));
		ctx.commands.register(literal("out").executes(|ctx, cmd| teleport(ctx, cmd.player()?, 0.5, 0.5)));
		ctx.commands.register(literal("torch").executes(|ctx, cmd| torch(ctx, cmd.player()?)));
		ctx.commands.register(literal("light").executes(|ctx, cmd| light(ctx, cmd.player()?)));
		let target = ArgumentType::enumeration(["calc", "bright"]);
		ctx.commands.register(literal("go").then(argument("map", target).executes(|ctx, cmd| {
			let target = cmd.args.string("map").expect("checked by the parse").to_string();
			go(ctx, cmd.player()?, &target)
		})));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Lights).plugin(DebugScoreboardPlugin).plugin(LoggingPlugin).build().run().await
}
