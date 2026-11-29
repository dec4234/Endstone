//! The queued path searches of the game loop: the path budget of each instance, and the long
//! searches off the game thread. See `entity::path`.

use crate::entity::path::{ChunkSnapshot, Job, PathOptions, PathPoll, PathTicket, Request, Search};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::player::Vec3;
use std::collections::{HashMap, VecDeque};

/// A result that nobody takes in this number of ticks is removed.
const RESULT_TICKS: u64 = 600;

impl GameContext {
	/// Queue a path search in an instance, from `start` (the feet of the entity) to `goal`. Get
	/// the result with `poll_path`, from the next tick. A search that ends in one tick is ready
	/// in the next tick; a longer one continues in the next ticks, in the path budget of the
	/// instance (see `Instance::path_budget`). A long search (see `PathOptions::async_distance`)
	/// runs off the game thread.
	///
	/// A `Navigator` does this for you.
	pub fn find_path(&mut self, instance: InstanceId, start: Vec3, goal: Vec3, options: &PathOptions) -> PathTicket {
		let job = match self.instances.get(instance) {
			Some(inst) => {
				let mut search = Search::new(inst, start, goal, options.clone());
				if search.is_done() {
					Job::Done(search.take_result(), self.tick)
				} else {
					Job::Queued(Box::new(search))
				}
			}
			None => Job::Done(None, self.tick),
		};
		let queued = matches!(job, Job::Queued(_));
		let ticket = self.paths.requests.insert(Request {
			instance,
			job,
		});
		if queued {
			self.paths.queue.push_back(ticket);
		}
		ticket
	}

	/// The result of a queued search. `Found` and `NotFound` remove the search, so a second call
	/// gives `NotFound`.
	pub fn poll_path(&mut self, ticket: PathTicket) -> PathPoll {
		match self.paths.requests.get(ticket).map(|r| &r.job) {
			None => PathPoll::NotFound,
			Some(Job::Queued(_) | Job::Running(_)) => PathPoll::Pending,
			Some(Job::Done(..)) => match self.paths.requests.remove(ticket).map(|r| r.job) {
				Some(Job::Done(Some(path), _)) => PathPoll::Found(path),
				_ => PathPoll::NotFound,
			},
		}
	}

	/// Stop a queued search. Returns false if the ticket is not known.
	pub fn cancel_path(&mut self, ticket: PathTicket) -> bool {
		let Some(request) = self.paths.requests.remove(ticket) else { return false };
		if let Job::Running(task) = request.job {
			self.paths.running -= 1;
			if let Some(task) = task {
				self.scheduler.cancel(task);
			}
		}
		true
	}

	/// Run the queued searches: start the long ones off the game thread, and run the others in
	/// the path budget of their instance.
	pub(crate) fn tick_paths(&mut self) {
		let now = self.tick;
		self.paths.requests.retain(|_, r| !matches!(r.job, Job::Done(_, done) if now.saturating_sub(done) > RESULT_TICKS));
		self.paths.nodes_last_tick = 0;
		if self.paths.queue.is_empty() {
			return;
		}
		let can_spawn = tokio::runtime::Handle::try_current().is_ok();
		let mut budgets: HashMap<InstanceId, usize> = HashMap::new();
		let mut used_total = 0;
		let mut keep = VecDeque::new();
		for ticket in std::mem::take(&mut self.paths.queue) {
			// A cancelled search is not in the map.
			let Some(request) = self.paths.requests.get_mut(ticket) else { continue };
			let Job::Queued(search) = &mut request.job else { continue };
			let Some(instance) = self.instances.get(request.instance) else {
				request.job = Job::Done(None, now);
				continue;
			};

			let options = search.options();
			let long = options.shade_eye_height.is_none() && options.async_distance.is_some_and(|d| search.distance() >= d);
			if can_spawn && long && search.visited() == 0 && self.paths.running < self.paths.max_async {
				let (min, max) = search.chunk_area();
				let snapshot = ChunkSnapshot::new(instance, min, max);
				let Job::Queued(mut search) = std::mem::replace(&mut request.job, Job::Running(None)) else {
					unreachable!()
				};
				let work = tokio::task::spawn_blocking(move || {
					search.run(&snapshot, usize::MAX);
					search.take_result()
				});
				let task = self.scheduler.spawn_async_then(async move { work.await.unwrap_or(None) }, move |ctx, path| {
					let tick = ctx.tick;
					if let Some(request) = ctx.paths.requests.get_mut(ticket)
						&& matches!(request.job, Job::Running(_))
					{
						request.job = Job::Done(path, tick);
						ctx.paths.running -= 1;
					}
				});
				request.job = Job::Running(Some(task));
				self.paths.running += 1;
				continue;
			}

			let budget = budgets.entry(request.instance).or_insert_with(|| instance.path_budget());
			if *budget == 0 {
				keep.push_back(ticket);
				continue;
			}
			let used = search.run(instance, *budget);
			*budget -= used.min(*budget);
			used_total += used;
			if search.is_done() {
				request.job = Job::Done(search.take_result(), now);
			} else {
				keep.push_back(ticket);
			}
		}
		self.paths.queue = keep;
		self.paths.nodes_last_tick = used_total;
	}
}

#[cfg(test)]
pub(crate) mod tests {
	use crate::config::ServerConfig;
	use crate::entity::path::tests::{at, check, wall, world};
	use crate::entity::path::{Navigator, NodeKind, PathOptions, PathPoll};
	use crate::entity::{Entity, EntityType, Physics};
	use crate::game::GameContext;
	use crate::instance::InstanceId;
	use crate::instance::block::BlockPos;
	use crate::player::Vec3;
	use sandstone::protocol::game::world::block_states::STONE;
	use std::time::{Duration, Instant};

	fn context() -> (GameContext, InstanceId) {
		let mut ctx = GameContext::new(ServerConfig::default());
		let instance = ctx.instances.add(world());
		(ctx, instance)
	}

	fn tick(ctx: &mut GameContext) {
		ctx.tick += 1;
		ctx.run_scheduler();
		ctx.tick_paths();
	}

	#[test]
	fn a_queued_search_is_ready_in_the_next_tick() {
		let (mut ctx, instance) = context();
		let ticket = ctx.find_path(instance, at(0, 0), at(10, 0), &PathOptions::new(0.6, 1.95));
		assert!(matches!(ctx.poll_path(ticket), PathPoll::Pending));
		tick(&mut ctx);
		let PathPoll::Found(path) = ctx.poll_path(ticket) else { panic!("no path") };
		assert!(path.reached_goal());
		assert!(matches!(ctx.poll_path(ticket), PathPoll::NotFound), "the result is taken");

		let ticket = ctx.find_path(instance, Vec3::new(0.5, 50.0, 0.5), at(10, 0), &PathOptions::new(0.6, 1.95));
		assert!(matches!(ctx.poll_path(ticket), PathPoll::NotFound), "no start node: no wait");
	}

	#[test]
	fn the_budget_splits_searches_over_ticks() {
		let (mut ctx, instance) = context();
		ctx.instances.get_mut(instance).unwrap().set_path_budget(100);
		let options = PathOptions::new(0.6, 1.95).with_async_distance(None);
		let tickets: Vec<_> = (0..20).map(|i| ctx.find_path(instance, at(0, i - 10), at(30, i - 10), &options)).collect();
		let mut ticks = 0;
		while ctx.paths.pending() > 0 {
			tick(&mut ctx);
			assert!(ctx.paths.nodes_last_tick() <= 100);
			ticks += 1;
			assert!(ticks < 100);
		}
		// Each search visits 31 nodes, so 620 nodes need 7 ticks.
		assert_eq!(ticks, 7);
		for t in tickets {
			let PathPoll::Found(path) = ctx.poll_path(t) else { panic!("no path") };
			assert!(path.reached_goal());
			assert_eq!(path.len(), 31);
		}
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn a_long_search_runs_off_the_game_thread() {
		let (mut ctx, instance) = context();
		wall(ctx.instances.get_mut(instance).unwrap(), 20, -10, 10, 3);
		let options = PathOptions::new(0.6, 1.95).with_async_distance(Some(16.0));
		let ticket = ctx.find_path(instance, at(0, 0), at(40, 0), &options);
		tick(&mut ctx);
		assert_eq!(ctx.paths.running_async(), 1);
		assert_eq!(ctx.paths.nodes_last_tick(), 0, "no nodes on the game thread");
		let start = Instant::now();
		let path = loop {
			tokio::time::sleep(Duration::from_millis(5)).await;
			tick(&mut ctx);
			match ctx.poll_path(ticket) {
				PathPoll::Pending => assert!(start.elapsed() < Duration::from_secs(10)),
				PathPoll::Found(path) => break path,
				PathPoll::NotFound => panic!("no path"),
			}
		};
		assert!(path.reached_goal());
		check(ctx.instances.get(instance).unwrap(), &path);
		assert_eq!(ctx.paths.running_async(), 0);
	}

	/// Walk to the next point of the navigator, with the physics of the entity: a simple mover
	/// for the tests (milestone 15.2 adds the move control).
	fn walk(ctx: &mut GameContext, entity: crate::entity::EntityId, nav: &mut Navigator) {
		let target = nav.tick(ctx, entity);
		let (p, instance) = {
			let e = ctx.entities.get(entity).unwrap();
			(e.position(), e.instance())
		};
		let jump = target.is_some_and(|t| crate::entity::path::wants_jump(ctx.instances.get(instance).unwrap(), p, t, &nav.options));
		let e = ctx.entities.get_mut(entity).unwrap();
		let v = e.velocity();
		let Some(t) = target else {
			e.set_velocity(Vec3::new(0.0, v.y, 0.0));
			return;
		};
		let (dx, dz) = (t.x - p.x, t.z - p.z);
		let d = (dx * dx + dz * dz).sqrt().max(1e-6);
		let speed = 0.2f64.min(d);
		let vy = if e.on_ground() && jump {
			0.42
		} else {
			v.y
		};
		e.set_velocity(Vec3::new(dx / d * speed, vy, dz / d * speed));
	}

	fn run_tick(ctx: &mut GameContext) {
		tick(ctx);
		ctx.tick_physics();
		ctx.sync_blocks();
	}

	#[test]
	fn a_navigator_walks_around_a_wall_and_repaths_for_a_new_block() {
		let (mut ctx, instance) = context();
		wall(ctx.instances.get_mut(instance).unwrap(), 5, -4, 4, 3);
		let ty = EntityType::from_name("zombie").unwrap();
		let zombie = ctx.spawn_entity(instance, Entity::new(ty, at(0, 0)).with_physics(Physics::for_type(ty))).unwrap();
		let mut nav = Navigator::for_type(ty);
		nav.set_goal(at(10, 0));
		let mut searches = 0;
		let mut blocked = false;
		for _ in 0..400 {
			let was_searching = nav.is_searching();
			walk(&mut ctx, zombie, &mut nav);
			if nav.is_searching() && !was_searching {
				searches += 1;
			}
			run_tick(&mut ctx);
			// When the zombie is at the wall end, put a block on the next nodes.
			if !blocked
				&& let Some(path) = nav.path()
				&& let Some(next) = path.nodes().get(nav.next_index() + 2)
				&& next.pos.z.abs() >= 5
			{
				let pos = next.pos;
				ctx.instances.get_mut(instance).unwrap().set_block(BlockPos::new(pos.x, pos.y + 1, pos.z), STONE);
				blocked = true;
			}
			if nav.has_arrived() {
				break;
			}
		}
		let p = ctx.entities.get(zombie).unwrap().position();
		assert!(nav.has_arrived(), "the zombie is at {p:?}");
		assert!((p.x - 10.5).abs() < 0.8 && (p.z - 0.5).abs() < 0.8, "{p:?}");
		assert!(blocked);
		assert!(searches >= 2, "one search, and one for the new block");
		check(ctx.instances.get(instance).unwrap(), nav.path().unwrap());
	}

	#[test]
	fn a_navigator_jumps_up_a_step() {
		let (mut ctx, instance) = context();
		wall(ctx.instances.get_mut(instance).unwrap(), 3, -30, 30, 1);
		let ty = EntityType::from_name("zombie").unwrap();
		let zombie = ctx.spawn_entity(instance, Entity::new(ty, at(0, 0)).with_physics(Physics::for_type(ty))).unwrap();
		let mut nav = Navigator::for_type(ty);
		nav.set_goal(at(6, 0));
		for _ in 0..200 {
			walk(&mut ctx, zombie, &mut nav);
			run_tick(&mut ctx);
			if nav.has_arrived() {
				break;
			}
		}
		assert!(nav.has_arrived(), "{:?}", ctx.entities.get(zombie).unwrap().position());
		assert!(nav.path().unwrap().nodes().iter().any(|n| n.kind == NodeKind::Jump));
	}

	/// A maze of 15 x 15 cells (31 x 31 blocks) with walls of 3 blocks.
	pub(crate) fn maze(ctx: &mut GameContext, instance: InstanceId) -> Vec<(i32, i32)> {
		const N: i32 = 15;
		let inst = ctx.instances.get_mut(instance).unwrap();
		for x in 0..=2 * N {
			for z in 0..=2 * N {
				if x % 2 == 0 || z % 2 == 0 {
					for y in 0..3 {
						inst.set_block(BlockPos::new(x, y, z), STONE);
					}
				}
			}
		}
		// A depth-first maze with a fixed random sequence.
		let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
		let mut random = move |n: usize| {
			seed ^= seed << 13;
			seed ^= seed >> 7;
			seed ^= seed << 17;
			(seed % n as u64) as usize
		};
		let mut seen = vec![false; (N * N) as usize];
		let mut stack = vec![(0, 0)];
		seen[0] = true;
		while let Some(&(cx, cz)) = stack.last() {
			let next: Vec<(i32, i32)> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
				.into_iter()
				.map(|(dx, dz)| (cx + dx, cz + dz))
				.filter(|&(x, z)| (0..N).contains(&x) && (0..N).contains(&z) && !seen[(x * N + z) as usize])
				.collect();
			if next.is_empty() {
				stack.pop();
				continue;
			}
			let (nx, nz) = next[random(next.len())];
			seen[(nx * N + nz) as usize] = true;
			for y in 0..3 {
				inst.set_block(BlockPos::new(cx + nx + 1, y, cz + nz + 1), crate::instance::block::default_state("air").unwrap());
			}
			stack.push((nx, nz));
		}
		(0..N).flat_map(|x| (0..N).map(move |z| (2 * x + 1, 2 * z + 1))).collect()
	}

	/// 200 searches at the same time in a maze: the budget keeps each tick short, and all paths
	/// get to the goal with no node in a block.
	#[test]
	fn benchmark_200_searches_in_a_maze() {
		let (mut ctx, instance) = context();
		let cells = maze(&mut ctx, instance);
		let options = PathOptions::new(0.6, 1.95).with_async_distance(None).with_max_nodes(4_000);
		let goal = at(15, 15);
		let tickets: Vec<_> = (0..200)
			.map(|i| ctx.find_path(instance, at(cells[i * 7 % cells.len()].0, cells[i * 7 % cells.len()].1), goal, &options))
			.collect();
		let mut slowest = Duration::ZERO;
		let mut ticks = 0;
		while ctx.paths.pending() > 0 {
			let start = Instant::now();
			tick(&mut ctx);
			slowest = slowest.max(start.elapsed());
			ticks += 1;
			assert!(ticks < 1000);
		}
		let mut nodes = 0;
		for t in tickets {
			let PathPoll::Found(path) = ctx.poll_path(t) else { panic!("no path") };
			assert!(path.reached_goal());
			check(ctx.instances.get(instance).unwrap(), &path);
			nodes += path.nodes_visited();
		}
		println!("200 maze searches: {nodes} nodes in {ticks} ticks, slowest tick {slowest:?}");
		if !cfg!(debug_assertions) {
			assert!(slowest < Duration::from_millis(25), "a tick took {slowest:?}");
		}
	}
}
