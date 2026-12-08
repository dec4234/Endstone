use scaffolding_core::GameContext;
use scaffolding_core::command::literal;
use scaffolding_core::event::ServerTick;
use scaffolding_core::instance::{ChunkPerformance, InstanceId};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct ChunkSample {
	instance: InstanceId,
	at: Instant,
	work: ChunkPerformance,
}

pub(super) fn register(ctx: &mut GameContext) {
	ctx.commands.register(literal("chunkperformance").executes(|ctx, cmd| {
		let player = ctx.players.get_mut(cmd.player()?).ok_or("You are not online")?;
		if player.detach::<ChunkSample>().is_some() {
			player.send_action_bar("");
			cmd.reply(ctx, "Chunk performance off");
		} else {
			let instance = player.instance();
			let work = ctx.instances.get(instance).ok_or("Your instance is unavailable")?.chunk_performance();
			player.attach(ChunkSample {
				instance,
				at: Instant::now(),
				work,
			});
			cmd.reply(ctx, "Chunk performance on");
		}
		Ok(())
	}));

	ctx.events.listen::<ServerTick>().handle(|ctx, _| {
		let now = Instant::now();
		for (_, player) in ctx.players.iter_mut() {
			let instance = player.instance();
			let Some(sample) = player.get_mut::<ChunkSample>() else { continue };
			let elapsed = now.duration_since(sample.at);
			if instance == sample.instance && elapsed < Duration::from_secs(1) {
				continue;
			}
			let Some(world) = ctx.instances.get(instance) else { continue };
			let work = world.chunk_performance();
			let previous = *sample;
			*sample = ChunkSample {
				instance,
				at: now,
				work,
			};
			if instance != previous.instance {
				continue;
			}

			let generated = work.generated.saturating_sub(previous.work.generated);
			let loaded = work.loaded.saturating_sub(previous.work.loaded);
			let time = if generated == 0 {
				"—".to_string()
			} else {
				let generation = work.generation_time.saturating_sub(previous.work.generation_time);
				format!("{:.2} ms", generation.as_secs_f64() * 1000.0 / generated as f64)
			};
			let seconds = elapsed.as_secs_f64();
			player.send_action_bar(format!("Chunks/s  Gen {:.1}  Load {:.1}  |  Avg gen {time}", generated as f64 / seconds, loaded as f64 / seconds));
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ExampleTools;
	use scaffolding_core::instance::chunk::ChunkPos;
	use scaffolding_core::instance::dimension::DimensionType;
	use scaffolding_core::instance::generator::VoidGenerator;
	use scaffolding_core::player::gamemode::GameMode;
	use scaffolding_core::sandstone::protocol::packets::Packet;
	use scaffolding_core::{CommandSender, Instance, Plugin, Vec3, testing};

	#[test]
	fn action_bar_is_opt_in_and_clears_when_disabled() {
		let mut ctx = testing::context();
		ExampleTools::new().on_enable(&mut ctx);
		let instance = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, VoidGenerator));
		let spawn = Vec3::new(0.5, 64.0, 0.5);
		let (alex, mut enabled_client) = testing::add_player(&mut ctx, "Alex", instance, spawn, GameMode::Creative);
		let (_, mut other_client) = testing::add_player(&mut ctx, "Steve", instance, spawn, GameMode::Creative);
		let sender = CommandSender::Player(alex);

		testing::tick(&mut ctx);
		assert!(!enabled_client.packets().iter().any(|p| matches!(p, Packet::SetActionBarText(_))));
		ctx.execute_command(sender, "/chunkperformance");
		ctx.instances.get_mut(instance).unwrap().load_chunk(ChunkPos::new(100, 100));
		ctx.players.get_mut(alex).unwrap().get_mut::<ChunkSample>().unwrap().at -= Duration::from_secs(1);
		testing::tick(&mut ctx);
		assert!(
			enabled_client
				.packets()
				.iter()
				.any(|p| matches!(p, Packet::SetActionBarText(bar) if bar.action_bar_text.to_plain().contains(" ms")))
		);
		assert!(!other_client.packets().iter().any(|p| matches!(p, Packet::SetActionBarText(_))));

		ctx.execute_command(sender, "/chunkperformance");
		assert!(
			enabled_client
				.packets()
				.iter()
				.any(|p| matches!(p, Packet::SetActionBarText(bar) if bar.action_bar_text.to_plain().is_empty()))
		);
		assert!(ctx.players.get(alex).unwrap().get::<ChunkSample>().is_none());
	}
}
