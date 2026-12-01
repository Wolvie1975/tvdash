//! Windows: F12 as a global hotkey that brings you back to tvdash, the same as
//! `tvdash --home` (on Linux a GNOME custom shortcut runs that instead).

/// Register F12 on its own thread with a message loop and call `on_press` for
/// each press. Logs and gives up if another program already owns F12.
#[cfg(windows)]
pub fn start(on_press: impl Fn() + Send + 'static) {
    use tracing::{info, warn};
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, VK_F12},
        WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
    };
    const ID: i32 = 0x7d12;
    let spawned = std::thread::Builder::new().name("tvdash-hotkey".into()).spawn(move || {
        // SAFETY: plain Win32 calls; a null HWND ties the hotkey to this thread's queue.
        unsafe {
            if RegisterHotKey(std::ptr::null_mut(), ID, MOD_NOREPEAT, VK_F12 as u32) == 0 {
                warn!(error = %std::io::Error::last_os_error(), "couldn't register F12; another program may own it");
                return;
            }
            info!("F12 registered: it brings you back to tvdash");
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY && msg.wParam == ID as usize {
                    on_press();
                }
            }
        }
    });
    if let Err(e) = spawned {
        warn!(error = %e, "couldn't start the F12 hotkey thread");
    }
}

#[cfg(not(windows))]
pub fn start(_on_press: impl Fn() + Send + 'static) {}
