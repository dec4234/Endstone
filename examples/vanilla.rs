//! A vanilla-style server: the three vanilla dimensions, vanilla player data and
//! vanilla commands, and the vanilla placement rules (fences connect, doors open, torches hang on
//! walls). All of it comes from the optional `scaffolding-vanilla` crate.
//!
//! Run with `cargo run --release --features full --example vanilla`. The world folder is `level-name` in
//! `scaffolding.toml`. The structures (villages, mansions, and others) use the vanilla templates that
//! Scaffolding includes. To use other templates, pass a server jar after `--`. Add your player name
//! to `operators` in `scaffolding.toml` to try `/locate structure #village`.
//!
//! Maps: right click with an empty map to make a vanilla map of the area (`MapsPlugin`). The
//! `PictureMaps` plugin below shows the API for custom images:
//! - `/picture`: a map with an image that the server draws.
//! - `/picture wall`: the same image on 2 x 2 maps, for item frames.
//! - `/picture live`: a map that the server changes each tick. Only the changed pixels go to the
//!   client.
//! - `/picture url <url> [width]`: download an image (PNG, JPEG, GIF, WebP or BMP) and make it
//!   `width` maps wide (1 by default). The height comes from the shape of the image. Operators
//!   only, because the server downloads the URL.

use scaffolding::command::{ArgumentType, CommandResult, argument, literal};
use scaffolding::event::ServerTick;
use scaffolding::plugin::builtin::LoggingPlugin;
use scaffolding::ui::{Dither, MAX_PICTURE_SIDE, MapCanvas, MapColor, MapData, MapIcon, MapIconType, MapId, MapPicture, MapShade};
use scaffolding::vanilla::worldgen::structure::template::StructureTemplates;
use scaffolding::vanilla::{BlocksPlugin, LevelPlugin, MapsPlugin, VanillaCommandsPlugin};
use scaffolding::{CommandContext, GameContext, Plugin, Server, ServerConfig, TextComponent};
use scaffolding_example_tools::ExampleTools;
use std::path::Path;
use scaffolding_daylight::DaylightCyclePlugin;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let config = ServerConfig::load_or_create("scaffolding.toml")?;
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;

	// `LevelPlugin` opens (or makes) the world folder. `VanillaCommandsPlugin` adds the vanilla
	// commands, such as `/tp`, `/gamemode`, `/give`, `/locate`, `/ban`, `/op` and `/whitelist`. `BlocksPlugin` adds the placement rules. `LoggingPlugin` logs
	// joins and leaves. `MapsPlugin` adds the vanilla maps and saves them in the world folder, so
	// it comes after `LevelPlugin`.
	let level = match std::env::args_os().nth(1) {
		Some(jar) => LevelPlugin::open_with_structure_templates(&config.level_name, StructureTemplates::from_jar(Path::new(&jar))?)?,
		None => LevelPlugin::open(&config.level_name)?,
	};
	Server::builder(config)
		.plugin(level)
		.plugin(VanillaCommandsPlugin::new())
		.plugin(BlocksPlugin)
		.plugin(MapsPlugin)
		.plugin(PictureMaps::default())
		.plugin(LoggingPlugin)
		.plugin(ExampleTools::new().operator_by_default())
		.plugin(DaylightCyclePlugin::new())
		.build()
		.run()
		.await
}

/// Maps with custom images. The maps are in `ctx.maps`, and the core sends each map to the players
/// that have its item.
#[derive(Default)]
struct PictureMaps {
	maps: Option<Pictures>,
}

#[derive(Clone)]
struct Pictures {
	picture: MapId,
	wall: Vec<MapId>,
	live: MapId,
}

impl Plugin for PictureMaps {
	fn name(&self) -> &str {
		"picture-maps"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		// An RGBA image. A real server can decode a PNG file into the same bytes.
		let (width, height) = (256, 256);
		let image = sunset(width, height);

		// One map: the image is scaled to 128 x 128 and dithered into the map colors. A locked map
		// shows a lock in the tooltip.
		let canvas = match MapCanvas::from_rgba(width, height, &image, Dither::FloydSteinberg) {
			Ok(canvas) => canvas,
			Err(e) => {
				log::error!("Cannot draw the picture: {e}");
				return;
			}
		};
		let mut map = MapData::with_canvas(canvas).locked(true);
		map.set_icons(vec![MapIcon::new(MapIconType::RedPointer, 0, 40).name("The sun")]);
		let picture = ctx.maps.create(map);

		// A wall of 2 x 2 maps: the image at twice the size. The first map is at the top left.
		let wall = match MapCanvas::tiles_from_rgba(width, height, &image, 2, 2, Dither::FloydSteinberg) {
			Ok(tiles) => tiles.into_iter().map(|tile| ctx.maps.create(MapData::with_canvas(tile).locked(true))).collect(),
			Err(e) => {
				log::error!("Cannot draw the picture wall: {e}");
				return;
			}
		};

		// A map that changes: a dot moves on a dark background (see `draw_live`).
		let live = ctx.maps.create(MapData::with_canvas(MapCanvas::filled(MapColor::nearest([20, 20, 30]))));
		let pictures = Pictures {
			picture,
			wall,
			live,
		};
		self.maps = Some(pictures.clone());

		let give = pictures.clone();
		ctx.commands.register(
			literal("picture")
				.executes(move |ctx, cmd| give_maps(ctx, cmd, &[give.picture]))
				.then(literal("wall").executes({
					let wall = pictures.wall.clone();
					move |ctx, cmd| give_maps(ctx, cmd, &wall)
				}))
				.then(literal("live").executes(move |ctx, cmd| give_maps(ctx, cmd, &[live])))
				// A URL has `:` and `/`, which a word argument does not allow. So the rest of the
				// input is one greedy argument, and `picture_from_url` reads the width at the end.
				.then(literal("url").permission(2).then(argument("url", ArgumentType::Greedy).executes(picture_from_url))),
		);
		ctx.events.on(move |ctx: &mut GameContext, e: &mut ServerTick| draw_live(ctx, live, e.tick));
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		// The maps are only in memory. Remove them, so a new enable does not add them again.
		if let Some(pictures) = self.maps.take() {
			for id in [pictures.picture, pictures.live].into_iter().chain(pictures.wall) {
				ctx.maps.remove(id);
			}
		}
	}
}

/// Give the player of a command the filled map items of some maps.
fn give_maps(ctx: &mut GameContext, cmd: &CommandContext, maps: &[MapId]) -> CommandResult {
	let player_id = cmd.player()?;
	let player = ctx.players.get_mut(player_id).ok_or("You are not online")?;
	for id in maps {
		let item = id.item().ok_or("This version has no filled map item")?;
		if let Some(left) = player.inventory_mut().add_item(item) {
			ctx.drop_item(player_id, left);
			return Ok(());
		}
	}
	player.send_message(TextComponent::new(format!("You got {} map(s)", maps.len())));
	Ok(())
}

/// `/picture url <url> [width]`: download the image off the game loop, then give the maps to the
/// player.
fn picture_from_url(ctx: &mut GameContext, cmd: &CommandContext) -> CommandResult {
	let player_id = cmd.player()?;
	let input = cmd.args.string("url").ok_or("Give the URL of an image")?;
	let (url, width) = split_width(input).map_err(|e| e.to_string())?;
	cmd.reply(ctx, format!("Downloading the image, {width} map(s) wide..."));
	ctx.scheduler.spawn_async_then(MapPicture::download(url, width, Dither::FloydSteinberg), move |ctx, picture| {
		let picture = match picture {
			Ok(picture) => picture,
			Err(e) => {
				if let Some(player) = ctx.players.get(player_id) {
					player.send_message(TextComponent::new(format!("Cannot make the picture: {e}")));
				}
				return;
			}
		};
		let (columns, rows) = (picture.columns(), picture.rows());
		let maps = ctx.maps.create_picture(picture);
		for id in maps {
			let (Some(item), Some(player)) = (id.item(), ctx.players.get_mut(player_id)) else { return };
			// A full inventory drops the rest of the maps at the feet of the player.
			if let Some(left) = player.inventory_mut().add_item(item) {
				ctx.drop_item(player_id, left);
			}
		}
		let Some(player) = ctx.players.get(player_id) else { return };
		player.send_message(TextComponent::new(format!("You got a picture of {columns} x {rows} maps. Put them in item frames in rows of {columns}, from the top left.")));
	});
	Ok(())
}

/// Split `<url> [width]`: the width is the last word if it is a number. It must be 1 to
/// `MAX_PICTURE_SIDE`.
fn split_width(input: &str) -> Result<(String, usize), String> {
	let input = input.trim();
	let (url, width) = match input.rsplit_once(char::is_whitespace) {
		Some((url, last)) if last.chars().all(|c| c.is_ascii_digit()) => (url.trim(), last.parse::<usize>().map_err(|_| format!("The width {last} is too large"))?),
		_ => (input, 1),
	};
	if url.is_empty() || url.contains(char::is_whitespace) {
		return Err("Use /picture url <url> [width]".to_string());
	}
	if width == 0 || width > MAX_PICTURE_SIDE {
		return Err(format!("The width must be 1 to {MAX_PICTURE_SIDE} maps"));
	}
	Ok((url.to_string(), width))
}

/// Move a dot on the live map. `MapData::edit` sends only the area that changed.
fn draw_live(ctx: &mut GameContext, id: MapId, tick: u64) {
	let Some(map) = ctx.maps.get_mut(id) else { return };
	let t = tick as f64 / 10.0;
	let (x, z) = ((64.0 + 48.0 * t.cos()) as usize, (64.0 + 48.0 * (t * 2.0).sin()) as usize);
	let dot = MapColor::new(MapColor::nearest([255, 200, 0]).base(), MapShade::High).unwrap_or(MapColor::NONE);
	let background = MapColor::nearest([20, 20, 30]);
	map.edit(|canvas| {
		// Clear the trail of the dot every 2 seconds.
		if tick.is_multiple_of(40) {
			canvas.fill(background);
		}
		canvas.fill_rect(x.saturating_sub(2), z.saturating_sub(2), 5, 5, dot);
	});
}

/// A sunset over the sea as RGBA bytes.
fn sunset(width: usize, height: usize) -> Vec<u8> {
	let mut rgba = Vec::with_capacity(width * height * 4);
	let horizon = height * 3 / 5;
	let (sun_x, sun_y, sun_r) = (width as f64 / 2.0, horizon as f64, width as f64 / 6.0);
	for y in 0..height {
		for x in 0..width {
			let (fx, fy) = (x as f64, y as f64);
			let sky = fy / horizon as f64;
			let mut color = if y < horizon {
				[(40.0 + 215.0 * sky) as u8, (20.0 + 120.0 * sky) as u8, (90.0 - 40.0 * sky) as u8]
			} else {
				let depth = (fy - horizon as f64) / (height - horizon) as f64;
				[(30.0 - 20.0 * depth) as u8, (60.0 - 30.0 * depth) as u8, (120.0 - 40.0 * depth) as u8]
			};
			let sun = ((fx - sun_x).powi(2) + (fy - sun_y).powi(2)).sqrt();
			if sun < sun_r && y < horizon {
				color = [255, 210, 80];
			} else if y >= horizon && (fx - sun_x).abs() < sun_r * (1.0 - (fy - sun_y) / (height as f64 - sun_y)) && (y / 4) % 2 == 0 {
				// The light of the sun on the waves.
				color = [240, 150, 60];
			}
			rgba.extend_from_slice(&[color[0], color[1], color[2], 255]);
		}
	}
	rgba
}
