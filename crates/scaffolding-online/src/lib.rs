//! Online mode for Scaffolding.
//!
//! With no authenticator, an Scaffolding server is in offline mode: a client can use any name, each
//! player gets the offline UUID, and no player has a skin. `OnlineModePlugin` sets a Mojang
//! authenticator in `ctx.login`:
//!
//! 1. The server tells the client to post a join to the Mojang session server, and encrypts the
//!    connection.
//! 2. The plugin asks the session server (`hasJoined`) if that player posted the join. If not,
//!    the player sees "Failed to verify username!".
//! 3. The player gets the profile from Mojang: the real UUID, the correct name and the signed
//!    `textures` property. So all clients show the skin and the cape of the player.
//!
//! ```ignore
//! Server::builder(config).plugin(OnlineModePlugin::new()).build().run().await
//! ```
//!
//! Do not use online mode behind a proxy (Velocity, BungeeCord). The proxy does the
//! authentication, and the server gets the profile from the proxy.

use log::{info, warn};
use scaffolding_core::network::auth::{Authenticator, BoxFuture, LoginAttempt};
use scaffolding_core::network::login::{GameProfile, ProfileProperty};
use scaffolding_core::sandstone::mojang_api::http::HttpError;
use scaffolding_core::sandstone::mojang_api::{HasJoinedResponse, has_joined};
use scaffolding_core::{GameContext, Plugin};
use uuid::Uuid;

/// The vanilla text when the session server does not know the join.
pub const FAILED_TO_VERIFY: &str = "Failed to verify username!";
/// The vanilla text when the session server cannot be reached.
pub const SERVERS_DOWN: &str = "Authentication servers are down. Please try again later, sorry!";

/// Checks each login with the Mojang session server. See the crate docs.
#[derive(Debug, Clone, Default)]
pub struct OnlineModePlugin {
	authenticator: MojangAuthenticator,
}

impl OnlineModePlugin {
	pub fn new() -> Self {
		Self::default()
	}

	/// Send the address of the client to the session server, which then refuses a join from a
	/// different address (vanilla `prevent-proxy-connections`). Off by default.
	pub fn prevent_proxy_connections(mut self, prevent: bool) -> Self {
		self.authenticator.prevent_proxy_connections = prevent;
		self
	}

	/// Tell the clients that the server enforces secure (signed) chat (vanilla
	/// `enforce-secure-profile`). Off by default, because the Scaffolding chat does not send the
	/// signatures to the other clients.
	pub fn enforce_secure_chat(mut self, enforce: bool) -> Self {
		self.authenticator.enforce_secure_chat = enforce;
		self
	}
}

impl Plugin for OnlineModePlugin {
	fn name(&self) -> &str {
		"online-mode"
	}

	fn on_enable(&mut self, ctx: &mut GameContext) {
		ctx.login.set_authenticator(self.authenticator.clone());
		info!("Online mode: logins are checked with the Mojang session server");
	}

	fn on_disable(&mut self, ctx: &mut GameContext) {
		ctx.login.clear_authenticator();
	}
}

/// The Mojang `hasJoined` check. `OnlineModePlugin` sets it; use it directly to put it in
/// another authenticator (for example, one that lets some offline players in).
#[derive(Debug, Clone, Default)]
pub struct MojangAuthenticator {
	pub prevent_proxy_connections: bool,
	pub enforce_secure_chat: bool,
}

impl Authenticator for MojangAuthenticator {
	fn authenticate(&self, attempt: LoginAttempt) -> BoxFuture<'static, Result<GameProfile, String>> {
		let ip = self.prevent_proxy_connections.then(|| attempt.address.ip().to_string());
		Box::pin(async move {
			match has_joined(attempt.username.clone(), attempt.server_id, ip).await {
				Ok(response) => {
					let profile = to_profile(response).map_err(|e| {
						warn!("The session server gave a bad profile for {}: {e}", attempt.username);
						FAILED_TO_VERIFY.to_string()
					})?;
					info!("UUID of player {} is {}", profile.name, profile.uuid);
					Ok(profile)
				}
				Err(HttpError::NotAuthenticated) => {
					info!("Disconnecting {} ({}): the session server does not know the join", attempt.username, attempt.address);
					Err(FAILED_TO_VERIFY.to_string())
				}
				Err(e) => {
					warn!("Cannot check {} with the session server: {e}", attempt.username);
					Err(SERVERS_DOWN.to_string())
				}
			}
		})
	}

	fn enforces_secure_chat(&self) -> bool {
		self.enforce_secure_chat
	}
}

/// The profile in a `hasJoined` answer. The properties keep the Mojang signatures, so the
/// clients show the skin.
fn to_profile(response: HasJoinedResponse) -> Result<GameProfile, uuid::Error> {
	Ok(GameProfile {
		uuid: Uuid::parse_str(&response.id)?,
		name: response.name,
		properties: response
			.properties
			.into_iter()
			.map(|p| ProfileProperty {
				name: p.name,
				value: p.value,
				signature: p.signature,
			})
			.collect(),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use scaffolding_core::sandstone::mojang_api::SkinPropertyWrapper;

	#[test]
	fn profile_keeps_the_signed_textures() {
		let response = HasJoinedResponse {
			id: "069a79f444e94726a5befca90e38aaf5".into(),
			name: "Notch".into(),
			properties: vec![SkinPropertyWrapper {
				name: "textures".into(),
				value: "e30=".into(),
				signature: Some("sig".into()),
			}],
		};
		let profile = to_profile(response).unwrap();
		assert_eq!(profile.uuid.to_string(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
		let skin = scaffolding_core::Skin::from_properties(&profile.properties).unwrap();
		assert_eq!(skin.value, "e30=");
		assert!(skin.is_signed());
	}

	#[test]
	fn bad_uuid_is_an_error() {
		let response = HasJoinedResponse {
			id: "nope".into(),
			name: "Notch".into(),
			properties: vec![],
		};
		assert!(to_profile(response).is_err());
	}
}
