//! Shared async token-bucket bandwidth limiter for parallel transfers.

use crate::control::TransferControl;
use fery_core::Result;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::{Instant, sleep};

const MIN_BURST_BYTES: u64 = 64 * 1024;

#[derive(Debug)]
struct BucketState {
    tokens: f64,
    last_refill: Instant,
}

/// Aggregate token-bucket rate limiter shared across concurrent transfer workers.
#[derive(Debug)]
pub struct BandwidthLimiter {
    rate_bps: f64,
    burst: f64,
    state: Mutex<BucketState>,
}

impl BandwidthLimiter {
    /// Construct a limiter capped at `bytes_per_sec`, or `None` when unlimited (`0`).
    pub fn from_option(bytes_per_sec: Option<u64>) -> Option<Self> {
        let rate = bytes_per_sec.filter(|&r| r > 0)?;
        Some(Self::new(rate))
    }

    /// Construct a limiter capped at `bytes_per_sec` (clamped to at least 1 B/s).
    pub fn new(bytes_per_sec: u64) -> Self {
        let rate = bytes_per_sec.max(1) as f64;
        // Allow short bursts (up to 250 ms or 64 KiB) without stalling small files.
        let burst = (rate * 0.25)
            .max(MIN_BURST_BYTES as f64)
            .min(rate.max(MIN_BURST_BYTES as f64));
        Self {
            rate_bps: rate,
            burst,
            state: Mutex::new(BucketState {
                tokens: burst,
                last_refill: Instant::now(),
            }),
        }
    }

    pub fn rate_bytes_per_sec(&self) -> u64 {
        self.rate_bps as u64
    }

    /// Acquire permission to transfer `bytes`, sleeping as needed in bounded slices.
    ///
    /// Chunks larger than `burst` are consumed in slices so large files never deadlock.
    pub async fn acquire(&self, bytes: u64, control: Option<&TransferControl>) -> Result<()> {
        let mut remaining = bytes;
        let max_chunk = self.burst.max(1.0) as u64;

        while remaining > 0 {
            if let Some(ctrl) = control {
                ctrl.wait_if_paused().await?;
            }
            let take = remaining.min(max_chunk) as f64;
            let wait = {
                let mut guard = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(guard.last_refill).as_secs_f64();
                guard.last_refill = now;
                guard.tokens = (guard.tokens + elapsed * self.rate_bps).min(self.burst);

                if guard.tokens >= take {
                    guard.tokens -= take;
                    remaining -= take as u64;
                    None
                } else {
                    let deficit = take - guard.tokens;
                    let secs = (deficit / self.rate_bps).max(0.001);
                    Some(Duration::from_secs_f64(secs.min(0.25)))
                }
            };

            if let Some(delay) = wait {
                sleep(delay).await;
            }
        }
        Ok(())
    }
}
