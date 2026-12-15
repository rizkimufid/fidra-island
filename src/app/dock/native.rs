//! Enumerate switchable windows and pick user-requested executable pins.
use super::Running;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    UI::{
        Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER,
            OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        WindowsAndMessaging::{
            EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
            IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindowAsync, SystemParametersInfoW,
            GWL_EXSTYLE, GW_OWNER, SPI_GETWORKAREA, SW_RESTORE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

pub(super) fn pick() -> Result<Option<PathBuf>, ()> {
    let mut path = vec![0u16; 32_768];
    let filter: Vec<_> = "Aplikasi Windows (*.exe)\0*.exe\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<_> = "Sematkan ke Fidra Dock\0".encode_utf16().collect();
    // All strings live until the synchronous dialog returns on this worker.
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    dialog.lpstrFile = path.as_mut_ptr();
    dialog.nMaxFile = path.len() as u32;
    dialog.Flags = OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_DONTADDTORECENT;
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err(())
        };
    }
    let end = path.iter().position(|&ch| ch == 0).ok_or(())?;
    Ok(Some(OsString::from_wide(&path[..end]).into()))
}

unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
    std::panic::catch_unwind(|| {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id()
            || pid == 0
            || IsWindowVisible(hwnd) == 0
            || !GetWindow(hwnd, GW_OWNER).is_null()
            || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
                != 0
        {
            return 1;
        }
        let mut cloaked = 0_u32;
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        let mut title = [0u16; 256];
        let len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
        if cloaked == 0 && len > 0 {
            let title = String::from_utf16_lossy(&title[..len as usize]);
            if title != "Program Manager" {
                // EnumWindows calls this synchronously with a pointer to the local vec.
                let list = &mut *(param as *mut Vec<Running>);
                list.push(Running {
                    title,
                    handle: hwnd as isize,
                    pid,
                });
            }
        }
        1
    })
    .unwrap_or(0)
}

pub(super) fn list() -> Vec<Running> {
    let mut list: Vec<Running> = Vec::new();
    unsafe {
        EnumWindows(Some(collect), (&mut list as *mut Vec<Running>) as LPARAM);
    }
    list.sort_by_key(|item| item.handle);
    list
}

pub(super) fn activate(item: &Running) -> bool {
    let hwnd = item.handle as HWND;
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != item.pid || IsWindowVisible(hwnd) == 0 {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd) != 0
    }
}

pub(super) fn position(window: &slint::Window, top: bool, folded: bool) {
    let mut area: RECT = unsafe { std::mem::zeroed() };
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) } == 0
    {
        return;
    }
    let scale = window.scale_factor();
    let x = area.left + (area.right - area.left - (560.0 * scale).round() as i32) / 2;
    let y = if top {
        area.top + (48.0 * scale).round() as i32
    } else {
        area.bottom - ((if folded { 10.0 } else { 94.0 }) * scale).round() as i32
    };
    window.set_position(slint::PhysicalPosition::new(x, y));
}
