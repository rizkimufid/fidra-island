//! State application, telemetry helpers, and one-shot prayer location lookup.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
};

use slint::Weak;

use crate::{
    app::callbacks::persist_config,
    config::AppConfig,
    logging,
    media::{MediaSnapshot, ThumbnailUpdate},
    platform,
    prayer::{self, GeoLocation},
    MainWindow, MediaSourceRow, PrayerRow,
};

#[derive(Default)]
pub(crate) struct SystemStatusCache {
    pub time_str: String,
    pub battery_pct: Option<u8>,
    pub is_charging: Option<bool>,
    pub prayer_countdown: String,
    pub prayer_next_name: String,
    prayer_due: Option<std::time::Instant>,
    pub prayer_location_key: String,
}

pub(crate) fn apply_snapshot(window: &MainWindow, snapshot: MediaSnapshot) {
    if let Some((level, muted)) = snapshot.volume {
        if (window.get_volume_level() - level).abs() > 0.005 {
            window.set_volume_level(level);
        }
        if window.get_volume_muted() != muted {
            window.set_volume_muted(muted);
        }
    }
    window.set_selected_source_id(snapshot.selected_source_id);
    window.set_media_source_label(snapshot.source_label.clone().into());
    window.set_media_source_available(snapshot.source_available);
    if let Some(sources) = &snapshot.sources_update {
        let rows: Vec<MediaSourceRow> = sources
            .iter()
            .map(|source| MediaSourceRow {
                id: source.id,
                app: source.app.clone().into(),
                title: source.title.clone().into(),
                is_playing: source.is_playing,
                is_selected: source.is_selected,
            })
            .collect();
        window.set_media_sources(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
    let duration = snapshot.duration_seconds.max(0.0);
    let elapsed = if duration > 0.0 {
        snapshot.elapsed_seconds.clamp(0.0, duration)
    } else {
        snapshot.elapsed_seconds.max(0.0)
    };
    let progress = if duration > 0.0 {
        elapsed / duration
    } else {
        0.0
    };
    let remaining = (duration - elapsed).max(0.0);

    window.set_track_title(snapshot.title.into());
    window.set_artist_name(snapshot.artist.into());
    window.set_album_name(snapshot.album.into());
    window.set_elapsed_time(format_time(elapsed).into());
    window.set_duration_time(format_time(duration).into());
    window.set_remaining_time(
        if duration > 0.0 {
            format!("-{}", format_time(remaining))
        } else {
            "—".to_string()
        }
        .into(),
    );
    window.set_duration_seconds(duration);
    window.set_progress(progress);
    window.set_is_playing(snapshot.is_playing);

    // Update dominant ambient accent color
    let (r, g, b) = snapshot.ambient_color;
    window.set_ambient_color(slint::Color::from_rgb_u8(r, g, b));

    match snapshot.thumbnail {
        ThumbnailUpdate::Unchanged => {}
        ThumbnailUpdate::Cleared => {
            window.set_has_album_art(false);
        }
        ThumbnailUpdate::Updated(thumb_bytes) => {
            if let Ok(img) = slint::Image::load_from_data(&thumb_bytes, None) {
                window.set_album_art(img);
                window.set_has_album_art(true);
            } else {
                window.set_has_album_art(false);
            }
        }
    }
}

pub(crate) fn geo_from_config(cfg: &AppConfig) -> GeoLocation {
    GeoLocation {
        latitude: cfg.latitude,
        longitude: cfg.longitude,
        timezone_offset: cfg.timezone_offset,
    }
}

pub(crate) fn apply_prayer_location_labels(window: &MainWindow, cfg: &AppConfig) {
    window.set_prayer_location(
        prayer::format_location_header(&cfg.location_name, cfg.timezone_offset).into(),
    );
    window.set_prayer_timezone(prayer::timezone_full_label(cfg.timezone_offset).into());
}

pub(crate) fn push_prayer_schedule(window: &MainWindow, geo: GeoLocation, manual: &str) {
    let (p_status, schedule_items) = prayer::get_current_prayer_status(geo, manual);
    window.set_prayer_name(p_status.next_name.into());
    window.set_prayer_countdown(p_status.countdown_str.into());
    window.set_prayer_alert(p_status.is_alert);
    platform::set_prayer_alert(p_status.is_alert);

    let rows: Vec<PrayerRow> = schedule_items
        .into_iter()
        .map(|item| PrayerRow {
            name: item.name.into(),
            time_str: item.time_str.into(),
            is_next: item.is_next,
        })
        .collect();
    window.set_prayer_schedule(slint::ModelRc::new(slint::VecModel::from(rows)));
}

pub(crate) fn update_system_status(
    window: &MainWindow,
    shared_cfg: &Arc<Mutex<AppConfig>>,
    cache: &mut SystemStatusCache,
) {
    let status = platform::query_system_status();
    if cache.time_str != status.time_str {
        cache.time_str = status.time_str.clone();
        window.set_current_time_str(status.time_str.into());
    }
    if cache.battery_pct != Some(status.battery_pct) {
        cache.battery_pct = Some(status.battery_pct);
        let pct = status.battery_pct as f32 / 100.0;
        window.set_battery_level(pct);
        window.set_battery_arc_path(platform::get_battery_arc_path(pct).into());
    }
    if cache.is_charging != Some(status.is_charging) {
        if cache.is_charging.is_some() {
            super::desktop::indicate(
                window,
                format!(
                    "{}  {}%",
                    if status.is_charging {
                        "Mengisi daya"
                    } else {
                        "Baterai"
                    },
                    status.battery_pct
                ),
            );
        }
        cache.is_charging = Some(status.is_charging);
        window.set_is_charging(status.is_charging);
    }

    if window.get_prayer_enabled() {
        let cfg = shared_cfg.lock().map(|g| g.clone()).unwrap_or_default();
        let geo = geo_from_config(&cfg);
        let loc_key = format!(
            "{:.4},{:.4},{:.2},{},{}",
            cfg.latitude,
            cfg.longitude,
            cfg.timezone_offset,
            cfg.location_name,
            cfg.desktop.prayer_times
        );

        let (p_status, schedule_items) =
            prayer::get_current_prayer_status(geo, &cfg.desktop.prayer_times);
        if window.get_prayer_remaining() != p_status.seconds_remaining as i32 {
            window.set_prayer_remaining(p_status.seconds_remaining as i32);
            window.set_interval_progress(p_status.interval_progress);
            window.set_day_progress(p_status.day_progress);
        }
        let now = std::time::Instant::now();
        if cache.prayer_location_key == loc_key
            && cache.prayer_next_name == p_status.current_name
            && p_status.current_name != "Terbit"
            && cache.prayer_due.is_some_and(|due| {
                now.saturating_duration_since(due).as_secs() <= 10
                    && due.saturating_duration_since(now).as_secs() <= 10
            })
            && !window.get_quiet_mode()
            && !cfg.desktop.adhan.is_empty()
        {
            play_adhan(cfg.desktop.adhan.clone());
        }
        cache.prayer_due =
            Some(now + std::time::Duration::from_secs(p_status.seconds_remaining as u64));
        if cache.prayer_countdown != p_status.countdown_str
            || cache.prayer_next_name != p_status.next_name
            || cache.prayer_location_key != loc_key
        {
            cache.prayer_countdown = p_status.countdown_str.clone();
            cache.prayer_next_name = p_status.next_name.clone();
            cache.prayer_location_key = loc_key;

            apply_prayer_location_labels(window, &cfg);
            window.set_prayer_name(p_status.next_name.into());
            window.set_prayer_countdown(p_status.countdown_str.into());
            window.set_prayer_alert(p_status.is_alert);
            platform::set_prayer_alert(p_status.is_alert);

            let rows: Vec<PrayerRow> = schedule_items
                .into_iter()
                .map(|item| PrayerRow {
                    name: item.name.into(),
                    time_str: item.time_str.into(),
                    is_next: item.is_next,
                })
                .collect();
            window.set_prayer_schedule(slint::ModelRc::new(slint::VecModel::from(rows)));
        }
    }
}

fn play_adhan(path: String) {
    #[cfg(windows)]
    thread::spawn(move || {
        use windows_sys::Win32::Media::Audio::{
            PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT,
        };
        let file: Vec<_> = path.encode_utf16().chain([0]).collect();
        if unsafe {
            PlaySoundW(
                file.as_ptr(),
                std::ptr::null_mut(),
                SND_FILENAME | SND_NODEFAULT | SND_ASYNC,
            )
        } == 0
        {
            logging::warn("prayer", "Audio WAV tidak tersedia");
        }
    });
    #[cfg(not(windows))]
    drop(path);
}

/// Spawns a single non-blocking background geolocation lookup (debounced via `in_flight`).
///
/// Updates [`AppConfig`] on disk and immediately refreshes the Slint prayer card when resolved.
pub(crate) fn spawn_location_lookup(
    window: Weak<MainWindow>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    in_flight: Arc<AtomicBool>,
    reason: &'static str,
) {
    if in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let _ = window.upgrade_in_event_loop(|w| {
        w.set_prayer_locating(true);
    });

    thread::spawn(move || {
        let detected = prayer::fetch_current_location();

        if let Some(loc) = detected {
            persist_config(&shared_cfg, |c| {
                if c.desktop.manual_location && reason == "startup" {
                    return;
                }
                c.desktop.manual_location = false;
                c.latitude = loc.geo.latitude;
                c.longitude = loc.geo.longitude;
                c.timezone_offset = loc.geo.timezone_offset;
                c.location_name = loc.city_name.clone();
            });
            logging::info(
                "prayer::location",
                format!(
                    "Location resolved ({reason}): {} ({:.4}, {:.4}, UTC{:+.1})",
                    loc.city_name, loc.geo.latitude, loc.geo.longitude, loc.geo.timezone_offset
                ),
            );

            let updated_cfg = shared_cfg.lock().map(|g| g.clone()).unwrap_or_default();
            let _ = window.upgrade_in_event_loop(move |w| {
                apply_prayer_location_labels(&w, &updated_cfg);
                push_prayer_schedule(
                    &w,
                    geo_from_config(&updated_cfg),
                    &updated_cfg.desktop.prayer_times,
                );
                w.set_prayer_locating(false);
            });
        } else {
            let _ = window.upgrade_in_event_loop(|w| {
                w.set_prayer_locating(false);
            });
        }

        in_flight.store(false, Ordering::Release);
    });
}

/// Formats a non-negative duration in seconds as `MM:SS`.
pub(crate) fn format_time(seconds: f32) -> String {
    let seconds = seconds.max(0.0).round() as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_time_clamps_negative_and_formats_mm_ss() {
        assert_eq!(format_time(-5.0), "00:00");
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(65.4), "01:05");
        assert_eq!(format_time(65.6), "01:06");
        assert_eq!(format_time(3661.0), "61:01");
    }
}
