//! Manual test for read-only and editable menus.
//!
//! Usage: `cargo run -p scaffolding-testbeds --bin menus`, then in the game (the player is in adventure mode):
//! - Right-click the compass in the first hotbar slot (or use `/menu`): a read-only menu with
//!   three games. A click on a game moves the player to its instance. "Arena B" has the end
//!   dimension type, so the move uses a Respawn packet.
//! - `/kits`: a read-only menu. A click on a kit item puts a copy in the inventory.
//! - `/box`: a hopper menu that the player can change. The items stay in it for each player.
//! - The compass cannot leave the hotbar slot, and the drop key does not drop it.

use scaffolding::command::literal;
use scaffolding::event::{InventoryClick, ItemUse, PlayerDropItem, PlayerJoin, PlayerPreJoin};
use scaffolding::instance::dimension::{DimensionKey, DimensionType};
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::inventory::slot;
use scaffolding::player::gamemode::GameMode;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, END_STONE, GRASS_BLOCK, STONE};
use scaffolding::{Cancellable, GameContext, Instance, InstanceId, ItemStack, Menu, MenuKind, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};
use scaffolding_example_tools::ExampleTools;

/// The tag of the custom data that marks the selector compass.
const SELECTOR_TAG: &str = "menus:selector";

/// The instances of the example, kept in the context resources.
struct Games(Vec<(&'static str, &'static str, InstanceId)>);

/// The items of the `/box` menu of a player, kept in the player attachments.
#[derive(Default)]
struct BoxItems(Vec<(usize, ItemStack)>);

fn flat(dimension_type: DimensionType, top: i32, biome: &str) -> Instance {
	let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(top, 3)];
	Instance::new(dimension_type, FlatGenerator::new(&dimension_type, &layers, biome))
}

/// Text with no italics (the client shows custom names and lore in italics by default).
fn plain(text: &str, color: TextColor) -> TextComponent {
	TextComponent::new(text).color(color).italic(false)
}

fn selector() -> ItemStack {
	ItemStack::of("compass")
		.expect("a vanilla item")
		.with_name(plain("Game selector", TextColor::Gold))
		.with_lore([plain("Right-click to select a game", TextColor::Gray)])
		.with_custom_tag(SELECTOR_TAG, true)
}

fn is_selector(item: Option<&ItemStack>) -> bool {
	item.is_some_and(|i| i.custom_tag(SELECTOR_TAG).is_some())
}

fn open_selector(ctx: &mut GameContext, player: PlayerId) {
	let games = &ctx.resources.get::<Games>().expect("added in on_enable").0;
	let mut menu = Menu::chest(1, TextComponent::new("Select a game").color(TextColor::DarkGray)).read_only();
	let here = ctx.players.get(player).map(|p| p.instance());
	for (i, (name, icon, instance)) in games.iter().enumerate() {
		let players = ctx.players.in_instance(*instance).count();
		let item = ItemStack::of(icon)
			.expect("a vanilla item")
			.with_name(plain(name, TextColor::Green))
			.with_lore([plain(&format!("{players} player(s)"), TextColor::Gray)])
			.with_glint(here == Some(*instance));
		menu.set(2 + i * 2, item);
	}
	let menu = menu.on_click(|ctx, click| {
		let games = &ctx.resources.get::<Games>().expect("added in on_enable").0;
		let Some(&(name, _, instance)) = click.slot.checked_sub(2).filter(|s| s % 2 == 0).and_then(|s| games.get(s / 2)) else {
			return;
		};
		let spawn = ctx.instances.get(instance).expect("the plugin made it").spawn.position();
		ctx.close_menu(click.player);
		if let Some(p) = ctx.players.get(click.player) {
			p.send_message(TextComponent::new("Moving to ").color(TextColor::Gray).append(TextComponent::new(name).color(TextColor::Gold)));
		}
		ctx.transfer(click.player, instance, spawn);
	});
	ctx.open_menu(player, menu);
}

fn open_kits(ctx: &mut GameContext, player: PlayerId) {
	let kits = [
		ItemStack::of("iron_sword").unwrap().with_name(plain("Warrior sword", TextColor::Red)),
		ItemStack::of("bow").unwrap().with_name(plain("Archer bow", TextColor::Green)).with_glint(true),
		ItemStack::of("arrow").unwrap().with_count(32),
		ItemStack::of("iron_helmet").unwrap(),
		ItemStack::of("cooked_beef").unwrap().with_count(16),
	];
	let mut menu = Menu::chest(1, "Kits (click to take a copy)").read_only();
	for (i, kit) in kits.into_iter().enumerate() {
		menu.set(i, kit);
	}
	let menu = menu.on_click(|ctx, click| {
		let Some(item) = click.item.clone() else { return };
		let Some(p) = ctx.players.get_mut(click.player) else { return };
		if let Some(rest) = p.inventory_mut().add_item(item) {
			p.send_message(TextComponent::new(format!("No room for {} item(s)", rest.count())).color(TextColor::Red));
		}
	});
	ctx.open_menu(player, menu);
}

fn open_box(ctx: &mut GameContext, player: PlayerId) {
	let mut menu = Menu::new(MenuKind::Hopper, "Your box");
	if let Some(items) = ctx.players.get(player).and_then(|p| p.get::<BoxItems>()) {
		for (i, item) in &items.0 {
			menu.set(*i, item.clone());
		}
	}
	let menu = menu.on_close(|ctx, player, menu| {
		let items = menu.iter().map(|(i, s)| (i, s.clone())).collect();
		if let Some(p) = ctx.players.get_mut(player) {
			p.attach(BoxItems(items));
		}
	});
	ctx.open_menu(player, menu);
}

struct Menus;

impl Plugin for Menus {
	fn name(&self) -> &str {
		"menus"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let lobby = ctx.instances.add(flat(DimensionType::OVERWORLD, GRASS_BLOCK, "minecraft:plains"));
		let a = ctx.instances.add(flat(DimensionType::OVERWORLD, STONE, "minecraft:desert"));
		let b = ctx
			.instances
			.add(flat(DimensionType::THE_END, END_STONE, "minecraft:the_end").with_key(DimensionKey::new("menus:arena_b")));
		ctx.resources
			.insert(Games(vec![("Lobby", "grass_block", lobby), ("Arena A", "stone", a), ("Arena B (The End)", "end_stone", b)]));

		ctx.commands.register(literal("menu").executes(|ctx, cmd| {
			open_selector(ctx, cmd.player()?);
			Ok(())
		}));
		ctx.commands.register(literal("kits").executes(|ctx, cmd| {
			open_kits(ctx, cmd.player()?);
			Ok(())
		}));
		ctx.commands.register(literal("box").executes(|ctx, cmd| {
			open_box(ctx, cmd.player()?);
			Ok(())
		}));

		ctx.events.on(move |_, join: &mut PlayerPreJoin| {
			join.set_instance(lobby);
			join.game_mode = GameMode::Adventure;
		});
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			let Some(p) = ctx.players.get_mut(e.player) else { return };
			p.inventory_mut().set(slot::hotbar(0), selector());
			p.set_held_slot(0);
			p.send_message(TextComponent::new("Right-click the compass, or use /menu, /kits and /box").color(TextColor::Aqua));
		});
		ctx.events.on(|ctx, e: &mut ItemUse| {
			if is_selector(Some(&e.item)) {
				e.cancel();
				open_selector(ctx, e.player);
			}
		});
		// The compass stays in its slot.
		ctx.events.on(|ctx, e: &mut InventoryClick| {
			let hotbar = matches!(e.click, scaffolding::ClickType::HotbarSwap(0)) && e.slot.is_some();
			let swap_into = hotbar && ctx.players.get(e.player).is_some_and(|p| is_selector(p.inventory().get(slot::hotbar(0))));
			if is_selector(e.item.as_ref()) || is_selector(e.cursor.as_ref()) || swap_into || matches!(e.click, scaffolding::ClickType::OffHandSwap if is_selector(e.item.as_ref())) {
				e.cancel();
			}
		});
		ctx.events.on(|_, e: &mut PlayerDropItem| {
			if is_selector(Some(&e.item)) {
				e.cancel();
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Menus).plugin(ExampleTools::new()).plugin(LoggingPlugin).build().run().await
}
