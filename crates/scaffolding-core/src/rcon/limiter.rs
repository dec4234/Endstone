//! Blocks an IP address after too many wrong RCON passwords.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Keep at most this many addresses. Older entries go first.
const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Clone, Copy)]
struct Entry {
	failures: u32,
	last_failure: Instant,
	blocked_until: Option<Instant>,
}

#[derive(Debug)]
pub(crate) struct LoginLimiter {
	/// 0 turns the limit off.
	max_failures: u32,
	block: Duration,
	entries: Mutex<HashMap<IpAddr, Entry>>,
}

impl LoginLimiter {
	pub(crate) fn new(max_failures: u32, block: Duration) -> Self {
		Self {
			max_failures,
			block,
			entries: Mutex::new(HashMap::new()),
		}
	}

	/// True if the address is blocked now.
	pub(crate) fn is_blocked(&self, ip: IpAddr, now: Instant) -> bool {
		let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
		entries.get(&ip).and_then(|e| e.blocked_until).is_some_and(|until| now < until)
	}

	/// Count a wrong password. Returns true if this blocks the address.
	pub(crate) fn record_failure(&self, ip: IpAddr, now: Instant) -> bool {
		if self.max_failures == 0 {
			return false;
		}
		let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
		let block = self.block;
		entries.retain(|_, e| e.blocked_until.is_some_and(|until| now < until) || now.saturating_duration_since(e.last_failure) < block);
		if entries.len() >= MAX_ENTRIES && !entries.contains_key(&ip) {
			// Remove the oldest entry that is not blocked.
			let oldest = entries.iter().filter(|(_, e)| e.blocked_until.is_none()).min_by_key(|(_, e)| e.last_failure).map(|(ip, _)| *ip);
			if let Some(oldest) = oldest {
				entries.remove(&oldest);
			}
		}
		let entry = entries.entry(ip).or_insert(Entry {
			failures: 0,
			last_failure: now,
			blocked_until: None,
		});
		if entry.blocked_until.is_some_and(|until| now >= until) {
			entry.blocked_until = None;
			entry.failures = 0;
		}
		entry.failures = entry.failures.saturating_add(1);
		entry.last_failure = now;
		if entry.failures >= self.max_failures {
			entry.failures = 0;
			entry.blocked_until = Some(now + block);
			return true;
		}
		false
	}

	/// A correct password resets the count of the address.
	pub(crate) fn record_success(&self, ip: IpAddr) {
		let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
		if entries.get(&ip).is_some_and(|e| e.blocked_until.is_none()) {
			entries.remove(&ip);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::net::Ipv4Addr;

	const IP: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
	const OTHER: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));

	#[test]
	fn five_failures_block_for_a_time() {
		let limiter = LoginLimiter::new(5, Duration::from_secs(60));
		let start = Instant::now();
		for _ in 0..4 {
			assert!(!limiter.record_failure(IP, start));
		}
		assert!(!limiter.is_blocked(IP, start));
		assert!(limiter.record_failure(IP, start));
		assert!(limiter.is_blocked(IP, start));
		assert!(!limiter.is_blocked(OTHER, start));
		assert!(limiter.is_blocked(IP, start + Duration::from_secs(59)));
		assert!(!limiter.is_blocked(IP, start + Duration::from_secs(60)));
		// After the block, the count starts again.
		assert!(!limiter.record_failure(IP, start + Duration::from_secs(61)));
	}

	#[test]
	fn success_and_time_reset_the_count() {
		let limiter = LoginLimiter::new(2, Duration::from_secs(60));
		let start = Instant::now();
		assert!(!limiter.record_failure(IP, start));
		limiter.record_success(IP);
		assert!(!limiter.record_failure(IP, start));
		// The old failure is forgotten after the block time.
		assert!(!limiter.record_failure(IP, start + Duration::from_secs(120)));
		assert!(limiter.record_failure(IP, start + Duration::from_secs(121)));
	}

	#[test]
	fn zero_turns_the_limit_off() {
		let limiter = LoginLimiter::new(0, Duration::from_secs(60));
		let now = Instant::now();
		for _ in 0..100 {
			assert!(!limiter.record_failure(IP, now));
		}
		assert!(!limiter.is_blocked(IP, now));
	}
}
