//! The attributes of players: a base value and modifiers for each attribute, like vanilla. The
//! client gets the changes (Update Attributes) at the end of the tick.
//!
//! The vanilla client moves its own player, so the server must send the attributes that change
//! the movement: the movement speed (speed, slowness, powder snow), and the attack speed (haste,
//! mining fatigue, `PvpPlugin`). The other plugins of this crate use this module, so their
//! modifiers do not replace each other.
//!
//! ```ignore
//! attributes::set_modifier(ctx, player, attribute::MOVEMENT_SPEED, "myplugin:boost", 0.5, Operation::AddMultipliedTotal);
//! attributes::remove_modifier(ctx, player, attribute::MOVEMENT_SPEED, "myplugin:boost");
//! ```

use scaffolding_core::entity::attribute;
use scaffolding_core::event::{PlayerToggleSprint, ServerTick};
use scaffolding_core::sandstone::protocol::packets::packet_parts::{AttributeProperty, ModifierData, ModifierOperation};
use scaffolding_core::sandstone::protocol::packets::{Packet, UpdateAttributesPacket};
use scaffolding_core::sandstone::protocol_types::datatypes::internal_types::Identifier;
use scaffolding_core::sandstone::protocol_types::datatypes::var_types::VarInt;
use scaffolding_core::{GameContext, PlayerId, Priority};
use std::collections::{BTreeMap, BTreeSet};

/// The vanilla modifier of a sprinting player. The client adds it when the player starts to
/// sprint, and an update of the movement speed removes it, so the server sends it too.
pub const SPRINTING_MODIFIER: &str = "minecraft:sprinting";
const SPRINTING_AMOUNT: f64 = 0.3;

/// How a modifier changes the value (the vanilla order: all `AddValue`, then all
/// `AddMultipliedBase`, then each `AddMultipliedTotal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
	/// Add the amount to the base.
	AddValue,
	/// Add the amount times the base.
	AddMultipliedBase,
	/// Multiply the value by 1 + the amount.
	AddMultipliedTotal,
}

impl Operation {
	fn to_protocol(self) -> ModifierOperation {
		match self {
			Operation::AddValue => ModifierOperation::AddSubtractAmount,
			Operation::AddMultipliedBase => ModifierOperation::AddSubtractPercentage,
			Operation::AddMultipliedTotal => ModifierOperation::MultiplyPercentage,
		}
	}
}

/// One attribute modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Modifier {
	/// The ID, for example `"minecraft:effect.speed"`. One attribute has one modifier for each ID.
	pub id: String,
	pub amount: f64,
	pub operation: Operation,
}

#[derive(Debug, Clone, PartialEq)]
struct Attribute {
	base: f64,
	modifiers: Vec<Modifier>,
}

impl Attribute {
	fn value(&self) -> f64 {
		let mut value = self.base;
		for m in self.modifiers.iter().filter(|m| m.operation == Operation::AddValue) {
			value += m.amount;
		}
		let base = value;
		for m in self.modifiers.iter().filter(|m| m.operation == Operation::AddMultipliedBase) {
			value += base * m.amount;
		}
		for m in self.modifiers.iter().filter(|m| m.operation == Operation::AddMultipliedTotal) {
			value *= 1.0 + m.amount;
		}
		value
	}
}

/// The attributes of a player that differ from the vanilla defaults (an attachment).
#[derive(Debug, Default)]
pub struct PlayerAttributes {
	attributes: BTreeMap<i32, Attribute>,
	/// The attributes that the client must get.
	dirty: BTreeSet<i32>,
}

impl PlayerAttributes {
	/// The value with all modifiers, or the vanilla default.
	pub fn value(&self, id: i32) -> f64 {
		self.attributes.get(&id).map_or_else(|| default_base(id), Attribute::value)
	}

	pub fn base(&self, id: i32) -> f64 {
		self.attributes.get(&id).map_or_else(|| default_base(id), |a| a.base)
	}

	pub fn modifiers(&self, id: i32) -> &[Modifier] {
		self.attributes.get(&id).map_or(&[], |a| &a.modifiers)
	}

	fn entry(&mut self, id: i32) -> &mut Attribute {
		self.attributes.entry(id).or_insert_with(|| Attribute {
			base: default_base(id),
			modifiers: Vec::new(),
		})
	}
}

/// The vanilla base value of a player attribute.
pub fn default_base(id: i32) -> f64 {
	match id {
		attribute::MOVEMENT_SPEED => 0.1,
		attribute::ATTACK_SPEED => 4.0,
		attribute::ATTACK_DAMAGE => 1.0,
		attribute::MAX_HEALTH => 20.0,
		attribute::JUMP_STRENGTH => 0.42,
		attribute::SAFE_FALL_DISTANCE => 3.0,
		attribute::ENTITY_INTERACTION_RANGE => 3.0,
		attribute::BLOCK_INTERACTION_RANGE => 4.5,
		attribute::STEP_HEIGHT => 0.6,
		attribute::GRAVITY => 0.08,
		attribute::SCALE | attribute::BLOCK_BREAK_SPEED | attribute::FALL_DAMAGE_MULTIPLIER | attribute::MOVEMENT_EFFICIENCY => 1.0,
		attribute::SNEAKING_SPEED => 0.3,
		attribute::FLYING_SPEED => 0.02,
		attribute::BURNING_TIME | attribute::SUBMERGED_MINING_SPEED => 0.2,
		_ => 0.0,
	}
}

/// The value of an attribute of a player, with all modifiers.
pub fn value(ctx: &GameContext, player: PlayerId, id: i32) -> f64 {
	ctx.players.get(player).and_then(|p| p.get::<PlayerAttributes>()).map_or_else(|| default_base(id), |a| a.value(id))
}

fn attributes_mut(ctx: &mut GameContext, player: PlayerId) -> Option<&mut PlayerAttributes> {
	start_sync(ctx);
	ctx.players.get_mut(player).map(|p| p.attachments_mut().get_or_insert_with(PlayerAttributes::default))
}

/// Set the base value of an attribute. The client gets it at the end of the tick.
pub fn set_base(ctx: &mut GameContext, player: PlayerId, id: i32, base: f64) {
	if !base.is_finite() {
		return;
	}
	let Some(attributes) = attributes_mut(ctx, player) else { return };
	let entry = attributes.entry(id);
	if entry.base != base {
		entry.base = base;
		attributes.dirty.insert(id);
	}
}

/// Add a modifier, or replace the modifier with the same ID.
pub fn set_modifier(ctx: &mut GameContext, player: PlayerId, id: i32, modifier: &str, amount: f64, operation: Operation) {
	if !amount.is_finite() {
		return;
	}
	let Some(attributes) = attributes_mut(ctx, player) else { return };
	let new = Modifier {
		id: modifier.to_string(),
		amount,
		operation,
	};
	let entry = attributes.entry(id);
	match entry.modifiers.iter_mut().find(|m| m.id == modifier) {
		Some(old) if *old == new => return,
		Some(old) => *old = new,
		None => entry.modifiers.push(new),
	}
	attributes.dirty.insert(id);
}

/// Remove a modifier. Returns false if the attribute did not have it.
pub fn remove_modifier(ctx: &mut GameContext, player: PlayerId, id: i32, modifier: &str) -> bool {
	let Some(attributes) = ctx.players.get_mut(player).and_then(|p| p.get_mut::<PlayerAttributes>()) else {
		return false;
	};
	let Some(entry) = attributes.attributes.get_mut(&id) else { return false };
	let before = entry.modifiers.len();
	entry.modifiers.retain(|m| m.id != modifier);
	if entry.modifiers.len() == before {
		return false;
	}
	attributes.dirty.insert(id);
	true
}

#[derive(Default)]
struct SyncStarted;

/// Send the changed attributes at the end of each tick (one listener for all plugins).
fn start_sync(ctx: &mut GameContext) {
	if ctx.resources.get::<SyncStarted>().is_some() {
		return;
	}
	ctx.resources.insert(SyncStarted);
	ctx.events.listen::<ServerTick>().priority(Priority::MONITOR).handle(|ctx, _| sync(ctx));
	// A new sprint state changes the speed that the client must have.
	ctx.events.listen::<PlayerToggleSprint>().priority(Priority::MONITOR).ignore_cancelled().handle(|ctx, e| {
		if let Some(a) = ctx.players.get_mut(e.player).and_then(|p| p.get_mut::<PlayerAttributes>())
			&& !a.modifiers(attribute::MOVEMENT_SPEED).is_empty()
		{
			a.dirty.insert(attribute::MOVEMENT_SPEED);
		}
	});
}

fn sync(ctx: &mut GameContext) {
	for (_, p) in ctx.players.iter_mut() {
		let sprinting = p.is_sprinting();
		let entity_id = p.entity_id();
		let Some(attributes) = p.get_mut::<PlayerAttributes>() else { continue };
		if attributes.dirty.is_empty() {
			continue;
		}
		let dirty = std::mem::take(&mut attributes.dirty);
		let properties: Vec<AttributeProperty> = dirty
			.into_iter()
			.filter_map(|id| {
				let a = attributes.attributes.get(&id)?;
				let mut modifiers: Vec<ModifierData> = a
					.modifiers
					.iter()
					.filter_map(|m| {
						Some(ModifierData {
							id: m.id.parse::<Identifier>().ok()?,
							amount: m.amount,
							operation: m.operation.to_protocol(),
						})
					})
					.collect();
				if id == attribute::MOVEMENT_SPEED && sprinting && !a.modifiers.iter().any(|m| m.id == SPRINTING_MODIFIER) {
					modifiers.push(ModifierData {
						id: SPRINTING_MODIFIER.parse::<Identifier>().ok()?,
						amount: SPRINTING_AMOUNT,
						operation: ModifierOperation::MultiplyPercentage,
					});
				}
				Some(AttributeProperty {
					id: VarInt(id),
					value: a.base,
					modifiers: modifiers.into(),
				})
			})
			.collect();
		if !properties.is_empty() {
			p.connection.send(Packet::UpdateAttributes(UpdateAttributesPacket::new(VarInt(entity_id), properties.into())));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn vanilla_order_of_operations() {
		let a = Attribute {
			base: 0.1,
			modifiers: vec![
				Modifier {
					id: "a".into(),
					amount: 0.4,
					operation: Operation::AddMultipliedTotal,
				},
				Modifier {
					id: "b".into(),
					amount: 0.1,
					operation: Operation::AddValue,
				},
				Modifier {
					id: "c".into(),
					amount: 0.5,
					operation: Operation::AddMultipliedBase,
				},
			],
		};
		// (0.1 + 0.1) * (1 + 0.5) * 1.4
		assert!((a.value() - 0.42).abs() < 1e-9);
		assert_eq!(default_base(attribute::MOVEMENT_SPEED), 0.1);
	}
}
