//! Timing and performance measurement utilities.

use std::time::{Duration, Instant};

/// CPU statistics and timing information.
#[derive(Debug, Clone)]
pub struct CpuStats {
    start_time: Instant,
    elapsed: Duration,
}

impl CpuStats {
    /// Create a new CPU stats tracker.
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            elapsed: Duration::ZERO,
        }
    }

    /// Get the elapsed time since creation.
    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed() + self.elapsed
    }

    /// Reset the timer.
    pub fn reset(&mut self) {
        self.start_time = Instant::now();
        self.elapsed = Duration::ZERO;
    }

    /// Get elapsed time in seconds.
    pub fn elapsed_secs(&self) -> f64 {
        self.elapsed().as_secs_f64()
    }

    /// Get elapsed time in milliseconds.
    pub fn elapsed_millis(&self) -> u128 {
        self.elapsed().as_millis()
    }
}

impl Default for CpuStats {
    fn default() -> Self {
        Self::new()
    }
}

/// A simple timer for measuring operation duration.
#[derive(Debug)]
pub struct Timer {
    start: Instant,
    label: Option<String>,
}

impl Timer {
    /// Create a new timer.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            label: None,
        }
    }

    /// Create a new timer with a label.
    pub fn with_label(label: impl Into<String>) -> Self {
        Self {
            start: Instant::now(),
            label: Some(label.into()),
        }
    }

    /// Get the elapsed time.
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Stop the timer and print the elapsed time.
    pub fn stop(self) -> Duration {
        let elapsed = self.elapsed();
        if let Some(label) = self.label {
            println!("{}: {:?}", label, elapsed);
        } else {
            println!("Elapsed: {:?}", elapsed);
        }
        elapsed
    }

    /// Reset the timer.
    pub fn reset(&mut self) {
        self.start = Instant::now();
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_cpu_stats() {
        let stats = CpuStats::new();
        thread::sleep(Duration::from_millis(10));
        assert!(stats.elapsed() >= Duration::from_millis(10));
    }

    #[test]
    fn test_timer() {
        let timer = Timer::new();
        thread::sleep(Duration::from_millis(10));
        assert!(timer.elapsed() >= Duration::from_millis(10));
    }

    #[test]
    fn test_timer_reset() {
        let mut timer = Timer::new();
        thread::sleep(Duration::from_millis(10));
        timer.reset();
        assert!(timer.elapsed() < Duration::from_millis(5));
    }
}
