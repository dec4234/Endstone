use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::inventory::slot;
use scaffolding_core::item::ItemPredicate;
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::testing::{self, TestClient};
use scaffolding_core::{CommandSender, GameContext, Instance, ItemStack, PlayerId, Vec3};

fn setup(names: &[&str]) -> (GameContext, Vec<(PlayerId, TestClient)>) {
	let mut ctx = testing::context();
	super::register(&mut ctx.commands);
	let stone = scaffolding_core::instance::block::default_state("minecraft:stone").unwrap();
	let generator = FlatGenerator::new(&DimensionType::OVERWORLD, &[FlatLayer::new(stone, 4)], "minecraft:plains");
	let instance = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, generator));
	let players = names
		.iter()
		.map(|name| testing::add_player(&mut ctx, name, instance, Vec3::new(0.5, -60.0, 0.5), GameMode::Survival))
		.collect();
	(ctx, players)
}

fn count(ctx: &GameContext, player: PlayerId, name: &str) -> i32 {
	let item = ItemStack::of(name).unwrap().item();
	let inventory = ctx.players.get(player).unwrap().inventory();
	inventory.count_items(|s| s.item() == item) + inventory.cursor().filter(|s| s.item() == item).map_or(0, |s| s.count())
}

fn dropped(ctx: &GameContext) -> Vec<(i32, i32)> {
	ctx.entities.iter().filter_map(|(_, e)| e.dropped_item()).map(|d| (d.stack().item(), d.stack().count())).collect()
}

#[test]
fn give_splits_stacks_and_checks_the_limit() {
	let (mut ctx, players) = setup(&["Alex"]);
	let alex = players[0].0;
	assert_eq!(ctx.execute_remote_command("give Alex minecraft:diamond 70"), ["Gave 70 [diamond] to Alex"]);
	assert_eq!(count(&ctx, alex, "diamond"), 70);
	let inventory = ctx.players.get(alex).unwrap().inventory();
	assert_eq!(inventory.get(slot::hotbar(0)).map(ItemStack::count), Some(64));
	assert_eq!(inventory.get(slot::hotbar(1)).map(ItemStack::count), Some(6));

	// One item with no count, and a stack size of 1 for tools.
	ctx.execute_remote_command("give Alex diamond_sword");
	assert_eq!(count(&ctx, alex, "diamond_sword"), 1);
	assert_eq!(ctx.execute_remote_command("give Alex diamond_sword 101"), ["Can't give more than 100 of diamond_sword"]);
	assert_eq!(ctx.execute_remote_command("give Alex ender_pearl 1601"), ["Can't give more than 1600 of ender_pearl"]);
	assert_eq!(count(&ctx, alex, "diamond_sword"), 1);
	assert_eq!(count(&ctx, alex, "ender_pearl"), 0);
}

#[test]
fn give_drops_what_does_not_fit() {
	let (mut ctx, players) = setup(&["Alex"]);
	let alex = players[0].0;
	let inventory = ctx.players.get_mut(alex).unwrap().inventory_mut();
	for i in slot::MAIN.chain(slot::HOTBAR) {
		inventory.set(i, ItemStack::of("stone").unwrap().with_count(64));
	}
	inventory.set(slot::hotbar(0), ItemStack::of("diamond").unwrap().with_count(60));
	ctx.execute_remote_command("give Alex diamond 10");
	assert_eq!(count(&ctx, alex, "diamond"), 64);
	let diamond = ItemStack::of("diamond").unwrap().item();
	assert_eq!(dropped(&ctx), [(diamond, 6)]);
	let item = ctx.entities.iter().find_map(|(_, e)| e.dropped_item()).unwrap();
	assert_eq!(item.thrower(), Some(alex));
}

#[test]
fn give_to_many_players_and_errors() {
	let (mut ctx, players) = setup(&["Alex", "Bob"]);
	assert_eq!(ctx.execute_remote_command("give @a minecraft:apple 3"), ["Gave 3 [apple] to 2 players"]);
	for (player, _) in &players {
		assert_eq!(count(&ctx, *player, "apple"), 3);
	}
	assert_eq!(ctx.execute_remote_command("give Nobody apple")[0], "No player was found");
	assert_eq!(ctx.execute_remote_command("give Alex not_an_item")[0], "Unknown item 'not_an_item'");
	assert_eq!(ctx.execute_remote_command("give Alex air")[0], "Unknown item 'air'");
	assert_eq!(ctx.execute_remote_command("give Alex diamond[max_stack_size=1]")[0], "Item components are not supported yet");
	assert!(ctx.execute_remote_command("give Alex apple 0")[0].contains("must not be less than 1"));
	assert!(ctx.execute_remote_command("give @e[type=zombie] apple")[0].starts_with("Only players may be affected"));
	assert_eq!(count(&ctx, players[0].0, "apple"), 3);
}

#[test]
fn clear_counts_removes_and_reports() {
	let (mut ctx, players) = setup(&["Alex", "Bob"]);
	let (alex, bob) = (players[0].0, players[1].0);
	ctx.execute_remote_command("give @a diamond 10");
	ctx.execute_remote_command("give Alex stone 5");
	ctx.players.get_mut(alex).unwrap().inventory_mut().set(slot::HEAD, ItemStack::of("diamond_helmet"));
	ctx.players.get_mut(alex).unwrap().inventory_mut().set_cursor(ItemStack::of("diamond").unwrap().with_count(4));

	assert_eq!(ctx.execute_remote_command("clear Alex diamond 0"), ["Found 14 matching item(s) on player Alex"]);
	assert_eq!(count(&ctx, alex, "diamond"), 14);
	assert_eq!(ctx.execute_remote_command("clear Alex minecraft:diamond 12"), ["Removed 12 item(s) from player Alex"]);
	assert_eq!(count(&ctx, alex, "diamond"), 2);
	assert_eq!(ctx.execute_remote_command("clear @a diamond"), ["Removed 12 item(s) from 2 players"]);
	assert_eq!((count(&ctx, alex, "diamond"), count(&ctx, bob, "diamond")), (0, 0));
	assert_eq!(ctx.execute_remote_command("clear Alex diamond"), ["No items were found on player Alex"]);
	assert_eq!(ctx.execute_remote_command("clear Alex * 0"), ["Found 6 matching item(s) on player Alex"]);
	assert_eq!(ctx.execute_remote_command("clear Alex"), ["Removed 6 item(s) from player Alex"]);
	assert_eq!(ctx.players.get(alex).unwrap().inventory().iter().count(), 0);
	assert_eq!(ctx.execute_remote_command("clear Alex #minecraft:logs")[0], "Item tags are not supported yet");
}

#[test]
fn clear_with_no_target_clears_the_sender() {
	let (mut ctx, players) = setup(&["Alex"]);
	let alex = players[0].0;
	ctx.set_permission_level(alex, 2);
	ctx.execute_remote_command("give Alex diamond 3");
	ctx.execute_command(CommandSender::Player(alex), "clear");
	assert_eq!(count(&ctx, alex, "diamond"), 0);
	// The console has no inventory.
	assert_eq!(ctx.execute_remote_command("clear"), ["Only a player can use this command"]);
}

#[test]
fn clear_items_limits_and_uses_the_cursor() {
	let mut inventory = scaffolding_core::PlayerInventory::new();
	inventory.set(slot::hotbar(0), ItemStack::of("apple").unwrap().with_count(2));
	inventory.set_cursor(ItemStack::of("apple").unwrap().with_count(5));
	let apple = ItemPredicate::Item(ItemStack::of("apple").unwrap().item());
	assert_eq!(super::clear_items(&mut inventory, apple, Some(4)), 4);
	assert_eq!(inventory.cursor().map(ItemStack::count), Some(3));
	assert_eq!(super::clear_items(&mut inventory, ItemPredicate::Any, None), 3);
	assert!(inventory.cursor().is_none());
}

/// A context with `VanillaCommandsPlugin` and its list files in a new temporary folder.
fn setup_with_lists(test: &str, names: &[&str]) -> (GameContext, Vec<(PlayerId, TestClient)>, std::path::PathBuf) {
	use scaffolding_core::Plugin;
	let dir = std::env::temp_dir().join(format!("scaffolding-vanilla-{test}-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let mut ctx = testing::context();
	super::VanillaCommandsPlugin::new().data_dir(&dir).on_enable(&mut ctx);
	let generator = FlatGenerator::new(&DimensionType::OVERWORLD, &[], "minecraft:plains");
	let instance = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, generator));
	let players = names
		.iter()
		.map(|name| testing::add_player(&mut ctx, name, instance, Vec3::new(0.5, -60.0, 0.5), GameMode::Survival))
		.collect();
	(ctx, players, dir)
}

#[test]
fn gamemode_uses_vanilla_targets_and_messages() {
	let (mut ctx, players) = setup(&["Alex", "Bob"]);
	let (alex, bob) = (players[0].0, players[1].0);
	ctx.set_permission_level(alex, 2);
	ctx.execute_command(CommandSender::Player(alex), "gamemode creative");
	assert_eq!(ctx.players.get(alex).unwrap().game_mode, GameMode::Creative);
	assert_eq!(ctx.execute_remote_command("gamemode adventure Bob"), ["Set Bob's game mode to Adventure Mode"]);
	assert_eq!(
		ctx.execute_remote_command("gamemode spectator @a"),
		["Set Alex's game mode to Spectator Mode", "Set Bob's game mode to Spectator Mode"]
	);
	// A player who already has the game mode gets no message.
	assert!(ctx.execute_remote_command("gamemode spectator @a").is_empty());
	assert_eq!(ctx.players.get(bob).unwrap().game_mode, GameMode::Spectator);
	assert_eq!(ctx.execute_remote_command("gamemode creative"), ["Only a player can use this command"]);
}

#[test]
fn ban_pardon_and_banlist() {
	let (mut ctx, _players, dir) = setup_with_lists("bans", &["Alex"]);
	assert_eq!(ctx.execute_remote_command("ban Griefer Griefing"), ["Banned Griefer: Griefing"]);
	assert_eq!(ctx.execute_remote_command("ban griefer"), ["Nothing changed. The player is already banned"]);
	assert_eq!(ctx.execute_remote_command("ban Alex"), ["Banned Alex: Banned by an operator."]);
	assert!(dir.join("banned-players.json").exists());
	let lists = crate::lists::ServerLists::get(&ctx).unwrap().read();
	assert_eq!(lists.bans.len(), 2);
	assert!(lists.bans.iter().any(|b| b.name == "Alex" && b.uuid.is_some()));
	drop(lists);
	assert_eq!(ctx.execute_remote_command("banlist players")[0], "There are 2 ban(s):");
	assert_eq!(ctx.execute_remote_command("pardon Griefer"), ["Unbanned Griefer"]);
	assert_eq!(ctx.execute_remote_command("pardon Griefer"), ["Nothing changed. The player isn't banned"]);

	assert_eq!(ctx.execute_remote_command("ban-ip 10.0.0.1 Spam"), ["Banned IP 10.0.0.1: Spam"]);
	assert_eq!(ctx.execute_remote_command("ban-ip 10.0.0.1"), ["Nothing changed. That IP is already banned"]);
	assert_eq!(ctx.execute_remote_command("ban-ip nobody"), ["Invalid IP address or unknown player"]);
	assert_eq!(ctx.execute_remote_command("banlist ips"), ["There are 1 ban(s):", "10.0.0.1 was banned by Rcon: Spam"]);
	assert_eq!(ctx.execute_remote_command("pardon-ip 10.0.0.1"), ["Unbanned IP 10.0.0.1"]);
	assert_eq!(ctx.execute_remote_command("pardon-ip 10.0.0.1"), ["Nothing changed. That IP isn't banned"]);
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn op_deop_and_whitelist() {
	let (mut ctx, players, dir) = setup_with_lists("ops", &["Alex"]);
	let alex = players[0].0;
	assert_eq!(ctx.execute_remote_command("op Alex"), ["Made Alex a server operator"]);
	assert!(ctx.players.get(alex).unwrap().permission_level() >= 3);
	assert_eq!(ctx.execute_remote_command("op Alex"), ["Nothing changed. The player already is an operator"]);
	assert_eq!(ctx.execute_remote_command("deop Alex"), ["Made Alex no longer a server operator"]);
	assert_eq!(ctx.execute_remote_command("deop Alex"), ["Nothing changed. The player is not an operator"]);

	assert_eq!(ctx.execute_remote_command("whitelist on"), ["Whitelist is now turned on"]);
	assert_eq!(ctx.execute_remote_command("whitelist on"), ["Whitelist is already turned on"]);
	assert_eq!(ctx.execute_remote_command("whitelist list"), ["There are no whitelisted players"]);
	assert_eq!(ctx.execute_remote_command("whitelist add @a"), ["Added Alex to the whitelist"]);
	assert_eq!(ctx.execute_remote_command("whitelist add Friend"), ["Added Friend to the whitelist"]);
	assert_eq!(ctx.execute_remote_command("whitelist add friend"), ["Player is already whitelisted"]);
	assert_eq!(ctx.execute_remote_command("whitelist list"), ["There are 2 whitelisted player(s): Alex, Friend"]);
	assert_eq!(ctx.execute_remote_command("whitelist remove Friend"), ["Removed Friend from the whitelist"]);
	assert_eq!(ctx.execute_remote_command("whitelist remove Friend"), ["Player is not whitelisted"]);
	assert_eq!(ctx.execute_remote_command("whitelist reload"), ["Reloaded the whitelist"]);
	assert_eq!(ctx.execute_remote_command("whitelist list"), ["There are 1 whitelisted player(s): Alex"]);
	assert!(crate::lists::ServerLists::get(&ctx).unwrap().read().settings.whitelist_enabled);
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enforce_whitelist_kicks_unlisted_players() {
	let (mut ctx, mut players, dir) = setup_with_lists("enforce", &["Alex", "Bob", "Admin", "Carol"]);
	ctx.execute_remote_command("op Admin");
	ctx.execute_remote_command("whitelist add Alex");
	ctx.execute_remote_command("whitelist add Carol");

	// Without enforce_whitelist, the online players stay.
	ctx.execute_remote_command("whitelist on");
	assert!(players.iter_mut().all(|(_, client)| !client.is_disconnected()));
	ctx.execute_remote_command("whitelist off");

	crate::lists::ServerLists::get(&ctx).unwrap().write().settings.enforce_whitelist = true;
	ctx.execute_remote_command("whitelist on");
	let kicked: Vec<bool> = players.iter_mut().map(|(_, client)| client.is_disconnected()).collect();
	assert_eq!(kicked, [false, true, false, false], "only Bob is not on the whitelist and is not an operator");

	ctx.execute_remote_command("whitelist remove Carol");
	assert!(players[3].1.is_disconnected());
	assert!(!players[0].1.is_disconnected());
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn teleport_uses_java_coordinate_target_and_facing_forms() {
	let mut ctx = testing::context();
	super::register(&mut ctx.commands);
	let world = ctx.instances.add(Instance::new(DimensionType::OVERWORLD, scaffolding_core::instance::generator::VoidGenerator));
	let nether = ctx.instances.add(Instance::new(DimensionType::THE_NETHER, scaffolding_core::instance::generator::VoidGenerator));
	let spawn = Vec3::new(0.5, 64.0, 0.5);
	let (alex, _) = testing::add_player(&mut ctx, "Alex", world, spawn, GameMode::Creative);
	let (steve, _) = testing::add_player(&mut ctx, "Steve", nether, spawn, GameMode::Creative);
	let sender = CommandSender::Player(alex);
	ctx.execute_command(sender, "/tp 8 70 8");
	testing::tick(&mut ctx);
	assert_eq!(ctx.players.get(alex).unwrap().position, spawn);
	ctx.set_permission_level(alex, 2);
	let mob = scaffolding_core::Entity::new(scaffolding_core::EntityType::from_name("minecraft:pig").unwrap(), spawn);
	let mob = ctx.spawn_entity(world, mob).unwrap();

	ctx.execute_command(sender, "/tp ^ ^1 ^2");
	testing::tick(&mut ctx);
	let position = ctx.players.get(alex).unwrap().position;
	assert!((position.x - 0.5).abs() < 1e-6 && (position.y - 65.0).abs() < 1e-6 && (position.z - 2.5).abs() < 1e-6);

	ctx.execute_command(sender, "/tp @s 8 70 8 -45 20");
	testing::tick(&mut ctx);
	let player = ctx.players.get(alex).unwrap();
	assert_eq!(player.position, Vec3::new(8.5, 70.0, 8.5));
	assert_eq!((player.yaw, player.pitch), (-45.0, 20.0));

	ctx.execute_command(sender, "/tp @s ~ ~ ~ ~15 ~-5");
	testing::tick(&mut ctx);
	let player = ctx.players.get(alex).unwrap();
	assert_eq!((player.yaw, player.pitch), (-30.0, 15.0));

	ctx.execute_command(sender, "/teleport Alex Steve");
	testing::tick(&mut ctx);
	assert_eq!(ctx.players.get(alex).unwrap().instance(), nether);

	ctx.execute_command(CommandSender::Console, "/tp @a 0 80 0 facing 10 80 0");
	testing::tick(&mut ctx);
	for id in [alex, steve] {
		let player = ctx.players.get(id).unwrap();
		assert_eq!(player.instance(), world);
		assert_eq!(player.position, Vec3::new(0.5, 80.0, 0.5));
		assert_eq!((player.yaw, player.pitch), (-90.0, 0.0));
	}

	ctx.execute_command(sender, "/tp @s 0 80 1 facing entity Steve eyes");
	testing::tick(&mut ctx);
	let player = ctx.players.get(alex).unwrap();
	assert_eq!(player.position, Vec3::new(0.5, 80.0, 1.5));
	assert!(player.pitch < 0.0);

	ctx.execute_command(sender, "/tp @e[type=minecraft:pig] Steve");
	testing::tick(&mut ctx);
	let entity = ctx.entities.get(mob).unwrap();
	assert_eq!(entity.position().x, 0.5);
	assert_eq!(entity.position().z, 0.5);
	assert!(entity.position().y > 79.0);

	ctx.execute_command(sender, "/tp @s 9 90 9 NaN 0");
	testing::tick(&mut ctx);
	assert_eq!(ctx.players.get(alex).unwrap().position, Vec3::new(0.5, 80.0, 1.5));
}

#[test]
fn time_set_add_and_query() {
	let (mut ctx, players) = setup(&["Alex"]);
	let instance = ctx.players.get(players[0].0).unwrap().instance();
	let time = |ctx: &GameContext| ctx.instances.get(instance).unwrap().time().time();

	assert_eq!(ctx.execute_remote_command("time set night"), ["Set the time to 13000"]);
	assert_eq!(time(&ctx), 13000);
	assert_eq!(ctx.execute_remote_command("time set 1d"), ["Set the time to 24000"]);
	assert_eq!(ctx.execute_remote_command("time query day"), ["The time is 1"]);
	assert_eq!(ctx.execute_remote_command("time add 0.5s"), ["Set the time to 10"]);
	assert_eq!(time(&ctx), 24010);
	assert_eq!(ctx.execute_remote_command("time query daytime"), ["The time is 10"]);
	assert_eq!(ctx.execute_remote_command("time set 6000t"), ["Set the time to 6000"]);
	assert_eq!(ctx.execute_remote_command("time query gametime"), ["The time is 0"]);

	assert_eq!(ctx.execute_remote_command("time set 5x")[0], "Invalid unit");
	assert!(ctx.execute_remote_command("time set -1")[0].contains("must not be less than 0"));
	assert_eq!(time(&ctx), 6000);
}

#[test]
fn time_needs_level_2() {
	let (mut ctx, players) = setup(&["Alex"]);
	let alex = players[0].0;
	ctx.execute_command(CommandSender::Player(alex), "time set night");
	let instance = ctx.players.get(alex).unwrap().instance();
	assert_eq!(ctx.instances.get(instance).unwrap().time().time_of_day(), scaffolding_core::instance::time::NOON);
}
