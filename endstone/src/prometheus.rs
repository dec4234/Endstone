//! A Prometheus metrics endpoint: `GET /metrics` gives the tick time, the TPS, the players, the
//! entities, the loaded chunks and the packets in and out, in the Prometheus text format. This
//! module needs the `prometheus` feature of the crate, and it is off in the config by default:
//!
//! ```toml
//! [metrics]
//! enabled = true
//! bind_address = "127.0.0.1:9225"
//! ```
//!
//! The endpoint has no authentication, so the default address is localhost only. It reads the
//! numbers that the game loop copies at the end of each tick, so a scrape never waits for the game
//! loop.

use crate::game::metrics::ServerStats;
use crate::network::connection::SharedState;
use log::{debug, info};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

/// The longest request that the endpoint reads.
const MAX_REQUEST: usize = 8 * 1024;
/// The time for a client to send its request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// The most scrapes at the same time.
const MAX_CONNECTIONS: usize = 8;

/// The task of the endpoint. Dropping this value stops it.
pub(crate) struct MetricsServer {
	task: JoinHandle<()>,
}

impl Drop for MetricsServer {
	fn drop(&mut self) {
		self.task.abort();
	}
}

/// Bind and start the endpoint if the config turns it on.
///
/// # Errors
/// If the socket cannot bind.
pub(crate) async fn start(shared: &Arc<SharedState>) -> anyhow::Result<Option<MetricsServer>> {
	let config = &shared.config.metrics;
	if !config.enabled {
		return Ok(None);
	}
	let listener = TcpListener::bind(&config.bind_address).await?;
	info!("Prometheus metrics on http://{}/metrics", config.bind_address);
	shared.stats.want_game_stats();
	let shared = shared.clone();
	let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
	let task = tokio::spawn(async move {
		loop {
			let (stream, addr) = match listener.accept().await {
				Ok(accepted) => accepted,
				Err(e) => {
					debug!("Metrics endpoint: accept failed: {e}");
					continue;
				}
			};
			// Too many scrapes at the same time: close the new connection.
			let Ok(permit) = permits.clone().try_acquire_owned() else { continue };
			let shared = shared.clone();
			tokio::spawn(async move {
				if let Err(e) = serve(stream, &shared).await {
					debug!("Metrics endpoint: request from {addr} failed: {e}");
				}
				drop(permit);
			});
		}
	});
	Ok(Some(MetricsServer {
		task,
	}))
}

/// Read one request and send one response, then close.
async fn serve(mut stream: TcpStream, shared: &SharedState) -> std::io::Result<()> {
	let mut request = Vec::with_capacity(512);
	let read = async {
		let mut buf = [0u8; 1024];
		while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < MAX_REQUEST {
			let n = stream.read(&mut buf).await?;
			if n == 0 {
				break;
			}
			request.extend_from_slice(&buf[..n]);
		}
		Ok::<_, std::io::Error>(())
	};
	tokio::time::timeout(REQUEST_TIMEOUT, read).await.map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;

	let line = request.split(|&b| b == b'\r' || b == b'\n').next().unwrap_or_default();
	let mut parts = line.split(|&b| b == b' ');
	let (method, path) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
	let path = path.split(|&b| b == b'?').next().unwrap_or_default();
	let (status, content_type, body) = match (method, path) {
		(b"GET", b"/metrics") => ("200 OK", "text/plain; version=0.0.4; charset=utf-8", render(&shared.stats, shared.config.tps)),
		(b"GET", _) => ("404 Not Found", "text/plain; charset=utf-8", "Use /metrics\n".to_string()),
		_ => ("405 Method Not Allowed", "text/plain; charset=utf-8", "Use GET\n".to_string()),
	};
	let head = format!("HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
	stream.write_all(head.as_bytes()).await?;
	stream.write_all(body.as_bytes()).await?;
	stream.shutdown().await
}

/// The metrics in the Prometheus text format.
fn render(stats: &ServerStats, target_tps: u32) -> String {
	let game = stats.game();
	let mut out = String::with_capacity(2048);
	let mut metric = |name: &str, kind: &str, help: &str, value: f64| {
		// Writing to a String cannot fail.
		let _ = write!(out, "# HELP {name} {help}\n# TYPE {name} {kind}\n{name} {value}\n");
	};
	metric("endstone_tick_duration_seconds", "gauge", "The work time of the last tick.", game.last_tick_time.as_secs_f64());
	metric(
		"endstone_tick_duration_mean_seconds",
		"gauge",
		"The mean work time of the last 100 ticks.",
		game.mean_tick_time.as_secs_f64(),
	);
	metric(
		"endstone_tick_duration_max_seconds",
		"gauge",
		"The longest work time of the last 100 ticks.",
		game.max_tick_time.as_secs_f64(),
	);
	metric("endstone_tps", "gauge", "The ticks per second over the last 100 ticks.", game.tps.min(target_tps as f64));
	metric("endstone_target_tps", "gauge", "The ticks per second in the config.", target_tps as f64);
	metric("endstone_ticks_total", "counter", "The ticks since the start.", game.tick as f64);
	metric("endstone_slow_ticks_total", "counter", "The ticks that took longer than the slow tick limit.", game.slow_ticks as f64);
	metric("endstone_players", "gauge", "The players online.", game.players as f64);
	metric("endstone_entities", "gauge", "The entities that are not players.", game.entities as f64);
	metric("endstone_instances", "gauge", "The instances.", game.instances as f64);
	metric("endstone_loaded_chunks", "gauge", "The loaded chunks of all instances.", game.loaded_chunks as f64);
	metric("endstone_packets_received_total", "counter", "The PLAY packets from clients.", stats.packets_received() as f64);
	metric("endstone_packets_sent_total", "counter", "The PLAY packets to clients.", stats.packets_sent() as f64);
	metric(
		"endstone_bytes_sent_total",
		"counter",
		"The bytes of PLAY packets to clients, after compression.",
		stats.bytes_sent() as f64,
	);
	metric(
		"endstone_socket_writes_total",
		"counter",
		"The socket writes of PLAY packets. With batching, one write has many packets.",
		stats.writes() as f64,
	);
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;
	use crate::game::metrics::GameStats;

	#[test]
	fn render_has_each_metric_once() {
		let stats = ServerStats::default();
		stats.count_received();
		stats.count_write(3, 100);
		stats.set_game(GameStats {
			tick: 42,
			tps: 19.5,
			players: 7,
			loaded_chunks: 300,
			..Default::default()
		});
		let text = render(&stats, 20);
		for line in [
			"endstone_ticks_total 42",
			"endstone_tps 19.5",
			"endstone_players 7",
			"endstone_loaded_chunks 300",
			"endstone_packets_received_total 1",
			"endstone_packets_sent_total 3",
			"endstone_bytes_sent_total 100",
		] {
			assert!(text.lines().any(|l| l == line), "{line} is missing:\n{text}");
		}
		assert_eq!(text.matches("# TYPE endstone_tps ").count(), 1);
	}

	#[tokio::test]
	async fn endpoint_answers_scrapes() {
		let mut config = ServerConfig::default();
		config.metrics.enabled = true;
		// Find a free port.
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let addr = listener.local_addr().unwrap();
		drop(listener);
		config.metrics.bind_address = addr.to_string();
		let shared = Arc::new(SharedState::new(config));
		let _server = start(&shared).await.unwrap().expect("the endpoint is on");
		assert!(shared.stats.wants_game_stats());

		let get = |path: &'static str| async move {
			let mut stream = TcpStream::connect(addr).await.unwrap();
			stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
			let mut response = String::new();
			stream.read_to_string(&mut response).await.unwrap();
			response
		};
		let ok = get("/metrics").await;
		assert!(ok.starts_with("HTTP/1.1 200 OK"), "{ok}");
		assert!(ok.contains("endstone_players 0"));
		assert!(get("/other").await.starts_with("HTTP/1.1 404"));
	}
}
