//! Maps: the 128 x 128 pictures of filled map items.
//!
//! A map is a `MapData` in `ctx.maps` with a `MapId`. A `minecraft:filled_map` item with the
//! `map_id` component of that ID shows the picture (`MapId::item`). At the end of each tick, the
//! core sends each map to the players that have its item in the inventory, and to its viewers
//! (`MapData::add_viewer`, for example for a map in an item frame). A player gets the full map one
//! time. After that, only the changed area and the changed icons go to the client.
//!
//! A pixel is a `MapColor`: one of the 64 base colors of the game with one of four shades. The
//! client cannot show other colors. To show an image, change it into map colors with
//! `MapCanvas::from_rgba` (one map) or `MapCanvas::tiles_from_rgba` (a wall of maps):
//!
//! ```ignore
//! let canvas = MapCanvas::from_rgba(width, height, &rgba, Dither::FloydSteinberg)?;
//! let id = ctx.maps.create(MapData::with_canvas(canvas).locked(true));
//! player.inventory_mut().add_item(id.item());
//! ```
//!
//! The core does not draw the world on a map. `scaffolding-vanilla` has the vanilla maps.

use crate::item::ItemStack;
use crate::player::{PlayerId, Players};
use sandstone::protocol::game::player::inventory::components::StructuredComponent;
use sandstone::protocol::game::world::block_physics::map_color_rgb;
use sandstone::protocol::packets::MapDataPacket;
pub use sandstone::protocol::packets::packet_parts::item::MapIconType;
use sandstone::protocol::packets::packet_parts::item::{MapColorPatch, MapIcons};
use sandstone::protocol::serialization::serializer_types::{PrefixedArray, PrefixedOptional};
use sandstone::protocol_types::datatypes::chat::TextComponent;
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::LazyLock;

/// The width and the height of a map in pixels.
pub const MAP_SIZE: usize = 128;

/// The highest map scale. A map with scale `s` shows `128 << s` blocks on each side.
pub const MAX_MAP_SCALE: u8 = 4;

/// The type ID of the `minecraft:map_id` item component.
const MAP_ID_COMPONENT: i32 = 48;

/// The ID of a map. It is the `map_id` component of a `minecraft:filled_map` item, and the number
/// in the vanilla save file name (`data/minecraft/maps/<id>.dat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MapId(pub i32);

impl MapId {
	/// One `minecraft:filled_map` item that shows this map. Returns `None` only if the item
	/// registry has no filled map.
	pub fn item(self) -> Option<ItemStack> {
		ItemStack::of("minecraft:filled_map").map(|item| item.with_component(StructuredComponent::MapId(VarInt(self.0))))
	}

	/// The map of a stack: the `map_id` component of a filled map. Returns `None` for other items.
	pub fn of(stack: &ItemStack) -> Option<MapId> {
		match stack.component(MAP_ID_COMPONENT) {
			Some(StructuredComponent::MapId(id)) => Some(MapId(id.0)),
			_ => None,
		}
	}
}

impl fmt::Display for MapId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "map_{}", self.0)
	}
}

/// The shade of a map color. The client multiplies the base color by the factor of the shade, then
/// divides by 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapShade {
	/// Factor 180. Vanilla maps use it for a block that is lower than the block to its north.
	Low = 0,
	/// Factor 220. Vanilla maps use it for flat ground.
	Normal = 1,
	/// Factor 255: the base color. Vanilla maps use it for a block that is higher than the block
	/// to its north.
	High = 2,
	/// Factor 135. Vanilla maps do not use it, but the client shows it.
	Lowest = 3,
}

impl MapShade {
	pub const ALL: [MapShade; 4] = [MapShade::Low, MapShade::Normal, MapShade::High, MapShade::Lowest];

	/// The factor of the shade (out of 255).
	pub fn factor(self) -> u32 {
		match self {
			MapShade::Low => 180,
			MapShade::Normal => 220,
			MapShade::High => 255,
			MapShade::Lowest => 135,
		}
	}
}

/// One map pixel: a base color ID (0 to 63) and a shade. The byte is `base * 4 + shade`. The base
/// color 0 is no color: the map shows its background there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MapColor(pub u8);

impl MapColor {
	/// No color (transparent).
	pub const NONE: MapColor = MapColor(0);

	/// A base color ID (see `sandstone::protocol::game::world::block_physics::map_color`) with a
	/// shade. Returns `None` for a base color above 63.
	pub fn new(base: u8, shade: MapShade) -> Option<Self> {
		(base < 64).then(|| MapColor(base * 4 + shade as u8))
	}

	/// The base color ID (0 to 63).
	pub fn base(self) -> u8 {
		self.0 >> 2
	}

	pub fn shade(self) -> MapShade {
		MapShade::ALL[usize::from(self.0 & 3)]
	}

	/// True for the base color 0 (no color).
	pub fn is_none(self) -> bool {
		self.base() == 0
	}

	/// The color that the client shows, as `[r, g, b]`. Returns `None` for no color and for the
	/// base colors that the game does not use.
	pub fn rgb(self) -> Option<[u8; 3]> {
		let base = map_color_rgb(self.base()).filter(|&rgb| rgb != 0 && !self.is_none())?;
		let factor = self.shade().factor();
		let channel = |shift: u32| ((((base >> shift) & 0xFF) * factor) / 255) as u8;
		Some([channel(16), channel(8), channel(0)])
	}

	/// The map color that is nearest to an RGB color.
	pub fn nearest(rgb: [u8; 3]) -> MapColor {
		nearest(rgb.map(i32::from)).0
	}
}

/// Each map color that the client can show, with its RGB value.
static PALETTE: LazyLock<Vec<(MapColor, [i32; 3])>> = LazyLock::new(|| (0..=u8::MAX).map(MapColor).filter_map(|color| color.rgb().map(|rgb| (color, rgb.map(i32::from)))).collect());

/// The nearest map color to `rgb` and its RGB value.
fn nearest(rgb: [i32; 3]) -> (MapColor, [i32; 3]) {
	let distance = |c: &[i32; 3]| {
		// Weighted for the eye: green counts most, blue least.
		let (dr, dg, db) = (c[0] - rgb[0], c[1] - rgb[1], c[2] - rgb[2]);
		2 * dr * dr + 4 * dg * dg + 3 * db * db
	};
	PALETTE.iter().min_by_key(|(_, c)| distance(c)).copied().unwrap_or((MapColor::NONE, [0; 3]))
}

/// How `MapCanvas::from_rgba` changes the colors of an image into map colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dither {
	/// Each pixel gets the nearest map color. Good for pixel art and flat colors.
	None,
	/// Floyd-Steinberg error diffusion: the error of each pixel goes to the pixels next to it.
	/// Good for photos and smooth gradients.
	#[default]
	FloydSteinberg,
}

/// An error in the input of `MapCanvas::from_rgba`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapImageError {
	/// The width, the height, the column count or the row count is 0.
	Empty,
	/// The pixel data does not have `width * height * 4` bytes.
	WrongLength { expected: usize, actual: usize },
}

impl fmt::Display for MapImageError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			MapImageError::Empty => f.write_str("the image or the map grid is empty"),
			MapImageError::WrongLength {
				expected,
				actual,
			} => write!(f, "the image must have {expected} bytes of RGBA data, not {actual}"),
		}
	}
}

impl std::error::Error for MapImageError {}

/// The 128 x 128 pixels of a map. The pixel at `(x, z)` is at index `x + z * 128`: x goes from the
/// left (west) to the right (east), and z from the top (north) to the bottom (south).
#[derive(Clone, PartialEq, Eq)]
pub struct MapCanvas {
	pixels: Box<[u8; MAP_SIZE * MAP_SIZE]>,
}

impl fmt::Debug for MapCanvas {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let used = self.pixels.iter().filter(|&&p| p >> 2 != 0).count();
		f.debug_struct("MapCanvas").field("colored_pixels", &used).finish()
	}
}

impl Default for MapCanvas {
	fn default() -> Self {
		Self::new()
	}
}

impl MapCanvas {
	/// A canvas with no color.
	pub fn new() -> Self {
		Self::filled(MapColor::NONE)
	}

	/// A canvas of one color.
	pub fn filled(color: MapColor) -> Self {
		Self {
			pixels: Box::new([color.0; MAP_SIZE * MAP_SIZE]),
		}
	}

	/// A canvas from 16384 bytes (the vanilla `colors` array). Returns `None` for another length.
	pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
		let pixels: [u8; MAP_SIZE * MAP_SIZE] = bytes.try_into().ok()?;
		Some(Self {
			pixels: Box::new(pixels),
		})
	}

	/// The pixels, row by row (see `MapCanvas`).
	pub fn as_bytes(&self) -> &[u8; MAP_SIZE * MAP_SIZE] {
		&self.pixels
	}

	/// The color at `(x, z)`, or `None` outside the map.
	pub fn get(&self, x: usize, z: usize) -> Option<MapColor> {
		(x < MAP_SIZE && z < MAP_SIZE).then(|| MapColor(self.pixels[x + z * MAP_SIZE]))
	}

	/// Set the color at `(x, z)`. Returns true if the pixel changed. A pixel outside the map does
	/// nothing.
	pub fn set(&mut self, x: usize, z: usize, color: MapColor) -> bool {
		if x >= MAP_SIZE || z >= MAP_SIZE {
			return false;
		}
		let pixel = &mut self.pixels[x + z * MAP_SIZE];
		let changed = *pixel != color.0;
		*pixel = color.0;
		changed
	}

	pub fn fill(&mut self, color: MapColor) {
		self.pixels.fill(color.0);
	}

	/// Fill a rectangle. The part outside the map is not drawn.
	pub fn fill_rect(&mut self, x: usize, z: usize, width: usize, height: usize, color: MapColor) {
		for row in z..z.saturating_add(height).min(MAP_SIZE) {
			for column in x..x.saturating_add(width).min(MAP_SIZE) {
				self.pixels[column + row * MAP_SIZE] = color.0;
			}
		}
	}

	/// Draw another canvas on this one. Pixels with no color in `other` keep the pixel below.
	pub fn draw(&mut self, other: &MapCanvas) {
		for (pixel, &over) in self.pixels.iter_mut().zip(other.pixels.iter()) {
			if over >> 2 != 0 {
				*pixel = over;
			}
		}
	}

	/// An image as one map. `rgba` has 4 bytes for each pixel, row by row. The image is scaled
	/// to 128 x 128 pixels. Pixels with an alpha below 128 get no color.
	pub fn from_rgba(width: usize, height: usize, rgba: &[u8], dither: Dither) -> Result<Self, MapImageError> {
		Ok(Self::tiles_from_rgba(width, height, rgba, 1, 1, dither)?.into_iter().next().unwrap_or_default())
	}

	/// An image as a wall of `columns` x `rows` maps, for example for item frames. The image is
	/// scaled to `columns * 128` x `rows * 128` pixels. The maps are in rows: the first map is at
	/// the top left, and map `column + row * columns` is at that column and row.
	pub fn tiles_from_rgba(width: usize, height: usize, rgba: &[u8], columns: usize, rows: usize, dither: Dither) -> Result<Vec<Self>, MapImageError> {
		if width == 0 || height == 0 || columns == 0 || rows == 0 {
			return Err(MapImageError::Empty);
		}
		let expected = width.checked_mul(height).and_then(|n| n.checked_mul(4)).unwrap_or(usize::MAX);
		if rgba.len() != expected {
			return Err(MapImageError::WrongLength {
				expected,
				actual: rgba.len(),
			});
		}
		let (out_width, out_height) = (columns * MAP_SIZE, rows * MAP_SIZE);
		let scaled = scale(width, height, rgba, out_width, out_height);
		let colors = quantize(out_width, out_height, scaled, dither);

		let mut tiles = vec![MapCanvas::new(); columns * rows];
		for (index, color) in colors.into_iter().enumerate() {
			let (x, y) = (index % out_width, index / out_width);
			let tile = &mut tiles[x / MAP_SIZE + (y / MAP_SIZE) * columns];
			tile.pixels[x % MAP_SIZE + (y % MAP_SIZE) * MAP_SIZE] = color.0;
		}
		Ok(tiles)
	}
}

/// Scale an RGBA image with the mean of the source pixels under each target pixel. Gives
/// `[r, g, b, a]` for each target pixel.
fn scale(width: usize, height: usize, rgba: &[u8], out_width: usize, out_height: usize) -> Vec<[u32; 4]> {
	// The source range of target pixel `i` of `n` for a source of `len` pixels. It has at least
	// one pixel, so an image smaller than the target repeats its pixels.
	let range = |i: usize, n: usize, len: usize| {
		let start = i * len / n;
		let end = ((i + 1) * len).div_ceil(n).clamp(start + 1, len);
		start..end
	};
	let mut out = Vec::with_capacity(out_width * out_height);
	for y in 0..out_height {
		let rows = range(y, out_height, height);
		for x in 0..out_width {
			let columns = range(x, out_width, width);
			let mut sum = [0u32; 4];
			let mut count = 0;
			for row in rows.clone() {
				for column in columns.clone() {
					let i = (column + row * width) * 4;
					for (s, &v) in sum.iter_mut().zip(&rgba[i..i + 4]) {
						*s += u32::from(v);
					}
					count += 1;
				}
			}
			out.push(sum.map(|s| s / count.max(1)));
		}
	}
	out
}

/// Change scaled RGBA pixels into map colors.
fn quantize(width: usize, height: usize, pixels: Vec<[u32; 4]>, dither: Dither) -> Vec<MapColor> {
	let mut errors = vec![
		[0i32; 3];
		if dither == Dither::FloydSteinberg {
			width * height
		} else {
			0
		}
	];
	let mut out = Vec::with_capacity(pixels.len());
	for (index, pixel) in pixels.iter().enumerate() {
		if pixel[3] < 128 {
			out.push(MapColor::NONE);
			continue;
		}
		let mut rgb = [pixel[0] as i32, pixel[1] as i32, pixel[2] as i32];
		if dither == Dither::FloydSteinberg {
			for (c, e) in rgb.iter_mut().zip(errors[index]) {
				*c = (*c + e).clamp(0, 255);
			}
		}
		let (color, shown) = nearest(rgb);
		out.push(color);
		if dither == Dither::FloydSteinberg {
			let (x, y) = (index % width, index / width);
			let error = [rgb[0] - shown[0], rgb[1] - shown[1], rgb[2] - shown[2]];
			let mut spread = |dx: isize, dy: usize, weight: i32| {
				let Some(nx) = x.checked_add_signed(dx).filter(|&nx| nx < width) else { return };
				if y + dy >= height {
					return;
				}
				let target = &mut errors[nx + (y + dy) * width];
				for (t, e) in target.iter_mut().zip(error) {
					*t += e * weight / 16;
				}
			};
			spread(1, 0, 7);
			spread(-1, 1, 3);
			spread(0, 1, 5);
			spread(1, 1, 1);
		}
	}
	out
}

/// An icon on a map, for example a player arrow or a banner.
#[derive(Debug, Clone, PartialEq)]
pub struct MapIcon {
	pub kind: MapIconType,
	/// The position from -128 (the left or top edge) to 127 (the right or bottom edge): two
	/// steps for each map pixel. 0 is the center.
	pub x: i8,
	pub z: i8,
	/// The direction, 0 to 15: 0 points up (north), 4 to the right (east), and each step is 22.5
	/// degrees clockwise.
	pub rotation: u8,
	/// The text below the icon.
	pub name: Option<TextComponent>,
}

impl MapIcon {
	pub fn new(kind: MapIconType, x: i8, z: i8) -> Self {
		Self {
			kind,
			x,
			z,
			rotation: 0,
			name: None,
		}
	}

	pub fn rotation(mut self, rotation: u8) -> Self {
		self.rotation = rotation & 15;
		self
	}

	pub fn name(mut self, name: impl Into<TextComponent>) -> Self {
		self.name = Some(name.into());
		self
	}

	fn to_packet(&self) -> MapIcons {
		MapIcons {
			typ: self.kind,
			x: self.x,
			z: self.z,
			direction: (self.rotation & 15) as i8,
			display_name: PrefixedOptional::new(self.name.clone()),
		}
	}
}

/// The area of a map that changed since the last sync: `(min_x, min_z, max_x, max_z)`, inclusive.
type DirtyArea = (usize, usize, usize, usize);

/// One map: the pixels, the scale, the lock and the icons. Change it through `ctx.maps.get_mut`;
/// the players see the changes at the end of the tick.
#[derive(Debug, Clone)]
pub struct MapData {
	canvas: MapCanvas,
	scale: u8,
	locked: bool,
	icons: Vec<MapIcon>,
	viewers: HashSet<PlayerId>,
	dirty: Option<DirtyArea>,
	icons_dirty: bool,
}

impl Default for MapData {
	fn default() -> Self {
		Self::new()
	}
}

impl MapData {
	/// An empty map: no color, scale 0, not locked, no icons.
	pub fn new() -> Self {
		Self::with_canvas(MapCanvas::new())
	}

	pub fn with_canvas(canvas: MapCanvas) -> Self {
		Self {
			canvas,
			scale: 0,
			locked: false,
			icons: Vec::new(),
			viewers: HashSet::new(),
			dirty: None,
			icons_dirty: false,
		}
	}

	/// Builder form of `set_scale`.
	pub fn scale(mut self, scale: u8) -> Self {
		self.set_scale(scale);
		self
	}

	/// Builder form of `set_locked`.
	pub fn locked(mut self, locked: bool) -> Self {
		self.locked = locked;
		self
	}

	pub fn canvas(&self) -> &MapCanvas {
		&self.canvas
	}

	/// The color at `(x, z)`, or `None` outside the map.
	pub fn pixel(&self, x: usize, z: usize) -> Option<MapColor> {
		self.canvas.get(x, z)
	}

	/// Set one pixel. Returns true if it changed.
	pub fn set_pixel(&mut self, x: usize, z: usize, color: MapColor) -> bool {
		let changed = self.canvas.set(x, z, color);
		if changed {
			self.mark_dirty((x, z, x, z));
		}
		changed
	}

	/// Replace all pixels. Only the area that changed goes to the players.
	pub fn set_canvas(&mut self, canvas: MapCanvas) {
		let mut area: Option<DirtyArea> = None;
		for (index, (old, new)) in self.canvas.pixels.iter().zip(canvas.pixels.iter()).enumerate() {
			if old != new {
				let (x, z) = (index % MAP_SIZE, index / MAP_SIZE);
				area = Some(match area {
					Some((x0, z0, x1, z1)) => (x0.min(x), z0.min(z), x1.max(x), z1.max(z)),
					None => (x, z, x, z),
				});
			}
		}
		self.canvas = canvas;
		if let Some(area) = area {
			self.mark_dirty(area);
		}
	}

	/// Change the pixels with a function, for example to draw shapes. Only the area that changed
	/// goes to the players.
	pub fn edit(&mut self, draw: impl FnOnce(&mut MapCanvas)) {
		let mut canvas = self.canvas.clone();
		draw(&mut canvas);
		self.set_canvas(canvas);
	}

	fn mark_dirty(&mut self, (x0, z0, x1, z1): DirtyArea) {
		self.dirty = Some(match self.dirty {
			Some((a, b, c, d)) => (a.min(x0), b.min(z0), c.max(x1), d.max(z1)),
			None => (x0, z0, x1, z1),
		});
	}

	/// The scale, 0 to 4. The client uses it for the zoom of the map tooltip only.
	pub fn map_scale(&self) -> u8 {
		self.scale
	}

	/// Set the scale. A value above `MAX_MAP_SCALE` becomes `MAX_MAP_SCALE`.
	pub fn set_scale(&mut self, scale: u8) {
		let scale = scale.min(MAX_MAP_SCALE);
		if self.scale != scale {
			self.scale = scale;
			self.icons_dirty = true;
		}
	}

	/// True if the map is locked (the tooltip shows a lock, and vanilla maps stop changing).
	pub fn is_locked(&self) -> bool {
		self.locked
	}

	pub fn set_locked(&mut self, locked: bool) {
		if self.locked != locked {
			self.locked = locked;
			self.icons_dirty = true;
		}
	}

	pub fn icons(&self) -> &[MapIcon] {
		&self.icons
	}

	/// Replace the icons. The players get them only if they changed.
	pub fn set_icons(&mut self, icons: Vec<MapIcon>) {
		if self.icons != icons {
			self.icons = icons;
			self.icons_dirty = true;
		}
	}

	/// The players that see the map without its item in the inventory.
	pub fn viewers(&self) -> &HashSet<PlayerId> {
		&self.viewers
	}

	/// Send the map to a player that does not have its item, for example for a map in an item
	/// frame. Returns false if the player was already a viewer.
	pub fn add_viewer(&mut self, player: PlayerId) -> bool {
		self.viewers.insert(player)
	}

	pub fn remove_viewer(&mut self, player: PlayerId) -> bool {
		self.viewers.remove(&player)
	}

	fn icon_list(&self) -> PrefixedOptional<PrefixedArray<MapIcons>> {
		PrefixedOptional::new(Some(PrefixedArray::new(self.icons.iter().map(MapIcon::to_packet).collect())))
	}

	fn patch(&self, (x0, z0, x1, z1): DirtyArea) -> MapColorPatch {
		let (columns, rows) = (x1 - x0 + 1, z1 - z0 + 1);
		let mut data = Vec::with_capacity(columns * rows);
		for z in z0..=z1 {
			data.extend_from_slice(&self.canvas.pixels[x0 + z * MAP_SIZE..=x1 + z * MAP_SIZE]);
		}
		// The area is inside the 128 x 128 map, so each value fits in a byte.
		MapColorPatch {
			columns: columns as u8,
			rows: Some(rows as u8),
			color_x: Some(x0 as u8),
			color_z: Some(z0 as u8),
			data: Some(PrefixedArray::new(data)),
		}
	}

	/// The packet with the whole map and the icons.
	fn full_packet(&self, id: MapId) -> MapDataPacket {
		MapDataPacket::new(VarInt(id.0), self.scale as i8, self.locked, self.icon_list(), self.patch((0, 0, MAP_SIZE - 1, MAP_SIZE - 1)))
	}

	/// The packet with the changes since the last sync, or `None` if nothing changed.
	fn change_packet(&self, id: MapId) -> Option<MapDataPacket> {
		if self.dirty.is_none() && !self.icons_dirty {
			return None;
		}
		let icons = if self.icons_dirty {
			self.icon_list()
		} else {
			PrefixedOptional::new(None)
		};
		let patch = self.dirty.map(|area| self.patch(area)).unwrap_or(MapColorPatch {
			columns: 0,
			rows: None,
			color_x: None,
			color_z: None,
			data: None,
		});
		Some(MapDataPacket::new(VarInt(id.0), self.scale as i8, self.locked, icons, patch))
	}
}

/// All maps of the server (`ctx.maps`).
#[derive(Debug, Default)]
pub struct Maps {
	maps: HashMap<MapId, MapData>,
	next_id: i32,
	/// The maps that each player has, so that a player gets a full map only one time.
	sent: HashMap<PlayerId, HashSet<MapId>>,
}

impl Maps {
	/// Add a map with a new ID.
	pub fn create(&mut self, data: MapData) -> MapId {
		while self.maps.contains_key(&MapId(self.next_id)) {
			self.next_id = self.next_id.wrapping_add(1);
		}
		let id = MapId(self.next_id);
		self.next_id = self.next_id.wrapping_add(1);
		self.maps.insert(id, data);
		id
	}

	/// Add or replace a map with a known ID, for example a map from a save file. Later `create`
	/// calls give higher IDs. The players that have the map get it again in full.
	pub fn insert(&mut self, id: MapId, data: MapData) -> Option<MapData> {
		if id.0 >= self.next_id {
			self.next_id = id.0.wrapping_add(1);
		}
		for sent in self.sent.values_mut() {
			sent.remove(&id);
		}
		self.maps.insert(id, data)
	}

	pub fn get(&self, id: MapId) -> Option<&MapData> {
		self.maps.get(&id)
	}

	pub fn get_mut(&mut self, id: MapId) -> Option<&mut MapData> {
		self.maps.get_mut(&id)
	}

	/// Remove a map. The clients keep the last picture.
	pub fn remove(&mut self, id: MapId) -> Option<MapData> {
		for sent in self.sent.values_mut() {
			sent.remove(&id);
		}
		self.maps.remove(&id)
	}

	pub fn contains(&self, id: MapId) -> bool {
		self.maps.contains_key(&id)
	}

	pub fn iter(&self) -> impl Iterator<Item = (MapId, &MapData)> {
		self.maps.iter().map(|(id, map)| (*id, map))
	}

	pub fn len(&self) -> usize {
		self.maps.len()
	}

	pub fn is_empty(&self) -> bool {
		self.maps.is_empty()
	}

	/// The ID that the next `create` tries first.
	pub fn next_id(&self) -> i32 {
		self.next_id
	}

	/// Set the ID that the next `create` tries first, for example from the vanilla
	/// `maps/last_id.dat`. `create` does not give an ID that is in use.
	pub fn set_next_id(&mut self, id: i32) {
		self.next_id = id;
	}

	/// The maps of a player: the filled maps in the inventory and on the cursor that are in
	/// `ctx.maps`.
	pub fn carried_by<'a>(&'a self, player: &'a crate::player::Player) -> impl Iterator<Item = MapId> + 'a {
		let inventory = player.inventory();
		inventory
			.iter()
			.map(|(_, stack)| stack)
			.chain(inventory.cursor())
			.filter_map(MapId::of)
			.filter(|id| self.maps.contains_key(id))
	}

	/// Send the changes of this tick: a full map to each player that did not have it, and the
	/// changed pixels and icons to the others.
	pub(crate) fn sync(&mut self, players: &Players) {
		self.sent.retain(|player, _| players.contains(*player));
		if self.maps.is_empty() {
			return;
		}
		let mut wanted: HashMap<PlayerId, HashSet<MapId>> = HashMap::new();
		for (id, player) in players.iter() {
			let maps: HashSet<MapId> = self.carried_by(player).collect();
			if !maps.is_empty() {
				wanted.insert(id, maps);
			}
		}
		for (id, map) in &self.maps {
			for viewer in map.viewers.iter().filter(|v| players.contains(**v)) {
				wanted.entry(*viewer).or_default().insert(*id);
			}
		}

		let mut changes: HashMap<MapId, Option<MapDataPacket>> = HashMap::new();
		for (player_id, maps) in &wanted {
			let Some(player) = players.get(*player_id) else { continue };
			let sent = self.sent.get(player_id);
			for id in maps {
				let Some(map) = self.maps.get(id) else { continue };
				if sent.is_some_and(|sent| sent.contains(id)) {
					if let Some(packet) = changes.entry(*id).or_insert_with(|| map.change_packet(*id)) {
						player.connection.send(packet.clone());
					}
				} else {
					player.connection.send(map.full_packet(*id));
				}
			}
		}
		// A player that drops a map and takes it again later gets it in full again, so the
		// changes in between are not lost.
		self.sent = wanted;
		for map in self.maps.values_mut() {
			map.dirty = None;
			map.icons_dirty = false;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn colors_match_the_client() {
		// Grass (base 1, 0x7fb238) with the four shades: the client multiplies by 180, 220, 255, 135.
		assert_eq!(MapColor::new(1, MapShade::High).unwrap().rgb(), Some([0x7f, 0xb2, 0x38]));
		assert_eq!(MapColor::new(1, MapShade::Normal).unwrap(), MapColor(5));
		assert_eq!(MapColor(5).rgb(), Some([109, 153, 48]));
		assert_eq!(MapColor(4).rgb(), Some([89, 125, 39]));
		assert_eq!(MapColor(7).rgb(), Some([67, 94, 29]));
		assert_eq!(MapColor::NONE.rgb(), None);
		assert_eq!(MapColor::new(64, MapShade::Low), None);
		assert_eq!(MapColor::nearest([0x7f, 0xb2, 0x38]), MapColor(6));
		assert_eq!(MapColor::nearest([255, 255, 255]).rgb(), Some([255, 255, 255]));
	}

	#[test]
	fn map_item_has_the_id() {
		let item = MapId(7).item().unwrap();
		assert_eq!(item.name(), "minecraft:filled_map");
		assert_eq!(MapId::of(&item), Some(MapId(7)));
		assert_eq!(MapId::of(&ItemStack::of("minecraft:map").unwrap()), None);
		// The id survives a save of the inventory.
		assert_eq!(ItemStack::from_nbt(&item.to_nbt()).as_ref().and_then(MapId::of), Some(MapId(7)));
	}

	#[test]
	fn image_scales_to_the_map() {
		// A 2 x 1 image: red on the left, blue with no alpha on the right.
		let rgba = [255, 0, 0, 255, 0, 0, 255, 0];
		let canvas = MapCanvas::from_rgba(2, 1, &rgba, Dither::None).unwrap();
		let red = MapColor::nearest([255, 0, 0]);
		assert_eq!(canvas.get(0, 0), Some(red));
		assert_eq!(canvas.get(63, 127), Some(red));
		assert_eq!(canvas.get(64, 0), Some(MapColor::NONE));
		assert_eq!(
			MapCanvas::from_rgba(2, 2, &rgba, Dither::None),
			Err(MapImageError::WrongLength {
				expected: 16,
				actual: 8
			})
		);
		assert_eq!(MapCanvas::from_rgba(0, 0, &[], Dither::None), Err(MapImageError::Empty));
	}

	#[test]
	fn image_splits_into_tiles() {
		// 2 x 2 pixels on a 2 x 2 wall: each map gets one color.
		let colors = [[255u8, 255, 255], [0, 0, 0], [255, 0, 0], [0, 0, 255]];
		let rgba: Vec<u8> = colors.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
		let tiles = MapCanvas::tiles_from_rgba(2, 2, &rgba, 2, 2, Dither::FloydSteinberg).unwrap();
		assert_eq!(tiles.len(), 4);
		for (tile, color) in tiles.iter().zip(colors) {
			assert_eq!(tile.get(5, 9), Some(MapColor::nearest(color)));
		}
	}

	#[test]
	fn dither_mixes_colors() {
		// A gray between two palette colors gives more than one color with dithering.
		let rgba: Vec<u8> = [100u8, 120, 140, 255].repeat(16 * 16);
		let flat = MapCanvas::from_rgba(16, 16, &rgba, Dither::None).unwrap();
		let dithered = MapCanvas::from_rgba(16, 16, &rgba, Dither::FloydSteinberg).unwrap();
		let distinct = |c: &MapCanvas| c.as_bytes().iter().collect::<HashSet<_>>().len();
		assert_eq!(distinct(&flat), 1);
		assert!(distinct(&dithered) > 1);
	}

	#[test]
	fn changes_cover_only_the_changed_area() {
		let mut map = MapData::new();
		map.dirty = None;
		map.set_pixel(3, 4, MapColor(6));
		map.set_pixel(5, 2, MapColor(6));
		assert!(!map.set_pixel(5, 2, MapColor(6)), "same color: no change");
		let packet = map.change_packet(MapId(1)).unwrap();
		assert_eq!(packet.color_patch.columns, 3);
		assert_eq!(packet.color_patch.rows, Some(3));
		assert_eq!((packet.color_patch.color_x, packet.color_patch.color_z), (Some(3), Some(2)));
		// Row z = 2: x 3, 4, 5. Pixel (5, 2) is the last byte of the first row.
		assert_eq!(packet.color_patch.data.as_ref().unwrap().slice()[2], 6);
		assert!(!packet.icons.is_present(), "the icons did not change");

		let mut map = MapData::new();
		let mut canvas = map.canvas().clone();
		canvas.fill_rect(10, 20, 2, 1, MapColor(6));
		map.set_canvas(canvas);
		assert_eq!(map.dirty, Some((10, 20, 11, 20)));
	}

	#[test]
	fn create_skips_ids_in_use() {
		let mut maps = Maps::default();
		maps.insert(MapId(0), MapData::new());
		assert_eq!(maps.create(MapData::new()), MapId(1));
		maps.insert(MapId(5), MapData::new());
		assert_eq!(maps.create(MapData::new()), MapId(6));
		maps.set_next_id(5);
		assert_eq!(maps.create(MapData::new()), MapId(7));
	}

	/// A player gets the full map when it has the item, then only the changes. A player without
	/// the item gets nothing, unless it is a viewer.
	#[test]
	fn sync_sends_full_maps_then_changes() {
		use crate::instance::Instance;
		use crate::instance::dimension::DimensionType;
		use crate::instance::generator::{FlatGenerator, FlatLayer};
		use crate::player::Vec3;
		use crate::player::gamemode::GameMode;
		use crate::testing;
		use sandstone::protocol::game::world::block_states::STONE;
		use sandstone::protocol::packets::Packet;

		let map_packets = |client: &mut testing::TestClient| -> Vec<MapDataPacket> {
			client
				.packets()
				.into_iter()
				.filter_map(|p| match p {
					Packet::MapData(p) => Some(*p),
					_ => None,
				})
				.collect()
		};
		let mut ctx = testing::context();
		let dimension = DimensionType::OVERWORLD;
		let instance = ctx
			.instances
			.add(Instance::new(dimension, FlatGenerator::new(&dimension, &[FlatLayer::new(STONE, 1)], "minecraft:plains")));
		let (holder, mut holder_client) = testing::add_player(&mut ctx, "Holder", instance, Vec3::new(0.5, -63.0, 0.5), GameMode::Survival);
		let (viewer, mut viewer_client) = testing::add_player(&mut ctx, "Viewer", instance, Vec3::new(0.5, -63.0, 0.5), GameMode::Survival);

		let id = ctx.maps.create(MapData::with_canvas(MapCanvas::filled(MapColor(6))));
		ctx.players.get_mut(holder).unwrap().inventory_mut().add_item(id.item().unwrap());
		testing::tick(&mut ctx);
		let full = map_packets(&mut holder_client);
		assert_eq!(full.len(), 1);
		assert_eq!(full[0].map_id, VarInt(id.0));
		assert_eq!(full[0].color_patch.columns, 128);
		assert!(full[0].color_patch.data.as_ref().unwrap().slice().iter().all(|&p| p == 6));
		assert!(map_packets(&mut viewer_client).is_empty(), "no item, not a viewer");

		// No change: no packet.
		testing::tick(&mut ctx);
		assert!(map_packets(&mut holder_client).is_empty());

		// One pixel and the icons change: a 1 x 1 patch with the icons.
		let map = ctx.maps.get_mut(id).unwrap();
		map.set_pixel(10, 20, MapColor(4));
		map.set_icons(vec![MapIcon::new(MapIconType::RedPointer, 0, 0)]);
		map.add_viewer(viewer);
		testing::tick(&mut ctx);
		let change = map_packets(&mut holder_client);
		assert_eq!(change.len(), 1);
		assert_eq!((change[0].color_patch.columns, change[0].color_patch.color_x, change[0].color_patch.color_z), (1, Some(10), Some(20)));
		assert_eq!(change[0].icons.value().map(|i| i.slice().len()), Some(1));
		// The new viewer gets the whole map with the change.
		let full = map_packets(&mut viewer_client);
		assert_eq!(full.len(), 1);
		assert_eq!(full[0].color_patch.columns, 128);
		assert_eq!(full[0].color_patch.data.as_ref().unwrap().slice()[10 + 20 * 128], 4);
	}
}
