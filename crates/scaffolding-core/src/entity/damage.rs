//! Health and damage: the data and the types. The core gives the data and the events
//! (`EntityDamage`, `EntityDeath`). It does not decide the rules (armor, invulnerability time,
//! knockback, fall damage): the plugins of `scaffolding-vanilla` do that.
//!
//! - `Health`: the health, the max health and the absorption of a player or a living entity.
//! - `DamageType`: an entry of the `minecraft:damage_type` registry. The client uses it for the
//!   hurt sound. The server uses it for the death message.
//! - `DamageSource`: the type, the attacker, the direct entity (for example an arrow) and a
//!   position.
//! - `DamageTypes` (`ctx.damage_types`): the vanilla types and the custom types of the plugins.
//!
//! Use `GameContext::damage`, `GameContext::heal` and `GameContext::kill` to change the health
//! with the events and the packets. The setters of `Health` change the value only.

use crate::entity::{EntityRef, EntityType};
use crate::player::Vec3;
use crate::text::TextComponent;
use sandstone::protocol::game::info::registry::registry_generator;
use sandstone::protocol::game::info::registry::vanilla_registries::{SYNCED_REGISTRIES, VANILLA_TAGS};
use sandstone::protocol::game::info::registry::{DamageType as RegistryDamageType, RegistryEntry, RegistryType};
use sandstone::protocol::packets::Packet;
use std::collections::HashSet;
use std::fmt::{Debug, Display, Formatter};
use std::sync::{Arc, LazyLock, RwLock};

/// The vanilla time from the death of an entity to its removal, in ticks. The client shows the
/// death animation in this time.
pub const DEATH_DURATION: u64 = 20;
/// The time in ticks that an attacker gets the kill credit (`Health::last_attacker`) for a death
/// with no attacker, for example a fall after a hit. Vanilla uses 100 ticks.
pub const KILL_CREDIT_TICKS: u64 = 100;

/// An entry of the `minecraft:damage_type` registry: a vanilla type or a custom type of a plugin.
/// The value is the protocol ID (the index in the registry that the client got).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct DamageType(i32);

impl DamageType {
	pub const ARROW: DamageType = DamageType(0);
	pub const BAD_RESPAWN_POINT: DamageType = DamageType(1);
	pub const CACTUS: DamageType = DamageType(2);
	pub const CAMPFIRE: DamageType = DamageType(3);
	pub const CRAMMING: DamageType = DamageType(4);
	pub const DRAGON_BREATH: DamageType = DamageType(5);
	pub const DROWN: DamageType = DamageType(6);
	pub const DRY_OUT: DamageType = DamageType(7);
	pub const ENDER_PEARL: DamageType = DamageType(8);
	pub const EXPLOSION: DamageType = DamageType(9);
	pub const FALL: DamageType = DamageType(10);
	pub const FALLING_ANVIL: DamageType = DamageType(11);
	pub const FALLING_BLOCK: DamageType = DamageType(12);
	pub const FALLING_STALACTITE: DamageType = DamageType(13);
	pub const FIREBALL: DamageType = DamageType(14);
	pub const FIREWORKS: DamageType = DamageType(15);
	pub const FLY_INTO_WALL: DamageType = DamageType(16);
	pub const FREEZE: DamageType = DamageType(17);
	pub const GENERIC: DamageType = DamageType(18);
	pub const GENERIC_KILL: DamageType = DamageType(19);
	pub const HOT_FLOOR: DamageType = DamageType(20);
	pub const IN_FIRE: DamageType = DamageType(21);
	pub const IN_WALL: DamageType = DamageType(22);
	pub const INDIRECT_MAGIC: DamageType = DamageType(23);
	pub const LAVA: DamageType = DamageType(24);
	pub const LIGHTNING_BOLT: DamageType = DamageType(25);
	pub const MACE_SMASH: DamageType = DamageType(26);
	pub const MAGIC: DamageType = DamageType(27);
	pub const MOB_ATTACK: DamageType = DamageType(28);
	pub const MOB_ATTACK_NO_AGGRO: DamageType = DamageType(29);
	pub const MOB_PROJECTILE: DamageType = DamageType(30);
	pub const ON_FIRE: DamageType = DamageType(31);
	pub const OUT_OF_WORLD: DamageType = DamageType(32);
	pub const OUTSIDE_BORDER: DamageType = DamageType(33);
	pub const PLAYER_ATTACK: DamageType = DamageType(34);
	pub const PLAYER_EXPLOSION: DamageType = DamageType(35);
	pub const SONIC_BOOM: DamageType = DamageType(36);
	pub const SPEAR: DamageType = DamageType(37);
	pub const SPIT: DamageType = DamageType(38);
	pub const STALAGMITE: DamageType = DamageType(39);
	pub const STARVE: DamageType = DamageType(40);
	pub const STING: DamageType = DamageType(41);
	pub const SULFUR_CUBE_HOT: DamageType = DamageType(42);
	pub const SWEET_BERRY_BUSH: DamageType = DamageType(43);
	pub const THORNS: DamageType = DamageType(44);
	pub const THROWN: DamageType = DamageType(45);
	pub const TRIDENT: DamageType = DamageType(46);
	pub const UNATTRIBUTED_FIREBALL: DamageType = DamageType(47);
	pub const WIND_CHARGE: DamageType = DamageType(48);
	pub const WITHER: DamageType = DamageType(49);
	pub const WITHER_SKULL: DamageType = DamageType(50);

	/// The vanilla type with this name, for example `"minecraft:fall"` or `"fall"`. For custom
	/// types, use `ctx.damage_types.get`.
	pub fn vanilla(name: &str) -> Option<Self> {
		let name = name.strip_prefix("minecraft:").unwrap_or(name);
		vanilla_names().iter().position(|n| n.strip_prefix("minecraft:") == Some(name)).map(|i| Self(i as i32))
	}

	/// The protocol ID.
	pub fn id(self) -> i32 {
		self.0
	}

	/// True for a vanilla type, false for a custom type.
	pub fn is_vanilla(self) -> bool {
		(self.0 as usize) < vanilla_names().len()
	}

	/// True if the type is in a vanilla damage type tag, for example
	/// `"minecraft:bypasses_armor"` or `"minecraft:is_fire"`. Custom types are in no tag.
	pub fn is_in_tag(self, tag: &str) -> bool {
		VANILLA_TAGS
			.iter()
			.find(|(r, _)| *r == "minecraft:damage_type")
			.and_then(|(_, tags)| tags.iter().find(|(t, _)| *t == tag || t.strip_prefix("minecraft:") == Some(tag)))
			.is_some_and(|(_, ids)| ids.contains(&self.0))
	}

	/// True if the type damages players in creative and spectator mode (the vanilla
	/// `bypasses_invulnerability` tag: `out_of_world` and `generic_kill`).
	pub fn bypasses_invulnerability(self) -> bool {
		static TAG: LazyLock<HashSet<i32>> = LazyLock::new(|| (0..vanilla_names().len() as i32).filter(|id| DamageType(*id).is_in_tag("minecraft:bypasses_invulnerability")).collect());
		TAG.contains(&self.0)
	}
}

impl Debug for DamageType {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		match vanilla_names().get(self.0 as usize) {
			Some(name) => write!(f, "DamageType({name})"),
			None => write!(f, "DamageType(custom {})", self.0),
		}
	}
}

fn vanilla_names() -> &'static [&'static str] {
	static NAMES: LazyLock<&'static [&'static str]> = LazyLock::new(|| {
		SYNCED_REGISTRIES
			.iter()
			.find(|(r, _)| *r == "minecraft:damage_type")
			.map(|(_, entries)| *entries)
			.expect("the vanilla registries have damage types")
	});
	&NAMES
}

/// When the damage changes with the difficulty. The server uses it, the client does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageScaling {
	Never,
	WhenCausedByLivingNonPlayer,
	Always,
}

impl DamageScaling {
	fn as_str(self) -> &'static str {
		match self {
			DamageScaling::Never => "never",
			DamageScaling::WhenCausedByLivingNonPlayer => "when_caused_by_living_non_player",
			DamageScaling::Always => "always",
		}
	}

	fn parse(s: &str) -> Self {
		match s {
			"never" => DamageScaling::Never,
			"always" => DamageScaling::Always,
			_ => DamageScaling::WhenCausedByLivingNonPlayer,
		}
	}
}

/// The hurt sound that the client plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageEffects {
	Hurt,
	Thorns,
	Drowning,
	Burning,
	Poking,
	Freezing,
}

impl DamageEffects {
	fn as_str(self) -> &'static str {
		match self {
			DamageEffects::Hurt => "hurt",
			DamageEffects::Thorns => "thorns",
			DamageEffects::Drowning => "drowning",
			DamageEffects::Burning => "burning",
			DamageEffects::Poking => "poking",
			DamageEffects::Freezing => "freezing",
		}
	}

	fn parse(s: Option<&str>) -> Self {
		match s {
			Some("thorns") => DamageEffects::Thorns,
			Some("drowning") => DamageEffects::Drowning,
			Some("burning") => DamageEffects::Burning,
			Some("poking") => DamageEffects::Poking,
			Some("freezing") => DamageEffects::Freezing,
			_ => DamageEffects::Hurt,
		}
	}
}

/// How the vanilla death message is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathMessageType {
	/// `death.attack.<message_id>`.
	Default,
	/// The fall messages (`death.fell.*`).
	FallVariants,
	/// The bad respawn point message, with the "Intentional Game Design" link.
	IntentionalGameDesign,
}

/// Makes the death message of a custom damage type from the name of the dead player or entity
/// and the name of the attacker (if there is one).
pub type DeathMessageFn = Arc<dyn Fn(&TextComponent, Option<&TextComponent>) -> TextComponent + Send + Sync>;

/// The data of a damage type.
#[derive(Clone)]
pub struct DamageTypeInfo {
	/// The name with the namespace, for example `"minecraft:fall"` or `"myplugin:laser"`.
	pub name: String,
	/// The vanilla death message uses the translation key `death.attack.<message_id>`.
	pub message_id: String,
	pub scaling: DamageScaling,
	/// The food exhaustion that the damage adds.
	pub exhaustion: f32,
	pub effects: DamageEffects,
	pub death_message_type: DeathMessageType,
	/// The death message of a custom type. `None` uses the vanilla message (the translation key of
	/// `message_id`). The vanilla client has no text for a new key, so a custom type usually sets
	/// this.
	pub death_message: Option<DeathMessageFn>,
}

impl Debug for DamageTypeInfo {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("DamageTypeInfo")
			.field("name", &self.name)
			.field("message_id", &self.message_id)
			.field("scaling", &self.scaling)
			.field("exhaustion", &self.exhaustion)
			.field("effects", &self.effects)
			.field("death_message_type", &self.death_message_type)
			.field("death_message", &self.death_message.is_some())
			.finish()
	}
}

impl DamageTypeInfo {
	/// A new custom type with the default values: the message ID is the path of the name, no
	/// scaling, 0.1 exhaustion and the normal hurt sound.
	///
	/// ```ignore
	/// let laser = ctx.damage_types.register(
	///     DamageTypeInfo::new("myplugin:laser")
	///         .with_effects(DamageEffects::Burning)
	///         .with_death_message(|victim, attacker| match attacker {
	///             Some(a) => TextComponent::new("").append(victim.clone()).append(" was cut by ").append(a.clone()),
	///             None => TextComponent::new("").append(victim.clone()).append(" was cut by a laser"),
	///         }),
	/// )?;
	/// ```
	pub fn new(name: impl Into<String>) -> Self {
		let name = name.into();
		let message_id = name.rsplit(':').next().unwrap_or(&name).to_string();
		Self {
			name,
			message_id,
			scaling: DamageScaling::Never,
			exhaustion: 0.1,
			effects: DamageEffects::Hurt,
			death_message_type: DeathMessageType::Default,
			death_message: None,
		}
	}

	pub fn with_message_id(mut self, message_id: impl Into<String>) -> Self {
		self.message_id = message_id.into();
		self
	}

	pub fn with_scaling(mut self, scaling: DamageScaling) -> Self {
		self.scaling = scaling;
		self
	}

	pub fn with_exhaustion(mut self, exhaustion: f32) -> Self {
		self.exhaustion = exhaustion;
		self
	}

	pub fn with_effects(mut self, effects: DamageEffects) -> Self {
		self.effects = effects;
		self
	}

	pub fn with_death_message(mut self, f: impl Fn(&TextComponent, Option<&TextComponent>) -> TextComponent + Send + Sync + 'static) -> Self {
		self.death_message = Some(Arc::new(f));
		self
	}

	/// The registry entry that the client gets.
	fn registry_entry(&self) -> Option<RegistryEntry> {
		let death_message_type = match self.death_message_type {
			DeathMessageType::Default => None,
			DeathMessageType::FallVariants => Some("fall_variants".to_string()),
			DeathMessageType::IntentionalGameDesign => Some("intentional_game_design".to_string()),
		};
		let effects = (self.effects != DamageEffects::Hurt).then(|| self.effects.as_str().to_string());
		let data = RegistryDamageType::new(death_message_type, effects, self.exhaustion, self.message_id.clone(), self.scaling.as_str().to_string());
		Some(RegistryEntry::new(self.name.parse().ok()?, Some(RegistryType::DamageType(data))))
	}

	/// The death message of `victim`. `attacker` is the attacker or the direct entity of the
	/// source, or the last attacker (`Health::last_attacker`) if the source has neither.
	/// `source_has_entity` is false if `attacker` is the last attacker.
	pub fn death_message(&self, victim: &TextComponent, attacker: Option<&TextComponent>, source_has_entity: bool) -> TextComponent {
		if let Some(f) = &self.death_message {
			return f(victim, attacker);
		}
		match (self.death_message_type, attacker) {
			(DeathMessageType::FallVariants, None) => TextComponent::translatable_with("death.fell.accident.generic", [victim.clone()]),
			(DeathMessageType::FallVariants, Some(attacker)) => TextComponent::translatable_with("death.fell.assist", [victim.clone(), attacker.clone()]),
			(DeathMessageType::IntentionalGameDesign, _) => TextComponent::translatable_with(
				format!("death.attack.{}.message", self.message_id),
				[victim.clone(), TextComponent::translatable("death.attack.badRespawnPoint.link")],
			),
			(DeathMessageType::Default, None) => TextComponent::translatable_with(format!("death.attack.{}", self.message_id), [victim.clone()]),
			(DeathMessageType::Default, Some(attacker)) => {
				let key = if source_has_entity {
					format!("death.attack.{}", self.message_id)
				} else {
					format!("death.attack.{}.player", self.message_id)
				};
				TextComponent::translatable_with(key, [victim.clone(), attacker.clone()])
			}
		}
	}
}

/// The vanilla data of the vanilla types, in protocol ID order.
fn vanilla_infos() -> &'static [DamageTypeInfo] {
	static INFOS: LazyLock<Vec<DamageTypeInfo>> = LazyLock::new(|| {
		let data: Vec<(String, RegistryDamageType)> = registry_generator::default()
			.into_iter()
			.filter_map(|p| match p {
				Packet::RegistryData(r) if r.packet.registry_id == "minecraft:damage_type" => Some(r.packet.entries),
				_ => None,
			})
			.flatten()
			.filter_map(|e| match e.data {
				Some(RegistryType::DamageType(d)) => Some((e.id.to_string(), d)),
				_ => None,
			})
			.collect();
		vanilla_names()
			.iter()
			.map(|name| {
				let mut info = DamageTypeInfo::new(*name);
				info.scaling = DamageScaling::WhenCausedByLivingNonPlayer;
				if let Some((_, d)) = data.iter().find(|(n, _)| n == name) {
					info.message_id = d.message_id.clone();
					info.scaling = DamageScaling::parse(&d.scaling);
					info.exhaustion = d.exhaustion;
					info.effects = DamageEffects::parse(d.effects.as_deref());
					info.death_message_type = match d.death_message_type.as_deref() {
						Some("fall_variants") => DeathMessageType::FallVariants,
						Some("intentional_game_design") => DeathMessageType::IntentionalGameDesign,
						_ => DeathMessageType::Default,
					};
				}
				info
			})
			.collect()
	});
	&INFOS
}

/// Why a custom damage type was not added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DamageTypeError {
	/// The server accepts players now. The clients that joined do not have a new type, so add
	/// types in `Plugin::enable`.
	Frozen,
	/// A type with this name exists.
	Duplicate(String),
	/// The name is not a valid identifier (`namespace:path`).
	InvalidName(String),
}

impl Display for DamageTypeError {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		match self {
			DamageTypeError::Frozen => write!(f, "damage types can only be added before the server accepts players (in Plugin::enable)"),
			DamageTypeError::Duplicate(name) => write!(f, "the damage type {name} exists"),
			DamageTypeError::InvalidName(name) => write!(f, "{name} is not a valid damage type name"),
		}
	}
}

impl std::error::Error for DamageTypeError {}

#[derive(Default)]
struct Registry {
	custom: Vec<DamageTypeInfo>,
	frozen: bool,
}

/// The damage types (`ctx.damage_types`): the vanilla types and the custom types of the plugins.
/// The game loop and the connection tasks share one copy: the configuration phase sends the
/// custom types to each client.
#[derive(Clone, Default)]
pub struct DamageTypes {
	inner: Arc<RwLock<Registry>>,
}

impl Debug for DamageTypes {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		let registry = self.inner.read().unwrap();
		f.debug_struct("DamageTypes").field("custom", &registry.custom.len()).field("frozen", &registry.frozen).finish()
	}
}

impl DamageTypes {
	/// Add a custom type. Do this in `Plugin::enable`: after that, the server accepts players,
	/// and the clients get the registry only once.
	pub fn register(&self, info: DamageTypeInfo) -> Result<DamageType, DamageTypeError> {
		if info.registry_entry().is_none() || !info.name.contains(':') {
			return Err(DamageTypeError::InvalidName(info.name));
		}
		if self.get(&info.name).is_some() {
			return Err(DamageTypeError::Duplicate(info.name));
		}
		let mut registry = self.inner.write().unwrap();
		if registry.frozen {
			return Err(DamageTypeError::Frozen);
		}
		registry.custom.push(info);
		Ok(DamageType((vanilla_names().len() + registry.custom.len() - 1) as i32))
	}

	/// The type with this name (vanilla or custom). A name with no namespace is a vanilla name.
	pub fn get(&self, name: &str) -> Option<DamageType> {
		DamageType::vanilla(name).or_else(|| {
			let registry = self.inner.read().unwrap();
			registry.custom.iter().position(|i| i.name == name).map(|i| DamageType((vanilla_names().len() + i) as i32))
		})
	}

	/// The data of a type. `None` for an ID that is not in the registry.
	pub fn info(&self, ty: DamageType) -> Option<DamageTypeInfo> {
		let index = usize::try_from(ty.0).ok()?;
		match vanilla_infos().get(index) {
			Some(info) => Some(info.clone()),
			None => self.inner.read().unwrap().custom.get(index - vanilla_names().len()).cloned(),
		}
	}

	/// The name of a type, for example `"minecraft:fall"`.
	pub fn name(&self, ty: DamageType) -> Option<String> {
		self.info(ty).map(|i| i.name)
	}

	/// The number of custom types.
	pub fn custom_len(&self) -> usize {
		self.inner.read().unwrap().custom.len()
	}

	/// Stop new registrations. The server does this when it starts to accept players.
	pub(crate) fn freeze(&self) {
		self.inner.write().unwrap().frozen = true;
	}

	/// The registry entries of the custom types, for the configuration phase.
	pub(crate) fn registry_entries(&self) -> Vec<(String, RegistryEntry)> {
		self.inner
			.read()
			.unwrap()
			.custom
			.iter()
			.filter_map(|i| i.registry_entry())
			.map(|e| ("minecraft:damage_type".to_string(), e))
			.collect()
	}
}

/// What damaged a player or an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct DamageSource {
	pub damage_type: DamageType,
	/// The player or entity that caused the damage (for an arrow, the shooter).
	pub attacker: Option<EntityRef>,
	/// The player or entity that hit the target (for an arrow, the arrow). For a melee attack,
	/// this is the attacker.
	pub direct: Option<EntityRef>,
	/// The position of the damage, for a source with no entity (for example an explosion of a
	/// block).
	pub position: Option<Vec3>,
}

impl DamageSource {
	/// A source with no entity and no position.
	pub fn new(damage_type: DamageType) -> Self {
		Self {
			damage_type,
			attacker: None,
			direct: None,
			position: None,
		}
	}

	/// A source where `attacker` hit the target itself (a melee attack).
	pub fn entity(damage_type: DamageType, attacker: impl Into<EntityRef>) -> Self {
		let attacker = attacker.into();
		Self {
			damage_type,
			attacker: Some(attacker),
			direct: Some(attacker),
			position: None,
		}
	}

	/// A source where `direct` (for example an arrow) hit the target, and `attacker` (for example
	/// the shooter, if there is one) caused it.
	pub fn indirect(damage_type: DamageType, direct: impl Into<EntityRef>, attacker: Option<EntityRef>) -> Self {
		Self {
			damage_type,
			attacker,
			direct: Some(direct.into()),
			position: None,
		}
	}

	pub fn with_position(mut self, position: Vec3) -> Self {
		self.position = Some(position);
		self
	}

	pub fn generic() -> Self {
		Self::new(DamageType::GENERIC)
	}

	pub fn fall() -> Self {
		Self::new(DamageType::FALL)
	}

	pub fn out_of_world() -> Self {
		Self::new(DamageType::OUT_OF_WORLD)
	}

	/// The source of `/kill`. It also damages players in creative mode.
	pub fn generic_kill() -> Self {
		Self::new(DamageType::GENERIC_KILL)
	}

	/// A melee attack of a player.
	pub fn player_attack(player: crate::player::PlayerId) -> Self {
		Self::entity(DamageType::PLAYER_ATTACK, player)
	}

	/// A melee attack of a mob.
	pub fn mob_attack(entity: crate::entity::EntityId) -> Self {
		Self::entity(DamageType::MOB_ATTACK, entity)
	}
}

/// The last damage of a player or an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct LastDamage {
	pub source: DamageSource,
	/// The damage after the `EntityDamage` listeners, with the absorption.
	pub amount: f32,
	/// The server tick of the damage (`ctx.tick`).
	pub tick: u64,
}

/// The bits of `Health::changed`.
pub(crate) const CHANGED_HEALTH: u8 = 1;
pub(crate) const CHANGED_MAX: u8 = 2;
pub(crate) const CHANGED_ABSORPTION: u8 = 4;

/// The health of a player or a living entity.
///
/// The setters change the values and send them to the clients at the end of the tick. They fire
/// no events: a health of 0 from `set` does not kill. Use `GameContext::damage`,
/// `GameContext::heal` and `GameContext::kill` for the events.
#[derive(Debug, Clone, PartialEq)]
pub struct Health {
	current: f32,
	max: f32,
	absorption: f32,
	dead: bool,
	pub(crate) death_tick: u64,
	last_damage: Option<LastDamage>,
	last_attacker: Option<(EntityRef, u64)>,
	/// The `CHANGED_*` bits that the sync pass sends.
	pub(crate) changed: u8,
}

impl Health {
	/// Full health. `max` must be more than 0 (a value that is not valid gives 20).
	pub fn new(max: f32) -> Self {
		let max = if max.is_finite() && max > 0.0 {
			max
		} else {
			20.0
		};
		Self {
			current: max,
			max,
			absorption: 0.0,
			dead: false,
			death_tick: 0,
			last_damage: None,
			last_attacker: None,
			changed: 0,
		}
	}

	/// The health (0 to `max`).
	pub fn current(&self) -> f32 {
		self.current
	}

	/// The max health (the `minecraft:max_health` attribute).
	pub fn max(&self) -> f32 {
		self.max
	}

	/// The extra health that damage removes first (the yellow hearts of a player).
	pub fn absorption(&self) -> f32 {
		self.absorption
	}

	/// True after the death (`EntityDeath` was not cancelled). A dead target takes no damage and
	/// no healing.
	pub fn is_dead(&self) -> bool {
		self.dead
	}

	/// The last damage that the target took.
	pub fn last_damage(&self) -> Option<&LastDamage> {
		self.last_damage.as_ref()
	}

	/// The last player or entity that damaged the target (the attacker of a source), and the
	/// tick of the damage.
	pub fn last_attacker(&self) -> Option<(EntityRef, u64)> {
		self.last_attacker
	}

	/// Set the health. The value is clamped to 0 and `max`.
	pub fn set(&mut self, health: f32) {
		if !health.is_finite() {
			return;
		}
		let health = health.clamp(0.0, self.max);
		if health != self.current {
			self.current = health;
			self.changed |= CHANGED_HEALTH;
		}
	}

	/// Set the max health. The health is clamped to the new max.
	pub fn set_max(&mut self, max: f32) {
		if !max.is_finite() || max <= 0.0 || max == self.max {
			return;
		}
		self.max = max;
		self.changed |= CHANGED_MAX;
		if self.current > max {
			self.current = max;
			self.changed |= CHANGED_HEALTH;
		}
	}

	pub fn set_absorption(&mut self, absorption: f32) {
		if !absorption.is_finite() {
			return;
		}
		let absorption = absorption.max(0.0);
		if absorption != self.absorption {
			self.absorption = absorption;
			self.changed |= CHANGED_ABSORPTION;
		}
	}

	/// Remove `amount` (absorption first, then health). Returns the damage that was taken.
	pub(crate) fn apply_damage(&mut self, amount: f32, source: DamageSource, tick: u64) -> f32 {
		let absorbed = amount.min(self.absorption);
		self.set_absorption(self.absorption - absorbed);
		let before = self.current;
		self.set(self.current - (amount - absorbed));
		if let Some(attacker) = source.attacker {
			self.last_attacker = Some((attacker, tick));
		}
		let taken = absorbed + (before - self.current);
		self.last_damage = Some(LastDamage {
			source,
			amount: taken,
			tick,
		});
		taken
	}

	pub(crate) fn set_dead(&mut self, tick: u64) {
		self.dead = true;
		self.death_tick = tick;
		self.set(0.0);
	}

	/// Make a dead target alive again with full health (for a respawn).
	pub fn revive(&mut self) {
		self.dead = false;
		self.last_damage = None;
		self.last_attacker = None;
		let max = self.max;
		self.set(max);
		self.set_absorption(0.0);
	}
}

impl Default for Health {
	fn default() -> Self {
		Self::new(20.0)
	}
}

impl EntityType {
	/// True for the living entity types (mobs, players, armor stands). Only living entities have
	/// health.
	pub fn is_living(self) -> bool {
		self.max_health().is_some()
	}

	/// The vanilla max health of the type (the base value of the `minecraft:max_health`
	/// attribute). A type with a random value (horses, slimes) gets a middle value. `None` for a
	/// type that is not living (items, projectiles, vehicles, displays).
	pub fn max_health(self) -> Option<f32> {
		let name = self.name().trim_start_matches("minecraft:");
		if name.ends_with("_boat") || name.ends_with("_raft") || name.ends_with("minecart") {
			return None;
		}
		let health = match name {
			"area_effect_cloud"
			| "arrow"
			| "spectral_arrow"
			| "trident"
			| "breeze_wind_charge"
			| "wind_charge"
			| "block_display"
			| "item_display"
			| "text_display"
			| "interaction"
			| "dragon_fireball"
			| "fireball"
			| "small_fireball"
			| "wither_skull"
			| "egg"
			| "ender_pearl"
			| "end_crystal"
			| "evoker_fangs"
			| "experience_bottle"
			| "experience_orb"
			| "eye_of_ender"
			| "falling_block"
			| "firework_rocket"
			| "glow_item_frame"
			| "item_frame"
			| "item"
			| "leash_knot"
			| "lightning_bolt"
			| "llama_spit"
			| "marker"
			| "ominous_item_spawner"
			| "painting"
			| "splash_potion"
			| "lingering_potion"
			| "shulker_bullet"
			| "snowball"
			| "tnt"
			| "fishing_bobber"
			| "cushion" => return None,
			"chicken" | "snow_golem" => 4.0,
			"cod" | "salmon" | "pufferfish" | "tropical_fish" | "rabbit" => 3.0,
			"creaking" | "magma_cube" | "slime" => 1.0,
			"bat" | "parrot" | "tadpole" => 6.0,
			"sheep" | "endermite" | "silverfish" | "wolf" => 8.0,
			"bee" | "cat" | "cow" | "mooshroom" | "dolphin" | "fox" | "frog" | "ghast" | "glow_squid" | "goat" | "ocelot" | "pig" | "squid" => 10.0,
			"armadillo" | "cave_spider" | "copper_golem" => 12.0,
			"axolotl" | "sniffer" | "vex" => 14.0,
			"skeleton_horse" | "zombie_horse" | "nautilus" | "zombie_nautilus" => 15.0,
			"bogged" | "parched" | "piglin" | "spider" => 16.0,
			"evoker" | "pillager" | "vindicator" => 24.0,
			"witch" => 26.0,
			"breeze" | "guardian" | "polar_bear" | "shulker" | "turtle" => 30.0,
			"camel" | "camel_husk" | "illusioner" => 32.0,
			"enderman" | "hoglin" | "zoglin" => 40.0,
			"piglin_brute" => 50.0,
			"elder_guardian" => 80.0,
			"giant" | "iron_golem" | "ravager" => 100.0,
			"ender_dragon" => 200.0,
			"wither" => 300.0,
			"warden" => 500.0,
			_ => 20.0,
		};
		Some(health)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vanilla_constants_match_the_registry() {
		let pairs = [
			(DamageType::ARROW, "arrow"),
			(DamageType::FALL, "fall"),
			(DamageType::GENERIC, "generic"),
			(DamageType::GENERIC_KILL, "generic_kill"),
			(DamageType::LAVA, "lava"),
			(DamageType::MOB_ATTACK, "mob_attack"),
			(DamageType::OUT_OF_WORLD, "out_of_world"),
			(DamageType::PLAYER_ATTACK, "player_attack"),
			(DamageType::STING, "sting"),
			(DamageType::SULFUR_CUBE_HOT, "sulfur_cube_hot"),
			(DamageType::SWEET_BERRY_BUSH, "sweet_berry_bush"),
			(DamageType::WITHER_SKULL, "wither_skull"),
		];
		for (ty, name) in pairs {
			assert_eq!(DamageType::vanilla(name), Some(ty), "{name}");
		}
		assert_eq!(vanilla_names().len(), 51, "a new vanilla type moves the constants: check them");
		assert_eq!(DamageType::vanilla("nothing"), None);
	}

	#[test]
	fn vanilla_infos_and_tags() {
		let types = DamageTypes::default();
		let fall = types.info(DamageType::FALL).unwrap();
		assert_eq!(fall.name, "minecraft:fall");
		assert_eq!(fall.death_message_type, DeathMessageType::FallVariants);
		assert_eq!(types.info(DamageType::IN_FIRE).unwrap().effects, DamageEffects::Burning);
		assert_eq!(types.info(DamageType::PLAYER_ATTACK).unwrap().message_id, "player");
		assert_eq!(types.info(DamageType::SULFUR_CUBE_HOT).unwrap().message_id, "sulfurCubeHot");
		assert!(DamageType::OUT_OF_WORLD.bypasses_invulnerability());
		assert!(DamageType::GENERIC_KILL.bypasses_invulnerability());
		assert!(!DamageType::FALL.bypasses_invulnerability());
		assert!(DamageType::LAVA.is_in_tag("minecraft:is_fire"));
		assert!(DamageType::FALL.is_in_tag("is_fall"));
	}

	#[test]
	fn custom_types() {
		let types = DamageTypes::default();
		let laser = types.register(DamageTypeInfo::new("test:laser").with_death_message(|v, _| v.clone())).unwrap();
		assert_eq!(laser.id(), 51);
		assert!(!laser.is_vanilla());
		assert_eq!(types.get("test:laser"), Some(laser));
		assert_eq!(types.get("fall"), Some(DamageType::FALL));
		assert_eq!(types.register(DamageTypeInfo::new("test:laser")), Err(DamageTypeError::Duplicate("test:laser".into())));
		assert!(matches!(types.register(DamageTypeInfo::new("no namespace")), Err(DamageTypeError::InvalidName(_))));
		let entries = types.registry_entries();
		assert_eq!(entries.len(), 1);
		assert_eq!(entries[0].1.id.to_string(), "test:laser");
		assert!(entries[0].1.data.is_some());

		types.freeze();
		assert_eq!(types.register(DamageTypeInfo::new("test:late")), Err(DamageTypeError::Frozen));
	}

	#[test]
	fn death_messages() {
		let types = DamageTypes::default();
		let victim = TextComponent::new("Steve");
		let attacker = TextComponent::new("Alex");
		let msg = |ty, attacker: Option<&TextComponent>, has| format!("{:?}", types.info(ty).unwrap().death_message(&victim, attacker, has));
		assert!(msg(DamageType::FALL, None, false).contains("death.fell.accident.generic"));
		assert!(msg(DamageType::PLAYER_ATTACK, Some(&attacker), true).contains("\"death.attack.player\""));
		assert!(msg(DamageType::LAVA, Some(&attacker), false).contains("death.attack.lava.player"));
		assert!(msg(DamageType::GENERIC, None, false).contains("death.attack.generic"));
	}

	#[test]
	fn health_values() {
		let mut h = Health::new(20.0);
		h.set_absorption(4.0);
		h.changed = 0;
		let taken = h.apply_damage(6.0, DamageSource::generic(), 7);
		assert_eq!((taken, h.current(), h.absorption()), (6.0, 18.0, 0.0));
		assert_eq!(h.changed, CHANGED_HEALTH | CHANGED_ABSORPTION);
		assert_eq!(h.last_damage().unwrap().tick, 7);
		assert_eq!(h.apply_damage(100.0, DamageSource::generic(), 8), 18.0);
		assert_eq!(h.current(), 0.0);
		h.set_max(10.0);
		h.set(50.0);
		assert_eq!(h.current(), 10.0);
		h.set(f32::NAN);
		assert_eq!(h.current(), 10.0);
	}

	#[test]
	fn living_types() {
		assert_eq!(EntityType::from_name("zombie").unwrap().max_health(), Some(20.0));
		assert_eq!(EntityType::from_name("iron_golem").unwrap().max_health(), Some(100.0));
		assert_eq!(EntityType::player().max_health(), Some(20.0));
		assert!(!EntityType::from_name("item").unwrap().is_living());
		assert!(!EntityType::from_name("oak_boat").unwrap().is_living());
		assert!(!EntityType::from_name("chest_minecart").unwrap().is_living());
		assert!(EntityType::from_name("armor_stand").unwrap().is_living());
	}
}
