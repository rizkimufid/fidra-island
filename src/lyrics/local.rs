//! Durable local LRC imports keyed by the track's reported title and artist.

use super::{cache::cache_filename_for, parse_lrc, LyricsData};
use crate::config;
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_FILE_BYTES: u64 = 512 * 1024;

fn import_dir() -> PathBuf {
    config::config_path().with_file_name("imported-lyrics")
}

/// Loads previously imported lyrics for the reported track metadata.
pub(crate) fn load(title: &str, artist: &str) -> Option<LyricsData> {
    let path = import_dir().join(cache_filename_for(title, artist));
    let data: LyricsData = serde_json::from_reader(File::open(path).ok()?).ok()?;
    (!data.lines.is_empty()).then_some(data)
}

/// Validates and stores an LRC import for the captured track.
pub(crate) fn import(path: &Path, title: &str, artist: &str) -> io::Result<()> {
    store_lrc(path, &import_dir().join(cache_filename_for(title, artist)))
}

fn store_lrc(input: &Path, location: &Path) -> io::Result<()> {
    config::write_json(location, &read_lrc(input)?)
}

fn read_lrc(path: &Path) -> io::Result<LyricsData> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(invalid("Ukuran file .lrc melebihi 512 KB."));
    }

    let content =
        decode(&bytes).ok_or_else(|| invalid("Simpan .lrc sebagai UTF-8 atau UTF-16."))?;
    let lines = parse_lrc(&content);
    if lines.is_empty() {
        return Err(invalid("File .lrc tidak memiliki baris dengan cap waktu."));
    }
    Ok(LyricsData { lines })
}

fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.len() >= 2 {
        let (bom, body) = bytes.split_at(2);
        if bom == [0xff, 0xfe] || bom == [0xfe, 0xff] {
            if body.len() % 2 != 0 {
                return None;
            }
            let units: Vec<_> = body
                .chunks_exact(2)
                .map(|chunk| {
                    let pair = [chunk[0], chunk[1]];
                    if bom[0] == 0xff {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    }
                })
                .collect();
            return String::from_utf16(&units).ok();
        }
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_files_accept_unicode_boms_and_reject_invalid_data() {
        let sample = "[00:05.00]Pagi yang cerah";
        let mut encoded = vec![0xff, 0xfe];
        encoded.extend(sample.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&encoded).as_deref(), Some(sample));
        assert_eq!(decode(b"\xef\xbb\xbfhello").as_deref(), Some("hello"));
        assert!(decode(&[0xfe, 0xff, 0x00]).is_none());
        assert!(parse_lrc("[NaN:12]Bad timestamp").is_empty());
    }

    #[test]
    fn a_bad_import_preserves_the_previously_saved_lyrics() {
        let dir = std::env::temp_dir().join(format!("fidra-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("input.lrc");
        let target = dir.join("song.json");

        std::fs::write(&input, "[00:05.00]Original line").unwrap();
        store_lrc(&input, &target).unwrap();
        std::fs::write(&input, "[00:12.00]Replacement line").unwrap();
        store_lrc(&input, &target).unwrap();
        std::fs::write(&input, "Missing timestamps").unwrap();
        assert!(store_lrc(&input, &target).is_err());

        let saved: LyricsData = serde_json::from_reader(File::open(&target).unwrap()).unwrap();
        assert_eq!(saved.lines[0].text, "Replacement line");
        let _ = std::fs::remove_dir_all(dir);
    }
}
