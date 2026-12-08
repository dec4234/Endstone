//! The player UI: a sidebar, a boss bar, titles, the tab list, teams, sounds, particles,
//! holograms and a dialog form.
//!
//! Run: `cargo run --example player_ui`, then connect to `localhost` with a 26.3 client.
//!
//! - The sidebar changes each tick (the tick, your position and the time to the next round).
//!   Only the changed lines go to the client, so it does not flicker.
//! - The boss bar counts down from 10 seconds. At 0, you get a title, a sound and particles,
//!   and the countdown starts again.
//! - Near the spawn point there is a hologram with a live tick counter, a block display and an
//!   item display.
//! - `/form` opens a dialog form. The text that you type comes back to the server in a handler.
//! - `/debugscoreboard` shows the debug sidebar in front of the game sidebar, and hides it again.

use scaffolding::command::literal;
use scaffolding::entity::display::{self, BlockDisplay, ItemDisplay, TextDisplay};
use scaffolding::event::{PlayerJoin, PlayerPreJoin, ServerTick};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIAMOND_BLOCK, DIRT, GRASS_BLOCK};
use scaffolding::ui::{
	BossBar, BossBarColor, BossBarId, BossBarStyle, Button, Dialog, DisplaySlot, Input, Objective, Particle, ParticleEffect, Sidebar, SidebarLine, Sound, SoundCategory, TabEntry, Team, Title,
};
use scaffolding::{EntityId, GameContext, Instance, InstanceId, ItemStack, Plugin, Server, ServerConfig, TextColor, TextComponent, Vec3};
use scaffolding_example_tools::ExampleTools;

/// The length of one round, in ticks.
const ROUND_TICKS: u64 = 200;
const SIDEBAR_KEY: &str = "player_ui";

/// The IDs that the listeners need. A resource: one value for the server.
struct Ui {
	world: InstanceId,
	bar: BossBarId,
	hologram: EntityId,
}

struct PlayerUi;

impl Plugin for PlayerUi {
	fn name(&self) -> &str {
		"player_ui"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| e.set_instance(world));
		let spawn = ctx.instances.get(world).expect("just added").spawn.position();

		// Holograms: a text display that always faces the player, a block display and a turning
		// item display.
		let at = |dx: f64, dy: f64, dz: f64| Vec3::new(spawn.x + dx, spawn.y + dy, spawn.z + dz);
		let hologram = TextDisplay::new("Player UI example").text_shadow(true).entity(at(0.0, 2.5, 4.0));
		let hologram = ctx.spawn_entity(world, hologram).expect("the instance exists");
		let block = BlockDisplay::new(DIAMOND_BLOCK).scale(0.5).translation(-0.25, 0.0, -0.25).brightness(15, 15).entity(at(-2.0, 1.0, 4.0));
		ctx.spawn_entity(world, block);
		if let Some(item) = ItemStack::of("diamond_sword") {
			ctx.spawn_entity(world, ItemDisplay::new(item).scale(0.8).entity(at(2.0, 1.5, 4.0)));
		}

		// A boss bar for all players.
		let bar = ctx.boss_bars.add(BossBar::new("Next round").color(BossBarColor::Green).style(BossBarStyle::TenNotches));

		// The tab list: an objective with the join count of each player, and a custom entry.
		ctx.scoreboard.add("rounds", Objective::new("Rounds"));
		ctx.scoreboard.set_display(DisplaySlot::List, Some("rounds"));
		ctx.tab_list
			.add(TabEntry::new("scaffolding").display(TextComponent::new("Made with Scaffolding").color(TextColor::Aqua)).order(-1));

		// A team with a prefix and no friendly fire.
		ctx.teams.add(
			"players",
			Team::new().color(TextColor::Yellow).prefix(TextComponent::new("[Player] ").color(TextColor::Gray)).friendly_fire(false),
		);

		ctx.resources.insert(Ui {
			world,
			bar,
			hologram,
		});

		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let Some(ui) = ctx.resources.get::<Ui>() else { return };
			let bar = ui.bar;
			let Some(player) = ctx.players.get_mut(e.player) else { return };
			let name = player.name.clone();
			player.set_tab_list(
				TextComponent::new("Scaffolding").color(TextColor::Gold).bold(true),
				TextComponent::new("Type /form to open a dialog").color(TextColor::Gray),
			);
			player
				.sidebars_mut()
				.set(SIDEBAR_KEY, Sidebar::new(TextComponent::new("Player UI").color(TextColor::Yellow).bold(true)));
			player.show_title(&Title::new(TextComponent::new("Welcome").color(TextColor::Gold)).subtitle(format!("Hello, {name}")).times(10, 40, 10));
			ctx.teams.add_member("players", name);
			if let Some(bar) = ctx.boss_bars.get_mut(bar) {
				bar.add_viewer(e.player);
			}
		});

		ctx.events.on(|ctx, e: &mut ServerTick| update(ctx, e.tick));

		ctx.commands.register(literal("form").executes(|ctx, cmd| {
			let id = cmd.player()?;
			ctx.show_dialog(id, form());
			Ok(())
		}));
	}
}

/// The dialog of `/form`. The handler gets the values of the inputs.
fn form() -> Dialog {
	let submit = Button::new("Send").tooltip("Send the form to the server").on_click(|ctx, response| {
		let name = response.text("name").unwrap_or_default().to_string();
		let color = response.text("color").unwrap_or("white").to_string();
		let loud = response.bool("loud").unwrap_or(false);
		let size = response.number("size").unwrap_or(1.0);
		let Some(player) = ctx.players.get(response.player) else { return };
		player.send_message(TextComponent::new(format!("You typed \"{name}\" (color {color}, size {size:.0}, loud {loud})")).color(TextColor::Green));
		let title = Title::new(name).times(5, 30, 5);
		player.show_title(&title);
		if loud {
			player.play_sound(&Sound::new("minecraft:entity.player.levelup").category(SoundCategory::Player));
		}
	});
	Dialog::notice("Scaffolding form", submit)
		.body("This dialog is a form. The server gets the values when you click Send.")
		.input(Input::text("name", "Your text").max_length(32).initial_text("Hello"))
		.input(Input::options("color", "Color", [("red", "Red"), ("green", "Green"), ("blue", "Blue")]))
		.input(Input::slider("size", "Size", 1.0, 10.0).step(1.0).initial_number(5.0))
		.input(Input::checkbox("loud", "Play a sound"))
}

fn update(ctx: &mut GameContext, tick: u64) {
	let Some(ui) = ctx.resources.get::<Ui>() else { return };
	let (world, bar, hologram) = (ui.world, ui.bar, ui.hologram);
	let left = ROUND_TICKS - tick % ROUND_TICKS;

	// The boss bar counts down each tick. The client gets only the changed values.
	if let Some(bar) = ctx.boss_bars.get_mut(bar) {
		bar.set_progress(left as f32 / ROUND_TICKS as f32);
		bar.set_title(format!("Next round in {}s", left.div_ceil(20)));
		bar.set_color(if left <= 60 {
			BossBarColor::Red
		} else {
			BossBarColor::Green
		});
	}

	if let Some(entity) = ctx.entities.get_mut(hologram) {
		display::set_text(entity, TextComponent::new(format!("Player UI example\nTick {tick}")).color(TextColor::White));
	}

	// The sidebar of each player changes each tick.
	for (_, player) in ctx.players.iter_mut() {
		let pos = player.position;
		let Some(sidebar) = player.sidebars_mut().get_mut(SIDEBAR_KEY) else { continue };
		sidebar.set_lines([
			SidebarLine::with_value("Tick", tick.to_string()),
			SidebarLine::new(""),
			SidebarLine::with_value("X", format!("{:.1}", pos.x)),
			SidebarLine::with_value("Y", format!("{:.1}", pos.y)),
			SidebarLine::with_value("Z", format!("{:.1}", pos.z)),
			SidebarLine::new(""),
			SidebarLine::with_value("Next round", TextComponent::new(format!("{:.1}s", left as f64 / 20.0)).color(TextColor::Yellow)),
		]);
	}

	if left == ROUND_TICKS {
		// A new round: a title, a sound and particles for each player, and a point in the tab
		// list.
		let title = Title::new(TextComponent::new("New round!").color(TextColor::Green)).times(5, 30, 10);
		let sound = Sound::new("minecraft:entity.experience_orb.pickup").category(SoundCategory::Master);
		let particles = ParticleEffect::new(Particle::HappyVillager).count(30).offset(0.5, 1.0, 0.5);
		let mut names = Vec::new();
		for player in ctx.players.values() {
			player.show_title(&title);
			player.play_sound(&sound);
			names.push((player.name.clone(), player.position));
		}
		for (name, position) in names {
			ctx.spawn_particle(world, position, &particles);
			if let Some(rounds) = ctx.scoreboard.get_mut("rounds") {
				rounds.add_score(name, 1);
			}
		}
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(PlayerUi).plugin(ExampleTools::new().operator_by_default()).build().run().await
}
