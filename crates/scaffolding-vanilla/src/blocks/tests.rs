//! Tests of the vanilla placement rules with a game context and a creative test player.

use super::*;
use scaffolding_core::instance::block::{default_state, item_by_name, property};
use scaffolding_core::instance::dimension::DimensionType;
use scaffolding_core::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding_core::player::gamemode::GameMode;
use scaffolding_core::sandstone::protocol::game::player::inventory::slotdata::SlotData;
use scaffolding_core::sandstone::protocol::game::world::block_states::STONE;
use scaffolding_core::sandstone::protocol::packets::packet_parts::player::{PlayerActionStatus, UseItemHand};
use scaffolding_core::sandstone::protocol::packets::{Packet, PickItemFromBlockPacket, PlayerActionPacket, SetCreativeModeSlotPacket, SetHeldItemServerPacket, UseItemOnPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::game_types::Position;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::testing::{self, TestClient};
use scaffolding_core::{ChunkPos, InstanceId, PlayerId, Vec3};

/// The y of the first block above the stone floor.
const Y: i32 = -60;

struct World {
	ctx: GameContext,
	instance: InstanceId,
	player: PlayerId,
	_client: TestClient,
	sequence: i32,
}

fn position(pos: BlockPos) -> Position {
	Position::new(pos.x as i64, pos.y as i64, pos.z as i64)
}

impl World {
	fn new() -> Self {
		let mut ctx = testing::context();
		let ty = DimensionType::OVERWORLD;
		let mut instance = Instance::new(ty, FlatGenerator::new(&ty, &[FlatLayer::new(STONE, 4)], "minecraft:plains"));
		for x in -1..=1 {
			for z in -1..=1 {
				instance.load_chunk(ChunkPos::new(x, z));
			}
		}
		let instance = ctx.instances.add(instance);
		let (player, client) = testing::add_player(&mut ctx, "Steve", instance, Vec3::new(0.5, Y as f64, 0.5), GameMode::Creative);
		testing::confirm_teleport(&mut ctx, player);
		BlocksPlugin.on_enable(&mut ctx);
		testing::tick(&mut ctx);
		Self {
			ctx,
			instance,
			player,
			_client: client,
			sequence: 0,
		}
	}

	fn instance(&self) -> &Instance {
		self.ctx.instances.get(self.instance).unwrap()
	}

	fn block(&self, pos: BlockPos) -> i32 {
		self.instance().get_block(pos).unwrap()
	}

	fn name(&self, pos: BlockPos) -> &'static str {
		short_name(self.block(pos))
	}

	fn prop(&self, pos: BlockPos, name: &str) -> Option<&'static str> {
		property(self.block(pos), name)
	}

	fn set_block(&mut self, pos: BlockPos, name: &str) {
		let state = default_state(name).unwrap();
		assert!(self.ctx.instances.get_mut(self.instance).unwrap().set_block(pos, state));
		self.ctx.update_neighbors(self.instance, pos);
	}

	/// Look with this yaw (0 is south) and pitch (90 is down).
	fn look(&mut self, yaw: f32, pitch: f32) {
		let player = self.ctx.players.get_mut(self.player).unwrap();
		player.yaw = yaw;
		player.pitch = pitch;
	}

	fn hold(&mut self, item: &str) {
		let item = SlotData {
			item_count: VarInt(1),
			item_id: Some(VarInt(item_by_name(item).unwrap())),
			components_to_add: vec![],
			components_to_remove: vec![],
		};
		testing::receive(&mut self.ctx, self.player, Packet::SetCreativeModeSlot(SetCreativeModeSlotPacket::new(36, item.into())));
		testing::receive(&mut self.ctx, self.player, Packet::SetHeldItemServer(SetHeldItemServerPacket::new(0)));
	}

	fn empty_hand(&mut self) {
		testing::receive(&mut self.ctx, self.player, Packet::SetHeldItemServer(SetHeldItemServerPacket::new(5)));
	}

	/// Right click `face` of `against` with the crosshair at `cursor` on the face.
	fn click_at(&mut self, against: BlockPos, face: BlockFace, cursor: (f32, f32, f32)) {
		self.sequence += 1;
		let packet = UseItemOnPacket::new(UseItemHand::MainHand, position(against), face, cursor.0, cursor.1, cursor.2, false, false, VarInt(self.sequence));
		testing::receive(&mut self.ctx, self.player, Packet::UseItemOn(packet));
	}

	/// Right click the center of `face` of `against`.
	fn click(&mut self, against: BlockPos, face: BlockFace) {
		let (x, y, z) = scaffolding_core::instance::block::face_offset(face);
		let center = |d: i32| 0.5 + d as f32 * 0.5;
		self.click_at(against, face, (center(x), center(y), center(z)));
	}

	/// Place `item` on top of the floor block under `pos`.
	fn place(&mut self, item: &str, pos: BlockPos) {
		self.hold(item);
		self.click(pos.offset(0, -1, 0), BlockFace::Top);
	}

	/// Use the pick block key on a block.
	fn pick(&mut self, pos: BlockPos) {
		testing::receive(&mut self.ctx, self.player, Packet::PickItemFromBlock(PickItemFromBlockPacket::new(position(pos), false)));
	}

	fn hotbar(&self, index: u8) -> Option<&'static str> {
		let player = self.ctx.players.get(self.player).unwrap();
		player.inventory().get(scaffolding_core::inventory::slot::hotbar(index)).map(|s| short_name_item(s.name()))
	}

	/// Break a block in creative mode.
	fn dig(&mut self, pos: BlockPos) {
		self.sequence += 1;
		let packet = PlayerActionPacket::new(PlayerActionStatus::StartedDigging, position(pos), BlockFace::Top, VarInt(self.sequence));
		testing::receive(&mut self.ctx, self.player, Packet::PlayerAction(packet));
	}
}

fn short_name_item(name: &'static str) -> &'static str {
	name.trim_start_matches("minecraft:")
}

#[test]
fn pick_block_selects_the_item_and_gives_it_in_creative_mode() {
	let mut w = World::new();
	let torch = BlockPos::new(1, Y, 0);
	w.set_block(torch, "wall_torch");
	w.hold("stone");
	// The item is not in the inventory: a creative player gets it in the first empty slot.
	w.pick(torch);
	assert_eq!(w.hotbar(1), Some("torch"));
	assert_eq!(w.ctx.players.get(w.player).unwrap().held_slot(), 1);
	// The floor is stone, and stone is in slot 0: the player selects it.
	w.pick(BlockPos::new(0, Y - 1, 0));
	assert_eq!(w.ctx.players.get(w.player).unwrap().held_slot(), 0);
	assert_eq!(w.hotbar(0), Some("stone"));

	// A survival player does not get new items.
	w.ctx.players.get_mut(w.player).unwrap().set_game_mode(GameMode::Survival);
	w.set_block(torch, "oak_planks");
	w.pick(torch);
	assert_eq!(w.ctx.players.get(w.player).unwrap().held_slot(), 0);
	assert!((0..9).all(|i| w.hotbar(i) != Some("oak_planks")));
}

#[test]
fn every_rule_has_a_block() {
	let mut rules = scaffolding_core::instance::placement::PlacementRules::new();
	let count = register(&mut rules);
	assert_eq!(count, rules.len());
	for name in [
		"oak_fence",
		"nether_brick_fence",
		"oak_fence_gate",
		"cobblestone_wall",
		"glass_pane",
		"iron_bars",
		"oak_stairs",
		"oak_door",
		"iron_door",
		"oak_trapdoor",
		"white_bed",
		"tall_grass",
		"chest",
		"stone_button",
		"lever",
		"ladder",
		"lantern",
		"torch",
		"wall_torch",
		"soul_torch",
		"soul_wall_torch",
		"redstone_wall_torch",
		"oak_sign",
		"oak_wall_sign",
		"white_banner",
		"white_wall_banner",
		"skeleton_skull",
		"zombie_wall_head",
		"tube_coral_fan",
		"tube_coral_wall_fan",
		"furnace",
		"piston",
		"observer",
		"hopper",
		"ender_chest",
		"white_shulker_box",
		"white_glazed_terracotta",
		"anvil",
		"end_rod",
		"lightning_rod",
		"amethyst_cluster",
		"small_amethyst_bud",
		"repeater",
		"comparator",
		"campfire",
		"grindstone",
		"bell",
		"crafter",
		"tripwire_hook",
		"oak_log",
		"iron_chain",
	] {
		assert!(rules.contains(default_state(name).unwrap()), "{name} has a rule");
	}
	for name in ["stone", "piston_head", "oak_hanging_sign", "nether_portal"] {
		assert!(!rules.contains(default_state(name).unwrap()), "{name} has no rule");
	}
}

#[test]
fn fences_connect_to_fences_and_full_blocks() {
	let mut w = World::new();
	let (a, b, c) = (BlockPos::new(2, Y, 2), BlockPos::new(3, Y, 2), BlockPos::new(2, Y, 3));
	w.place("oak_fence", a);
	assert_eq!(w.prop(a, "east"), Some("false"));
	w.place("oak_fence", b);
	assert_eq!(w.prop(b, "west"), Some("true"));
	assert_eq!(w.prop(a, "east"), Some("true"), "the old fence connects to the new fence");

	w.place("nether_brick_fence", c);
	assert_eq!(w.prop(c, "north"), Some("false"), "wood and nether brick do not connect");
	assert_eq!(w.prop(a, "south"), Some("false"));

	w.set_block(BlockPos::new(4, Y, 2), "stone");
	assert_eq!(w.prop(b, "east"), Some("true"), "a full face connects");
	w.set_block(BlockPos::new(1, Y, 2), "oak_leaves");
	assert_eq!(w.prop(a, "west"), Some("false"), "leaves do not connect");

	w.dig(b);
	assert_eq!(w.prop(a, "east"), Some("false"), "the fence disconnects from a broken fence");
}

#[test]
fn panes_and_walls_connect() {
	let mut w = World::new();
	let (a, b) = (BlockPos::new(2, Y, 2), BlockPos::new(3, Y, 2));
	w.place("glass_pane", a);
	w.place("iron_bars", b);
	assert_eq!(w.prop(a, "east"), Some("true"));
	assert_eq!(w.prop(b, "west"), Some("true"));

	let (c, d, e) = (BlockPos::new(2, Y, 4), BlockPos::new(3, Y, 4), BlockPos::new(4, Y, 4));
	w.place("cobblestone_wall", c);
	assert_eq!(w.prop(c, "up"), Some("true"), "a wall with no neighbors is a post");
	w.place("cobblestone_wall", d);
	w.place("cobblestone_wall", e);
	assert_eq!(w.prop(d, "west"), Some("low"));
	assert_eq!(w.prop(d, "east"), Some("low"));
	assert_eq!(w.prop(d, "up"), Some("false"), "a straight wall has no post");
	assert_eq!(w.prop(c, "east"), Some("low"));
	assert_eq!(w.prop(c, "up"), Some("true"), "the end of a wall has a post");

	w.set_block(d.offset(0, 1, 0), "stone");
	assert_eq!(w.prop(d, "east"), Some("tall"), "a block on a wall makes it tall");
	w.set_block(d.offset(0, 1, 0), "air");
	w.set_block(d.offset(0, 1, 0), "torch");
	assert_eq!(w.prop(d, "up"), Some("true"), "a torch on a wall needs the post");
}

#[test]
fn stairs_face_the_player_and_make_corners() {
	let mut w = World::new();
	let a = BlockPos::new(2, Y, 2);
	w.look(0.0, 30.0);
	w.place("oak_stairs", a);
	assert_eq!(w.prop(a, "facing"), Some("south"));
	assert_eq!(w.prop(a, "half"), Some("bottom"));
	assert_eq!(w.prop(a, "shape"), Some("straight"));

	// Stairs that face east behind the south stairs make an outer corner.
	w.look(-90.0, 30.0);
	let behind = a.relative(BlockFace::South);
	w.place("oak_stairs", behind);
	assert_eq!(w.prop(behind, "facing"), Some("east"));
	assert_eq!(w.prop(a, "shape"), Some("outer_left"));

	// A click on the upper part of a side places upside down stairs.
	w.set_block(BlockPos::new(5, Y, 2), "stone");
	w.click_at(BlockPos::new(5, Y, 2), BlockFace::West, (0.0, 0.8, 0.5));
	assert_eq!(w.prop(BlockPos::new(4, Y, 2), "half"), Some("top"));
}

#[test]
fn doors_have_two_halves_that_open_together() {
	let mut w = World::new();
	let lower = BlockPos::new(2, Y, 2);
	let upper = lower.offset(0, 1, 0);
	w.look(0.0, 30.0);
	w.place("oak_door", lower);
	assert_eq!(w.name(lower), "oak_door");
	assert_eq!(w.prop(lower, "half"), Some("lower"));
	assert_eq!(w.prop(upper, "half"), Some("upper"));
	assert_eq!(w.prop(lower, "facing"), Some("south"));
	assert_eq!(w.prop(upper, "facing"), Some("south"));
	assert_eq!(w.prop(lower, "hinge"), w.prop(upper, "hinge"));

	w.empty_hand();
	w.click(upper, BlockFace::North);
	assert_eq!(w.prop(lower, "open"), Some("true"), "use on the upper half opens the lower half");
	assert_eq!(w.prop(upper, "open"), Some("true"));
	w.click(lower, BlockFace::North);
	assert_eq!(w.prop(upper, "open"), Some("false"));

	// A click with a block in the hand opens the door and places nothing.
	w.hold("stone");
	w.click(lower, BlockFace::North);
	assert_eq!(w.prop(upper, "open"), Some("true"));
	assert_eq!(w.name(lower.relative(BlockFace::North)), "air");

	w.dig(upper);
	assert_eq!(w.name(lower), "air", "the lower half breaks with the upper half");

	w.place("oak_door", lower);
	w.dig(lower.offset(0, -1, 0));
	assert_eq!(w.name(lower), "air", "a door breaks with the block under it");
	assert_eq!(w.name(upper), "air");
}

#[test]
fn a_door_needs_space_and_iron_doors_do_not_open() {
	let mut w = World::new();
	let lower = BlockPos::new(2, Y, 2);
	w.set_block(lower.offset(0, 1, 0), "stone");
	w.place("oak_door", lower);
	assert_eq!(w.name(lower), "air", "no space for the upper half");

	let iron = BlockPos::new(3, Y, 2);
	w.place("iron_door", iron);
	w.empty_hand();
	w.click(iron, BlockFace::North);
	assert_eq!(w.prop(iron, "open"), Some("false"));
}

#[test]
fn door_hinges_pair_with_a_door_next_to_it() {
	let mut w = World::new();
	w.look(0.0, 30.0);
	// Facing south, the left side is east. A click on the east part of the block puts the
	// hinge on the left (east) side.
	let a = BlockPos::new(2, Y, 2);
	w.hold("oak_door");
	w.click_at(a.offset(0, -1, 0), BlockFace::Top, (0.8, 1.0, 0.5));
	assert_eq!(w.prop(a, "hinge"), Some("left"));
	// The new door to the west has the first door on its left side, so its hinge goes on the
	// right (west) side, and the two doors open as a pair. The crosshair does not change this.
	let b = BlockPos::new(1, Y, 2);
	w.click_at(b.offset(0, -1, 0), BlockFace::Top, (0.8, 1.0, 0.5));
	assert_eq!(w.prop(b, "hinge"), Some("right"));
	// With no door and no blocks next to it, the crosshair on the west part gives the right hinge.
	let c = BlockPos::new(4, Y, 4);
	w.click_at(c.offset(0, -1, 0), BlockFace::Top, (0.2, 1.0, 0.5));
	assert_eq!(w.prop(c, "hinge"), Some("right"));
}

#[test]
fn trapdoors_and_fence_gates_open() {
	let mut w = World::new();
	let wall = BlockPos::new(3, Y, 2);
	w.set_block(wall, "stone");
	w.hold("oak_trapdoor");
	w.click_at(wall, BlockFace::West, (0.0, 0.8, 0.5));
	let trapdoor = BlockPos::new(2, Y, 2);
	assert_eq!(w.prop(trapdoor, "facing"), Some("west"));
	assert_eq!(w.prop(trapdoor, "half"), Some("top"));
	w.empty_hand();
	w.click(trapdoor, BlockFace::Top);
	assert_eq!(w.prop(trapdoor, "open"), Some("true"));

	let gate = BlockPos::new(2, Y, 4);
	w.look(0.0, 30.0);
	w.place("oak_fence_gate", gate);
	assert_eq!(w.prop(gate, "facing"), Some("south"));
	// From the south side, the gate opens to the north (away from the player).
	w.look(180.0, 30.0);
	w.empty_hand();
	w.click(gate, BlockFace::South);
	assert_eq!(w.prop(gate, "open"), Some("true"));
	assert_eq!(w.prop(gate, "facing"), Some("north"));

	w.set_block(gate.relative(BlockFace::West), "cobblestone_wall");
	assert_eq!(w.prop(gate, "in_wall"), Some("true"));
}

#[test]
fn torches_hang_on_walls_and_break_with_them() {
	let mut w = World::new();
	let wall = BlockPos::new(3, Y, 2);
	w.set_block(wall, "stone");
	w.hold("torch");
	w.click(wall, BlockFace::West);
	let torch = BlockPos::new(2, Y, 2);
	assert_eq!(w.name(torch), "wall_torch");
	assert_eq!(w.prop(torch, "facing"), Some("west"), "the torch points away from the wall");

	w.place("soul_torch", BlockPos::new(2, Y, 4));
	assert_eq!(w.name(BlockPos::new(2, Y, 4)), "soul_torch");

	w.dig(wall);
	assert_eq!(w.name(torch), "air", "the torch breaks with its wall");

	// A torch on top of a fence, but not on its side.
	let fence = BlockPos::new(4, Y, 4);
	w.place("oak_fence", fence);
	w.place("torch", fence.offset(0, 1, 0));
	assert_eq!(w.name(fence.offset(0, 1, 0)), "torch");
	w.hold("torch");
	w.look(90.0, 0.0);
	w.click(fence, BlockFace::West);
	// A fence side is not sturdy, so the torch stands on the floor (the next direction).
	assert_eq!(w.name(fence.relative(BlockFace::West)), "torch");
}

#[test]
fn signs_banners_heads_ladders_and_buttons_attach() {
	let mut w = World::new();
	let wall = BlockPos::new(3, Y, 2);
	w.set_block(wall, "stone");
	let front = BlockPos::new(2, Y, 2);
	for (item, block) in [
		("oak_sign", "oak_wall_sign"),
		("white_banner", "white_wall_banner"),
		("zombie_head", "zombie_wall_head"),
		("ladder", "ladder"),
	] {
		w.hold(item);
		w.click(wall, BlockFace::West);
		assert_eq!(w.name(front), block);
		assert_eq!(w.prop(front, "facing"), Some("west"));
		w.dig(front);
	}

	w.look(0.0, 30.0);
	w.place("oak_sign", BlockPos::new(2, Y, 4));
	assert_eq!(w.prop(BlockPos::new(2, Y, 4), "rotation"), Some("8"), "the sign looks at the player");

	w.hold("stone_button");
	w.click(wall, BlockFace::West);
	assert_eq!(w.prop(front, "face"), Some("wall"));
	assert_eq!(w.prop(front, "facing"), Some("west"));
	w.dig(front);
	w.place("lever", BlockPos::new(2, Y, 6));
	assert_eq!(w.prop(BlockPos::new(2, Y, 6), "face"), Some("floor"));
	w.empty_hand();
	w.click(BlockPos::new(2, Y, 6), BlockFace::Top);
	assert_eq!(w.prop(BlockPos::new(2, Y, 6), "powered"), Some("true"));

	w.hold("ladder");
	w.click(wall, BlockFace::West);
	w.dig(wall);
	assert_eq!(w.name(front), "air", "the ladder breaks with its wall");
}

#[test]
fn lanterns_hang_under_blocks() {
	let mut w = World::new();
	let ceiling = BlockPos::new(2, Y + 2, 2);
	w.set_block(ceiling, "stone");
	w.hold("lantern");
	w.click(ceiling, BlockFace::Bottom);
	let lantern = ceiling.offset(0, -1, 0);
	assert_eq!(w.prop(lantern, "hanging"), Some("true"));
	w.dig(ceiling);
	assert_eq!(w.name(lantern), "air");
}

#[test]
fn beds_and_tall_plants_have_two_parts() {
	let mut w = World::new();
	let foot = BlockPos::new(2, Y, 2);
	w.look(-90.0, 30.0);
	w.place("red_bed", foot);
	let head = foot.relative(BlockFace::East);
	assert_eq!(w.prop(foot, "part"), Some("foot"));
	assert_eq!(w.prop(head, "part"), Some("head"));
	assert_eq!(w.prop(head, "facing"), Some("east"));
	w.dig(head);
	assert_eq!(w.name(foot), "air");

	let plant = BlockPos::new(2, Y, 4);
	w.place("sunflower", plant);
	assert_eq!(w.prop(plant, "half"), Some("lower"));
	assert_eq!(w.prop(plant.offset(0, 1, 0), "half"), Some("upper"));
	w.dig(plant.offset(0, -1, 0));
	assert_eq!(w.name(plant), "air");
	assert_eq!(w.name(plant.offset(0, 1, 0)), "air");
}

#[test]
fn chests_join_into_double_chests() {
	let mut w = World::new();
	w.look(0.0, 30.0);
	let (a, b) = (BlockPos::new(2, Y, 2), BlockPos::new(3, Y, 2));
	w.place("chest", a);
	assert_eq!(w.prop(a, "facing"), Some("north"), "the chest faces the player");
	assert_eq!(w.prop(a, "type"), Some("single"));
	w.place("chest", b);
	assert_eq!(w.prop(b, "type"), Some("right"));
	assert_eq!(w.prop(a, "type"), Some("left"));
	w.dig(b);
	assert_eq!(w.prop(a, "type"), Some("single"));
}

#[test]
fn furnaces_and_pistons_face_the_player() {
	let mut w = World::new();
	let a = BlockPos::new(2, Y, 2);
	w.look(0.0, 30.0);
	w.place("furnace", a);
	assert_eq!(w.prop(a, "facing"), Some("north"), "the front looks at the player");
	w.place("anvil", a.offset(1, 0, 0));
	assert_eq!(w.prop(a.offset(1, 0, 0), "facing"), Some("west"));
	w.place("decorated_pot", a.offset(2, 0, 0));
	assert_eq!(w.prop(a.offset(2, 0, 0), "facing"), Some("south"));

	w.place("piston", a.offset(0, 0, 1));
	assert_eq!(w.prop(a.offset(0, 0, 1), "facing"), Some("north"));
	w.place("observer", a.offset(0, 0, 2));
	assert_eq!(w.prop(a.offset(0, 0, 2), "facing"), Some("south"), "the face looks away from the player");
	w.look(0.0, 80.0);
	w.place("dispenser", a.offset(0, 0, 3));
	assert_eq!(w.prop(a.offset(0, 0, 3), "facing"), Some("up"), "a player that looks down gets an up dispenser");
	w.place("crafter", a.offset(1, 0, 3));
	assert_eq!(w.prop(a.offset(1, 0, 3), "orientation"), Some("up_south"));
}

#[test]
fn hoppers_shulker_boxes_rods_and_logs_use_the_clicked_face() {
	let mut w = World::new();
	let wall = BlockPos::new(3, Y, 2);
	w.set_block(wall, "stone");
	let front = BlockPos::new(2, Y, 2);
	w.hold("hopper");
	w.click(wall, BlockFace::West);
	assert_eq!(w.prop(front, "facing"), Some("east"), "the hopper points into the clicked block");
	w.dig(front);
	w.place("hopper", BlockPos::new(2, Y, 4));
	assert_eq!(w.prop(BlockPos::new(2, Y, 4), "facing"), Some("down"));

	w.hold("white_shulker_box");
	w.click(wall, BlockFace::West);
	assert_eq!(w.prop(front, "facing"), Some("west"));
	w.dig(front);

	w.hold("oak_log");
	w.click(wall, BlockFace::West);
	assert_eq!(w.prop(front, "axis"), Some("x"));
	w.dig(front);

	// A rod on the top of a rod that points up points down.
	let rod = BlockPos::new(4, Y, 4);
	w.place("end_rod", rod);
	assert_eq!(w.prop(rod, "facing"), Some("up"));
	w.place("end_rod", rod.offset(0, 1, 0));
	assert_eq!(w.prop(rod.offset(0, 1, 0), "facing"), Some("down"));
	w.place("lightning_rod", rod.offset(0, 2, 0));
	assert_eq!(w.prop(rod.offset(0, 2, 0), "facing"), Some("up"));
}

#[test]
fn clusters_and_repeaters_need_a_holder() {
	let mut w = World::new();
	let wall = BlockPos::new(3, Y, 2);
	w.set_block(wall, "stone");
	let front = BlockPos::new(2, Y, 2);
	w.hold("amethyst_cluster");
	w.click(wall, BlockFace::West);
	assert_eq!(w.prop(front, "facing"), Some("west"));
	w.dig(wall);
	assert_eq!(w.name(front), "air", "the cluster breaks with its wall");

	w.look(0.0, 30.0);
	let repeater = BlockPos::new(2, Y, 4);
	w.place("repeater", repeater);
	assert_eq!(w.prop(repeater, "facing"), Some("north"));
	w.empty_hand();
	w.click(repeater, BlockFace::Top);
	assert_eq!(w.prop(repeater, "delay"), Some("2"));
	w.place("comparator", BlockPos::new(4, Y, 4));
	w.empty_hand();
	w.click(BlockPos::new(4, Y, 4), BlockFace::Top);
	assert_eq!(w.prop(BlockPos::new(4, Y, 4), "mode"), Some("subtract"));
	w.dig(repeater.offset(0, -1, 0));
	assert_eq!(w.name(repeater), "air", "the repeater breaks with its floor");

	let glass = BlockPos::new(1, Y, -2);
	w.set_block(glass, "glass");
	w.hold("repeater");
	w.click(glass, BlockFace::Top);
	assert_eq!(w.name(glass.offset(0, 1, 0)), "repeater", "glass has a sturdy top");
}

#[test]
fn campfires_grindstones_and_bells() {
	let mut w = World::new();
	w.look(0.0, 30.0);
	let hay = BlockPos::new(2, Y, 2);
	w.set_block(hay, "hay_block");
	w.place("campfire", hay.offset(0, 1, 0));
	let campfire = hay.offset(0, 1, 0);
	assert_eq!(w.prop(campfire, "facing"), Some("south"));
	assert_eq!(w.prop(campfire, "signal_fire"), Some("true"));
	assert_eq!(w.prop(campfire, "lit"), Some("true"));

	w.place("grindstone", BlockPos::new(4, Y, 2));
	assert_eq!(w.prop(BlockPos::new(4, Y, 2), "face"), Some("floor"));
	assert_eq!(w.prop(BlockPos::new(4, Y, 2), "facing"), Some("south"));

	w.place("bell", BlockPos::new(6, Y, 2));
	assert_eq!(w.prop(BlockPos::new(6, Y, 2), "attachment"), Some("floor"));

	// A bell between two walls hangs on both, and on one when the other goes.
	let (west, east) = (BlockPos::new(2, Y + 1, 5), BlockPos::new(4, Y + 1, 5));
	w.set_block(west, "stone");
	w.set_block(east, "stone");
	w.hold("bell");
	w.click(east, BlockFace::West);
	let bell = BlockPos::new(3, Y + 1, 5);
	assert_eq!(w.prop(bell, "attachment"), Some("double_wall"));
	assert_eq!(w.prop(bell, "facing"), Some("east"));
	w.dig(east);
	assert_eq!(w.prop(bell, "attachment"), Some("single_wall"));
	assert_eq!(w.prop(bell, "facing"), Some("west"));
	w.dig(west);
	assert_eq!(w.name(bell), "air");
}

mod item_frames {
	use super::*;
	use crate::blocks::item_frame::{ITEM_INDEX, ItemFrame, ROTATION_INDEX};
	use scaffolding_core::entity::meta::MetadataValue;
	use scaffolding_core::inventory::slot;
	use scaffolding_core::sandstone::protocol::packets::packet_parts::InteractHand;
	use scaffolding_core::sandstone::protocol::packets::{AttackPacket, InteractPacket};
	use scaffolding_core::sandstone::protocol_types::datatypes::internal_types::LpVec3;
	use scaffolding_core::ui::{MapData, MapId};
	use scaffolding_core::{EntityId, Hand, ItemStack};

	/// The wall that the frames hang on, and the block of a frame on its west face.
	const WALL: BlockPos = BlockPos::new(2, Y, 0);
	const FRAME: BlockPos = BlockPos::new(1, Y, 0);

	fn world(mode: GameMode) -> World {
		let mut w = World::new();
		w.set_block(WALL, "stone");
		w.ctx.players.get_mut(w.player).unwrap().set_game_mode(mode);
		w
	}

	/// Put a stack in the first hotbar slot and select it, in any game mode.
	fn give(w: &mut World, item: ItemStack) {
		let player = w.ctx.players.get_mut(w.player).unwrap();
		player.inventory_mut().set(slot::hotbar(0), item);
		player.set_held_slot(0);
	}

	fn held(w: &World) -> Option<ItemStack> {
		w.ctx.players.get(w.player).unwrap().item_in_hand(Hand::Main).cloned()
	}

	fn frames(w: &World) -> Vec<EntityId> {
		w.ctx
			.entities
			.in_instance(w.instance)
			.filter(|(_, e)| e.entity_type().name().ends_with("item_frame"))
			.map(|(id, _)| id)
			.collect()
	}

	/// The items on the ground, by name and count.
	fn drops(w: &World) -> Vec<(&'static str, i32)> {
		let mut drops: Vec<_> =
			w.ctx.entities.in_instance(w.instance).filter_map(|(_, e)| e.dropped_item()).map(|d| (d.stack().name(), d.stack().count())).collect();
		drops.sort();
		drops
	}

	fn interact(w: &mut World, frame: EntityId) {
		let id = w.ctx.entities.get(frame).unwrap().network_id();
		let offset = LpVec3 {
			x: 0.0,
			y: 0.0,
			z: 0.0,
		};
		testing::receive(&mut w.ctx, w.player, Packet::Interact(InteractPacket::new(VarInt(id), InteractHand::Main, offset, false)));
	}

	fn attack(w: &mut World, frame: EntityId) {
		let id = w.ctx.entities.get(frame).unwrap().network_id();
		testing::receive(&mut w.ctx, w.player, Packet::Attack(AttackPacket::new(VarInt(id))));
	}

	fn frame_item(w: &World, frame: EntityId) -> Option<ItemStack> {
		match w.ctx.entities.get(frame).unwrap().metadata().get(ITEM_INDEX) {
			Some(MetadataValue::Slot(slot)) => ItemStack::from_slot(slot),
			other => panic!("no item metadata: {other:?}"),
		}
	}

	/// Hang a frame on the west face of the wall, and let the player see it.
	fn hang(w: &mut World) -> EntityId {
		w.click(WALL, BlockFace::West);
		testing::tick(&mut w.ctx);
		let frames = frames(w);
		assert_eq!(frames.len(), 1, "one frame hangs on the wall");
		frames[0]
	}

	#[test]
	fn a_frame_hangs_on_the_clicked_face() {
		let mut w = world(GameMode::Creative);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		let frame = hang(&mut w);
		let e = w.ctx.entities.get(frame).unwrap();
		assert_eq!(e.entity_type().name(), "minecraft:item_frame");
		assert_eq!(e.spawn_data(), BlockFace::West as i32, "the spawn data is the direction");
		assert_eq!(BlockPos::containing(e.position().x, e.position().y, e.position().z), FRAME);
		assert!(e.position().x > 1.9, "the frame is against the wall: {:?}", e.position());
		assert_eq!(held(&w).map(|i| i.count()), Some(1), "a creative player keeps the frame");
		assert_eq!(w.name(FRAME), "air", "no block is placed");

		// A second frame does not fit in the same place.
		w.click(WALL, BlockFace::West);
		assert_eq!(frames(&w).len(), 1);

		// A frame on the top of the floor and a glow frame on the other side of the wall.
		w.click(BlockPos::new(0, Y - 1, 2), BlockFace::Top);
		give(&mut w, ItemStack::of("glow_item_frame").unwrap());
		w.click(WALL, BlockFace::East);
		assert_eq!(frames(&w).len(), 3);
		assert!(w.ctx.entities.in_instance(w.instance).any(|(_, e)| e.entity_type().name() == "minecraft:glow_item_frame"));
	}

	#[test]
	fn a_frame_needs_a_solid_block() {
		let mut w = world(GameMode::Creative);
		w.set_block(BlockPos::new(2, Y, 3), "white_carpet");
		give(&mut w, ItemStack::of("item_frame").unwrap());
		w.click(BlockPos::new(2, Y, 3), BlockFace::West);
		w.set_block(BlockPos::new(1, Y, 4), "stone");
		w.set_block(BlockPos::new(0, Y, 4), "stone");
		w.click(BlockPos::new(1, Y, 4), BlockFace::West);
		assert_eq!(frames(&w).len(), 0, "a frame hangs only on a solid block with space in front of it");
	}

	#[test]
	fn a_door_uses_the_click_first() {
		let mut w = world(GameMode::Creative);
		let door = BlockPos::new(0, Y, 2);
		w.place("oak_door", door);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		w.click(door, BlockFace::North);
		assert_eq!(frames(&w).len(), 0);
		assert_eq!(w.prop(door, "open"), Some("true"));
	}

	#[test]
	fn survival_players_fill_turn_and_empty_frames() {
		let mut w = world(GameMode::Survival);
		give(&mut w, ItemStack::of("item_frame").unwrap().with_count(2));
		let frame = hang(&mut w);
		assert_eq!(held(&w).map(|i| i.count()), Some(1), "a survival player uses one frame");

		give(&mut w, ItemStack::of("diamond").unwrap().with_count(5));
		interact(&mut w, frame);
		assert_eq!(frame_item(&w, frame).map(|i| (i.name(), i.count())), Some(("minecraft:diamond", 1)));
		assert_eq!(held(&w).map(|i| i.count()), Some(4), "one diamond goes in the frame");

		for rotation in 1..=9 {
			interact(&mut w, frame);
			let value = w.ctx.entities.get(frame).unwrap().metadata().get(ROTATION_INDEX).cloned();
			assert_eq!(value, Some(MetadataValue::VarInt(VarInt(rotation % 8))));
		}
		assert_eq!(held(&w).map(|i| i.count()), Some(4), "a turn uses no item");

		attack(&mut w, frame);
		assert_eq!(frame_item(&w, frame), None);
		assert_eq!(drops(&w), vec![("minecraft:diamond", 1)]);

		attack(&mut w, frame);
		assert!(frames(&w).is_empty(), "the empty frame breaks");
		assert_eq!(drops(&w), vec![("minecraft:diamond", 1), ("minecraft:item_frame", 1)]);
	}

	#[test]
	fn creative_players_get_no_drops() {
		let mut w = world(GameMode::Creative);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		let frame = hang(&mut w);
		give(&mut w, ItemStack::of("diamond").unwrap());
		interact(&mut w, frame);
		assert_eq!(held(&w).map(|i| i.count()), Some(1));
		attack(&mut w, frame);
		attack(&mut w, frame);
		assert!(frames(&w).is_empty());
		assert!(drops(&w).is_empty());
	}

	#[test]
	fn a_frame_breaks_when_its_block_goes() {
		let mut w = world(GameMode::Creative);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		let frame = hang(&mut w);
		assert!(w.ctx.entities.get_mut(frame).unwrap().behavior_mut::<ItemFrame>().is_some_and(|f| f.item().is_none()));
		assert!(w.ctx.instances.get_mut(w.instance).unwrap().set_block(WALL, AIR));
		for _ in 0..100 {
			testing::tick(&mut w.ctx);
		}
		assert!(frames(&w).is_empty());
		assert_eq!(drops(&w), vec![("minecraft:item_frame", 1)]);
	}

	#[test]
	fn a_map_in_a_frame_shows_to_the_players_that_see_it() {
		let mut w = world(GameMode::Creative);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		let frame = hang(&mut w);
		let map = w.ctx.maps.create(MapData::new());
		give(&mut w, map.item().unwrap());
		interact(&mut w, frame);
		assert!(w.ctx.maps.get(map).unwrap().viewers().contains(&w.player));
		attack(&mut w, frame);
		assert!(!w.ctx.maps.get(map).unwrap().viewers().contains(&w.player));
	}

	#[test]
	fn a_frame_keeps_the_id_of_the_map() {
		let mut w = world(GameMode::Survival);
		give(&mut w, ItemStack::of("item_frame").unwrap());
		let frame = hang(&mut w);
		w.ctx.maps.create(MapData::new());
		w.ctx.maps.create(MapData::new());
		let map = w.ctx.maps.create(MapData::new());
		give(&mut w, map.item().unwrap());
		interact(&mut w, frame);
		assert_eq!(frame_item(&w, frame).as_ref().and_then(MapId::of), Some(map));
	}
}
