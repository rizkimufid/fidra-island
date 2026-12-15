//! Native file pickers for explicitly requested local file selections.

use std::{ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

fn pick(filter: &str, title: &str) -> io::Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32_768];
    let filter: Vec<_> = filter.encode_utf16().collect();
    let mut title: Vec<_> = title.encode_utf16().collect();
    title.push(0);
    // The initialized pointers live until the dialog closes on this worker thread.
    let mut options: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    options.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    options.lpstrFilter = filter.as_ptr();
    options.lpstrTitle = title.as_ptr();
    options.lpstrFile = path.as_mut_ptr();
    options.nMaxFile = path.len() as u32;
    options.Flags = OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_DONTADDTORECENT;

    if unsafe { GetOpenFileNameW(&mut options) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(io::Error::other(format!(
                "GetOpenFileNameW failed: {error:#x}"
            )))
        };
    }

    let end = path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len());
    Ok(Some(OsString::from_wide(&path[..end]).into()))
}

/// Opens the Windows file picker for an explicitly requested local file reference.
pub fn pick_file() -> io::Result<Option<PathBuf>> {
    pick(
        "Semua berkas (*.*)\0*.*\0\0",
        "Tambahkan referensi lokal ke Rak",
    )
}

/// Opens the Windows file picker for an explicitly requested LRC import.
pub fn pick_lrc_file() -> io::Result<Option<PathBuf>> {
    pick(
        "Lirik tersinkron (*.lrc)\0*.lrc\0\0",
        "Impor lirik untuk lagu ini",
    )
}
