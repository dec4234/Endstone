//! Where skins come from: the Mojang API (by player name or UUID), with a cache, or a texture
//! URL.

use anyhow::{Context, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use scaffolding_core::Skin;
use scaffolding_core::sandstone::mojang_api::{get_player_details, get_uuid_from_username};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The domain of the vanilla skin textures. The client shows an unsigned skin only if its URL is
/// on this domain.
pub const TEXTURE_DOMAIN: &str = "textures.minecraft.net";

/// Get the signed skin of a Mojang account by its name. This makes two Mojang API requests (the
/// UUID, then the profile). Mojang allows about 600 requests in 10 minutes, so use a `SkinCache`.
///
/// An account with the default skin (Steve, Alex and the others) gives an error.
pub async fn fetch_by_name(name: &str) -> anyhow::Result<Skin> {
	let account = get_uuid_from_username(name.to_string()).await.with_context(|| format!("no Mojang account named {name}"))?;
	fetch_by_id(&account.id).await
}

/// Get the signed skin of a Mojang account by its UUID.
pub async fn fetch_by_uuid(uuid: Uuid) -> anyhow::Result<Skin> {
	fetch_by_id(&uuid.simple().to_string()).await
}

async fn fetch_by_id(id: &str) -> anyhow::Result<Skin> {
	let profile = get_player_details(id.to_string()).await.with_context(|| format!("cannot get the Mojang profile {id}"))?;
	match profile.properties.into_iter().find(|p| p.name == scaffolding_core::skin::TEXTURES) {
		Some(p) => Ok(Skin::new(p.value, p.signature)),
		None => bail!("the account {} has the default skin", profile.name),
	}
}

/// An unsigned skin with a texture URL. The client shows it only if the URL is on
/// `textures.minecraft.net` (the URL of a skin that a Mojang account used). `slim` selects the
/// thin arms (Alex model).
pub fn from_texture_url(url: &str, slim: bool) -> anyhow::Result<Skin> {
	let host = url.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or_default();
	if host != TEXTURE_DOMAIN {
		bail!("the client shows an unsigned skin only from {TEXTURE_DOMAIN}");
	}
	let mut skin = serde_json::json!({ "url": url });
	if slim {
		skin["metadata"] = serde_json::json!({ "model": "slim" });
	}
	let value = serde_json::json!({ "textures": { "SKIN": skin } });
	Ok(Skin::new(STANDARD.encode(value.to_string()), None))
}

/// The texture URL of a skin, and true if it uses the slim model.
pub fn texture_url(skin: &Skin) -> Option<(String, bool)> {
	let json = STANDARD.decode(&skin.value).ok()?;
	let value: serde_json::Value = serde_json::from_slice(&json).ok()?;
	let texture = value.get("textures")?.get("SKIN")?;
	let url = texture.get("url")?.as_str()?.to_string();
	let slim = texture.get("metadata").and_then(|m| m.get("model")).and_then(|m| m.as_str()) == Some("slim");
	Some((url, slim))
}

/// A cached answer: the skin (or "no skin") and the time of the answer.
type Entry = (Option<Skin>, Instant);

/// A cache of the skins from the Mojang API, by name (case is ignored). Clones share the cache,
/// so the login filter and the commands use the same entries.
#[derive(Clone)]
pub struct SkinCache {
	entries: Arc<Mutex<HashMap<String, Entry>>>,
	ttl: Duration,
}

impl SkinCache {
	/// Keep each answer (also "no skin") for `ttl`.
	pub fn new(ttl: Duration) -> Self {
		Self {
			entries: Arc::new(Mutex::new(HashMap::new())),
			ttl,
		}
	}

	/// The skin of the account with this name, from the cache or from Mojang. `None` if there
	/// is no account, the account has the default skin, or the request failed.
	pub async fn get(&self, name: &str) -> Option<Skin> {
		let key = name.to_ascii_lowercase();
		if let Some(skin) = self.cached(&key) {
			return skin;
		}
		let result = fetch_by_name(name).await;
		let skin = match result {
			Ok(skin) => Some(skin),
			Err(e) => {
				log::debug!("No Mojang skin for {name}: {e:#}");
				None
			}
		};
		self.insert(key, skin.clone());
		skin
	}

	/// The cached answer, if it is not too old. `Some(None)` is a cached "no skin".
	pub fn cached(&self, name: &str) -> Option<Option<Skin>> {
		let mut entries = self.entries.lock().unwrap();
		let key = name.to_ascii_lowercase();
		match entries.get(&key) {
			Some((skin, at)) if at.elapsed() < self.ttl => Some(skin.clone()),
			Some(_) => {
				entries.remove(&key);
				None
			}
			None => None,
		}
	}

	pub fn insert(&self, name: impl AsRef<str>, skin: Option<Skin>) {
		self.entries.lock().unwrap().insert(name.as_ref().to_ascii_lowercase(), (skin, Instant::now()));
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn texture_url_round_trip() {
		let url = "http://textures.minecraft.net/texture/abc123";
		let skin = from_texture_url(url, true).unwrap();
		assert!(!skin.is_signed());
		assert_eq!(texture_url(&skin), Some((url.to_string(), true)));
		let classic = from_texture_url(url, false).unwrap();
		assert_eq!(texture_url(&classic), Some((url.to_string(), false)));
	}

	#[test]
	fn other_domains_are_refused() {
		assert!(from_texture_url("https://example.com/skin.png", false).is_err());
	}

	#[test]
	fn cache_ignores_case_and_expires() {
		let cache = SkinCache::new(Duration::from_secs(60));
		cache.insert("Notch", Some(Skin::new("v", None)));
		assert_eq!(cache.cached("notch"), Some(Some(Skin::new("v", None))));
		assert_eq!(cache.cached("other"), None);

		let old = SkinCache::new(Duration::ZERO);
		old.insert("Notch", None);
		assert_eq!(old.cached("Notch"), None);
	}
}
