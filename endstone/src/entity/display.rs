//! Display entities: text, blocks and items that float in the world, for holograms and
//! decorations. They have no hitbox, no gravity and no AI.
//!
//! ```ignore
//! // A hologram with two lines that always faces the player.
//! let hologram = TextDisplay::new(TextComponent::new("Welcome\nto the lobby")).entity(position);
//! let id = ctx.spawn_entity(instance, hologram).unwrap();
//! // Later, change the text.
//! display::set_text(ctx.entities.get_mut(id).unwrap(), "New text");
//! ```
//!
//! The metadata indexes are on
//! <https://minecraft.wiki/w/Java_Edition_protocol/Entity_metadata#Display>.

use crate::entity::meta::{Metadata, MetadataValue};
use crate::entity::{Entity, EntityType};
use crate::item::ItemStack;
use crate::player::Vec3;
use crate::text::TextComponent;
use sandstone::protocol_types::datatypes::var_types::VarInt;

/// The metadata indexes of display entities.
pub mod index {
	pub const INTERPOLATION_DELAY: u8 = 8;
	pub const TRANSFORMATION_DURATION: u8 = 9;
	pub const TELEPORT_DURATION: u8 = 10;
	pub const TRANSLATION: u8 = 11;
	pub const SCALE: u8 = 12;
	pub const LEFT_ROTATION: u8 = 13;
	pub const RIGHT_ROTATION: u8 = 14;
	pub const BILLBOARD: u8 = 15;
	pub const BRIGHTNESS: u8 = 16;
	pub const VIEW_RANGE: u8 = 17;
	pub const SHADOW_RADIUS: u8 = 18;
	pub const SHADOW_STRENGTH: u8 = 19;
	pub const WIDTH: u8 = 20;
	pub const HEIGHT: u8 = 21;
	pub const GLOW_COLOR: u8 = 22;
	/// Block display: the block state. Item display: the item. Text display: the text.
	pub const CONTENT: u8 = 23;
	/// Item display: the display type (Byte).
	pub const ITEM_TRANSFORM: u8 = 24;
	/// Text display: the line width (VarInt).
	pub const LINE_WIDTH: u8 = 24;
	/// Text display: the background color (VarInt, ARGB).
	pub const BACKGROUND: u8 = 25;
	/// Text display: the text opacity (Byte).
	pub const TEXT_OPACITY: u8 = 26;
	/// Text display: the style flags (Byte).
	pub const TEXT_FLAGS: u8 = 27;
}

/// How a display turns to face the players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Billboard {
	/// It does not turn. It uses the yaw and the pitch of the entity.
	#[default]
	Fixed,
	/// It turns around the vertical axis only.
	Vertical,
	/// It turns around the horizontal axis only.
	Horizontal,
	/// It always faces the player.
	Center,
}

/// The alignment of the lines of a text display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlignment {
	#[default]
	Center,
	Left,
	Right,
}

/// How an item display shows its item, like the item model transforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ItemTransform {
	#[default]
	None = 0,
	ThirdPersonLeftHand = 1,
	ThirdPersonRightHand = 2,
	FirstPersonLeftHand = 3,
	FirstPersonRightHand = 4,
	Head = 5,
	Gui = 6,
	Ground = 7,
	Fixed = 8,
}

/// The values of all display types.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayOptions {
	pub billboard: Billboard,
	/// A move from the entity position, after the scale and the rotation.
	pub translation: (f32, f32, f32),
	pub scale: (f32, f32, f32),
	/// The rotation before the scale, as a quaternion (x, y, z, w).
	pub left_rotation: (f32, f32, f32, f32),
	/// The rotation after the scale, as a quaternion (x, y, z, w).
	pub right_rotation: (f32, f32, f32, f32),
	/// The block light and the sky light (0 to 15). `None` uses the light at the position.
	pub brightness: Option<(u8, u8)>,
	/// A factor of the entity view distance (1 by default, which is 64 blocks).
	pub view_range: f32,
	pub shadow_radius: f32,
	pub shadow_strength: f32,
	/// The time in ticks for the client to change smoothly to a new transformation.
	pub transformation_duration: i32,
	/// The time in ticks for the client to move smoothly to a new position (0 to 59).
	pub teleport_duration: i32,
	/// The glow color (RGB) when the entity glows. `None` uses the team color.
	pub glow_color: Option<i32>,
}

impl Default for DisplayOptions {
	fn default() -> Self {
		Self {
			billboard: Billboard::Fixed,
			translation: (0.0, 0.0, 0.0),
			scale: (1.0, 1.0, 1.0),
			left_rotation: (0.0, 0.0, 0.0, 1.0),
			right_rotation: (0.0, 0.0, 0.0, 1.0),
			brightness: None,
			view_range: 1.0,
			shadow_radius: 0.0,
			shadow_strength: 1.0,
			transformation_duration: 0,
			teleport_duration: 0,
			glow_color: None,
		}
	}
}

impl DisplayOptions {
	/// Write the values that are not the client defaults.
	fn apply(&self, m: &mut Metadata) {
		let d = Self::default();
		if self.billboard != d.billboard {
			m.set(index::BILLBOARD, MetadataValue::Byte(self.billboard as u8));
		}
		if self.translation != d.translation {
			let (x, y, z) = self.translation;
			m.set(index::TRANSLATION, MetadataValue::Vector3(x, y, z));
		}
		if self.scale != d.scale {
			let (x, y, z) = self.scale;
			m.set(index::SCALE, MetadataValue::Vector3(x, y, z));
		}
		if self.left_rotation != d.left_rotation {
			let (x, y, z, w) = self.left_rotation;
			m.set(index::LEFT_ROTATION, MetadataValue::Quaternion(x, y, z, w));
		}
		if self.right_rotation != d.right_rotation {
			let (x, y, z, w) = self.right_rotation;
			m.set(index::RIGHT_ROTATION, MetadataValue::Quaternion(x, y, z, w));
		}
		if let Some((block, sky)) = self.brightness {
			let value = ((block.min(15) as i32) << 4) | ((sky.min(15) as i32) << 20);
			m.set(index::BRIGHTNESS, MetadataValue::VarInt(VarInt(value)));
		}
		if self.view_range != d.view_range {
			m.set(index::VIEW_RANGE, MetadataValue::Float(self.view_range));
		}
		if self.shadow_radius != d.shadow_radius {
			m.set(index::SHADOW_RADIUS, MetadataValue::Float(self.shadow_radius));
		}
		if self.shadow_strength != d.shadow_strength {
			m.set(index::SHADOW_STRENGTH, MetadataValue::Float(self.shadow_strength));
		}
		if self.transformation_duration != 0 {
			m.set(index::TRANSFORMATION_DURATION, MetadataValue::VarInt(VarInt(self.transformation_duration)));
		}
		if self.teleport_duration != 0 {
			m.set(index::TELEPORT_DURATION, MetadataValue::VarInt(VarInt(self.teleport_duration.clamp(0, 59))));
		}
		if let Some(color) = self.glow_color {
			m.set(index::GLOW_COLOR, MetadataValue::VarInt(VarInt(color)));
		}
	}
}

/// The builder methods of `DisplayOptions` for each display type.
macro_rules! display_builder {
	() => {
		pub fn billboard(mut self, billboard: Billboard) -> Self {
			self.options.billboard = billboard;
			self
		}

		/// The same scale on all axes.
		pub fn scale(mut self, scale: f32) -> Self {
			self.options.scale = (scale, scale, scale);
			self
		}

		pub fn scale_xyz(mut self, x: f32, y: f32, z: f32) -> Self {
			self.options.scale = (x, y, z);
			self
		}

		pub fn translation(mut self, x: f32, y: f32, z: f32) -> Self {
			self.options.translation = (x, y, z);
			self
		}

		/// Rotate around the vertical axis by `degrees`, before the scale.
		pub fn rotate_y(mut self, degrees: f32) -> Self {
			let half = degrees.to_radians() / 2.0;
			self.options.left_rotation = (0.0, half.sin(), 0.0, half.cos());
			self
		}

		/// The block light and the sky light, from 0 to 15. Use (15, 15) for a display that is
		/// bright in the dark.
		pub fn brightness(mut self, block: u8, sky: u8) -> Self {
			self.options.brightness = Some((block, sky));
			self
		}

		pub fn view_range(mut self, range: f32) -> Self {
			self.options.view_range = range;
			self
		}

		pub fn shadow(mut self, radius: f32, strength: f32) -> Self {
			self.options.shadow_radius = radius;
			self.options.shadow_strength = strength;
			self
		}

		/// The ticks for the client to move smoothly to a new position (at most 59).
		pub fn teleport_duration(mut self, ticks: i32) -> Self {
			self.options.teleport_duration = ticks;
			self
		}

		pub fn options(mut self, options: DisplayOptions) -> Self {
			self.options = options;
			self
		}
	};
}

/// A text display: a hologram. Use `\n` in the text for more lines.
#[derive(Debug, Clone, PartialEq)]
pub struct TextDisplay {
	pub text: TextComponent,
	/// The maximum width of a line in pixels (200 by default). Longer lines wrap.
	pub line_width: i32,
	/// The background color (ARGB). `None` uses the default (black, 25% opaque).
	pub background: Option<u32>,
	/// The text opacity, from 0 to 255.
	pub opacity: u8,
	pub shadow: bool,
	/// Show the text through blocks.
	pub see_through: bool,
	pub alignment: TextAlignment,
	pub options: DisplayOptions,
}

impl TextDisplay {
	/// A text display that faces the player (`Billboard::Center`).
	pub fn new(text: impl Into<TextComponent>) -> Self {
		Self {
			text: text.into(),
			line_width: 200,
			background: None,
			opacity: 255,
			shadow: false,
			see_through: false,
			alignment: TextAlignment::Center,
			options: DisplayOptions {
				billboard: Billboard::Center,
				..Default::default()
			},
		}
	}

	display_builder!();

	pub fn line_width(mut self, width: i32) -> Self {
		self.line_width = width;
		self
	}

	/// The background color as ARGB, for example `0x80000000` for half transparent black, or 0
	/// for no background.
	pub fn background(mut self, argb: u32) -> Self {
		self.background = Some(argb);
		self
	}

	pub fn opacity(mut self, opacity: u8) -> Self {
		self.opacity = opacity;
		self
	}

	pub fn text_shadow(mut self, shadow: bool) -> Self {
		self.shadow = shadow;
		self
	}

	pub fn see_through(mut self, see_through: bool) -> Self {
		self.see_through = see_through;
		self
	}

	pub fn alignment(mut self, alignment: TextAlignment) -> Self {
		self.alignment = alignment;
		self
	}

	fn flags(&self) -> u8 {
		let mut flags = 0;
		if self.shadow {
			flags |= 0x01;
		}
		if self.see_through {
			flags |= 0x02;
		}
		match self.alignment {
			TextAlignment::Center => {}
			TextAlignment::Left => flags |= 0x08,
			TextAlignment::Right => flags |= 0x10,
		}
		flags
	}

	/// The entity at a position. Spawn it with `GameContext::spawn_entity`.
	pub fn entity(&self, position: Vec3) -> Entity {
		let mut entity = Entity::new(EntityType::from_name("text_display").expect("vanilla type"), position);
		let m = entity.metadata_mut();
		self.options.apply(m);
		m.set(index::CONTENT, MetadataValue::TextComponent(self.text.clone()));
		if self.line_width != 200 {
			m.set(index::LINE_WIDTH, MetadataValue::VarInt(VarInt(self.line_width)));
		}
		if let Some(argb) = self.background {
			m.set(index::BACKGROUND, MetadataValue::VarInt(VarInt(argb as i32)));
		}
		if self.opacity != 255 {
			m.set(index::TEXT_OPACITY, MetadataValue::Byte(self.opacity));
		}
		let flags = self.flags();
		if flags != 0 {
			m.set(index::TEXT_FLAGS, MetadataValue::Byte(flags));
		}
		entity
	}
}

/// A block display: a block state, with the corner at the entity position (use a translation of
/// -0.5 on x and z to center it).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockDisplay {
	/// The block state ID (see `sandstone::protocol::game::world::block_states`).
	pub block_state: i32,
	pub options: DisplayOptions,
}

impl BlockDisplay {
	pub fn new(block_state: i32) -> Self {
		Self {
			block_state,
			options: DisplayOptions::default(),
		}
	}

	display_builder!();

	pub fn entity(&self, position: Vec3) -> Entity {
		let mut entity = Entity::new(EntityType::from_name("block_display").expect("vanilla type"), position);
		let m = entity.metadata_mut();
		self.options.apply(m);
		m.set(index::CONTENT, MetadataValue::BlockState(VarInt(self.block_state)));
		entity
	}
}

/// An item display: an item, with its center at the entity position.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemDisplay {
	pub item: ItemStack,
	pub transform: ItemTransform,
	pub options: DisplayOptions,
}

impl ItemDisplay {
	pub fn new(item: ItemStack) -> Self {
		Self {
			item,
			transform: ItemTransform::None,
			options: DisplayOptions::default(),
		}
	}

	display_builder!();

	pub fn transform(mut self, transform: ItemTransform) -> Self {
		self.transform = transform;
		self
	}

	pub fn entity(&self, position: Vec3) -> Entity {
		let mut entity = Entity::new(EntityType::from_name("item_display").expect("vanilla type"), position);
		let m = entity.metadata_mut();
		self.options.apply(m);
		m.set(index::CONTENT, MetadataValue::Slot(self.item.to_slot()));
		if self.transform != ItemTransform::None {
			m.set(index::ITEM_TRANSFORM, MetadataValue::Byte(self.transform as u8));
		}
		entity
	}
}

/// Change the text of a text display. The viewers get it at the end of the tick.
pub fn set_text(entity: &mut Entity, text: impl Into<TextComponent>) {
	entity.metadata_mut().set(index::CONTENT, MetadataValue::TextComponent(text.into()));
}

/// Change the block of a block display.
pub fn set_block(entity: &mut Entity, block_state: i32) {
	entity.metadata_mut().set(index::CONTENT, MetadataValue::BlockState(VarInt(block_state)));
}

/// Change the item of an item display.
pub fn set_item(entity: &mut Entity, item: &ItemStack) {
	entity.metadata_mut().set(index::CONTENT, MetadataValue::Slot(item.to_slot()));
}

/// Change the scale of a display. With `duration` ticks, the client changes it smoothly.
pub fn set_scale(entity: &mut Entity, x: f32, y: f32, z: f32, duration: i32) {
	let m = entity.metadata_mut();
	m.set(index::TRANSFORMATION_DURATION, MetadataValue::VarInt(VarInt(duration.max(0))));
	// The client starts the change at the tick of the next metadata update.
	m.set(index::INTERPOLATION_DELAY, MetadataValue::VarInt(VarInt(0)));
	m.set(index::SCALE, MetadataValue::Vector3(x, y, z));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn text_display_metadata() {
		let e = TextDisplay::new("Hi").background(0).text_shadow(true).alignment(TextAlignment::Right).entity(Vec3::default());
		assert_eq!(e.entity_type().name(), "minecraft:text_display");
		let m = e.metadata();
		assert_eq!(m.get(index::CONTENT), Some(&MetadataValue::TextComponent(TextComponent::new("Hi"))));
		assert_eq!(m.get(index::BILLBOARD), Some(&MetadataValue::Byte(3)));
		assert_eq!(m.get(index::BACKGROUND), Some(&MetadataValue::VarInt(VarInt(0))));
		assert_eq!(m.get(index::TEXT_FLAGS), Some(&MetadataValue::Byte(0x11)));
		assert!(m.get(index::SCALE).is_none(), "defaults are not sent");
		assert!(e.health().is_none());
	}

	#[test]
	fn block_display_metadata() {
		let e = BlockDisplay::new(1).scale(0.5).brightness(15, 15).entity(Vec3::default());
		let m = e.metadata();
		assert_eq!(m.get(index::CONTENT), Some(&MetadataValue::BlockState(VarInt(1))));
		assert_eq!(m.get(index::SCALE), Some(&MetadataValue::Vector3(0.5, 0.5, 0.5)));
		assert_eq!(m.get(index::BRIGHTNESS), Some(&MetadataValue::VarInt(VarInt((15 << 4) | (15 << 20)))));
	}
}
