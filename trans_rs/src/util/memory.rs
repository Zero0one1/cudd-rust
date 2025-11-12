//! Memory tracking and allocation utilities.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Tracks memory allocation statistics.
#[derive(Debug)]
pub struct MemoryTracker {
    allocated: AtomicUsize,
    peak_allocated: AtomicUsize,
    allocations: AtomicUsize,
    deallocations: AtomicUsize,
}

impl MemoryTracker {
    /// Create a new memory tracker.
    pub fn new() -> Self {
        Self {
            allocated: AtomicUsize::new(0),
            peak_allocated: AtomicUsize::new(0),
            allocations: AtomicUsize::new(0),
            deallocations: AtomicUsize::new(0),
        }
    }

    /// Record an allocation of the given size.
    pub fn record_alloc(&self, size: usize) {
        let current = self.allocated.fetch_add(size, Ordering::Relaxed) + size;
        self.allocations.fetch_add(1, Ordering::Relaxed);

        // Update peak if necessary
        let mut peak = self.peak_allocated.load(Ordering::Relaxed);
        while current > peak {
            match self.peak_allocated.compare_exchange_weak(
                peak,
                current,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(new_peak) => peak = new_peak,
            }
        }
    }

    /// Record a deallocation of the given size.
    pub fn record_dealloc(&self, size: usize) {
        self.allocated.fetch_sub(size, Ordering::Relaxed);
        self.deallocations.fetch_add(1, Ordering::Relaxed);
    }

    /// Get the current allocated memory in bytes.
    pub fn current_usage(&self) -> usize {
        self.allocated.load(Ordering::Relaxed)
    }

    /// Get the peak allocated memory in bytes.
    pub fn peak_usage(&self) -> usize {
        self.peak_allocated.load(Ordering::Relaxed)
    }

    /// Get the number of allocations.
    pub fn allocation_count(&self) -> usize {
        self.allocations.load(Ordering::Relaxed)
    }

    /// Get the number of deallocations.
    pub fn deallocation_count(&self) -> usize {
        self.deallocations.load(Ordering::Relaxed)
    }

    /// Reset all statistics.
    pub fn reset(&self) {
        self.allocated.store(0, Ordering::Relaxed);
        self.peak_allocated.store(0, Ordering::Relaxed);
        self.allocations.store(0, Ordering::Relaxed);
        self.deallocations.store(0, Ordering::Relaxed);
    }

    /// Get a snapshot of current statistics.
    pub fn snapshot(&self) -> MemorySnapshot {
        MemorySnapshot {
            current: self.current_usage(),
            peak: self.peak_usage(),
            allocations: self.allocation_count(),
            deallocations: self.deallocation_count(),
        }
    }
}

impl Default for MemoryTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// A snapshot of memory statistics at a point in time.
#[derive(Debug, Clone, Copy)]
pub struct MemorySnapshot {
    /// Current allocated memory
    pub current: usize,
    /// Peak allocated memory
    pub peak: usize,
    /// Number of allocations
    pub allocations: usize,
    /// Number of deallocations
    pub deallocations: usize,
}

impl MemorySnapshot {
    /// Get the net allocation count.
    pub fn net_allocations(&self) -> isize {
        self.allocations as isize - self.deallocations as isize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_tracker() {
        let tracker = MemoryTracker::new();
        assert_eq!(tracker.current_usage(), 0);
        assert_eq!(tracker.peak_usage(), 0);

        tracker.record_alloc(100);
        assert_eq!(tracker.current_usage(), 100);
        assert_eq!(tracker.peak_usage(), 100);

        tracker.record_alloc(50);
        assert_eq!(tracker.current_usage(), 150);
        assert_eq!(tracker.peak_usage(), 150);

        tracker.record_dealloc(100);
        assert_eq!(tracker.current_usage(), 50);
        assert_eq!(tracker.peak_usage(), 150); // Peak should not decrease
    }

    #[test]
    fn test_snapshot() {
        let tracker = MemoryTracker::new();
        tracker.record_alloc(100);
        tracker.record_alloc(50);

        let snapshot = tracker.snapshot();
        assert_eq!(snapshot.current, 150);
        assert_eq!(snapshot.allocations, 2);
        assert_eq!(snapshot.deallocations, 0);
    }
}
