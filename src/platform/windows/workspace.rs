//! Event-driven Windows workspace monitor detecting whether the frontmost visible
//! application window on Fidra Island's display is maximized or fullscreen.

use super::super::WorkspaceCallback;
use crate::logging;
use std::sync::{
    atomic::{AtomicBool, AtomicIsize, Ordering},
    OnceLock,
};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        Gdi::{
            GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
            MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
        },
    },
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, IsIconic,
            IsWindowVisible, IsZoomed, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZEEND, GWL_EXSTYLE, GWL_STYLE, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
            WINEVENT_SKIPOWNPROCESS, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_SYSTEM: AtomicIsize = AtomicIsize::new(0);
static HOOK_LOCATION: AtomicIsize = AtomicIsize::new(0);
static LAST_MAXIMIZED: AtomicBool = AtomicBool::new(false);
static WORKSPACE_CB: OnceLock<WorkspaceCallback> = OnceLock::new();

struct ZOrderScan {
    overlay_hwnd: HWND,
    primary_mon: HMONITOR,
    primary_rect: RECT,
    is_maximized: bool,
}

fn is_desktop_class(class_name: &str) -> bool {
    matches!(class_name, "Progman" | "WorkerW")
}

fn is_shell_chrome_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
            | "TaskListThumbnailWnd"
            | "ForegroundStaging"
    )
}

unsafe fn window_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        std::mem::size_of::<u32>() as u32,
    );
    hr == 0 && cloaked != 0
}

unsafe extern "system" fn enum_z_order_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let scan = &mut *(lparam as *mut ZOrderScan);
    if hwnd == scan.overlay_hwnd || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return 1;
    }

    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    if (style & WS_CHILD) != 0 {
        return 1;
    }

    if is_cloaked(hwnd) {
        return 1;
    }

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    if rect.right - rect.left < 120 || rect.bottom - rect.top < 80 {
        return 1;
    }

    if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) != scan.primary_mon {
        return 1;
    }

    let class_name = window_class_name(hwnd);
    if is_desktop_class(&class_name) {
        scan.is_maximized = false;
        return 0;
    }
    if is_shell_chrome_class(&class_name) {
        return 1;
    }

    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) != 0 {
        return 1;
    }

    let mon = scan.primary_rect;
    let covers_monitor = rect.left <= mon.left + 2
        && rect.top <= mon.top + 2
        && rect.right >= mon.right - 2
        && rect.bottom >= mon.bottom - 2;

    scan.is_maximized = IsZoomed(hwnd) != 0 || covers_monitor;
    0
}

unsafe fn detect_maximized_on_primary_monitor(overlay_hwnd: HWND) -> bool {
    let primary_mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    if GetMonitorInfoW(primary_mon, &mut info) == 0 {
        return false;
    }

    let mut scan = ZOrderScan {
        overlay_hwnd,
        primary_mon,
        primary_rect: info.rcMonitor,
        is_maximized: false,
    };
    EnumWindows(
        Some(enum_z_order_proc),
        (&mut scan as *mut ZOrderScan) as LPARAM,
    );
    scan.is_maximized
}

fn update_workspace_state(force_notify: bool) {
    let raw = OVERLAY_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    let maximized = unsafe { detect_maximized_on_primary_monitor(raw as HWND) };
    if LAST_MAXIMIZED.swap(maximized, Ordering::Relaxed) != maximized || force_notify {
        if let Some(cb) = WORKSPACE_CB.get() {
            cb(maximized);
        }
    }
}

/// Re-evaluates the frontmost window state on Fidra Island's display.
pub fn refresh_workspace_state() {
    update_workspace_state(false);
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if event == EVENT_OBJECT_LOCATIONCHANGE
            && (id_object != OBJID_WINDOW || id_child != 0 || hwnd.is_null())
        {
            return;
        }
        refresh_workspace_state();
    }));
}

/// Registers Win32 `SetWinEventHook` observers for foreground and maximized/fullscreen transitions.
pub unsafe fn install_workspace_hooks(overlay_hwnd: HWND, cb: WorkspaceCallback) {
    OVERLAY_HWND.store(overlay_hwnd as isize, Ordering::Relaxed);
    let _ = WORKSPACE_CB.set(cb);

    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hook_sys = SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MINIMIZEEND,
        std::ptr::null_mut(),
        Some(win_event_proc),
        0,
        0,
        flags,
    );
    if hook_sys.is_null() {
        logging::warn(
            "platform::workspace",
            "SetWinEventHook(FOREGROUND..MINIMIZEEND) failed",
        );
    } else {
        HOOK_SYSTEM.store(hook_sys as isize, Ordering::Relaxed);
    }

    let hook_loc = SetWinEventHook(
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_LOCATIONCHANGE,
        std::ptr::null_mut(),
        Some(win_event_proc),
        0,
        0,
        flags,
    );
    if hook_loc.is_null() {
        logging::warn(
            "platform::workspace",
            "SetWinEventHook(OBJECT_LOCATIONCHANGE) failed",
        );
    } else {
        HOOK_LOCATION.store(hook_loc as isize, Ordering::Relaxed);
    }

    update_workspace_state(true);
}

/// Unregisters active Win32 `SetWinEventHook` observers on shutdown.
pub unsafe fn uninstall_workspace_hooks() {
    for slot in [&HOOK_SYSTEM, &HOOK_LOCATION] {
        let raw = slot.swap(0, Ordering::Relaxed);
        if raw != 0 {
            UnhookWinEvent(raw as HWINEVENTHOOK);
        }
    }
}
