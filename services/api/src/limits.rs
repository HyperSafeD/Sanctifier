//! In-memory fixed-window rate limiter (one replica) and the daily caller hash.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub struct RateLimiter {
    limit: u32,
    window: Duration,
    hits: Mutex<HashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    pub fn per_minute(limit: u32) -> Self {
        Self {
            limit: limit.max(1),
            window: Duration::from_secs(60),
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// Ok if the call is allowed, else the seconds to wait.
    pub fn check(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(|p| p.into_inner());
        if hits.len() > 50_000 {
            hits.retain(|_, (start, _)| now.duration_since(*start) < self.window);
        }
        let entry = hits.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        if entry.1 >= self.limit {
            let wait = self.window.saturating_sub(now.duration_since(entry.0));
            return Err(wait.as_secs().max(1));
        }
        entry.1 += 1;
        Ok(())
    }
}

/// sha256(sha256(salt || utc_date) || ip): stable within a UTC day, unlinkable
/// across days, and not reversible without the secret salt.
pub fn caller_hash(salt: &str, ip: &str) -> String {
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let daily = Sha256::digest([salt.as_bytes(), day.as_bytes()].concat());
    hex::encode(Sha256::digest([&daily[..], ip.as_bytes()].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_per_key() {
        let l = RateLimiter::per_minute(2);
        assert!(l.check("a").is_ok());
        assert!(l.check("a").is_ok());
        assert!(l.check("a").is_err());
        assert!(l.check("b").is_ok());
    }

    #[test]
    fn hash_hides_ip_and_depends_on_salt() {
        let h = caller_hash("s1", "203.0.113.9");
        assert_eq!(h.len(), 64);
        assert!(!h.contains("203"));
        assert_ne!(h, caller_hash("s2", "203.0.113.9"));
        assert_eq!(h, caller_hash("s1", "203.0.113.9"));
    }
}
