//! Shared tools for the playable examples and testbeds.

mod chunk_performance;

use scaffolding_core::command::{ArgumentType, argument, literal};
use scaffolding_core::{GameContext, Plugin};
use scaffolding_debug::DebugScoreboardPlugin;
use scaffolding_vanilla::commands::{game_mode_command, teleport_command};

/// The debug scoreboard, `/chunkperformance`, and commands for teleporting (operators only), changing game mode and setting flight speed.
pub struct ExampleTools;

impl Plugin for ExampleTools {
	fn name(&self) -> &str {
		"example_tools"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		DebugScoreboardPlugin.on_enable(ctx);
		chunk_performance::register(ctx);

		ctx.commands.register(game_mode_command(false));
		for name in ["tp", "teleport"] {
			ctx.commands.register(teleport_command(name));
		}
		ctx.commands
			.register(literal("flyspeed").then(argument("multiplier", ArgumentType::integer_range(1, 10)).executes(|ctx, cmd| {
				let multiplier = cmd.args.integer("multiplier").ok_or("Specify a flight speed multiplier from 1 to 10")?;
				let player = ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?;
				player.set_flight_speed_multiplier(multiplier as f32)?;
				cmd.reply(ctx, format!("Flight speed set to {multiplier}x"));
				Ok(())
			})));
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		DebugScoreboardPlugin.on_disable(ctx);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::dimension::DimensionType;
	use scaffolding_core::instance::generator::VoidGenerator;
	use scaffolding_core::player::gamemode::GameMode;
	use scaffolding_core::sandstone::protocol::packets::Packet;
	use scaffolding_core::{CommandSender, Entity, EntityType, Instance, Vec3, testing};

	#[test]
	fn flight_speed_commands_keep_the_multiplier_across_game_modes_and_dimensions() {
		let mut ctx = testing::context();
		ExampleTools.on_enable(&mut ctx);
		let world = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, VoidGenerator));
		let nether = ctx.instances.add(Instance::new(DimensionType::THE_NETHER, VoidGenerator));
		let position = Vec3::new(0.5, 64.0, 0.5);
		let (player, mut client) = testing::add_player(&mut ctx, "Alex", world, position, GameMode::Survival);
		let sender = CommandSender::Player(player);
		client.packets();

		ctx.execute_command(sender, "/gamemode creative");
		assert_eq!(ctx.players.get(player).unwrap().game_mode, GameMode::Creative);
		client.packets();

		ctx.execute_command(sender, "/flyspeed 10");
		assert!(
			client
				.packets()
				.iter()
				.any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.5 && a.flags.creative_mode()))
		);
		for invalid in ["/flyspeed 0", "/flyspeed 11", "/flyspeed 1.5"] {
			ctx.execute_command(sender, invalid);
			assert!(client.packets().iter().all(|p| !matches!(p, Packet::PlayerAbilities(_))));
		}

		for invalid in [-1.0, f32::INFINITY, f32::NAN] {
			assert!(ctx.players.get_mut(player).unwrap().set_flight_speed_multiplier(invalid).is_err());
		}
		assert!(client.packets().is_empty());

		ctx.execute_command(sender, "/gamemode spectator");
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.5 && a.flags.flying())));
		ctx.transfer(player, nether, position);
		testing::tick(&mut ctx);
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.5 && a.flags.flying())));

		ctx.execute_command(sender, "/flyspeed 1");
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.05)));
	}

	#[test]
	fn teleport_uses_java_coordinate_target_and_facing_forms() {
		let mut ctx = testing::context();
		ExampleTools.on_enable(&mut ctx);
		let world = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, VoidGenerator));
		let nether = ctx.instances.add(Instance::new(DimensionType::THE_NETHER, VoidGenerator));
		let spawn = Vec3::new(0.5, 64.0, 0.5);
		let (alex, _) = testing::add_player(&mut ctx, "Alex", world, spawn, GameMode::Creative);
		let (steve, _) = testing::add_player(&mut ctx, "Steve", nether, spawn, GameMode::Creative);
		let sender = CommandSender::Player(alex);
		ctx.execute_command(sender, "/tp 8 70 8");
		testing::tick(&mut ctx);
		assert_eq!(ctx.players.get(alex).unwrap().position, spawn);
		ctx.set_permission_level(alex, 2);
		let mob = Entity::new(EntityType::from_name("minecraft:pig").unwrap(), spawn);
		let mob = ctx.spawn_entity(world, mob).unwrap();

		ctx.execute_command(sender, "/tp ^ ^1 ^2");
		testing::tick(&mut ctx);
		let position = ctx.players.get(alex).unwrap().position;
		assert!((position.x - 0.5).abs() < 1e-6 && (position.y - 65.0).abs() < 1e-6 && (position.z - 2.5).abs() < 1e-6);

		ctx.execute_command(sender, "/tp @s 8 70 8 -45 20");
		testing::tick(&mut ctx);
		let player = ctx.players.get(alex).unwrap();
		assert_eq!(player.position, Vec3::new(8.5, 70.0, 8.5));
		assert_eq!((player.yaw, player.pitch), (-45.0, 20.0));

		ctx.execute_command(sender, "/tp @s ~ ~ ~ ~15 ~-5");
		testing::tick(&mut ctx);
		let player = ctx.players.get(alex).unwrap();
		assert_eq!((player.yaw, player.pitch), (-30.0, 15.0));

		ctx.execute_command(sender, "/teleport Alex Steve");
		testing::tick(&mut ctx);
		assert_eq!(ctx.players.get(alex).unwrap().instance(), nether);

		ctx.execute_command(CommandSender::Console, "/tp @a 0 80 0 facing 10 80 0");
		testing::tick(&mut ctx);
		for id in [alex, steve] {
			let player = ctx.players.get(id).unwrap();
			assert_eq!(player.instance(), world);
			assert_eq!(player.position, Vec3::new(0.5, 80.0, 0.5));
			assert_eq!((player.yaw, player.pitch), (-90.0, 0.0));
		}

		ctx.execute_command(sender, "/tp @s 0 80 1 facing entity Steve eyes");
		testing::tick(&mut ctx);
		let player = ctx.players.get(alex).unwrap();
		assert_eq!(player.position, Vec3::new(0.5, 80.0, 1.5));
		assert!(player.pitch < 0.0);

		ctx.execute_command(sender, "/tp @e[type=minecraft:pig] Steve");
		testing::tick(&mut ctx);
		let entity = ctx.entities.get(mob).unwrap();
		assert_eq!(entity.position().x, 0.5);
		assert_eq!(entity.position().z, 0.5);
		assert!(entity.position().y > 79.0);

		ctx.execute_command(sender, "/tp @s 9 90 9 NaN 0");
		testing::tick(&mut ctx);
		assert_eq!(ctx.players.get(alex).unwrap().position, Vec3::new(0.5, 80.0, 1.5));
	}
}
