//! Read shared application properties or load an explicitly configured external source.
use std::{thread, time::Duration};

use serde::Deserialize;
use slint::{ComponentHandle, SharedString, Timer, TimerMode};

use crate::{lyrics::client::http_agent, DesktopWidget, MainWindow};

pub(super) fn value(i: usize, main: &MainWindow) -> SharedString {
    match i {
        0 => main.get_current_time_str(),
        1 => {
            // Make midnight follow the existing local clock binding.
            let _ = main.get_current_time_str();
            local_date()
        }
        2 => format!(
            "{:.0}%{}",
            main.get_battery_level().clamp(0.0, 1.0) * 100.,
            if main.get_is_charging() {
                " · Mengisi"
            } else {
                ""
            }
        )
        .into(),
        3 => format!("{}\n{}", main.get_track_title(), main.get_artist_name()).into(),
        4 if main.get_prayer_enabled() => format!(
            "{}\n{}",
            main.get_prayer_name(),
            main.get_prayer_countdown()
        )
        .into(),
        4 => "Salat nonaktif".into(),
        5 => main.get_timer_view().countdown,
        8 => {
            let note = main.get_daily_notes();
            if note.trim().is_empty() {
                "Belum ada catatan".into()
            } else {
                note
            }
        }
        9 => main.get_daily_task_summary(),
        10 => format!(
            "{} / {} ml",
            main.get_daily_water_total(),
            main.get_daily_water_goal()
        )
        .into(),
        _ => "".into(),
    }
}

#[cfg(windows)]
fn local_date() -> SharedString {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: the output points to a valid, writable SYSTEMTIME.
    unsafe { GetLocalTime(&mut t) };
    let month = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    format!("{} {} {}", t.wDay, month[t.wMonth as usize - 1], t.wYear).into()
}

#[cfg(not(windows))]
fn local_date() -> SharedString {
    "Tanggal Windows".into()
}

pub(super) fn coords(s: &str) -> Option<(f64, f64)> {
    let (lat, lon) = s.split_once(',')?;
    let lat = lat.trim().parse::<f64>().ok()?;
    let lon = lon.trim().parse::<f64>().ok()?;
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

#[derive(Deserialize)]
struct Weather {
    current: Conditions,
}

#[derive(Deserialize)]
struct Conditions {
    temperature_2m: f64,
    relative_humidity_2m: f64,
}

fn conditions((lat, lon): (f64, f64)) -> Option<String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m"
    );
    let response: Weather = http_agent()
        .get(url.as_str())
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    let current = response.current;
    Some(format!(
        "{:.1} °C · {:.0}% RH\nOpen-Meteo",
        current.temperature_2m, current.relative_humidity_2m
    ))
}

fn photo(path: &str) -> Option<image::RgbaImage> {
    let path = std::path::Path::new(path);
    if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") {
        return None;
    }
    let mut reader = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    Some(reader.decode().ok()?.thumbnail(640, 640).to_rgba8())
}

pub(super) fn start(view: &DesktopWidget, i: usize, source: &str) -> Option<Timer> {
    if !matches!(i, 6 | 7) {
        return None;
    }
    if source.is_empty() {
        view.set_result("Atur sumber di Widget desktop".into());
        return None;
    }
    view.set_result("Memuat…".into());
    let weak = view.as_weak();
    if i == 7 {
        let path = source.to_owned();
        thread::spawn(move || {
            let result = photo(&path);
            let _ = weak.upgrade_in_event_loop(move |w| {
                if let Some(rgba) = result {
                    let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                        rgba.as_raw(),
                        rgba.width(),
                        rgba.height(),
                    );
                    w.set_photo(slint::Image::from_rgba8(pixels));
                    w.set_has_photo(true);
                } else {
                    w.set_result("Gambar tidak dapat dimuat".into());
                }
            });
        });
        return None;
    }
    let coordinates = coords(source)?;
    let update = move || {
        let target = weak.clone();
        thread::spawn(move || {
            let result = conditions(coordinates).unwrap_or_else(|| "Cuaca tidak tersedia".into());
            let _ = target.upgrade_in_event_loop(move |w| w.set_result(result.into()));
        });
    };
    update();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(1800), update);
    Some(timer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_valid_explicit_coordinates_can_reach_weather_service() {
        assert_eq!(coords("-6.2, 106.8"), Some((-6.2, 106.8)));
        for invalid in ["", "-91,0", "0,181", "NaN,0", "1,2&x=3"] {
            assert_eq!(coords(invalid), None);
        }
    }
}
