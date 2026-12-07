//! The web viewer of the timings reports: an HTTP server on `[timings] port` that shows the HTML
//! reports in `[timings] folder`. It is off when the port is empty (the default):
//!
//! ```toml
//! [timings]
//! port = "8090"
//! public_host = "play.example.com"
//! ```
//!
//! `GET /` lists the reports, newest first, and `GET /<file name>` shows one report. The server
//! serves only the report files, never other files. It has no authentication.

use crate::config::TimingsConfig;
use crate::game::timings::report::{is_report_name, list_reports};
use crate::http::{HttpServer, Response};
use log::info;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::net::TcpListener;

/// The most requests at the same time.
const MAX_CONNECTIONS: usize = 16;
const HTML: &str = "text/html; charset=utf-8";

/// Bind and start the web viewer if the config has a port. Dropping the result stops it.
///
/// # Errors
/// If the port is not valid or the socket cannot bind.
pub(crate) async fn start(config: &TimingsConfig) -> anyhow::Result<Option<HttpServer>> {
	let Some(port) = config.web_port()? else { return Ok(None) };
	let host = match config.bind_host.trim() {
		"" => "0.0.0.0",
		host => host.trim_start_matches('[').trim_end_matches(']'),
	};
	let listener = TcpListener::bind((host, port)).await?;
	let local = listener.local_addr()?;
	info!("Timings reports on http://{local}/ (folder {})", config.folder);
	let folder = PathBuf::from(&config.folder);
	let handler = Arc::new(move |method: &str, path: &str| respond(&folder, method, path));
	Ok(Some(crate::http::serve(listener, "Timings viewer", MAX_CONNECTIONS, handler)))
}

fn respond(folder: &Path, method: &str, path: &str) -> Response {
	if method != "GET" {
		return Response::text("405 Method Not Allowed", "Use GET\n");
	}
	match path.trim_start_matches('/') {
		"" | "index.html" => Response::new("200 OK", HTML, index(folder)),
		name if is_report_name(name) => match std::fs::read(folder.join(name)) {
			Ok(body) => Response::new("200 OK", HTML, body),
			Err(_) => Response::text("404 Not Found", "There is no such timings report\n"),
		},
		_ => Response::text("404 Not Found", "There is no such timings report\n"),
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
</style></head><body><main><h1>Scaffolding timings</h1><p>{} report(s), newest first</p><ul>{items}</ul></main></body></html>",
		reports.len()
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[tokio::test]
	async fn viewer_serves_only_reports() {
		let folder = std::env::temp_dir().join(format!("scaffolding-timings-web-{}", std::process::id()));
		std::fs::create_dir_all(&folder).unwrap();
		std::fs::write(folder.join("timings-2026-01-02_03-04-05.html"), "<!DOCTYPE html>report").unwrap();
		std::fs::write(folder.join("secret.txt"), "no").unwrap();

		let addr = crate::http::tests::free_addr().await;
		let config = TimingsConfig {
			folder: folder.to_string_lossy().into_owned(),
			port: addr.port().to_string(),
			bind_host: "127.0.0.1".to_string(),
			..Default::default()
		};
		let _server = start(&config).await.unwrap().expect("the port is set");
		let get = |path: &'static str| crate::http::tests::get(addr, path);

		let list = get("/").await;
		assert!(list.starts_with("HTTP/1.1 200 OK"), "{list}");
		assert!(list.contains("href=\"/timings-2026-01-02_03-04-05.html\""), "{list}");
		assert!(!list.contains("secret"));
		let report = get("/timings-2026-01-02_03-04-05.html").await;
		assert!(report.starts_with("HTTP/1.1 200 OK") && report.ends_with("report"), "{report}");
		assert!(get("/secret.txt").await.starts_with("HTTP/1.1 404"));
		assert!(get("/../secret.txt").await.starts_with("HTTP/1.1 404"));
		assert!(get("/timings-missing.html").await.starts_with("HTTP/1.1 404"));
		let _ = std::fs::remove_dir_all(&folder);
	}

	#[tokio::test]
	async fn empty_port_starts_nothing() {
		assert!(start(&TimingsConfig::default()).await.unwrap().is_none());
	}
}
