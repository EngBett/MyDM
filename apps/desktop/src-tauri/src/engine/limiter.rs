//! Byte-rate limiting with `governor` token buckets (one cell = one byte).

use std::{
    num::NonZeroU32,
    sync::{Arc, RwLock},
};

use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};

pub struct Limiter {
    inner: DefaultDirectRateLimiter,
    burst: u32,
}

impl Limiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        let rate = bytes_per_sec.clamp(1024, u32::MAX as u64) as u32;
        // A small burst keeps the average accurate over short transfers.
        let burst = (rate / 10).clamp(1024, 256 * 1024);
        let quota = Quota::per_second(NonZeroU32::new(rate).unwrap()).allow_burst(NonZeroU32::new(burst).unwrap());
        Self { inner: RateLimiter::direct(quota), burst }
    }

    /// Wait until `n` bytes may pass.
    pub async fn take(&self, mut n: usize) {
        while n > 0 {
            let step = n.min(self.burst as usize);
            // `step <= burst`, so InsufficientCapacity can't happen.
            let _ = self.inner.until_n_ready(NonZeroU32::new(step as u32).unwrap()).await;
            n -= step;
        }
    }
}

/// A swappable optional limiter (changed at runtime from settings / commands).
#[derive(Default)]
pub struct LimiterSlot(RwLock<Option<Arc<Limiter>>>);

impl LimiterSlot {
    pub fn new(bps: Option<u64>) -> Self {
        Self(RwLock::new(bps.map(|b| Arc::new(Limiter::new(b)))))
    }
    pub fn set(&self, bps: Option<u64>) {
        *self.0.write().unwrap() = bps.map(|b| Arc::new(Limiter::new(b)));
    }
    pub fn get(&self) -> Option<Arc<Limiter>> {
        self.0.read().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    async fn limits_rate() {
        let l = Limiter::new(200 * 1024);
        let t = Instant::now();
        for _ in 0..40 {
            l.take(16 * 1024).await; // 640 KiB total
        }
        let secs = t.elapsed().as_secs_f64();
        // (640 - 20 burst) / 200 ≈ 3.1 s
        assert!((2.8..3.6).contains(&secs), "took {secs}");
    }
}
