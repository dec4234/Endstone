//! The scale benchmark server (milestone 22). It has flat instances (10 by default), and it puts
//! each new player in the next instance, in creative mode. A broken block comes back after two
//! seconds, so the bots can break blocks for the whole test. Every 10 seconds it logs the TPS,
//! the tick time, the players, the entities, the loaded chunks, the packets, the memory and the
//! CPU use of the process (100% is one core). Every
//! 60 seconds it logs the `/timings` report and resets the timings.
//!
//! It does not read `scaffolding.toml`, so each run uses the same settings: view distance 8, 1,000
//! players, 1,024 connections from one IP address, and the timings web server on
//! `http://127.0.0.1:9225/` (the timings API at `/api`).
//!
//! Run the server, then the bots in a second terminal:
//!
//! ```sh
//! cargo run --release -p scaffolding-testbeds --bin scale -- --instances 10
//! cargo run --release -p scaffolding-testbeds --bin bot_swarm -- --bots 300 --duration 120
//! ```
//!
//! Options: `--instances <n>`, `--view-distance <n>`, `--port <n>`, `--compression-level <0-9>`,
//! `--no-batching`, `--workers <n>` and `--encode-workers <n>` (`[chunks]` of the config).

use log::{info, warn};
use scaffolding::event::{BlockBreak, PlayerPreJoin};
use scaffolding::instance::dimension::DimensionType;
use scaffolding::instance::generator::{FlatGenerator, FlatLayer};
use scaffolding::player::gamemode::GameMode;
use scaffolding::sandstone::protocol::game::world::block_states::{BEDROCK, DIRT, GRASS_BLOCK};
use scaffolding::{GameContext, Instance, InstanceId, Plugin, Server, ServerConfig, Vec3};
use scaffolding_example_tools::ExampleTools;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The ticks before a broken block comes back.
const RESTORE_TICKS: u64 = 40;
const STATS_TICKS: u64 = 200;
const TIMINGS_TICKS: u64 = 1200;

struct Scale {
	instances: usize,
	process: Arc<ProcessStats>,
}

/// The memory and the CPU use of the process, from the process thread.
#[derive(Default)]
struct ProcessStats {
	/// The resident memory in bytes.
	memory: AtomicU64,
	/// The CPU use in hundredths of a percent of one core.
	cpu: AtomicU64,
}

impl Plugin for Scale {
	fn name(&self) -> &str {
		"scale"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		let layers = [FlatLayer::new(BEDROCK, 1), FlatLayer::new(DIRT, 2), FlatLayer::new(GRASS_BLOCK, 1)];
		let dimension = DimensionType::OVERWORLD;
		let worlds: Vec<InstanceId> = (0..self.instances.max(1))
			.map(|_| ctx.instances.add(Instance::new(dimension, FlatGenerator::new(&dimension, &layers, "minecraft:plains"))))
			.collect();
		info!("Made {} flat instances", worlds.len());

		let mut next = 0usize;
		ctx.events.on(move |_, e: &mut PlayerPreJoin| {
			e.set_instance(worlds[next % worlds.len()]);
			next += 1;
			e.position = Some(Vec3::new(0.5, -60.0, 0.5));
			e.game_mode = GameMode::Creative;
		});

		ctx.events.on(|ctx, e: &mut BlockBreak| {
			let (instance, pos, block) = (e.instance, e.position, e.block);
			ctx.scheduler.run_later(RESTORE_TICKS, move |ctx| {
				if let Some(instance) = ctx.instances.get_mut(instance) {
					instance.set_block(pos, block);
				}
			});
		});

		let process = self.process.clone();
		let mut last = (Instant::now(), 0u64);
		ctx.scheduler.run_every(STATS_TICKS, move |ctx, _| {
			let m = ctx.metrics();
			let ms = |d: Duration| d.as_secs_f64() * 1000.0;
			let (at, packets) = last;
			let in_per_second = (m.packets_received() - packets) as f64 / at.elapsed().as_secs_f64().max(0.001);
			last = (Instant::now(), m.packets_received());
			let chunks: usize = ctx.instances.iter().map(|(_, i)| i.loaded_chunk_count()).sum();
			info!(
				"Scale: {} players, TPS {}, tick mean {:.2} ms, max {:.2} ms, slow ticks {}, {:.0} packets in/s, {} entities, {} chunks, memory {:.0} MiB, CPU {:.0}%",
				ctx.players.len(),
				m.tps().map_or("-".to_string(), |t| format!("{:.2}", t.min(ctx.config.tps as f64))),
				ms(m.mean_tick_time()),
				ms(m.max_tick_time()),
				m.slow_ticks(),
				in_per_second,
				ctx.entities.len(),
				chunks,
				process.memory.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0),
				process.cpu.load(Ordering::Relaxed) as f64 / 100.0
			);
		});

		ctx.scheduler.run_every(TIMINGS_TICKS, |ctx, _| {
			for line in ctx.timings().summary(&ctx.events, ctx.tick_budget()) {
				info!("{line}");
			}
			ctx.timings_mut().reset();
		});
	}
}

/// Read the memory and the CPU use of this process every 5 seconds on a thread, so the game loop
/// does not wait for it.
fn spawn_process_thread(stats: Arc<ProcessStats>) {
	use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
	let Ok(pid) = sysinfo::get_current_pid() else {
		warn!("Cannot get the process ID, so the memory and the CPU use are not logged");
		return;
	};
	let result = std::thread::Builder::new().name("process stats".into()).spawn(move || {
		let mut system = match System::new() {
			Ok(system) => system,
			Err(e) => {
				warn!("Cannot read the system information, so the memory and the CPU use are not logged: {e}");
				return;
			}
		};
		loop {
			system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_memory().with_cpu());
			if let Some(process) = system.process(pid) {
				stats.memory.store(process.memory(), Ordering::Relaxed);
				stats.cpu.store((process.cpu_usage() * 100.0) as u64, Ordering::Relaxed);
			}
			std::thread::sleep(Duration::from_secs(5));
		}
	});
	if let Err(e) = result {
		warn!("Cannot start the process stats thread: {e}");
	}
}

fn arg<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
	let at = args.iter().position(|a| a == name)?;
	args.get(at + 1)?.parse().ok()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	let args: Vec<String> = std::env::args().collect();
	let mut config = ServerConfig::default();
	config.bind_address = format!("0.0.0.0:{}", arg::<u16>(&args, "--port").unwrap_or(25565));
	config.view_distance = arg(&args, "--view-distance").unwrap_or(8);
	config.simulation_distance = config.view_distance;
	config.max_players = 1000;
	config.default_gamemode = GameMode::Creative;
	config.limits.max_connections_per_ip = std::num::NonZeroUsize::new(1024).expect("1024 is not zero");
	config.timings.port = "9225".to_string();
	config.timings.bind_host = "127.0.0.1".to_string();
	config.network.compression_level = arg(&args, "--compression-level").unwrap_or(config.network.compression_level);
	config.network.batch_packets = !args.iter().any(|a| a == "--no-batching");
	config.chunks.workers = arg(&args, "--workers").unwrap_or(config.chunks.workers);
	config.chunks.encode_workers = arg(&args, "--encode-workers").unwrap_or(config.chunks.encode_workers);
	simple_logger::SimpleLogger::new().with_level(config.log_level()).init()?;
	info!(
		"Scale settings: view distance {}, compression level {}, batching {}, chunk workers {}, encode workers {}",
		config.view_distance, config.network.compression_level, config.network.batch_packets, config.chunks.workers, config.chunks.encode_workers
	);

	let process = Arc::new(ProcessStats::default());
	spawn_process_thread(process.clone());
	let scale = Scale {
		instances: arg(&args, "--instances").unwrap_or(10),
		process,
	};
	Server::builder(config).plugin(scale).plugin(ExampleTools::new()).build().run().await
}
