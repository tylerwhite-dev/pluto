use flowster_core::i18n::t;
use flowster_core::{Phase, Settings};

pub fn emit(phase: Phase, settings: Settings) {
    if !settings.notifications && !settings.sound {
        return;
    }
    std::thread::spawn(move || {
        if settings.sound {
            play();
        }
        if settings.notifications {
            let text = match phase {
                Phase::Work => t("notification.work"),
                Phase::ShortBreak => t("notification.short_break"),
                Phase::LongBreak => t("notification.long_break"),
            };
            let mut note = notify_rust::Notification::new();
            note.summary("Flowster").body(text);
            #[cfg(target_os = "linux")]
            note.hint(notify_rust::Hint::SuppressSound(true));
            if let Err(error) = note.show() {
                tracing::warn!(%error,"Notification failed");
            }
        }
    });
}

#[cfg(windows)]
fn play() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBeep(kind: u32) -> i32;
    }
    unsafe {
        MessageBeep(0x40);
    }
}

#[cfg(unix)]
fn play() {
    #[cfg(target_os = "macos")]
    let sound = ("afplay", "/System/Library/Sounds/Glass.aiff");
    #[cfg(not(target_os = "macos"))]
    let sound = ("canberra-gtk-play", "--id=complete");
    if !std::process::Command::new(sound.0)
        .arg(sound.1)
        .status()
        .is_ok_and(|s| s.success())
    {
        tracing::warn!("System sound unavailable");
    }
}
