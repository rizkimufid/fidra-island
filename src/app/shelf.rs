//! Notch-accessible file references, opt-in clipboard history and local utilities.
//! File, clipboard, network and capture operations run outside the UI thread.
mod capture;
mod notch;
mod transfer;
fn remember(values: &mut Vec<String>, value: String, limit: usize) {
    values.retain(|v| v != &value);
    values.insert(0, value);
    values.truncate(limit);
}

#[cfg(windows)]
fn sequence() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}
#[cfg(not(windows))]
fn sequence() -> u32 {
    0
}

#[cfg(windows)]
fn clipboard(value: Option<String>) -> Option<String> {
    let mut board = arboard::Clipboard::new().ok()?;
    if let Some(text) = value {
        board.set_text(text).ok()?;
        Some(String::new())
    } else {
        board.get_text().ok()
    }
}
#[cfg(not(windows))]
fn clipboard(_: Option<String>) -> Option<String> {
    None
}

pub(super) fn start_notch(main: &crate::MainWindow) -> notch::NotchShelf {
    notch::start(main)
}

#[test]
fn history_is_unique_newest_first_and_bounded() {
    let mut items = vec![];
    for item in ["a", "b", "a", "c"] {
        remember(&mut items, item.to_string(), 2);
    }
    assert_eq!(items, ["c", "a"]);
}
