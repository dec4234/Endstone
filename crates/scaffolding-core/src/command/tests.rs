use super::*;
use crate::config::ServerConfig;
use crate::event::{Cancellable, PlayerChat, Priority};
use crate::game::join;
use crate::instance::Instance;
use crate::instance::dimension::DimensionType;
use crate::instance::generator::{FlatGenerator, FlatLayer};
use crate::network::login::GameProfile;
use crate::network::{ConnectionHandle, ConnectionId, Outbound};
use crate::player::PlayerSpawn;
use crate::player::gamemode::GameMode;
use sandstone::game::command::{CommandGraph, CommandNodeKind};
use sandstone::protocol::game::world::block_states::STONE;
use sandstone::protocol::packets::{ChatCommandPacket, CommandSuggestionsRequestPacket};
use sandstone::protocol_types::datatypes::command::Parser;
use std::sync::Mutex;
use tokio::sync::mpsc;

type Rx = mpsc::UnboundedReceiver<Outbound>;

fn context() -> GameContext {
	let mut ctx = GameContext::new(ServerConfig {
		view_distance: 1,
		max_players: 10,
		..Default::default()
	});
	ctx.instances.add(Instance::new(
		DimensionType::OVERWORLD,
		FlatGenerator::new(&DimensionType::OVERWORLD, &[FlatLayer::new(STONE, 4)], "minecraft:plains"),
	));
	ctx
}

/// Add a player and drop its join packets.
fn join(ctx: &mut GameContext, name: &str, permission_level: u8) -> (PlayerId, Rx) {
	let connection = ConnectionId(ctx.players.len() as u64);
	let (tx, mut rx) = mpsc::unbounded_channel();
	let profile = GameProfile {
		name: name.into(),
		uuid: uuid::Uuid::from_u128(connection.0 as u128 + 1),
		properties: vec![],
	};
	let spawn = PlayerSpawn {
		instance: ctx.instances.iter().next().unwrap().0,
		position: Vec3::new(0.5, -60.0, 0.5),
		yaw: 0.0,
		pitch: 0.0,
		game_mode: GameMode::Creative,
		previous_game_mode: None,
		permission_level,
		last_death: None,
	};
	let id = join::place_new_player(ctx, ConnectionHandle::new(connection, tx), profile, spawn).unwrap();
	packets(&mut rx);
	(id, rx)
}

fn packets(rx: &mut Rx) -> Vec<Packet> {
	std::iter::from_fn(|| rx.try_recv().ok()).filter_map(Outbound::into_packet).collect()
}

/// The plain text of the chat messages in the packets.
fn messages(rx: &mut Rx) -> Vec<String> {
	packets(rx)
		.into_iter()
		.filter_map(|p| match p {
			Packet::SystemChatMessage(m) => Some(plain(&m.content)),
			_ => None,
		})
		.collect()
}

fn plain(c: &sandstone::protocol_types::datatypes::chat::TextComponent) -> String {
	use sandstone::protocol_types::datatypes::chat::ComponentType;
	let mut out = match &c.content {
		ComponentType::Text {
			text,
		} => text.clone(),
		// A sandstone error has the English text as fallback. Chat has no fallback.
		ComponentType::Translatable(t) => match &t.fallback {
			Some(fallback) => fallback.clone(),
			None => {
				let args: Vec<String> = t.with.iter().flatten().map(plain).collect();
				format!("{}{args:?}", t.translate)
			}
		},
		_ => String::new(),
	};
	for child in c.extra.iter().flatten() {
		out.push_str(&plain(child));
	}
	out
}

/// A command `/go <target> [count]` that records its arguments.
fn register_go(ctx: &mut GameContext) -> Arc<Mutex<Vec<String>>> {
	let calls = Arc::new(Mutex::new(Vec::new()));
	let record = |calls: Arc<Mutex<Vec<String>>>| {
		move |_: &mut GameContext, cmd: &CommandContext| {
			calls.lock().unwrap().push(format!("{}:{:?}", cmd.args.string("target").unwrap(), cmd.args.integer("count")));
			Ok(())
		}
	};
	ctx.commands.register(
		literal("go").then(
			argument("target", ArgumentType::enumeration(["arena", "lobby"]))
				.executes(record(calls.clone()))
				.then(argument("count", ArgumentType::integer_range(1, 5)).executes(record(calls.clone()))),
		),
	);
	calls
}

#[test]
fn literal_and_arguments_run_the_handler() {
	let mut ctx = context();
	let calls = register_go(&mut ctx);
	ctx.execute_command(CommandSender::Console, "/go arena");
	ctx.execute_command(CommandSender::Console, "go LOBBY 3");
	assert_eq!(*calls.lock().unwrap(), ["arena:None", "lobby:Some(3)"]);
}

#[test]
fn parse_errors_have_the_position() {
	let mut ctx = context();
	register_go(&mut ctx);
	let parse = |ctx: &GameContext, input: &str| ctx.commands.parse(ctx, CommandSender::Console, input).map(|_| ()).unwrap_err();

	let e = parse(&ctx, "nothing");
	assert_eq!((e.position, e.kind), (0, CommandParseErrorKind::UnknownCommand));
	assert_eq!(parse(&ctx, "go").kind, CommandParseErrorKind::Incomplete);
	let e = parse(&ctx, "go arena 9");
	assert_eq!(e.position, 9);
	assert!(matches!(e.kind, CommandParseErrorKind::InvalidValue { ref name, .. } if name == "count"));
	assert_eq!(e.translation_key(), Some("argument.integer.big"));
	let e = parse(&ctx, "go moon");
	assert_eq!(e.translation_key(), Some("argument.enum.invalid"));
	// The command is known, so a word that no node matches is a wrong argument, not an unknown command.
	let e = parse(&ctx, "go arena 2 extra");
	assert_eq!((e.position, e.kind), (11, CommandParseErrorKind::UnknownArgument));
}

#[test]
fn error_is_shown_to_the_player() {
	let mut ctx = context();
	register_go(&mut ctx);
	let (player, mut rx) = join(&mut ctx, "Alex", 0);
	ctx.handle_packet(player, Packet::ChatCommand(ChatCommandPacket::new("go moon".into())));
	let shown = messages(&mut rx);
	assert_eq!(shown.len(), 2);
	// The vanilla text: the translated message, then the input up to the error.
	assert_eq!(shown[0], "Invalid value \"moon\"");
	assert_eq!(shown[1], "go moon<--[HERE]");
}

#[test]
fn extra_slash_must_be_part_of_the_registered_command_name() {
	let mut ctx = context();
	let calls = register_go(&mut ctx);
	let (player, mut rx) = join(&mut ctx, "Alex", 0);
	let sender = CommandSender::Player(player);

	ctx.handle_packet(player, Packet::ChatCommand(ChatCommandPacket::new("/go arena".into())));
	ctx.execute_command(sender, "//go arena");
	ctx.execute_command(CommandSender::Console, "//go arena");
	assert!(calls.lock().unwrap().is_empty());
	assert_eq!(messages(&mut rx).len(), 4);

	ctx.handle_packet(player, Packet::ChatCommand(ChatCommandPacket::new("go arena".into())));
	ctx.execute_command(sender, "/go arena");
	assert_eq!(*calls.lock().unwrap(), ["arena:None", "arena:None"]);

	ctx.commands.register(literal("/custom").executes(|ctx, cmd| {
		cmd.reply(ctx, "custom ran");
		Ok(())
	}));
	ctx.handle_packet(player, Packet::ChatCommand(ChatCommandPacket::new("/custom".into())));
	assert_eq!(messages(&mut rx), ["custom ran"]);
}

#[test]
fn handler_error_is_shown_to_the_sender() {
	let mut ctx = context();
	ctx.commands.register(literal("fail").executes(|_, _| Err("No way".into())));
	let (player, mut rx) = join(&mut ctx, "Alex", 0);
	ctx.execute_command(CommandSender::Player(player), "fail");
	assert_eq!(messages(&mut rx), ["No way"]);
}

#[test]
fn typed_arguments() {
	let mut ctx = context();
	let (alex, _rx) = join(&mut ctx, "Alex", 0);
	let seen = Arc::new(Mutex::new(None));
	let s = seen.clone();
	ctx.commands.register(literal("t").then(
		argument("who", ArgumentType::Player).then(
			argument("pos", ArgumentType::Position).then(
				argument("flag", ArgumentType::Bool).then(argument("f", ArgumentType::float()).then(argument("text", ArgumentType::Quoted).executes(move |_, cmd| {
					*s.lock().unwrap() = Some(cmd.args.clone());
					Ok(())
				}))),
			),
		),
	));

	ctx.execute_command(CommandSender::Player(alex), "t alex ~1 ~ 10 true -2.5 \"two words\"");
	let args = seen.lock().unwrap().take().expect("the command ran");
	assert_eq!(args.player("who"), Some(alex));
	assert_eq!(args.position("pos"), Some(Vec3::new(1.5, -60.0, 10.5)));
	assert_eq!(args.bool("flag"), Some(true));
	assert_eq!(args.float("f"), Some(-2.5));
	assert_eq!(args.string("text"), Some("two words"));

	// The console has no position, and "nobody" is not online.
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "t alex ~ ~ ~ true 1 x").is_err());
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "t nobody 1 2 3 true 1 x").is_err());
	assert!(ctx.commands.parse(&ctx, CommandSender::Player(alex), "t @s 1 2 3 false 1 x").is_ok());
}

/// Sandstone reads `^` coordinates and selectors, so the Scaffolding types get them too.
#[test]
fn local_coordinates_and_player_rules() {
	let mut ctx = context();
	let (alex, _rx) = join(&mut ctx, "Alex", 0);
	let seen = Arc::new(Mutex::new(None));
	let s = seen.clone();
	ctx.commands.register(
		literal("at").then(argument("who", ArgumentType::Player).then(argument("pos", ArgumentType::Position).executes(move |_, cmd| {
			*s.lock().unwrap() = Some(cmd.args.clone());
			Ok(())
		}))),
	);

	// Alex is at (0.5, -60, 0.5) with yaw 0, so forwards is +z.
	ctx.execute_command(CommandSender::Player(alex), "at @s ^ ^1 ^2");
	let args = seen.lock().unwrap().take().expect("the command ran");
	assert_eq!(args.player("who"), Some(alex));
	let pos = args.position("pos").unwrap();
	assert!((pos.x - 0.5).abs() < 1e-6 && (pos.y + 59.0).abs() < 1e-6 && (pos.z - 2.5).abs() < 1e-6, "{pos:?}");

	// The console has no view direction.
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "at Alex ^ ^ ^").is_err());
	// Only @s is supported.
	assert!(ctx.commands.parse(&ctx, CommandSender::Player(alex), "at @p 1 2 3").is_err());
	// As in vanilla, a UUID can be an entity, so a players-only argument rejects it.
	let uuid = ctx.players.get(alex).unwrap().uuid;
	let e = ctx.commands.parse(&ctx, CommandSender::Player(alex), &format!("at {uuid} 1 2 3")).map(|_| ()).unwrap_err();
	assert_eq!(e.translation_key(), Some("argument.player.entities"));
}

#[test]
fn permission_hides_and_blocks_commands() {
	let mut ctx = context();
	let (user, mut rx) = join(&mut ctx, "User", 0);
	let (op, _op_rx) = join(&mut ctx, "Op", 4);

	let roots = |ctx: &GameContext, player| -> Vec<String> {
		let graph = <CommandGraph>::from_packet(&ctx.commands.packet_for(ctx, CommandSender::Player(player))).unwrap();
		graph.node(graph.root()).children.iter().filter_map(|c| graph.node(*c).name().map(str::to_string)).collect()
	};
	assert_eq!(roots(&ctx, user), ["list"]);
	let op_roots: Vec<&str> = ["list", "kick", "tps", "timings", "stop", "pregen"]
		.into_iter()
		.filter(|n| cfg!(feature = "timings") || *n != "timings")
		.collect();
	assert_eq!(roots(&ctx, op), op_roots);

	ctx.execute_command(CommandSender::Player(user), "stop");
	assert!(!ctx.stop_requested);
	// Vanilla shows the same error for a command that the player cannot use.
	assert_eq!(messages(&mut rx)[0], "Unknown or incomplete command. See below for error");

	// A new level sends the op level and the new commands.
	ctx.set_permission_level(user, 4);
	let sent = packets(&mut rx);
	assert!(sent.iter().any(|p| matches!(p, Packet::EntityEvent(_))));
	assert!(sent.iter().any(|p| matches!(p, Packet::CommandsGraph(g) if g.nodes.slice().len() > 3)));
	ctx.execute_command(CommandSender::Player(user), "stop");
	assert!(ctx.stop_requested);
}

#[test]
fn graph_marks_server_suggestions_and_executable_nodes() {
	let mut ctx = context();
	register_go(&mut ctx);
	let graph = <CommandGraph>::from_packet(&ctx.commands.packet_for(&ctx, CommandSender::Console)).unwrap();
	let target = graph.nodes().iter().find(|n| n.name() == Some("target")).unwrap();
	assert!(target.executable);
	assert!(matches!(&target.kind, CommandNodeKind::Argument { suggestions: Some(s), .. } if s.value() == "ask_server"));
	let count = graph.nodes().iter().find(|n| n.name() == Some("count")).unwrap();
	assert!(matches!(
		&count.kind,
		CommandNodeKind::Argument {
			suggestions: None,
			parser: Parser::BrigadierInteger {
				min: Some(1),
				max: Some(5)
			},
			..
		}
	));
	let go = graph.nodes().iter().find(|n| n.name() == Some("go")).unwrap();
	assert!(!go.executable);
	assert_eq!(<CommandGraph>::from_packet(&graph.to_packet()).unwrap(), graph);
}

#[test]
fn item_and_players_arguments() {
	let mut ctx = context();
	let seen = Arc::new(Mutex::new(None));
	let s = seen.clone();
	ctx.commands.register(literal("i").then(
		argument("who", ArgumentType::Players).then(argument("item", ArgumentType::Item).then(argument("filter", ArgumentType::ItemPredicate).executes(move |_, cmd| {
			*s.lock().unwrap() = Some(cmd.args.clone());
			Ok(())
		}))),
	));
	let graph = <CommandGraph>::from_packet(&ctx.commands.packet_for(&ctx, CommandSender::Console)).unwrap();
	let parser = |name| match &graph.nodes().iter().find(|n| n.name() == Some(name)).unwrap().kind {
		CommandNodeKind::Argument {
			parser,
			..
		} => parser.clone(),
		_ => panic!("{name} is not an argument"),
	};
	assert_eq!(parser("who"), Parser::MinecraftEntity(2));
	assert_eq!(parser("item"), Parser::MinecraftItemStack);
	assert_eq!(parser("filter"), Parser::MinecraftItemPredicate);

	let diamond = crate::item::item_id("diamond").unwrap();
	ctx.execute_command(CommandSender::Console, "i @a minecraft:diamond *");
	let args = seen.lock().unwrap().take().expect("the command ran");
	assert!(args.entity("who").is_some());
	assert_eq!(args.item("item"), Some(diamond));
	assert_eq!(args.item_predicate("filter"), Some(ItemPredicate::Any));
	ctx.execute_command(CommandSender::Console, "i Alex diamond diamond");
	let args = seen.lock().unwrap().take().expect("the command ran");
	assert_eq!(args.item_predicate("filter"), Some(ItemPredicate::Item(diamond)));
	for bad in ["i @a stone #logs", "i @a stone{} *", "i @a nothing *", "i @a air *", "i @e stone *"] {
		assert!(ctx.commands.parse(&ctx, CommandSender::Console, bad).is_err(), "{bad}");
	}
}

#[test]
fn suggestions() {
	let mut ctx = context();
	register_go(&mut ctx);
	ctx.commands
		.register(literal("msg").then(argument("to", ArgumentType::Player).then(argument("text", ArgumentType::Greedy).executes(|_, _| Ok(())))));
	ctx.commands
		.register(literal("pick").then(argument("color", ArgumentType::Word).suggests(|_, _, _| vec!["Red".into(), "Green".into()]).executes(|_, _| Ok(()))));
	let (alex, _rx) = join(&mut ctx, "Alex", 0);
	join(&mut ctx, "Bob", 0);
	let suggest = |text: &str| ctx.commands.suggest(&ctx, CommandSender::Player(alex), text);

	assert_eq!(suggest("/go ").texts(), ["arena", "lobby"]);
	let s = suggest("/go l");
	assert_eq!((s.start, s.length, s.texts()), (4, 1, vec!["lobby"]));
	assert_eq!(suggest("/msg ").texts(), ["Alex", "Bob"]);
	assert_eq!(suggest("/msg b").texts(), ["Bob"]);
	assert_eq!(suggest("/pick g").texts(), ["Green"]);
	assert_eq!(suggest("/l").texts(), ["list"]);
	// No suggestions for a level 0 player.
	assert!(suggest("/st").texts().is_empty());
	assert!(suggest("/go moon ").texts().is_empty());
}

#[test]
fn suggestion_request_gets_a_response() {
	let mut ctx = context();
	register_go(&mut ctx);
	let (alex, mut rx) = join(&mut ctx, "Alex", 0);
	ctx.handle_packet(alex, Packet::CommandSuggestionsRequest(CommandSuggestionsRequestPacket::new(VarInt(7), "/go a".into())));
	let sent = packets(&mut rx);
	let [Packet::CommandSuggestionsResponse(r)] = &sent[..] else {
		panic!("expected one response, got {sent:?}")
	};
	assert_eq!(r.id, VarInt(7));
	assert_eq!(r.matches.slice()[0].matc, "arena");
}

#[test]
fn register_merges_and_unregister_removes() {
	let mut ctx = context();
	ctx.commands.take_dirty();
	ctx.commands.register(literal("a").then(literal("x").executes(|_, _| Ok(()))));
	ctx.commands.register(literal("a").then(literal("y").executes(|_, _| Ok(()))));
	assert!(ctx.commands.take_dirty());
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "a x").is_ok());
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "a y").is_ok());
	assert!(ctx.commands.unregister("a"));
	assert!(!ctx.commands.unregister("a"));
	assert!(ctx.commands.parse(&ctx, CommandSender::Console, "a x").is_err());
}

#[test]
fn changed_tree_is_sent_at_the_end_of_the_tick() {
	let mut ctx = context();
	let (_, mut rx) = join(&mut ctx, "Alex", 0);
	ctx.commands.take_dirty();
	ctx.commands.register(literal("new").executes(|_, _| Ok(())));
	ctx.sync_commands();
	assert!(packets(&mut rx).iter().any(|p| matches!(p, Packet::CommandsGraph(_))));
	ctx.sync_commands();
	assert!(packets(&mut rx).is_empty());
}

#[test]
fn list_and_kick() {
	let mut ctx = context();
	let (bob, mut bob_rx) = join(&mut ctx, "bob", 0);
	let (alex, mut alex_rx) = join(&mut ctx, "Alex", 3);
	ctx.execute_command(CommandSender::Player(bob), "list");
	assert_eq!(messages(&mut bob_rx), ["There are 2 of a max of 10 players online: Alex, bob"]);
	// The console reply goes to the log, so check only that it does not panic.
	ctx.execute_command(CommandSender::Console, "list");

	ctx.execute_command(CommandSender::Player(alex), "kick bob Too loud");
	let sent: Vec<Outbound> = std::iter::from_fn(|| bob_rx.try_recv().ok()).collect();
	assert!(matches!(&sent[..], [Outbound::Packet(Packet::DisconnectPlay(p)), Outbound::Disconnect] if plain(&p.reason) == "Too loud"));
	assert_eq!(messages(&mut alex_rx), ["Kicked bob: Too loud"]);
}

#[test]
fn remote_commands_capture_their_output() {
	let mut ctx = context();
	let (_alex, _rx) = join(&mut ctx, "Alex", 0);
	assert_eq!(ctx.execute_remote_command("list"), ["There are 1 of a max of 10 players online: Alex"]);
	// A remote sender has level 4, and the parse errors also go back.
	assert_eq!(ctx.execute_remote_command("/kick nobody"), ["No player was found", "kick nobody<--[HERE]"]);
	let sender = CommandSender::Remote(ctx.remote_output.start());
	assert_eq!(sender.permission_level(&ctx), 4);
	assert_eq!(sender.name(&ctx), "Rcon");
	assert_eq!(sender.player(), None);
	// A message after the command finished goes to the log.
	let CommandSender::Remote(id) = sender else { unreachable!() };
	assert!(ctx.remote_output.finish(id).is_empty());
	ctx.send_to(sender, "late");
}

#[test]
fn player_command_event_can_cancel_and_change() {
	let mut ctx = context();
	let calls = register_go(&mut ctx);
	let (alex, _rx) = join(&mut ctx, "Alex", 0);
	ctx.events.on(|_, e: &mut PlayerCommand| {
		if e.command == "blocked" {
			e.cancel();
		} else if e.command == "alias" {
			e.command = "/go arena".into();
		}
	});
	ctx.execute_command(CommandSender::Player(alex), "blocked");
	ctx.execute_command(CommandSender::Player(alex), "alias");
	assert_eq!(*calls.lock().unwrap(), ["arena:None"]);
}

#[test]
fn chat_goes_to_all_players() {
	let mut ctx = context();
	let (alex, mut alex_rx) = join(&mut ctx, "Alex", 0);
	let (_, mut bob_rx) = join(&mut ctx, "Bob", 0);
	ctx.handle_packet(alex, chat("hello"));
	let expected = "chat.type.text[\"Alex\", \"hello\"]";
	assert_eq!(messages(&mut alex_rx), [expected]);
	assert_eq!(messages(&mut bob_rx), [expected]);
}

#[test]
fn chat_listeners_can_cancel_and_change() {
	let mut ctx = context();
	let (alex, mut alex_rx) = join(&mut ctx, "Alex", 0);
	let (bob, mut bob_rx) = join(&mut ctx, "Bob", 0);
	ctx.events.listen::<PlayerChat>().priority(Priority::LOW).handle(|_, e| {
		if e.message == "secret" {
			e.cancel();
		}
	});
	ctx.events.on(move |_, e: &mut PlayerChat| {
		e.recipients.retain(|r| *r != bob);
		e.display = Some(TextComponent::new(format!("[team] {}", e.message)));
	});

	ctx.handle_packet(alex, chat("secret"));
	assert!(messages(&mut alex_rx).is_empty());
	ctx.handle_packet(alex, chat("hi"));
	assert_eq!(messages(&mut alex_rx), ["[team] hi"]);
	assert!(messages(&mut bob_rx).is_empty());
}

#[test]
fn illegal_chat_kicks() {
	let mut ctx = context();
	let (alex, mut rx) = join(&mut ctx, "Alex", 0);
	ctx.handle_packet(alex, chat("bad \u{a7}c color"));
	let sent: Vec<Outbound> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
	assert!(matches!(&sent[..], [Outbound::Packet(Packet::DisconnectPlay(_)), Outbound::Disconnect]));
}

fn chat(message: &str) -> Packet {
	use sandstone::protocol::packets::ChatMessagePacket;
	use sandstone::protocol::serialization::serializer_types::PrefixedOptional;
	use sandstone::util::java::bitset::BitSet;
	Packet::ChatMessage(ChatMessagePacket::new(message.into(), 0, 0, PrefixedOptional::new(None), VarInt(0), BitSet::new(20), 0))
}

#[cfg(feature = "timings")]
#[test]
fn timings_command_reports_systems_and_turns_off() {
	let mut ctx = context();
	let folder = std::env::temp_dir().join(format!("scaffolding-timings-command-{}", std::process::id()));
	ctx.config.timings.folder = folder.to_string_lossy().into_owned();
	ctx.config.timings.port = "8090".into();
	ctx.config.timings.bind_host = "127.0.0.1".into();
	let (op, mut rx) = join(&mut ctx, "Op", 4);
	let sender = CommandSender::Player(op);
	ctx.events.set_owner(Some("ticker"));
	ctx.events.on(|_, _: &mut crate::event::ServerTick| {});
	ctx.swap_owner(None);
	let limit = std::time::Duration::from_millis(50);
	for _ in 0..3 {
		ctx.tick += 1;
		ctx.run_tick();
		ctx.timings.end_tick(std::time::Duration::from_millis(1), limit);
	}
	messages(&mut rx);

	ctx.execute_command(sender, "timings");
	let lines = messages(&mut rx);
	assert!(lines[0].starts_with("Timings: 3 ticks"), "{lines:?}");
	assert!(lines.iter().any(|l| l.starts_with("  entity sync:")), "{lines:?}");
	assert!(lines.iter().any(|l| l.starts_with("  ticker ServerTick #")), "{lines:?}");

	// The command itself is timed.
	assert!(ctx.timings().commands().any(|(name, stat)| name == "timings" && stat.calls == 1));

	// `off` stops the timings and writes the report (at once: the test has no runtime).
	ctx.execute_command(sender, "timings off");
	assert!(!ctx.timings().is_enabled());
	let chat: Vec<_> = packets(&mut rx)
		.into_iter()
		.filter_map(|packet| match packet {
			Packet::SystemChatMessage(message) => Some(message.content),
			_ => None,
		})
		.collect();
	assert!(chat.iter().any(|message| plain(message).starts_with("Timings report: ")));
	let reports = crate::game::timings::report::list_reports(&folder);
	assert_eq!(reports.len(), 1, "{reports:?}");
	let url = format!("http://127.0.0.1:8090/{}", reports[0]);
	let open = crate::ClickEvent::open_url(url);
	assert!(chat.iter().flat_map(|message| message.extra.iter().flatten()).any(|link| link.click_event.as_deref() == Some(&open)));
	let html = std::fs::read_to_string(folder.join(&reports[0])).unwrap();
	assert!(html.contains("\"plugin\":\"ticker\""), "the report has the plugin");
	let _ = std::fs::remove_dir_all(&folder);

	ctx.tick += 1;
	ctx.run_tick();
	assert!(ctx.timings().systems().all(|(_, stat)| stat.calls == 3), "no system is timed while off");
	ctx.execute_command(sender, "timings off");
	assert_eq!(messages(&mut rx), ["Timings are already off"]);
	ctx.execute_command(sender, "timings on");
	assert!(ctx.timings().is_enabled());
	assert_eq!(ctx.timings().ticks(), 0, "on resets");
	ctx.execute_command(sender, "timings report");
	assert!(messages(&mut rx).iter().any(|l| l.contains("No tick was measured")));
	ctx.execute_command(sender, "timings verboff");
	assert!(!ctx.timings().is_verbose());
	// Players without level 3 cannot use it.
	let (user, _user_rx) = join(&mut ctx, "User", 2);
	ctx.execute_command(CommandSender::Player(user), "timings off");
	assert!(ctx.timings().is_enabled());
}
