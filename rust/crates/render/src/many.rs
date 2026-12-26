//! Shares independent work between threads and keeps its order.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Layout calls itself for nested groups, so threads get as much room as the
/// main one.
const STACK: usize = 8 << 20;

/// Runs `job` for 0 to `count` and gives the answers in that order, whichever
/// finished first. A browser has one thread, and so does a job of one.
pub fn many<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let cores = if cfg!(target_family = "wasm") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()) };
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(count));
    let work = || {
        let mut mine = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= count {
                break;
            }
            mine.push((i, job(i)));
        }
        done.lock().unwrap_or_else(|e| e.into_inner()).append(&mut mine);
    };
    std::thread::scope(|s| {
        for _ in 1..cores.min(count) {
            // Without another thread the work still gets done on this one.
            let _ = std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, work);
        }
        work();
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

#[cfg(test)]
mod tests {
    use super::many;

    #[test]
    fn answers_keep_their_order() {
        let slow_first = |i: usize| {
            std::thread::sleep(std::time::Duration::from_micros(200 - 2 * i as u64));
            i * i
        };
        assert_eq!(many(100, slow_first), (0..100).map(|i| i * i).collect::<Vec<_>>());
        assert!(many(0, |i| i).is_empty());
    }
}
