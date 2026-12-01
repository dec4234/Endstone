//! Titles: a large text and a subtitle at the middle of the screen. Show one with
//! `Player::show_title`.

use crate::text::TextComponent;
use sandstone::protocol::packets::{Packet, SetSubtitleTextPacket, SetTitleAnimationTimesPacket, SetTitleTextPacket};

/// The fade times of a title, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleTimes {
	pub fade_in: u32,
	pub stay: u32,
	pub fade_out: u32,
}

impl TitleTimes {
	pub const fn new(fade_in: u32, stay: u32, fade_out: u32) -> Self {
		Self {
			fade_in,
			stay,
			fade_out,
		}
	}
}

impl Default for TitleTimes {
	/// The vanilla times: 10, 70 and 20 ticks.
	fn default() -> Self {
		Self::new(10, 70, 20)
	}
}

/// A title, an optional subtitle and optional fade times.
#[derive(Debug, Clone, PartialEq)]
pub struct Title {
	pub title: TextComponent,
	pub subtitle: Option<TextComponent>,
	/// `None` keeps the times that the client has (the vanilla times at first).
	pub times: Option<TitleTimes>,
}

impl Title {
	pub fn new(title: impl Into<TextComponent>) -> Self {
		Self {
			title: title.into(),
			subtitle: None,
			times: None,
		}
	}

	pub fn subtitle(mut self, subtitle: impl Into<TextComponent>) -> Self {
		self.subtitle = Some(subtitle.into());
		self
	}

	/// The fade in, stay and fade out times, in ticks.
	pub fn times(mut self, fade_in: u32, stay: u32, fade_out: u32) -> Self {
		self.times = Some(TitleTimes::new(fade_in, stay, fade_out));
		self
	}

	/// The packets in the order that the client needs: the client shows the title when it gets
	/// the title text, so the times and the subtitle come first.
	pub(crate) fn packets(&self) -> Vec<Packet> {
		let mut out = Vec::new();
		if let Some(t) = self.times {
			let ticks = |v: u32| v.min(i32::MAX as u32) as i32;
			out.push(SetTitleAnimationTimesPacket::new(ticks(t.fade_in), ticks(t.stay), ticks(t.fade_out)).into());
		}
		if let Some(subtitle) = &self.subtitle {
			out.push(SetSubtitleTextPacket::new(subtitle.clone()).into());
		}
		out.push(SetTitleTextPacket::new(self.title.clone()).into());
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn title_text_comes_last() {
		let packets = Title::new("A").subtitle("B").times(1, 2, 3).packets();
		assert!(matches!(&packets[..], [Packet::SetTitleAnimationTimes(_), Packet::SetSubtitleText(_), Packet::SetTitleText(_)]));
		assert_eq!(Title::new("A").packets().len(), 1);
	}
}
