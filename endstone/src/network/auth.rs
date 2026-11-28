//! Login hooks: the seam between the login on the connection tasks and the plugins.
//!
//! The login runs on the connection task of each client, not on the game loop, so a plugin
//! cannot use `ctx.events` to refuse a player or to check an account. Instead, a plugin adds
//! hooks to `ctx.login` in `on_enable`. The server enables all plugins before it accepts the
//! first connection.
//!
//! - An `Authenticator` checks the account of the player (for example, with Mojang) and gives
//!   the profile (UUID, name and skin). With no authenticator, the server is in offline mode:
//!   each player gets the offline UUID and no skin.
//! - A `LoginCheck` can refuse a player before Login Success (bans, whitelists, maintenance).
//! - A `ProfileFilter` can change the profile of a player that passed the checks, before Login
//!   Success (for example, give a skin to an offline-mode player).

use crate::network::login::GameProfile;
use std::fmt::{Debug, Formatter};
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

/// A future that a login hook returns.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The data of a login that an `Authenticator` checks.
#[derive(Debug, Clone)]
pub struct LoginAttempt {
	/// The name in Login Start. The client can send any name, so do not trust it until the
	/// authenticator checked it.
	pub username: String,
	/// The address of the client.
	pub address: SocketAddr,
	/// The server ID hash of the encryption handshake (the `serverId` of the Mojang
	/// `hasJoined` request). The client sent the same hash to the session server.
	pub server_id: String,
}

/// Checks the account of a player during the login.
///
/// If an authenticator is set, the server sends an Encryption Request that tells the client to
/// post a join to the Mojang session server. Then the server encrypts the connection and calls
/// `authenticate`. The profile that it gives is the profile of the player.
pub trait Authenticator: Send + Sync + 'static {
	/// Check the login and give the profile of the player, or the reason to refuse it. The
	/// player sees the reason in the Login Disconnect screen.
	///
	/// This runs on the connection task. It can wait for network requests, but it must not
	/// change the game state.
	fn authenticate(&self, attempt: LoginAttempt) -> BoxFuture<'static, Result<GameProfile, String>>;

	/// True if the server must tell the clients to sign their chat messages (Login (play)
	/// `enforces_secure_chat`). Only an online-mode server can check the signatures.
	fn enforces_secure_chat(&self) -> bool {
		false
	}
}

/// Can refuse a player before Login Success. The profile is the profile from the authenticator
/// (or the offline profile).
pub trait LoginCheck: Send + Sync + 'static {
	/// `Err(reason)` refuses the player. The player sees the reason.
	fn check(&self, profile: &GameProfile, address: SocketAddr) -> Result<(), String>;
}

impl<F> LoginCheck for F
where
	F: Fn(&GameProfile, SocketAddr) -> Result<(), String> + Send + Sync + 'static,
{
	fn check(&self, profile: &GameProfile, address: SocketAddr) -> Result<(), String> {
		self(profile, address)
	}
}

/// Changes the profile of a player that passed the login checks, before Login Success. The
/// client gets the changed profile, so it is the profile of the player from the first packet.
pub trait ProfileFilter: Send + Sync + 'static {
	/// Give the profile to use. This runs on the connection task. It can wait for network
	/// requests (the player waits too, so use a timeout), but it must not change the game state.
	fn filter(&self, profile: GameProfile) -> BoxFuture<'static, GameProfile>;
}

#[derive(Default)]
struct Hooks {
	authenticator: Option<Arc<dyn Authenticator>>,
	checks: Vec<Arc<dyn LoginCheck>>,
	filters: Vec<Arc<dyn ProfileFilter>>,
}

/// The login hooks (`ctx.login`). The game loop and the connection tasks share one copy, so a
/// change is used by the next login.
#[derive(Clone, Default)]
pub struct LoginHooks {
	inner: Arc<RwLock<Hooks>>,
}

impl Debug for LoginHooks {
	fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
		let hooks = self.inner.read().unwrap();
		f.debug_struct("LoginHooks")
			.field("authenticator", &hooks.authenticator.is_some())
			.field("checks", &hooks.checks.len())
			.field("filters", &hooks.filters.len())
			.finish()
	}
}

impl LoginHooks {
	/// Set the authenticator. This replaces the authenticator of another plugin.
	pub fn set_authenticator(&self, authenticator: impl Authenticator) {
		self.inner.write().unwrap().authenticator = Some(Arc::new(authenticator));
	}

	/// Remove the authenticator, so the server is in offline mode again.
	pub fn clear_authenticator(&self) {
		self.inner.write().unwrap().authenticator = None;
	}

	pub fn authenticator(&self) -> Option<Arc<dyn Authenticator>> {
		self.inner.read().unwrap().authenticator.clone()
	}

	/// True if an authenticator is set (online mode).
	pub fn is_online(&self) -> bool {
		self.inner.read().unwrap().authenticator.is_some()
	}

	/// Add a check. The checks run in the order that they were added, after the checks of the
	/// core (`ServerConfig` bans and whitelist).
	pub fn add_check(&self, check: impl LoginCheck) {
		self.inner.write().unwrap().checks.push(Arc::new(check));
	}

	/// Add a profile filter. The filters run in the order that they were added.
	pub fn add_profile_filter(&self, filter: impl ProfileFilter) {
		self.inner.write().unwrap().filters.push(Arc::new(filter));
	}

	/// Run all profile filters.
	pub(crate) async fn run_filters(&self, mut profile: GameProfile) -> GameProfile {
		let filters = self.inner.read().unwrap().filters.clone();
		for filter in filters {
			profile = filter.filter(profile).await;
		}
		profile
	}

	/// Run all checks. The first refusal stops the checks.
	pub(crate) fn run_checks(&self, profile: &GameProfile, address: SocketAddr) -> Result<(), String> {
		// Copy the list, so a check cannot block a plugin that adds a check.
		let checks = self.inner.read().unwrap().checks.clone();
		checks.iter().try_for_each(|c| c.check(profile, address))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use uuid::Uuid;

	fn profile(name: &str) -> GameProfile {
		GameProfile {
			name: name.to_string(),
			uuid: Uuid::nil(),
			properties: Vec::new(),
		}
	}

	#[test]
	fn checks_run_in_order_and_stop_at_the_first_refusal() {
		let hooks = LoginHooks::default();
		let address: SocketAddr = "127.0.0.1:1".parse().unwrap();
		hooks.add_check(|p: &GameProfile, _: SocketAddr| {
			if p.name == "Bad" {
				Err("first".to_string())
			} else {
				Ok(())
			}
		});
		hooks.add_check(|_: &GameProfile, _: SocketAddr| Err("second".to_string()));
		assert_eq!(hooks.run_checks(&profile("Bad"), address), Err("first".to_string()));
		assert_eq!(hooks.run_checks(&profile("Good"), address), Err("second".to_string()));
	}

	struct Fixed;

	impl Authenticator for Fixed {
		fn authenticate(&self, attempt: LoginAttempt) -> BoxFuture<'static, Result<GameProfile, String>> {
			Box::pin(async move { Ok(profile(&attempt.username)) })
		}
	}

	#[test]
	fn authenticator_sets_online_mode() {
		let hooks = LoginHooks::default();
		assert!(!hooks.is_online());
		hooks.set_authenticator(Fixed);
		assert!(hooks.is_online());
		hooks.clear_authenticator();
		assert!(!hooks.is_online());
	}
}
