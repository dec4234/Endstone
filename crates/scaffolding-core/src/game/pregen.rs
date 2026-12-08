//! Pre-generation uses the chunk workers at a lower priority than player requests, and persists
//! one bounded batch at a time.

use crate::command::{CommandResult, CommandSender};
use crate::game::GameContext;
use crate::game::chunk_workers::Priority;
use crate::instance::InstanceId;
use crate::instance::chunk::ChunkPos;
use crate::instance::dimension::DimensionType;

const BATCH_SIZE: usize = 32;

pub(super) struct Pregen {
	instance: InstanceId,
	sender: CommandSender,
	corner: ChunkPos,
	width: usize,
	completed: usize,
	failed: usize,
	batch: Vec<ChunkPos>,
	saving: bool,
	last_report: u64,
}

impl Pregen {
	pub(super) fn kept_chunks(&self) -> (InstanceId, &[ChunkPos]) {
		(self.instance, &self.batch)
	}

	fn total(&self) -> usize {
		self.width * self.width
	}

	fn fill_batch(&mut self) {
		let end = (self.completed + BATCH_SIZE).min(self.total());
		self.batch = (self.completed..end)
			.map(|i| ChunkPos::new(self.corner.x + (i % self.width) as i32, self.corner.z + (i / self.width) as i32))
			.collect();
	}
}

impl GameContext {
	pub(crate) fn start_pregen(&mut self, sender: CommandSender, radius: i32) -> CommandResult {
		if self.pregen.is_some() {
			return Err("Pre-generation is already running".into());
		}
		if !self.config.chunks.use_workers() {
			return Err("Pre-generation requires chunk workers".into());
		}
		let (id, center) = match sender {
			CommandSender::Player(id) => {
				let player = self.players.get(id).ok_or("The player is not online")?;
				let position = player.position;
				(player.instance, ChunkPos::of_block(position.x.floor() as i32, position.z.floor() as i32))
			}
			CommandSender::Console | CommandSender::Remote(_) => {
				let (id, instance) = self
					.instances
					.iter()
					.find(|(_, i)| i.dimension_type.name == DimensionType::OVERWORLD.name)
					.or_else(|| self.instances.iter().next())
					.ok_or("There is no instance")?;
				(id, ChunkPos::of_block(instance.spawn.x, instance.spawn.z))
			}
		};
		let instance = self.instances.get(id).ok_or("The instance was removed")?;
		if !instance.can_save() {
			return Err("Pre-generation requires an instance with saving enabled".into());
		}
		let mut job = Pregen {
			instance: id,
			sender,
			corner: ChunkPos::new(center.x - radius, center.z - radius),
			width: (radius * 2 + 1) as usize,
			completed: 0,
			failed: 0,
			batch: Vec::new(),
			saving: false,
			last_report: self.tick,
		};
		job.fill_batch();
		self.report_pregen(
			sender,
			format!("Pre-generating {} chunks in {} around chunk ({}, {})", job.total(), instance.dimension_key.as_str(), center.x, center.z),
		);
		self.pregen = Some(job);
		Ok(())
	}

	pub(super) fn tick_pregen(&mut self) {
		let Some(job) = &self.pregen else { return };
		if job.saving {
			return;
		}
		let id = job.instance;
		if !self.instances.get(id).is_some_and(|i| i.can_save()) {
			self.stop_pregen("the instance was removed or saving was disabled");
			return;
		}
		if !self.config.chunks.use_workers() {
			self.stop_pregen("chunk workers were disabled");
			return;
		}
		if !self.start_chunk_workers() {
			self.stop_pregen("chunk workers could not start");
			return;
		}
		let Some(positions) = self.pregen.as_ref().map(|job| job.batch.clone()) else { return };
		let mut ready = true;
		for &pos in &positions {
			ready &= self.request_chunk(id, pos, true, Priority::Pregen);
		}
		let Some(instance) = self.instances.get(id) else { return };
		if !ready || positions.iter().any(|&pos| instance.has_pending_save(pos)) {
			return;
		}
		let blocked = positions.iter().filter(|&&pos| instance.chunk(pos).is_some_and(|c| c.save_blocked())).count();
		if let Some(job) = &mut self.pregen {
			job.failed += blocked;
			job.saving = true;
		}
		self.restore_chunk_entities();
		self.spawn_generated_entities();
		self.snapshot_entities_at(id, &positions);
		if let Some(batch) = self.instances.get_mut(id).and_then(|instance| instance.take_pregen_save(&positions)) {
			self.save_pregen(id, batch);
		} else {
			self.finish_pregen_batch(id, 0);
		}
	}

	pub(super) fn finish_pregen_batch(&mut self, id: InstanceId, failed: usize) {
		let Some(job) = self.pregen.as_mut().filter(|job| job.instance == id) else { return };
		job.completed += job.batch.len();
		job.failed += failed;
		job.saving = false;
		let elapsed = self.tick.saturating_sub(job.last_report);
		let done = job.completed == job.total();
		if done || elapsed >= u64::from(self.config.tps) * 5 {
			job.last_report = self.tick;
			let (sender, total, completed, failed) = (job.sender, job.total(), job.completed, job.failed);
			if done {
				self.pregen = None;
				self.report_pregen(
					sender,
					format!("Pre-generation complete. {} of {total} chunks saved or already on disk. {failed} failed.", total - failed),
				);
				return;
			}
			self.report_pregen(sender, format!("Pre-generation checked {completed}/{total} chunks. {failed} failed."));
		}
		if let Some(job) = &mut self.pregen {
			job.fill_batch();
		}
	}

	pub(super) fn fail_pregen_load(&mut self, id: InstanceId, pos: ChunkPos) {
		if self.pregen.as_ref().is_some_and(|job| !job.saving && job.instance == id && job.batch.contains(&pos)) {
			self.stop_pregen("a chunk worker failed");
		}
	}

	fn stop_pregen(&mut self, reason: &str) {
		if let Some(job) = self.pregen.take() {
			self.report_pregen(job.sender, format!("Pre-generation stopped after {}/{} chunks because {reason}.", job.completed, job.total()));
		}
	}

	fn report_pregen(&self, sender: CommandSender, text: String) {
		if sender != CommandSender::Console {
			self.send_to(CommandSender::Console, text.clone());
		}
		self.send_to(sender, text);
	}
}
