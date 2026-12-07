//! The block entities of generated blocks: the block entity type of each block, and the data that
//! the features and structures give them (loot tables, spawners, gateway exits).
//!
//! `BLOCK_ENTITY_BLOCKS` comes from the vanilla 26.3 classes: each block that is an `EntityBlock`,
//! with the block entity type whose `isValid` accepts its default state. Beds have no block entity
//! since 26.1.

use sandstone::protocol::game::world::block_state_table::BLOCKS;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use scaffolding_core::instance::block::block_index;
use scaffolding_core::instance::chunk::BlockEntity;
use std::sync::OnceLock;

/// Each block with a block entity and the type of its block entity, sorted by block name.
pub const BLOCK_ENTITY_BLOCKS: &[(&str, &str)] = &[
	("minecraft:acacia_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:acacia_shelf", "minecraft:shelf"),
	("minecraft:acacia_sign", "minecraft:sign"),
	("minecraft:acacia_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:acacia_wall_sign", "minecraft:sign"),
	("minecraft:bamboo_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:bamboo_shelf", "minecraft:shelf"),
	("minecraft:bamboo_sign", "minecraft:sign"),
	("minecraft:bamboo_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:bamboo_wall_sign", "minecraft:sign"),
	("minecraft:barrel", "minecraft:barrel"),
	("minecraft:beacon", "minecraft:beacon"),
	("minecraft:bee_nest", "minecraft:beehive"),
	("minecraft:beehive", "minecraft:beehive"),
	("minecraft:bell", "minecraft:bell"),
	("minecraft:birch_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:birch_shelf", "minecraft:shelf"),
	("minecraft:birch_sign", "minecraft:sign"),
	("minecraft:birch_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:birch_wall_sign", "minecraft:sign"),
	("minecraft:black_banner", "minecraft:banner"),
	("minecraft:black_shulker_box", "minecraft:shulker_box"),
	("minecraft:black_wall_banner", "minecraft:banner"),
	("minecraft:blast_furnace", "minecraft:blast_furnace"),
	("minecraft:blue_banner", "minecraft:banner"),
	("minecraft:blue_shulker_box", "minecraft:shulker_box"),
	("minecraft:blue_wall_banner", "minecraft:banner"),
	("minecraft:brewing_stand", "minecraft:brewing_stand"),
	("minecraft:brown_banner", "minecraft:banner"),
	("minecraft:brown_shulker_box", "minecraft:shulker_box"),
	("minecraft:brown_wall_banner", "minecraft:banner"),
	("minecraft:calibrated_sculk_sensor", "minecraft:calibrated_sculk_sensor"),
	("minecraft:campfire", "minecraft:campfire"),
	("minecraft:chain_command_block", "minecraft:command_block"),
	("minecraft:cherry_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:cherry_shelf", "minecraft:shelf"),
	("minecraft:cherry_sign", "minecraft:sign"),
	("minecraft:cherry_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:cherry_wall_sign", "minecraft:sign"),
	("minecraft:chest", "minecraft:chest"),
	("minecraft:chiseled_bookshelf", "minecraft:chiseled_bookshelf"),
	("minecraft:command_block", "minecraft:command_block"),
	("minecraft:comparator", "minecraft:comparator"),
	("minecraft:conduit", "minecraft:conduit"),
	("minecraft:copper_chest", "minecraft:chest"),
	("minecraft:copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:crafter", "minecraft:crafter"),
	("minecraft:creaking_heart", "minecraft:creaking_heart"),
	("minecraft:creeper_head", "minecraft:skull"),
	("minecraft:creeper_wall_head", "minecraft:skull"),
	("minecraft:crimson_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:crimson_shelf", "minecraft:shelf"),
	("minecraft:crimson_sign", "minecraft:sign"),
	("minecraft:crimson_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:crimson_wall_sign", "minecraft:sign"),
	("minecraft:cyan_banner", "minecraft:banner"),
	("minecraft:cyan_shulker_box", "minecraft:shulker_box"),
	("minecraft:cyan_wall_banner", "minecraft:banner"),
	("minecraft:dark_oak_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:dark_oak_shelf", "minecraft:shelf"),
	("minecraft:dark_oak_sign", "minecraft:sign"),
	("minecraft:dark_oak_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:dark_oak_wall_sign", "minecraft:sign"),
	("minecraft:daylight_detector", "minecraft:daylight_detector"),
	("minecraft:decorated_pot", "minecraft:decorated_pot"),
	("minecraft:dispenser", "minecraft:dispenser"),
	("minecraft:dragon_head", "minecraft:skull"),
	("minecraft:dragon_wall_head", "minecraft:skull"),
	("minecraft:dropper", "minecraft:dropper"),
	("minecraft:enchanting_table", "minecraft:enchanting_table"),
	("minecraft:end_gateway", "minecraft:end_gateway"),
	("minecraft:end_portal", "minecraft:end_portal"),
	("minecraft:ender_chest", "minecraft:ender_chest"),
	("minecraft:exposed_copper_chest", "minecraft:chest"),
	("minecraft:exposed_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:furnace", "minecraft:furnace"),
	("minecraft:gray_banner", "minecraft:banner"),
	("minecraft:gray_shulker_box", "minecraft:shulker_box"),
	("minecraft:gray_wall_banner", "minecraft:banner"),
	("minecraft:green_banner", "minecraft:banner"),
	("minecraft:green_shulker_box", "minecraft:shulker_box"),
	("minecraft:green_wall_banner", "minecraft:banner"),
	("minecraft:hopper", "minecraft:hopper"),
	("minecraft:jigsaw", "minecraft:jigsaw"),
	("minecraft:jukebox", "minecraft:jukebox"),
	("minecraft:jungle_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:jungle_shelf", "minecraft:shelf"),
	("minecraft:jungle_sign", "minecraft:sign"),
	("minecraft:jungle_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:jungle_wall_sign", "minecraft:sign"),
	("minecraft:lectern", "minecraft:lectern"),
	("minecraft:light_blue_banner", "minecraft:banner"),
	("minecraft:light_blue_shulker_box", "minecraft:shulker_box"),
	("minecraft:light_blue_wall_banner", "minecraft:banner"),
	("minecraft:light_gray_banner", "minecraft:banner"),
	("minecraft:light_gray_shulker_box", "minecraft:shulker_box"),
	("minecraft:light_gray_wall_banner", "minecraft:banner"),
	("minecraft:lime_banner", "minecraft:banner"),
	("minecraft:lime_shulker_box", "minecraft:shulker_box"),
	("minecraft:lime_wall_banner", "minecraft:banner"),
	("minecraft:magenta_banner", "minecraft:banner"),
	("minecraft:magenta_shulker_box", "minecraft:shulker_box"),
	("minecraft:magenta_wall_banner", "minecraft:banner"),
	("minecraft:mangrove_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:mangrove_shelf", "minecraft:shelf"),
	("minecraft:mangrove_sign", "minecraft:sign"),
	("minecraft:mangrove_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:mangrove_wall_sign", "minecraft:sign"),
	("minecraft:moving_piston", "minecraft:piston"),
	("minecraft:oak_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:oak_shelf", "minecraft:shelf"),
	("minecraft:oak_sign", "minecraft:sign"),
	("minecraft:oak_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:oak_wall_sign", "minecraft:sign"),
	("minecraft:orange_banner", "minecraft:banner"),
	("minecraft:orange_shulker_box", "minecraft:shulker_box"),
	("minecraft:orange_wall_banner", "minecraft:banner"),
	("minecraft:oxidized_copper_chest", "minecraft:chest"),
	("minecraft:oxidized_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:pale_oak_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:pale_oak_shelf", "minecraft:shelf"),
	("minecraft:pale_oak_sign", "minecraft:sign"),
	("minecraft:pale_oak_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:pale_oak_wall_sign", "minecraft:sign"),
	("minecraft:piglin_head", "minecraft:skull"),
	("minecraft:piglin_wall_head", "minecraft:skull"),
	("minecraft:pink_banner", "minecraft:banner"),
	("minecraft:pink_shulker_box", "minecraft:shulker_box"),
	("minecraft:pink_wall_banner", "minecraft:banner"),
	("minecraft:player_head", "minecraft:skull"),
	("minecraft:player_wall_head", "minecraft:skull"),
	("minecraft:poplar_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:poplar_shelf", "minecraft:shelf"),
	("minecraft:poplar_sign", "minecraft:sign"),
	("minecraft:poplar_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:poplar_wall_sign", "minecraft:sign"),
	("minecraft:potent_sulfur", "minecraft:potent_sulfur"),
	("minecraft:purple_banner", "minecraft:banner"),
	("minecraft:purple_shulker_box", "minecraft:shulker_box"),
	("minecraft:purple_wall_banner", "minecraft:banner"),
	("minecraft:red_banner", "minecraft:banner"),
	("minecraft:red_shulker_box", "minecraft:shulker_box"),
	("minecraft:red_wall_banner", "minecraft:banner"),
	("minecraft:repeating_command_block", "minecraft:command_block"),
	("minecraft:sculk_catalyst", "minecraft:sculk_catalyst"),
	("minecraft:sculk_sensor", "minecraft:sculk_sensor"),
	("minecraft:sculk_shrieker", "minecraft:sculk_shrieker"),
	("minecraft:shulker_box", "minecraft:shulker_box"),
	("minecraft:skeleton_skull", "minecraft:skull"),
	("minecraft:skeleton_wall_skull", "minecraft:skull"),
	("minecraft:smoker", "minecraft:smoker"),
	("minecraft:soul_campfire", "minecraft:campfire"),
	("minecraft:spawner", "minecraft:mob_spawner"),
	("minecraft:spruce_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:spruce_shelf", "minecraft:shelf"),
	("minecraft:spruce_sign", "minecraft:sign"),
	("minecraft:spruce_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:spruce_wall_sign", "minecraft:sign"),
	("minecraft:structure_block", "minecraft:structure_block"),
	("minecraft:suspicious_gravel", "minecraft:brushable_block"),
	("minecraft:suspicious_sand", "minecraft:brushable_block"),
	("minecraft:test_block", "minecraft:test_block"),
	("minecraft:test_instance_block", "minecraft:test_instance_block"),
	("minecraft:trapped_chest", "minecraft:trapped_chest"),
	("minecraft:trial_spawner", "minecraft:trial_spawner"),
	("minecraft:vault", "minecraft:vault"),
	("minecraft:warped_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:warped_shelf", "minecraft:shelf"),
	("minecraft:warped_sign", "minecraft:sign"),
	("minecraft:warped_wall_hanging_sign", "minecraft:hanging_sign"),
	("minecraft:warped_wall_sign", "minecraft:sign"),
	("minecraft:waxed_copper_chest", "minecraft:chest"),
	("minecraft:waxed_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:waxed_exposed_copper_chest", "minecraft:chest"),
	("minecraft:waxed_exposed_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:waxed_oxidized_copper_chest", "minecraft:chest"),
	("minecraft:waxed_oxidized_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:waxed_weathered_copper_chest", "minecraft:chest"),
	("minecraft:waxed_weathered_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:weathered_copper_chest", "minecraft:chest"),
	("minecraft:weathered_copper_golem_statue", "minecraft:copper_golem_statue"),
	("minecraft:white_banner", "minecraft:banner"),
	("minecraft:white_shulker_box", "minecraft:shulker_box"),
	("minecraft:white_wall_banner", "minecraft:banner"),
	("minecraft:wither_skeleton_skull", "minecraft:skull"),
	("minecraft:wither_skeleton_wall_skull", "minecraft:skull"),
	("minecraft:yellow_banner", "minecraft:banner"),
	("minecraft:yellow_shulker_box", "minecraft:shulker_box"),
	("minecraft:yellow_wall_banner", "minecraft:banner"),
	("minecraft:zombie_head", "minecraft:skull"),
	("minecraft:zombie_wall_head", "minecraft:skull"),
];

/// The block entity type of the block of a state (`BlockState.hasBlockEntity`), or `None`.
pub fn block_entity_type(state: i32) -> Option<&'static str> {
	static TABLE: OnceLock<Vec<Option<&'static str>>> = OnceLock::new();
	let table = TABLE.get_or_init(|| {
		BLOCKS
			.iter()
			.map(|info| BLOCK_ENTITY_BLOCKS.binary_search_by(|(block, _)| (*block).cmp(info.name)).ok().map(|i| BLOCK_ENTITY_BLOCKS[i].1))
			.collect()
	});
	block_index(state).and_then(|i| table.get(i).copied().flatten())
}

/// The empty block entity of the block of a state, or `None` if the block has no block entity.
pub fn default_block_entity(state: i32) -> Option<BlockEntity> {
	block_entity_type(state).and_then(BlockEntity::empty)
}

/// The data of a container with a loot table (`RandomizableContainer.setLootTable`):
/// `LootTable` and, if the seed is not 0, `LootTableSeed`.
pub fn loot_data(table: &str, seed: i64) -> NbtCompound {
	let mut data = NbtCompound::new_no_name();
	add_loot(&mut data, table, seed);
	data
}

/// Add a loot table and its seed to block entity or entity data.
pub fn add_loot(data: &mut NbtCompound, table: &str, seed: i64) {
	data.add("LootTable", table);
	if seed != 0 {
		data.add("LootTableSeed", NbtTag::Long(seed));
	}
}

/// A bee in a nest (`BeehiveBlockEntity.Occupant.create`): it leaves after 600 ticks in the
/// nest.
pub fn bee_occupant(ticks_in_hive: i32) -> NbtCompound {
	let mut entity = NbtCompound::new_no_name();
	entity.add("id", "minecraft:bee");
	let mut bee = NbtCompound::new_no_name();
	bee.add("entity_data", entity);
	bee.add("ticks_in_hive", NbtTag::Int(ticks_in_hive));
	bee.add("min_ticks_in_hive", NbtTag::Int(600));
	bee
}

/// `BlockPos.asLong`: a block position packed in a long (26 bits X, 26 bits Z, 12 bits Y).
pub fn block_pos_as_long(x: i32, y: i32, z: i32) -> i64 {
	((i64::from(x) & 0x3FF_FFFF) << 38) | ((i64::from(z) & 0x3FF_FFFF) << 12) | (i64::from(y) & 0xFFF)
}

/// The data of a spawner of one entity type (`BaseSpawner.setEntityId`): `SpawnData` with the
/// entity, and the default delays and ranges that vanilla saves.
pub fn spawner_data(entity: &str) -> NbtCompound {
	let mut entity_tag = NbtCompound::new_no_name();
	entity_tag.add("id", entity);
	let mut spawn_data = NbtCompound::new_no_name();
	spawn_data.add("entity", entity_tag);
	let mut data = NbtCompound::new_no_name();
	data.add("SpawnData", spawn_data);
	data.add("SpawnPotentials", NbtTag::List(sandstone::protocol_types::datatypes::nbt::NbtList::new()));
	for (name, value) in [
		("Delay", 20),
		("MinSpawnDelay", 200),
		("MaxSpawnDelay", 800),
		("SpawnCount", 4),
		("MaxNearbyEntities", 6),
		("RequiredPlayerRange", 16),
		("SpawnRange", 4),
	] {
		data.add(name, NbtTag::Short(value));
	}
	data
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::instance::block::default_state;

	#[test]
	fn block_entity_types() {
		assert!(BLOCK_ENTITY_BLOCKS.windows(2).all(|w| w[0].0 < w[1].0), "sorted for the search");
		let ty = |name: &str| block_entity_type(default_state(name).unwrap());
		assert_eq!(ty("chest"), Some("minecraft:chest"));
		assert_eq!(ty("spawner"), Some("minecraft:mob_spawner"));
		assert_eq!(ty("oak_wall_sign"), Some("minecraft:sign"));
		assert_eq!(ty("bee_nest"), Some("minecraft:beehive"));
		assert_eq!(ty("suspicious_sand"), Some("minecraft:brushable_block"));
		assert_eq!(ty("stone"), None);
		assert_eq!(ty("red_bed"), None);
		assert_eq!(BLOCK_ENTITY_BLOCKS.len(), 191);
	}
}
