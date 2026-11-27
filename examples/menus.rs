//! Menus and items: a custom item that opens a menu, and a read-only menu with click actions.
//!
//! Run: `cargo run --example menus`, then in the game:
//! - Right-click the compass in your first hotbar slot. A menu opens.
//! - Click an item in the menu to get a copy of it.
//! - You cannot move or drop the compass.

use endstone::event::{InventoryClick, ItemUse, PlayerDropItem, PlayerJoin, PlayerPreJoin};
use endstone::instance::dimension::DimensionType;
use endstone::instance::generator::{FlatGenerator, FlatLayer};
use endstone::inventory::slot;
use endstone::player::gamemode::GameMode;
use endstone::plugin::DebugScoreboardPlugin;
use endstone::sandstone::protocol::game::world::block_states::{BEDROCK, GRASS_BLOCK};
use endstone::{Cancellable, GameContext, Instance, ItemStack, Menu, PlayerId, Plugin, Server, ServerConfig, TextColor, TextComponent};

/// A custom data tag marks the compass, so a renamed vanilla compass does not open the menu.
const MENU_TAG: &str = "example:menu";

/// Text with no italics. The client shows custom item names and lore in italics by default.
fn plain(text: &str, color: TextColor) -> TextComponent {
	TextComponent::new(text).color(color).italic(false)
}

fn compass() -> ItemStack {
	ItemStack::of("compass")
		.expect("a vanilla item")
		.with_name(plain("Item menu", TextColor::Gold))
		.with_lore([plain("Right-click to open", TextColor::Gray)])
		.with_custom_tag(MENU_TAG, true)
}

fn is_compass(item: Option<&ItemStack>) -> bool {
	item.is_some_and(|i| i.custom_tag(MENU_TAG).is_some())
}

fn open_menu(ctx: &mut GameContext, player: PlayerId) {
	// A chest menu with one row of 9 slots. `read_only` stops all item moves, so the click
	// handler decides what happens.
	let mut menu = Menu::chest(1, "Click an item to get a copy").read_only();
	let items = [
		ItemStack::of("iron_sword"),
		ItemStack::of("bow"),
		ItemStack::of("arrow").map(|i| i.with_count(16)),
		ItemStack::of("bread").map(|i| i.with_count(8)),
	];
	for (slot, item) in items.into_iter().flatten().enumerate() {
		menu.set(slot, item);
	}
	let menu = menu.on_click(|ctx, click| {
		let Some(item) = click.item.clone() else { return };
		let Some(p) = ctx.players.get_mut(click.player) else { return };
		// `add_item` gives back the items that do not fit.
		if p.inventory_mut().add_item(item).is_some() {
			p.send_message(TextComponent::new("Your inventory is full").color(TextColor::Red));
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
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 3)];
		let dimension = DimensionType::OVERWORLD;
		let world = ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains")));
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(world);
			e.game_mode = GameMode::Adventure;
		});

		// Give the compass at join, and select its slot.
		ctx.events.on(|ctx, e: &mut PlayerJoin| {
			if let Some(p) = ctx.players.get_mut(e.player) {
				p.inventory_mut().set(slot::hotbar(0), compass());
				p.set_held_slot(0);
			}
		});

		// A right-click with the compass opens the menu.
		ctx.events.on(|ctx, e: &mut ItemUse| {
			if is_compass(Some(&e.item)) {
				e.cancel();
				open_menu(ctx, e.player);
			}
		});

		// The compass stays in its slot: cancel clicks on it and drops of it. This simple check
		// does not stop a number key swap into slot 1 of the hotbar.
		ctx.events.on(|_, e: &mut InventoryClick| {
			if is_compass(e.item.as_ref()) || is_compass(e.cursor.as_ref()) {
				e.cancel();
			}
		});
		ctx.events.on(|_, e: &mut PlayerDropItem| {
			if is_compass(Some(&e.item)) {
				e.cancel();
			}
		});
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("endstone.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	Server::builder(config).plugin(Menus).plugin(DebugScoreboardPlugin).build().run().await
}
