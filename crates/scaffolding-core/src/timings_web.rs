//! The timings web server, on `[timings] port`. It is off when the port is empty (the default):
//!
//! ```toml
//! [timings]
//! port = "8090"
//! bind_host = "127.0.0.1"
//! public_host = "play.example.com"
//! ```
//!
//! It serves:
//!
//! - `GET /`: the list of the HTML reports in `[timings] folder`, newest first.
//! - `GET /<file name>`: one report. The server serves only the report files, never other files.
//! - The HTTP API, for tools and AI agents that watch the performance of a server:
//!   - `GET /api`: this list as text.
//!   - `GET /api/summary`: the short timings report as text (the same as `/timings`).
//!   - `GET /api/report`: all the data of a report as JSON, at this moment. No file is written.
//!   - `POST /api/report`: write an HTML report. The answer is JSON: `{"path": ..., "url": ...}`.
//!   - `POST /api/reset`, `POST /api/on`, `POST /api/off`: reset, start or stop the timings.
//!
//! The server has no authentication. The POST requests are accepted only from the same computer
//! (a loopback address). For example:
//!
//! ```text
//! curl -X POST http://127.0.0.1:8090/api/reset
//! # ... run the scenario to measure ...
//! curl http://127.0.0.1:8090/api/summary
//! curl -X POST http://127.0.0.1:8090/api/report
//! ```

use crate::game::GameContext;
use crate::game::timings::report::{TimingsReport, free_name, is_report_name, list_reports};
use crate::http::{HttpServer, Request, Response};
use crate::network::connection::SharedState;
use crate::network::{GameCall, Inbound};
use log::info;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedSender;

/// The most requests at the same time.
const MAX_CONNECTIONS: usize = 16;
/// The longest wait for the game loop.
const GAME_TIMEOUT: Duration = Duration::from_secs(10);
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";
const API_HELP: &str = "Scaffolding timings API
GET  /api/summary  The short timings report as text
GET  /api/report   All the data of a report as JSON, at this moment
POST /api/report   Write an HTML report; the answer is JSON with its path and URL
POST /api/reset    Reset the timings
POST /api/on       Start the timings (they are reset)
POST /api/off      Stop the timings
POST requests are accepted only from this computer.
";

/// The state that the requests use.
struct Web {
	game_tx: UnboundedSender<Inbound>,
	folder: PathBuf,
}

/// Bind and start the web server if the config has a port. Dropping the result stops it.
///
/// # Errors
/// If the port is not valid or the socket cannot bind.
pub(crate) async fn start(shared: &Arc<SharedState>, game_tx: &UnboundedSender<Inbound>) -> anyhow::Result<Option<HttpServer>> {
	let config = &shared.config.timings;
	let Some(port) = config.web_port()? else { return Ok(None) };
	let host = match config.bind_host.trim() {
		"" => "0.0.0.0",
		host => host.trim_start_matches('[').trim_end_matches(']'),
	};
	let listener = TcpListener::bind((host, port)).await?;
	let local = listener.local_addr()?;
	info!("Timings web server on http://{local}/ (reports in {}, API at /api)", config.folder);
	let web = Web {
		game_tx: game_tx.clone(),
		folder: PathBuf::from(&config.folder),
	};
	let handler = Arc::new(move |request: &Request| web.respond(request));
	Ok(Some(crate::http::serve(listener, "Timings web server", MAX_CONNECTIONS, handler)))
}

impl Web {
	fn respond(&self, request: &Request) -> Response {
		let path = request.path.trim_start_matches('/');
		match request.method.as_str() {
			"GET" => self.get(path),
			"POST" if !request.peer.ip().is_loopback() => Response::text("403 Forbidden", "POST requests are accepted only from this computer\n"),
			"POST" => self.post(path),
			_ => Response::text("405 Method Not Allowed", "Use GET or POST\n"),
		}
	}

	fn get(&self, path: &str) -> Response {
		match path {
			"" | "index.html" => Response::new("200 OK", HTML, index(&self.folder)),
			"api" | "api/" => Response::text("200 OK", API_HELP),
			"api/summary" => match self.call(|ctx| ctx.timings().summary(&ctx.events, ctx.tick_budget())) {
				Ok(lines) => Response::text("200 OK", lines.join("\n") + "\n"),
				Err(response) => response,
			},
			"api/report" => match self.call(|ctx| ctx.timings_report()) {
				Ok(report) => json(report.to_json()),
				Err(response) => response,
			},
			"api/reset" | "api/on" | "api/off" => Response::text("405 Method Not Allowed", "Use POST\n"),
			name if is_report_name(name) => match std::fs::read(self.folder.join(name)) {
				Ok(body) => Response::new("200 OK", HTML, body),
				Err(_) => Response::text("404 Not Found", "There is no such timings report\n"),
			},
			_ => Response::text("404 Not Found", "Not found. See /api\n"),
		}
	}

	fn post(&self, path: &str) -> Response {
		let changed = |action: fn(&mut GameContext), text: &'static str| match self.call(action) {
			Ok(()) => Response::text("200 OK", text),
			Err(response) => response,
		};
		match path {
			"api/reset" => changed(|ctx| ctx.timings_mut().reset(), "Timings were reset\n"),
			"api/on" => changed(|ctx| ctx.timings_mut().set_enabled(true), "Timings are on and were reset\n"),
			"api/off" => changed(|ctx| ctx.timings_mut().set_enabled(false), "Timings are off\n"),
			"api/report" => self.write_report(),
			_ => Response::text("404 Not Found", "Not found. See /api\n"),
		}
	}

	/// Copy the timings on the game loop, then write the report on this thread.
	fn write_report(&self) -> Response {
		let folder = self.folder.clone();
		let copied = self.call(move |ctx| -> Option<(TimingsReport, Option<String>)> {
			if ctx.timings().ticks() == 0 {
				return None;
			}
			let mut report = ctx.timings_report();
			report.file_name = free_name(&folder, &report.file_name);
			let url = ctx.config.timings.report_url(&report.file_name);
			Some((report, url))
		});
		let (report, url) = match copied {
			Ok(Some(copied)) => copied,
			Ok(None) => return Response::text("409 Conflict", "No tick was measured, so there is no timings report\n"),
			Err(response) => return response,
		};
		match report.write(&self.folder) {
			Ok(path) => {
				let path = std::path::absolute(&path).unwrap_or(path);
				info!("Wrote the timings report to {}", path.display());
				json(serde_json::to_string(&crate::game::timings::report::WrittenReport {
					path,
					url,
				}))
			}
			Err(e) => Response::text("500 Internal Server Error", format!("Cannot write the timings report: {e}\n")),
		}
	}

	/// Run `f` on the game loop and wait for its result.
	fn call<T: Send + 'static>(&self, f: impl FnOnce(&mut GameContext) -> T + Send + 'static) -> Result<T, Response> {
		let (tx, rx) = std::sync::mpsc::channel();
		let call = GameCall::new(move |ctx| {
			let _ = tx.send(f(ctx));
		});
		if self.game_tx.send(Inbound::Call(call)).is_err() {
			return Err(Response::text("503 Service Unavailable", "The game loop stopped\n"));
		}
		rx.recv_timeout(GAME_TIMEOUT)
			.map_err(|_| Response::text("503 Service Unavailable", format!("The game loop did not answer in {} seconds\n", GAME_TIMEOUT.as_secs())))
	}
}

fn json(result: serde_json::Result<String>) -> Response {
	match result {
		Ok(body) => Response::new("200 OK", JSON, body),
		Err(e) => Response::text("500 Internal Server Error", format!("Cannot write the JSON: {e}\n")),
	}
}

/// The list of the reports.
fn index(folder: &Path) -> String {
	let reports = list_reports(folder);
	let mut items = String::new();
	for name in &reports {
		// The names have only safe characters (see `is_report_name`).
		let label = name.trim_start_matches("timings-").trim_end_matches(".html").replacen('_', " ", 1);
		let _ = write!(items, "<li><a href=\"/{name}\">{label}</a> <span>UTC</span></li>");
	}
	if reports.is_empty() {
		items.push_str("<li class=\"none\">No report yet. Use <code>/timings report</code> or <code>/timings off</code>.</li>");
	}
	format!(
		"<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Scaffolding timings</title><style>\
:root{{color-scheme:light dark;--bg:#f7f7f5;--fg:#191919;--muted:#666;--line:#e2e2df;--accent:#2370cd}}\
@media (prefers-color-scheme:dark){{:root{{--bg:#141414;--fg:#efefef;--muted:#9c9c9c;--line:#2c2c2c;--accent:#519ced}}}}\
body{{margin:0;font:15px/1.5 system-ui,sans-serif;background:var(--bg);color:var(--fg)}}\
main{{max-width:640px;margin:48px auto;padding:0 20px}}h1{{font-size:22px;margin:0 0 4px}}p{{color:var(--muted);margin:0 0 24px}}\
ul{{list-style:none;padding:0;margin:0;border-top:1px solid var(--line)}}li{{padding:10px 0;border-bottom:1px solid var(--line)}}\
a{{color:var(--accent);text-decoration:none;font-variant-numeric:tabular-nums}}a:hover{{text-decoration:underline}}span,.none{{color:var(--muted)}}\
</style></head><body><main><h1>Scaffolding timings</h1><p>{} report(s), newest first. Also: <a href=\"/api\">HTTP API</a></p><ul>{items}</ul></main></body></html>",
		reports.len()
	)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::config::ServerConfig;
	use crate::http::tests::{free_addr, get, request};

	/// A web server with a fake game loop: it runs each call on its own context.
	async fn server(folder: &Path) -> (std::net::SocketAddr, HttpServer, Arc<SharedState>) {
		let addr = free_addr().await;
		let mut config = ServerConfig::default();
		config.timings.folder = folder.to_string_lossy().into_owned();
		config.timings.port = addr.port().to_string();
		config.timings.bind_host = "127.0.0.1".to_string();
		let shared = Arc::new(SharedState::new(config.clone()));
		let (game_tx, mut game_rx) = tokio::sync::mpsc::unbounded_channel();
		let mut ctx = GameContext::new(config);
		ctx.set_server_stats(shared.stats.clone());
		std::thread::spawn(move || {
			while let Some(message) = game_rx.blocking_recv() {
				if let Inbound::Call(call) = message {
					(call.0)(&mut ctx);
					ctx.timings_mut().end_tick(Duration::from_millis(1), Duration::from_millis(50));
				}
			}
		});
		let server = start(&shared, &game_tx).await.unwrap().expect("the port is set");
		(addr, server, shared)
	}

	#[tokio::test]
	async fn viewer_serves_only_reports() {
		let folder = std::env::temp_dir().join(format!("scaffolding-timings-web-{}", std::process::id()));
		std::fs::create_dir_all(&folder).unwrap();
		std::fs::write(folder.join("timings-2026-01-02_03-04-05.html"), "<!DOCTYPE html>report").unwrap();
		std::fs::write(folder.join("secret.txt"), "no").unwrap();
		let (addr, _server, _) = server(&folder).await;

		let list = get(addr, "/").await;
		assert!(list.starts_with("HTTP/1.1 200 OK"), "{list}");
		assert!(list.contains("href=\"/timings-2026-01-02_03-04-05.html\""), "{list}");
		assert!(!list.contains("secret"));
		let report = get(addr, "/timings-2026-01-02_03-04-05.html").await;
		assert!(report.starts_with("HTTP/1.1 200 OK") && report.ends_with("report"), "{report}");
		assert!(get(addr, "/secret.txt").await.starts_with("HTTP/1.1 404"));
		assert!(get(addr, "/../secret.txt").await.starts_with("HTTP/1.1 404"));
		assert!(get(addr, "/timings-missing.html").await.starts_with("HTTP/1.1 404"));
		assert!(get(addr, "/metrics").await.starts_with("HTTP/1.1 404"));
		let _ = std::fs::remove_dir_all(&folder);
	}

	#[tokio::test]
	async fn api_reports_and_resets() {
		let folder = std::env::temp_dir().join(format!("scaffolding-timings-api-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&folder);
		let (addr, _server, _) = server(&folder).await;

		assert!(get(addr, "/api").await.contains("/api/summary"));
		// The fake game loop ends one tick after each call.
		let summary = get(addr, "/api/summary").await;
		assert!(summary.starts_with("HTTP/1.1 200 OK") && summary.contains("Timings:"), "{summary}");
		let json = get(addr, "/api/report").await;
		assert!(json.contains("application/json") && json.contains("\"network\""), "{json}");
		assert!(get(addr, "/api/reset").await.starts_with("HTTP/1.1 405"));
		assert!(request(addr, "POST", "/api/reset").await.contains("Timings were reset"));

		get(addr, "/api/summary").await;
		let written = request(addr, "POST", "/api/report").await;
		assert!(written.starts_with("HTTP/1.1 200 OK") && written.contains("\"path\""), "{written}");
		assert_eq!(list_reports(&folder).len(), 1);
		assert!(request(addr, "POST", "/api/off").await.contains("Timings are off"));
		assert!(request(addr, "PUT", "/api/off").await.starts_with("HTTP/1.1 405"));
		let _ = std::fs::remove_dir_all(&folder);
	}

	#[tokio::test]
	async fn empty_port_starts_nothing() {
		let shared = Arc::new(SharedState::new(ServerConfig::default()));
		let (game_tx, _game_rx) = tokio::sync::mpsc::unbounded_channel();
		assert!(start(&shared, &game_tx).await.unwrap().is_none());
	}
}
