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
use crate::http::{HttpServer, Response};
use crate::network::connection::SharedState;
use log::info;
use std::fmt::Write as _;
use std::sync::Arc;
use tokio::net::TcpListener;

/// The most scrapes at the same time.
const MAX_CONNECTIONS: usize = 8;

/// Bind and start the endpoint if the config turns it on. Dropping the result stops it.
///
/// # Errors
/// If the socket cannot bind.
pub(crate) async fn start(shared: &Arc<SharedState>) -> anyhow::Result<Option<HttpServer>> {
	let config = &shared.config.metrics;
	if !config.enabled {
		return Ok(None);
	}
	let listener = TcpListener::bind(&config.bind_address).await?;
	info!("Prometheus metrics on http://{}/metrics", config.bind_address);
	shared.stats.want_game_stats();
	let shared = shared.clone();
	let handler = Arc::new(move |method: &str, path: &str| match (method, path) {
		("GET", "/metrics") => Response::new("200 OK", "text/plain; version=0.0.4; charset=utf-8", render(&shared.stats, shared.config.tps)),
		("GET", _) => Response::text("404 Not Found", "Use /metrics\n"),
		_ => Response::text("405 Method Not Allowed", "Use GET\n"),
	});
	Ok(Some(crate::http::serve(listener, "Metrics endpoint", MAX_CONNECTIONS, handler)))
}

/// The metrics in the Prometheus text format.
fn render(stats: &ServerStats, target_tps: u32) -> String {
	let game = stats.game();
	let mut out = String::with_capacity(2048);
	let mut metric = |name: &str, kind: &str, help: &str, value: f64| {
		// Writing to a String cannot fail.
		let _ = write!(out, "# HELP {name} {help}\n# TYPE {name} {kind}\n{name} {value}\n");
	};
	metric("scaffolding_tick_duration_seconds", "gauge", "The work time of the last tick.", game.last_tick_time.as_secs_f64());
	metric(
		"scaffolding_tick_duration_mean_seconds",
		"gauge",
		"The mean work time of the last 100 ticks.",
		game.mean_tick_time.as_secs_f64(),
	);
	metric(
		"scaffolding_tick_duration_max_seconds",
		"gauge",
		"The longest work time of the last 100 ticks.",
		game.max_tick_time.as_secs_f64(),
	);
	metric("scaffolding_tps", "gauge", "The ticks per second over the last 100 ticks.", game.tps.min(target_tps as f64));
	metric("scaffolding_target_tps", "gauge", "The ticks per second in the config.", target_tps as f64);
	metric("scaffolding_ticks_total", "counter", "The ticks since the start.", game.tick as f64);
	metric(
		"scaffolding_slow_ticks_total",
		"counter",
		"The ticks that took longer than the slow tick limit.",
		game.slow_ticks as f64,
	);
	metric("scaffolding_players", "gauge", "The players online.", game.players as f64);
	metric("scaffolding_entities", "gauge", "The entities that are not players.", game.entities as f64);
	metric("scaffolding_instances", "gauge", "The instances.", game.instances as f64);
	metric("scaffolding_loaded_chunks", "gauge", "The loaded chunks of all instances.", game.loaded_chunks as f64);
	metric("scaffolding_packets_received_total", "counter", "The PLAY packets from clients.", stats.packets_received() as f64);
	metric("scaffolding_packets_sent_total", "counter", "The PLAY packets to clients.", stats.packets_sent() as f64);
	metric(
		"scaffolding_bytes_sent_total",
		"counter",
		"The bytes of PLAY packets to clients, after compression.",
		stats.bytes_sent() as f64,
	);
	metric(
		"scaffolding_socket_writes_total",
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
			"scaffolding_ticks_total 42",
			"scaffolding_tps 19.5",
			"scaffolding_players 7",
			"scaffolding_loaded_chunks 300",
			"scaffolding_packets_received_total 1",
			"scaffolding_packets_sent_total 3",
			"scaffolding_bytes_sent_total 100",
		] {
			assert!(text.lines().any(|l| l == line), "{line} is missing:\n{text}");
		}
		assert_eq!(text.matches("# TYPE scaffolding_tps ").count(), 1);
	}

	#[tokio::test]
	async fn endpoint_answers_scrapes() {
		let mut config = ServerConfig::default();
		config.metrics.enabled = true;
		let addr = crate::http::tests::free_addr().await;
		config.metrics.bind_address = addr.to_string();
		let shared = Arc::new(SharedState::new(config));
		let _server = start(&shared).await.unwrap().expect("the endpoint is on");
		assert!(shared.stats.wants_game_stats());

		let get = |path: &'static str| crate::http::tests::get(addr, path);
		let ok = get("/metrics").await;
		assert!(ok.starts_with("HTTP/1.1 200 OK"), "{ok}");
		assert!(ok.contains("scaffolding_players 0"));
		assert!(get("/other").await.starts_with("HTTP/1.1 404"));
	}
}
