//! The chunk worker pool.
//!
//! The pool has its own threads. The game loop puts jobs into bounded job queues, and the
//! workers put their results into a bounded result queue. The game loop takes the results at
//! the chunk step of the tick and changes the instances, so the workers never touch world state.
//!
//! A worker frees its slot when its job ends, not when the game loop takes the result. Thus the
//! workers start the next jobs between ticks. When the result queue is full, the workers wait
//! until the game loop takes results.
//!
//! The workers take jobs in this order: packet encodes, chunk lights, chunk loads for players,
//! then chunk loads for pre-generation. Loads (with generation) have one limit. Encodes and lights
//! share the other limit (`Limits::encodes`), and its job queue room.
//!
//! A job queue holds about one tick of work for each slot (`QUEUED_WORK`), from the mean time of
//! the last jobs of its kind. Thus cheap jobs (a flat chunk takes less than 1 ms) keep the
//! workers busy for the whole tick, and expensive jobs (vanilla generation) keep a short queue, so
//! the order of the queue (nearest chunk first) stays current.

use crate::instance::chunk::ChunkPos;
use crate::instance::stream::{ChunkJob, ChunkPacketParts, LightJob, LitChunk, Revision, encode_all};
use crate::instance::{InstanceId, PreparedChunk};
use crate::network::Frame;
use log::error;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// The fewest jobs that can wait in each queue, for each slot of the job kind.
const MIN_QUEUED_PER_SLOT: usize = 2;
/// The most jobs that can wait in each queue, for each slot of the job kind.
const MAX_QUEUED_PER_SLOT: usize = 64;
/// The work that a queue holds for each slot: about one tick at 20 TPS.
const QUEUED_WORK: Duration = Duration::from_millis(50);
/// The job time before the first job of a kind ends.
const START_JOB_TIME: Duration = Duration::from_millis(5);
/// The results that can wait for the game loop, for each slot. It is more than the queue can
/// hold, so a worker never waits for the game loop.
const RESULTS_PER_SLOT: usize = MAX_QUEUED_PER_SLOT + 2;

/// The jobs that a queue can hold: `QUEUED_WORK` of work for each slot, from the mean job time.
fn queue_room(slots: usize, job_time: Duration) -> usize {
	let per_slot = (QUEUED_WORK.as_nanos() / job_time.as_nanos().max(1)) as usize;
	slots * per_slot.clamp(MIN_QUEUED_PER_SLOT, MAX_QUEUED_PER_SLOT)
}

/// Add a job time to a mean of the last jobs (an exponential mean with weight 1/8).
fn update_mean(mean: &mut Duration, time: Duration) {
	*mean = (*mean * 7 + time) / 8;
}

/// Who waits for a chunk load. Player loads go before pre-generation loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
	Player,
	Pregen,
}

/// The most jobs of each kind that run at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
	pub(crate) loads: usize,
	/// Encodes and lights together.
	pub(crate) encodes: usize,
}

impl Limits {
	fn threads(self) -> usize {
		self.loads + self.encodes
	}
}

struct LoadJob {
	instance: InstanceId,
	pos: ChunkPos,
	job: ChunkJob,
}

/// A chunk packet to make from a snapshot and to encode for each compression threshold.
pub(crate) struct EncodeJob {
	pub(crate) instance: InstanceId,
	pub(crate) pos: ChunkPos,
	pub(crate) revision: Revision,
	pub(crate) parts: ChunkPacketParts,
	pub(crate) formats: Vec<Option<u32>>,
}

struct LightWork {
	instance: InstanceId,
	job: LightJob,
}

/// The result of a job, for the game loop.
pub(crate) enum ChunkResult {
	/// `chunk` is `None` if the worker failed.
	Load {
		instance: InstanceId,
		pos: ChunkPos,
		chunk: Option<PreparedChunk>,
	},
	Encode {
		instance: InstanceId,
		pos: ChunkPos,
		revision: Revision,
		frames: Vec<Frame>,
	},
	Light {
		instance: InstanceId,
		lit: LitChunk,
	},
}

enum Job {
	Load(LoadJob),
	Encode(EncodeJob),
	Light(LightWork),
}

impl Job {
	fn run(self) -> ChunkResult {
		match self {
			Job::Load(LoadJob {
				instance,
				pos,
				job,
			}) => ChunkResult::Load {
				instance,
				pos,
				chunk: catch_unwind(AssertUnwindSafe(|| job.load(pos))).ok(),
			},
			Job::Encode(job) => ChunkResult::Encode {
				instance: job.instance,
				pos: job.pos,
				revision: job.revision,
				frames: catch_unwind(AssertUnwindSafe(|| encode_all(&job.parts.into_packet(), job.pos, &job.formats))).unwrap_or_default(),
			},
			Job::Light(LightWork {
				instance,
				job,
			}) => {
				let light = catch_unwind(AssertUnwindSafe(|| job.run())).ok();
				ChunkResult::Light {
					instance,
					lit: LitChunk {
						pos: job.pos,
						sections: job.sections,
						light,
					},
				}
			}
		}
	}
}

/// The state that the game loop and the workers share.
struct Queues {
	limits: Limits,
	encodes: VecDeque<EncodeJob>,
	lights: VecDeque<LightWork>,
	player: VecDeque<LoadJob>,
	pregen: VecDeque<LoadJob>,
	running_loads: usize,
	running_encodes: usize,
	/// The mean time of the last loads, and of the last encodes and lights.
	load_time: Duration,
	encode_time: Duration,
	closed: bool,
}

impl Queues {
	fn new(limits: Limits) -> Self {
		Self {
			limits,
			encodes: VecDeque::new(),
			lights: VecDeque::new(),
			player: VecDeque::new(),
			pregen: VecDeque::new(),
			running_loads: 0,
			running_encodes: 0,
			load_time: START_JOB_TIME,
			encode_time: START_JOB_TIME,
			closed: false,
		}
	}

	/// The next job that a free slot can run.
	fn take(&mut self) -> Option<Job> {
		if self.running_encodes < self.limits.encodes {
			if let Some(job) = self.encodes.pop_front() {
				self.running_encodes += 1;
				return Some(Job::Encode(job));
			}
			if let Some(job) = self.lights.pop_front() {
				self.running_encodes += 1;
				return Some(Job::Light(job));
			}
		}
		if self.running_loads < self.limits.loads
			&& let Some(job) = self.player.pop_front().or_else(|| self.pregen.pop_front())
		{
			self.running_loads += 1;
			return Some(Job::Load(job));
		}
		None
	}

	fn finish(&mut self, result: &ChunkResult, time: Duration) {
		match result {
			ChunkResult::Load {
				..
			} => {
				self.running_loads = self.running_loads.saturating_sub(1);
				update_mean(&mut self.load_time, time);
			}
			ChunkResult::Encode {
				..
			}
			| ChunkResult::Light {
				..
			} => {
				self.running_encodes = self.running_encodes.saturating_sub(1);
				update_mean(&mut self.encode_time, time);
			}
		}
	}

	fn lane(&self, priority: Priority) -> &VecDeque<LoadJob> {
		match priority {
			Priority::Player => &self.player,
			Priority::Pregen => &self.pregen,
		}
	}

	fn has_load_room(&self, priority: Priority) -> bool {
		self.lane(priority).len() < queue_room(self.limits.loads, self.load_time)
	}

	fn has_encode_room(&self) -> bool {
		self.encodes.len() + self.lights.len() < queue_room(self.limits.encodes, self.encode_time)
	}

	fn promote(&mut self, instance: InstanceId, pos: ChunkPos) {
		if !self.has_load_room(Priority::Player) {
			return;
		}
		if let Some(index) = self.pregen.iter().position(|job| job.instance == instance && job.pos == pos)
			&& let Some(job) = self.pregen.remove(index)
		{
			self.player.push_back(job);
		}
	}
}

struct Shared {
	queues: Mutex<Queues>,
	wake: Condvar,
}

impl Shared {
	fn lock(&self) -> MutexGuard<'_, Queues> {
		self.queues.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

struct Pool {
	shared: Arc<Shared>,
	results: Receiver<ChunkResult>,
	results_tx: SyncSender<ChunkResult>,
	result_capacity: usize,
	threads: usize,
}

impl Drop for Pool {
	fn drop(&mut self) {
		self.shared.lock().closed = true;
		self.shared.wake.notify_all();
	}
}

/// The worker pool of the chunk step. It starts its threads when it gets its first job.
#[derive(Default)]
pub(crate) struct ChunkWorkers {
	pool: Option<Pool>,
}

impl ChunkWorkers {
	/// Start the pool or apply new limits. Returns false if no worker thread runs.
	pub(crate) fn start(&mut self, limits: Limits) -> bool {
		if limits.loads == 0 {
			return false;
		}
		let pool = self.pool.get_or_insert_with(|| {
			let result_capacity = RESULTS_PER_SLOT * limits.threads();
			let (results_tx, results) = sync_channel(result_capacity);
			Pool {
				shared: Arc::new(Shared {
					queues: Mutex::new(Queues::new(limits)),
					wake: Condvar::new(),
				}),
				results,
				results_tx,
				result_capacity,
				threads: 0,
			}
		});
		{
			let mut queues = pool.shared.lock();
			if queues.limits != limits {
				queues.limits = limits;
				pool.shared.wake.notify_all();
			}
		}
		// Threads are never stopped, so a smaller limit leaves some threads idle.
		while pool.threads < limits.threads() {
			let shared = pool.shared.clone();
			let results = pool.results_tx.clone();
			let spawned = thread::Builder::new().name(format!("chunk-worker-{}", pool.threads)).spawn(move || work(&shared, &results));
			match spawned {
				Ok(_) => pool.threads += 1,
				Err(e) => {
					error!("Cannot start a chunk worker thread: {e}");
					break;
				}
			}
		}
		pool.threads > 0
	}

	/// True if a load of this priority can go into its queue now.
	pub(crate) fn has_load_room(&self, priority: Priority) -> bool {
		self.pool.as_ref().is_some_and(|pool| pool.shared.lock().has_load_room(priority))
	}

	/// True if an encode or a light can go into its queue now.
	pub(crate) fn has_encode_room(&self) -> bool {
		self.pool.as_ref().is_some_and(|pool| pool.shared.lock().has_encode_room())
	}

	/// Queue a chunk load. Check `has_load_room` first: this does not enforce the bound.
	pub(crate) fn submit_load(&self, priority: Priority, instance: InstanceId, pos: ChunkPos, job: ChunkJob) {
		let Some(pool) = &self.pool else { return };
		let job = LoadJob {
			instance,
			pos,
			job,
		};
		let mut queues = pool.shared.lock();
		match priority {
			Priority::Player => queues.player.push_back(job),
			Priority::Pregen => queues.pregen.push_back(job),
		}
		drop(queues);
		pool.shared.wake.notify_one();
	}

	/// Queue a packet encode. Check `has_encode_room` first: this does not enforce the bound.
	pub(crate) fn submit_encode(&self, job: EncodeJob) {
		let Some(pool) = &self.pool else { return };
		pool.shared.lock().encodes.push_back(job);
		pool.shared.wake.notify_one();
	}

	/// Queue a chunk light. Check `has_encode_room` first: this does not enforce the bound.
	pub(crate) fn submit_light(&self, instance: InstanceId, job: LightJob) {
		let Some(pool) = &self.pool else { return };
		pool.shared.lock().lights.push_back(LightWork {
			instance,
			job,
		});
		pool.shared.wake.notify_one();
	}

	/// Move a queued pre-generation load into the player queue, if the player queue has room.
	pub(crate) fn promote(&self, instance: InstanceId, pos: ChunkPos) {
		if let Some(pool) = &self.pool {
			pool.shared.lock().promote(instance, pos);
		}
	}

	/// The results that wait for the game loop, at most one result queue's worth, so that fast
	/// workers cannot keep the game loop here.
	pub(crate) fn take_results(&self) -> Vec<ChunkResult> {
		let Some(pool) = &self.pool else { return Vec::new() };
		pool.results.try_iter().take(pool.result_capacity).collect()
	}

	/// The jobs that run now: loads and encodes.
	#[cfg(test)]
	pub(crate) fn running(&self) -> (usize, usize) {
		self.pool.as_ref().map_or((0, 0), |pool| {
			let queues = pool.shared.lock();
			(queues.running_loads, queues.running_encodes)
		})
	}
}

/// The loop of a worker thread. It ends when the pool closes.
fn work(shared: &Shared, results: &SyncSender<ChunkResult>) {
	loop {
		let job = {
			let mut queues = shared.lock();
			loop {
				if queues.closed {
					return;
				}
				if let Some(job) = queues.take() {
					break job;
				}
				queues = shared.wake.wait(queues).unwrap_or_else(PoisonError::into_inner);
			}
		};
		let started = Instant::now();
		let result = job.run();
		shared.lock().finish(&result, started.elapsed());
		// The free slot can take a job that waits for a slot of this kind.
		shared.wake.notify_all();
		if results.send(result).is_err() {
			return;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::instance::{Instance, Instances};
	use sandstone::protocol::game::world::block_states::STONE;

	fn instances() -> (Instances, InstanceId) {
		let mut instances = Instances::new();
		let generator = FlatGenerator::new(&DimensionType::OVERWORLD, &[FlatLayer::new(STONE, 1)], "minecraft:plains");
		let id = instances.add(Instance::new(DimensionType::OVERWORLD, generator));
		(instances, id)
	}

	fn load(instances: &Instances, id: InstanceId, x: i32) -> LoadJob {
		LoadJob {
			instance: id,
			pos: ChunkPos::new(x, 0),
			job: instances.get(id).unwrap().chunk_job(),
		}
	}

	fn positions(lane: &VecDeque<LoadJob>) -> Vec<ChunkPos> {
		lane.iter().map(|job| job.pos).collect()
	}

	#[test]
	fn encodes_and_player_loads_go_first_with_separate_limits() {
		let (instances, id) = instances();
		let mut queues = Queues::new(Limits {
			loads: 1,
			encodes: 0,
		});
		queues.pregen.push_back(load(&instances, id, 1));
		queues.player.push_back(load(&instances, id, 2));
		let Some(Job::Load(first)) = queues.take() else { panic!("a load runs") };
		assert_eq!(first.pos, ChunkPos::new(2, 0), "the player load runs first");
		assert!(queues.take().is_none(), "the load limit is full");
		queues.finish(
			&ChunkResult::Load {
				instance: id,
				pos: first.pos,
				chunk: None,
			},
			Duration::from_millis(1),
		);
		let Some(Job::Load(second)) = queues.take() else { panic!("a load runs") };
		assert_eq!(second.pos, ChunkPos::new(1, 0));
	}

	#[test]
	fn a_player_request_promotes_a_queued_pregen_load() {
		let (instances, id) = instances();
		let mut queues = Queues::new(Limits {
			loads: 1,
			encodes: 0,
		});
		// Slow loads: the queue has the smallest room.
		queues.load_time = Duration::from_secs(1);
		for x in 1..=4 {
			queues.pregen.push_back(load(&instances, id, x));
		}
		queues.promote(id, ChunkPos::new(3, 0));
		queues.promote(id, ChunkPos::new(9, 0));
		assert_eq!(positions(&queues.player), [ChunkPos::new(3, 0)]);
		assert_eq!(positions(&queues.pregen), [ChunkPos::new(1, 0), ChunkPos::new(2, 0), ChunkPos::new(4, 0)]);

		queues.promote(id, ChunkPos::new(1, 0));
		queues.promote(id, ChunkPos::new(2, 0));
		assert_eq!(positions(&queues.player), [ChunkPos::new(3, 0), ChunkPos::new(1, 0)], "the player queue is bounded");
		assert_eq!(positions(&queues.pregen), [ChunkPos::new(2, 0), ChunkPos::new(4, 0)]);
	}

	#[test]
	fn the_queue_room_follows_the_job_time() {
		assert_eq!(queue_room(2, Duration::from_secs(1)), 2 * MIN_QUEUED_PER_SLOT, "slow jobs keep a short queue");
		assert_eq!(queue_room(2, Duration::from_millis(5)), 20, "one tick of work for each slot");
		assert_eq!(queue_room(2, Duration::ZERO), 2 * MAX_QUEUED_PER_SLOT);
		assert_eq!(queue_room(0, Duration::from_millis(1)), 0);

		let mut mean = Duration::from_millis(8);
		update_mean(&mut mean, Duration::ZERO);
		assert_eq!(mean, Duration::from_millis(7));
		for _ in 0..100 {
			update_mean(&mut mean, Duration::from_micros(100));
		}
		assert!(mean < Duration::from_micros(110), "the mean follows the new job times: {mean:?}");
	}

	#[test]
	fn workers_continue_before_the_game_loop_takes_results() {
		let (instances, id) = instances();
		let instance = instances.get(id).unwrap();
		let mut workers = ChunkWorkers::default();
		assert!(workers.start(Limits {
			loads: 1,
			encodes: 1,
		}));
		for x in 0..2 {
			assert!(workers.has_load_room(Priority::Player));
			workers.submit_load(Priority::Player, id, ChunkPos::new(x, 0), instance.chunk_job());
		}
		let deadline = Instant::now() + Duration::from_secs(10);
		let idle = |workers: &ChunkWorkers| {
			let queues = workers.pool.as_ref().unwrap().shared.lock();
			queues.player.is_empty() && queues.running_loads == 0
		};
		// With one load slot, the second load runs only if the first freed its slot before the
		// game loop took its result.
		while !idle(&workers) {
			assert!(Instant::now() < deadline, "the second load runs while the first result waits");
			thread::sleep(Duration::from_millis(1));
		}
		// A worker frees its slot just before it sends its result.
		let mut results = Vec::new();
		while results.len() < 2 {
			assert!(Instant::now() < deadline, "both results come");
			results.extend(workers.take_results());
			thread::sleep(Duration::from_millis(1));
		}
		assert_eq!(results.len(), 2);
		assert!(results.iter().all(|r| matches!(
			r,
			ChunkResult::Load {
				chunk: Some(_),
				..
			}
		)));
	}
}
