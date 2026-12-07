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
//! - a click handler for right and left clicks, called once for each click,
//! - a name tag (`NpcNameTag`): the profile name, the profile name with the prefix, suffix and
//!   color of a team, no name tag, or a text display above the head with any text (more than 16
//!   characters, more lines, all colors). `spawn` sets up the team and the display;
//!   `set_name_tag` changes the name tag later.
//!
//! ```ignore
//! let npc = PlayerNpc::new("§6Shop", Vec3::new(0.5, 64.0, 4.5))
//!     .rotation(180.0, 0.0)
//!     .skin(skin)
//!     .opens_menu(|_, _, _| Menu::chest(3, "Shop").read_only())
//!     .spawn(ctx, instance);
//! // Or a skin from a Mojang account, with the `scaffolding-skins` crate:
//! scaffolding::skins::set_skin_from_account(ctx, npc.unwrap(), "Notch", |_, _| {});
//! ```

use crate::entity::ai::goals::LookAtPlayer;
use crate::entity::ai::{AiBehavior, Goal};
use crate::entity::display::TextDisplay;
use crate::entity::physics::Physics;
use crate::entity::{Entity, EntityBehavior, EntityId, EntityRef, EntityType, PerViewerFacing};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::inventory::Menu;
use crate::player::{Hand, PlayerId, Vec3};
use crate::skin::{EntityProfile, Skin};
use crate::text::TextComponent;
use crate::ui::team::{NameTagVisibility, Team};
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

/// How the name of an NPC shows above its head. The client shows the name tag of a player entity
/// from its profile name and the team of that name, so the team options use `ctx.teams` with
/// the profile name as the member. NPCs with the same profile name (and a real player with that
/// name) share the team.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum NpcNameTag {
	/// The profile name (at most 16 characters). The default.
	#[default]
	Profile,
	/// The profile name with the prefix, the suffix and the color of a team. The team gets the
	/// name `npc:<profile name>`.
	Team(Box<Team>),
	/// No name tag.
	Hidden,
	/// A text display that rides on the NPC, with the profile name hidden. Use
	/// `NpcNameTag::text` for the default display.
	Display(Box<TextDisplay>),
}

impl NpcNameTag {
	/// A text display a little above the head, with any text. Use a line break for more lines.
	pub fn text(text: impl Into<TextComponent>) -> Self {
		NpcNameTag::Display(Box::new(TextDisplay::new(text).translation(0.0, 0.1, 0.0)))
	}

	/// The profile name with a prefix and a suffix (each can have colors).
	pub fn prefixed(prefix: impl Into<TextComponent>, suffix: impl Into<TextComponent>) -> Self {
		NpcNameTag::Team(Box::new(Team::new().prefix(prefix).suffix(suffix)))
	}
}

/// The text display of an NPC name tag (an attachment on the NPC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcNameDisplay(pub EntityId);

/// The behavior of the name tag display: it moves with the NPC (the clients show it on the NPC,
/// and the server keeps it at the same place for the view range), and it goes away with the NPC.
struct FollowNpc(EntityId);

impl EntityBehavior for FollowNpc {
	fn tick(&mut self, ctx: &mut GameContext, entity: EntityId) {
		let rides = ctx.entities.get(entity).and_then(|e| e.vehicle()) == Some(EntityRef::Entity(self.0));
		let Some(position) = ctx.entities.get(self.0).filter(|_| rides).map(|npc| npc.position()) else {
			ctx.remove_entity(entity);
			return;
		};
		if let Some(e) = ctx.entities.get_mut(entity) {
			e.set_position(position);
		}
	}
}

/// The team name of an NPC name tag.
fn team_name(profile_name: &str) -> String {
	format!("npc:{profile_name}")
}

/// Change the name tag of an NPC (a `player` entity with a profile). Returns false if the entity
/// does not exist or has no profile. See `NpcNameTag`.
pub fn set_name_tag(ctx: &mut GameContext, npc: EntityId, tag: NpcNameTag) -> bool {
	let Some(e) = ctx.entities.get_mut(npc) else { return false };
	let Some(name) = e.profile().map(|p| p.name.clone()) else { return false };
	let (instance, position) = (e.instance(), e.position());
	let old_display = e.get::<NpcNameDisplay>().copied();
	let team = team_name(&name);
	match &tag {
		NpcNameTag::Profile => {
			if ctx.teams.team_of(&name) == Some(team.as_str()) {
				ctx.teams.remove(&team);
			}
		}
		NpcNameTag::Team(t) => {
			ctx.teams.add(team.clone(), (**t).clone());
			ctx.teams.add_member(&team, name.clone());
		}
		NpcNameTag::Hidden | NpcNameTag::Display(_) => {
			ctx.teams.add(team.clone(), Team::new().name_tags(NameTagVisibility::Never));
			ctx.teams.add_member(&team, name.clone());
		}
	}
	match tag {
		NpcNameTag::Display(display) => {
			if let Some(NpcNameDisplay(id)) = old_display
				&& let Some(d) = ctx.entities.get_mut(id)
			{
				crate::entity::display::set_text(d, display.text.clone());
				return true;
			}
			let entity = display.entity(position).with_behavior(FollowNpc(npc));
			if let Some(id) = ctx.spawn_entity(instance, entity) {
				ctx.mount(npc, id);
				if let Some(e) = ctx.entities.get_mut(npc) {
					e.attach(NpcNameDisplay(id));
				}
			}
		}
		_ => {
			if let Some(NpcNameDisplay(id)) = old_display {
				ctx.remove_entity(id);
				if let Some(e) = ctx.entities.get_mut(npc) {
					e.detach::<NpcNameDisplay>();
				}
			}
		}
	}
	true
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
	name_tag: NpcNameTag,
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
			name_tag: NpcNameTag::Profile,
		}
	}

	/// How the name shows above the head (see `NpcNameTag`). `spawn` sets it up; with `build`,
	/// call `set_name_tag` after the spawn.
	pub fn name_tag(mut self, tag: NpcNameTag) -> Self {
		self.name_tag = tag;
		self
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

	/// Make the entity and spawn it in `instance`, with its name tag. `None` if the instance
	/// does not exist.
	pub fn spawn(mut self, ctx: &mut GameContext, instance: InstanceId) -> Option<EntityId> {
		let tag = std::mem::take(&mut self.name_tag);
		let id = ctx.spawn_entity(instance, self.build())?;
		if tag != NpcNameTag::Profile {
			set_name_tag(ctx, id, tag);
		}
		Some(id)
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
