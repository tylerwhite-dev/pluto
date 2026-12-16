use gpui::Window;
#[cfg(not(target_os = "linux"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn SetFocus(hwnd: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
}

pub fn drag(window: &Window) {
    #[cfg(windows)]
    if let Ok(raw) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(h) = raw.as_raw()
    {
        // GPUI captures the mouse on button-down. Queue the native move after
        // event dispatch so the system can run its own drag loop.
        unsafe {
            ReleaseCapture();
            PostMessageW(h.hwnd.get(), 0x0112, 0xf012, 0); // WM_SYSCOMMAND, SC_MOVE | HTCAPTION
        }
    }
    #[cfg(target_os = "linux")]
    window.start_window_move();
    #[cfg(target_os = "macos")]
    if let Ok(raw) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::AppKit(h) = raw.as_raw()
    {
        use objc::{msg_send, runtime::Object, sel, sel_impl};
        unsafe {
            let view = h.ns_view.as_ptr() as *mut Object;
            let native: *mut Object = msg_send![view, window];
            let event: *mut Object = msg_send![native, currentEvent];
            if !event.is_null() {
                let _: () = msg_send![native,performWindowDragWithEvent:event];
            }
        }
    }
}

pub fn visible(window: &mut Window, cx: &mut gpui::App, show: bool) {
    #[cfg(target_os = "linux")]
    x11_state("skip_taskbar", !show);
    #[cfg(windows)]
    if let Ok(raw) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(h) = raw.as_raw()
    {
        let handle = h.hwnd.get();
        // Run after the current GPUI update because showing a window dispatches
        // native activation/focus callbacks synchronously.
        cx.foreground_executor()
            .spawn(async move {
                unsafe {
                    let command = if !show {
                        0
                    } else if IsIconic(handle) != 0 {
                        9
                    } else {
                        5
                    };
                    ShowWindow(handle, command);
                    if show && SetForegroundWindow(handle) != 0 {
                        // Returns the previously focused HWND, which can legitimately be null.
                        SetFocus(handle);
                    }
                }
            })
            .detach();
    }
    #[cfg(not(windows))]
    if show {
        cx.activate(true);
        window.activate_window();
    } else {
        #[cfg(target_os = "macos")]
        cx.hide();
        #[cfg(target_os = "linux")]
        window.minimize_window();
    }
}

// GPUI 0.2.2's X11Window::window_handle() is unimplemented.
#[cfg(target_os = "linux")]
fn x11_state(state: &str, enabled: bool) {
    if std::env::var_os("DISPLAY").is_some() {
        let change = format!("{},{state}", if enabled { "add" } else { "remove" });
        if let Err(error) = std::process::Command::new("wmctrl")
            .args(["-F", "-r", "Flowster", "-b", &change])
            .status()
        {
            eprintln!("wmctrl: {error}");
        }
    }
}

#[cfg(target_os = "linux")]
pub fn pin(_window: &Window, enabled: bool) {
    x11_state("above", enabled);
}

#[cfg(not(target_os = "linux"))]
pub fn pin(window: &Window, enabled: bool) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    match handle.as_raw() {
        #[cfg(windows)]
        RawWindowHandle::Win32(h) => {
            // HWND_TOPMOST / HWND_NOTOPMOST, preserve position, size and focus.
            unsafe {
                SetWindowPos(
                    h.hwnd.get(),
                    if enabled { -1 } else { -2 },
                    0,
                    0,
                    0,
                    0,
                    0x13,
                );
            }
        }
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(h) => {
            use objc::{msg_send, runtime::Object, sel, sel_impl};
            unsafe {
                let view = h.ns_view.as_ptr() as *mut Object;
                let native: *mut Object = msg_send![view, window];
                let _: () = msg_send![native,setLevel:if enabled{3isize}else{0isize}];
            }
        }
        _ => {}
    }
}

pub fn startup_error(message: &str) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, title: *const u16, flags: u32) -> i32;
        }
        let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "Flowster".encode_utf16().chain(Some(0)).collect();
        unsafe {
            MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10);
        }
    }
    #[cfg(not(windows))]
    eprintln!("{message}");
}
