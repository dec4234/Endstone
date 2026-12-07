//! Boss bars: bars with a title at the top of the screen.
//!
//! ```ignore
//! let bar = ctx.boss_bars.add(BossBar::new("Game starts").color(BossBarColor::Green));
//! ctx.boss_bars.get_mut(bar).unwrap().add_viewer(player);
//! // Each second:
//! ctx.boss_bars.get_mut(bar).unwrap().set_progress(seconds_left as f32 / 10.0);
//! ```
//!
//! The viewers get the changes at the end of the tick. A viewer that leaves the server is
//! removed from all bars.

use crate::player::PlayerId;
use crate::text::TextComponent;
use sandstone::protocol::packets::packet_parts::{BossBarFlags, BossBarUpdateAction};
use sandstone::protocol::packets::{BossBarPacket, Packet};
use slotmap::{SlotMap, new_key_type};
use std::collections::HashSet;
use uuid::Uuid;

/// The color of a boss bar. The sandstone type.
pub use sandstone::protocol::packets::packet_parts::BossBarColor;
/// The notches of a boss bar. The sandstone type.
pub use sandstone::protocol::packets::packet_parts::BossBarDivisions as BossBarStyle;

new_key_type! {
	/// The ID of a boss bar in `ctx.boss_bars`.
	pub struct BossBarId;
}

/// A boss bar and the players that see it.
#[derive(Debug, Clone)]
pub struct BossBar {
	title: TextComponent,
	progress: f32,
	color: BossBarColor,
	style: BossBarStyle,
	darken_sky: bool,
	dragon_music: bool,
	fog: bool,
	viewers: HashSet<PlayerId>,
}

impl BossBar {
	/// A full pink bar with no notches and no viewers.
	pub fn new(title: impl Into<TextComponent>) -> Self {
		Self {
			title: title.into(),
			progress: 1.0,
			color: BossBarColor::Pink,
			style: BossBarStyle::NoDivision,
			darken_sky: false,
			dragon_music: false,
			fog: false,
			viewers: HashSet::new(),
		}
	}

	pub fn color(mut self, color: BossBarColor) -> Self {
		self.color = color;
		self
	}

	pub fn style(mut self, style: BossBarStyle) -> Self {
		self.style = style;
		self
	}

	/// The progress, from 0 (empty) to 1 (full).
	pub fn progress(mut self, progress: f32) -> Self {
		self.set_progress(progress);
		self
	}

	pub fn get_title(&self) -> &TextComponent {
		&self.title
	}

	pub fn set_title(&mut self, title: impl Into<TextComponent>) {
		self.title = title.into();
	}

	pub fn get_progress(&self) -> f32 {
		self.progress
	}

	/// Set the progress, from 0 (empty) to 1 (full). Other values are clamped.
	pub fn set_progress(&mut self, progress: f32) {
		if progress.is_finite() {
			self.progress = progress.clamp(0.0, 1.0);
		}
	}

	pub fn get_color(&self) -> BossBarColor {
		self.color
	}

	pub fn set_color(&mut self, color: BossBarColor) {
		self.color = color;
	}

	pub fn get_style(&self) -> BossBarStyle {
		self.style
	}

	pub fn set_style(&mut self, style: BossBarStyle) {
		self.style = style;
	}

	/// Make the sky dark, like the wither.
	pub fn set_darken_sky(&mut self, on: bool) {
		self.darken_sky = on;
	}

	/// Play the music of the end boss.
	pub fn set_dragon_music(&mut self, on: bool) {
		self.dragon_music = on;
	}

	/// Add fog, like the wither and the end boss.
	pub fn set_fog(&mut self, on: bool) {
		self.fog = on;
	}

	pub fn add_viewer(&mut self, player: PlayerId) {
		self.viewers.insert(player);
	}

	pub fn remove_viewer(&mut self, player: PlayerId) {
		self.viewers.remove(&player);
	}

	pub fn has_viewer(&self, player: PlayerId) -> bool {
		self.viewers.contains(&player)
	}

	pub fn viewers(&self) -> impl Iterator<Item = PlayerId> + '_ {
		self.viewers.iter().copied()
	}

	pub fn clear_viewers(&mut self) {
		self.viewers.clear();
	}

	fn flags(&self) -> BossBarFlags {
		BossBarFlags::new(self.darken_sky, self.dragon_music, self.fog)
	}

	fn add_action(&self) -> BossBarUpdateAction {
		BossBarUpdateAction::Add {
			title: self.title.clone(),
			health: self.progress,
			color: self.color,
			division: self.style,
			flags: self.flags(),
		}
	}

	/// The actions that change `old` into `self`.
	fn update_actions(&self, old: &BossBar) -> Vec<BossBarUpdateAction> {
		let mut actions = Vec::new();
		if self.progress != old.progress {
			actions.push(BossBarUpdateAction::UpdateHealth {
				health: self.progress,
			});
		}
		if self.title != old.title {
			actions.push(BossBarUpdateAction::UpdateTitle {
				title: self.title.clone(),
			});
		}
		if self.color != old.color || self.style != old.style {
			actions.push(BossBarUpdateAction::UpdateStyle {
				color: self.color,
				dividers: self.style,
			});
		}
		if self.flags() != old.flags() {
			actions.push(BossBarUpdateAction::UpdateFlags {
				flags: self.flags(),
			});
		}
		actions
	}
}

#[derive(Debug)]
struct Entry {
	bar: BossBar,
	uuid: Uuid,
	/// What the viewers have (the viewers in it are the viewers that have the bar).
	sent: Option<BossBar>,
}

/// All boss bars. Use `ctx.boss_bars`.
#[derive(Debug, Default)]
pub struct BossBars {
	bars: SlotMap<BossBarId, Entry>,
	/// The bars that clients have and must remove, with the clients that have them.
	removed: Vec<(Uuid, HashSet<PlayerId>)>,
}

impl BossBars {
	pub fn add(&mut self, bar: BossBar) -> BossBarId {
		self.bars.insert(Entry {
			bar,
			uuid: Uuid::new_v4(),
			sent: None,
		})
	}

	pub fn get(&self, id: BossBarId) -> Option<&BossBar> {
		self.bars.get(id).map(|e| &e.bar)
	}

	/// Change a bar. The viewers get the changes at the end of the tick.
	pub fn get_mut(&mut self, id: BossBarId) -> Option<&mut BossBar> {
		self.bars.get_mut(id).map(|e| &mut e.bar)
	}

	/// Remove a bar. The viewers remove it at the end of the tick.
	pub fn remove(&mut self, id: BossBarId) -> Option<BossBar> {
		let entry = self.bars.remove(id)?;
		if let Some(sent) = entry.sent {
			self.removed.push((entry.uuid, sent.viewers));
		}
		Some(entry.bar)
	}

	pub fn iter(&self) -> impl Iterator<Item = (BossBarId, &BossBar)> {
		self.bars.iter().map(|(id, e)| (id, &e.bar))
	}

	/// The bars that a player sees.
	pub fn of_player(&self, player: PlayerId) -> impl Iterator<Item = BossBarId> + '_ {
		self.bars.iter().filter(move |(_, e)| e.bar.has_viewer(player)).map(|(id, _)| id)
	}

	/// Remove a player from all bars.
	pub fn remove_viewer(&mut self, player: PlayerId) {
		for entry in self.bars.values_mut() {
			entry.bar.viewers.remove(&player);
		}
	}

	/// The packets for each player: the changes since the last sync. `online` tells if a player
	/// is still online; the bars forget the players that are not.
	pub(crate) fn sync(&mut self, online: impl Fn(PlayerId) -> bool) -> Vec<(PlayerId, Packet)> {
		let mut out = Vec::new();
		let packet = |uuid: Uuid, action: BossBarUpdateAction| -> Packet { BossBarPacket::new(uuid, action).into() };
		for (uuid, viewers) in self.removed.drain(..) {
			out.extend(viewers.into_iter().filter(|v| online(*v)).map(|v| (v, packet(uuid, BossBarUpdateAction::Remove))));
		}
		for entry in self.bars.values_mut() {
			entry.bar.viewers.retain(|v| online(*v));
			let bar = &entry.bar;
			let uuid = entry.uuid;
			match &entry.sent {
				None => {
					out.extend(bar.viewers.iter().map(|v| (*v, packet(uuid, bar.add_action()))));
				}
				Some(sent) => {
					for v in sent.viewers.difference(&bar.viewers).filter(|v| online(**v)) {
						out.push((*v, packet(uuid, BossBarUpdateAction::Remove)));
					}
					let updates = bar.update_actions(sent);
					for v in &bar.viewers {
						if sent.viewers.contains(v) {
							out.extend(updates.iter().map(|a| (*v, packet(uuid, a.clone()))));
						} else {
							out.push((*v, packet(uuid, bar.add_action())));
						}
					}
				}
			}
			entry.sent = Some(bar.clone());
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use slotmap::KeyData;

	fn player(n: u64) -> PlayerId {
		PlayerId::from(KeyData::from_ffi(n | (1 << 32)))
	}

	fn action(p: &Packet) -> &BossBarUpdateAction {
		match p {
			Packet::BossBar(p) => &p.action,
			_ => panic!(),
		}
	}

	#[test]
	fn viewers_get_add_update_and_remove() {
		let (a, b) = (player(1), player(2));
		let mut bars = BossBars::default();
		let id = bars.add(BossBar::new("Bar"));
		bars.get_mut(id).unwrap().add_viewer(a);
		let out = bars.sync(|_| true);
		assert!(matches!(&out[..], [(p, packet)] if *p == a && matches!(action(packet), BossBarUpdateAction::Add { .. })));
		assert!(bars.sync(|_| true).is_empty());

		let bar = bars.get_mut(id).unwrap();
		bar.set_progress(0.5);
		bar.add_viewer(b);
		let out = bars.sync(|_| true);
		assert_eq!(out.len(), 2);
		assert!(
			out.iter()
				.any(|(p, packet)| *p == a && matches!(action(packet), BossBarUpdateAction::UpdateHealth { health } if *health == 0.5))
		);
		assert!(out.iter().any(|(p, packet)| *p == b && matches!(action(packet), BossBarUpdateAction::Add { .. })));

		bars.get_mut(id).unwrap().remove_viewer(a);
		let out = bars.sync(|_| true);
		assert!(matches!(&out[..], [(p, packet)] if *p == a && matches!(action(packet), BossBarUpdateAction::Remove)));

		bars.remove(id);
		let out = bars.sync(|_| true);
		assert!(matches!(&out[..], [(p, packet)] if *p == b && matches!(action(packet), BossBarUpdateAction::Remove)));
	}

	#[test]
	fn offline_viewers_are_forgotten() {
		let a = player(1);
		let mut bars = BossBars::default();
		let id = bars.add(BossBar::new("Bar"));
		bars.get_mut(id).unwrap().add_viewer(a);
		bars.sync(|_| true);
		assert!(bars.sync(|_| false).is_empty());
		assert!(!bars.get(id).unwrap().has_viewer(a));
	}

	#[test]
	fn progress_is_clamped() {
		let bar = BossBar::new("x").progress(2.0);
		assert_eq!(bar.get_progress(), 1.0);
	}
}
