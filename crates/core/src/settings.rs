use crate::Phase;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub work: u32,
    pub short_break: u32,
    pub long_break: u32,
    pub intervals: u8,
    pub auto_work: bool,
    pub auto_break: bool,
    pub start_at_launch: bool,
    pub notifications: bool,
    pub sound: bool,
    pub theme: Theme,
    pub accent: u32,
    pub pinned: bool,
    pub close_to_tray: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            work: 1500,
            short_break: 300,
            long_break: 900,
            intervals: 4,
            auto_work: false,
            auto_break: true,
            start_at_launch: false,
            notifications: true,
            sound: true,
            theme: Theme::System,
            accent: 0x287a68,
            pinned: false,
            close_to_tray: true,
        }
    }
}
impl Settings {
    pub fn duration(&self, phase: Phase) -> u32 {
        match phase {
            Phase::Work => self.work,
            Phase::ShortBreak => self.short_break,
            Phase::LongBreak => self.long_break,
        }
    }
    pub fn valid(&self) -> bool {
        [self.work, self.short_break, self.long_break]
            .into_iter()
            .all(|n| (1..=10800).contains(&n))
            && (1..=12).contains(&self.intervals)
            && self.accent <= 0xffffff
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_start_at_launch_defaults_to_false() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .remove("start_at_launch")
            .unwrap();
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(!settings.start_at_launch);
        assert_eq!(settings, Settings::default());
    }
}
