//! Windows: F12 as a global hotkey that brings you back to tvdash, the same as
//! `tvdash --home` (on Linux a GNOME custom shortcut runs that instead).

#[cfg(windows)]
const ID: i32 = 0x7d12;

/// The hotkey thread, for the low-level hook to post presses to.
#[cfg(windows)]
static THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Fallback when another program has registered F12: a low-level keyboard hook
/// sees the key anyway. It swallows F12 key-downs and posts a WM_HOTKEY to our thread.
#[cfg(windows)]
unsafe extern "system" fn keyboard_hook(code: i32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::VK_F12,
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, PostThreadMessageW, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP,
            WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    };
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if k.vkCode == VK_F12 as u32 {
            let msg = wparam as u32;
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let thread = THREAD.load(std::sync::atomic::Ordering::Relaxed);
                // SAFETY: posting a plain message to our own hotkey thread.
                unsafe { PostThreadMessageW(thread, WM_HOTKEY, ID as usize, 0) };
                return 1;
            }
            if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                return 1;
            }
        }
    }
    // SAFETY: pass everything else on unchanged.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// Register F12 on its own thread with a message loop and call `on_press` for
/// each press. If another program owns F12, fall back to a keyboard hook.
#[cfg(windows)]
pub fn start(on_press: impl Fn() + Send + 'static) {
    use tracing::{info, warn};
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, VK_F12},
            WindowsAndMessaging::{GetMessageW, MSG, SetWindowsHookExW, WH_KEYBOARD_LL, WM_HOTKEY},
        },
    };
    let spawned = std::thread::Builder::new().name("tvdash-hotkey".into()).spawn(move || {
        // SAFETY: plain Win32 calls; a null HWND ties the hotkey to this thread's queue,
        // and the hook runs on this thread while GetMessageW pumps it.
        unsafe {
            THREAD.store(GetCurrentThreadId(), std::sync::atomic::Ordering::Relaxed);
            if RegisterHotKey(std::ptr::null_mut(), ID, MOD_NOREPEAT, VK_F12 as u32) != 0 {
                info!("F12 registered: it brings you back to tvdash");
            } else {
                let why = std::io::Error::last_os_error();
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), std::ptr::null_mut(), 0);
                if hook.is_null() {
                    warn!(error = %why, hook_error = %std::io::Error::last_os_error(), "couldn't claim F12");
                    return;
                }
                info!(%why, "F12 is registered by another program; using a keyboard hook instead");
            }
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
