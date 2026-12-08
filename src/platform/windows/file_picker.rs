//! Native file picker for explicitly requested local lyric imports.

use std::{ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

/// Opens the Windows file picker on the calling worker and returns the selected LRC path.
pub fn pick_lrc_file() -> io::Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32_768];
    let filter: Vec<_> = "Lirik tersinkron (*.lrc)\0*.lrc\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<_> = "Impor lirik untuk lagu ini\0".encode_utf16().collect();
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
