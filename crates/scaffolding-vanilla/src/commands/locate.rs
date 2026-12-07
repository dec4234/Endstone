use crate::VanillaLevel;
use crate::worldgen::structure::data::{STRUCTURE_TAGS, STRUCTURES};
use sandstone::protocol::game::info::registry::vanilla_registries::VANILLA_TAGS;
use sandstone::protocol::game::world::anvil::vanilla_biomes;
use sandstone::protocol_types::datatypes::internal_types::Identifier;
use scaffolding_core::GameContext;
use scaffolding_core::command::{ArgumentType, CommandContext, CommandNode, CommandResult, CommandSender, argument, literal};
use scaffolding_core::text::{ClickEvent, TextColor, TextComponent};

mod poi;

struct Hit {
	name: String,
	position: [i32; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
	Structure,
	Biome,
	Poi,
}

impl Kind {
	fn subcommand(self) -> &'static str {
		match self {
			Self::Structure => "structure",
			Self::Biome => "biome",
			Self::Poi => "poi",
		}
	}

	fn registry(self) -> &'static str {
		match self {
			Self::Structure => "worldgen/structure",
			Self::Biome => "worldgen/biome",
			Self::Poi => "point_of_interest_type",
		}
	}

	fn entries(self) -> Vec<&'static str> {
		match self {
			Self::Structure => STRUCTURES.iter().map(|def| def.name).collect(),
			Self::Biome => vanilla_biomes().to_vec(),
			Self::Poi => poi::names().collect(),
		}
	}

	fn tags(self) -> &'static [(&'static str, &'static [i32])] {
		VANILLA_TAGS
			.iter()
			.find_map(|(id, tags)| (id.strip_prefix("minecraft:") == Some(self.registry())).then_some(*tags))
			.unwrap_or_default()
	}

	fn names(self, query: &str) -> Option<Vec<&'static str>> {
		if let Some(tag) = query.strip_prefix('#') {
			if self == Self::Structure {
				return STRUCTURE_TAGS.iter().find(|(id, _)| *id == tag).map(|(_, names)| names.to_vec());
			}
			let entries = self.entries();
			let (_, members) = self.tags().iter().find(|(id, _)| *id == tag)?;
			return members.iter().map(|&id| entries.get(id as usize).copied()).collect();
		}
		self.entries().into_iter().find(|&entry| entry == query).map(|entry| vec![entry])
	}

	fn suggestions(self, partial: &str) -> Vec<String> {
		let lowercase = partial.to_ascii_lowercase();
		let mut suggestions = Vec::new();
		if !partial.starts_with('#') {
			suggestions.extend(self.entries().into_iter().filter(|id| *id != partial && matches_resource(id, &lowercase)).map(str::to_owned));
		}
		if partial.is_empty() || partial.starts_with('#') {
			let tags: Vec<_> = match self {
				Self::Structure => STRUCTURE_TAGS.iter().map(|&(id, _)| id).collect(),
				_ => self.tags().iter().map(|&(id, _)| id).collect(),
			};
			let path = partial.strip_prefix('#').unwrap_or(partial);
			let lowercase_path = lowercase.strip_prefix('#').unwrap_or(&lowercase);
			suggestions.extend(tags.into_iter().filter(|id| *id != path && matches_resource(id, lowercase_path)).map(|id| format!("#{id}")));
		}
		suggestions
	}

	fn invalid(self, query: &str) -> TextComponent {
		if self == Self::Structure {
			TextComponent::translatable_with("commands.locate.structure.invalid", [query.into()])
		} else if let Some(tag) = query.strip_prefix('#') {
			TextComponent::translatable_with("argument.resource_tag.not_found", [tag.into(), format!("minecraft:{}", self.registry()).into()])
		} else {
			TextComponent::translatable_with("argument.resource.not_found", [query.into(), format!("minecraft:{}", self.registry()).into()])
		}
	}
}

/// Vanilla matches at the start of a resource name or after a dot, underscore or slash.
fn matches_resource(id: &str, partial: &str) -> bool {
	let matches = |text: &str| text.starts_with(partial) || text.match_indices(['.', '_', '/']).any(|(i, separator)| text[i + separator.len()..].starts_with(partial));
	if partial.contains(':') {
		matches(id)
	} else {
		id.split_once(':').is_some_and(|(namespace, path)| matches(namespace) || matches(path))
	}
}

/// Build `/locate` with its structure, biome and point-of-interest subcommands.
/// Apply the root permission before registration on an operator-only server.
pub fn locate_command() -> CommandNode {
	let mut command = literal("locate");
	for kind in [Kind::Structure, Kind::Biome, Kind::Poi] {
		let Ok(registry) = Identifier::minecraft(kind.registry()) else {
			log::error!("Invalid locate command registry ID {}", kind.registry());
			continue;
		};
		let ty = if kind == Kind::Structure {
			ArgumentType::ResourceOrTagKey(registry)
		} else {
			ArgumentType::ResourceOrTag(registry)
		};
		let name = kind.subcommand();
		command = command.then(
			literal(name).then(
				argument(name, ty)
					.suggests(move |_, _, partial| kind.suggestions(partial))
					.executes(move |ctx, cmd| locate(ctx, cmd, kind)),
			),
		);
	}
	command
}

fn locate(ctx: &mut GameContext, cmd: &CommandContext, kind: Kind) -> CommandResult {
	let category = kind.subcommand();
	let query = cmd.args.string(category).ok_or("Missing locate argument")?;
	let names = kind.names(query).ok_or_else(|| kind.invalid(query))?;
	let (instance_id, origin) = match cmd.sender {
		CommandSender::Player(id) => {
			let player = ctx.players.get(id).ok_or("The player is not online")?;
			let pos = player.position;
			if !pos.is_finite() {
				return Err("The command position is outside the world".into());
			}
			(player.instance(), [pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32])
		}
		CommandSender::Console | CommandSender::Remote(_) => {
			let id = VanillaLevel::get(ctx)
				.and_then(VanillaLevel::default_instance)
				.or_else(|| ctx.instances.iter().next().map(|(id, _)| id))
				.ok_or("There is no world to search")?;
			let spawn = ctx.instances.get(id).ok_or("The world is unavailable")?.spawn;
			(id, [spawn.x, spawn.y, spawn.z])
		}
	};
	if ![origin[0], origin[2]].iter().all(|value| (-30_000_000..=30_000_000).contains(value)) {
		return Err("The command position is outside the world".into());
	}
	let instance = ctx.instances.get(instance_id).ok_or("The world is unavailable")?;
	let runtime = tokio::runtime::Handle::try_current().map_err(|_| "The locate search worker is unavailable")?;
	let search = match kind {
		Kind::Structure => {
			let generator = instance.generator();
			let loader = instance.loader();
			runtime.spawn_blocking(move || {
				Ok(generator.locate_structure(&names, origin, loader.as_deref())?.map(|hit| Hit {
					name: hit.name,
					position: hit.position,
				}))
			})
		}
		Kind::Biome => {
			let generator = instance.generator();
			runtime.spawn_blocking(move || {
				Ok(generator.locate_biome(&names, origin).map(|(name, position)| Hit {
					name: name.to_owned(),
					position,
				}))
			})
		}
		Kind::Poi => runtime.spawn_blocking(poi::search(instance, names, origin)),
	};
	let sender = cmd.sender;
	let query = query.to_owned();
	ctx.scheduler.spawn_async_then(search, move |ctx, result| {
		let message = match result.map_err(anyhow::Error::from).and_then(|result| result) {
			Ok(Some(hit)) => locate_result(sender, &query, origin, kind, hit),
			Ok(None) => TextComponent::translatable_with(format!("commands.locate.{category}.not_found"), [query.into()]).color(TextColor::Red),
			Err(error) => {
				log::warn!("Locate {category} {query} failed: {error:#}");
				TextComponent::new(format!("The {category} search failed")).color(TextColor::Red)
			}
		};
		ctx.send_to(sender, message);
	});
	Ok(())
}

fn locate_result(sender: CommandSender, query: &str, origin: [i32; 3], kind: Kind, hit: Hit) -> TextComponent {
	let name = if query.starts_with('#') {
		format!("{query} ({})", hit.name)
	} else {
		hit.name
	};
	let [x, y, z] = hit.position;
	let horizontal = (f64::from(x) - f64::from(origin[0])).hypot(f64::from(z) - f64::from(origin[2]));
	let distance = if kind == Kind::Biome {
		horizontal.hypot(f64::from(y) - f64::from(origin[1]))
	} else {
		horizontal
	};
	let distance = distance.floor() as i32;
	let displayed_y = if kind == Kind::Biome {
		y.to_string()
	} else {
		"~".to_owned()
	};
	let teleport_y = if kind == Kind::Structure {
		"~".to_owned()
	} else {
		y.to_string()
	};
	if sender.player().is_none() {
		return TextComponent::new(format!("The nearest {name} is at [{x}, {displayed_y}, {z}] ({distance} blocks away)"));
	}
	let coordinates = TextComponent::translatable_with("chat.coordinates", [x.to_string().into(), displayed_y.into(), z.to_string().into()])
		.color(TextColor::Green)
		.click(ClickEvent::run_command(format!("/tp {x} {teleport_y} {z}")))
		.hover("Click to teleport");
	TextComponent::translatable_with(format!("commands.locate.{}.success", kind.subcommand()), [name.into(), coordinates, distance.to_string().into()])
}

#[cfg(test)]
mod tests {
	use super::*;
	use sandstone::protocol::packets::Packet;
	use sandstone::protocol_types::datatypes::chat::ComponentType;
	use scaffolding_core::instance::block::{default_state, with_property};
	use scaffolding_core::instance::dimension::DimensionType;
	use scaffolding_core::instance::generator::{ChunkGenerator, LocatedStructure};
	use scaffolding_core::player::Vec3;
	use scaffolding_core::player::gamemode::GameMode;
	use scaffolding_core::testing::TestClient;
	use scaffolding_core::{BlockPos, Chunk, ChunkLoader, ChunkPos, Instance, testing};
	use std::time::Duration;

	struct TestGenerator;

	impl ChunkGenerator for TestGenerator {
		fn generate(&self, _: ChunkPos, _: &mut Chunk) {}

		fn surface_y(&self, _: i32, _: i32) -> i32 {
			64
		}

		fn locate_structure(&self, names: &[&str], origin: [i32; 3], _: Option<&dyn ChunkLoader>) -> anyhow::Result<Option<LocatedStructure>> {
			assert_eq!(origin, [-1, 64, 0]);
			let name = if names == ["minecraft:stronghold"] {
				"minecraft:stronghold"
			} else {
				assert!(names.contains(&"minecraft:village_plains"));
				"minecraft:village_plains"
			};
			Ok(Some(LocatedStructure {
				name: name.to_owned(),
				position: [-16, 0, 32],
			}))
		}

		fn locate_biome(&self, names: &[&str], _: [i32; 3]) -> Option<(&'static str, [i32; 3])> {
			names.contains(&"minecraft:cherry_grove").then_some(("minecraft:cherry_grove", [64, 122, 32]))
		}
	}

	#[tokio::test]
	async fn locate_registration_and_click_teleport() {
		let mut ctx = testing::context();
		super::super::register(&mut ctx.commands);
		let instance = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, TestGenerator));
		let (player, mut client) = testing::add_player(&mut ctx, "Alex", instance, Vec3::new(-0.5, 64.0, 0.5), GameMode::Creative);
		let sender = CommandSender::Player(player);
		assert!(ctx.commands.suggest(&ctx, sender, "loc").matches.is_empty());
		ctx.set_permission_level(player, 2);
		for (partial, expected) in [
			("str", vec!["minecraft:stronghold"]),
			("minecraft:str", vec!["minecraft:stronghold"]),
			("city", vec!["minecraft:ancient_city", "minecraft:end_city"]),
			("#minecraft:vill", vec!["#minecraft:village"]),
			("#ender", vec!["#minecraft:eye_of_ender_located"]),
			("eye_of_ender_located", vec![]),
		] {
			let suggestions = ctx.commands.suggest(&ctx, sender, &format!("/locate structure {partial}"));
			assert_eq!(suggestions.texts(), expected, "{partial}");
		}
		client.packets();
		for (input, expected) in [
			("stronghold", "minecraft:stronghold"),
			("minecraft:stronghold", "minecraft:stronghold"),
			("#eye_of_ender_located", "#minecraft:eye_of_ender_located (minecraft:stronghold)"),
		] {
			ctx.execute_command(sender, &format!("/locate structure {input}"));
			let (name, _) = reply(&mut ctx, &mut client, "structure").await;
			assert_eq!(name, expected);
		}

		ctx.execute_command(sender, "/locate structure #village");
		let (name, command) = reply(&mut ctx, &mut client, "structure").await;
		assert_eq!(name, "#minecraft:village (minecraft:village_plains)");
		ctx.execute_command(sender, &command);
		testing::tick(&mut ctx);
		assert_eq!(ctx.players.get(player).unwrap().position, Vec3::new(-15.5, 64.0, 32.5));
	}

	#[tokio::test]
	async fn locate_biome_tags_and_poi_blocks() {
		let mut ctx = testing::context();
		ctx.commands.register(locate_command());
		let mut world = Instance::new(DimensionType::OVERWORLD, TestGenerator);
		world.load_chunk(ChunkPos::new(0, 0));
		let bed = default_state("red_bed").unwrap();
		world.set_block(BlockPos::new(2, 64, 0), with_property(bed, "part", "foot").unwrap());
		world.set_block(BlockPos::new(3, 65, 0), with_property(bed, "part", "head").unwrap());
		world.set_block(BlockPos::new(1, 80, 0), default_state("bell").unwrap());
		let instance = ctx.instances.add(world);
		let (player, mut client) = testing::add_player(&mut ctx, "Alex", instance, Vec3::new(0.5, 64.0, 0.5), GameMode::Creative);
		let sender = CommandSender::Player(player);
		client.packets();

		ctx.execute_command(sender, "/locate biome #is_overworld");
		let (name, command) = reply(&mut ctx, &mut client, "biome").await;
		assert_eq!(name, "#minecraft:is_overworld (minecraft:cherry_grove)");
		assert_eq!(command, "/tp 64 122 32");

		ctx.execute_command(sender, "/locate poi #village");
		let (name, command) = reply(&mut ctx, &mut client, "poi").await;
		assert_eq!(name, "#minecraft:village (minecraft:home)");
		assert_eq!(command, "/tp 3 65 0");
	}

	async fn reply(ctx: &mut GameContext, client: &mut TestClient, category: &str) -> (String, String) {
		let reply = tokio::time::timeout(Duration::from_secs(5), async {
			loop {
				testing::tick(ctx);
				if let Some(reply) = client.packets().into_iter().find_map(|packet| match packet {
					Packet::SystemChatMessage(reply) => Some(reply.content),
					_ => None,
				}) {
					break reply;
				}
				tokio::time::sleep(Duration::from_millis(5)).await;
			}
		})
		.await
		.unwrap();
		let ComponentType::Translatable(content) = reply.content else { panic!("{reply:?}") };
		assert_eq!(content.translate, format!("commands.locate.{category}.success"));
		let parts = content.with.unwrap();
		let Some(ClickEvent::RunCommand {
			command,
		}) = parts[1].click_event.as_deref()
		else {
			panic!("Missing teleport click event")
		};
		(parts[0].to_plain(), command.clone())
	}
}
