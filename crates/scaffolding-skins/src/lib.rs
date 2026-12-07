//! Skins for Scaffolding: put any skin on any player, or on any entity of the `player` type (an
//! NPC).
//!
//! The core sends the skins (`Player::set_skin`, `Entity::set_skin`, `EntityProfile`). This crate
//! gets the skins and gives the tools around them:
//!
//! - `fetch_by_name`, `fetch_by_uuid`: the signed skin of a Mojang account.
//! - `from_texture_url`: an unsigned skin from a `textures.minecraft.net` URL.
//! - `set_skin`: put a skin on a player or an NPC (one function for both).
//! - `set_skin_from_account`: get the skin of an account and put it on a player or an NPC when it
//!   arrives.
//! - `SkinsPlugin`: the `/skin` command, saved skin choices, and the Mojang skins for players on
//!   an offline-mode server.
//!
//! ```ignore
//! // An NPC with the skin of an account.
//! let npc = ctx.spawn_entity(instance, Entity::new(EntityType::player(), position)
//!     .with_profile(EntityProfile::new("Guide")))?;
//! scaffolding::skins::set_skin_from_account(ctx, npc, "Notch", |_, _| {});
//! ```

pub mod source;

pub use source::{SkinCache, fetch_by_name, fetch_by_uuid, from_texture_url, texture_url};

use log::info;
use scaffolding_core::command::{ArgumentType, CommandContext, CommandResult, argument, literal};
use scaffolding_core::event::{PlayerJoin, PlayerPreJoin};
use scaffolding_core::network::auth::{BoxFuture, ProfileFilter};
use scaffolding_core::network::login::GameProfile;
use scaffolding_core::player::store::SavedAttachment;
use scaffolding_core::sandstone::protocol_types::datatypes::nbt::NbtTag;
use scaffolding_core::skin::TEXTURES;
use scaffolding_core::{CommandSender, EntityRef, EntityType, GameContext, PlayerId, Plugin, Skin, TaskId, TextColor, TextComponent};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

/// Put a skin on a player or on an entity of the `player` type. `None` gives the default skin.
/// All clients see the change at the end of the tick. Returns false if the target does not
/// exist or is an entity of another type.
pub fn set_skin(ctx: &mut GameContext, target: impl Into<EntityRef>, skin: Option<Skin>) -> bool {
	match target.into() {
		EntityRef::Player(id) => match ctx.players.get_mut(id) {
			Some(p) => {
				p.set_skin(skin);
				true
			}
			None => false,
		},
		EntityRef::Entity(id) => match ctx.entities.get_mut(id) {
			Some(e) if e.entity_type() == EntityType::player() => {
				e.set_skin(skin);
				true
			}
			_ => false,
		},
	}
}

/// The skin of a player or of an entity of the `player` type.
pub fn skin_of(ctx: &GameContext, target: impl Into<EntityRef>) -> Option<Skin> {
	match target.into() {
		EntityRef::Player(id) => ctx.players.get(id)?.skin(),
		EntityRef::Entity(id) => ctx.entities.get(id)?.skin(),
	}
}

/// Get the skin of the Mojang account `account` and put it on `target` when it arrives. `then`
/// runs on the game loop with the skin, or with an error text. It uses the `SkinCache` of
/// `SkinsPlugin` if the plugin is there.
pub fn set_skin_from_account(ctx: &mut GameContext, target: impl Into<EntityRef>, account: impl Into<String>, then: impl FnOnce(&mut GameContext, Result<Skin, String>) + Send + 'static) -> TaskId {
	let target = target.into();
	let account = account.into();
	let cache = ctx.resources.get::<SkinCache>().cloned();
	ctx.scheduler.spawn_async_then(
		async move {
			let skin = match cache {
				Some(cache) => cache.get(&account).await,
				None => fetch_by_name(&account).await.ok(),
			};
			skin.ok_or_else(|| format!("No skin found for the account {account}"))
		},
		move |ctx, result| {
			let result = result.and_then(|skin| {
				if set_skin(ctx, target, Some(skin.clone())) {
					Ok(skin)
				} else {
					Err("The target is gone".to_string())
				}
			});
			then(ctx, result);
		},
	)
}

/// The skin that a player chose with `/skin set`. The player store saves it, so the player has
/// it again at the next join.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenSkin {
	/// The account that the skin came from.
	pub account: String,
	pub value: String,
	pub signature: Option<String>,
}

impl ChosenSkin {
	pub fn skin(&self) -> Skin {
		Skin::new(self.value.clone(), self.signature.clone())
	}
}

impl SavedAttachment for ChosenSkin {
	const KEY: &'static str = "scaffolding-skins:skin";

	fn to_nbt(&self) -> NbtTag {
		NbtTag::String(serde_json::to_string(self).expect("a plain struct"))
	}

	fn from_nbt(tag: &NbtTag) -> anyhow::Result<Self> {
		match tag {
			NbtTag::String(json) => Ok(serde_json::from_str(json)?),
			_ => anyhow::bail!("not a string"),
		}
	}
}

/// The skin that the player had at login (from Mojang, or none), so `/skin reset` can put it
/// back.
#[derive(Debug, Clone)]
pub struct OriginalSkin(pub Option<Skin>);

/// Gives the Mojang skin of the same name to each player with no skin (offline mode).
struct OfflineSkins {
	cache: SkinCache,
	timeout: Duration,
}

impl ProfileFilter for OfflineSkins {
	fn filter(&self, mut profile: GameProfile) -> BoxFuture<'static, GameProfile> {
		let (cache, timeout) = (self.cache.clone(), self.timeout);
		Box::pin(async move {
			if profile.property(TEXTURES).is_some() {
				return profile;
			}
			// The player waits, so do not wait long for Mojang.
			if let Ok(Some(skin)) = tokio::time::timeout(timeout, cache.get(&profile.name)).await {
				profile.properties.push(skin.to_property());
			}
			profile
		})
	}
}

/// The `/skin` command, saved skin choices, and Mojang skins for offline-mode players.
///
/// - `/skin set <account>`: use the skin of a Mojang account (everyone, by default).
/// - `/skin set <account> <player>`: change the skin of another player (level 2).
/// - `/skin reset [player]`: go back to the skin from the login.
pub struct SkinsPlugin {
	offline_skins: bool,
	login_timeout: Duration,
	cache_ttl: Duration,
	own_level: u8,
	others_level: u8,
}

impl Default for SkinsPlugin {
	fn default() -> Self {
		Self::new()
	}
}

impl SkinsPlugin {
	pub fn new() -> Self {
		Self {
			offline_skins: true,
			login_timeout: Duration::from_secs(3),
			cache_ttl: Duration::from_secs(30 * 60),
			own_level: 0,
			others_level: 2,
		}
	}

	/// Give each player with no skin the skin of the Mojang account with the same name, at login
	/// (on by default). In online mode, all players have a skin from Mojang, so this does
	/// nothing.
	pub fn offline_skins(mut self, enabled: bool) -> Self {
		self.offline_skins = enabled;
		self
	}

	/// The longest wait for Mojang during a login (3 seconds by default). After it, the player
	/// joins with no skin.
	pub fn login_timeout(mut self, timeout: Duration) -> Self {
		self.login_timeout = timeout;
		self
	}

	/// How long the cache keeps a skin (30 minutes by default).
	pub fn cache_ttl(mut self, ttl: Duration) -> Self {
		self.cache_ttl = ttl;
		self
	}

	/// The permission levels to change the own skin (0 by default) and the skin of another
	/// player (2 by default).
	pub fn permission_levels(mut self, own: u8, others: u8) -> Self {
		self.own_level = own;
		self.others_level = others;
		self
	}
}

impl Plugin for SkinsPlugin {
	fn name(&self) -> &str {
		"skins"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let cache = SkinCache::new(self.cache_ttl);
		ctx.resources.insert(cache.clone());
		ctx.saved_attachments.register::<ChosenSkin>();
		if self.offline_skins {
			ctx.login.add_profile_filter(OfflineSkins {
				cache,
				timeout: self.login_timeout,
			});
		}

		// A saved choice goes in the profile before the join, so the player joins with it and
		// needs no Respawn. Keep the skin from the login for `/skin reset`.
		let originals: Arc<Mutex<HashMap<Uuid, Option<Skin>>>> = Arc::default();
		let pending = originals.clone();
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			let original = Skin::from_properties(&e.profile.properties);
			pending.lock().unwrap().insert(e.profile.uuid, original);
			let chosen = e
				.saved
				.as_ref()
				.and_then(|s| s.attachments.iter().find(|(k, _)| *k == ChosenSkin::KEY).map(|(_, tag)| ChosenSkin::from_nbt(tag)));
			if let Some(Ok(chosen)) = chosen {
				e.profile.properties.retain(|p| p.name != TEXTURES);
				e.profile.properties.push(chosen.skin().to_property());
			}
		});
		ctx.events.on(move |ctx, e: &mut PlayerJoin| {
			let Some(p) = ctx.players.get_mut(e.player) else { return };
			let original = originals.lock().unwrap().remove(&p.uuid).unwrap_or_else(|| p.skin());
			p.attach(OriginalSkin(original));
		});

		register_command(ctx, self.own_level, self.others_level);
	}
}

fn set_command(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
	let account = cmd.args.string("account").expect("checked by the parse").to_string();
	let name = ctx.players.get(target).ok_or("The player is not online")?.name.clone();
	let sender = cmd.sender;
	cmd.reply(ctx, TextComponent::new(format!("Getting the skin of {account}...")).color(TextColor::Gray));
	let chosen_account = account.clone();
	set_skin_from_account(ctx, target, account, move |ctx, result| match result {
		Ok(skin) => {
			if let Some(p) = ctx.players.get_mut(target) {
				p.attach(ChosenSkin {
					account: chosen_account.clone(),
					value: skin.value,
					signature: skin.signature,
				});
			}
			if sender != CommandSender::Player(target) {
				info!("{} set the skin of {name} to {chosen_account}", sender.name(ctx));
			}
			ctx.send_to(sender, format!("Set the skin of {name} to the skin of {chosen_account}"));
		}
		Err(e) => ctx.send_to(sender, TextComponent::new(e).color(TextColor::Red)),
	});
	Ok(())
}

fn reset_command(ctx: &mut GameContext, cmd: &CommandContext, target: PlayerId) -> CommandResult {
	let player = ctx.players.get_mut(target).ok_or("The player is not online")?;
	player.detach::<ChosenSkin>();
	let original = player.get::<OriginalSkin>().and_then(|o| o.0.clone());
	player.set_skin(original);
	let name = player.name.clone();
	cmd.reply(ctx, format!("Reset the skin of {name}"));
	Ok(())
}

fn register_command(ctx: &mut GameContext, own_level: u8, others_level: u8) {
	ctx.commands.register(
		literal("skin")
			.permission(own_level)
			.then(
				literal("set").then(
					argument("account", ArgumentType::Word)
						.suggests(|ctx, _, _| ctx.players.values().map(|p| p.name.clone()).collect())
						.executes(|ctx, cmd| {
							let target = cmd.player()?;
							set_command(ctx, cmd, target)
						})
						.then(argument("target", ArgumentType::Player).permission(others_level).executes(|ctx, cmd| {
							let target = cmd.args.player("target").expect("checked by the parse");
							set_command(ctx, cmd, target)
						})),
				),
			)
			.then(
				literal("reset")
					.executes(|ctx, cmd| {
						let target = cmd.player()?;
						reset_command(ctx, cmd, target)
					})
					.then(argument("target", ArgumentType::Player).permission(others_level).executes(|ctx, cmd| {
						let target = cmd.args.player("target").expect("checked by the parse");
						reset_command(ctx, cmd, target)
					})),
			),
	);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn chosen_skin_round_trip() {
		let chosen = ChosenSkin {
			account: "Notch".into(),
			value: "v".into(),
			signature: Some("s".into()),
		};
		assert_eq!(ChosenSkin::from_nbt(&chosen.to_nbt()).unwrap(), chosen);
		assert!(ChosenSkin::from_nbt(&NbtTag::Int(1)).is_err());
	}

	#[tokio::test]
	async fn offline_filter_keeps_an_existing_skin() {
		let cache = SkinCache::new(Duration::from_secs(60));
		let filter = OfflineSkins {
			cache: cache.clone(),
			timeout: Duration::from_secs(1),
		};
		let mut profile = GameProfile::offline("Notch");
		profile.properties.push(Skin::new("mine", None).to_property());
		let out = filter.filter(profile.clone()).await;
		assert_eq!(out, profile);
	}

	#[tokio::test]
	async fn offline_filter_uses_the_cache() {
		let cache = SkinCache::new(Duration::from_secs(60));
		cache.insert("Steve", Some(Skin::new("cached", Some("sig".into()))));
		let filter = OfflineSkins {
			cache,
			timeout: Duration::from_secs(1),
		};
		let out = filter.filter(GameProfile::offline("Steve")).await;
		assert_eq!(Skin::from_properties(&out.properties), Some(Skin::new("cached", Some("sig".into()))));
	}
}
