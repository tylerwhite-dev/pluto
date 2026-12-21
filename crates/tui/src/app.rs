use pluto_core::{Command, Mode, TimerState};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Toggle,
    Quit,
}

pub struct App {
    state: Option<TimerState>,
    error: Option<String>,
    notice: Option<String>,
    quit: bool,
}

impl App {
    pub fn new(update: Result<TimerState, String>) -> Self {
        let mut app = Self {
            state: None,
            error: None,
            notice: None,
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

    pub fn on_key(&self, key: KeyEvent) -> Option<Intent> {
        if key.kind != KeyEventKind::Press {
            return None;
        }
        match key.code {
            KeyCode::Char('c' | 'C') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                Some(Intent::Quit)
            }
            KeyCode::Char('p' | 'P')
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                Some(Intent::Toggle)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pluto_core::{Phase, Settings, Today};

    fn state(mode: Mode) -> TimerState {
        TimerState {
            phase: Phase::Work,
            mode,
            duration_seconds: 1500,
            settings: Settings::default(),
            today: Today::default(),
            remaining_seconds: 1500,
            interval: 1,
            intervals: 4,
        }
    }

    fn app(mode: Mode) -> App {
        App::new(Ok(state(mode)))
    }

    #[test]
    fn toggle_maps_modes_to_backend_commands() {
        assert!(matches!(
            app(Mode::Ready).toggle_command(),
            Some(Command::Start)
        ));
        assert!(matches!(
            app(Mode::Running).toggle_command(),
            Some(Command::Pause)
        ));
        assert!(matches!(
            app(Mode::Paused).toggle_command(),
            Some(Command::Resume)
        ));
        assert!(App::new(Err("offline".into())).toggle_command().is_none());
    }

    #[test]
    fn p_and_capital_p_toggle() {
        let app = app(Mode::Ready);
        for key in [
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('P'), KeyModifiers::SHIFT),
        ] {
            assert_eq!(app.on_key(key), Some(Intent::Toggle));
        }
    }

    #[test]
    fn control_c_quits() {
        let app = app(Mode::Ready);
        assert_eq!(
            app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Some(Intent::Quit)
        );
    }

    #[test]
    fn other_keys_and_releases_are_ignored() {
        let app = app(Mode::Ready);
        for key in [
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT),
        ] {
            assert_eq!(app.on_key(key), None);
        }
        let mut release = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(app.on_key(release), None);
    }

    #[test]
    fn loading_is_not_an_error_and_notices_keep_the_timer() {
        let mut app = App::new(Err(pluto_core::i18n::t("status.loading").into()));
        assert!(app.state().is_none());
        assert!(app.error().is_none());
        app.apply(Ok(state(Mode::Running)));
        app.set_notice(Some("invalid settings".into()));
        assert_eq!(app.state().map(|s| s.mode), Some(Mode::Running));
        assert_eq!(app.notice(), Some("invalid settings"));
        assert!(app.error().is_none());
        app.apply(Ok(state(Mode::Paused)));
        assert!(app.notice().is_none());
    }

    #[test]
    fn snapshots_replace_errors_and_failures_clear_state() {
        let mut app = app(Mode::Running);
        app.apply(Err("backend failed".into()));
        assert!(app.state().is_none());
        assert_eq!(app.error(), Some("backend failed"));
        app.apply(Ok(state(Mode::Paused)));
        assert_eq!(app.state().map(|s| s.mode), Some(Mode::Paused));
        assert_eq!(app.error(), None);
        app.fail("stopped".into());
        assert!(app.state().is_none());
        assert_eq!(app.error(), Some("stopped"));
    }
}
