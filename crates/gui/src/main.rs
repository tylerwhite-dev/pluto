mod app;
mod keys;
mod platform;
mod theme;
mod tray;
mod views {
    pub mod controls;
    pub mod settings;
    pub mod timer;
}

use rune::{App, AppSpec, WindowOptions};

fn main() {
    if let Some(result) = pluto_daemon::run_if_host() {
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    tracing_subscriber::fmt::init();
    let client = match pluto_backend::data_dir().and_then(pluto_client::Client::open) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{error}");
            platform::startup_error(&error.to_string());
            std::process::exit(1);
        }
    };
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    let (tx, rx) = async_channel::unbounded();
    let mut spec = AppSpec::without_init("Pluto", app::TIMER_SIZE, app::Pluto::view);
    spec.poll = Some(app::Pluto::poll);
    let fonts: &'static [&'static [u8]] = Box::leak(Box::new([
        md3_fonts::geist().expect("md3-fonts geist feature is enabled")
    ]));
    spec.fonts = fonts;
    spec.families = ("Geist", "ui-monospace");
    let mut options = WindowOptions::default();
    options.borderless = true;
    options.transparent = true;
    options.resizable = false;
    options.min_size = Some(app::TIMER_SIZE);
    let app = App::new(spec)
        .app_id("pluto")
        .window_options(options)
        .on_key_capture(app::Pluto::key)
        .settle_ready(std::time::Duration::from_secs(3), |app| {
            app.state.is_some() || app.offline
        })
        .on_close_request(app::Pluto::close_requested);
    let handle = app.handle();
    app::forward_actions(&client, handle.clone(), rx);
    app.init(move || app::Pluto::new(client, tx))
        .on_window(move |window| {
            let window = window.clone();
            handle.update(move |app, _| app.attach_window(window));
        })
        .run();
}
