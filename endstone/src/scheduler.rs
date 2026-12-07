//! The scheduler: run code on the game loop after some ticks or at an interval, and run futures
//! on the tokio runtime with the result sent back to the game loop.
//!
//! The scheduler is `GameContext::scheduler`. Tasks run at the start of a tick, before
//! `ServerTick`, in the order that they were scheduled.

use crate::event::AsyncComplete;
use crate::game::GameContext;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{Debug, Formatter};
use std::future::Future;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

/// The ID of a scheduled task. Use it to cancel the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(u64);

impl TaskId {
	/// The number of the task. Each task of a scheduler has a different number.
	pub fn raw(self) -> u64 {
		self.0
	}
}

type OnceFn = Box<dyn FnOnce(&mut GameContext) + Send>;
type RepeatFn = Box<dyn FnMut(&mut GameContext, TaskId) + Send>;

enum TaskFn {
	Once(OnceFn),
	Repeat(RepeatFn),
}

struct Task {
	next_run: u64,
	period: u64,
	/// `None` while the task runs.
	f: Option<TaskFn>,
	info: TaskInfo,
}

/// The kind of a task, for the timings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "period")]
pub enum TaskKind {
	/// `run_later`.
	Once,
	/// `run_every`, with its period in ticks.
	Repeat(u64),
	/// The completion of `spawn_async` or `spawn_async_then` on the game loop.
	Async,
}

/// Who scheduled a task and what it is, for the timings.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(feature = "timings"), allow(dead_code))]
pub(crate) struct TaskInfo {
	/// The plugin that scheduled the task (an owner index of `EventBus`).
	pub owner: Option<usize>,
	/// The type name of the closure.
	pub name: &'static str,
	pub kind: TaskKind,
}

/// The work to do on the game loop when a future completes.
type Completion = (TaskId, OnceFn);

pub struct Scheduler {
	/// The current tick. It is the same as `GameContext::tick`.
	now: u64,
	next_id: u64,
	/// A `BTreeMap`, so that the tasks run in the order that they were scheduled.
	tasks: BTreeMap<TaskId, Task>,
	running_async: HashMap<TaskId, (AbortHandle, TaskInfo)>,
	/// The plugin that new tasks belong to. The game context keeps it the same as the owner of
	/// new listeners (`EventBus::set_owner`).
	pub(crate) owner: Option<usize>,
	completed_tx: mpsc::UnboundedSender<Completion>,
	completed_rx: mpsc::UnboundedReceiver<Completion>,
}

impl Default for Scheduler {
	fn default() -> Self {
		Self::new()
	}
}

impl Scheduler {
	pub fn new() -> Self {
		let (completed_tx, completed_rx) = mpsc::unbounded_channel();
		Self {
			now: 0,
			next_id: 0,
			tasks: BTreeMap::new(),
			running_async: HashMap::new(),
			owner: None,
			completed_tx,
			completed_rx,
		}
	}

	fn next_id(&mut self) -> TaskId {
		let id = TaskId(self.next_id);
		self.next_id += 1;
		id
	}

	fn info<F>(&self, kind: TaskKind) -> TaskInfo {
		TaskInfo {
			owner: self.owner,
			name: std::any::type_name::<F>(),
			kind,
		}
	}

	/// Run `f` one time, after `ticks` ticks. 0 and 1 both run at the next tick.
	pub fn run_later<F: FnOnce(&mut GameContext) + Send + 'static>(&mut self, ticks: u64, f: F) -> TaskId {
		let id = self.next_id();
		let info = self.info::<F>(TaskKind::Once);
		self.tasks.insert(
			id,
			Task {
				next_run: self.now + ticks.max(1),
				period: 0,
				f: Some(TaskFn::Once(Box::new(f))),
				info,
			},
		);
		id
	}

	/// Run `f` every `ticks` ticks, first at `ticks` ticks from now, until the task is cancelled.
	/// `f` gets the ID of its task, so it can cancel itself. 0 is the same as 1 (every tick).
	pub fn run_every<F: FnMut(&mut GameContext, TaskId) + Send + 'static>(&mut self, ticks: u64, f: F) -> TaskId {
		let id = self.next_id();
		let period = ticks.max(1);
		let info = self.info::<F>(TaskKind::Repeat(period));
		self.tasks.insert(
			id,
			Task {
				next_run: self.now + period,
				period,
				f: Some(TaskFn::Repeat(Box::new(f))),
				info,
			},
		);
		id
	}

	/// Run a future on the tokio runtime (for example a database query or an HTTP request). When
	/// it completes, the game loop fires `AsyncComplete<T>` with the output. Do not change the
	/// game state in the future: send the result back and change the state in the listener.
	pub fn spawn_async<T: Send + 'static, Fut: Future<Output = T> + Send + 'static>(&mut self, future: Fut) -> TaskId {
		let info = self.info::<Fut>(TaskKind::Async);
		self.spawn_inner(info, future, |ctx, task, output| {
			ctx.fire(&mut AsyncComplete {
				task,
				output,
			})
		})
	}

	/// The same as `spawn_async`, but run `then` on the game loop with the output, and fire no
	/// event.
	pub fn spawn_async_then<T: Send + 'static, F: FnOnce(&mut GameContext, T) + Send + 'static>(&mut self, future: impl Future<Output = T> + Send + 'static, then: F) -> TaskId {
		let info = self.info::<F>(TaskKind::Async);
		self.spawn_inner(info, future, move |ctx, _, output| then(ctx, output))
	}

	fn spawn_inner<T: Send + 'static>(&mut self, info: TaskInfo, future: impl Future<Output = T> + Send + 'static, then: impl FnOnce(&mut GameContext, TaskId, T) + Send + 'static) -> TaskId {
		let id = self.next_id();
		let tx = self.completed_tx.clone();
		let handle = tokio::spawn(async move {
			let output = future.await;
			let _ = tx.send((id, Box::new(move |ctx: &mut GameContext| then(ctx, id, output))));
		});
		self.running_async.insert(id, (handle.abort_handle(), info));
		id
	}

	/// Stop a task. A cancelled future is aborted, and its result is not used. Returns false if
	/// the task does not exist or is complete.
	pub fn cancel(&mut self, id: TaskId) -> bool {
		if self.tasks.remove(&id).is_some() {
			return true;
		}
		match self.running_async.remove(&id) {
			Some((handle, _)) => {
				handle.abort();
				true
			}
			None => false,
		}
	}

	/// True if the task waits to run, runs now, or is a future that is not complete.
	pub fn is_scheduled(&self, id: TaskId) -> bool {
		self.tasks.contains_key(&id) || self.running_async.contains_key(&id)
	}

	/// The number of tasks and futures that are not complete.
	pub fn len(&self) -> usize {
		self.tasks.len() + self.running_async.len()
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}
}

impl Debug for Scheduler {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Scheduler")
			.field("now", &self.now)
			.field("tasks", &self.tasks.len())
			.field("async", &self.running_async.len())
			.finish()
	}
}

impl GameContext {
	/// Run the results of the complete futures only.
	pub(crate) fn run_async_completions(&mut self) {
		while let Ok((id, then)) = self.scheduler.completed_rx.try_recv() {
			// A cancelled future can complete before the abort, so check that it is still wanted.
			if let Some((_, info)) = self.scheduler.running_async.remove(&id) {
				self.run_task(id, info, then);
			}
		}
	}

	/// Run the results of the complete futures, then the tasks that are due at `ctx.tick`.
	pub(crate) fn run_scheduler(&mut self) {
		self.scheduler.now = self.tick;
		self.run_async_completions();

		let due: Vec<TaskId> = self.scheduler.tasks.iter().filter(|(_, t)| t.next_run <= self.tick).map(|(id, _)| *id).collect();
		for id in due {
			// An earlier task can cancel this one.
			let Some((f, info)) = self.scheduler.tasks.get_mut(&id).and_then(|t| Some((t.f.take()?, t.info))) else {
				continue;
			};
			match f {
				TaskFn::Once(f) => {
					self.scheduler.tasks.remove(&id);
					self.run_task(id, info, f);
				}
				TaskFn::Repeat(mut f) => {
					self.run_task(id, info, |ctx| f(ctx, id));
					// If the task cancelled itself, it is not in the map now.
					if let Some(task) = self.scheduler.tasks.get_mut(&id) {
						task.next_run = self.tick + task.period;
						task.f = Some(TaskFn::Repeat(f));
					}
				}
			}
		}
	}
}

impl GameContext {
	/// Run one task with its plugin as the owner of new listeners and tasks, and add its time to
	/// the timings.
	fn run_task(&mut self, id: TaskId, info: TaskInfo, f: impl FnOnce(&mut GameContext)) {
		let outer = self.swap_owner(info.owner);
		#[cfg(feature = "timings")]
		if self.timings.is_enabled() {
			let started = std::time::Instant::now();
			f(self);
			self.timings.record_task(id, info.owner, info.name, info.kind, started.elapsed());
			self.swap_owner(outer);
			return;
		}
		#[cfg(not(feature = "timings"))]
		let _ = id;
		f(self);
		self.swap_owner(outer);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;

	#[derive(Default)]
	struct Log(Vec<(u64, &'static str)>);

	fn log(ctx: &mut GameContext, entry: &'static str) {
		let tick = ctx.tick;
		ctx.resources.get_or_insert_with(Log::default).0.push((tick, entry));
	}

	fn logged(ctx: &GameContext) -> Vec<(u64, &'static str)> {
		ctx.resources.get::<Log>().map(|l| l.0.clone()).unwrap_or_default()
	}

	fn run_ticks(ctx: &mut GameContext, n: u64) {
		for _ in 0..n {
			ctx.tick += 1;
			ctx.run_scheduler();
		}
	}

	#[test]
	fn run_later_and_every() {
		let mut ctx = GameContext::new(ServerConfig::default());
		ctx.scheduler.run_later(3, |ctx| log(ctx, "later"));
		ctx.scheduler.run_later(0, |ctx| log(ctx, "next"));
		let every = ctx.scheduler.run_every(2, |ctx, _| log(ctx, "every"));
		run_ticks(&mut ctx, 5);
		assert!(ctx.scheduler.cancel(every));
		run_ticks(&mut ctx, 5);
		assert_eq!(logged(&ctx), [(1, "next"), (2, "every"), (3, "later"), (4, "every")]);
		assert!(ctx.scheduler.is_empty());
	}

	#[test]
	fn tasks_cancel_themselves_and_each_other() {
		let mut ctx = GameContext::new(ServerConfig::default());
		let mut count = 0;
		ctx.scheduler.run_every(1, move |ctx, id| {
			count += 1;
			log(ctx, "self");
			if count == 2 {
				ctx.scheduler.cancel(id);
			}
		});
		let victim = ctx.scheduler.run_later(1, |ctx| log(ctx, "victim"));
		ctx.scheduler.run_later(1, move |ctx| {
			// The victim ran before this task (it was scheduled first), so it is complete.
			assert!(!ctx.scheduler.cancel(victim));
		});
		let late = ctx.scheduler.run_later(2, |ctx| log(ctx, "late"));
		ctx.scheduler.run_later(1, move |ctx| assert!(ctx.scheduler.cancel(late)));

		run_ticks(&mut ctx, 4);
		assert_eq!(logged(&ctx), [(1, "self"), (1, "victim"), (2, "self")]);
	}

	#[test]
	fn task_scheduled_by_a_task_waits_for_the_next_tick() {
		let mut ctx = GameContext::new(ServerConfig::default());
		ctx.scheduler.run_later(1, |ctx| {
			ctx.scheduler.run_later(0, |ctx| log(ctx, "inner"));
		});
		run_ticks(&mut ctx, 1);
		assert!(logged(&ctx).is_empty());
		run_ticks(&mut ctx, 1);
		assert_eq!(logged(&ctx), [(2, "inner")]);
	}

	#[tokio::test]
	async fn async_result_comes_back_as_an_event() {
		let mut ctx = GameContext::new(ServerConfig::default());
		ctx.events.on(|ctx: &mut GameContext, e: &mut AsyncComplete<u32>| {
			assert_eq!(e.output, 42);
			log(ctx, "event");
		});
		let task = ctx.scheduler.spawn_async(async { 42u32 });
		ctx.scheduler.spawn_async_then(async { "text" }, |ctx, s| {
			assert_eq!(s, "text");
			log(ctx, "then");
		});
		let cancelled = ctx.scheduler.spawn_async_then(async { 1u8 }, |ctx, _| log(ctx, "cancelled"));
		assert!(ctx.scheduler.cancel(cancelled));
		assert!(ctx.scheduler.is_scheduled(task));

		// Wait until both futures sent their result.
		for _ in 0..100 {
			if ctx.scheduler.completed_rx.len() >= 2 {
				break;
			}
			tokio::task::yield_now().await;
		}
		run_ticks(&mut ctx, 1);
		assert_eq!(logged(&ctx), [(1, "event"), (1, "then")]);
		assert!(ctx.scheduler.is_empty());
	}
}
