//! Runs the analysis engine on untrusted source with hard limits.
//!
//! The engine is `sanctifier_wasm::scan_native`, the same code path the web
//! app runs in the browser, so hosted and in-browser results are identical.
//!
//! Defences, in order:
//! 1. size cap (the site uses the same 250 KB cap);
//! 2. nesting-depth pre-check, because a stack overflow in the parser aborts
//!    the whole process and cannot be caught;
//! 3. a dedicated thread with a large stack, run under `catch_unwind`
//!    (the `api` cargo profile sets `panic = "unwind"`);
//! 4. a wall-clock timeout, plus a concurrency limit so stuck runs can't pile up.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sanctifier_wasm::ScanReport;
use tokio::sync::{oneshot, Semaphore};

pub const MAX_SOURCE_BYTES: usize = 250 * 1024;
pub const MAX_NESTING_DEPTH: usize = 256;
const ANALYSIS_STACK_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug)]
pub enum EngineError {
    Empty,
    TooLarge(usize),
    TooDeep(usize),
    Rejected(String),
    Busy,
    Timeout,
    Panicked,
}

pub struct Engine {
    permits: Arc<Semaphore>,
    timeout: Duration,
    /// Runs that timed out but whose thread is still alive. Threads can't be
    /// killed, so /health reports unhealthy above a threshold and the platform
    /// restarts the service.
    stuck: Arc<AtomicUsize>,
}

impl Engine {
    pub fn new(max_concurrent: usize, timeout: Duration) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(max_concurrent.max(1))),
            timeout,
            stuck: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn stuck_runs(&self) -> usize {
        self.stuck.load(Ordering::Relaxed)
    }

    pub async fn scan(&self, source: String) -> Result<ScanReport, EngineError> {
        precheck(&source)?;
        let permit = self
            .permits
            .clone()
            .try_acquire_owned()
            .map_err(|_| EngineError::Busy)?;

        let (tx, rx) = oneshot::channel();
        let stuck = self.stuck.clone();
        std::thread::Builder::new()
            .name("scan".into())
            .stack_size(ANALYSIS_STACK_BYTES)
            .spawn(move || {
                let out = catch_unwind(AssertUnwindSafe(|| sanctifier_wasm::scan_native(&source)));
                // If the receiver is gone the request timed out; this run is no longer stuck.
                if tx.send(out).is_err() {
                    stuck.fetch_sub(1, Ordering::Relaxed);
                }
                drop(permit);
            })
            .map_err(|_| EngineError::Busy)?;

        match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(Ok(Ok(report)))) => Ok(report),
            Ok(Ok(Ok(Err(e)))) => Err(EngineError::Rejected(e.message)),
            Ok(Ok(Err(_panic))) => Err(EngineError::Panicked),
            Ok(Err(_closed)) => Err(EngineError::Panicked),
            Err(_elapsed) => {
                self.stuck.fetch_add(1, Ordering::Relaxed);
                Err(EngineError::Timeout)
            }
        }
    }
}

/// Cheap checks that run before any parsing.
pub fn precheck(source: &str) -> Result<(), EngineError> {
    if source.trim().is_empty() {
        return Err(EngineError::Empty);
    }
    if source.len() > MAX_SOURCE_BYTES {
        return Err(EngineError::TooLarge(source.len()));
    }
    let depth = max_nesting(source);
    if depth > MAX_NESTING_DEPTH {
        return Err(EngineError::TooDeep(depth));
    }
    Ok(())
}

/// Maximum bracket nesting, ignoring brackets inside string/char literals and
/// comments well enough for a safety bound (over-counting only makes it stricter).
fn max_nesting(source: &str) -> usize {
    let (mut depth, mut max) = (0usize, 0usize);
    let mut chars = source.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '(' | '[' | '{' => {
                depth += 1;
                max = max.max(depth);
            }
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_large_and_deep() {
        assert!(matches!(precheck("   "), Err(EngineError::Empty)));
        assert!(matches!(
            precheck(&"a".repeat(MAX_SOURCE_BYTES + 1)),
            Err(EngineError::TooLarge(_))
        ));
        let deep = format!("fn f() {{ {} }}", "(".repeat(MAX_NESTING_DEPTH + 5));
        assert!(matches!(precheck(&deep), Err(EngineError::TooDeep(_))));
    }

    #[test]
    fn ignores_brackets_in_strings_and_comments() {
        let src = format!(
            "fn f() {{ let s = \"{}\"; // {}\n }}",
            "(".repeat(400),
            "[".repeat(400)
        );
        assert!(precheck(&src).is_ok());
    }
}
