//! Blocks: set blocks, stop block changes in an area, and change a block when it is placed.
//!
//! Run: `cargo run --example blocks`, then in the game (creative mode):
//! - The square in the stone border is protected. You cannot break or place blocks in it.
//! - Place an oak log out of the square: it turns to the face that you click.
//! - Fly beyond spawn and use `/chunks` to inspect streaming. With two clients, check that
//!   edits appear for both players and that cancelled edits leave no ghost blocks.

use scaffolding::command::{CommandResult, literal};
use scaffolding::event::{BlockBreak, BlockPlace, PlayerPreJoin};
use scaffolding::instance::block::{BlockPos, with_property};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::instance::placement::{BlockPlacementRule, PlacementState};
use scaffolding::player::gamemode::GameMode;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK, STONE};
use scaffolding::sandstone::protocol::packets::packet_parts::block::BlockFace;
use scaffolding::{Cancellable, GameContext, Instance, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;

/// The half size of the protected square around 0, 0.
const SIZE: i32 = 8;

fn protected(pos: BlockPos) -> bool {
	pos.x.abs() <= SIZE && pos.z.abs() <= SIZE
}

fn warn(ctx: &GameContext, player: PlayerId) {
	if let Some(p) = ctx.players.get(player) {
		p.send_action_bar(TextComponent::new("This area is protected").color(TextColor::Red));
	}
}

fn chunks(ctx: &GameContext, player: PlayerId) -> CommandResult {
	let p = ctx.players.get(player).ok_or("You are not online")?;
	let loaded = ctx.instances.get(p.instance()).map_or(0, |instance| instance.loaded_chunk_count());
	let view = p.chunk_view().ok_or("You have no chunks")?;
	p.send_message(format!(
		"The instance has {loaded} loaded chunks. Your view: center {}, {} and radius {}.",
		view.center_x, view.center_z, view.radius
	));
	Ok(())
}

/// A placement rule changes the block state that the server places. This rule gives a log the
/// axis of the clicked face. Return `None` to cancel the place.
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

struct Blocks;

impl Plugin for Blocks {
	fn name(&self) -> &str {
		"blocks"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let mut instance = Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains"));

		// Set blocks before the instance is added. The world starts at y = -64, so the grass layer is
		// at y = -61 and the border goes on top of it at y = -60.
		for i in -SIZE - 1..=SIZE + 1 {
			for (x, z) in [(i, -SIZE - 1), (i, SIZE + 1), (-SIZE - 1, i), (SIZE + 1, i)] {
				instance.set_block(BlockPos::new(x, -60, z), STONE);
			}
		}
		let world = ctx.instances.add(instance);

		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.game_mode = GameMode::Creative;
		});

		// Cancel a break or a place, and the server sends the old block back to the client.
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

		// The rule is for one block name. The core has no vanilla rules, so add the rules that
		// your game needs.
		ctx.placement_rules.register("oak_log", LogAxis);
		ctx.commands.register(literal("chunks").executes(|ctx, cmd| chunks(ctx, cmd.player()?)));
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Blocks).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
