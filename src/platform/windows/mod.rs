//! Windows platform implementation.
//!
//! Subdivided into modular units:
//! - [`hit_test`]: Win32 window procedure, DPI scaling, and display change re-centering.
//! - [`tray`]: System Tray notification icon and Win32 context popup menu.
//! - [`workspace`]: Event-driven Win32 hook tracking maximized/fullscreen foreground windows.

mod file_picker;
pub use file_picker::{pick_file, pick_lrc_file};
pub mod hit_test;
pub mod tray;
pub mod workspace;

use super::{SystemStatus, TrayAction, WorkspaceCallback, WINDOW_WIDTH};
use crate::logging;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc;

use windows_sys::Win32::{
    Foundation::{HWND, SYSTEMTIME, S_FALSE, S_OK},
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
        Diagnostics::Debug::MessageBeep,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        Registry::{
            RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
            KEY_SET_VALUE, REG_SZ,
        },
        SystemInformation::GetLocalTime,
    },
    UI::{
        Shell::ShellExecuteW,
        WindowsAndMessaging::{
            GetSystemMetrics, GetWindowLongPtrW, SetLayeredWindowAttributes, SetWindowLongPtrW,
            SetWindowPos, ShowWindow, SystemParametersInfoW, GWLP_WNDPROC, GWL_EXSTYLE,
            HWND_TOPMOST, LWA_ALPHA, MB_OK, SM_CXSCREEN, SPI_GETCLIENTAREAANIMATION,
            SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
            SW_SHOWNORMAL, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
        },
    },
};

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Keeps the debug overlay discoverable by accessibility tools and developers.
pub(super) fn accessibility_test_window() -> bool {
    cfg!(all(debug_assertions, feature = "ui-test-profile"))
}

fn overlay_extended_style(style: isize) -> isize {
    if accessibility_test_window() {
        (style | WS_EX_APPWINDOW as isize | WS_EX_LAYERED as isize) & !(WS_EX_TOOLWINDOW as isize)
    } else {
        (style | WS_EX_TOOLWINDOW as isize | WS_EX_LAYERED as isize) & !(WS_EX_APPWINDOW as isize)
    }
}

/// RAII guard that initializes Windows COM MTA and cleanly uninitializes it on drop.
pub struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    /// Initializes COM MTA on the calling thread.
    pub fn init_mta() -> Self {
        let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
        let should_uninit = hr == S_OK || hr == S_FALSE;
        if !should_uninit {
            logging::warn(
                "platform::com",
                format!("CoInitializeEx(MTA) returned HRESULT 0x{:08X}", hr as u32),
            );
        }
        Self { should_uninit }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

/// Reads the Windows animation effects preference, defaulting to enabled if unavailable.
pub fn ui_animations_enabled() -> bool {
    let mut enabled = 1_i32;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok == 0 || enabled != 0
}

/// Plays the system's configured default sound for a completed countdown.
pub fn signal_timer_done() {
    unsafe { MessageBeep(MB_OK) };
}

/// Queries current local wall-clock time and system battery status via Win32.
pub fn query_system_status() -> SystemStatus {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    let time_str = format!("{:02}:{:02}", st.wHour, st.wMinute);

    let mut power: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetSystemPowerStatus(&mut power) };
    let (battery_pct, is_charging) = if ok != 0 && power.BatteryLifePercent <= 100 {
        (power.BatteryLifePercent, power.ACLineStatus == 1)
    } else {
        (100, true)
    };

    SystemStatus {
        time_str,
        battery_pct,
        is_charging,
    }
}

/// Centers the overlay horizontally at the top edge (`y = 0`) using the window's DPI scale factor.
fn position_overlay(window: &slint::Window) {
    let scale = window.scale_factor().max(1.0);
    let physical_width = (WINDOW_WIDTH as f32 * scale).round() as i32;
    let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let x = (screen_width - physical_width).max(0) / 2;
    window.set_position(slint::PhysicalPosition::new(x, 0));
}

/// Schedules a hit-test passthrough synchronization when island geometry state changes.
pub fn notify_hit_test_changed() {
    let raw = MAIN_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        hit_test::request_hit_test_sync(raw as HWND);
    }
}

/// Shows or hides the overlay window without stealing focus.
pub fn set_overlay_visible(visible: bool) {
    let raw = MAIN_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        let hwnd = raw as HWND;
        unsafe {
            ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if visible {
                hit_test::sync_cursor_passthrough(hwnd, true);
            }
        }
    }
}

/// Registers or removes Fidra Island from Windows user sign-in auto-start (`HKCU\...\Run`).
pub fn set_launch_at_startup(enabled: bool) -> Result<(), String> {
    let subkey = tray::to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = tray::to_wide("FidraIsland");
    let mut hkey: HKEY = std::ptr::null_mut();

    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status != 0 {
        return Err(format!("RegOpenKeyExW failed with code {status}"));
    }

    let result = if enabled {
        match std::env::current_exe() {
            Ok(exe_path) => {
                let cmd = format!("\"{}\"", exe_path.display());
                let wide = tray::to_wide(&cmd);
                let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
                let res = unsafe {
                    RegSetValueExW(
                        hkey,
                        value_name.as_ptr(),
                        0,
                        REG_SZ,
                        wide.as_ptr() as *const u8,
                        byte_len,
                    )
                };
                if res == 0 {
                    Ok(())
                } else {
                    Err(format!("RegSetValueExW failed with code {res}"))
                }
            }
            Err(e) => Err(format!("Failed to resolve current_exe: {e}")),
        }
    } else {
        let res = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        if res == 0 || res == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with code {res}"))
        }
    };

    unsafe { RegCloseKey(hkey) };
    result
}

/// Opens the log directory in Windows Explorer.
pub fn open_logs_dir(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let verb = tray::to_wide("open");
    let target = tray::to_wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Initializes the real Slint `MainWindow` HWND once created inside the active event loop:
/// centers at `y = 0` using live monitor DPI, configures `WS_EX_TOOLWINDOW | WS_EX_LAYERED`,
/// subclasses `GWLP_WNDPROC`, registers `RIDEV_INPUTSINK`, syncs passthrough, installs
/// workspace hooks, and registers tray.
pub fn try_init_overlay(
    window: &slint::Window,
    tray_tx: &mut Option<mpsc::Sender<TrayAction>>,
    workspace_cb: &mut Option<WorkspaceCallback>,
) -> bool {
    if MAIN_HWND.load(Ordering::Relaxed) != 0 {
        return true;
    }

    let handle = window.window_handle();
    let hwnd = match handle.window_handle() {
        Ok(raw) => match raw.as_raw() {
            RawWindowHandle::Win32(win32) => win32.hwnd.get() as HWND,
            _ => return false,
        },
        Err(_) => return false,
    };

    position_overlay(window);
    MAIN_HWND.store(hwnd as isize, Ordering::Relaxed);

    if let Some(tx) = tray_tx.take() {
        tray::set_tray_sender(tx);
    }

    unsafe {
        ShowWindow(hwnd, SW_HIDE);
        let ex_style = overlay_extended_style(GetWindowLongPtrW(hwnd, GWL_EXSTYLE));
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        let prev = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        hit_test::PREV_WNDPROC.store(prev, Ordering::Relaxed);
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            hit_test::window_proc as *const () as isize,
        );
        ShowWindow(
            hwnd,
            if accessibility_test_window() {
                SW_SHOWNORMAL
            } else {
                SW_SHOWNOACTIVATE
            },
        );

        hit_test::register_mouse_input_sink(hwnd);
        hit_test::sync_cursor_passthrough(hwnd, true);
        if let Some(cb) = workspace_cb.take() {
            workspace::install_workspace_hooks(hwnd, cb);
        }
        tray::add_tray_icon(hwnd);
    }

    logging::info(
        "platform::windows",
        format!(
            "Overlay HWND 0x{:X} initialized (scale={:.2})",
            hwnd as usize,
            window.scale_factor()
        ),
    );
    true
}

/// Removes the notification area icon and workspace WinEvent hooks on shutdown.
pub fn remove_tray_icon() {
    unsafe {
        workspace::uninstall_workspace_hooks();
    }
    let raw = MAIN_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    unsafe {
        tray::remove_tray_icon(raw as HWND);
    }
}

/// Windows status snapshots sampled by the worker only when indicators are enabled.
pub fn indicators() -> (bool, bool, u32, bool) {
    use windows_sys::Win32::{
        Networking::WinInet::InternetGetConnectedState,
        UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL},
    };
    let mut flags = 0;
    (
        unsafe { InternetGetConnectedState(&mut flags, 0) != 0 },
        unsafe { GetKeyState(VK_CAPITAL as i32) & 1 != 0 },
        hit_test::BRIGHTNESS.load(Ordering::Relaxed),
        hit_test::DEVICES.swap(false, Ordering::Relaxed),
    )
}
