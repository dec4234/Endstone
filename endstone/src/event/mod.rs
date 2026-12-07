//! The event bus: typed events, listener priorities, cancel, and filters for one player or one
//! instance (the same idea as a Minestom `EventNode`).
//!
//! A listener is a closure that gets the game state and the event:
//!
//! ```ignore
//! ctx.events.on(|ctx: &mut GameContext, e: &mut PlayerJoin| { /* ... */ });
//! ctx.events.listen::<PlayerMove>().priority(Priority::HIGH).instance(arena).handle(|ctx, e| {
//!     if e.to.position.y < 0.0 {
//!         e.cancel();
//!     }
//! });
//! ```
//!
//! Listeners run in priority order, from `Priority::LOWEST` to `Priority::MONITOR`. Listeners
//! with the same priority run in the order that they were added. Thus a listener with a higher
//! priority runs later and has the last word. All listeners get a cancelled event, so a later
//! listener can see the cancel and change it, unless the listener uses `ignore_cancelled`.
//!
//! The bus is `GameContext::events`, so a listener can add or remove listeners while an event
//! runs. A listener that is added during an event does not get that event.

mod types;

pub use types::*;

use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::player::PlayerId;
use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::fmt::{Debug, Formatter};

/// An event that listeners can get. Each event type has its own listeners.
///
/// A plugin can make its own events: implement `Event` for a struct, and fire it with
/// `GameContext::fire`.
pub trait Event: Send + 'static {
	/// The player of the event, for listeners that use a player filter.
	fn player(&self) -> Option<PlayerId> {
		None
	}

	/// The instance of the event, for listeners that use an instance filter.
	fn instance(&self) -> Option<InstanceId> {
		None
	}

	/// True if a listener cancelled the event. Always false for events that cannot be cancelled.
	fn is_cancelled(&self) -> bool {
		false
	}
}

/// An event that a listener can cancel. A cancelled event does not do its default action (for
/// example, a cancelled `PlayerMove` puts the player back).
pub trait Cancellable: Event {
	fn set_cancelled(&mut self, cancelled: bool);

	fn cancel(&mut self) {
		self.set_cancelled(true);
	}
}

/// Implement `Event` and `Cancellable` for a struct with a `cancelled: bool` field.
macro_rules! cancellable {
	($ty:ty) => {
		impl $crate::event::Cancellable for $ty {
			fn set_cancelled(&mut self, cancelled: bool) {
				self.cancelled = cancelled;
			}
		}
	};
}
pub(crate) use cancellable;

/// When a listener runs. Listeners run from the lowest to the highest value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Priority(pub i32);

impl Priority {
	pub const LOWEST: Priority = Priority(-200);
	pub const LOW: Priority = Priority(-100);
	pub const NORMAL: Priority = Priority(0);
	pub const HIGH: Priority = Priority(100);
	pub const HIGHEST: Priority = Priority(200);
	/// Runs last. Use it to read the result of an event, not to change it.
	pub const MONITOR: Priority = Priority(i32::MAX);
}

impl Default for Priority {
	fn default() -> Self {
		Self::NORMAL
	}
}

/// The events that a listener gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
	/// All events of the type.
	#[default]
	All,
	/// Only events of this player. The bus removes the listener when the player leaves.
	Player(PlayerId),
	/// Only events in this instance.
	Instance(InstanceId),
}

impl Filter {
	fn matches(&self, event: &impl Event) -> bool {
		match *self {
			Filter::All => true,
			Filter::Player(p) => event.player() == Some(p),
			Filter::Instance(i) => event.instance() == Some(i),
		}
	}
}

/// The ID of a listener. Use it to remove the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListenerId(pub(crate) u64);

type Handler<E> = Box<dyn FnMut(&mut GameContext, &mut E) + Send>;

struct Listener<E> {
	id: ListenerId,
	priority: Priority,
	filter: Filter,
	ignore_cancelled: bool,
	/// The index of the plugin that added the listener in `EventBus::owners`.
	owner: Option<usize>,
	handler: Handler<E>,
}

/// The listeners of one event type, sorted by priority.
struct Listeners<E>(Vec<Listener<E>>);

impl<E> Listeners<E> {
	/// Add after all listeners with the same or a lower priority.
	fn insert(&mut self, listener: Listener<E>) {
		let at = self.0.partition_point(|l| l.priority <= listener.priority);
		self.0.insert(at, listener);
	}
}

/// The listeners of one event type, without the type.
trait AnyListeners: Send {
	fn remove(&mut self, id: ListenerId) -> bool;
	fn as_any_mut(&mut self) -> &mut dyn Any;
	fn into_any(self: Box<Self>) -> Box<dyn Any>;
}

impl<E: Event> AnyListeners for Listeners<E> {
	fn remove(&mut self, id: ListenerId) -> bool {
		let len = self.0.len();
		self.0.retain(|l| l.id != id);
		self.0.len() != len
	}

	fn as_any_mut(&mut self) -> &mut dyn Any {
		self
	}

	fn into_any(self: Box<Self>) -> Box<dyn Any> {
		self
	}
}

/// All listeners of the server. It is `GameContext::events`.
#[derive(Default)]
pub struct EventBus {
	lists: HashMap<TypeId, Box<dyn AnyListeners>>,
	/// The event type and the filter of each listener.
	index: HashMap<ListenerId, (TypeId, Filter)>,
	/// Listeners that were removed while their list was out of the map (while an event of that
	/// type runs). They are removed when the list goes back.
	removed: HashSet<ListenerId>,
	next_id: u64,
	/// The names of the plugins that own listeners. `Timings` keeps an index into this list.
	owners: Vec<String>,
	/// The plugin that new listeners belong to: the plugin that is being enabled, or the owner
	/// of the listener that runs now.
	current_owner: Option<usize>,
}

impl EventBus {
	pub fn new() -> Self {
		Self::default()
	}

	/// Add a listener for all events of type `E`, with the normal priority.
	pub fn on<E: Event>(&mut self, handler: impl FnMut(&mut GameContext, &mut E) + Send + 'static) -> ListenerId {
		self.listen::<E>().handle(handler)
	}

	/// Start a listener with options (priority, filter). Call `handle` to add it.
	pub fn listen<E: Event>(&mut self) -> ListenerBuilder<'_, E> {
		ListenerBuilder {
			bus: self,
			priority: Priority::NORMAL,
			filter: Filter::All,
			ignore_cancelled: false,
			_event: std::marker::PhantomData,
		}
	}

	/// Remove a listener. Returns false if it does not exist. If its event runs now, the
	/// listener does not run again.
	pub fn remove(&mut self, id: ListenerId) -> bool {
		let Some((type_id, _)) = self.index.remove(&id) else { return false };
		if !self.lists.get_mut(&type_id).is_some_and(|list| list.remove(id)) {
			self.removed.insert(id);
		}
		true
	}

	/// Remove all listeners with a filter for this player.
	pub fn remove_player(&mut self, player: PlayerId) {
		let ids: Vec<_> = self.index.iter().filter(|(_, (_, f))| *f == Filter::Player(player)).map(|(id, _)| *id).collect();
		for id in ids {
			self.remove(id);
		}
	}

	/// Remove all listeners with a filter for this instance.
	pub fn remove_instance(&mut self, instance: InstanceId) {
		let ids: Vec<_> = self.index.iter().filter(|(_, (_, f))| *f == Filter::Instance(instance)).map(|(id, _)| *id).collect();
		for id in ids {
			self.remove(id);
		}
	}

	/// Set the plugin that the next listeners belong to, for `/timings`. The plugin manager sets
	/// it while a plugin is enabled, and the bus sets it while a listener runs, so a listener
	/// that adds a listener gives it its own plugin. `None` clears it.
	pub fn set_owner(&mut self, plugin: Option<&str>) {
		self.current_owner = plugin.map(|name| match self.owners.iter().position(|o| o == name) {
			Some(i) => i,
			None => {
				self.owners.push(name.to_string());
				self.owners.len() - 1
			}
		});
	}

	/// The owner index of the plugin that new listeners belong to now.
	pub(crate) fn current_owner(&self) -> Option<usize> {
		self.current_owner
	}

	/// The name of the plugin with this owner index (see `ListenerTiming::owner`).
	pub fn owner_name(&self, owner: usize) -> Option<&str> {
		self.owners.get(owner).map(String::as_str)
	}

	/// True if there is a listener for `E`.
	pub fn has_listeners<E: Event>(&self) -> bool {
		self.index.values().any(|(t, _)| *t == TypeId::of::<E>())
	}

	/// The number of listeners of all event types.
	pub fn len(&self) -> usize {
		self.index.len()
	}

	pub fn is_empty(&self) -> bool {
		self.index.is_empty()
	}

	fn add<E: Event>(&mut self, listener: Listener<E>) {
		self.index.insert(listener.id, (TypeId::of::<E>(), listener.filter));
		self.lists_mut::<E>().insert(listener);
	}

	fn lists_mut<E: Event>(&mut self) -> &mut Listeners<E> {
		self.lists
			.entry(TypeId::of::<E>())
			.or_insert_with(|| Box::new(Listeners::<E>(Vec::new())))
			.as_any_mut()
			.downcast_mut()
			.expect("the key is the TypeId of the event")
	}

	/// Take the listeners of `E` out of the map, so that they can run with `&mut GameContext`.
	fn take<E: Event>(&mut self) -> Option<Listeners<E>> {
		let list = self.lists.remove(&TypeId::of::<E>())?;
		Some(*list.into_any().downcast::<Listeners<E>>().expect("the key is the TypeId of the event"))
	}

	/// Put the listeners of `E` back. Add the listeners that were added while they were out, and
	/// remove the listeners that were removed.
	fn restore<E: Event>(&mut self, mut list: Listeners<E>) {
		if let Some(added) = self.take::<E>() {
			for listener in added.0 {
				list.insert(listener);
			}
		}
		if !self.removed.is_empty() {
			let removed = &mut self.removed;
			list.0.retain(|l| !removed.remove(&l.id));
		}
		if !list.0.is_empty() {
			self.lists.insert(TypeId::of::<E>(), Box::new(list));
		}
	}
}

impl Debug for EventBus {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("EventBus").field("listeners", &self.index.len()).finish()
	}
}

/// Options for a new listener. Make it with `EventBus::listen`.
#[must_use = "call `handle` to add the listener"]
pub struct ListenerBuilder<'a, E: Event> {
	bus: &'a mut EventBus,
	priority: Priority,
	filter: Filter,
	ignore_cancelled: bool,
	_event: std::marker::PhantomData<fn(E)>,
}

impl<E: Event> ListenerBuilder<'_, E> {
	pub fn priority(mut self, priority: Priority) -> Self {
		self.priority = priority;
		self
	}

	/// Get only the events of this player. The listener is removed when the player leaves.
	pub fn player(mut self, player: PlayerId) -> Self {
		self.filter = Filter::Player(player);
		self
	}

	/// Get only the events in this instance.
	pub fn instance(mut self, instance: InstanceId) -> Self {
		self.filter = Filter::Instance(instance);
		self
	}

	pub fn filter(mut self, filter: Filter) -> Self {
		self.filter = filter;
		self
	}

	/// Do not run when an earlier listener cancelled the event.
	pub fn ignore_cancelled(mut self) -> Self {
		self.ignore_cancelled = true;
		self
	}

	/// Add the listener.
	pub fn handle(self, handler: impl FnMut(&mut GameContext, &mut E) + Send + 'static) -> ListenerId {
		let id = ListenerId(self.bus.next_id);
		self.bus.next_id += 1;
		self.bus.add(Listener {
			id,
			priority: self.priority,
			filter: self.filter,
			ignore_cancelled: self.ignore_cancelled,
			owner: self.bus.current_owner,
			handler: Box::new(handler),
		});
		id
	}
}

impl GameContext {
	/// Set the plugin that new listeners and new tasks belong to. Returns the previous one.
	pub(crate) fn swap_owner(&mut self, owner: Option<usize>) -> Option<usize> {
		self.scheduler.owner = owner;
		std::mem::replace(&mut self.events.current_owner, owner)
	}

	/// Send an event to its listeners, in priority order. After this returns, read the event to
	/// see what the listeners changed (for example `is_cancelled`).
	///
	/// While the listeners of `E` run, they are out of the bus. Thus if a listener fires an
	/// event of the same type `E`, the listeners of `E` do not get that inner event.
	pub fn fire<E: Event>(&mut self, event: &mut E) {
		let Some(mut list) = self.events.take::<E>() else { return };
		for listener in &mut list.0 {
			if listener.ignore_cancelled && event.is_cancelled() {
				continue;
			}
			if !listener.filter.matches(event) || self.events.removed.contains(&listener.id) {
				continue;
			}
			let outer_owner = self.swap_owner(listener.owner);
			#[cfg(feature = "timings")]
			if self.timings.is_enabled() {
				// The listeners of the events that this listener fires add their time to
				// `nested`, so the time of this listener does not include them.
				let outer_nested = std::mem::take(&mut self.timings.nested);
				let started = std::time::Instant::now();
				(listener.handler)(self, event);
				let elapsed = started.elapsed();
				let own = elapsed.saturating_sub(self.timings.nested);
				self.timings.nested = outer_nested + elapsed;
				self.timings.record_listener(listener.id, listener.owner, std::any::type_name::<E>(), own);
				self.swap_owner(outer_owner);
				continue;
			}
			(listener.handler)(self, event);
			self.swap_owner(outer_owner);
		}
		self.events.restore(list);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;
	use slotmap::KeyData;

	struct Ping {
		player: Option<PlayerId>,
		cancelled: bool,
	}

	impl Event for Ping {
		fn player(&self) -> Option<PlayerId> {
			self.player
		}

		fn is_cancelled(&self) -> bool {
			self.cancelled
		}
	}
	cancellable!(Ping);

	fn ping() -> Ping {
		Ping {
			player: None,
			cancelled: false,
		}
	}

	/// The order in which the listeners ran, kept in the context resources.
	#[derive(Default)]
	struct Log(Vec<&'static str>);

	fn log(ctx: &mut GameContext, entry: &'static str) {
		ctx.resources.get_or_insert_with(Log::default).0.push(entry);
	}

	fn logged(ctx: &GameContext) -> Vec<&'static str> {
		ctx.resources.get::<Log>().map(|l| l.0.clone()).unwrap_or_default()
	}

	fn ctx() -> GameContext {
		GameContext::new(ServerConfig::default())
	}

	fn player(n: u64) -> PlayerId {
		PlayerId::from(KeyData::from_ffi((1 << 32) | n))
	}

	#[test]
	fn listeners_run_in_priority_order() {
		let mut ctx = ctx();
		ctx.events.listen::<Ping>().priority(Priority::MONITOR).handle(|ctx, _| log(ctx, "monitor"));
		ctx.events.listen::<Ping>().priority(Priority::HIGH).handle(|ctx, _| log(ctx, "high 1"));
		ctx.events.on::<Ping>(|ctx, _| log(ctx, "normal 1"));
		ctx.events.listen::<Ping>().priority(Priority::LOWEST).handle(|ctx, _| log(ctx, "lowest"));
		ctx.events.listen::<Ping>().priority(Priority::HIGH).handle(|ctx, _| log(ctx, "high 2"));
		ctx.events.on::<Ping>(|ctx, _| log(ctx, "normal 2"));
		ctx.events.listen::<Ping>().priority(Priority(-5)).handle(|ctx, _| log(ctx, "-5"));

		ctx.fire(&mut ping());
		assert_eq!(logged(&ctx), ["lowest", "-5", "normal 1", "normal 2", "high 1", "high 2", "monitor"]);
	}

	#[test]
	fn later_listener_sees_and_can_undo_cancel() {
		let mut ctx = ctx();
		ctx.events.listen::<Ping>().priority(Priority::LOW).handle(|_, e| e.cancel());
		ctx.events.on::<Ping>(|ctx, e| {
			assert!(e.is_cancelled());
			log(ctx, "saw cancel");
		});
		ctx.events.listen::<Ping>().ignore_cancelled().handle(|ctx, _| log(ctx, "skipped"));
		ctx.events.listen::<Ping>().priority(Priority::HIGH).handle(|_, e| e.set_cancelled(false));
		ctx.events.listen::<Ping>().priority(Priority::HIGHEST).ignore_cancelled().handle(|ctx, _| log(ctx, "runs again"));

		let mut event = ping();
		ctx.fire(&mut event);
		assert!(!event.is_cancelled());
		assert_eq!(logged(&ctx), ["saw cancel", "runs again"]);
	}

	#[test]
	fn player_filter() {
		let mut ctx = ctx();
		let (a, b) = (player(1), player(2));
		ctx.events.listen::<Ping>().player(a).handle(|ctx, _| log(ctx, "a"));
		ctx.events.listen::<Ping>().player(b).handle(|ctx, _| log(ctx, "b"));
		ctx.events.on::<Ping>(|ctx, _| log(ctx, "all"));

		ctx.fire(&mut Ping {
			player: Some(a),
			cancelled: false,
		});
		ctx.fire(&mut ping());
		assert_eq!(logged(&ctx), ["a", "all", "all"]);

		ctx.events.remove_player(a);
		assert_eq!(ctx.events.len(), 2);
	}

	#[test]
	fn add_and_remove_while_the_event_runs() {
		let mut ctx = ctx();
		let second = std::sync::Arc::new(std::sync::Mutex::new(None));
		let to_remove = second.clone();
		ctx.events.on::<Ping>(move |ctx, _| {
			log(ctx, "first");
			if let Some(id) = to_remove.lock().unwrap().take() {
				assert!(ctx.events.remove(id));
			}
			ctx.events.on::<Ping>(|ctx, _| log(ctx, "added"));
		});
		*second.lock().unwrap() = Some(ctx.events.on::<Ping>(|ctx, _| log(ctx, "second")));

		ctx.fire(&mut ping());
		assert_eq!(logged(&ctx), ["first"], "the removed listener does not run, the new one waits");
		ctx.resources.remove::<Log>();

		ctx.fire(&mut ping());
		assert_eq!(logged(&ctx), ["first", "added"]);
		assert!(ctx.events.removed.is_empty());
		assert_eq!(ctx.events.len(), 3);
	}

	#[cfg(feature = "timings")]
	#[test]
	fn listener_timings_have_the_owner_and_exclude_nested_events() {
		struct Inner;
		impl Event for Inner {}
		let mut ctx = ctx();
		ctx.events.set_owner(Some("outer_plugin"));
		let outer = ctx.events.on::<Ping>(|ctx, _| {
			// A listener that the outer listener adds belongs to the same plugin.
			if !ctx.events.has_listeners::<Inner>() {
				ctx.events.on::<Inner>(|_, _| std::thread::sleep(std::time::Duration::from_millis(20)));
			}
			ctx.fire(&mut Inner);
		});
		ctx.events.set_owner(None);
		let plain = ctx.events.on::<Ping>(|_, _| {});

		ctx.fire(&mut ping());
		ctx.fire(&mut ping());
		let timings: HashMap<_, _> = ctx.timings().listeners().map(|(id, t)| (id, t.clone())).collect();
		let (inner_id, inner) = timings.iter().find(|(_, t)| t.event == "Inner").unwrap();
		assert!(*inner_id != outer && *inner_id != plain);
		assert_eq!(inner.stat.calls, 2);
		assert_eq!(ctx.events.owner_name(inner.owner.unwrap()), Some("outer_plugin"));
		let outer = &timings[&outer];
		assert_eq!((outer.event, outer.stat.calls), ("Ping", 2));
		assert_eq!(ctx.events.owner_name(outer.owner.unwrap()), Some("outer_plugin"));
		assert!(outer.stat.total < inner.stat.total, "the outer time does not include the inner listener");
		assert_eq!(timings[&plain].owner, None);
	}

	#[test]
	fn remove_unknown_listener() {
		let mut ctx = ctx();
		let id = ctx.events.on::<Ping>(|_, _| {});
		assert!(ctx.events.has_listeners::<Ping>());
		assert!(ctx.events.remove(id));
		assert!(!ctx.events.remove(id));
		assert!(!ctx.events.has_listeners::<Ping>());
		ctx.fire(&mut ping());
	}
}
