//! A very small HTTP/1.1 server for the timings web server: one request on each connection, then
//! the server closes the connection. The server reads no request body.

use log::debug;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;

/// The longest request that the server reads.
const MAX_REQUEST: usize = 8 * 1024;
/// The time for a client to send its request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// One response.
pub(crate) struct Response {
	pub status: &'static str,
	pub content_type: &'static str,
	pub body: Vec<u8>,
}

impl Response {
	pub fn new(status: &'static str, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
		Self {
			status,
			content_type,
			body: body.into(),
		}
	}

	/// A plain text response.
	pub fn text(status: &'static str, body: impl Into<Vec<u8>>) -> Self {
		Self::new(status, "text/plain; charset=utf-8", body)
	}
}

/// One request: the method, the path (without the query) and the address of the client.
pub(crate) struct Request {
	pub method: String,
	pub path: String,
	pub peer: std::net::SocketAddr,
}

/// The handler of the requests. It runs on the blocking thread pool, so it can read files and
/// wait.
pub(crate) type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// The task of a server. Dropping this value stops it.
pub(crate) struct HttpServer {
	task: JoinHandle<()>,
}

impl Drop for HttpServer {
	fn drop(&mut self) {
		self.task.abort();
	}
}

/// Serve the connections of `listener` with `handler`. `name` is for the log.
pub(crate) fn serve(listener: TcpListener, name: &'static str, max_connections: usize, handler: Handler) -> HttpServer {
	let permits = Arc::new(Semaphore::new(max_connections.max(1)));
	let task = tokio::spawn(async move {
		loop {
			let (stream, addr) = match listener.accept().await {
				Ok(accepted) => accepted,
				Err(e) => {
					debug!("{name}: accept failed: {e}");
					continue;
				}
			};
			// Too many requests at the same time: close the new connection.
			let Ok(permit) = permits.clone().try_acquire_owned() else { continue };
			let handler = handler.clone();
			tokio::spawn(async move {
				if let Err(e) = answer(stream, addr, handler).await {
					debug!("{name}: request from {addr} failed: {e}");
				}
				drop(permit);
			});
		}
	});
	HttpServer {
		task,
	}
}

/// Read one request and send one response, then close.
async fn answer(mut stream: TcpStream, peer: std::net::SocketAddr, handler: Handler) -> std::io::Result<()> {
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

	let (method, path) = request_line(&request);
	let request = Request {
		method,
		path,
		peer,
	};
	let response = tokio::task::spawn_blocking(move || handler(&request))
		.await
		.unwrap_or_else(|_| Response::text("500 Internal Server Error", "The handler failed\n"));
	let head = format!(
		"HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
		response.status,
		response.content_type,
		response.body.len()
	);
	stream.write_all(head.as_bytes()).await?;
	stream.write_all(&response.body).await?;
	stream.shutdown().await
}

/// The method and the path (without the query) of a request. Empty strings if the request line
/// is not valid.
fn request_line(request: &[u8]) -> (String, String) {
	let line = request.split(|&b| b == b'\r' || b == b'\n').next().unwrap_or_default();
	let line = String::from_utf8_lossy(line);
	let mut parts = line.split(' ');
	let method = parts.next().unwrap_or_default().to_string();
	let path = parts.next().unwrap_or_default();
	let path = path.split('?').next().unwrap_or_default().to_string();
	(method, path)
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	#[test]
	fn request_lines() {
		assert_eq!(request_line(b"GET /a?b=1 HTTP/1.1\r\nHost: x\r\n\r\n"), ("GET".to_string(), "/a".to_string()));
		assert_eq!(request_line(b""), (String::new(), String::new()));
	}

	/// Send a GET request and read the whole response.
	pub(crate) async fn get(addr: std::net::SocketAddr, path: &str) -> String {
		request(addr, "GET", path).await
	}

	/// Send a request with no body and read the whole response.
	pub(crate) async fn request(addr: std::net::SocketAddr, method: &str, path: &str) -> String {
		let mut stream = TcpStream::connect(addr).await.unwrap();
		stream.write_all(format!("{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n").as_bytes()).await.unwrap();
		let mut response = String::new();
		stream.read_to_string(&mut response).await.unwrap();
		response
	}

	/// A free local port.
	pub(crate) async fn free_addr() -> std::net::SocketAddr {
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		listener.local_addr().unwrap()
	}
}
