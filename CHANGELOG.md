# Changelog

All notable changes to **Fidra Island** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Added a compact clock, floating layout, quiet mode, optional system indicators, page ordering, a first-run guide and desktop preferences accessible from the notch and tray.
- Added agenda, notes, water goals and history, desktop widgets, an optional application Dock, Top Bar and Control Center.
- Added in-notch Catatan and Air Minum pages backed by the existing daily journal worker; page IDs 0â€“4 remain stable.
- Fixed Air minum layout clipping so target adjustment, save status and hydration history remain visible inside the notch.
- Added a Dock settings page inside the notch for activation, pinned app management, ordering, and desktop Dock preferences; the Dock launcher remains a separate desktop window.
- Split Dock settings into Preferences and Pins tabs with a scrollable pin list; pinning apps is available before the desktop Dock is enabled.
- Preserve Agenda drafts after failed writes and remove abandoned temporary JSON files when atomic persistence fails.
- Removed activity shortcuts from Settings so the settings window now focuses on preferences; activities are entered from the notch feature menu.
- Added the in-notch Rak & clipboard page with local file references, native file picking, notch drag-and-drop, and explicitly enabled, memory-only clipboard history. Phone transfer, local camera preview and single-utterance dictation now run from the same notch page.
- Warned on both the notch and phone upload page that local transfer uses unencrypted HTTP and should run on a trusted private Wi-Fi network; displayed the session and file-size limits before starting.
- Added Control Center as a notch page for playback, volume, mute, quiet mode, floating layout, Top Bar and Preferences.
- Moved the 11-widget manager into the notch, including activation, placement lock, pinning, size, theme, opacity, reset and weather/gallery source settings.
- Added file drop handling to the notch shelf page; dropped paths are validated and persisted by its background worker.
- Added prayer city presets, manual prayer times, a countdown arc and optional user-provided WAV playback.

- Added Waktu with focus and break presets, an adjustable countdown, and a separate stopwatch. Timing survives sleep and restart.
- Added a lyrics source picker with automatic local LRC, LRCLIB, then NetEase fallback. Import a timed `.lrc` per track or pick a single source.
- Hovering the page dots extends the bottom of the island to reveal a capsule with music, prayer, and notification icons. Clicking an icon slides the selection highlight and crossfades the content in the direction of navigation.
- Blended media settings into the island surface and animated player and settings content as connected layers.
- Enlarged media settings into a full-width island view, improved source row readability, and made volume fill and endpoints unambiguous.
- Fixed the island collapsing when the media source panel opens.
- Added a live GSMTC media source picker with Auto and manual session selection. The selected session stays explicit if it disappears.
- Added master volume and mute controls for the default Windows output endpoint in the media source panel.
- Added optional Windows notification pills and a session-only notification center. A tray toggle requests Windows permission; message previews remain off by default.
- Added snapshot polling when Windows does not expose notification change events to an unpackaged app, so portable builds can receive supported Windows notifications after permission is granted.
- Added an optional signed sparse identity package build path for event-driven listening in the Inno installer.

### Added
- **Maximized-Window Auto-Tuck ("Ciutan Kecil") & Instant Hover-Expand (`src/platform/windows/workspace.rs`, `src/platform/contour.rs`, `ui/main.slint`, `ui/components/compact_layer.slint`, `ui/components/ear_flares.slint`):** Event-driven Win32 `SetWinEventHook` observer detects whether the frontmost visible application window on the primary monitor is maximized or fullscreen (with `DWMWA_CLOAKED` and shell chrome filtering, `0%` idle CPU). When maximized/fullscreenâ€”unless `lyrics-enabled` (expanded lyrics toggle) or `prayer-alert` is activeâ€”the unexpanded island morphs via bidirectional organic spring physics (`340â€“350ms` width overshoot, `300â€“310ms` height/corner/ear-flare spring, smooth `22px` tucked wings, and `CompactLayer` crossfade + bezel-glide without status-pill flashes) into a `96 x 8px` top-edge meniscus (`140px` including wings) (`38 x 2px` tapered spring-animated accent bar) so browser tabs and title bars remain completely unobstructed and click-through. Hovering either the tucked sliver or compact poni expands immediately with `0ms` delay, stabilized by an unclipped `expand-hover-guard` and synchronized 3-wave content cascade (`35ms` / `75ms` / `110ms`).
- **One-Shot Startup Geolocation & Manual Relocate (`src/prayer/location.rs`, `ui/components/prayer_card.slint`):** Resolves city, coordinates, and UTC offset once when Fidra Island launches (no continuous realtime polling) via a non-blocking multi-provider IP geolocation chain (`ipwho.is` â†’ `ip-api.com` â†’ `geojs.io`), persists the result in `config.json` for instant offline use, and adds a **Relocate** micro-pill button (`assets/icons/locate-fixed.svg`) on the Prayer Card header to refresh location on demand. Also locks all 6 prayer cards to strictly equal symmetrical widths (`min-width: 0px; preferred-width: 0px; horizontal-stretch: 1`).
- **Jadwal Sholat 2-Page Carousel Slider (`ui/components/prayer_card.slint`):** Full 6-prayer schedule card (Subuh, Terbit, Dzuhur, Ashar, Maghrib, Isya) accessible as Page 2 in expanded mode with smooth horizontal slide animation (`cubic-bezier(0.22, 1.0, 0.36, 1.0)`), clickable pagination dots, top toolbar moon icon toggle, next-prayer glowing cards, and DPI-aware hit-test synchronization.
- **Jadwal Sholat (Prayer Times Countdown):** Built-in offline astronomical solar calculation (`src/prayer.rs`) aligning with Indonesian Kemenag (Subuh 20Â°, Isya 18Â°, Ihtiyat +2m) and global standards. Features an ambient countdown pill (`assets/icons/moon.svg`) in the compact island showing the next prayer (e.g. *Ashar 45m*), with emergency pulse alert during the final 2 minutes before adhan. Configurable coordinates (defaults to Jakarta UTC+7) persistent in `%APPDATA%\FidraIsland\config.json`.
- **CJK Transliteration (Romaji/Pinyin/Hangul Latin):** Added automatic romanization for East Asian lyrics (Japanese via `kakasi`, Chinese via `pinyin` with tone marks, and Korean via Revised Romanization algorithmic mapping in `src/lyrics/romanize.rs`). Subtitles render cleanly below active CJK lyric lines in Plus Jakarta Sans. Includes an on/off toggle button (`assets/icons/languages.svg`) in the top-right toolbar with state saved to `%APPDATA%\FidraIsland\config.json` (defaults to enabled).
- **Bundled typography:** Plus Jakarta Sans (Regular/Bold) is now the single UI typeface; lyric lines containing Japanese script (hiragana, katakana, CJK) render in LINE Seed JP (Regular/Bold). Fonts live in `assets/fonts/` with their SIL OFL 1.1 licenses and are embedded in the binary (~7.7 MB total).
- `FIDRA_SYNC_DEBUG=1` environment variable enables verbose GSMTC timeline logging (`media::sync`) to diagnose browser-specific lyric desync.
- **Dynamic Cover Art Ambient Glow:** Fast downsampled (24x24) dominant color extractor (`src/media/color.rs`) scoring vibrant saturation to pass dynamic `ambient-color` into Slint's `@radial-gradient` and progress bar accent.
- **Specular Hardware Top Rim:** 1px glass specular highlight across the island top container for physical bezel realism.
- **Kinetic Waterfall Lyric Animation:** Smooth continuous vertical waterfall stream in `ui/components/lyrics_column.slint`, interpolating line positions and typography scale (12px to 15.5px) with spring deceleration curves (`cubic-bezier(0.16, 1.0, 0.3, 1.0)`).
- **Strict < 500 LOC Modular Architecture:** Decomposed monolithic UI and application logic to adhere strictly to the rule:
  - `src/app/{mod.rs, callbacks.rs}`
  - `src/platform/windows/{mod.rs, hit_test.rs, tray.rs}`
  - `src/media/{mod.rs, color.rs, gsmtc.rs, stub.rs}`
  - `src/lyrics/{mod.rs, parser.rs, cache.rs, client.rs}`
  - `ui/components/{compact_layer.slint, player_column.slint, lyrics_column.slint, ear_flares.slint}`
- **Companion Widget Roadmap:** Expanded `docs/roadmap.md` with detailed architecture and milestones for Hydration / Water Reminder, Prayer Times (Jadwal Sholat), and Daily Task Companion.
- Persistent lyrics disk cache (`%LOCALAPPDATA%\FidraIsland\cache\lyrics\`) with positive (14-day) and negative (2-day) TTL for instant offline playback.
- Inno Setup installer script (`packaging/installer.iss`) for single-click Windows per-user installation with desktop shortcut and uninstaller.
- Automated GitHub Actions release pipeline (`.github/workflows/release.yml`) building portable ZIP, installer setup, and `SHA256SUMS.txt` on version tags.
- Native Windows System Tray icon and context menu (*Show/Hide*, *Synced Lyrics*, *Launch at Startup*, *Open Logs Folder*, *Quit*) with clean `NIM_DELETE` teardown.
- Atomic persistent JSON configuration (`%APPDATA%\FidraIsland\config.json`) preserving `lyrics_enabled`, `is_pinned`, and `launch_at_startup`.
- Windows Registry sign-in auto-start support (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- Rotating structured file logger (`%LOCALAPPDATA%\FidraIsland\logs\fidra-island.log`, `2 MiB` rotation).
- Automatic overlay re-centering on `WM_DISPLAYCHANGE` and `WM_DPICHANGED`.
- Explicit RAII COM MTA initialization (`ComGuard`) on the media worker thread.
- Modularized Rust codebase (`src/app.rs`, `src/config.rs`, `src/logging.rs`, `src/platform/`) and Slint UI components (`ui/components/{battery_ring,equalizer,controls}.slint`).
- Production documentation suite (`AGENTS.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `docs/architecture/`, `docs/design/`, `docs/adr/`, `docs/guides/`, `docs/roadmap.md`).
- GitHub Actions CI workflow (`.github/workflows/ci.yml`) running `cargo fmt`, `cargo clippy`, `cargo test`, and `cargo doc`.
- Unit test suites for LRC parsing, word-sync tag stripping, `[offset:]` support, metadata sanitization, lyric context lookup, time formatting, and battery arc geometry.
- Bounded in-memory lyric cache (`64` tracks) and channel request deduplication on rapid track skips.
- Graceful shutdown signaling for background worker threads on event loop exit.
- `[profile.release]` optimizations (`opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `strip = true`).

### Changed
- Adjusted the expanded lyric ribbon to four visible entries (one previous, active, two upcoming) while preserving smooth scrolling and wrapped text.
- Added a persistent LRCLIB/NetEase source selector in the expanded toolbar; switching source reloads the current track and keeps provider caches separate.
- Expanded lyrics now show the active line with up to two lines on each side, use compact content-based spacing, wrap long lyrics and romanized subtitles, and scroll the persistent ribbon smoothly as the active line advances.
- Unified product and crate naming to **Fidra Island** (`fidra-island`).
- Removed `docs` and `Cargo.lock` from `.gitignore` so documentation and lockfile are version-controlled.
- Replaced per-poll thumbnail cloning with incremental `ThumbnailUpdate` deltas.
- Pre-compiled metadata cleanup regexes and shared a pooled `ureq::Agent` with a compliant `User-Agent` header.
- Deduplicated system clock and battery updates (5-second refresh, mutating Slint only on value change).
- Stopped equalizer timer completely when playback is paused for true zero-CPU idle.

### Removed
- Removed unused mockup audio icons (`volume-*.svg`, `mic.svg`) from `assets/icons/`.

### Fixed
- Smoothed the compact to tucked transition with a single continuous BÃ©zier shell and tapered indicator; aligned click-through hit-testing with the shell's curved wings and lower corners.
- Eliminated the invisible click-blocking wall around and underneath the overlay by deferring Win32 `HWND` lookup/subclassing via `raw-window-handle-06` until the real `MainWindow` is created inside the event loop (instead of accidentally capturing `winit`'s `0x0` helper window), implementing true cross-process click-through via `WS_EX_LAYERED` + dynamic `WS_EX_TRANSPARENT` driven by zero-idle `WM_INPUT` (`RIDEV_INPUTSINK`) and `MA_NOACTIVATE`, and tightening hit-test contour geometry to match top `14px` ear flares, `184px` expanded height, and rounded bottom corners.
- Fixed DPI scaling mismatch in `position_overlay()` and Win32 `WM_NCHITTEST` hit-testing on >100% Windows displays.
- Fixed `always-on-top` dropping `HWND_TOPMOST` when unpinning the island.
- Added `std::panic::catch_unwind` FFI panic boundary inside Win32 `window_proc`.
- Fixed raw `<mm:ss.xx>` word-sync tags leaking into `LyricLine.text`.
- Fixed overlapping lyric line transition timers using a generation counter.
- Synchronized Win32 hit-test island widths with `ui/main.slint` clamp and hover dimensions.

## [0.1.0] - 2026-11-25

### Added
- Initial Rust + Slint Dynamic Island prototype with Windows GSMTC media control, LRCLIB synced lyrics, Win32 click-through, and compact/expanded morphing UI.
