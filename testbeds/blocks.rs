//! Milestone 4 test: chunks and blocks.
//!
//! Usage: `cargo run -p endstone-testbeds --bin blocks`, then in the game (creative mode):
//! - Fly far in any direction. The chunks load in front of you and unload behind you.
//! - Break and place blocks. Other players see the changes.
//! - Blocks in the protected square around the spawn point cannot change. The server cancels
//!   the break or the place, and the client does not keep a ghost block.
//! - Place an oak log: a placement rule turns it to the clicked face.
//! - `/chunks`: show the loaded chunks of the instance and your chunk view.

use endstone::command::{CommandResult, literal};
use endstone::event::{BlockBreak, BlockPlace, PlayerJoin, PlayerPreJoin};
use endstone::instance::block::{BlockPos, with_property};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::instance::placement::{BlockPlacementRule, PlacementState};
use endstone::player::gamemode::GameMode;
use endstone::plugin::builtin::LoggingPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK, STONE};
use endstone::sandstone::protocol::packets::packet_parts::block::BlockFace;
use endstone::{Cancellable, GameContext, Instance, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};

/// The half size of the protected square around 0, 0.
const PROTECTED: i32 = 8;

fn protected(pos: BlockPos) -> bool {
	pos.x.abs() <= PROTECTED && pos.z.abs() <= PROTECTED
}

/// A log gets the axis of the clicked face, the same as vanilla.
struct LogAxis;

impl BlockPlacementRule for LogAxis {
	fn block_place(&self, state: &PlacementState) -> Option<i32> {
		let axis = match state.face {
			BlockFace::Top | BlockFace::Bottom => "y",
			BlockFace::North | BlockFace::South => "z",
			BlockFace::West | BlockFace::East => "x",
		};
		with_property(state.block, "axis", axis)
	}
}

fn chunks(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let loaded = ctx.instances.get(p.instance()).map_or(0, |i| i.loaded_chunk_count());
	let view = p.chunk_view().ok_or("You have no chunks")?;
	p.send_message(format!(
		"The instance has {loaded} loaded chunks. Your view: center {}, {} and radius {}.",
		view.center_x, view.center_z, view.radius
	));
	Ok(())
}

fn warn(ctx: &GameContext, player: PlayerId) {
	if let Some(p) = ctx.players.get(player) {
		p.send_action_bar(TextComponent::new("The spawn area is protected").color(TextColor::Red));
	}
}

struct Blocks;

impl Plugin for Blocks {
	fn name(&self) -> &str {
		"blocks"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(STONE, 2), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let mut instance = Instance::new(DimensionType::OVERWORLD, FlatGenerator::new(&DimensionType::OVERWORLD, &layers, "minecraft:plains"));
		// Show the protected square with a stone border.
		for i in -PROTECTED - 1..=PROTECTED + 1 {
			for (x, z) in [(i, -PROTECTED - 1), (i, PROTECTED + 1), (-PROTECTED - 1, i), (PROTECTED + 1, i)] {
				instance.set_block(BlockPos::new(x, -59, z), STONE);
			}
		}
		let id = ctx.instances.add(instance);
		ctx.placement_rules.register("oak_log", LogAxis);

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(id);
			e.game_mode = GameMode::Creative;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get(e.player) {
				p.send_message("Fly far, break and place blocks. The square in the stone border is protected. Use /chunks to see the loaded chunks.");
			}
		});
		ctx.events.on(|ctx, e: &mut BlockBreak| {
			if protected(e.position) {
				e.cancel();
				warn(ctx, e.player);
			}
		});
		ctx.events.on(|ctx, e: &mut BlockPlace| {
			if protected(e.position) {
				e.cancel();
				warn(ctx, e.player);
			}
		});
		ctx.commands.register(literal("chunks").executes(|ctx, cmd| chunks(ctx, cmd.player()?)));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Blocks).plugin(LoggingPlugin).build().run().await
}
