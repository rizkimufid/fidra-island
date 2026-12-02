//! Win32 window procedure, DPI-aware hit testing, cross-process layered
//! click-through (`WS_EX_LAYERED` + dynamic `WS_EX_TRANSPARENT`), and display events.

use super::super::{current_hit_test_state, is_point_in_island_contour, TrayAction, WINDOW_WIDTH};
use super::tray::{dispatch_tray_action, show_tray_menu, WM_TRAYICON};
use crate::logging;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows_sys::Win32::{
    Devices::HumanInterfaceDevice::{HID_USAGE_GENERIC_MOUSE, HID_USAGE_PAGE_GENERIC},
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::GetCapture,
        Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK},
        WindowsAndMessaging::{
            CallWindowProcW, DefWindowProcW, GetClientRect, GetCursorPos, GetSystemMetrics,
            GetWindowLongPtrW, IsWindowVisible, PostMessageW, SetLayeredWindowAttributes,
            SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST,
            LWA_ALPHA, MA_NOACTIVATE, SM_CXSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, WM_APP,
            WM_CAPTURECHANGED, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_INPUT,
            WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST,
            WM_RBUTTONUP, WNDPROC, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
            WS_EX_TRANSPARENT,
        },
    },
};

pub const WM_SYNC_HITTEST: u32 = WM_APP + 2;

pub static PREV_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static IS_CLICK_THROUGH: AtomicBool = AtomicBool::new(false);
static SYNC_PENDING: AtomicBool = AtomicBool::new(false);

pub fn request_hit_test_sync(hwnd: HWND) {
    if !hwnd.is_null() && !SYNC_PENDING.swap(true, Ordering::AcqRel) {
        unsafe {
            PostMessageW(hwnd, WM_SYNC_HITTEST, 0, 0);
        }
    }
}

pub unsafe fn register_mouse_input_sink(hwnd: HWND) {
    let device = RAWINPUTDEVICE {
        usUsagePage: HID_USAGE_PAGE_GENERIC,
        usUsage: HID_USAGE_GENERIC_MOUSE,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    if RegisterRawInputDevices(&device, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
        logging::warn(
            "platform::windows",
            "RegisterRawInputDevices(RIDEV_INPUTSINK) failed; cross-process hover entry may lag",
        );
    }
}

pub unsafe fn reposition_hwnd(hwnd: HWND) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let phys_w = if GetClientRect(hwnd, &mut rect) != 0 && rect.right > rect.left {
        rect.right - rect.left
    } else {
        WINDOW_WIDTH
    };
    let screen_width = GetSystemMetrics(SM_CXSCREEN);
    let x = (screen_width - phys_w).max(0) / 2;
    SetWindowPos(hwnd, HWND_TOPMOST, x, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
}

unsafe fn client_point_to_logical(hwnd: HWND, pt: POINT) -> (i32, i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let scale = if GetClientRect(hwnd, &mut rect) != 0 && rect.right > rect.left {
        ((rect.right - rect.left) as f32 / WINDOW_WIDTH as f32).max(1.0)
    } else {
        1.0
    };
    (
        (pt.x as f32 / scale).round() as i32,
        (pt.y as f32 / scale).round() as i32,
    )
}

pub unsafe fn sync_cursor_passthrough(hwnd: HWND, force_style: bool) {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
        return;
    }

    if !force_style && !IS_CLICK_THROUGH.load(Ordering::Relaxed) && GetCapture() == hwnd {
        return;
    }

    let mut pt = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut pt) == 0 {
        return;
    }
    ScreenToClient(hwnd, &mut pt);

    let (logical_x, logical_y) = client_point_to_logical(hwnd, pt);
    let inside = is_point_in_island_contour(logical_x, logical_y, current_hit_test_state());
    let passthrough = !inside;
    let prev = IS_CLICK_THROUGH.swap(passthrough, Ordering::Relaxed);

    if force_style || prev != passthrough {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let base = (ex_style | WS_EX_TOOLWINDOW as isize | WS_EX_LAYERED as isize)
            & !(WS_EX_APPWINDOW as isize);
        let desired = if passthrough {
            base | WS_EX_TRANSPARENT as isize
        } else {
            base & !(WS_EX_TRANSPARENT as isize)
        };

        if ex_style != desired {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
            if (ex_style & WS_EX_LAYERED as isize) == 0 || force_style {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
        }

        if passthrough && !prev {
            PostMessageW(hwnd, WM_MOUSELEAVE, 0, 0);
        } else if !passthrough && prev {
            let lparam =
                (((pt.y as i16 as u16 as usize) << 16) | (pt.x as i16 as u16 as usize)) as LPARAM;
            PostMessageW(hwnd, WM_MOUSEMOVE, 0, lparam);
        }
    }
}

pub unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        let hit_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            ScreenToClient(hwnd, &mut pt);

            let (logical_x, logical_y) = client_point_to_logical(hwnd, pt);
            if is_point_in_island_contour(logical_x, logical_y, current_hit_test_state()) {
                HTCLIENT as _
            } else {
                HTTRANSPARENT as _
            }
        }));

        if let Ok(code) = hit_result {
            return code;
        }
    } else if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    } else if msg == WM_INPUT {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sync_cursor_passthrough(hwnd, false);
        }));
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    } else if msg == WM_SYNC_HITTEST {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            SYNC_PENDING.store(false, Ordering::Release);
            sync_cursor_passthrough(hwnd, false);
        }));
        return 0;
    } else if msg == WM_MOUSEMOVE
        || msg == WM_LBUTTONUP
        || msg == WM_RBUTTONUP
        || msg == WM_CAPTURECHANGED
    {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sync_cursor_passthrough(hwnd, false);
        }));
    } else if msg == WM_TRAYICON {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                dispatch_tray_action(TrayAction::ToggleVisibility);
            }
        }));
        return 0;
    } else if msg == WM_DISPLAYCHANGE || msg == WM_DPICHANGED {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            logging::info(
                "platform::display",
                format!(
                    "Display/DPI change event received (msg=0x{msg:04X}); re-centering overlay"
                ),
            );
            reposition_hwnd(hwnd);
            super::workspace::refresh_workspace_state();
            sync_cursor_passthrough(hwnd, true);
        }));
    }

    let prev = PREV_WNDPROC.load(Ordering::Relaxed);
    if prev != 0 {
        let prev_proc = std::mem::transmute::<isize, WNDPROC>(prev);
        CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
