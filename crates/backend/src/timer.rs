use pluto_core::i18n::t;
use pluto_core::{Command, Mode, Phase, Settings, TimerState, Today};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Timer {
    pub settings: Settings,
    pub phase: Phase,
    pub mode: Mode,
    duration: u32,
    remaining_ms: u64,
    completed: u8,
    goal: u8,
}

#[derive(Default)]
pub struct Change {
    pub session: Option<u32>,
    pub notify: Option<Phase>,
}

impl Default for Timer {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            settings,
            phase: Phase::Work,
            mode: Mode::Ready,
            duration: settings.work,
            remaining_ms: settings.work as u64 * 1000,
            completed: 0,
            goal: settings.intervals,
        }
    }
}

impl Timer {
    /// Time until the displayed whole-second value changes, or the phase ends.
    pub fn next_update(&self) -> Option<std::time::Duration> {
        if self.mode != Mode::Running {
            return None;
        }
        let millis = match self.remaining_ms % 1000 {
            0 => 1000,
            remainder => remainder,
        };
        Some(std::time::Duration::from_millis(millis))
    }

    pub fn snapshot(&self, today: Today) -> TimerState {
        TimerState {
            settings: self.settings,
            phase: self.phase,
            mode: self.mode,
            duration_seconds: self.duration,
            remaining_seconds: self.remaining_ms.div_ceil(1000) as u32,
            intervals: self.goal,
            interval: if self.phase == Phase::Work {
                self.completed + 1
            } else {
                self.completed
            }
            .clamp(1, self.goal),
            today,
        }
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.goal = self.settings.intervals;
        self.duration = self.settings.duration(phase);
        self.remaining_ms = u64::from(self.duration) * 1000;
        let auto = if phase == Phase::Work {
            self.settings.auto_work
        } else {
            self.settings.auto_break
        };
        self.mode = if auto { Mode::Running } else { Mode::Ready };
    }

    fn advance(&mut self) {
        match self.phase {
            Phase::Work => {
                self.enter(if self.completed >= self.settings.intervals {
                    Phase::LongBreak
                } else {
                    Phase::ShortBreak
                });
            }
            Phase::LongBreak | Phase::ShortBreak => {
                if self.phase == Phase::LongBreak || self.completed >= self.settings.intervals {
                    self.completed = 0;
                }
                self.enter(Phase::Work);
            }
        }
    }

    pub fn command(&mut self, cmd: Command) -> Result<(), String> {
        match cmd {
            Command::Start => self.mode = Mode::Running,
            Command::Resume if self.mode == Mode::Paused => self.mode = Mode::Running,
            Command::Pause if self.mode == Mode::Running => self.mode = Mode::Paused,
            Command::Skip if cfg!(debug_assertions) || self.phase != Phase::Work => {
                if self.phase == Phase::Work {
                    self.completed += 1;
                }
                self.advance();
            }
            Command::Reset => {
                let phase = if self.mode == Mode::Running {
                    self.phase
                } else {
                    self.completed = 0;
                    Phase::Work
                };
                self.enter(phase);
                self.mode = Mode::Ready;
            }
            Command::UpdateSettings(s) => {
                if !s.valid() {
                    return Err(t("error.invalid_settings").into());
                }
                self.settings = s;
                if self.mode == Mode::Ready {
                    self.duration = s.duration(self.phase);
                    self.remaining_ms = u64::from(self.duration) * 1000;
                    self.goal = s.intervals;
                    if self.phase == Phase::Work && self.completed >= self.goal {
                        self.completed = 0;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn tick(&mut self, elapsed_ms: u64, interrupted: bool) -> Change {
        let mut change = Change::default();
        if self.mode != Mode::Running {
            return change;
        }
        if interrupted && self.phase == Phase::Work {
            self.mode = Mode::Paused;
            return change;
        }
        let overtime = elapsed_ms.saturating_sub(self.remaining_ms);
        self.remaining_ms = self.remaining_ms.saturating_sub(elapsed_ms);
        if self.remaining_ms == 0 {
            if self.phase == Phase::Work {
                self.completed += 1;
                change.session = Some(self.duration);
            }
            self.advance();
            if interrupted && self.phase == Phase::Work {
                self.mode = Mode::Ready;
            } else if self.mode == Mode::Running && !interrupted {
                // Carry scheduler jitter across boundaries, without inventing whole sessions.
                self.remaining_ms -= overtime.min(self.remaining_ms - 1);
            }
            change.notify = Some(self.phase);
        }
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_update_tracks_display_boundary_and_paused_state() {
        let mut timer = Timer::default();
        assert_eq!(timer.next_update(), None);
        timer.command(Command::Start).unwrap();
        assert_eq!(
            timer.next_update(),
            Some(std::time::Duration::from_millis(1000))
        );
        timer.tick(1250, false);
        assert_eq!(
            timer.next_update(),
            Some(std::time::Duration::from_millis(750))
        );
        timer.command(Command::Pause).unwrap();
        assert_eq!(timer.next_update(), None);
        timer.command(Command::Resume).unwrap();
        assert_eq!(
            timer.next_update(),
            Some(std::time::Duration::from_millis(750))
        );
    }

    fn ready(settings: Settings) -> Timer {
        let mut timer = Timer::default();
        timer.command(Command::UpdateSettings(settings)).unwrap();
        timer
    }

    #[test]
    fn default_cycle_and_next_round() {
        let mut timer = Timer::default();
        for n in 1..=4 {
            assert_eq!(timer.snapshot(Today::default()).interval, n);
            assert_eq!(timer.mode, Mode::Ready);
            timer.command(Command::Start).unwrap();
            let change = timer.tick(1_500_000, false);
            assert_eq!(change.session, Some(1500));
            let phase = if n == 4 {
                Phase::LongBreak
            } else {
                Phase::ShortBreak
            };
            assert_eq!(change.notify, Some(phase));
            assert_eq!(timer.mode, Mode::Running);
            assert_eq!(
                timer
                    .tick(if n == 4 { 900_000 } else { 300_000 }, false)
                    .notify,
                Some(Phase::Work)
            );
        }
        assert_eq!(timer.snapshot(Today::default()).interval, 1);
    }

    #[test]
    fn pause_resume_and_reset_respect_active_duration() {
        let mut timer = Timer::default();
        timer.command(Command::Start).unwrap();
        timer.tick(1250, false);
        timer.command(Command::Pause).unwrap();
        timer.tick(5000, false);
        timer
            .command(Command::UpdateSettings(Settings {
                work: 10,
                ..timer.settings
            }))
            .unwrap();
        assert_eq!(timer.remaining_ms, 1_498_750);
        timer.command(Command::Resume).unwrap();
        timer.tick(750, false);
        assert_eq!(timer.remaining_ms, 1_498_000);
        timer.command(Command::Reset).unwrap();
        assert_eq!(timer.remaining_ms, 10000);
        assert_eq!(timer.mode, Mode::Ready);
    }

    #[test]
    fn reset_running_phase_then_reset_series_when_stopped() {
        for phase in [Phase::Work, Phase::ShortBreak, Phase::LongBreak] {
            for mode in [Mode::Running, Mode::Paused, Mode::Ready] {
                let mut timer = Timer {
                    completed: 2,
                    ..Default::default()
                };
                timer.enter(phase);
                timer.mode = mode;
                timer.remaining_ms = 1234;
                timer.command(Command::Reset).unwrap();
                assert_eq!(timer.mode, Mode::Ready);
                assert_eq!(
                    timer.phase,
                    if mode == Mode::Running {
                        phase
                    } else {
                        Phase::Work
                    }
                );
                assert_eq!(timer.completed, if mode == Mode::Running { 2 } else { 0 });
                assert_eq!(
                    timer.remaining_ms,
                    u64::from(timer.settings.duration(timer.phase)) * 1000
                );
            }
        }
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn work_cannot_be_skipped() {
        for mode in [Mode::Ready, Mode::Running, Mode::Paused] {
            let mut timer = Timer::default();
            timer.command(Command::Start).unwrap();
            timer.tick(1250, false);
            timer.mode = mode;
            let before = serde_json::to_value(&timer).unwrap();
            timer.command(Command::Skip).unwrap();
            assert_eq!(serde_json::to_value(&timer).unwrap(), before);
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn debug_work_skip_advances_the_cycle() {
        for mode in [Mode::Ready, Mode::Running, Mode::Paused] {
            let mut timer = Timer {
                mode,
                ..Timer::default()
            };
            for interval in 1..=4 {
                assert_eq!(timer.snapshot(Today::default()).interval, interval);
                timer.command(Command::Skip).unwrap();
                assert_eq!(
                    timer.phase,
                    if interval == 4 {
                        Phase::LongBreak
                    } else {
                        Phase::ShortBreak
                    }
                );
                assert_eq!(timer.completed, interval);
                timer.command(Command::Skip).unwrap();
                let state = timer.snapshot(Today::default());
                assert_eq!(state.phase, Phase::Work);
                assert_eq!(state.interval, if interval == 4 { 1 } else { interval + 1 });
                assert_eq!(state.remaining_seconds, timer.settings.work);
                timer.mode = mode;
            }
        }
    }

    #[test]
    fn skipping_breaks_advances_work_intervals_and_respects_auto_start() {
        for auto_work in [false, true] {
            for break_mode in [Mode::Ready, Mode::Running, Mode::Paused] {
                let mut timer = ready(Settings {
                    intervals: 2,
                    auto_work,
                    ..Settings::default()
                });
                for (completed, phase, next_interval) in
                    [(1, Phase::ShortBreak, 2), (2, Phase::LongBreak, 1)]
                {
                    timer.command(Command::Start).unwrap();
                    assert_eq!(timer.tick(1_500_000, false).session, Some(1500));
                    assert_eq!(timer.phase, phase);
                    assert_eq!(timer.completed, completed);
                    timer.mode = break_mode;
                    timer.command(Command::Skip).unwrap();
                    let state = timer.snapshot(Today::default());
                    assert_eq!(state.phase, Phase::Work);
                    assert_eq!(state.interval, next_interval);
                    assert_eq!(state.remaining_seconds, 1500);
                    assert_eq!(
                        state.mode,
                        if auto_work {
                            Mode::Running
                        } else {
                            Mode::Ready
                        }
                    );
                    assert!(timer.tick(0, false).session.is_none());
                }
            }
        }
    }

    #[test]
    fn sleep_pauses_work_and_expires_break_without_starting_work() {
        let mut timer = ready(Settings {
            auto_work: true,
            ..Settings::default()
        });
        timer.command(Command::Start).unwrap();
        timer.tick(500, false);
        assert!(timer.tick(3_600_000, true).session.is_none());
        assert_eq!(timer.mode, Mode::Paused);
        assert_eq!(timer.remaining_ms, 1_499_500);
        timer.command(Command::Resume).unwrap();
        timer.tick(1_499_500, false);
        timer.tick(60_000, true);
        assert_eq!(timer.remaining_ms, 240_000);
        assert_eq!(timer.tick(3_600_000, true).notify, Some(Phase::Work));
        assert_eq!(timer.mode, Mode::Ready);
        assert!(timer.tick(3_600_000, false).session.is_none());
    }

    #[test]
    fn invalid_settings_are_atomic() {
        let mut timer = Timer::default();
        for s in [
            Settings {
                work: 0,
                ..timer.settings
            },
            Settings {
                intervals: 13,
                ..timer.settings
            },
            Settings {
                accent: 0x1000000,
                ..timer.settings
            },
        ] {
            assert!(timer.command(Command::UpdateSettings(s)).is_err());
            assert_eq!(timer.settings, Settings::default());
        }
    }
}
