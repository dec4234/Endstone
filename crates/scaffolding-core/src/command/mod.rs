//! The command system: a Brigadier-style tree of literals and typed arguments, with permissions,
//! suggestions and a handler for each executable node.
//!
//! ```ignore
//! use scaffolding::command::{ArgumentType, argument, literal};
//!
//! ctx.commands.register(
//!     literal("heal").permission(2).then(argument("target", ArgumentType::Player).executes(|ctx, cmd| {
//!         let target = cmd.args.player("target").unwrap();
//!         // ...
//!         cmd.reply(ctx, "Healed");
//!         Ok(())
//!     })),
//! );
//! ```
//!
//! Players and the console use the same tree. Each player gets a Commands packet with only the
//! nodes that the player can use, so the client shows tab-completion and argument errors. The
//! server sends the packet again at the end of the tick after a change to the tree, and after a
//! change to the permission level of the player. If a requirement uses other plugin data, call
//! `GameContext::update_commands` when that data changes.
//!
//! The tree is a sandstone `CommandGraph`. Sandstone parses with the Brigadier rules, makes the
//! suggestions and the per-player packet, and gives the vanilla error text.

mod argument;
pub(crate) mod builtin;

pub use argument::{ArgumentType, ArgumentValue};
pub use sandstone::game::command::{CommandParseError, CommandParseErrorKind, Suggestions};

use crate::event::{Event, PlayerCommand};
use crate::game::GameContext;
use crate::item::ItemPredicate;
use crate::player::{PlayerId, Vec3};
use crate::text::{TextColor, TextComponent};
use argument::{ItemArgument, PlayerArgument, PositionArgument, ResourceOrTagArgument, TimeArgument};
use log::info;
use sandstone::game::command::{CommandGraph, CommandSource, EnumArgument, NodeId, Suggestion, ask_server};
use sandstone::protocol::packets::{CommandsGraphPacket, Packet, SystemChatMessagePacket};
use sandstone::protocol_types::datatypes::var_types::VarInt;
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::sync::{Arc, Mutex, PoisonError};

/// The permission level of the console. Vanilla operators have levels 1 to 4.
pub const CONSOLE_PERMISSION_LEVEL: u8 = 4;

/// The result of a command handler. An error is shown to the sender in red.
pub type CommandResult = Result<(), CommandError>;

type Requirement = Arc<dyn Fn(&GameContext, CommandSender) -> bool + Send + Sync>;
type Suggest = dyn Fn(&GameContext, CommandSender, &str) -> Vec<String> + Send + Sync;

#[derive(Clone)]
struct SuggestionProvider(Arc<Suggest>);

impl Debug for SuggestionProvider {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str("SuggestionProvider")
	}
}

type Handler = dyn Fn(&mut GameContext, &CommandContext) -> CommandResult + Send + Sync;

/// The handler of an executable node.
#[derive(Clone)]
struct Executor(Arc<Handler>);

impl Debug for Executor {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.write_str("Executor")
	}
}

/// The sender of the graph: who sends the command, and the game state. The requirements,
/// argument types and suggestion providers in the graph get it. It borrows the game state for
/// one parse, suggestion or packet.
pub(crate) struct Source<'a> {
	ctx: &'a GameContext,
	sender: CommandSender,
}

/// The sandstone `CommandSource` of the graph. Its sender type is `Source`.
#[derive(Debug)]
pub(crate) struct SourceType;

impl CommandSource for SourceType {
	type Sender<'a> = Source<'a>;
}

/// Who sent a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandSender {
	Console,
	Player(PlayerId),
	/// A remote administration client, for example RCON. The messages to this sender are
	/// captured and go back to the client. See `GameContext::execute_remote_command`.
	Remote(RemoteId),
}

/// The ID of one remote command. Each remote command gets a new ID, so the messages of one
/// command go back only to its client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RemoteId(u64);

impl RemoteId {
	pub fn get(self) -> u64 {
		self.0
	}
}

/// The messages to the remote senders whose commands run now. Only the game loop uses it, but
/// `send_to` has only `&GameContext`, so the buffer has a lock.
#[derive(Debug, Default)]
pub(crate) struct RemoteOutput {
	next_id: u64,
	captured: Mutex<HashMap<RemoteId, Vec<String>>>,
}

impl RemoteOutput {
	fn start(&mut self) -> RemoteId {
		let id = RemoteId(self.next_id);
		self.next_id = self.next_id.wrapping_add(1);
		self.captured.get_mut().unwrap_or_else(PoisonError::into_inner).insert(id, Vec::new());
		id
	}

	fn finish(&mut self, id: RemoteId) -> Vec<String> {
		self.captured.get_mut().unwrap_or_else(PoisonError::into_inner).remove(&id).unwrap_or_default()
	}

	/// Returns false if the command of `id` already finished.
	fn push(&self, id: RemoteId, line: String) -> bool {
		let mut captured = self.captured.lock().unwrap_or_else(PoisonError::into_inner);
		match captured.get_mut(&id) {
			Some(lines) => {
				lines.push(line);
				true
			}
			None => false,
		}
	}
}

impl CommandSender {
	pub fn player(&self) -> Option<PlayerId> {
		match self {
			CommandSender::Console | CommandSender::Remote(_) => None,
			CommandSender::Player(id) => Some(*id),
		}
	}

	/// True for a remote administration client (RCON).
	pub fn is_remote(&self) -> bool {
		matches!(self, CommandSender::Remote(_))
	}

	/// The console and the remote senders have level 4. A player that is not online has level 0.
	pub fn permission_level(&self, ctx: &GameContext) -> u8 {
		match self {
			CommandSender::Console | CommandSender::Remote(_) => CONSOLE_PERMISSION_LEVEL,
			CommandSender::Player(id) => ctx.players.get(*id).map_or(0, |p| p.permission_level()),
		}
	}

	/// The player name, `Server` for the console, or `Rcon` for a remote sender (the vanilla
	/// names).
	pub fn name(&self, ctx: &GameContext) -> String {
		match self {
			CommandSender::Console => "Server".to_string(),
			CommandSender::Remote(_) => "Rcon".to_string(),
			CommandSender::Player(id) => ctx.players.get(*id).map_or_else(|| "?".to_string(), |p| p.name.clone()),
		}
	}
}

/// An error from a command handler. The sender sees the text in red.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandError(pub Box<TextComponent>);

impl CommandError {
	pub fn new(text: impl Into<TextComponent>) -> Self {
		Self(Box::new(text.into()))
	}
}

impl From<&str> for CommandError {
	fn from(text: &str) -> Self {
		Self::new(text)
	}
}

impl From<String> for CommandError {
	fn from(text: String) -> Self {
		Self::new(text)
	}
}

impl From<TextComponent> for CommandError {
	fn from(text: TextComponent) -> Self {
		Self::new(text)
	}
}

/// The argument values of a parsed command, in input order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arguments(Vec<(String, ArgumentValue)>);

impl Arguments {
	pub fn get(&self, name: &str) -> Option<&ArgumentValue> {
		self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
	}

	pub fn bool(&self, name: &str) -> Option<bool> {
		match self.get(name)? {
			ArgumentValue::Bool(v) => Some(*v),
			_ => None,
		}
	}

	pub fn integer(&self, name: &str) -> Option<i32> {
		match self.get(name)? {
			ArgumentValue::Integer(v) => Some(*v),
			_ => None,
		}
	}

	pub fn float(&self, name: &str) -> Option<f64> {
		match self.get(name)? {
			ArgumentValue::Float(v) => Some(*v),
			_ => None,
		}
	}

	/// The value of a string, enum or resource key argument.
	pub fn string(&self, name: &str) -> Option<&str> {
		match self.get(name)? {
			ArgumentValue::String(v) => Some(v),
			_ => None,
		}
	}

	pub fn coordinates(&self, name: &str) -> Option<&sandstone::game::command::Coordinates> {
		match self.get(name)? {
			ArgumentValue::Coordinates(v) => Some(v),
			_ => None,
		}
	}

	pub fn entity(&self, name: &str) -> Option<&sandstone::game::command::EntitySelector> {
		match self.get(name)? {
			ArgumentValue::Entity(v) => Some(v),
			_ => None,
		}
	}

	pub fn rotation(&self, name: &str) -> Option<&str> {
		match self.get(name)? {
			ArgumentValue::Rotation(v) => Some(v),
			_ => None,
		}
	}

	pub fn player(&self, name: &str) -> Option<PlayerId> {
		match self.get(name)? {
			ArgumentValue::Player(v) => Some(*v),
			_ => None,
		}
	}

	pub fn position(&self, name: &str) -> Option<Vec3> {
		match self.get(name)? {
			ArgumentValue::Position(v) => Some(*v),
			_ => None,
		}
	}

	/// The protocol ID of an `Item` argument.
	pub fn item(&self, name: &str) -> Option<i32> {
		match self.get(name)? {
			ArgumentValue::Item(v) => Some(*v),
			_ => None,
		}
	}

	pub fn item_predicate(&self, name: &str) -> Option<ItemPredicate> {
		match self.get(name)? {
			ArgumentValue::ItemPredicate(v) => Some(*v),
			_ => None,
		}
	}

	pub fn iter(&self) -> impl Iterator<Item = (&str, &ArgumentValue)> {
		self.0.iter().map(|(n, v)| (n.as_str(), v))
	}
}

/// What a command handler gets, together with the game state.
#[derive(Debug, Clone)]
pub struct CommandContext {
	pub sender: CommandSender,
	/// The command with no `/` at the start.
	pub input: String,
	pub args: Arguments,
}

impl CommandContext {
	/// Show a message to the sender.
	pub fn reply(&self, ctx: &GameContext, text: impl Into<TextComponent>) {
		ctx.send_to(self.sender, text);
	}

	/// The player who sent the command, or an error if the console sent it.
	pub fn player(&self) -> Result<PlayerId, CommandError> {
		self.sender.player().ok_or_else(|| CommandError::new("Only a player can use this command"))
	}
}

#[derive(Debug, Clone, PartialEq)]
enum NodeKind {
	Literal(String),
	Argument { name: String, ty: ArgumentType },
}

/// One node of a command tree. Make one with `literal` or `argument`, then add children with
/// `then` and a handler with `executes`. `Commands::register` adds it to the tree.
#[derive(Clone)]
pub struct CommandNode {
	kind: NodeKind,
	requirement: Option<Requirement>,
	executor: Option<Executor>,
	suggestions: Option<SuggestionProvider>,
	children: Vec<CommandNode>,
}

/// A fixed word, for example the name of a command or a sub-command.
pub fn literal(name: impl Into<String>) -> CommandNode {
	CommandNode::new(NodeKind::Literal(name.into()))
}

/// A typed value. The handler gets it with the methods of `Arguments`, by name.
pub fn argument(name: impl Into<String>, ty: ArgumentType) -> CommandNode {
	CommandNode::new(NodeKind::Argument {
		name: name.into(),
		ty,
	})
}

impl CommandNode {
	fn new(kind: NodeKind) -> Self {
		Self {
			kind,
			requirement: None,
			executor: None,
			suggestions: None,
			children: Vec::new(),
		}
	}

	/// Add a child node.
	pub fn then(mut self, child: CommandNode) -> Self {
		self.children.push(child);
		self
	}

	/// The handler that runs when the input stops at this node.
	pub fn executes(mut self, f: impl Fn(&mut GameContext, &CommandContext) -> CommandResult + Send + Sync + 'static) -> Self {
		self.executor = Some(Executor(Arc::new(f)));
		self
	}

	/// Only senders for which `f` is true can use this node and its children. The other senders
	/// do not see the node.
	pub fn requires(mut self, f: impl Fn(&GameContext, CommandSender) -> bool + Send + Sync + 'static) -> Self {
		self.requirement = Some(Arc::new(f));
		self
	}

	/// Only senders with this permission level or higher can use this node. The console has
	/// level 4.
	pub fn permission(self, level: u8) -> Self {
		self.requires(move |ctx, sender| sender.permission_level(ctx) >= level)
	}

	/// Suggestions for an argument node. `f` gets the text that the player typed for the
	/// argument, and the server keeps only the values that start with it (case is ignored).
	/// Resource-or-tag arguments use the results of `f` directly so providers can match
	/// a short input such as `strong` to a full ID such as `minecraft:stronghold`.
	///
	/// # Panics
	/// If this is a literal node.
	pub fn suggests(mut self, f: impl Fn(&GameContext, CommandSender, &str) -> Vec<String> + Send + Sync + 'static) -> Self {
		assert!(matches!(self.kind, NodeKind::Argument { .. }), "only an argument node can have suggestions");
		self.suggestions = Some(SuggestionProvider(Arc::new(f)));
		self
	}

	/// The literal word or the argument name.
	pub fn name(&self) -> &str {
		match &self.kind {
			NodeKind::Literal(name)
			| NodeKind::Argument {
				name,
				..
			} => name,
		}
	}
}

impl Debug for CommandNode {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("CommandNode")
			.field("kind", &self.kind)
			.field("executable", &self.executor.is_some())
			.field("children", &self.children)
			.finish_non_exhaustive()
	}
}

/// All commands of the server. It is `GameContext::commands`.
#[derive(Debug, Default)]
pub struct Commands {
	graph: CommandGraph<SourceType, Executor>,
	resource_suggestions: HashMap<NodeId, SuggestionProvider>,
	/// The tree changed, so the players must get a new Commands packet.
	dirty: bool,
}

impl Commands {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a command. The node must be a literal (the command name). If a command with the same
	/// name exists, the two trees are merged (the Brigadier rule), and the new handlers,
	/// requirements and suggestions replace the old ones.
	///
	/// # Panics
	/// If the node is not a literal, or if a merged argument has the same name as an existing
	/// argument but a different parser.
	pub fn register(&mut self, command: CommandNode) {
		assert!(matches!(command.kind, NodeKind::Literal(_)), "a command must start with a literal");
		let root = self.graph.root();
		self.insert(root, command);
		self.dirty = true;
	}

	fn insert(&mut self, parent: NodeId, node: CommandNode) {
		let mut suggestions = node.suggestions;
		let g = &mut self.graph;
		let id = match node.kind {
			NodeKind::Literal(name) => g.add_literal(parent, name),
			NodeKind::Argument {
				name,
				ty,
			} => match ty {
				ArgumentType::Player => g.add_typed_argument(parent, name, PlayerArgument),
				ArgumentType::Position => g.add_typed_argument(parent, name, PositionArgument),
				ArgumentType::Item => g.add_typed_argument(
					parent,
					name,
					ItemArgument {
						predicate: false,
					},
				),
				ArgumentType::ItemPredicate => g.add_typed_argument(
					parent,
					name,
					ItemArgument {
						predicate: true,
					},
				),
				ty @ (ArgumentType::ResourceOrTagKey(_) | ArgumentType::ResourceOrTag(_)) => {
					let id = g.add_typed_argument(parent, name, ResourceOrTagArgument(ty.parser()));
					if let Some(provider) = suggestions.take() {
						self.resource_suggestions.insert(id, provider);
					}
					if self.resource_suggestions.contains_key(&id) {
						g.set_suggestions(id, Some(ask_server()));
					}
					id
				}
				ArgumentType::Enum(values) => g.add_typed_argument(parent, name, EnumArgument::new(values)),
				ArgumentType::Time {
					min,
				} => g.add_typed_argument(
					parent,
					name,
					TimeArgument {
						min,
					},
				),
				// Sandstone reads the other types with the Brigadier rules of the parser.
				other => g.add_argument(parent, name, other.parser()),
			},
		};
		if let Some(requirement) = node.requirement {
			g.set_requirement(id, move |s: &Source| requirement(s.ctx, s.sender));
		}
		if let Some(provider) = suggestions {
			g.set_suggestion_provider(id, move |s: &Source, partial| (provider.0)(s.ctx, s.sender, partial).into_iter().map(Suggestion::new).collect());
		}
		if let Some(executor) = node.executor {
			g.set_handler(id, executor);
		}
		for child in node.children {
			self.insert(id, child);
		}
	}

	/// Remove a command. Returns false if it does not exist.
	pub fn unregister(&mut self, name: &str) -> bool {
		let root = self.graph.root();
		let removed = self.graph.remove(root, name).is_some();
		if removed {
			self.resource_suggestions.retain(|&id, _| self.graph.node(id).argument_type().is_some());
		}
		self.dirty |= removed;
		removed
	}

	pub fn contains(&self, name: &str) -> bool {
		self.graph.child(self.graph.root(), name).is_some()
	}

	/// The names of all commands.
	pub fn names(&self) -> impl Iterator<Item = &str> {
		self.graph.node(self.graph.root()).children.iter().filter_map(|c| self.graph.node(*c).name())
	}

	/// True one time after the tree changed.
	pub(crate) fn take_dirty(&mut self) -> bool {
		std::mem::take(&mut self.dirty)
	}

	/// Read the command body. Returns the handler and the arguments.
	fn parse(&self, ctx: &GameContext, sender: CommandSender, input: &str) -> Result<(Executor, Arguments), CommandParseError> {
		let source = Source {
			ctx,
			sender,
		};
		let parsed = if input.starts_with('/') {
			// Sandstone consumes an optional prefix. Preserve the slash in the command name.
			self.graph.parse(&source, &format!("/{input}")).map_err(|mut error| {
				error.position -= 1;
				error
			})?
		} else {
			self.graph.parse(&source, input)?
		};
		let executor = parsed.handler.expect("only set_handler makes a node executable");
		let args = parsed.arguments.iter().filter_map(|a| Some((a.name.clone(), ArgumentValue::from_sandstone(&a.value)?))).collect();
		Ok((executor, Arguments(args)))
	}

	/// Suggestions for the last word of `text` (a `/` at the start is optional). The positions
	/// are byte indices in `text`.
	pub fn suggest(&self, ctx: &GameContext, sender: CommandSender, text: &str) -> Suggestions {
		let source = Source {
			ctx,
			sender,
		};
		let mut suggestions = self.graph.suggest(&source, text);
		let partial = &text[suggestions.start..suggestions.start + suggestions.length];
		for provider in suggestions.nodes.iter().filter_map(|id| self.resource_suggestions.get(id)) {
			suggestions.matches.extend((provider.0)(ctx, sender, partial).into_iter().map(Suggestion::new));
		}
		suggestions.matches.sort_by(|a, b| a.text.cmp(&b.text));
		suggestions.matches.dedup_by(|a, b| a.text == b.text);
		suggestions
	}

	/// The Commands packet with only the nodes that `sender` can use.
	pub fn packet_for(&self, ctx: &GameContext, sender: CommandSender) -> CommandsGraphPacket {
		let source = Source {
			ctx,
			sender,
		};
		self.graph.to_packet_for(&source)
	}
}

impl GameContext {
	/// Run a command as `sender`. A `/` at the start is optional. For a player, this fires
	/// `PlayerCommand` first.
	pub fn execute_command(&mut self, sender: CommandSender, input: &str) {
		self.execute_command_body(sender, input.strip_prefix('/').unwrap_or(input));
	}

	/// Run a command whose leading delimiter has already been removed by the client.
	pub(crate) fn execute_command_body(&mut self, sender: CommandSender, body: &str) {
		let mut input = body.to_string();
		if let CommandSender::Player(id) = sender {
			let Some(instance) = self.players.get(id).map(|p| p.instance()) else { return };
			let mut event = PlayerCommand::new(id, instance, input);
			self.fire(&mut event);
			if event.is_cancelled() {
				return;
			}
			input = if event.command == body {
				event.command
			} else {
				event.command.strip_prefix('/').map(str::to_string).unwrap_or(event.command)
			};
		}
		info!("{} issued server command: /{input}", sender.name(self));

		match self.commands.parse(self, sender, &input) {
			Ok((executor, args)) => {
				#[cfg(feature = "timings")]
				let started = std::time::Instant::now();
				let command = CommandContext {
					sender,
					input,
					args,
				};
				let result = (executor.0)(self, &command);
				#[cfg(feature = "timings")]
				if self.timings.is_enabled() {
					let name = command.input.split_whitespace().next().unwrap_or_default().to_lowercase();
					self.timings.record_command(&name, started.elapsed());
				}
				if let Err(e) = result {
					self.send_to(sender, e.0.color(TextColor::Red));
				}
			}
			// The vanilla error: the translated message, then the input with `<--[HERE]`.
			Err(e) => {
				self.send_component_to(sender, e.message());
				self.send_component_to(sender, e.context(&input));
			}
		}
	}

	/// Run a command as a new remote sender, and return the messages that the command sent to
	/// that sender as plain text, one item for each message. RCON uses this. A message that
	/// the command sends after it returns (for example, from a scheduled task) is logged.
	pub fn execute_remote_command(&mut self, input: &str) -> Vec<String> {
		let id = self.remote_output.start();
		self.execute_command(CommandSender::Remote(id), input);
		self.remote_output.finish(id)
	}

	/// Show a message to a player, or log it for the console. A remote sender gets it in the
	/// response to its command.
	pub fn send_to(&self, sender: CommandSender, text: impl Into<TextComponent>) {
		self.send_component_to(sender, text.into());
	}

	fn send_component_to(&self, sender: CommandSender, component: TextComponent) {
		match sender {
			CommandSender::Console => info!("{}", component.to_plain()),
			CommandSender::Remote(id) => {
				let text = component.to_plain();
				if !self.remote_output.push(id, text.clone()) {
					info!("[Rcon] {text}");
				}
			}
			CommandSender::Player(id) => {
				if let Some(p) = self.players.get(id) {
					p.connection.send(SystemChatMessagePacket::new(component, false));
				}
			}
		}
	}

	/// Send the Commands packet to a player again. The server does this after a change to the
	/// tree or to the permission level. Call it when a `requires` check uses other data that
	/// changed.
	pub fn update_commands(&self, player: PlayerId) {
		let Some(p) = self.players.get(player) else { return };
		p.connection.send(Packet::CommandsGraph(self.commands.packet_for(self, CommandSender::Player(player))));
	}

	/// Change the permission level of a player (0 to 4, like vanilla operator levels). The player
	/// gets the new commands.
	pub fn set_permission_level(&mut self, player: PlayerId, level: u8) {
		let Some(p) = self.players.get_mut(player) else { return };
		p.set_permission_level(level);
		self.update_commands(player);
	}

	/// Answer a Command Suggestions Request.
	pub(crate) fn send_suggestions(&self, player: PlayerId, transaction_id: VarInt, text: &str) {
		let Some(p) = self.players.get(player) else { return };
		let suggestions = self.commands.suggest(self, CommandSender::Player(player), text);
		p.connection.send(Packet::CommandSuggestionsResponse(suggestions.into_packet(transaction_id, text)));
	}

	/// Send the new commands to all players if the tree changed.
	pub(crate) fn sync_commands(&mut self) {
		if !self.commands.take_dirty() {
			return;
		}
		let players: Vec<PlayerId> = self.players.iter().map(|(id, _)| id).collect();
		for player in players {
			self.update_commands(player);
		}
	}
}

#[cfg(test)]
mod tests;
