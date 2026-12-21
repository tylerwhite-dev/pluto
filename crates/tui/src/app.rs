use pluto_core::{Command, Mode, TimerState};

pub struct App {
    state: Option<TimerState>,
    error: Option<String>,
    notice: Option<String>,
    help: bool,
    settings: bool,
    quit: bool,
}

impl App {
    pub fn new(update: Result<TimerState, String>) -> Self {
        let mut app = Self {
            state: None,
            error: None,
            notice: None,
            help: false,
            settings: false,
            quit: false,
        };
        app.apply(update);
        app
    }

    pub fn apply(&mut self, update: Result<TimerState, String>) {
        match update {
            Ok(state) => {
                self.state = Some(state);
                self.error = None;
                self.notice = None;
            }
            Err(message) if message == pluto_core::i18n::t("status.loading") => {
                self.state = None;
                self.error = None;
                self.notice = None;
            }
            Err(message) => {
                self.state = None;
                self.error = Some(message);
                self.notice = None;
            }
        }
    }

    pub fn fail(&mut self, message: String) {
        self.state = None;
        self.error = Some(message);
        self.notice = None;
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn set_notice(&mut self, notice: Option<String>) {
        self.notice = notice;
    }

    pub fn state(&self) -> Option<&TimerState> {
        self.state.as_ref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn help_visible(&self) -> bool {
        self.help
    }

    pub fn toggle_help(&mut self) {
        self.help = !self.help;
        if self.help {
            self.settings = false;
        }
    }

    pub fn settings_visible(&self) -> bool {
        self.settings
    }

    pub fn toggle_settings(&mut self) {
        self.settings = !self.settings;
        if self.settings {
            self.help = false;
        }
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }

    pub fn toggle_command(&self) -> Option<Command> {
        let state = self.state.as_ref()?;
        Some(match state.mode {
            Mode::Ready => Command::Start,
            Mode::Running => Command::Pause,
            Mode::Paused => Command::Resume,
        })
    }
}

#[cfg(test)]
mod tests;
