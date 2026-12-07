//! `Attachments`: a type map that lets plugins keep their own data on a player or an instance.
//!
//! Each type has one slot. A plugin uses its own type (for example `struct ArenaScore(u32)`), so
//! two plugins cannot change the data of each other by accident.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};

#[derive(Default)]
pub struct Attachments {
	map: HashMap<TypeId, Box<dyn Any + Send>>,
}

impl Attachments {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a value. Returns the old value of the same type, if there was one.
	pub fn insert<T: Any + Send>(&mut self, value: T) -> Option<T> {
		self.map
			.insert(TypeId::of::<T>(), Box::new(value))
			.map(|old| *old.downcast::<T>().expect("the key is the TypeId of the value"))
	}

	pub fn get<T: Any + Send>(&self) -> Option<&T> {
		self.map.get(&TypeId::of::<T>()).and_then(|v| v.downcast_ref())
	}

	pub fn get_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
		self.map.get_mut(&TypeId::of::<T>()).and_then(|v| v.downcast_mut())
	}

	/// Get the value. If there is no value of this type, add the value that `f` makes.
	pub fn get_or_insert_with<T: Any + Send>(&mut self, f: impl FnOnce() -> T) -> &mut T {
		self.map
			.entry(TypeId::of::<T>())
			.or_insert_with(|| Box::new(f()))
			.downcast_mut()
			.expect("the key is the TypeId of the value")
	}

	pub fn remove<T: Any + Send>(&mut self) -> Option<T> {
		self.map.remove(&TypeId::of::<T>()).map(|v| *v.downcast::<T>().expect("the key is the TypeId of the value"))
	}

	pub fn contains<T: Any + Send>(&self) -> bool {
		self.map.contains_key(&TypeId::of::<T>())
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}
}

impl Debug for Attachments {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Attachments").field("len", &self.map.len()).finish()
	}
}

/// Add the `attach`, `get`, `get_mut` and `detach` methods to a type with an `attachments` field.
macro_rules! impl_attachments {
	($ty:ty) => {
		impl $ty {
			/// Add plugin data. Returns the old value of the same type, if there was one.
			pub fn attach<T: std::any::Any + Send>(&mut self, value: T) -> Option<T> {
				self.attachments.insert(value)
			}

			/// The plugin data of type `T`.
			pub fn get<T: std::any::Any + Send>(&self) -> Option<&T> {
				self.attachments.get()
			}

			pub fn get_mut<T: std::any::Any + Send>(&mut self) -> Option<&mut T> {
				self.attachments.get_mut()
			}

			/// Remove and return the plugin data of type `T`.
			pub fn detach<T: std::any::Any + Send>(&mut self) -> Option<T> {
				self.attachments.remove()
			}

			pub fn attachments(&self) -> &$crate::attachment::Attachments {
				&self.attachments
			}

			pub fn attachments_mut(&mut self) -> &mut $crate::attachment::Attachments {
				&mut self.attachments
			}
		}
	};
}
pub(crate) use impl_attachments;

#[cfg(test)]
mod tests {
	use super::*;

	#[derive(Debug, PartialEq)]
	struct Score(u32);
	#[derive(Debug, PartialEq)]
	struct Team(&'static str);

	#[test]
	fn one_slot_for_each_type() {
		let mut a = Attachments::new();
		assert_eq!(a.insert(Score(1)), None);
		assert_eq!(a.insert(Team("red")), None);
		assert_eq!(a.insert(Score(2)), Some(Score(1)));
		assert_eq!(a.get::<Score>(), Some(&Score(2)));
		assert_eq!(a.len(), 2);

		a.get_mut::<Score>().unwrap().0 += 1;
		assert_eq!(a.remove::<Score>(), Some(Score(3)));
		assert!(!a.contains::<Score>());
		assert_eq!(a.get::<Team>(), Some(&Team("red")));
	}

	#[test]
	fn get_or_insert_with() {
		let mut a = Attachments::new();
		a.get_or_insert_with(|| Score(5)).0 += 1;
		a.get_or_insert_with(|| Score(100)).0 += 1;
		assert_eq!(a.get::<Score>(), Some(&Score(7)));
	}
}
