//! Fake player NPCs: entities of the `player` type with a name, a skin and a click handler.
//! Lobbies use them as menus.
//!
//! `PlayerNpc` is a builder. It makes an `Entity` with:
//!
//! - an `EntityProfile`: the name tag above the head (at most 16 characters; legacy `§` color
//!   codes work), the skin, and if the NPC shows in the player list (no, by default),
//! - an `AiBehavior`: it looks at the nearest player by default, and it can use all the AI
//!   goals (for example `RandomStroll` or `Follow`),
//! - physics that other entities cannot push,
//! - invulnerability (see `Entity::set_invulnerable`), so that PvP plugins and mobs do not hurt
//!   it,
//! - a click handler for right and left clicks, called once for each click.
//!
//! ```ignore
//! let npc = PlayerNpc::new("§6Shop", Vec3::new(0.5, 64.0, 4.5))
//!     .rotation(180.0, 0.0)
//!     .skin(skin)
//!     .opens_menu(|_, _, _| Menu::chest(3, "Shop").read_only())
//!     .spawn(ctx, instance);
//! // Or a skin from a Mojang account, with the `endstone-skins` crate:
//! endstone_skins::set_skin_from_account(ctx, npc.unwrap(), "Notch", |_, _| {});
//! ```

use crate::entity::ai::goals::LookAtPlayer;
use crate::entity::ai::{AiBehavior, Goal};
use crate::entity::physics::Physics;
use crate::entity::{Entity, EntityId, EntityType, PerViewerFacing};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::inventory::Menu;
use crate::player::{Hand, PlayerId, Vec3};
use crate::skin::{EntityProfile, Skin};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The default range in blocks in which an NPC looks at players.
pub const DEFAULT_LOOK_RANGE: f64 = 8.0;
/// The default time in ticks between two clicks of the same player that the NPC accepts.
pub const DEFAULT_CLICK_COOLDOWN: u64 = 4;

/// How an NPC turns its head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NpcLook {
	/// It keeps the rotation of the spawn (or the rotation that its goals give).
	Fixed,
	/// It looks at the nearest player in the range, with the `LookAtPlayer` goal. The body turns
	/// when the head cannot turn more. All viewers see the same head. When no player is in
	/// range, it turns back to its spawn rotation.
	NearestPlayer(f64),
	/// Each viewer in the range sees the NPC look at itself (see `PerViewerFacing`). The server
	/// does not turn the NPC.
	EachViewer(f64),
}

/// The mouse button of a click on an NPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcClickKind {
	/// A right click (interact).
	Right,
	/// A left click (attack).
	Left,
}

/// A click on an NPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcClick {
	/// The NPC.
	pub npc: EntityId,
	/// The player that clicked.
	pub player: PlayerId,
	pub kind: NpcClickKind,
}

type ClickHandler = Box<dyn FnMut(&mut GameContext, NpcClick) + Send>;

/// A builder for a fake player NPC. See the module documentation.
pub struct PlayerNpc {
	profile: EntityProfile,
	position: Vec3,
	rotation: (f32, f32),
	look: NpcLook,
	ai: AiBehavior,
	invulnerable: bool,
	click_cooldown: u64,
	on_click: Option<ClickHandler>,
}

impl PlayerNpc {
	/// An NPC with a name tag and the default skin, at a position. It does not show in the
	/// player list, it looks at the nearest player in 8 blocks, and it is invulnerable.
	pub fn new(name: impl Into<String>, position: Vec3) -> Self {
		Self {
			profile: EntityProfile::new(name),
			position,
			rotation: (0.0, 0.0),
			look: NpcLook::NearestPlayer(DEFAULT_LOOK_RANGE),
			ai: AiBehavior::new(EntityType::player()),
			invulnerable: true,
			click_cooldown: DEFAULT_CLICK_COOLDOWN,
			on_click: None,
		}
	}

	/// The skin (see `Skin`). A skin that is not signed shows only if its URL is on
	/// `textures.minecraft.net`.
	pub fn skin(mut self, skin: Skin) -> Self {
		self.profile = self.profile.with_skin(skin);
		self
	}

	/// Show the NPC in the player list (tab). The default is false.
	pub fn listed(mut self, listed: bool) -> Self {
		self.profile = self.profile.listed(listed);
		self
	}

	/// The spawn rotation in degrees. With `NpcLook::NearestPlayer`, the NPC turns back to it
	/// when no player is in range.
	pub fn rotation(mut self, yaw: f32, pitch: f32) -> Self {
		self.rotation = (yaw, pitch);
		self
	}

	/// How the NPC turns its head (see `NpcLook`).
	pub fn look(mut self, look: NpcLook) -> Self {
		self.look = look;
		self
	}

	/// Add an AI goal (see `AiBehavior::goal`). For example, `RandomStroll` makes the NPC walk
	/// about. With `NpcLook::NearestPlayer`, the look goal has the priority 10, so give the
	/// goals that must win a lower number.
	pub fn goal<G: Goal>(mut self, priority: i32, goal: G) -> Self {
		self.ai.add_goal(priority, goal);
		self
	}

	/// Change the AI (for example the movement speed) before the NPC spawns.
	pub fn ai(mut self, f: impl FnOnce(AiBehavior) -> AiBehavior) -> Self {
		self.ai = f(self.ai);
		self
	}

	/// If false, the NPC takes damage like other living entities. The default is true.
	pub fn invulnerable(mut self, invulnerable: bool) -> Self {
		self.invulnerable = invulnerable;
		self
	}

	/// The time in ticks between two clicks of the same player that the NPC accepts. The
	/// default is 4, so a right click that gives two packets runs the handler once.
	pub fn click_cooldown(mut self, ticks: u64) -> Self {
		self.click_cooldown = ticks;
		self
	}

	/// Run `handler` when a player right-clicks or left-clicks the NPC. The NPC accepts the
	/// main hand only (the vanilla client sends one right click for each hand), and one click
	/// from each player in the click cooldown.
	pub fn on_click(mut self, handler: impl FnMut(&mut GameContext, NpcClick) + Send + 'static) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Open the menu that `menu` makes when a player clicks the NPC (right or left). `menu` can
	/// give `None` to open nothing.
	pub fn opens_menu(self, mut menu: impl FnMut(&mut GameContext, EntityId, PlayerId) -> Option<Menu> + Send + 'static) -> Self {
		self.on_click(move |ctx, click| {
			if let Some(m) = menu(ctx, click.npc, click.player) {
				ctx.open_menu(click.player, m);
			}
		})
	}

	/// Make the entity. Spawn it with `GameContext::spawn_entity`, or use `spawn`.
	pub fn build(self) -> Entity {
		let ty = EntityType::player();
		let (yaw, pitch) = self.rotation;
		let mut ai = self.ai;
		match self.look {
			NpcLook::NearestPlayer(range) => ai.add_goal(10, LookAtPlayer::always(range).with_body_turn().with_spawn_snapback()),
			NpcLook::Fixed | NpcLook::EachViewer(_) => {}
		}
		if let Some(handler) = self.on_click {
			let clicks = Arc::new(Mutex::new(Clicks {
				handler,
				cooldown: self.click_cooldown,
				last: HashMap::new(),
			}));
			let right = clicks.clone();
			ai = ai
				.on_interact(move |ctx, npc, player, hand| {
					if hand == Hand::Main {
						right.lock().expect("not poisoned").click(ctx, npc, player, NpcClickKind::Right);
					}
				})
				.on_attack(move |ctx, npc, player| clicks.lock().expect("not poisoned").click(ctx, npc, player, NpcClickKind::Left));
		}
		let mut entity = Entity::new(ty, self.position)
			.with_rotation(yaw, pitch)
			.with_profile(self.profile)
			.with_invulnerable(self.invulnerable)
			.with_physics(Physics::for_type(ty).with_pushable(false));
		if let NpcLook::EachViewer(range) = self.look {
			entity = entity.with_per_viewer_facing(PerViewerFacing::new(range));
		}
		entity.with_ai(ai)
	}

	/// Make the entity and spawn it in `instance`. `None` if the instance does not exist.
	pub fn spawn(self, ctx: &mut GameContext, instance: InstanceId) -> Option<EntityId> {
		ctx.spawn_entity(instance, self.build())
	}
}

/// The click handler and the last click tick of each player.
struct Clicks {
	handler: ClickHandler,
	cooldown: u64,
	last: HashMap<PlayerId, u64>,
}

impl Clicks {
	fn click(&mut self, ctx: &mut GameContext, npc: EntityId, player: PlayerId, kind: NpcClickKind) {
		let now = ctx.tick;
		if self.last.get(&player).is_some_and(|t| now < t + self.cooldown) {
			return;
		}
		// Players that left do not stay in the map.
		if self.last.len() > 64 {
			self.last.retain(|p, _| ctx.players.get(*p).is_some());
		}
		self.last.insert(player, now);
		(self.handler)(
			ctx,
			NpcClick {
				npc,
				player,
				kind,
			},
		);
	}
}

#[cfg(test)]
mod tests;
