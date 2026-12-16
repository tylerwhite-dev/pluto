mod app;
mod platform;
mod theme;
mod tray;
mod views {
    pub mod controls;
    pub mod settings;
    pub mod timer;
}

use gpui::{
    Application, Bounds, WindowBackgroundAppearance, WindowBounds, WindowDecorations,
    WindowOptions, prelude::*, px, size,
};

fn main() {
    tracing_subscriber::fmt::init();
    let backend = match flowster_backend::data_dir().and_then(flowster_backend::Backend::open) {
        Ok(backend) => backend,
        Err(error) => {
            eprintln!("{error}");
            platform::startup_error(&error.to_string());
            std::process::exit(1);
        }
    };
    let handle = backend.handle();
    Application::new().run(move |cx| {
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
                "../assets/fonts/RobotoMono-Medium.ttf"
            ))])
            .expect("Cannot load the embedded Roboto Mono font");
        cx.on_window_closed(|cx| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(320.), px(228.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Opaque,
                window_decorations: Some(WindowDecorations::Client),
                is_resizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Flowster");
                window.set_app_id("flowster");
                cx.new(|cx| app::Flowster::new(window, cx, handle.clone()))
            },
        )
        .expect("Cannot open Flowster window");
        cx.activate(true);
    });
    if let Err(error) = backend.shutdown() {
        eprintln!(
            "{}",
            flowster_core::i18n::text("error.save_timer", &[("error", error.to_string())])
        );
    }
}
