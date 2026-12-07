//! The RCON TCP server. Each client connection runs in its own task. A command goes to the game
//! loop as `Inbound::Remote`, and the task waits for the output.

use super::limiter::LoginLimiter;
use super::protocol::{self, AUTH_FAILED_ID, RconPacket, TYPE_AUTH_RESPONSE, TYPE_COMMAND, TYPE_LOGIN, TYPE_RESPONSE};
use crate::config::RconConfig;
use crate::network::Inbound;
use log::{debug, info, warn};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio::task::JoinHandle;

/// A client that does not log in in this time is disconnected.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);

struct State {
	password: String,
	limiter: LoginLimiter,
	connections: Arc<Semaphore>,
	game_tx: mpsc::UnboundedSender<Inbound>,
}

/// Bind the RCON socket and start the task that accepts clients.
///
/// # Errors
/// If the password is empty or the socket cannot bind.
pub(crate) async fn start(config: RconConfig, game_tx: mpsc::UnboundedSender<Inbound>) -> anyhow::Result<JoinHandle<()>> {
	if config.password.is_empty() {
		anyhow::bail!("RCON is enabled but rcon.password is empty. Set a password or disable RCON");
	}
	let listener = TcpListener::bind(&config.bind_address)
		.await
		.map_err(|e| anyhow::anyhow!("Cannot bind RCON to {}: {e}", config.bind_address))?;
	let state = Arc::new(State {
		password: config.password,
		limiter: LoginLimiter::new(config.max_failed_logins, Duration::from_secs(config.block_secs)),
		connections: Arc::new(Semaphore::new(config.max_connections.max(1))),
		game_tx,
	});
	Ok(tokio::spawn(accept_loop(listener, state)))
}

async fn accept_loop(listener: TcpListener, state: Arc<State>) {
	loop {
		let (stream, addr) = match listener.accept().await {
			Ok(accepted) => accepted,
			Err(e) => {
				warn!("Cannot accept an RCON connection: {e}");
				// For example, too many open files. Do not use all of the CPU on the errors.
				tokio::time::sleep(Duration::from_millis(100)).await;
				continue;
			}
		};
		if state.limiter.is_blocked(addr.ip(), Instant::now()) {
			debug!("Refused an RCON connection from the blocked address {addr}");
			continue;
		}
		let Ok(permit) = state.connections.clone().try_acquire_owned() else {
			debug!("Refused an RCON connection from {addr}: too many connections");
			continue;
		};
		let state = state.clone();
		tokio::spawn(async move {
			if let Err(e) = handle_client(stream, addr, &state).await {
				debug!("RCON connection {addr} ended with an error: {e}");
			}
			drop(permit);
		});
	}
}

async fn handle_client(stream: TcpStream, addr: SocketAddr, state: &State) -> io::Result<()> {
	let _ = stream.set_nodelay(true);
	let (reader, mut writer) = stream.into_split();
	let mut reader = BufReader::new(reader);
	let mut logged_in = false;
	loop {
		let packet = if logged_in {
			protocol::read_packet(&mut reader).await?
		} else {
			match tokio::time::timeout(LOGIN_TIMEOUT, protocol::read_packet(&mut reader)).await {
				Ok(packet) => packet?,
				Err(_) => {
					debug!("RCON connection {addr} did not log in in time");
					return Ok(());
				}
			}
		};
		let Some(RconPacket {
			id,
			kind,
			body,
		}) = packet
		else {
			return Ok(());
		};
		match kind {
			TYPE_LOGIN => {
				if same_password(body.as_bytes(), state.password.as_bytes()) {
					logged_in = true;
					state.limiter.record_success(addr.ip());
					info!("RCON client {addr} logged in");
					writer.write_all(&protocol::encode(id, TYPE_AUTH_RESPONSE, "")).await?;
				} else {
					logged_in = false;
					let blocked = state.limiter.record_failure(addr.ip(), Instant::now());
					warn!("RCON client {addr} sent a wrong password");
					writer.write_all(&protocol::encode(AUTH_FAILED_ID, TYPE_AUTH_RESPONSE, "")).await?;
					if blocked {
						warn!("Blocked RCON logins from {} after too many wrong passwords", addr.ip());
						return Ok(());
					}
				}
			}
			TYPE_COMMAND if logged_in => {
				info!("RCON client {addr} issued command: {body}");
				let Some(output) = run_command(&state.game_tx, body).await else {
					// The game loop stopped.
					return Ok(());
				};
				for part in protocol::fragments(&output) {
					writer.write_all(&protocol::encode(id, TYPE_RESPONSE, part)).await?;
				}
			}
			TYPE_COMMAND => {
				debug!("RCON client {addr} sent a command before it logged in");
				writer.write_all(&protocol::encode(AUTH_FAILED_ID, TYPE_AUTH_RESPONSE, "")).await?;
				return Ok(());
			}
			// The vanilla answer. Some clients send an empty response packet after each command
			// to find the end of a long output.
			other => {
				writer.write_all(&protocol::encode(id, TYPE_RESPONSE, &format!("Unknown request {other:x}"))).await?;
			}
		}
	}
}

/// Run a command on the game loop. Returns `None` if the game loop stopped.
async fn run_command(game_tx: &mpsc::UnboundedSender<Inbound>, command: String) -> Option<String> {
	let (reply, output) = oneshot::channel();
	game_tx
		.send(Inbound::Remote {
			command,
			reply,
		})
		.ok()?;
	output.await.ok().map(|lines| lines.join("\n"))
}

/// Compare the passwords in a time that does not depend on where they differ.
fn same_password(given: &[u8], expected: &[u8]) -> bool {
	given.len() == expected.len() && given.iter().zip(expected).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
	use super::*;
	use tokio::io::AsyncReadExt;

	/// A game loop that answers each command with its text in capitals.
	fn fake_game() -> mpsc::UnboundedSender<Inbound> {
		let (tx, mut rx) = mpsc::unbounded_channel();
		tokio::spawn(async move {
			while let Some(msg) = rx.recv().await {
				if let Inbound::Remote {
					command,
					reply,
				} = msg
				{
					let output = if command == "long" {
						vec!["x".repeat(5000)]
					} else {
						vec![command.to_uppercase(), "done".into()]
					};
					let _ = reply.send(output);
				}
			}
		});
		tx
	}

	async fn server(max_failed_logins: u32) -> (JoinHandle<()>, SocketAddr) {
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let addr = listener.local_addr().unwrap();
		drop(listener);
		let config = RconConfig {
			enabled: true,
			bind_address: addr.to_string(),
			password: "secret".into(),
			max_failed_logins,
			..RconConfig::default()
		};
		(start(config, fake_game()).await.unwrap(), addr)
	}

	/// Read a server packet, which can be larger than a client packet.
	async fn receive(stream: &mut TcpStream) -> io::Result<Option<RconPacket>> {
		protocol::read_limited(stream, 8192).await
	}

	async fn send(stream: &mut TcpStream, id: i32, kind: i32, body: &str) -> RconPacket {
		stream.write_all(&protocol::encode(id, kind, body)).await.unwrap();
		receive(stream).await.unwrap().unwrap()
	}

	#[tokio::test]
	async fn empty_password_refuses_to_start() {
		let config = RconConfig {
			enabled: true,
			..RconConfig::default()
		};
		assert!(start(config, fake_game()).await.is_err());
	}

	#[tokio::test]
	async fn login_then_command_returns_the_output() {
		let (task, addr) = server(5).await;
		let mut stream = TcpStream::connect(addr).await.unwrap();
		let login = send(&mut stream, 1, TYPE_LOGIN, "secret").await;
		assert_eq!((login.id, login.kind), (1, TYPE_AUTH_RESPONSE));
		let output = send(&mut stream, 2, TYPE_COMMAND, "list").await;
		assert_eq!((output.id, output.kind, output.body.as_str()), (2, TYPE_RESPONSE, "LIST\ndone"));

		// A long output comes in two packets with the same ID.
		let first = send(&mut stream, 3, TYPE_COMMAND, "long").await;
		let second = receive(&mut stream).await.unwrap().unwrap();
		assert_eq!((first.id, second.id), (3, 3));
		assert_eq!(first.body.len() + second.body.len(), 5000);
		task.abort();
	}

	#[tokio::test]
	async fn a_command_before_login_is_refused() {
		let (task, addr) = server(5).await;
		let mut stream = TcpStream::connect(addr).await.unwrap();
		let reply = send(&mut stream, 4, TYPE_COMMAND, "list").await;
		assert_eq!(reply.id, AUTH_FAILED_ID);
		// The server closes the connection.
		assert_eq!(stream.read(&mut [0; 1]).await.unwrap(), 0);
		task.abort();
	}

	#[tokio::test]
	async fn five_wrong_passwords_block_the_address() {
		let (task, addr) = server(5).await;
		let mut stream = TcpStream::connect(addr).await.unwrap();
		for _ in 0..5 {
			let reply = send(&mut stream, 1, TYPE_LOGIN, "wrong").await;
			assert_eq!(reply.id, AUTH_FAILED_ID);
		}
		assert_eq!(stream.read(&mut [0; 1]).await.unwrap(), 0);

		// A new connection with the right password is also refused now.
		let mut stream = TcpStream::connect(addr).await.unwrap();
		let _ = stream.write_all(&protocol::encode(1, TYPE_LOGIN, "secret")).await;
		assert!(matches!(receive(&mut stream).await, Ok(None) | Err(_)));
		task.abort();
	}

	#[test]
	fn passwords_compare_by_value() {
		assert!(same_password(b"abc", b"abc"));
		assert!(!same_password(b"abc", b"abd"));
		assert!(!same_password(b"abc", b"abcd"));
		assert!(!same_password(b"", b"a"));
	}
}
