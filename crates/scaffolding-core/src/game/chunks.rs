//! The chunk sends of each tick.
//!
//! The step has three parts:
//!
//! 1. Each player asks for the nearest chunks that wait (a window of `ChunkTracker::prefetch`
//!    chunks). The chunks of all players go into one queue, nearest to their player first, and
//!    each chunk is in the queue only once.
//! 2. The queue is prepared in the budget of the tick (`ChunkSendConfig::prepare_per_tick`): the
//!    workers load or generate missing chunks, and light each chunk alone. The game loop adds the
//!    light across the chunk borders and takes copy-on-write snapshots of the blocks and the
//!    light of each chunk. Worker threads make the packets (the block and biome palettes and the
//!    light arrays) and encode them (serialize and compress), and the instance keeps the frames,
//!    so all players get the same bytes.
//! 3. Each player gets the ready chunks, nearest first, at the speed of its client, while the
//!    bytes of the tick are in `ChunkSendConfig::bytes_per_tick`.
//!
//! The workers are the threads of `chunk_workers`: at most `ChunkSendConfig::workers` loads and
//! `ChunkSendConfig::encode_workers` encodes and lights at the same time. The workers keep going between
//! ticks, and this step takes their results first. With no tokio runtime (tests), all work runs
//! on the game thread.

use crate::game::GameContext;
use crate::game::chunk_workers::{ChunkResult, EncodeJob, Limits, Priority};
use crate::instance::chunk::ChunkPos;
use crate::instance::stream::LitChunk;
use crate::instance::{ChunkView, InstanceId};
use crate::player::PlayerId;
use log::error;
use std::collections::HashMap;

/// A chunk that players wait for: the distance (squared) to the nearest of them, and the
/// compression thresholds of their connections.
struct Request {
	distance: i64,
	order: usize,
	formats: Vec<Option<u32>>,
}

impl GameContext {
	/// Move the chunk view of each player that went into a new chunk, prepare the chunks that the
	/// players wait for, and send the ready chunks at the speed of each client.
	pub(crate) fn send_chunks(&mut self) {
		self.finish_chunk_work();
		let view_distance = self.config.view_distance;
		for (_, player) in self.players.iter_mut() {
			let Some(old) = player.chunks.view() else { continue };
			let view = ChunkView::around(player.position, view_distance);
			if view != old {
				player.chunks.set_view(&player.connection, view);
			}
		}

		// Start at another player in each tick, so that no player always comes last.
		let mut order: Vec<PlayerId> = self.players.iter().map(|(id, _)| id).collect();
		if !order.is_empty() {
			let start = (self.tick % order.len() as u64) as usize;
			order.rotate_left(start);
		}

		let requests = self.chunk_requests(&order);
		self.prepare_chunks(requests);
		self.deliver_chunks(&order);
		self.tick_pregen();
	}

	/// The chunks in the window of each player that are not ready.
	fn chunk_requests(&self, order: &[PlayerId]) -> HashMap<(InstanceId, ChunkPos), Request> {
		let mut requests: HashMap<(InstanceId, ChunkPos), Request> = HashMap::new();
		for (index, id) in order.iter().enumerate() {
			let Some(player) = self.players.get(*id) else { continue };
			let Some(instance) = self.instances.get(player.instance) else { continue };
			let Some(view) = player.chunks.view() else { continue };
			let compression = player.connection.compression();
			for pos in player.chunks.nearest().take(player.chunks.prefetch()) {
				if instance.ready_frame(pos, compression).is_some() {
					continue;
				}
				let distance = pos.distance_squared(view.center());
				let request = requests.entry((player.instance, pos)).or_insert(Request {
					distance,
					order: index,
					formats: Vec::new(),
				});
				if (distance, index) < (request.distance, request.order) {
					request.distance = distance;
					request.order = index;
				}
				if !request.formats.contains(&compression) {
					request.formats.push(compression);
				}
			}
		}
		requests
	}

	/// Prepare the requested chunks, nearest first, in the budget of the tick.
	fn prepare_chunks(&mut self, requests: HashMap<(InstanceId, ChunkPos), Request>) {
		if requests.is_empty() {
			return;
		}
		let mut queue: Vec<((InstanceId, ChunkPos), Request)> = requests.into_iter().collect();
		queue.sort_unstable_by_key(|(_, r)| (r.distance, r.order));

		let config = &self.config.chunks;
		let mut budget = if config.prepare_per_tick == 0 {
			usize::MAX
		} else {
			config.prepare_per_tick
		};
		let encode_workers = config.encode_workers > 0;
		let can_spawn = config.use_workers() && self.start_chunk_workers();

		for ((instance_id, pos), request) in queue {
			if budget == 0 {
				break;
			}
			let Some(instance) = self.instances.get(instance_id) else { continue };
			if instance.frames.is_encoding(pos) {
				continue;
			}

			let mut waiting = false;
			for needed in instance.missing_packet_chunks(pos) {
				if budget == 0 {
					waiting = true;
					break;
				}
				if self.request_chunk(instance_id, needed, can_spawn, Priority::Player) {
					budget -= 1;
				} else {
					waiting = true;
				}
			}
			if waiting || budget == 0 {
				continue;
			}

			let Some(instance) = self.instances.get_mut(instance_id) else { continue };
			// The workers light the chunks alone. A chunk with an out-of-date light job is lit
			// here, in `chunk_packet_parts`.
			if can_spawn && encode_workers {
				let mut waiting = false;
				for needed in instance.unlit_packet_chunks(pos) {
					if instance.frames.needs_inline_light(needed) {
						continue;
					}
					waiting = true;
					if instance.frames.is_lighting(needed) || budget == 0 || !self.chunk_workers.has_encode_room() {
						continue;
					}
					if let Some(job) = instance.start_light(needed) {
						self.chunk_workers.submit_light(instance_id, job);
						budget -= 1;
					}
				}
				if waiting || budget == 0 {
					continue;
				}
			}

			// The encode of the packet waits for a worker, unless it must run here.
			let inline = !can_spawn || !encode_workers || instance.frames.take_inline(pos);
			if !inline && !self.chunk_workers.has_encode_room() {
				continue;
			}
			let Some((parts, revision, lit)) = instance.chunk_packet_parts(pos) else { continue };
			budget = budget.saturating_sub(1 + lit);
			if inline {
				instance.encode_inline(pos, parts, revision, &request.formats);
				continue;
			}
			instance.frames.start_encode(pos);
			self.chunk_workers.submit_encode(EncodeJob {
				instance: instance_id,
				pos,
				revision,
				parts,
				formats: request.formats,
			});
		}
	}

	/// Start the chunk workers with the limits of the config. Returns false if no worker runs.
	pub(super) fn start_chunk_workers(&mut self) -> bool {
		let config = &self.config.chunks;
		self.chunk_workers.start(Limits {
			loads: config.workers,
			encodes: config.encode_workers,
		})
	}

	/// Apply the results of the chunk workers to the instances.
	fn finish_chunk_work(&mut self) {
		let mut lights: HashMap<InstanceId, Vec<LitChunk>> = HashMap::new();
		for result in self.chunk_workers.take_results() {
			match result {
				ChunkResult::Load {
					instance,
					pos,
					chunk,
				} => {
					if chunk.is_none() {
						error!("Chunk load or generation failed at {}, {}: the worker stopped", pos.x, pos.z);
						self.fail_pregen_load(instance, pos);
					}
					if let Some(instance) = self.instances.get_mut(instance) {
						instance.finish_load(pos, chunk);
					}
				}
				ChunkResult::Encode {
					instance,
					pos,
					revision,
					frames,
				} => {
					if let Some(instance) = self.instances.get_mut(instance) {
						instance.finish_encode(pos, revision, frames);
					}
				}
				ChunkResult::Light {
					instance,
					lit,
				} => {
					if lit.light.is_none() {
						error!("Chunk light failed at {}, {}: the worker stopped", lit.pos.x, lit.pos.z);
					}
					lights.entry(instance).or_default().push(lit);
				}
			}
		}
		// Each instance updates its light one time for all its results.
		for (instance, results) in lights {
			if let Some(instance) = self.instances.get_mut(instance) {
				instance.finish_lights(results);
			}
		}
	}

	/// Load inline only with workers disabled or when a pending save already has the data.
	/// Otherwise queue a worker load if its queue has room. A player request moves a queued
	/// pre-generation load of the chunk to the player queue. Returns whether the chunk is ready.
	pub(super) fn request_chunk(&mut self, id: InstanceId, pos: ChunkPos, use_workers: bool, priority: Priority) -> bool {
		let Some(instance) = self.instances.get_mut(id) else { return false };
		if instance.is_chunk_loaded(pos) {
			return true;
		}
		if !use_workers || instance.has_pending_save(pos) {
			instance.ensure_loaded(pos);
			return true;
		}
		if instance.frames.is_loading(pos) {
			if priority == Priority::Player {
				self.chunk_workers.promote(id, pos);
			}
			return false;
		}
		if self.chunk_workers.has_load_room(priority)
			&& let Some(job) = instance.worker_load(pos)
		{
			self.chunk_workers.submit_load(priority, id, pos, job);
		}
		false
	}

	/// Send the ready chunks to each player, nearest first, at the speed of its client and in
	/// the byte budget of the tick.
	fn deliver_chunks(&mut self, order: &[PlayerId]) {
		let limit = self.config.chunks.bytes_per_tick;
		let mut bytes_left = if limit == 0 {
			usize::MAX
		} else {
			limit
		};
		let mut sent_any = false;
		for id in order {
			let Some(player) = self.players.get_mut(*id) else { continue };
			let Some(instance) = self.instances.get(player.instance) else { continue };
			let allowance = player.chunks.allowance();
			if allowance == 0 {
				continue;
			}
			let compression = player.connection.compression();
			let mut batch = Vec::new();
			let mut full = false;
			for pos in player.chunks.nearest().take(player.chunks.prefetch()) {
				if batch.len() >= allowance {
					break;
				}
				let Some(frame) = instance.ready_frame(pos, compression) else { continue };
				// At least one chunk goes out in each tick, also if it is larger than the budget.
				if sent_any && frame.len() > bytes_left {
					full = true;
					break;
				}
				bytes_left = bytes_left.saturating_sub(frame.len());
				sent_any = true;
				batch.push((pos, frame));
			}
			player.chunks.send_frames(&player.connection, batch);
			if full {
				break;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use crate::config::{ChunkSendConfig, ServerConfig};
	use crate::game::GameContext;
	use crate::game::join;
	use crate::game::tests::{count, packets};
	use crate::instance::block::BlockPos;
	use crate::instance::chunk::{Chunk, ChunkPos};
	use crate::instance::dimension::DimensionType;
	use crate::instance::generator::{ChunkGenerator, FlatGenerator, FlatLayer};
	use crate::instance::loader::{ChunkLoader, MemoryChunkLoader};
	use crate::instance::{Instance, InstanceId, SavePolicy};
	use crate::network::login::GameProfile;
	use crate::network::{ConnectionHandle, ConnectionId, Frame, Outbound};
	use crate::player::gamemode::GameMode;
	use crate::player::{PlayerId, PlayerSpawn, Vec3};
	use sandstone::protocol::game::world::block_states::{GLASS, STONE};
	use sandstone::protocol::packets::Packet;
	use std::collections::HashSet;
	use std::sync::Arc;
	use tokio::sync::mpsc;

	type Rx = mpsc::UnboundedReceiver<Outbound>;

	fn flat() -> Instance {
		Instance::new(DimensionType::OVERWORLD, FlatGenerator::new(&DimensionType::OVERWORLD, &[FlatLayer::new(STONE, 4)], "minecraft:plains"))
	}

	fn context(view_distance: i32, chunks: ChunkSendConfig) -> (GameContext, InstanceId) {
		let mut ctx = GameContext::new(ServerConfig {
			view_distance,
			chunks,
			..Default::default()
		});
		let instance = ctx.instances.add(flat());
		(ctx, instance)
	}

	fn join(ctx: &mut GameContext, instance: InstanceId, n: u64, compression: Option<u32>) -> (PlayerId, Rx) {
		let (tx, rx) = mpsc::unbounded_channel();
		let profile = GameProfile {
			name: format!("P{n}"),
			uuid: uuid::Uuid::from_u128(n as u128),
			properties: vec![],
		};
		let spawn = PlayerSpawn {
			instance,
			position: Vec3::new(0.5, -60.0, 0.5),
			yaw: 0.0,
			pitch: 0.0,
			game_mode: GameMode::Creative,
			previous_game_mode: None,
			permission_level: 0,
			last_death: None,
		};
		let handle = ConnectionHandle::new(ConnectionId(n), tx).with_compression(compression);
		(join::place_new_player(ctx, handle, profile, spawn).unwrap(), rx)
	}

	fn is_chunk(p: &Packet) -> bool {
		matches!(p, Packet::ChunkDataUpdateLight(_))
	}

	fn chunk_positions(sent: &[Packet]) -> Vec<ChunkPos> {
		sent.iter()
			.filter_map(|p| match p {
				Packet::ChunkDataUpdateLight(c) => Some(ChunkPos::new(c.x, c.z)),
				_ => None,
			})
			.collect()
	}

	/// The frames in the messages, not decoded.
	fn frames(rx: &mut Rx) -> Vec<Frame> {
		std::iter::from_fn(|| rx.try_recv().ok())
			.filter_map(|o| match o {
				Outbound::Frame(f) => Some(f),
				_ => None,
			})
			.collect()
	}

	/// Answer each batch at once, so the client speed does not limit the sends.
	fn answer_all(ctx: &mut GameContext, player: PlayerId, sent: &[Packet]) {
		for _ in sent.iter().filter(|p| matches!(p, Packet::ChunkBatchFinished(_))) {
			ctx.players.get_mut(player).unwrap().chunks.batch_received(64.0);
		}
	}

	#[test]
	fn join_sends_the_spawn_area_then_streams_the_view_nearest_first() {
		let (mut ctx, instance) = context(10, ChunkSendConfig::default());
		let (player, mut rx) = join(&mut ctx, instance, 1, None);

		let sent = packets(&mut rx);
		let first = chunk_positions(&sent);
		assert_eq!(first.len(), 25, "the 5 x 5 spawn area comes at once");
		assert_eq!(first[0], ChunkPos::new(0, 0), "the chunk of the player comes first");
		assert!(first.iter().all(|p| p.x.abs() <= 2 && p.z.abs() <= 2));

		let mut all: HashSet<ChunkPos> = first.into_iter().collect();
		answer_all(&mut ctx, player, &sent);
		let mut last_distance = 0;
		for _ in 0..100 {
			ctx.tick += 1;
			ctx.send_chunks();
			let sent = packets(&mut rx);
			answer_all(&mut ctx, player, &sent);
			for pos in chunk_positions(&sent) {
				let distance = pos.distance_squared(ChunkPos::new(0, 0));
				assert!(distance >= last_distance, "the nearest chunks come first");
				last_distance = distance;
				assert!(all.insert(pos), "each chunk comes once");
			}
		}
		assert_eq!(all.len(), 441);
		assert_eq!(ctx.players.get(player).unwrap().chunks.pending_count(), 0);
	}

	#[test]
	fn players_with_the_same_compression_share_one_frame() {
		let (mut ctx, instance) = context(2, ChunkSendConfig::default());
		let (_, mut a) = join(&mut ctx, instance, 1, Some(256));
		let (_, mut b) = join(&mut ctx, instance, 2, Some(256));
		let (_, mut c) = join(&mut ctx, instance, 3, None);

		let (a, b, c) = (frames(&mut a), frames(&mut b), frames(&mut c));
		assert_eq!(a.len(), 25);
		for (x, y) in a.iter().zip(&b) {
			assert_eq!(x.bytes().as_ptr(), y.bytes().as_ptr(), "the second player gets the same bytes");
		}
		assert!(c.iter().all(|f| f.compression().is_none()), "another compression gets its own frames");
		assert!(c[0].len() > a[0].len(), "the frames without compression are larger");
		assert!(matches!(a[0].decode(), Ok(Packet::ChunkDataUpdateLight(_))));
		assert!(matches!(c[0].decode(), Ok(Packet::ChunkDataUpdateLight(_))));
	}

	#[test]
	fn a_block_change_makes_the_frame_out_of_date() {
		let (mut ctx, instance) = context(0, ChunkSendConfig::default());
		let (_, mut a) = join(&mut ctx, instance, 1, None);
		let old = frames(&mut a).remove(0);

		ctx.instances.get_mut(instance).unwrap().set_block(BlockPos::new(3, -58, 3), GLASS);
		let (_, mut b) = join(&mut ctx, instance, 2, None);
		let same = frames(&mut b).remove(0);
		assert_eq!(same.bytes().as_ptr(), old.bytes().as_ptr(), "before the sync, the change goes to the clients with the sync");

		ctx.sync_blocks();
		let (_, mut c) = join(&mut ctx, instance, 3, None);
		let new = frames(&mut c).remove(0);
		assert_ne!(new.bytes(), old.bytes(), "after the sync, the frame has the change");
		let Ok(Packet::ChunkDataUpdateLight(packet)) = new.decode() else { panic!() };
		let chunk = Chunk::from_packet_data(ChunkPos::new(0, 0), &DimensionType::OVERWORLD, &packet.data).unwrap();
		assert_eq!(chunk.block(3, -58, 3), Some(GLASS));
	}

	#[test]
	fn an_edit_through_load_chunk_makes_the_frame_out_of_date() {
		let (mut ctx, instance) = context(0, ChunkSendConfig::default());
		let (_, mut a) = join(&mut ctx, instance, 1, None);
		let old = frames(&mut a).remove(0);
		// `fill_section` records no change, so the sync pass sends nothing.
		ctx.instances.get_mut(instance).unwrap().load_chunk(ChunkPos::new(0, 0)).fill_section(10, GLASS);
		let (_, mut b) = join(&mut ctx, instance, 2, None);
		assert_ne!(frames(&mut b).remove(0).bytes(), old.bytes());
	}

	#[test]
	fn the_byte_budget_limits_the_chunks_of_all_players() {
		let config = ChunkSendConfig {
			spawn_radius: 0,
			bytes_per_tick: 1,
			..Default::default()
		};
		let (mut ctx, instance) = context(2, config);
		let (p1, mut rx1) = join(&mut ctx, instance, 1, None);
		let (p2, mut rx2) = join(&mut ctx, instance, 2, None);
		for (player, rx) in [(p1, &mut rx1), (p2, &mut rx2)] {
			let sent = packets(rx);
			assert_eq!(count(&sent, is_chunk), 1);
			answer_all(&mut ctx, player, &sent);
		}

		let mut got = [0, 0];
		for _ in 0..10 {
			ctx.tick += 1;
			ctx.send_chunks();
			let sent = [packets(&mut rx1), packets(&mut rx2)];
			let chunks: Vec<usize> = sent.iter().map(|s| count(s, is_chunk)).collect();
			assert_eq!(chunks.iter().sum::<usize>(), 1, "one chunk for the whole server in each tick");
			got[0] += chunks[0];
			got[1] += chunks[1];
			answer_all(&mut ctx, p1, &sent[0]);
			answer_all(&mut ctx, p2, &sent[1]);
		}
		assert_eq!(got, [5, 5], "the players take turns");
	}

	#[test]
	fn the_prepare_budget_spreads_the_work_over_ticks() {
		let config = ChunkSendConfig {
			spawn_radius: 0,
			prepare_per_tick: 4,
			..Default::default()
		};
		let (mut ctx, instance) = context(3, config);
		let (player, mut rx) = join(&mut ctx, instance, 1, None);
		answer_all(&mut ctx, player, &packets(&mut rx));
		let loaded = ctx.instances.get(instance).unwrap().loaded_chunk_count();

		ctx.tick += 1;
		ctx.send_chunks();
		let after = ctx.instances.get(instance).unwrap().loaded_chunk_count();
		assert!(after - loaded <= 4, "at most 4 chunks are made in one tick, not {}", after - loaded);

		let mut total = 1;
		for _ in 0..200 {
			ctx.tick += 1;
			ctx.send_chunks();
			let sent = packets(&mut rx);
			total += count(&sent, is_chunk);
			answer_all(&mut ctx, player, &sent);
		}
		assert_eq!(total, 49, "all chunks of the view come in the end");
	}

	#[test]
	fn an_encode_that_is_out_of_date_runs_again_on_the_game_thread() {
		let (mut ctx, instance) = context(0, ChunkSendConfig::default());
		let pos = ChunkPos::new(5, 5);
		let instance = ctx.instances.get_mut(instance).unwrap();
		instance.chunk_packet(pos);
		let revision = instance.chunk_revision(pos).unwrap();
		instance.set_block(BlockPos::new(80, -58, 80), GLASS);
		instance.take_block_changes();
		instance.frames.start_encode(pos);
		instance.finish_encode(pos, revision, Vec::new());
		assert!(!instance.frames.is_encoding(pos));
		assert!(instance.frames.take_inline(pos), "the next encode runs on the game thread");
		assert_eq!(instance.frames.cached_count(), 0);
	}

	/// Loading, generation and encoding run on workers and send results back to the game loop.
	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn workers_load_generate_and_encode_chunks() {
		let loader = Arc::new(MemoryChunkLoader::new());
		let mut saved = Chunk::new(ChunkPos::new(3, 0), &DimensionType::OVERWORLD);
		saved.set_block(1, -64, 1, GLASS);
		loader.save(&saved).unwrap();

		let config = ChunkSendConfig {
			spawn_radius: 0,
			workers: 2,
			encode_workers: 1,
			..Default::default()
		};
		let mut ctx = GameContext::new(ServerConfig {
			view_distance: 4,
			chunks: config,
			..Default::default()
		});
		let instance = ctx.instances.add(flat().with_shared_loader(loader.clone()));
		let (player, mut rx) = join(&mut ctx, instance, 1, Some(256));
		assert!(chunk_positions(&packets(&mut rx)).is_empty(), "join leaves missing chunks to the workers");

		let mut all = HashSet::new();
		let mut glass = false;
		for _ in 0..2000 {
			ctx.tick += 1;
			ctx.run_scheduler();
			let (loads, encodes) = ctx.chunk_workers.running();
			assert!(loads <= 2 && encodes <= 1, "the workers are limited");
			ctx.send_chunks();
			let sent = packets(&mut rx);
			answer_all(&mut ctx, player, &sent);
			for p in &sent {
				if let Packet::ChunkDataUpdateLight(c) = p {
					all.insert(ChunkPos::new(c.x, c.z));
					if (c.x, c.z) == (3, 0) {
						let chunk = Chunk::from_packet_data(ChunkPos::new(3, 0), &DimensionType::OVERWORLD, &c.data).unwrap();
						glass = chunk.block(1, -64, 1) == Some(GLASS);
					}
				}
			}
			if all.len() == 81 {
				break;
			}
			tokio::time::sleep(std::time::Duration::from_millis(1)).await;
		}
		assert_eq!(all.len(), 81, "all chunks of the view come");
		assert!(glass, "the chunk from the loader has its saved block");
		let instance = ctx.instances.get(instance).unwrap();
		let work = instance.chunk_performance();
		assert_eq!(work.loaded, 1);
		assert_eq!(work.generated, instance.loaded_chunk_count() as u64 - 1);
	}

	#[test]
	fn a_worker_result_cannot_replace_a_chunk_loaded_and_saved_during_generation() {
		let pos = ChunkPos::default();
		let mut instance = flat().with_loader(MemoryChunkLoader::new()).with_save_policy(SavePolicy::OnUnload);
		let stale = instance.worker_load(pos).unwrap().load(pos);
		instance.load_chunk(pos).set_block(1, -64, 1, GLASS);
		assert!(instance.take_save_batch().is_some());
		instance.unload_chunk(pos);

		instance.finish_load(pos, Some(stale));
		assert!(!instance.is_chunk_loaded(pos));
		assert_eq!(instance.load_chunk(pos).block(1, -64, 1), Some(GLASS));
		let work = instance.chunk_performance();
		assert_eq!(work.generated, 1, "the discarded worker result does not count");
		assert_eq!(work.loaded, 1, "loading from a pending save counts as a load");
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn pregen_saves_the_same_chunks_as_streaming_and_keeps_existing_chunks() {
		struct Seeded {
			seed: i32,
			game_thread: std::thread::ThreadId,
		}
		impl ChunkGenerator for Seeded {
			fn generate(&self, pos: ChunkPos, chunk: &mut Chunk) {
				assert_ne!(std::thread::current().id(), self.game_thread);
				let y = -64 + (self.seed + 3 * pos.x + pos.z).rem_euclid(16);
				chunk.set_block(1, y, 1, STONE);
			}
			fn surface_y(&self, _: i32, _: i32) -> i32 {
				0
			}
		}

		let loader = Arc::new(MemoryChunkLoader::new());
		let dimension = DimensionType::OVERWORLD;
		let center = ChunkPos::default();
		let mut saved = Chunk::new(center, &dimension);
		saved.set_block(1, -64, 1, GLASS);
		loader.save(&saved).unwrap();
		let new_instance = || {
			Instance::new(
				dimension,
				Seeded {
					seed: 17,
					game_thread: std::thread::current().id(),
				},
			)
		};
		let config = |workers| ServerConfig {
			view_distance: 1,
			chunks: ChunkSendConfig {
				workers,
				..Default::default()
			},
			..Default::default()
		};

		let mut pregen = GameContext::new(config(4));
		pregen.instances.add(new_instance().with_shared_loader(loader.clone()).with_save_policy(SavePolicy::OnUnload));
		pregen.execute_command(crate::CommandSender::Console, "pregen 1");
		assert!(pregen.pregen.is_some());
		for _ in 0..500 {
			pregen.run_scheduler();
			pregen.send_chunks();
			pregen.unload_unused_chunks();
			if pregen.pregen.is_none() {
				break;
			}
			tokio::time::sleep(std::time::Duration::from_millis(1)).await;
		}
		assert!(pregen.pregen.is_none());
		assert_eq!(loader.len(), 9);
		assert_eq!(loader.save_count(), 9, "the preexisting chunk was never written again");
		assert_eq!(loader.block(center, 1, -64, 1), Some(GLASS));

		let mut streaming = GameContext::new(config(1));
		let id = streaming.instances.add(new_instance());
		let (player, mut rx) = join(&mut streaming, id, 1, None);
		let mut delivered = HashSet::new();
		for _ in 0..500 {
			streaming.run_scheduler();
			streaming.send_chunks();
			let sent = packets(&mut rx);
			answer_all(&mut streaming, player, &sent);
			delivered.extend(chunk_positions(&sent));
			if delivered.len() == 9 {
				break;
			}
			tokio::time::sleep(std::time::Duration::from_millis(1)).await;
		}
		assert_eq!(delivered.len(), 9);
		let instance = streaming.instances.get(id).unwrap();
		for pos in delivered.into_iter().filter(|&pos| pos != center) {
			let chunk = instance.chunk(pos).unwrap();
			for y in -64..-48 {
				assert_eq!(loader.block(pos, 1, y, 1), chunk.block(1, y, 1), "chunk {pos:?} at y {y}");
			}
		}
	}
}
