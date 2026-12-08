//! Argument types: the parser that the client gets, and how the server reads the value.
//!
//! Sandstone reads most types with the Brigadier rules of their parser. `Player` and `Position`
//! need the game state, and `Item` and `ItemPredicate` need the item registry, so this file has
//! a sandstone `ArgumentType` for each of them.

use super::{Source, SourceType};
use crate::item::{ItemPredicate, is_item, item_id};
use crate::player::{PlayerId, Vec3};
use sandstone::game::command::{self as sc, ArgumentError, Coordinates, CustomValue, EntityArgument, EntitySelector, Suggestion, Vec3Argument, ask_server};
use sandstone::protocol_types::datatypes::command::Parser;
use sandstone::protocol_types::datatypes::internal_types::Identifier;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The type of a command argument. The client gets the matching Brigadier parser, so it shows
/// errors in red before the player sends the command.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgumentType {
	/// `true` or `false`.
	Bool,
	/// A whole number, with an optional range.
	Integer { min: Option<i32>, max: Option<i32> },
	/// A decimal number, with an optional range.
	Float { min: Option<f64>, max: Option<f64> },
	/// One word: letters, digits and `_ - . +`.
	Word,
	/// One word, or a phrase in `"` or `'` quotes.
	Quoted,
	/// All of the remaining input. It must be the last argument.
	Greedy,
	/// The name of an online player, or `@s` for the sender. The value is a `PlayerId`.
	Player,
	/// A vanilla entity name, UUID or selector. The handler resolves it against game state.
	Entity { single: bool },
	/// A player name, UUID or selector for one or more players (`minecraft:entity` with the
	/// players-only flag). The value is an `Entity` selector that the handler resolves.
	Players,
	/// A player name, or a selector for online players (`minecraft:game_profile`), as in `/ban`
	/// and `/op`. A name can be the name of a player who is not online. The value is an `Entity`
	/// selector: `EntitySelector::Name` for a name.
	GameProfile,
	/// A pair of yaw and pitch angles, each of which may start with `~`.
	Rotation,
	/// A namespaced resource ID or a tag (`#id`) in the given registry.
	ResourceOrTagKey(Identifier),
	/// A resource ID or tag in a registry available to the client.
	ResourceOrTag(Identifier),
	/// Three coordinates. `~` is relative to the position of the sender and `^` to the direction
	/// that the sender looks, for example `~ ~1 ~` or `^ ^ ^5`.
	Position,
	/// Three coordinates left unresolved so the handler can choose the command origin.
	Coordinates,
	/// One of a fixed list of words. Case is ignored, and the value is the word from the list.
	Enum(Vec<String>),
	/// An item ID, for example `diamond` or `minecraft:diamond` (`minecraft:item_stack`). The
	/// value is the protocol ID of the item. Item components (`[...]`) are not supported yet.
	Item,
	/// An item ID, or `*` for all items (`minecraft:item_predicate`). The value is an
	/// `ItemPredicate`. Tags (`#...`) and components are not supported yet.
	ItemPredicate,
	/// A duration in ticks (`minecraft:time`): a number with an optional unit, `d` (days, 24000
	/// ticks), `s` (seconds, 20 ticks) or `t` (ticks, the default), for example `1d`, `0.5s` or
	/// `100`. The value is an `Integer` of at least `min` ticks.
	Time { min: i32 },
}

impl ArgumentType {
	/// A `Time` argument of at least 0 ticks.
	pub fn time() -> Self {
		Self::Time {
			min: 0,
		}
	}

	pub fn integer() -> Self {
		Self::Integer {
			min: None,
			max: None,
		}
	}

	pub fn integer_range(min: i32, max: i32) -> Self {
		Self::Integer {
			min: Some(min),
			max: Some(max),
		}
	}

	pub fn float() -> Self {
		Self::Float {
			min: None,
			max: None,
		}
	}

	pub fn float_range(min: f64, max: f64) -> Self {
		Self::Float {
			min: Some(min),
			max: Some(max),
		}
	}

	pub fn enumeration<S: Into<String>>(values: impl IntoIterator<Item = S>) -> Self {
		Self::Enum(values.into_iter().map(Into::into).collect())
	}

	/// The Brigadier parser that the client uses.
	pub(crate) fn parser(&self) -> Parser {
		match self {
			ArgumentType::Bool => Parser::BrigadierBool,
			ArgumentType::Integer {
				min,
				max,
			} => Parser::integer(*min, *max),
			ArgumentType::Float {
				min,
				max,
			} => Parser::double(*min, *max),
			ArgumentType::Word | ArgumentType::Enum(_) => Parser::BrigadierString(VarInt(0)),
			ArgumentType::Quoted => Parser::BrigadierString(VarInt(1)),
			ArgumentType::Greedy => Parser::BrigadierString(VarInt(2)),
			ArgumentType::Player => sc::ArgumentType::<SourceType>::parser(&EntityArgument::player()),
			ArgumentType::Entity {
				single,
			} => Parser::MinecraftEntity(u8::from(*single)),
			ArgumentType::Players => sc::ArgumentType::<SourceType>::parser(&EntityArgument::players()),
			ArgumentType::GameProfile => Parser::MinecraftGameProfile,
			ArgumentType::Rotation => Parser::MinecraftRotation,
			ArgumentType::ResourceOrTagKey(registry) => Parser::MinecraftResourceOrTagKey(registry.clone()),
			ArgumentType::ResourceOrTag(registry) => Parser::MinecraftResourceOrTag(registry.clone()),
			ArgumentType::Position | ArgumentType::Coordinates => Parser::MinecraftVec3,
			ArgumentType::Item => Parser::MinecraftItemStack,
			ArgumentType::ItemPredicate => Parser::MinecraftItemPredicate,
			ArgumentType::Time {
				min,
			} => Parser::MinecraftTime(*min),
		}
	}
}

/// The value of one argument after the server read it.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgumentValue {
	Bool(bool),
	Integer(i32),
	Float(f64),
	/// From `Word`, `Quoted`, `Greedy` and `Enum`. Quotes and escapes are removed.
	String(String),
	Player(PlayerId),
	Entity(EntitySelector),
	Rotation(String),
	/// The absolute position (relative and local coordinates are already resolved).
	Position(Vec3),
	Coordinates(Coordinates),
	/// The protocol ID of an item.
	Item(i32),
	ItemPredicate(ItemPredicate),
}

impl ArgumentValue {
	/// The value from a sandstone parse. `None` for a type that no Scaffolding argument makes.
	pub(crate) fn from_sandstone(value: &sc::ArgumentValue) -> Option<Self> {
		Some(match value {
			sc::ArgumentValue::Bool(v) => ArgumentValue::Bool(*v),
			sc::ArgumentValue::Integer(v) => ArgumentValue::Integer(*v),
			sc::ArgumentValue::Double(v) => ArgumentValue::Float(*v),
			sc::ArgumentValue::String(v) => ArgumentValue::String(v.clone()),
			sc::ArgumentValue::Entity(v) => ArgumentValue::Entity(v.clone()),
			sc::ArgumentValue::Coordinates(v) => ArgumentValue::Coordinates(v.clone()),
			sc::ArgumentValue::Raw(v) => ArgumentValue::Rotation(v.clone()),
			sc::ArgumentValue::Custom(v) => {
				if let Some(value) = v.get::<ArgumentValue>() {
					value.clone()
				} else if let Some(id) = v.get::<PlayerId>() {
					ArgumentValue::Player(*id)
				} else {
					ArgumentValue::Position(*v.get::<Vec3>()?)
				}
			}
			_ => return None,
		})
	}
}

pub(crate) struct ResourceOrTagArgument(pub Parser);

impl sc::ArgumentType<SourceType> for ResourceOrTagArgument {
	fn parser(&self) -> Parser {
		self.0.clone()
	}

	fn read(&self, _source: &Source, rest: &str) -> Result<(usize, sc::ArgumentValue), ArgumentError> {
		let (prefix, id) = rest.strip_prefix('#').map_or(("", rest), |id| ("#", id));
		let end = id.find(|c: char| !matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.' | '/' | ':')).unwrap_or(id.len());
		let id = &id[..end];
		let value = id
			.strip_prefix(':')
			.unwrap_or(id)
			.parse::<Identifier>()
			.map_err(|_| ArgumentError::translatable("argument.id.invalid", vec![], "Invalid resource location"))?;
		Ok((prefix.len() + end, sc::ArgumentValue::String(format!("{prefix}{value}"))))
	}
}

/// `ArgumentType::Player`: a name or `@s`, for one online player.
pub(crate) struct PlayerArgument;

impl sc::ArgumentType<SourceType> for PlayerArgument {
	fn parser(&self) -> Parser {
		sc::ArgumentType::<SourceType>::parser(&EntityArgument::player())
	}

	fn read(&self, source: &Source, rest: &str) -> Result<(usize, sc::ArgumentValue), ArgumentError> {
		let (len, selector) = EntityArgument::player().read_selector(rest)?;
		let ctx = source.ctx;
		let not_found = || ArgumentError::translatable("argument.entity.notfound.player", vec![], "No player was found");
		let player = match &selector {
			EntitySelector::Name(name) => ctx.players.by_name(name).map(|p| p.id).ok_or_else(not_found)?,
			EntitySelector::Selector {
				kind: 's',
				options,
			} if options.is_empty() => source
				.sender
				.player()
				.filter(|id| ctx.players.contains(*id))
				.ok_or_else(|| ArgumentError::custom("@s needs a player as the sender"))?,
			// read_selector rejects a UUID for a players-only argument, as vanilla does.
			_ => return Err(ArgumentError::custom("Only @s with no options is supported, not other selectors")),
		};
		Ok((len, sc::ArgumentValue::Custom(CustomValue::new(player))))
	}

	fn suggest(&self, source: &Source, _partial: &str) -> Vec<Suggestion> {
		source.ctx.players.values().map(|p| Suggestion::new(p.name.clone())).collect()
	}

	fn suggestions_type(&self) -> Option<Identifier> {
		Some(ask_server())
	}
}

/// `ArgumentType::Position`: three coordinates, resolved for the sender.
pub(crate) struct PositionArgument;

impl sc::ArgumentType<SourceType> for PositionArgument {
	fn parser(&self) -> Parser {
		Parser::MinecraftVec3
	}

	fn read(&self, source: &Source, rest: &str) -> Result<(usize, sc::ArgumentValue), ArgumentError> {
		let (len, value) = sc::ArgumentType::<SourceType>::read(&Vec3Argument, source, rest)?;
		let sc::ArgumentValue::Coordinates(coordinates) = value else {
			return Err(ArgumentError::custom("expected coordinates"));
		};
		let needs_origin = match &coordinates {
			Coordinates::World(parts) => parts.iter().any(|c| c.relative),
			Coordinates::Local(_) => true,
		};
		let player = source.sender.player().and_then(|id| source.ctx.players.get(id));
		let (origin, yaw, pitch) = match player {
			Some(p) => ([p.position.x, p.position.y, p.position.z], p.yaw, p.pitch),
			None if needs_origin => return Err(ArgumentError::custom("Relative coordinates (~ and ^) need a player as the sender")),
			None => ([0.0; 3], 0.0, 0.0),
		};
		let [x, y, z] = coordinates.resolve(origin, yaw, pitch);
		if ![x, y, z].iter().all(|v| v.is_finite()) {
			return Err(ArgumentError::custom("The position is not a valid number"));
		}
		Ok((len, sc::ArgumentValue::Custom(CustomValue::new(Vec3::new(x, y, z)))))
	}
}

/// `ArgumentType::Item` and `ArgumentType::ItemPredicate`: an item ID, and for a predicate also
/// `*`. The value is an `ArgumentValue` in a `CustomValue`.
pub(crate) struct ItemArgument {
	pub predicate: bool,
}

impl sc::ArgumentType<SourceType> for ItemArgument {
	fn parser(&self) -> Parser {
		if self.predicate {
			Parser::MinecraftItemPredicate
		} else {
			Parser::MinecraftItemStack
		}
	}

	fn read(&self, _source: &Source, rest: &str) -> Result<(usize, sc::ArgumentValue), ArgumentError> {
		let end = rest.find(|c: char| !matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.' | '/' | ':' | '#' | '*')).unwrap_or(rest.len());
		let text = &rest[..end];
		if rest[end..].starts_with(['[', '{']) {
			return Err(ArgumentError::custom("Item components are not supported yet"));
		}
		let value = if self.predicate && text == "*" {
			ArgumentValue::ItemPredicate(ItemPredicate::Any)
		} else if self.predicate && text.starts_with('#') {
			return Err(ArgumentError::custom("Item tags are not supported yet"));
		} else {
			let unknown = || ArgumentError::translatable("argument.item.id.invalid", vec![text.to_string()], format!("Unknown item '{text}'"));
			let item = item_id(text).filter(|item| is_item(*item)).ok_or_else(unknown)?;
			if self.predicate {
				ArgumentValue::ItemPredicate(ItemPredicate::Item(item))
			} else {
				ArgumentValue::Item(item)
			}
		};
		Ok((end, sc::ArgumentValue::Custom(CustomValue::new(value))))
	}
}

/// `ArgumentType::Time`: a number and an optional unit (`d`, `s` or `t`), read as vanilla
/// `TimeArgument` does. The value is an `ArgumentValue::Integer` of ticks.
pub(crate) struct TimeArgument {
	pub min: i32,
}

impl sc::ArgumentType<SourceType> for TimeArgument {
	fn parser(&self) -> Parser {
		Parser::MinecraftTime(self.min)
	}

	fn read(&self, _source: &Source, rest: &str) -> Result<(usize, sc::ArgumentValue), ArgumentError> {
		let number_end = rest.find(|c: char| !matches!(c, '0'..='9' | '.' | '-')).unwrap_or(rest.len());
		let number = &rest[..number_end];
		if number.is_empty() {
			return Err(ArgumentError::translatable("parsing.float.expected", vec![], "Expected float"));
		}
		let value: f32 = number
			.parse()
			.map_err(|_| ArgumentError::translatable("parsing.float.invalid", vec![number.to_string()], format!("Invalid float '{number}'")))?;
		let unit_end = rest[number_end..]
			.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')))
			.map_or(rest.len(), |i| number_end + i);
		let multiplier = match &rest[number_end..unit_end] {
			"" | "t" => 1.0,
			"s" => 20.0,
			"d" => 24000.0,
			_ => return Err(ArgumentError::translatable("argument.time.invalid_unit", vec![], "Invalid unit")),
		};
		let ticks = (value * multiplier).round();
		if !ticks.is_finite() || ticks > i32::MAX as f32 {
			return Err(ArgumentError::translatable("argument.time.invalid_unit", vec![], "Invalid unit"));
		}
		let ticks = ticks as i32;
		if ticks < self.min {
			let min = self.min;
			return Err(ArgumentError::translatable(
				"argument.time.tick_count_too_low",
				vec![min.to_string(), ticks.to_string()],
				format!("The tick count must not be less than {min}, found {ticks}"),
			));
		}
		Ok((unit_end, sc::ArgumentValue::Integer(ticks)))
	}
}
