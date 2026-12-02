//! The chunk sends of each tick.
//!
//! The step has three parts:
//!
//! 1. Each player asks for the nearest chunks that wait (a window of `ChunkTracker::prefetch`
//!    chunks). The chunks of all players go into one queue, nearest to their player first, and
//!    each chunk is in the queue only once.
//! 2. The queue is prepared in the budget of the tick (`ChunkSendConfig::prepare_per_tick`): the
//!    loader reads missing chunks on worker threads, the generator makes chunks, the chunks are
//!    lit and the chunk packets are made. Worker threads encode the packets (serialize and
//!    compress), and the instance keeps the frames, so all players get the same bytes.
//! 3. Each player gets the ready chunks, nearest first, at the speed of its client, while the
//!    bytes of the tick are in `ChunkSendConfig::bytes_per_tick`.
//!
//! The workers are tokio blocking threads, at most `ChunkSendConfig::workers` reads and as many
//! encodes at the same time. With no tokio runtime (tests), all work runs on the game thread.

use crate::game::GameContext;
use crate::instance::chunk::ChunkPos;
use crate::instance::stream::encode_all;
use crate::instance::{ChunkView, InstanceId};
use crate::player::PlayerId;
use std::collections::HashMap;

/// The jobs that run on worker threads now.
#[derive(Debug, Default)]
pub(crate) struct ChunkWork {
	reads: usize,
	encodes: usize,
}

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
		let workers = config.workers;
		let can_spawn = workers > 0 && tokio::runtime::Handle::try_current().is_ok();

		for ((instance_id, pos), request) in queue {
			if budget == 0 {
				break;
			}
			let Some(instance) = self.instances.get_mut(instance_id) else { continue };
			if instance.frames.is_encoding(pos) {
				continue;
			}

			// Load the chunks that the packet needs. The loader reads on a worker thread, the
			// generator runs here.
			let mut waiting = false;
			for needed in instance.missing_packet_chunks(pos) {
				if instance.frames.is_reading(needed) {
					waiting = true;
					continue;
				}
				if can_spawn && let Some(job) = instance.read_job(needed) {
					waiting = true;
					if self.chunk_work.reads < workers {
						instance.start_read(needed, job.save_number);
						self.chunk_work.reads += 1;
						let work = tokio::task::spawn_blocking(move || job.loader.load(needed, &job.dimension));
						let save_number = job.save_number;
						self.scheduler
							.spawn_async_then(async move { work.await.unwrap_or_else(|e| Err(anyhow::anyhow!("the read thread failed: {e}"))) }, move |ctx, result| {
								ctx.chunk_work.reads -= 1;
								if let Some(instance) = ctx.instances.get_mut(instance_id) {
									instance.finish_read(needed, save_number, result);
								}
							});
					}
					continue;
				}
				if budget == 0 {
					waiting = true;
					continue;
				}
				instance.ensure_loaded(needed);
				budget -= 1;
			}
			if waiting || budget == 0 {
				continue;
			}

			// The encode of the packet waits for a worker, unless it must run here.
			let inline = !can_spawn || instance.frames.take_inline(pos);
			if !inline && self.chunk_work.encodes >= workers {
				continue;
			}
			let Some((packet, revision, lit)) = instance.build_chunk_packet(pos) else { continue };
			budget = budget.saturating_sub(1 + lit);
			if inline {
				instance.encode_inline(pos, &packet, revision, &request.formats);
				continue;
			}
			instance.frames.start_encode(pos);
			self.chunk_work.encodes += 1;
			let formats = request.formats;
			let work = tokio::task::spawn_blocking(move || encode_all(&packet, pos, &formats));
			self.scheduler.spawn_async_then(async move { work.await.unwrap_or_default() }, move |ctx, frames| {
				ctx.chunk_work.encodes -= 1;
				if let Some(instance) = ctx.instances.get_mut(instance_id) {
					instance.finish_encode(pos, revision, frames);
				}
			});
		}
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
	use crate::instance::generator::{FlatGenerator, FlatLayer};
	use crate::instance::loader::{ChunkLoader, MemoryChunkLoader};
	use crate::instance::{Instance, InstanceId};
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

	/// The loader reads and the encodes run on worker threads, and the results come back to the
	/// game loop.
	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn workers_read_and_encode_the_chunks() {
		let loader = Arc::new(MemoryChunkLoader::new());
		let mut saved = Chunk::new(ChunkPos::new(3, 0), &DimensionType::OVERWORLD);
		saved.set_block(1, -64, 1, GLASS);
		loader.save(&saved).unwrap();

		let config = ChunkSendConfig {
			spawn_radius: 0,
			workers: 2,
			..Default::default()
		};
		let mut ctx = GameContext::new(ServerConfig {
			view_distance: 4,
			chunks: config,
			..Default::default()
		});
		let instance = ctx.instances.add(flat().with_shared_loader(loader.clone()));
		let (player, mut rx) = join(&mut ctx, instance, 1, Some(256));
		answer_all(&mut ctx, player, &packets(&mut rx));

		let mut all = HashSet::from([ChunkPos::new(0, 0)]);
		let mut glass = false;
		for _ in 0..2000 {
			ctx.tick += 1;
			ctx.run_scheduler();
			assert!(ctx.chunk_work.reads <= 2 && ctx.chunk_work.encodes <= 2, "the workers are limited");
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
	}
}
