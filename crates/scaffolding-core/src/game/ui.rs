//! The player UI in the game loop: the sync of the sidebars, the objectives, the teams, the boss
//! bars and the custom tab list entries at the end of the tick, the UI of a new player, sounds,
//! particles and dialogs.

use crate::entity::EntityRef;
use crate::event::{CustomClick, Event};
use crate::game::GameContext;
use crate::instance::InstanceId;
use crate::player::{PlayerId, Vec3};
use crate::ui::dialog::{DialogResponse, OpenDialog};
use crate::ui::{Dialog, ParticleEffect, Sound};
use sandstone::protocol::packets::{ClearDialogPacket, ShowDialogPacket};
use sandstone::protocol_types::datatypes::internal_types::IDorX;
use sandstone::protocol_types::datatypes::nbt::NbtCompound;

fn distance_sq(a: Vec3, b: Vec3) -> f64 {
	let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
	dx * dx + dy * dy + dz * dz
}

impl GameContext {
	/// Send the UI changes of this tick to the clients.
	pub(crate) fn sync_ui(&mut self) {
		// Teams first: a score holder can be a team member.
		let mut global = self.teams.sync();
		global.extend(self.scoreboard.sync());
		global.extend(self.tab_list.sync());
		if !global.is_empty() {
			for player in self.players.values() {
				for packet in &global {
					player.connection.send(packet.clone());
				}
			}
		}

		let players = &self.players;
		for (viewer, packet) in self.boss_bars.sync(|id| players.contains(id)) {
			if let Some(player) = self.players.get(viewer) {
				player.connection.send(packet);
			}
		}

		for (_, player) in self.players.iter_mut() {
			for packet in player.sidebars.sync() {
				player.connection.send(packet);
			}
		}
	}

	/// Send the teams, the objectives and the custom tab list entries to a new player.
	pub(crate) fn send_ui_join(&self, id: PlayerId) {
		let Some(player) = self.players.get(id) else { return };
		for packet in self.teams.full().into_iter().chain(self.scoreboard.full()).chain(self.tab_list.full()) {
			player.connection.send(packet);
		}
	}

	/// Play a sound at a position, for the players in the instance that can hear it (16 blocks
	/// for a volume of 1).
	pub fn play_sound(&self, instance: InstanceId, position: Vec3, sound: &Sound) {
		let Some(packet) = sound.at(position) else { return };
		let range = sound.audible_distance();
		for player in self.players.in_instance(instance) {
			if distance_sq(player.position, position) <= range * range {
				player.connection.send(packet.clone());
			}
		}
	}

	/// Play a sound from a player or an entity, for the players that see it and the player
	/// itself. The sound moves with it.
	pub fn play_sound_from(&self, source: impl Into<EntityRef>, sound: &Sound) {
		let source = source.into();
		let Some(tracked) = self.tracked(source) else { return };
		let Some(packet) = sound.from_entity(tracked.network_id) else { return };
		for player in self.players.values() {
			if player.can_see(source) || source == EntityRef::Player(player.id) {
				player.connection.send(packet.clone());
			}
		}
	}

	/// Show particles to the players in the instance near the position (32 blocks, or 512 with
	/// `force`).
	pub fn spawn_particle(&self, instance: InstanceId, position: Vec3, effect: &ParticleEffect) {
		let packet = effect.packet(position);
		let range = effect.view_distance();
		for player in self.players.in_instance(instance) {
			if distance_sq(player.position, position) <= range * range {
				player.connection.send(packet.clone());
			}
		}
	}

	/// Show a dialog to a player. It replaces the dialog that the player has open, and the
	/// handlers of the old dialog.
	pub fn show_dialog(&mut self, player: PlayerId, dialog: Dialog) {
		let Some(p) = self.players.get_mut(player) else { return };
		p.dialog_count += 1;
		let (dialog, handlers) = dialog.build(&format!("scaffolding:dialog/{}", p.dialog_count));
		p.dialog = (!handlers.is_empty()).then_some(OpenDialog {
			handlers,
		});
		p.connection.send(ShowDialogPacket::new(IDorX::Inline(Box::new(dialog))));
	}

	/// Close the dialog that a player has open. Its handlers do not run.
	pub fn close_dialog(&mut self, player: PlayerId) {
		let Some(p) = self.players.get_mut(player) else { return };
		p.dialog = None;
		p.connection.send(ClearDialogPacket::new());
	}

	/// Fire `CustomClick`, then run the dialog handler of the click, if the dialog that the
	/// player has open has one.
	pub(crate) fn handle_custom_click(&mut self, player: PlayerId, instance: InstanceId, id: String, payload: NbtCompound) {
		let mut event = CustomClick::new(player, instance, id, payload);
		self.fire(&mut event);
		if event.is_cancelled() {
			return;
		}
		let Some(p) = self.players.get_mut(player) else { return };
		let Some(open) = &mut p.dialog else { return };
		let Some(handler) = open.handlers.remove(&event.id) else { return };
		// The client closes the dialog after a click, so the other buttons cannot be clicked.
		p.dialog = None;
		handler(
			self,
			DialogResponse {
				player,
				values: event.payload,
			},
		);
	}
}

#[cfg(test)]
mod tests {
	use crate::game::tests::{count, packets, setup};
	use crate::ui::{BossBar, Button, Dialog, DisplaySlot, Input, Objective, Sidebar, Team};
	use sandstone::protocol::packets::{CustomClickActionPacket, Packet};
	use sandstone::protocol_types::datatypes::nbt::NbtCompound;
	use sandstone::protocol_types::datatypes::var_types::VarInt;
	use std::sync::{Arc, Mutex};

	#[test]
	fn sync_sends_ui_changes_at_the_end_of_the_tick() {
		let (mut ctx, player, _, mut rx) = setup(1);
		packets(&mut rx);
		ctx.teams.add("red", Team::new());
		ctx.teams.add_member("red", "Tester");
		ctx.scoreboard.add("kills", Objective::new("Kills")).set_score("Tester", 1);
		ctx.scoreboard.set_display(DisplaySlot::List, Some("kills"));
		let bar = ctx.boss_bars.add(BossBar::new("Bar"));
		ctx.boss_bars.get_mut(bar).unwrap().add_viewer(player);
		ctx.players.get_mut(player).unwrap().sidebars_mut().set("game", Sidebar::new("Game").line("a"));
		assert!(packets(&mut rx).is_empty(), "nothing before the end of the tick");

		ctx.tick += 1;
		ctx.run_tick();
		let sent = packets(&mut rx);
		assert_eq!(count(&sent, |p| matches!(p, Packet::UpdateTeams(_))), 1);
		assert_eq!(count(&sent, |p| matches!(p, Packet::BossBar(_))), 1);
		assert_eq!(count(&sent, |p| matches!(p, Packet::DisplayObjective(_))), 2);
		assert_eq!(count(&sent, |p| matches!(p, Packet::UpdateScore(_))), 2);

		ctx.tick += 1;
		ctx.run_tick();
		let sent = packets(&mut rx);
		assert_eq!(
			count(&sent, |p| matches!(p, Packet::UpdateScore(_) | Packet::BossBar(_) | Packet::UpdateTeams(_))),
			0,
			"no change, no packets"
		);
	}

	#[test]
	fn new_player_gets_teams_and_objectives() {
		let (mut ctx, player, _, mut rx) = setup(1);
		ctx.teams.add("red", Team::new());
		ctx.scoreboard.add("kills", Objective::new("Kills"));
		ctx.sync_ui();
		packets(&mut rx);
		ctx.send_ui_join(player);
		let sent = packets(&mut rx);
		assert!(matches!(&sent[..], [Packet::UpdateTeams(_), Packet::UpdateObjectives(_)]));
	}

	#[test]
	fn dialog_handler_gets_the_input_values() {
		let (mut ctx, player, _, mut rx) = setup(1);
		let got = Arc::new(Mutex::new(None));
		let got2 = got.clone();
		let dialog = Dialog::notice(
			"Name",
			Button::new("OK").on_click(move |_, response| {
				*got2.lock().unwrap() = response.text("name").map(str::to_string);
			}),
		)
		.input(Input::text("name", "Name"));
		packets(&mut rx);
		ctx.show_dialog(player, dialog);
		assert!(matches!(&packets(&mut rx)[..], [Packet::ShowDialog(_)]));

		let mut payload = NbtCompound::new_no_name();
		payload.add("name", "Steve");
		let click = |payload: NbtCompound| Packet::CustomClickAction(CustomClickActionPacket::new("scaffolding:dialog/1/0".parse().unwrap(), VarInt(0), payload));
		ctx.handle_packet(player, click(payload.clone()));
		assert_eq!(got.lock().unwrap().as_deref(), Some("Steve"));

		// A second click does nothing: the handler ran once.
		*got.lock().unwrap() = None;
		ctx.handle_packet(player, click(payload));
		assert_eq!(*got.lock().unwrap(), None);
	}
}
