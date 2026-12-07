use scaffolding_core::entity::EquipmentSlot;
use scaffolding_core::entity::damage::DamageType;
use scaffolding_core::event::EntityDamage;
use scaffolding_core::sandstone::protocol::game::player::inventory::components::StructuredComponent;
use scaffolding_core::{EntityRef, GameContext, ItemStack};

// Built-in attribute registry IDs (26.3).
const ARMOR: i32 = 1;
const ARMOR_TOUGHNESS: i32 = 2;
pub(super) const ATTACK_DAMAGE: i32 = 3;
pub(super) const ATTACK_SPEED: i32 = 5;

const ARMOR_SLOTS: [(EquipmentSlot, i32); 4] = [(EquipmentSlot::Feet, 4), (EquipmentSlot::Legs, 5), (EquipmentSlot::Chest, 6), (EquipmentSlot::Head, 7)];

fn attribute(items: &[(i32, &ItemStack)], id: i32, base: f64) -> f64 {
	let (mut add, mut scale, mut multiply) = (0.0, 0.0, 1.0);
	let mut seen = std::collections::HashSet::new();
	for &(slot, item) in items {
		if let Some(StructuredComponent::AttributeModifiers(list)) = item.component(16) {
			for entry in list.entries.slice() {
				if entry.attribute_id.0 != id || !entry.value.is_finite() || !matches_slot(entry.slot.0, slot) || !seen.insert(entry.modifier_id.clone()) {
					continue;
				}
				match entry.operation.0 {
					0 => add += entry.value,
					1 => scale += entry.value,
					2 => multiply *= 1.0 + entry.value,
					_ => {}
				}
			}
		} else if !item.removed_components().contains(&16) {
			add += default_modifier(item.name(), id, slot);
		}
	}
	let value = (base + add) * (1.0 + scale) * multiply;
	if value.is_finite() {
		value
	} else {
		base
	}
}

fn matches_slot(group: i32, slot: i32) -> bool {
	group == 0 || group == slot || group == 3 && matches!(slot, 1 | 2) || group == 8 && (4..=7).contains(&slot)
}

pub(super) fn weapon_attribute(item: Option<&ItemStack>, id: i32, base: f64) -> f64 {
	item.map_or(base, |item| attribute(&[(1, item)], id, base))
}

fn default_modifier(name: &str, id: i32, slot: i32) -> f64 {
	let name = name.trim_start_matches("minecraft:");
	let Some((material, kind)) = name.split_once('_') else {
		return if name == "trident" && slot == 1 {
			match id {
				ATTACK_DAMAGE => 8.0,
				ATTACK_SPEED => -2.9,
				_ => 0.0,
			}
		} else if name == "mace" && slot == 1 {
			match id {
				ATTACK_DAMAGE => 5.0,
				ATTACK_SPEED => -3.4,
				_ => 0.0,
			}
		} else {
			0.0
		};
	};
	if slot == 1 {
		let tier = match material {
			"wooden" | "golden" => 0.0,
			"stone" => 1.0,
			"copper" => 1.0,
			"iron" => 2.0,
			"diamond" => 3.0,
			"netherite" => 4.0,
			_ => return 0.0,
		};
		let (damage, speed) = match kind {
			"sword" => (3.0 + tier, -2.4),
			"axe" => (
				match material {
					"wooden" | "golden" => 6.0,
					"netherite" => 9.0,
					_ => 8.0,
				},
				match material {
					"wooden" | "stone" => -3.2,
					"copper" | "iron" => -3.1,
					_ => -3.0,
				},
			),
			"pickaxe" => (1.0 + tier, -2.8),
			"shovel" => (1.5 + tier, -3.0),
			"hoe" => (
				0.0,
				match material {
					"wooden" | "golden" => -3.0,
					"stone" | "copper" => -2.0,
					"iron" => -1.0,
					_ => 0.0,
				},
			),
			_ => return 0.0,
		};
		return match id {
			ATTACK_DAMAGE => damage,
			ATTACK_SPEED => speed,
			_ => 0.0,
		};
	}
	let expected = match kind {
		"boots" => 4,
		"leggings" => 5,
		"chestplate" => 6,
		"helmet" => 7,
		"shell" if material == "turtle" => 7,
		_ => return 0.0,
	};
	if expected != slot {
		return 0.0;
	}
	let (armor, toughness) = match material {
		"leather" => ([1, 2, 3, 1], 0),
		"golden" => ([1, 3, 5, 2], 0),
		"chainmail" => ([1, 4, 5, 2], 0),
		"copper" => ([1, 3, 4, 2], 0),
		"iron" => ([2, 5, 6, 2], 0),
		"diamond" => ([3, 6, 8, 3], 2),
		"netherite" => ([3, 6, 8, 3], 3),
		"turtle" => ([0, 0, 0, 2], 0),
		_ => return 0.0,
	};
	match id {
		ARMOR => armor[(slot - 4) as usize] as f64,
		ARMOR_TOUGHNESS => toughness as f64,
		_ => 0.0,
	}
}

pub(super) fn shield_disable_ticks(item: &ItemStack) -> u64 {
	match item.component(29) {
		Some(StructuredComponent::Weapon(weapon)) => (weapon.disable_blocking_for * 20.0).clamp(0.0, 1200.0) as u64,
		_ if item.name().ends_with("_axe") && !item.removed_components().contains(&29) => 100,
		_ => 0,
	}
}

pub(super) fn enchantment(item: &ItemStack, enchantment: i32) -> i32 {
	match item.component(13) {
		Some(StructuredComponent::Enchantments(list)) => list.entries.slice().iter().find(|e| e.type_id.0 == enchantment).map_or(0, |e| e.level.0.clamp(0, 255)),
		_ => 0,
	}
}

pub(super) fn reduce_damage(ctx: &GameContext, e: &mut EntityDamage) {
	let items: Vec<_> = ARMOR_SLOTS
		.into_iter()
		.chain([(EquipmentSlot::MainHand, 1), (EquipmentSlot::OffHand, 2)])
		.filter_map(|(slot, group)| {
			let item = match e.target {
				EntityRef::Player(id) => ctx.players.get(id)?.inventory().equipment(slot),
				EntityRef::Entity(id) => ctx.entities.get(id)?.equipment().get(slot),
			};
			item.map(|item| (group, item))
		})
		.collect();
	let ty = e.source.damage_type;
	if !ty.is_in_tag("minecraft:bypasses_armor") && e.amount > 0.0 {
		let armor = attribute(&items, ARMOR, 0.0).clamp(0.0, 30.0) as f32;
		let toughness = attribute(&items, ARMOR_TOUGHNESS, 0.0).clamp(0.0, 20.0) as f32;
		let effective = (armor - e.amount / (2.0 + toughness / 4.0)).max(armor * 0.2).min(20.0);
		e.amount *= 1.0 - effective / 25.0;
	}
	if ty.is_in_tag("minecraft:bypasses_enchantments") {
		return;
	}
	let protection: i32 = items
		.iter()
		.filter(|(slot, _)| (4..=7).contains(slot))
		.map(|(_, item)| {
			let mut points = if ty.is_in_tag("minecraft:bypasses_invulnerability") {
				0
			} else {
				enchantment(item, 28)
			};
			if ty.is_in_tag("minecraft:is_fire") {
				points += 2 * enchantment(item, 11);
			}
			if ty.is_in_tag("minecraft:is_explosion") {
				points += 2 * enchantment(item, 3);
			}
			if ty.is_in_tag("minecraft:is_projectile") {
				points += 2 * enchantment(item, 27);
			}
			if ty == DamageType::FALL {
				points += 3 * enchantment(item, 9);
			}
			points
		})
		.sum();
	e.amount *= 1.0 - protection.min(20) as f32 * 0.04;
}
