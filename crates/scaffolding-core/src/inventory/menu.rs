//! Menus: custom inventory windows for kits, shops and selectors.

use crate::game::GameContext;
use crate::inventory::ClickType;
use crate::item::ItemStack;
use crate::player::PlayerId;
use crate::text::TextComponent;

/// The type of window that a menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
	/// A chest window with 1 to 6 rows of 9 slots.
	Chest(u8),
	/// A 3x3 window (dispenser and dropper).
	Dispenser,
	/// A window with 5 slots in one row.
	Hopper,
}

impl MenuKind {
	/// The number of slots of the menu (not the player inventory slots under it).
	pub fn size(self) -> usize {
		match self {
			MenuKind::Chest(rows) => rows.clamp(1, 6) as usize * 9,
			MenuKind::Dispenser => 9,
			MenuKind::Hopper => 5,
		}
	}

	/// The ID in the `minecraft:menu` registry.
	pub(crate) fn protocol_id(self) -> i32 {
		match self {
			MenuKind::Chest(rows) => rows.clamp(1, 6) as i32 - 1,
			MenuKind::Dispenser => 6,
			MenuKind::Hopper => 16,
		}
	}
}

type ClickHandler = Box<dyn FnMut(&mut GameContext, &mut MenuClick) + Send>;
type CloseHandler = Box<dyn FnOnce(&mut GameContext, PlayerId, &mut Menu) + Send>;

/// A custom inventory window. Open it with `GameContext::open_menu`.
///
/// The click handler runs for each click on a slot of the menu. A read-only menu cancels all
/// clicks that would change its items, after the handler runs, so the handler can use the click
/// (for example to move the player) and the items stay where they are.
///
/// ```ignore
/// let menu = Menu::new(MenuKind::Chest(1), "Select a game")
///     .read_only()
///     .with_item(0, ItemStack::of("grass_block").unwrap().with_name("Lobby"))
///     .on_click(|ctx, click| {
///         if click.slot == 0 {
///             ctx.close_menu(click.player);
///             ctx.transfer(click.player, lobby, spawn);
///         }
///     });
/// ctx.open_menu(player, menu);
/// ```
pub struct Menu {
	kind: MenuKind,
	title: TextComponent,
	items: Vec<Option<ItemStack>>,
	read_only: bool,
	pub(crate) on_click: Option<ClickHandler>,
	pub(crate) on_close: Option<CloseHandler>,
	/// True if an item changed since the last sync.
	pub(crate) changed: bool,
}

impl std::fmt::Debug for Menu {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Menu")
			.field("kind", &self.kind)
			.field("title", &self.title)
			.field("read_only", &self.read_only)
			.finish_non_exhaustive()
	}
}

impl Menu {
	pub fn new(kind: MenuKind, title: impl Into<TextComponent>) -> Self {
		Self {
			kind,
			title: title.into(),
			items: vec![None; kind.size()],
			read_only: false,
			on_click: None,
			on_close: None,
			changed: false,
		}
	}

	/// A chest window with 1 to 6 rows.
	pub fn chest(rows: u8, title: impl Into<TextComponent>) -> Self {
		Self::new(MenuKind::Chest(rows), title)
	}

	/// Players cannot take, put or move items in the menu. The click handler still runs.
	pub fn read_only(mut self) -> Self {
		self.read_only = true;
		self
	}

	pub fn is_read_only(&self) -> bool {
		self.read_only
	}

	pub fn kind(&self) -> MenuKind {
		self.kind
	}

	pub fn title(&self) -> &TextComponent {
		&self.title
	}

	/// The number of slots of the menu.
	pub fn size(&self) -> usize {
		self.items.len()
	}

	pub fn get(&self, slot: usize) -> Option<&ItemStack> {
		self.items.get(slot).and_then(Option::as_ref)
	}

	/// Put an item in a slot and return the old item. While the menu is open, the viewer gets
	/// the change at the end of the tick.
	pub fn set(&mut self, slot: usize, item: impl Into<Option<ItemStack>>) -> Option<ItemStack> {
		let old = self.items.get_mut(slot)?;
		self.changed = true;
		std::mem::replace(old, item.into())
	}

	pub fn with_item(mut self, slot: usize, item: impl Into<Option<ItemStack>>) -> Self {
		self.set(slot, item);
		self
	}

	/// All items with their slots.
	pub fn iter(&self) -> impl Iterator<Item = (usize, &ItemStack)> {
		self.items.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, s)))
	}

	/// Set the handler for clicks on the menu slots. It runs after the `InventoryClick` event,
	/// and only if no listener cancelled the event.
	pub fn on_click(mut self, handler: impl FnMut(&mut GameContext, &mut MenuClick) + Send + 'static) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Set the handler that runs when the menu closes (the player closed it, the server closed
	/// it, another menu opened, or the player left).
	pub fn on_close(mut self, handler: impl FnOnce(&mut GameContext, PlayerId, &mut Menu) + Send + 'static) -> Self {
		self.on_close = Some(Box::new(handler));
		self
	}

	pub(crate) fn items_mut(&mut self) -> &mut Vec<Option<ItemStack>> {
		self.changed = true;
		&mut self.items
	}

	pub(crate) fn items(&self) -> &[Option<ItemStack>] {
		&self.items
	}
}

/// A click on a slot of a menu, for the click handler of the menu.
#[derive(Debug)]
pub struct MenuClick {
	pub player: PlayerId,
	/// The slot of the menu (0 is the top left slot).
	pub slot: usize,
	pub click: ClickType,
	/// The item in the slot before the click.
	pub item: Option<ItemStack>,
	/// The item on the cursor before the click.
	pub cursor: Option<ItemStack>,
	cancelled: bool,
}

impl MenuClick {
	pub(crate) fn new(player: PlayerId, slot: usize, click: ClickType, item: Option<ItemStack>, cursor: Option<ItemStack>) -> Self {
		Self {
			player,
			slot,
			click,
			item,
			cursor,
			cancelled: false,
		}
	}

	/// Do not do the click. The client gets the server state again.
	pub fn cancel(&mut self) {
		self.cancelled = true;
	}

	pub fn is_cancelled(&self) -> bool {
		self.cancelled
	}
}
