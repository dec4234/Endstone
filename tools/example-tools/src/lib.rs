//! Shared tools for the playable examples and testbeds.

mod chunk_performance;

use scaffolding_core::command::{ArgumentType, argument, literal};
use scaffolding_core::event::PlayerPreJoin;
use scaffolding_core::{GameContext, Plugin};
use scaffolding_debug::DebugScoreboardPlugin;

/// The debug scoreboard, `/chunkperformance` and `/flyspeed`.
/// Register `VanillaCommandsPlugin` for `/tp`, `/gamemode` and the other vanilla commands.
///
/// ```ignore
/// Server::builder(config).plugin(ExampleTools::new().operator_by_default()).build().run().await
/// ```
#[derive(Default)]
pub struct ExampleTools {
	operator_by_default: bool,
}

impl ExampleTools {
	/// The tools, with no operators by default.
	pub fn new() -> Self {
		Self::default()
	}

	/// Makes each player that joins an operator, with the permission level of
	/// `ServerConfig::op_permission_level`. Use it only on servers for development and testing.
	pub fn operator_by_default(mut self) -> Self {
		self.operator_by_default = true;
		self
	}
}

impl Plugin for ExampleTools {
	fn name(&self) -> &str {
		"example_tools"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		DebugScoreboardPlugin.on_enable(ctx);
		chunk_performance::register(ctx);

		if self.operator_by_default {
			ctx.events.on(|ctx, e: &mut PlayerPreJoin| {
				e.permission_level = e.permission_level.max(ctx.config.op_permission_level);
			});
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
	use scaffolding_core::{CommandSender, Instance, Vec3, testing};

	#[test]
	fn flight_speed_commands_keep_the_multiplier_across_game_modes_and_dimensions() {
		let mut ctx = testing::context();
		ExampleTools::new().on_enable(&mut ctx);
		let world = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, VoidGenerator));
		let nether = ctx.instances.add(Instance::new(DimensionType::THE_NETHER, VoidGenerator));
		let position = Vec3::new(0.5, 64.0, 0.5);
		let (player, mut client) = testing::add_player(&mut ctx, "Alex", world, position, GameMode::Survival);
		let sender = CommandSender::Player(player);
		client.packets();

		ctx.players.get_mut(player).unwrap().set_game_mode(GameMode::Creative);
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

		ctx.players.get_mut(player).unwrap().set_game_mode(GameMode::Spectator);
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.5 && a.flags.flying())));
		ctx.transfer(player, nether, position);
		testing::tick(&mut ctx);
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.5 && a.flags.flying())));

		ctx.execute_command(sender, "/flyspeed 1");
		assert!(client.packets().iter().any(|p| matches!(p, Packet::PlayerAbilities(a) if a.flying_speed == 0.05)));
	}
}
