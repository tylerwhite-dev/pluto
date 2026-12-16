use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

// Unlike wall time these clocks exclude suspended time.
#[cfg(windows)]
fn awake() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryUnbiasedInterruptTime(time: *mut u64) -> i32;
    }
    let mut time = 0;
    unsafe {
        QueryUnbiasedInterruptTime(&mut time);
    }
    time / 10000
}
#[cfg(unix)]
fn awake() -> u64 {
    #[cfg(target_os = "macos")]
    let clock = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_os = "macos"))]
    let clock = libc::CLOCK_MONOTONIC;
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(clock, &mut ts);
    }
    ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1000000
}

pub struct Clock {
    wall: u64,
    active: u64,
}
impl Clock {
    pub fn new() -> Self {
        Self {
            wall: now(),
            active: awake(),
        }
    }
    pub fn sample(&mut self) -> (u64, bool) {
        let next = Self::new();
        let delta = next.active.saturating_sub(self.active);
        let wall = next.wall.saturating_sub(self.wall);
        *self = next;
        if wall > delta + 1000 {
            (wall, true)
        } else {
            (delta, false)
        }
    }
}
