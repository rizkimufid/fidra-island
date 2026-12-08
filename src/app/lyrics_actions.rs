//! Source selection and local import callbacks for the lyrics picker.

use super::callbacks::persist_config;
use crate::{
    config::AppConfig,
    logging,
    lyrics::{local, LyricsSource},
    media::MediaCommand,
    platform, MainWindow,
};
use slint::ComponentHandle;
use std::{
    io,
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub(super) fn wire(
    window: &MainWindow,
    commands: mpsc::Sender<MediaCommand>,
    config: Arc<Mutex<AppConfig>>,
) {
    let weak = window.as_weak();
    let select_tx = commands.clone();
    let select_config = Arc::clone(&config);
    window.on_select_lyrics_source(move |index| {
        if let (Some(w), Some(source)) = (weak.upgrade(), LyricsSource::from_ui_index(index)) {
            if w.get_lyrics_source() != index {
                select(&w, source, &select_tx, &select_config);
            }
        }
    });

    let weak = window.as_weak();
    window.on_import_lyrics(move || {
        let Some(window) = weak.upgrade() else { return };
        if window.get_lyrics_import_busy() {
            return;
        }
        let title = window.get_track_title();
        let artist = window.get_artist_name();
        if title.is_empty() || title == "No Media Playing" {
            window.set_lyrics_import_message("Pilih lagu sebelum mengimpor.".into());
            return;
        }
        window.set_lyrics_import_busy(true);
        window.set_lyrics_import_message("Pilih file .lrc di dialog Windows.".into());

        let weak = weak.clone();
        let commands = commands.clone();
        let config = Arc::clone(&config);
        thread::spawn(move || {
            let result = platform::pick_lrc_file().and_then(|path| {
                path.map(|path| local::import(&path, &title, &artist))
                    .transpose()
            });
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_lyrics_import_busy(false);
                let message = match result {
                    Ok(Some(())) => {
                        if title == w.get_track_title() && artist == w.get_artist_name() {
                            select(&w, LyricsSource::Auto, &commands, &config);
                        }
                        format!("Lirik lokal tersimpan untuk {title}.")
                    }
                    Ok(None) => String::new(),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::InvalidData | io::ErrorKind::Unsupported
                        ) =>
                    {
                        error.to_string()
                    }
                    Err(error) => {
                        logging::warn("lyrics::local", format!("LRC import failed: {error}"));
                        "File .lrc gagal diimpor.".to_owned()
                    }
                };
                w.set_lyrics_import_message(message.into());
            });
        });
    });
}

fn select(
    window: &MainWindow,
    source: LyricsSource,
    commands: &mpsc::Sender<MediaCommand>,
    config: &Arc<Mutex<AppConfig>>,
) {
    if window.get_lyrics_source() != source.ui_index() {
        window.set_lyrics_source(source.ui_index());
        persist_config(config, |cfg| cfg.lyrics_source = source);
    }
    let _ = commands.send(MediaCommand::SetLyricsSource(source));
}
