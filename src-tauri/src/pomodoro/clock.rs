use std::time::{Duration, Instant, SystemTime};

pub trait Clock: Send + Sync {
    fn now_monotonic(&self) -> Duration;
    fn now_wall(&self) -> SystemTime;
}

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now_monotonic(&self) -> Duration {
        Instant::now().saturating_duration_since(self.origin)
    }

    fn now_wall(&self) -> SystemTime {
        SystemTime::now()
    }
}

pub fn duration_to_ms(duration: Duration) -> u64 {
    duration.as_millis().min(u128::from(u64::MAX)) as u64
}

pub fn system_time_to_ms(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => duration.as_millis().min(i64::MAX as u128) as i64,
        Err(error) => -(error.duration().as_millis().min(i64::MAX as u128) as i64),
    }
}
