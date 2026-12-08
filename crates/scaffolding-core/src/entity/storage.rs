//! Entity snapshots for chunk saves. Runtime IDs and client tracking state are rebuilt on load.

use super::{DroppedItem, Entity, EntityType, EquipmentSlot, ItemLifetime};
use crate::item::ItemStack;
use crate::player::Vec3;
use crate::player::store::SavedAttachments;
use anyhow::{Context, anyhow, ensure};
use sandstone::protocol::game::entity::EntityMetadata;
use sandstone::protocol::game::player::inventory::slotdata::SlotData;
use sandstone::protocol::game::world::anvil::DATA_VERSION;
use sandstone::protocol::serialization::{McDeserialize, McDeserializer, McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::nbt::{NbtByteArray, NbtCompound, NbtTag};
use std::collections::BTreeMap;
use uuid::Uuid;

pub(crate) struct DormantEntity {
	pub entity: Entity,
	pub vehicle: Option<Uuid>,
}

type SavePluginData = fn(&Entity) -> Option<NbtCompound>;
type LoadPluginData = fn(&mut Entity, &NbtCompound) -> anyhow::Result<()>;

/// Codecs for plugin-owned entity state that should survive a server restart.
#[derive(Default)]
pub struct EntityPersistence {
	codecs: BTreeMap<&'static str, (SavePluginData, LoadPluginData)>,
}

impl EntityPersistence {
	/// Register a namespaced key. `save` returns data only for entities the plugin manages.
	/// `load` can attach state or install a behavior before that entity starts ticking.
	/// Returns false if the key is already registered.
	pub fn register(&mut self, key: &'static str, save: fn(&Entity) -> Option<NbtCompound>, load: fn(&mut Entity, &NbtCompound) -> anyhow::Result<()>) -> bool {
		let std::collections::btree_map::Entry::Vacant(entry) = self.codecs.entry(key) else {
			return false;
		};
		entry.insert((save, load));
		true
	}

	fn save(&self, entity: &Entity) -> NbtCompound {
		let mut nbt = entity.saved_plugin_data.as_deref().cloned().unwrap_or_else(NbtCompound::new_no_name);
		for (&key, (save, _)) in &self.codecs {
			if let Some(data) = save(entity) {
				nbt.add(key, data);
			}
		}
		nbt
	}

	fn load(&self, entity: &mut Entity, saved: &NbtCompound) {
		let mut unread = saved.clone();
		for (&key, (_, load)) in &self.codecs {
			if let Some(NbtTag::Compound(data)) = saved.get(key) {
				match load(entity, data) {
					Ok(()) => unread.remove(key),
					Err(e) => log::warn!("Cannot load entity data {key}: {e:#}"),
				}
			}
		}
		if unread.iter().next().is_some() {
			entity.saved_plugin_data = Some(Box::new(unread));
		}
	}
}

impl Entity {
	pub(crate) fn chunk_snapshot(&self, attachments: &SavedAttachments, persistence: &EntityPersistence, vehicle: Option<Uuid>) -> anyhow::Result<NbtCompound> {
		let mut nbt = NbtCompound::new_no_name();
		nbt.add("id", self.entity_type.name());
		nbt.add("uuid", self.uuid.to_string());
		nbt.add("pos", vec![self.position.x, self.position.y, self.position.z]);
		nbt.add("motion", vec![self.velocity.x, self.velocity.y, self.velocity.z]);
		nbt.add("rotation", vec![self.yaw, self.pitch, self.head_yaw]);
		nbt.add("spawn_rotation", vec![self.spawn_rotation.0, self.spawn_rotation.1]);
		nbt.add("on_ground", self.on_ground);
		nbt.add("invulnerable", self.invulnerable);
		nbt.add("spawn_data", self.data);
		nbt.add("view_distance", self.tracked.view_distance);
		nbt.add("protocol_data_version", DATA_VERSION);
		if let Some(vehicle) = vehicle {
			nbt.add("vehicle", vehicle.to_string());
		}
		if let Some(health) = &self.health {
			nbt.add("health", vec![health.current(), health.max(), health.absorption()]);
		}
		if let Some(metadata) = self.tracked.metadata.full() {
			nbt.add("metadata", protocol_bytes(&metadata)?);
		}
		let mut equipment = NbtCompound::new_no_name();
		for slot in EquipmentSlot::ALL {
			if let Some(item) = self.tracked.equipment.get(slot) {
				equipment.add(equipment_key(slot), save_stack(item)?);
			}
		}
		nbt.add("equipment", equipment);
		if let Some(item) = &self.dropped {
			let mut dropped = save_stack(&item.stack)?;
			dropped.add("age", item.age as i64);
			dropped.add("pickup_delay", i64::from(item.pickup_delay));
			dropped.add("merge", item.merge);
			if let Some(lifetime) = item.lifetime {
				if let Some(ticks) = lifetime.ticks() {
					dropped.add("lifetime", ticks as i64);
				} else {
					dropped.add("never_despawns", true);
				}
			}
			nbt.add("dropped_item", dropped);
		}
		if let Some(physics) = &self.physics {
			nbt.add("physics", serde_json::to_string(physics)?);
		}
		if let Some(profile) = &self.profile {
			nbt.add("profile", serde_json::to_string(profile)?);
		}
		if let Some(facing) = self.per_viewer_facing {
			nbt.add("per_viewer_facing", serde_json::to_string(&facing)?);
		}
		nbt.add("attachments", attachments.save(&self.attachments));
		nbt.add("plugin_data", persistence.save(self));
		Ok(nbt)
	}

	pub(crate) fn from_chunk_snapshot(nbt: &NbtCompound, attachments: &SavedAttachments, persistence: &EntityPersistence) -> anyhow::Result<DormantEntity> {
		let kind = nbt.get_string("id").and_then(|id| EntityType::from_name(&id)).context("unknown entity type")?;
		let uuid = nbt.get_string("uuid").context("missing entity UUID")?.parse()?;
		let [x, y, z] = numbers(nbt, "pos")?;
		let [vx, vy, vz] = numbers(nbt, "motion")?;
		let [yaw, pitch, head_yaw] = numbers(nbt, "rotation")?;
		let [spawn_yaw, spawn_pitch] = numbers(nbt, "spawn_rotation")?;
		let position = Vec3::new(x, y, z);
		let velocity = Vec3::new(vx, vy, vz);
		ensure!(
			position.is_finite() && velocity.is_finite() && [yaw, pitch, head_yaw, spawn_yaw, spawn_pitch].iter().all(|v: &f32| v.is_finite()),
			"non-finite entity placement"
		);
		let mut entity = Entity::new(kind, position).with_uuid(uuid).with_rotation(yaw, pitch);
		entity.head_yaw = head_yaw;
		entity.spawn_rotation = (spawn_yaw, spawn_pitch);
		entity.on_ground = nbt.get_bool("on_ground").unwrap_or(false);
		entity.invulnerable = nbt.get_bool("invulnerable").unwrap_or(false);
		entity.velocity = velocity;
		if let Some(NbtTag::Int(data)) = nbt.get("spawn_data") {
			entity.data = *data;
		}
		if let Some(NbtTag::Int(distance)) = nbt.get("view_distance") {
			entity.tracked.view_distance = *distance;
		}
		let same_protocol = nbt.get("protocol_data_version") == Some(&NbtTag::Int(DATA_VERSION));
		if same_protocol && let Some(NbtTag::ByteArray(data)) = nbt.get("metadata") {
			match read_protocol_bytes::<EntityMetadata>(data) {
				Ok(metadata) => {
					for entry in metadata.entries {
						entity.tracked.metadata.set(entry.index, entry.value);
					}
				}
				Err(e) => log::warn!("Cannot restore metadata for entity {uuid}: {e:#}"),
			}
		}
		if let Some(health) = &mut entity.health
			&& let Ok([current, max, absorption]) = numbers(nbt, "health")
		{
			health.set_max(max);
			health.set(current);
			health.set_absorption(absorption);
		}
		if let Some(NbtTag::Compound(equipment)) = nbt.get("equipment") {
			for slot in EquipmentSlot::ALL {
				if let Some(NbtTag::Compound(item)) = equipment.get(equipment_key(slot)) {
					entity.tracked.equipment.set(slot, load_stack(item, same_protocol));
				}
			}
		}
		if let Some(NbtTag::Compound(dropped)) = nbt.get("dropped_item") {
			let stack = load_stack(dropped, same_protocol).context("invalid saved item stack")?;
			let mut item = DroppedItem::new(stack);
			if let Some(NbtTag::Long(age)) = dropped.get("age") {
				item.age = *age as u64;
			}
			if let Some(NbtTag::Long(delay)) = dropped.get("pickup_delay") {
				item.pickup_delay = u32::try_from(*delay).unwrap_or(item.pickup_delay);
			}
			item.merge = dropped.get_bool("merge").unwrap_or(true);
			item.lifetime = match dropped.get("lifetime") {
				Some(NbtTag::Long(ticks)) => Some(ItemLifetime::Ticks(*ticks as u64)),
				_ if dropped.get_bool("never_despawns") == Some(true) => Some(ItemLifetime::Never),
				_ => None,
			};
			entity.tracked.metadata.set(super::item::ITEM_INDEX, super::item::render_stack(&item.stack));
			entity.dropped = Some(Box::new(item));
		}
		entity.physics = json(nbt, "physics")?;
		entity.profile = json(nbt, "profile")?;
		entity.per_viewer_facing = json(nbt, "per_viewer_facing")?;
		if let Some(NbtTag::Compound(saved)) = nbt.get("attachments") {
			attachments.load(saved, &mut entity.attachments);
		}
		if let Some(NbtTag::Compound(saved)) = nbt.get("plugin_data") {
			persistence.load(&mut entity, saved);
		}
		let vehicle = nbt.get_string("vehicle").and_then(|uuid| uuid.parse().ok());
		Ok(DormantEntity {
			entity,
			vehicle,
		})
	}

	/// Rust behaviors and unregistered attachments can carry arbitrary runtime state.
	pub(crate) fn needs_runtime_state(&self) -> bool {
		self.behavior.is_some() || !self.attachments.is_empty() || self.dropped.as_ref().is_some_and(|item| item.thrower.is_some())
	}

	pub(crate) fn reset_tracking(&mut self) {
		let mut tracked = super::Tracked::new(self.tracked.view_distance);
		tracked.metadata = std::mem::take(&mut self.tracked.metadata);
		tracked.equipment = std::mem::take(&mut self.tracked.equipment);
		self.tracked = tracked;
	}
}

fn protocol_bytes(value: &impl McSerialize) -> anyhow::Result<NbtTag> {
	let mut serializer = McSerializer::new();
	value.mc_serialize(&mut serializer).map_err(|e| anyhow!("cannot encode saved entity data: {e:?}"))?;
	Ok(NbtTag::ByteArray(NbtByteArray::new(serializer.output.into_iter().map(|b| b as i8).collect())))
}

fn read_protocol_bytes<T: McDeserialize>(data: &NbtByteArray) -> anyhow::Result<T> {
	let bytes: Vec<u8> = data.list.iter().map(|&b| b as u8).collect();
	T::mc_deserialize(&mut McDeserializer::new(&bytes)).map_err(|e| anyhow!("cannot decode saved entity data: {e:?}"))
}

fn save_stack(stack: &ItemStack) -> anyhow::Result<NbtCompound> {
	let mut nbt = stack.to_nbt();
	// Keep components the vanilla NBT writer does not support yet.
	nbt.add("slot", protocol_bytes(&stack.to_slot())?);
	Ok(nbt)
}

fn load_stack(nbt: &NbtCompound, same_protocol: bool) -> Option<ItemStack> {
	if same_protocol
		&& let Some(NbtTag::ByteArray(data)) = nbt.get("slot")
		&& let Ok(slot) = read_protocol_bytes::<SlotData>(data)
		&& let Some(stack) = ItemStack::from_slot(&slot)
	{
		return Some(stack);
	}
	ItemStack::from_nbt(nbt)
}

fn numbers<T, const N: usize>(nbt: &NbtCompound, key: &str) -> anyhow::Result<[T; N]>
where
	T: TryFrom<NbtTag>,
{
	let Some(NbtTag::List(list)) = nbt.get(key) else {
		return Err(anyhow!("missing entity {key}"));
	};
	list.list
		.iter()
		.cloned()
		.map(|tag| T::try_from(tag).map_err(|_| anyhow!("invalid entity {key}")))
		.collect::<anyhow::Result<Vec<_>>>()?
		.try_into()
		.map_err(|_| anyhow!("invalid length of entity {key}"))
}

fn json<T: serde::de::DeserializeOwned>(nbt: &NbtCompound, key: &str) -> anyhow::Result<Option<T>> {
	nbt.get_string(key)
		.map(|value| serde_json::from_str(&value).with_context(|| format!("invalid entity {key}")))
		.transpose()
}

fn equipment_key(slot: EquipmentSlot) -> &'static str {
	match slot {
		EquipmentSlot::MainHand => "main_hand",
		EquipmentSlot::OffHand => "off_hand",
		EquipmentSlot::Feet => "feet",
		EquipmentSlot::Legs => "legs",
		EquipmentSlot::Chest => "chest",
		EquipmentSlot::Head => "head",
		EquipmentSlot::Body => "body",
		EquipmentSlot::Saddle => "saddle",
	}
}
