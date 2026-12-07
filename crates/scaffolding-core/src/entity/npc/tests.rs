use super::*;
use crate::entity::EntityRef;
use crate::entity::ai::{is_attackable, wrap_degrees, yaw_of};
use crate::entity::damage::{DamageSource, DamageType};
use crate::entity::path::tests::{at, world};
use crate::inventory::MenuKind;
use crate::player::gamemode::GameMode;
use crate::testing::{self, TestClient};
use sandstone::protocol::packets::packet_parts::InteractHand;
use sandstone::protocol::packets::{AttackPacket, InteractPacket, Packet};
use sandstone::protocol_types::datatypes::internal_types::LpVec3;
use sandstone::protocol_types::datatypes::var_types::VarInt;

fn context() -> (GameContext, InstanceId) {
	let mut ctx = testing::context();
	let instance = ctx.instances.add(world());
	(ctx, instance)
}

fn player(ctx: &mut GameContext, instance: InstanceId, position: Vec3) -> (PlayerId, TestClient) {
	testing::add_player(ctx, "Steve", instance, position, GameMode::Survival)
}

fn run(ctx: &mut GameContext, ticks: usize) {
	for _ in 0..ticks {
		testing::tick(ctx);
	}
}

fn interact(ctx: &mut GameContext, player: PlayerId, npc: EntityId, hand: InteractHand) {
	let id = ctx.entities.get(npc).unwrap().network_id();
	testing::receive(
		ctx,
		player,
		Packet::Interact(InteractPacket::new(
			VarInt(id),
			hand,
			LpVec3 {
				x: 0.0,
				y: 1.0,
				z: 0.0,
			},
			false,
		)),
	);
}

fn attack(ctx: &mut GameContext, player: PlayerId, npc: EntityId) {
	let id = ctx.entities.get(npc).unwrap().network_id();
	testing::receive(ctx, player, Packet::Attack(AttackPacket::new(VarInt(id))));
}

#[test]
fn build_gives_a_player_entity_with_the_profile_and_no_list_entry() {
	let skin = Skin::new("value", Some("signature".into()));
	let e = PlayerNpc::new("Guide", at(0, 0)).rotation(90.0, 5.0).skin(skin.clone()).build();
	assert_eq!(e.entity_type(), EntityType::player());
	let profile = e.profile().unwrap();
	assert_eq!(profile.name, "Guide");
	assert!(!profile.listed);
	assert_eq!(e.skin(), Some(skin));
	assert_eq!((e.yaw(), e.pitch()), (90.0, 5.0));
	assert!(e.is_invulnerable());
	assert!(!e.physics().unwrap().pushable);

	let e = PlayerNpc::new("Listed", at(0, 0)).listed(true).invulnerable(false).build();
	assert!(e.profile().unwrap().listed);
	assert!(!e.is_invulnerable());
}

#[test]
fn an_npc_takes_no_damage_and_mobs_do_not_attack_it() {
	let (mut ctx, instance) = context();
	let npc = PlayerNpc::new("Guide", at(0, 0)).spawn(&mut ctx, instance).unwrap();
	assert_eq!(ctx.damage(npc, 5.0, DamageSource::generic()), None);
	assert!(!is_attackable(&ctx, EntityRef::Entity(npc)));
	// Damage that bypasses invulnerability (the void, `/kill`) still hurts it.
	assert!(DamageType::OUT_OF_WORLD.bypasses_invulnerability());
	assert!(ctx.damage(npc, 5.0, DamageSource::out_of_world()).is_some());

	let mortal = PlayerNpc::new("Mortal", at(2, 0)).invulnerable(false).spawn(&mut ctx, instance).unwrap();
	assert!(is_attackable(&ctx, EntityRef::Entity(mortal)));
	assert!(ctx.damage(mortal, 5.0, DamageSource::generic()).is_some());
}

#[test]
fn an_npc_looks_at_the_nearest_player_and_turns_back() {
	let (mut ctx, instance) = context();
	let npc = PlayerNpc::new("Guide", at(0, 0)).rotation(180.0, 0.0).spawn(&mut ctx, instance).unwrap();
	let (steve, _client) = player(&mut ctx, instance, Vec3::new(5.5, 0.0, 0.5));
	run(&mut ctx, 30);
	let e = ctx.entities.get(npc).unwrap();
	assert!(wrap_degrees(e.head_yaw() - yaw_of(1.0, 0.0)).abs() < 1.0, "head yaw {}", e.head_yaw());
	assert_eq!(e.position(), at(0, 0), "it does not walk");

	// Behind the NPC: the body turns.
	ctx.players.get_mut(steve).unwrap().position = Vec3::new(0.5, 0.0, 6.5);
	run(&mut ctx, 40);
	let e = ctx.entities.get(npc).unwrap();
	assert!(wrap_degrees(e.head_yaw() - yaw_of(0.0, 1.0)).abs() < 1.0, "head yaw {}", e.head_yaw());

	// Out of range: back to the spawn rotation.
	ctx.players.get_mut(steve).unwrap().position = Vec3::new(0.5, 0.0, 40.5);
	run(&mut ctx, 60);
	let e = ctx.entities.get(npc).unwrap();
	assert!(wrap_degrees(e.head_yaw() - 180.0).abs() < 1.0, "head yaw {}", e.head_yaw());
}

#[test]
fn each_viewer_look_uses_per_viewer_facing_and_fixed_has_no_look_goal() {
	let e = PlayerNpc::new("Guide", at(0, 0)).look(NpcLook::EachViewer(6.0)).build();
	assert_eq!(e.per_viewer_facing.unwrap().range, 6.0);
	let mut e = PlayerNpc::new("Statue", at(0, 0)).look(NpcLook::Fixed).build();
	assert!(e.per_viewer_facing.is_none());
	assert!(e.ai_mut().unwrap().goals.is_empty());
}

#[test]
fn a_click_runs_the_handler_once_for_each_click() {
	let (mut ctx, instance) = context();
	let clicks = Arc::new(Mutex::new(Vec::new()));
	let log = clicks.clone();
	let npc = PlayerNpc::new("Guide", at(0, 0))
		.on_click(move |_, click| log.lock().unwrap().push(click.kind))
		.spawn(&mut ctx, instance)
		.unwrap();
	let (steve, _client) = player(&mut ctx, instance, Vec3::new(2.5, 0.0, 0.5));
	run(&mut ctx, 1);

	// One right click gives a packet for each hand.
	interact(&mut ctx, steve, npc, InteractHand::Main);
	interact(&mut ctx, steve, npc, InteractHand::OffHand);
	// A left click in the cooldown does nothing.
	attack(&mut ctx, steve, npc);
	assert_eq!(*clicks.lock().unwrap(), vec![NpcClickKind::Right]);

	run(&mut ctx, DEFAULT_CLICK_COOLDOWN as usize);
	attack(&mut ctx, steve, npc);
	assert_eq!(*clicks.lock().unwrap(), vec![NpcClickKind::Right, NpcClickKind::Left]);
	assert!(!ctx.entities.get(npc).unwrap().is_dead());

	// Another player has its own cooldown.
	let (alex, _client) = player(&mut ctx, instance, Vec3::new(-1.5, 0.0, 0.5));
	run(&mut ctx, 1);
	interact(&mut ctx, alex, npc, InteractHand::Main);
	assert_eq!(clicks.lock().unwrap().len(), 3);
}

#[test]
fn opens_menu_opens_the_menu_on_a_click() {
	let (mut ctx, instance) = context();
	let npc = PlayerNpc::new("Shop", at(0, 0))
		.opens_menu(|ctx, _, player| ctx.players.get(player).map(|p| Menu::chest(3, format!("Shop for {}", p.name)).read_only()))
		.spawn(&mut ctx, instance)
		.unwrap();
	let (steve, mut client) = player(&mut ctx, instance, Vec3::new(2.5, 0.0, 0.5));
	run(&mut ctx, 1);
	client.packets();
	interact(&mut ctx, steve, npc, InteractHand::Main);
	let menu = ctx.players.get(steve).unwrap().menu().expect("a menu is open");
	assert_eq!(menu.kind(), MenuKind::Chest(3));
	assert!(client.packets().iter().any(|p| matches!(p, Packet::OpenScreen(_))));
}

/// A text display name tag rides on the NPC, hides the profile name with a team, follows the NPC,
/// and goes away with it. A team name tag uses the team of the profile name.
#[test]
fn name_tags_use_teams_and_a_text_display() {
	use crate::entity::display;
	let (mut ctx, instance) = context();
	let npc = PlayerNpc::new("Guide", at(0, 0))
		.name_tag(NpcNameTag::text("§6The Guide\n§7Click me"))
		.spawn(&mut ctx, instance)
		.unwrap();
	let shown = ctx.entities.get(npc).unwrap().get::<NpcNameDisplay>().copied().unwrap().0;
	let d = ctx.entities.get(shown).unwrap();
	assert_eq!(d.entity_type().name(), "minecraft:text_display");
	assert_eq!(d.vehicle(), Some(EntityRef::Entity(npc)));
	assert_eq!(ctx.entities.get(npc).unwrap().passengers(), &[EntityRef::Entity(shown)]);
	assert_eq!(ctx.teams.team_of("Guide"), Some("npc:Guide"));
	assert_eq!(ctx.teams.get("npc:Guide").unwrap().name_tags, NameTagVisibility::Never);

	// A new text changes the same display.
	assert!(set_name_tag(&mut ctx, npc, NpcNameTag::text("Other")));
	assert_eq!(ctx.entities.get(npc).unwrap().get::<NpcNameDisplay>().unwrap().0, shown);
	assert!(ctx.entities.get(shown).unwrap().metadata().get(display::index::CONTENT).is_some());

	// The display follows the NPC.
	ctx.entities.get_mut(npc).unwrap().set_position(at(5, 5));
	run(&mut ctx, 2);
	assert_eq!(ctx.entities.get(shown).unwrap().position(), at(5, 5));

	// A team name tag: the display goes away.
	assert!(set_name_tag(&mut ctx, npc, NpcNameTag::prefixed("§c[Shop] ", "")));
	assert!(ctx.entities.get(shown).is_none());
	assert_eq!(ctx.teams.get("npc:Guide").unwrap().name_tags, NameTagVisibility::Always);
	assert_eq!(ctx.teams.team_of("Guide"), Some("npc:Guide"));
	assert!(set_name_tag(&mut ctx, npc, NpcNameTag::Profile));
	assert_eq!(ctx.teams.team_of("Guide"), None);

	// The display goes away with the NPC.
	assert!(set_name_tag(&mut ctx, npc, NpcNameTag::text("Bye")));
	let shown = ctx.entities.get(npc).unwrap().get::<NpcNameDisplay>().unwrap().0;
	ctx.remove_entity(npc);
	run(&mut ctx, 1);
	assert!(ctx.entities.get(shown).is_none());
}
