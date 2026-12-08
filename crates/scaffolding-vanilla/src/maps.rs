//! Vanilla maps: `MapsPlugin`.
//!
//! - A right click with an empty map (`minecraft:map`) makes a filled map of the area around the
//!   player at scale 0, as vanilla does. A survival player uses one empty map.
//! - A map in the main hand or the off hand draws the world near the player with the vanilla
//!   algorithm: the map color of the top block, the shade from the height of the block to the
//!   north, and the depth of water. One column in 16 changes each tick. The nether gets the
//!   vanilla noise of dirt and stone.
//! - A map in the inventory shows the players that carry it (the player icons), and a circle
//!   at the edge for a player outside the map.
//! - With `LevelPlugin`, the maps load from and save to `data/minecraft/maps/<id>.dat` and
//!   `data/minecraft/maps/last_id.dat` in the vanilla format, with each save of the level.
//!
//! The core sends the maps to the players (see `scaffolding_core::ui::map`). Vanilla loads the
//! chunks under a map. This plugin draws only the loaded chunks. Maps of other plugins (for
//! example custom images) are not changed or saved here. Banners, item frame icons, the
//! cartography table, and map copies on the crafting table are not in this plugin.

use crate::VanillaLevel;
use crate::storage::{LevelStorage, read_nbt_file, write_nbt_file};
use log::{error, warn};
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol::game::world::block_physics::{collision_shape, map_color};
use sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, LAVA, STONE, WATER};
use sandstone::protocol_types::datatypes::nbt::{NbtByteArray, NbtCompound, NbtList, NbtTag};
use scaffolding_core::event::{InstanceSave, ItemUse, ServerTick};
use scaffolding_core::instance::block::{block_info, block_name, is_air, is_fluid};
use scaffolding_core::instance::dimension::{DimensionKey, DimensionType};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::ui::{MapCanvas, MapColor, MapData, MapIcon, MapIconType, MapId, MapShade, Sound, SoundCategory};
use scaffolding_core::{Chunk, ChunkPos, GameContext, Hand, InstanceId, PlayerId, Plugin, Priority, Vec3};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The vanilla map color ID of water (`MapColor.WATER`).
const WATER_COLOR: u8 = 12;

/// The vanilla maps: empty maps make filled maps, held maps draw the world, and maps show the
/// players that carry them. See the module documentation.
#[derive(Debug, Default)]
pub struct MapsPlugin;

impl Plugin for MapsPlugin {
	fn name(&self) -> &str {
		"maps"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let mut maps = VanillaMaps::default();
		if let Some(level) = VanillaLevel::get(ctx) {
			maps.folder = Some(maps_dir(level.storage()));
			// The instance of each vanilla dimension, for the maps of that dimension.
			let instances: HashMap<DimensionKey, InstanceId> = ctx
				.instances
				.iter()
				.filter(|(id, instance)| level.instance(&instance.dimension_key) == Some(*id))
				.map(|(id, instance)| (instance.dimension_key.clone(), id))
				.collect();
			maps.load(ctx, &instances);
		}
		ctx.resources.insert(maps);

		ctx.events.listen::<ItemUse>().priority(Priority::MONITOR).ignore_cancelled().handle(use_empty_map);
		ctx.events.on(|ctx: &mut GameContext, e: &mut ServerTick| tick(ctx, e.tick));
		// Save with each save of the default instance (autosave and `ctx.save_all`), as level.dat.
		ctx.events.on(|ctx: &mut GameContext, e: &mut InstanceSave| {
			if VanillaLevel::get(ctx).and_then(VanillaLevel::default_instance) == Some(e.instance) {
				save(ctx, false);
			}
		});
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		save(ctx, true);
	}
}

/// A map that draws the world: the vanilla `MapItemSavedData` without the pixels (those are in
/// `ctx.maps`).
#[derive(Debug, Clone, PartialEq)]
pub struct WorldMap {
	/// The dimension of the map, for the save file.
	pub dimension: DimensionKey,
	/// The instance that the map draws. `None` if no instance has the dimension.
	pub instance: Option<InstanceId>,
	/// The block at the center of the map.
	pub center_x: i32,
	pub center_z: i32,
	/// True if the map shows the players that carry it.
	pub tracking_position: bool,
	/// True if a far player shows as a small circle at the edge (vanilla: explorer maps).
	pub unlimited_tracking: bool,
}

impl WorldMap {
	/// The vanilla center of a new map at scale `scale` that contains the block `x`, `z`: the
	/// world is in a grid of maps, and the first map is centered on 0, 0.
	pub fn center(x: i32, z: i32, scale: u8) -> (i32, i32) {
		let size = 128 << scale.min(scaffolding_core::ui::map::MAX_MAP_SCALE);
		let center = |v: i32| ((v + 64) as f64 / size as f64).floor() as i32 * size + size / 2 - 64;
		(center(x), center(z))
	}
}

/// The state of the vanilla maps, in `ctx.resources` while `MapsPlugin` is enabled.
#[derive(Debug, Default)]
pub struct VanillaMaps {
	maps: HashMap<MapId, WorldMap>,
	/// The update step of each player that holds a map: one column in 16 changes each tick.
	steps: HashMap<(MapId, PlayerId), u32>,
	/// The maps that changed after the last save.
	unsaved: HashSet<MapId>,
	/// `data/minecraft/maps` of the level, if `LevelPlugin` is enabled.
	folder: Option<PathBuf>,
	/// True if a map was made after the last save, so `last_id.dat` must be written.
	new_maps: bool,
}

impl VanillaMaps {
	pub fn get(ctx: &GameContext) -> Option<&VanillaMaps> {
		ctx.resources.get()
	}

	/// The world data of a map, or `None` for a map that does not draw the world.
	pub fn world_map(&self, id: MapId) -> Option<&WorldMap> {
		self.maps.get(&id)
	}

	/// Make a map of the world, the same as a new vanilla map: centered on the grid cell of the
	/// block `x`, `z` (see `WorldMap::center`), with the player icons. Give the player
	/// `id.item()`. Returns `None` if `MapsPlugin` is not enabled or the instance does not exist.
	pub fn create(ctx: &mut GameContext, instance: InstanceId, x: i32, z: i32, scale: u8) -> Option<MapId> {
		let dimension = ctx.instances.get(instance)?.dimension_key.clone();
		if !ctx.resources.contains::<VanillaMaps>() {
			return None;
		}
		let (center_x, center_z) = WorldMap::center(x, z, scale);
		let id = ctx.maps.create(MapData::new().scale(scale));
		let maps = ctx.resources.get_mut::<VanillaMaps>()?;
		maps.maps.insert(
			id,
			WorldMap {
				dimension,
				instance: Some(instance),
				center_x,
				center_z,
				tracking_position: true,
				unlimited_tracking: false,
			},
		);
		maps.unsaved.insert(id);
		maps.new_maps = true;
		Some(id)
	}

	/// Read the saved maps and `last_id.dat`. A file that does not read gives a warning.
	fn load(&mut self, ctx: &mut GameContext, instances: &HashMap<DimensionKey, InstanceId>) {
		let Some(folder) = self.folder.clone() else { return };
		let entries = match std::fs::read_dir(&folder) {
			Ok(entries) => entries,
			Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
			Err(e) => {
				warn!("Cannot read the map folder {}: {e}", folder.display());
				return;
			}
		};
		for entry in entries.flatten() {
			let path = entry.path();
			let Some(id) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".dat")).and_then(|n| n.parse::<i32>().ok()) else {
				continue;
			};
			match read_map(&path) {
				Ok(_) if ctx.maps.contains(MapId(id)) => {
					warn!("Map {id} is already in use by another plugin, so {} is not loaded. Enable MapsPlugin first", path.display());
				}
				Ok((mut world, data)) => {
					world.instance = instances.get(&world.dimension).copied();
					ctx.maps.insert(MapId(id), data);
					self.maps.insert(MapId(id), world);
				}
				Err(e) => warn!("Cannot read the map {}: {e:#}", path.display()),
			}
		}
		let last_id = folder.join("last_id.dat");
		if last_id.exists() {
			match read_nbt_file(&last_id).map(|root| data_int(&root, "map")) {
				Ok(Some(last)) => ctx.maps.set_next_id(ctx.maps.next_id().max(last.saturating_add(1))),
				Ok(None) => warn!("{} has no map ID", last_id.display()),
				Err(e) => warn!("Cannot read {}: {e:#}", last_id.display()),
			}
		}
	}
}

/// The folder of the vanilla 26.x map files.
pub fn maps_dir(storage: &LevelStorage) -> PathBuf {
	storage.root().join("data").join("minecraft").join("maps")
}

fn data_int(root: &NbtCompound, name: &str) -> Option<i32> {
	match root.get("data") {
		Some(NbtTag::Compound(data)) => match data.get(name) {
			Some(NbtTag::Int(v)) => Some(*v),
			_ => None,
		},
		_ => None,
	}
}

/// Read one vanilla map file.
fn read_map(path: &Path) -> anyhow::Result<(WorldMap, MapData)> {
	let root = read_nbt_file(path)?;
	let Some(NbtTag::Compound(data)) = root.get("data") else {
		anyhow::bail!("no data compound");
	};
	let int = |name: &str| match data.get(name) {
		Some(NbtTag::Int(v)) => *v,
		_ => 0,
	};
	let byte = |name: &str| match data.get(name) {
		Some(NbtTag::Byte(v)) => *v,
		_ => 0,
	};
	let colors = match data.get("colors") {
		Some(NbtTag::ByteArray(colors)) => MapCanvas::from_bytes(&colors.list.iter().map(|b| *b as u8).collect::<Vec<_>>()),
		_ => None,
	};
	let canvas = colors.ok_or_else(|| anyhow::anyhow!("the colors are not 16384 bytes"))?;
	let world = WorldMap {
		dimension: DimensionKey::new(data.get_string("dimension").unwrap_or_else(|| DimensionKey::OVERWORLD.to_string())),
		instance: None,
		center_x: int("xCenter"),
		center_z: int("zCenter"),
		tracking_position: byte("trackingPosition") != 0,
		unlimited_tracking: byte("unlimitedTracking") != 0,
	};
	let map = MapData::with_canvas(canvas).scale(byte("scale").clamp(0, 4) as u8).locked(byte("locked") != 0);
	Ok((world, map))
}

/// The vanilla NBT of a map file.
fn map_nbt(world: &WorldMap, map: &MapData) -> NbtCompound {
	let mut data = NbtCompound::new_no_name();
	data.add("dimension", world.dimension.as_str());
	data.add("xCenter", world.center_x);
	data.add("zCenter", world.center_z);
	data.add("scale", map.map_scale() as i8);
	data.add("locked", map.is_locked() as i8);
	data.add("trackingPosition", world.tracking_position as i8);
	data.add("unlimitedTracking", world.unlimited_tracking as i8);
	data.add("colors", NbtByteArray::new(map.canvas().as_bytes().iter().map(|b| *b as i8).collect()));
	data.add("banners", NbtList::new());
	data.add("frames", NbtList::new());
	let mut root = NbtCompound::new(Some(""));
	root.add("data", data);
	root.add("DataVersion", DATA_VERSION);
	root
}

/// Write the changed maps and `last_id.dat`. `now` writes on this thread (for the shutdown),
/// else a worker thread writes the files.
fn save(ctx: &mut GameContext, now: bool) {
	let Some(state) = ctx.resources.get_mut::<VanillaMaps>() else { return };
	let Some(folder) = state.folder.clone() else { return };
	let mut files = Vec::new();
	for id in state.unsaved.drain() {
		if let (Some(world), Some(map)) = (state.maps.get(&id), ctx.maps.get(id)) {
			files.push((folder.join(format!("{}.dat", id.0)), map_nbt(world, map)));
		}
	}
	if std::mem::take(&mut state.new_maps) {
		let mut data = NbtCompound::new_no_name();
		data.add("map", ctx.maps.next_id().saturating_sub(1));
		let mut root = NbtCompound::new(Some(""));
		root.add("data", data);
		root.add("DataVersion", DATA_VERSION);
		files.push((folder.join("last_id.dat"), root));
	}
	if files.is_empty() {
		return;
	}
	let write = move || {
		for (path, nbt) in files {
			if let Err(e) = write_nbt_file(&path, &nbt) {
				error!("Cannot save the map {}: {e:#}", path.display());
			}
		}
	};
	if now {
		write();
	} else {
		ctx.scheduler.spawn_async_then(async move { tokio::task::spawn_blocking(write).await }, |_, result| {
			if let Err(e) = result {
				error!("Cannot save the maps: {e}");
			}
		});
	}
}

/// A right click with an empty map makes a filled map.
fn use_empty_map(ctx: &mut GameContext, e: &mut ItemUse) {
	if e.item.name() != "minecraft:map" {
		return;
	}
	let Some(player) = ctx.players.get(e.player).filter(|p| !p.is_dead() && p.game_mode != GameMode::Spectator) else {
		return;
	};
	let (instance, position, creative, slot) = (player.instance(), player.position, player.game_mode == GameMode::Creative, player.hand_slot(e.hand));
	let Some(id) = VanillaMaps::create(ctx, instance, position.x.floor() as i32, position.z.floor() as i32, 0) else {
		return;
	};
	let Some(filled) = id.item() else { return };
	ctx.play_sound_from(e.player, &Sound::new("minecraft:ui.cartography_table.take_result").category(SoundCategory::Player));

	let Some(player) = ctx.players.get_mut(e.player) else { return };
	let rest = if creative {
		Some(e.item.clone())
	} else {
		(e.item.count() > 1).then(|| e.item.copy_with_count(e.item.count() - 1))
	};
	let Some(rest) = rest else {
		// The last empty map becomes the filled map.
		player.inventory_mut().set(slot, filled);
		return;
	};
	player.inventory_mut().set(slot, rest);
	if let Some(left) = player.inventory_mut().add_item(filled) {
		ctx.drop_item(e.player, left);
	}
}

/// Each tick: draw the world on the held maps and show the players on the carried maps.
fn tick(ctx: &mut GameContext, tick: u64) {
	let Some(mut state) = ctx.resources.remove::<VanillaMaps>() else { return };
	if state.maps.is_empty() {
		ctx.resources.insert(state);
		return;
	}
	let mut steps = HashMap::new();
	// The players with each map, for the icons.
	let mut carriers: HashMap<MapId, Vec<PlayerId>> = HashMap::new();
	for (player_id, player) in ctx.players.iter() {
		if player.is_dead() {
			continue;
		}
		let held: Vec<MapId> = [Hand::Main, Hand::Off].into_iter().filter_map(|hand| player.item_in_hand(hand)).filter_map(MapId::of).collect();
		for id in ctx.maps.carried_by(player).filter(|id| state.maps.contains_key(id)) {
			let list = carriers.entry(id).or_default();
			if !list.contains(&player_id) {
				list.push(player_id);
			}
		}
		for id in held {
			let Some(world) = state.maps.get(&id).filter(|w| w.instance == Some(player.instance())) else {
				continue;
			};
			let step = state.steps.get(&(id, player_id)).copied().unwrap_or(0).wrapping_add(1);
			steps.insert((id, player_id), step);
			let Some(instance) = ctx.instances.get(player.instance()) else { continue };
			let Some(map) = ctx.maps.get_mut(id).filter(|m| !m.is_locked()) else { continue };
			if update(instance.dimension_type, |pos| instance.chunk(pos), world, map, player.position, step) {
				state.unsaved.insert(id);
			}
		}
	}
	state.steps = steps;

	// Vanilla sends the icons every 5 ticks.
	if tick.is_multiple_of(5) {
		for (id, world) in &state.maps {
			let Some(map) = ctx.maps.get(*id) else { continue };
			let icons: Vec<MapIcon> = if world.tracking_position {
				carriers
					.get(id)
					.into_iter()
					.flatten()
					.filter_map(|p| ctx.players.get(*p))
					.filter(|p| Some(p.instance()) == world.instance)
					.filter_map(|p| {
						let nether = ctx.instances.get(p.instance()).is_some_and(|i| has_ceiling(&i.dimension_type));
						player_icon(world, map.map_scale(), p.position, p.yaw, nether, tick)
					})
					.collect()
			} else {
				Vec::new()
			};
			if let Some(map) = ctx.maps.get_mut(*id) {
				map.set_icons(icons);
			}
		}
	}
	ctx.resources.insert(state);
}

/// True for a dimension with a ceiling (the nether), where vanilla maps show noise.
fn has_ceiling(dimension: &DimensionType) -> bool {
	dimension.name == DimensionType::THE_NETHER.name
}

/// The icon of a player on a map, as vanilla `MapItemSavedData.addDecoration`: an arrow on the
/// map, a circle at the edge within 320 map pixels, and a small circle farther away for a map
/// with unlimited tracking.
fn player_icon(world: &WorldMap, scale: u8, position: Vec3, yaw: f32, nether: bool, tick: u64) -> Option<MapIcon> {
	let size = (1 << scale) as f32;
	let fx = (position.x - world.center_x as f64) as f32 / size;
	let fz = (position.z - world.center_z as f64) as f32 / size;
	let mut x = ((fx * 2.0) as f64 + 0.5) as i32 as i8;
	let mut z = ((fz * 2.0) as f64 + 0.5) as i32 as i8;
	if (-63.0..=63.0).contains(&fx) && (-63.0..=63.0).contains(&fz) {
		let rotation = if nether {
			// Vanilla spins the arrow in the nether, from the day time.
			let k = (tick / 10) as i32;
			k.wrapping_mul(k).wrapping_mul(34_187_121).wrapping_add(k.wrapping_mul(121)) >> 15 & 15
		} else {
			let yaw = yaw as f64
				+ if yaw < 0.0 {
					-8.0
				} else {
					8.0
				};
			(yaw * 16.0 / 360.0) as i32
		};
		return Some(MapIcon::new(MapIconType::WhiteArrow, x, z).rotation((rotation & 15) as u8));
	}
	let kind = if fx.abs() < 320.0 && fz.abs() < 320.0 {
		MapIconType::WhiteCircle
	} else if world.unlimited_tracking {
		MapIconType::SmallWhiteCircle
	} else {
		return None;
	};
	if fx <= -63.0 {
		x = -128;
	}
	if fz <= -63.0 {
		z = -128;
	}
	if fx >= 63.0 {
		x = 127;
	}
	if fz >= 63.0 {
		z = 127;
	}
	Some(MapIcon::new(kind, x, z))
}

/// True if the state has a fluid: water, lava, waterlogged blocks, and the plants that are
/// always in water.
fn has_fluid(state: i32) -> bool {
	is_fluid(state)
		|| matches!(
			block_name(state),
			Some("minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:bubble_column")
		)
}

/// The state that a map shows for a block with a fluid: the fluid, unless the block has a full
/// top face (vanilla `getCorrectStateForFluidBlock`).
fn fluid_or_block(state: i32) -> i32 {
	let full_top = collision_shape(state).is_some_and(|boxes| boxes.iter().any(|b| b[0] <= 0.0 && b[2] <= 0.0 && b[3] >= 1.0 && b[4] >= 1.0 && b[5] >= 1.0));
	if full_top {
		return state;
	}
	if block_info(state).is_some_and(|b| b.first_id == LAVA) {
		LAVA
	} else {
		WATER
	}
}

/// The highest block that is not air in a column, or `None` for an empty column.
fn top_block(chunk: &Chunk, x: u8, z: u8) -> Option<i32> {
	for (index, section) in chunk.sections().iter().enumerate().rev() {
		if section.is_empty() {
			continue;
		}
		let bottom = chunk.min_y() + index as i32 * 16;
		for y in (bottom..bottom + 16).rev() {
			if chunk.block(x, y, z).is_some_and(|s| !is_air(s)) {
				return Some(y);
			}
		}
	}
	None
}

/// The block that a map shows for one column, its height, and the depth of the fluid below it
/// (vanilla `MapItem.update`).
fn column(chunk: &Chunk, x: u8, z: u8) -> (i32, i32, i32) {
	let min_y = chunk.min_y();
	let block = |y: i32| chunk.block(x, y, z).unwrap_or(0);
	let mut y = top_block(chunk, x, z).map_or(min_y, |top| top + 1);
	if y <= min_y {
		return (BEDROCK, y, 0);
	}
	let mut state;
	loop {
		y -= 1;
		state = block(y);
		if map_color(state) != Some(0) || y <= min_y {
			break;
		}
	}
	let mut depth = 0;
	if y > min_y && has_fluid(state) {
		let mut below = y - 1;
		loop {
			let fluid = block(below);
			below -= 1;
			depth += 1;
			if below <= min_y || !has_fluid(fluid) {
				break;
			}
		}
		state = fluid_or_block(state);
	}
	(state, y, depth)
}

/// Draw the world on a map with the vanilla `MapItem.update`: the area within 128 map pixels of
/// the player (64 in the nether), one column in 16 for each `step`. Returns true if a pixel
/// changed.
fn update<'a>(dimension: DimensionType, chunk_at: impl Fn(ChunkPos) -> Option<&'a Chunk>, world: &WorldMap, map: &mut MapData, position: Vec3, step: u32) -> bool {
	let size = 1i32 << map.map_scale();
	let (center_x, center_z) = (world.center_x, world.center_z);
	// Java integer division (to zero), as vanilla.
	let player_x = (position.x - center_x as f64).floor() as i32 / size + 64;
	let player_z = (position.z - center_z as f64).floor() as i32 / size + 64;
	let ceiling = has_ceiling(&dimension);
	let mut radius = 128 / size;
	if ceiling {
		radius /= 2;
	}
	let mut changed_any = false;
	let mut changed = false;
	for x in player_x - radius + 1..player_x + radius {
		if (x & 15) != (step & 15) as i32 && !changed {
			continue;
		}
		changed = false;
		let mut previous_height = 0.0;
		for z in player_z - radius - 1..player_z + radius {
			if !(0..128).contains(&x) || !(-1..128).contains(&z) {
				continue;
			}
			let distance = (x - player_x).pow(2) + (z - player_z).pow(2);
			let edge = distance > (radius - 2) * (radius - 2);
			let block_x = (center_x / size + x - 64) * size;
			let block_z = (center_z / size + z - 64) * size;
			let Some(chunk) = chunk_at(ChunkPos::new(block_x >> 4, block_z >> 4)) else { continue };

			// The colors in the area of the pixel, in the order that they are found.
			let mut colors: Vec<(u8, u32)> = Vec::new();
			let mut add = |color: u8, count: u32| match colors.iter_mut().find(|(c, _)| *c == color) {
				Some((_, n)) => *n += count,
				None => colors.push((color, count)),
			};
			let mut height = 0.0;
			let mut depth = 0;
			if ceiling {
				let mut noise = block_x.wrapping_add(block_z.wrapping_mul(231_871));
				noise = noise.wrapping_mul(noise).wrapping_mul(31_287_121).wrapping_add(noise.wrapping_mul(11));
				if (noise >> 20 & 1) == 0 {
					add(map_color(DIRT).unwrap_or(0), 10);
				} else {
					add(map_color(STONE).unwrap_or(0), 100);
				}
				height = 100.0;
			} else {
				for dx in 0..size {
					for dz in 0..size {
						let (state, y, fluid_depth) = column(chunk, ((block_x + dx) & 15) as u8, ((block_z + dz) & 15) as u8);
						depth += fluid_depth;
						height += y as f64 / (size * size) as f64;
						add(map_color(state).unwrap_or(0), 1);
					}
				}
			}
			depth /= size * size;
			let mut best = (0u8, 0u32);
			for &(color, count) in &colors {
				if count > best.1 {
					best = (color, count);
				}
			}
			let checker = ((x + z) & 1) as f64;
			let shade = if best.0 == WATER_COLOR {
				let value = depth as f64 * 0.1 + checker * 0.2;
				if value < 0.5 {
					MapShade::High
				} else if value > 0.9 {
					MapShade::Low
				} else {
					MapShade::Normal
				}
			} else {
				let value = (height - previous_height) * 4.0 / (size + 4) as f64 + (checker - 0.5) * 0.4;
				if value > 0.6 {
					MapShade::High
				} else if value < -0.6 {
					MapShade::Low
				} else {
					MapShade::Normal
				}
			};
			previous_height = height;
			if z >= 0 && distance < radius * radius && (!edge || (x + z) & 1 != 0) {
				let color = MapColor::new(best.0, shade).unwrap_or(MapColor::NONE);
				if map.set_pixel(x as usize, z as usize, color) {
					changed = true;
					changed_any = true;
				}
			}
		}
	}
	changed_any
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::game::world::block_states::GRASS_BLOCK;
	use sandstone::protocol::packets::packet_parts::player::UseItemHand;
	use sandstone::protocol::packets::{Packet, UseItemPacket};
	use sandstone::protocol_types::datatypes::var_types::VarInt;
	use scaffolding_core::ItemStack;
	use scaffolding_core::instance::Instance;
	use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
	use scaffolding_core::testing;

	#[test]
	fn centers_follow_the_vanilla_grid() {
		// Scale 0: cells of 128 blocks, the first one from -64 to 63.
		assert_eq!(WorldMap::center(0, 0, 0), (0, 0));
		assert_eq!(WorldMap::center(63, -64, 0), (0, 0));
		assert_eq!(WorldMap::center(64, -65, 0), (128, -128));
		// Scale 1: cells of 256 blocks, the first one from -64 to 191.
		assert_eq!(WorldMap::center(100, 0, 1), (64, 64));
	}

	#[test]
	fn icons_match_vanilla() {
		let world = WorldMap {
			dimension: DimensionKey::overworld(),
			instance: None,
			center_x: 0,
			center_z: 0,
			tracking_position: true,
			unlimited_tracking: false,
		};
		// 10 blocks east at scale 0: 20 half pixels. A yaw of 90 points west (rotation 4 is east).
		let icon = player_icon(&world, 0, Vec3::new(10.0, 64.0, 0.0), 90.0, false, 0).unwrap();
		assert_eq!((icon.kind, icon.x, icon.z, icon.rotation), (MapIconType::WhiteArrow, 20, 0, 4));
		let icon = player_icon(&world, 0, Vec3::new(0.0, 64.0, 0.0), -90.0, false, 0).unwrap();
		assert_eq!(icon.rotation, 12);
		// Outside the map: a circle at the edge, then nothing.
		let icon = player_icon(&world, 0, Vec3::new(100.0, 64.0, -5.0), 0.0, false, 0).unwrap();
		// -5 * 2 + 0.5 is -9.5: the Java cast goes to zero.
		assert_eq!((icon.kind, icon.x, icon.z), (MapIconType::WhiteCircle, 127, -9));
		assert!(player_icon(&world, 0, Vec3::new(400.0, 64.0, 0.0), 0.0, false, 0).is_none());
		let unlimited = WorldMap {
			unlimited_tracking: true,
			..world
		};
		assert_eq!(player_icon(&unlimited, 0, Vec3::new(400.0, 64.0, 0.0), 0.0, false, 0).unwrap().kind, MapIconType::SmallWhiteCircle);
	}

	#[test]
	fn columns_find_the_surface() {
		let dimension = DimensionType::OVERWORLD;
		let mut chunk = Chunk::new(ChunkPos::new(0, 0), &dimension);
		// Grass at -64. Water from -63 to -61 over x = 1.
		chunk.set_block(0, -64, 0, GRASS_BLOCK);
		chunk.set_block(1, -64, 0, GRASS_BLOCK);
		for y in -63..=-61 {
			chunk.set_block(1, y, 0, WATER);
		}
		chunk.set_block(2, -60, 0, scaffolding_core::instance::block::default_state("minecraft:glass").unwrap());
		chunk.set_block(2, -64, 0, STONE);
		assert_eq!(column(&chunk, 0, 0), (GRASS_BLOCK, -64, 0));
		assert_eq!(column(&chunk, 1, 0), (WATER, -61, 2));
		// Glass has no map color: the map shows the stone below.
		assert_eq!(column(&chunk, 2, 0), (STONE, -64, 0));
		assert_eq!(column(&chunk, 3, 0), (BEDROCK, -64, 0), "an empty column is bedrock, as vanilla");
	}

	#[test]
	fn held_map_draws_the_world() {
		let mut ctx = testing::context();
		let dimension = DimensionType::OVERWORLD;
		let generator = FlatGenerator::new(&dimension, &[FlatLayer::new(BEDROCK, 1), FlatLayer::new(GRASS_BLOCK, 1)], "minecraft:plains");
		let instance = ctx.instances.add(Instance::new(dimension, generator));
		for x in -2..2 {
			for z in -2..2 {
				ctx.instances.get_mut(instance).unwrap().load_chunk(ChunkPos::new(x, z));
			}
		}
		MapsPlugin.on_enable(&mut ctx);
		let (player, _client) = testing::add_player(&mut ctx, "Steve", instance, Vec3::new(0.5, -62.0, 0.5), GameMode::Survival);
		let empty = ItemStack::of("minecraft:map").unwrap().with_count(2);
		ctx.players.get_mut(player).unwrap().inventory_mut().set(36, empty);

		testing::receive(&mut ctx, player, Packet::UseItem(UseItemPacket::new(UseItemHand::MainHand, VarInt(1), 0.0, 0.0)));
		let p = ctx.players.get(player).unwrap();
		assert_eq!(p.inventory().get(36).map(ItemStack::count), Some(1), "one empty map is used");
		let id = p.inventory().iter().find_map(|(_, s)| MapId::of(s)).expect("the player has the filled map");
		assert_eq!(VanillaMaps::get(&ctx).unwrap().world_map(id).unwrap().center_x, 0);

		// Hold the filled map for 16 ticks: every column near the player is drawn.
		let slot = p.inventory().iter().find(|(_, s)| MapId::of(s).is_some()).map(|(slot, _)| slot).unwrap();
		let filled = ctx.players.get_mut(player).unwrap().inventory_mut().take(slot);
		ctx.players.get_mut(player).unwrap().inventory_mut().set(36, filled);
		for _ in 0..16 {
			testing::tick(&mut ctx);
		}
		let map = ctx.maps.get(id).unwrap();
		// The player is at pixel 64, 64. Flat grass: the grass color with the normal shade or the
		// checker pattern of flat ground (vanilla: +-0.2 is inside the normal range).
		let grass = MapColor::new(map_color(GRASS_BLOCK).unwrap(), MapShade::Normal).unwrap();
		assert_eq!(map.pixel(64, 64), Some(grass));
		assert_eq!(map.pixel(40, 70), Some(grass));
		// With no loaded chunks, nothing is drawn.
		let world = VanillaMaps::get(&ctx).unwrap().world_map(id).unwrap().clone();
		let mut blank = MapData::new();
		for step in 0..16 {
			assert!(!update(dimension, |_| None, &world, &mut blank, Vec3::new(0.5, -62.0, 0.5), step));
		}
		assert_eq!(blank.canvas(), &MapCanvas::new());
		// The icon of the player is at the center.
		testing::tick(&mut ctx);
		while !ctx.tick.is_multiple_of(5) {
			testing::tick(&mut ctx);
		}
		let icons = ctx.maps.get(id).unwrap().icons();
		assert_eq!(icons.len(), 1);
		assert_eq!((icons[0].x, icons[0].z), (1, 1));
	}

	#[test]
	fn maps_save_and_load() {
		let dir = std::env::temp_dir().join(format!("scaffolding-vanilla-maps-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let world = WorldMap {
			dimension: DimensionKey::new(DimensionKey::THE_NETHER),
			instance: None,
			center_x: 128,
			center_z: -128,
			tracking_position: true,
			unlimited_tracking: false,
		};
		let mut map = MapData::new().scale(2).locked(true);
		map.set_pixel(3, 4, MapColor(6));
		let path = dir.join("5.dat");
		write_nbt_file(&path, &map_nbt(&world, &map)).unwrap();
		let (read_world, read) = read_map(&path).unwrap();
		assert_eq!(read_world, world);
		assert_eq!(read.canvas(), map.canvas());
		assert_eq!((read.map_scale(), read.is_locked()), (2, true));
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
