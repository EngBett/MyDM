//! EMA-smoothed speed + ETA.

use std::time::Instant;

pub struct SpeedMeter {
    last_bytes: u64,
    last_at: Instant,
    ema: Option<f64>,
    alpha: f64,
}

impl SpeedMeter {
    pub fn new(bytes: u64) -> Self {
        Self { last_bytes: bytes, last_at: Instant::now(), ema: None, alpha: 0.3 }
    }

    /// Feed the current total; returns the smoothed speed in bytes/s.
    pub fn sample(&mut self, bytes: u64) -> u64 {
        self.sample_at(bytes, Instant::now())
    }

    pub fn sample_at(&mut self, bytes: u64, now: Instant) -> u64 {
        let dt = now.duration_since(self.last_at).as_secs_f64();
        if dt <= 0.0 {
            return self.ema.unwrap_or(0.0) as u64;
        }
        let inst = bytes.saturating_sub(self.last_bytes) as f64 / dt;
        let ema = match self.ema {
            None => inst,
            Some(prev) => self.alpha * inst + (1.0 - self.alpha) * prev,
        };
        self.ema = Some(ema);
        self.last_bytes = bytes;
        self.last_at = now;
        ema as u64
    }
}

pub fn eta(done: u64, total: Option<u64>, speed: u64) -> Option<u64> {
    let total = total?;
    if speed == 0 {
        return None;
    }
    Some(total.saturating_sub(done).div_ceil(speed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn smooths() {
        let t0 = Instant::now();
        let mut m = SpeedMeter { last_bytes: 0, last_at: t0, ema: None, alpha: 0.5 };
        assert_eq!(m.sample_at(1000, t0 + Duration::from_secs(1)), 1000);
        assert_eq!(m.sample_at(4000, t0 + Duration::from_secs(2)), 2000);
        assert_eq!(eta(4000, Some(10000), 2000), Some(3));
        assert_eq!(eta(4000, None, 2000), None);
    }
}
