//! A memory budget for decodes in flight (FR-FND-07).
//!
//! Decoding a photo needs a lot of memory compared with the thumbnail it
//! yields: a 24-megapixel JPEG decoded in full takes about 100 MB. Running one
//! decode per core would therefore cost around 800 MB on an 8-core Mac, more
//! than the whole app may use. Instead of guessing a worker count, every decode
//! first asks this budget for the bytes it expects to need and waits if the
//! decodes already running have used them up. Small photos run side by side at
//! full speed; huge ones queue.

use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

/// How many bytes of decode working memory may be in flight at once, by default.
/// Three quarters of the 500 MB browsing budget, counted in worst-case estimates (real use is
/// lower: 4:2:0 progressive JPEGs measure about half of their estimate); the rest is for the app itself, the
/// catalog and the threads' stacks.
pub const DEFAULT_DECODE_BUDGET_BYTES: u64 = 384 * 1024 * 1024;

/// Hands out permits for decode memory. Cheap to share between threads.
#[derive(Debug)]
pub struct MemoryBudget {
    limit: u64,
    in_use: Mutex<u64>,
    released: Condvar,
}

/// Holds bytes of a [`MemoryBudget`] until dropped.
#[derive(Debug)]
#[must_use = "the memory is returned to the budget as soon as the permit is dropped"]
pub struct Permit<'a> {
    budget: &'a MemoryBudget,
    bytes: u64,
}

impl MemoryBudget {
    /// A budget of `limit` bytes.
    #[must_use]
    pub const fn new(limit: u64) -> Self {
        Self {
            limit,
            in_use: Mutex::new(0),
            released: Condvar::new(),
        }
    }

    /// The budget every thumbnail decode in this process shares.
    #[must_use]
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<MemoryBudget> = OnceLock::new();
        SHARED.get_or_init(|| Self::new(DEFAULT_DECODE_BUDGET_BYTES))
    }

    /// The most bytes that may be in flight at once.
    #[must_use]
    pub const fn limit(&self) -> u64 {
        self.limit
    }

    /// Bytes currently held by permits.
    #[must_use]
    pub fn in_use(&self) -> u64 {
        *self.lock()
    }

    /// Waits until `bytes` fit in the budget, then reserves them. A request
    /// larger than the whole budget is admitted when nothing else is running
    /// (it would otherwise wait forever): it runs alone.
    pub fn acquire(&self, bytes: u64) -> Permit<'_> {
        let mut in_use = self.lock();
        while *in_use > 0 && in_use.saturating_add(bytes) > self.limit {
            in_use = self
                .released
                .wait(in_use)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *in_use = in_use.saturating_add(bytes);
        Permit {
            budget: self,
            bytes,
        }
    }

    fn lock(&self) -> MutexGuard<'_, u64> {
        // A panic elsewhere cannot leave the counter inconsistent: it is only
        // ever changed by one addition or subtraction.
        self.in_use.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut in_use = self.budget.lock();
        *in_use = in_use.saturating_sub(self.bytes);
        drop(in_use);
        self.budget.released.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use super::*;

    #[test]
    fn permits_add_up_and_are_returned_on_drop() {
        let budget = MemoryBudget::new(100);
        let a = budget.acquire(30);
        let b = budget.acquire(50);
        assert_eq!(budget.in_use(), 80);
        drop(a);
        assert_eq!(budget.in_use(), 50);
        drop(b);
        assert_eq!(budget.in_use(), 0);
    }

    #[test]
    fn a_request_bigger_than_the_budget_runs_alone_instead_of_waiting_forever() {
        let budget = MemoryBudget::new(10);
        let big = budget.acquire(1_000);
        assert_eq!(budget.in_use(), 1_000);
        drop(big);
        assert_eq!(budget.in_use(), 0);
    }

    #[test]
    fn decodes_never_hold_more_than_the_limit_together() {
        // Eight threads each want 40 of a 100 budget: at most two may run at once.
        let budget = MemoryBudget::new(100);
        let now = AtomicU64::new(0);
        let peak = AtomicU64::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let _permit = budget.acquire(40);
                    let held = now.fetch_add(40, Ordering::SeqCst) + 40;
                    peak.fetch_max(held, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(15));
                    now.fetch_sub(40, Ordering::SeqCst);
                });
            }
        });
        assert!(peak.load(Ordering::SeqCst) <= 100, "peak {peak:?}");
        assert_eq!(budget.in_use(), 0);
    }

    #[test]
    fn a_waiting_decode_starts_when_memory_is_freed() {
        let budget = MemoryBudget::new(100);
        let first = budget.acquire(80);
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                let _p = budget.acquire(80);
                budget.in_use()
            });
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(
                budget.in_use(),
                80,
                "the second request must still be waiting"
            );
            drop(first);
            assert_eq!(waiter.join().unwrap(), 80);
        });
    }
}
