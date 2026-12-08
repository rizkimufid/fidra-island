//! Background lyric lookup with local imports and ordered catalog fallback.

use crate::lyrics::{self, LyricsData, LyricsSource};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

const CACHE_CAPACITY: usize = 64;

pub(super) struct Request {
    pub id: u64,
    pub source: LyricsSource,
    pub title: String,
    pub artist: String,
    pub duration: f64,
}

pub(super) struct Resolved {
    pub source: LyricsSource,
    pub data: LyricsData,
}

pub(super) struct Worker {
    pub requests: mpsc::Sender<Request>,
    pub results: mpsc::Receiver<(u64, Option<Resolved>)>,
}

pub(super) fn start(shutdown: Arc<AtomicBool>) -> Worker {
    let (requests, inbox) = mpsc::channel::<Request>();
    let (outbox, results) = mpsc::channel();
    thread::spawn(move || {
        let mut cache = HashMap::new();

        while let Ok(mut request) = inbox.recv() {
            if shutdown.load(Ordering::Relaxed) {
                break;
            }
            while let Ok(newer) = inbox.try_recv() {
                request = newer;
            }

            let result = resolve(request.source, |source| {
                if source == LyricsSource::Local {
                    return lyrics::local::load(&request.title, &request.artist);
                }

                let key = (
                    source,
                    request.title.clone(),
                    request.artist.clone(),
                    request.duration.round() as u64,
                );
                if cache.len() >= CACHE_CAPACITY && !cache.contains_key(&key) {
                    cache.clear();
                }
                cache
                    .entry(key)
                    .or_insert_with(|| {
                        lyrics::fetch_online(
                            source,
                            &request.title,
                            &request.artist,
                            request.duration,
                        )
                    })
                    .clone()
            });

            if outbox.send((request.id, result)).is_err() {
                break;
            }
        }
    });
    Worker { requests, results }
}

fn resolve(
    source: LyricsSource,
    mut lookup: impl FnMut(LyricsSource) -> Option<LyricsData>,
) -> Option<Resolved> {
    let order = [
        LyricsSource::Local,
        LyricsSource::Lrclib,
        LyricsSource::NetEase,
    ];
    let sources = if source == LyricsSource::Auto {
        &order[..]
    } else {
        std::slice::from_ref(&source)
    };

    sources
        .iter()
        .find_map(|&source| lookup(source).map(|data| Resolved { source, data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_uses_local_first_and_falls_back_to_netease() {
        for expected_order in [
            vec![LyricsSource::Local],
            vec![
                LyricsSource::Local,
                LyricsSource::Lrclib,
                LyricsSource::NetEase,
            ],
        ] {
            let matched = *expected_order.last().unwrap();
            let mut calls = Vec::new();
            let result = resolve(LyricsSource::Auto, |source| {
                calls.push(source);
                (source == matched).then(LyricsData::default)
            });
            assert_eq!(calls, expected_order);
            assert_eq!(result.unwrap().source, matched);
        }
    }

    #[test]
    fn manual_choice_never_queries_the_other_sources() {
        for selected in [
            LyricsSource::Lrclib,
            LyricsSource::NetEase,
            LyricsSource::Local,
        ] {
            let result = resolve(selected, |source| {
                assert_eq!(source, selected);
                None
            });
            assert!(result.is_none());
        }
    }
}
