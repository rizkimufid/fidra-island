# System Architecture Overview

Fidra Island uses dedicated workers for media, lyrics, tray actions, and optional Windows notifications to keep the Slint UI responsive while interacting with WinRT APIs and remote HTTP lyrics endpoints.

## High-Level Threading & Data Flow

```mermaid
flowchart LR
    subgraph UI["Main Thread (Slint Event Loop + Win32 WndProc)"]
        SlintUI["MainWindow (ui/main.slint)"]
        Panel["Preferences"]
        Views["Notch activities, Shelf, Control Center and Widget Settings"]
        Bar["Top Bar and independent widgets"]
        SlintUI --> Panel --> Views
        SlintUI --> Bar
        HitTest["Win32 Layered Passthrough<br/>(WS_EX_TRANSPARENT + WM_INPUT + WM_NCHITTEST)"]
        Timers["UI timers<br/>(equalizer, system status, hover, Waktu)"]
    end

    Panel --> Writer["Ordered JSON writer"]
    Views --> Writer
    SlintUI <--> Journal["Daily worker and daily.json"]
    SlintUI <--> ShelfState["Notch ShelfState"]
    ShelfState --> ShelfWorker["Notch shelf worker"]
    ShelfWorker --> ShelfState
    Views <--> ShelfState
    Views <--> Session["Explicit LAN, camera or dictation sessions"]
    Views <--> Sources["Optional weather, photo and Dock discovery jobs"]
    Journal --> Bar

    subgraph Media["Media Worker Thread"]
        Controller["MediaController<br/>(Windows GSMTC)"]
        Volume["Core Audio default output<br/>(master level + mute)"]
        Timeline["Timeline Extrapolator<br/>(100ns FileTime delta)"]
        LyricCtx["LyricContext Resolver"]
    end

    subgraph Lyrics["Lyric Fetcher Thread"]
        Dedup["Request Deduplicator<br/>+ 64-entry Cache"]
        Providers["Local LRC, LRCLIB, NetEase<br/>(shared parser and HTTP agent)"]
    end

    Importer["On-demand LRC import worker<br/>Native picker and local storage"]

    subgraph Notify["Notification Listener Worker"]
        Listener["WinRT NotificationChanged"]
        Snapshots["Toast snapshot fallback<br/>1.5 s while enabled"]
        Queue["Bounded pill queue"]
    end

    SlintUI -- "mpsc::Sender<MediaCommand>" --> Controller
    Controller -- "Weak::upgrade_in_event_loop" --> SlintUI
    Controller -- "mpsc (request ID, metadata, selected source)" --> Dedup
    Dedup --> Providers
    Providers -- "mpsc (request ID, resolved source, LyricsData)" --> LyricCtx
    SlintUI -- "explicit file import" --> Importer
    Importer -- "Weak::upgrade_in_event_loop" --> SlintUI
    SlintUI -- "source selection + MediaCommand" --> Controller
    SlintUI -- "volume/mute MediaCommand" --> Volume
    Volume -- "volume snapshot via upgrade_in_event_loop" --> SlintUI
    SlintUI -. "AtomicBool / AtomicI32" .-> HitTest
    SlintUI -- "UI-thread RequestAccessAsync" --> Listener
    Listener -. "subscription unavailable" .-> Snapshots
    Listener --> Queue
    Snapshots --> Queue
    Queue -- "Weak::upgrade_in_event_loop" --> SlintUI
```

## Layer Responsibilities

### 1. Presentation Layer (`ui/main.slint`)
- Fixed `680px x 220px` logical transparent root `Window` (`no-frame: true`, `always-on-top: true`).
- Unified morphing wrapper (`island-wrapper`) combining the obsidian `island` body and synchronized left/right tangential ear flares (`14px` each).
- Persistent Compact and Expanded layers controlled via opacity and layout animations.
- Emits user intents through callbacks such as `toggle-playback`, `select-lyrics-source`, `import-lyrics`, and `timer-action`.
- The carousel hosts Media, Prayer, Notifications, Timer, Agenda, Notes, Water, Shelf, Control Center, Widget settings and Dock settings. Stable page IDs are `0` through `10`; Notes and Water use the daily journal worker, Shelf uses a command-driven worker exposed through `ShelfState`, while `WidgetState` and `DockState` configure their independent desktop windows.

### Companion windows

The event loop owns desktop companion handles. Callbacks back to the main window use weak references. Widgets share Slint properties instead of opening extra GSMTC sessions. The optional Top Bar opens the control center, which forwards transport and audio actions to the existing media worker. Volume reads run when a volume UI is open or indicators are enabled. Quiet mode suppresses transient banners, timer and hydration sounds, and new adhan playback.

Preferences, timer state, Dock settings and widget layouts use an ordered writer flushed on event loop exit. Dock settings are edited from notch page ID `10` through shared `DockState`; the launcher remains an independent window. The daily worker owns its journal, wakes on commands, local day changes and enabled reminders, and drains pending commands on shutdown. The notch Shelf worker blocks on commands while clipboard history is disabled; its clipboard reader runs only after explicit opt-in. Transfer and camera/dictation controls live in the notch; network sessions and device workers start only on explicit requests and stop when the user leaves the activity. Desktop widgets and the Dock remain independent windows. See [ADR 0014](../adr/0014-notch-first-activities.md).

### 2. Application, Config, Logging & Platform Layer (`src/app/mod.rs`, `src/config.rs`, `src/logging.rs`, `src/platform/`)
- `src/main.rs` is a thin entrypoint delegating to `app::run()`.
- `src/app.rs` owns the Slint event loop, UI timers, zero-CPU blocking tray action dispatcher, and thread-safe bridges (`mpsc` channels, `Arc<Mutex<LyricContext>>`, atomics).
- `src/config.rs` atomically loads/saves user preferences, including notification enablement and opt-in message previews, in `%APPDATA%\FidraIsland\config.json`.
- `src/logging.rs` writes UTC structured logs with `2 MiB` rotation under `%LOCALAPPDATA%\FidraIsland\logs\fidra-island.log`.
- `src/platform/` (`windows/` + cross-platform `stub.rs`) encapsulates deferred `raw-window-handle-06` `HWND` setup, DPI-aware overlay centering, panic-safe cross-process click-through (`WS_EX_LAYERED` + dynamic `WS_EX_TRANSPARENT` + `WM_INPUT` + `WM_NCHITTEST` + `MA_NOACTIVATE`), `WM_DISPLAYCHANGE`/`WM_DPICHANGED` re-centering, native System Tray (`Shell_NotifyIconW`), Registry auto-start, and RAII `ComGuard` MTA initialization.
- Enforces **Zero-CPU Idle**: `eq_timer` runs only while `is_playing == true`; `sys_timer` refreshes every `5s` and mutates Slint properties only when minute/battery values change; the tray dispatcher blocks in `recv()` with `0%` CPU.
- Signals graceful shutdown to worker threads via `Arc<AtomicBool>` and removes the tray icon (`NIM_DELETE`) when the event loop exits.

### Notification listener (`src/notifications/`)
- The user enables the feature from the tray. `RequestAccessAsync` starts on the Slint UI thread; the worker waits for the result and subscribes only if Windows allows access.
- Only newly added notification IDs are read. When event subscription is unavailable to an unpackaged EXE, the worker compares toast snapshots every 1.5 seconds while enabled; the first snapshot is a baseline, not a backlog. A bounded queue presents each pill for four seconds.
- Up to 30 recent notices remain in memory for the current session and appear on the third expanded page. Disabling notifications or turning previews off clears this history.
- With previews off, notification text is never extracted; only the source app name and a generic label reach Slint. No notification contents are persisted or logged.
- A sparse signed MSIX identity companion is an optional distribution path for event-driven listening. The portable EXE uses the snapshot fallback when Windows permits it.

### 3. Media Integration & Color Extraction Layer (`src/media.rs`, `src/media/`)
- Polls Windows `GlobalSystemMediaTransportControlsSessionManager` on a dedicated background thread (`250ms` cadence when playing, `1000ms` "doze off" when paused).
- Extrapolates smooth playback progress using GSMTC `LastUpdatedTime` (`100ns` ticks) and monotonic `Instant` anchors, avoiding timeline jitter during seek operations.
- Emits album artwork as incremental [`ThumbnailUpdate`](../../src/media.rs) deltas (`Unchanged | Cleared | Updated(Vec<u8>)`) so artwork is decoded only on track change.
- Analyzes thumbnail bytes on song change to extract the primary vibrant ambient color (`R, G, B`), feeding Slint's dynamic ambient lighting glow.
- Dispatches transport commands (`TryTogglePlayPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, `TryChangePlaybackPositionAsync`) without blocking on WinRT futures.

### 4. Lyrics Pipeline (`src/lyrics/`)
- Subdivided into modular domain units (`mod.rs`, `parser.rs`, `cache.rs`, `client.rs`), each well under 250 LOC.
- Runs on an isolated worker thread so network latency never stalls playback polling.
- On rapid track skips and source changes, the lookup worker drains queued requests and starts the latest one. The media worker accepts only results for the current request ID and reports the resolved source to Slint.
- LRCLIB and NetEase use separate in-memory keys and disk cache directories under `%LOCALAPPDATA%\FidraIsland\cache\lyrics\`, with 14-day positive / 2-day negative TTL.
- LRCLIB uses exact lookup then search. NetEase searches by title and artist, checks track duration, and tries matching candidates until it finds timestamped LRC. Both share the `OnceLock<ureq::Agent>` and LRC parser.
- Automatic mode checks an imported file, then LRCLIB and NetEase. Explicit source choices query only that source. The import worker stores validated lyrics for the title and artist captured when the picker opens under `%APPDATA%\FidraIsland\imported-lyrics`.
- Sanitizes noisy track metadata with cached regexes and parses standard and enhanced LRC timestamps, including `[offset:]` tags.

### 5. Waktu companion page (`src/app/timers.rs`)
- Focus, break, and custom countdowns share one timer. The stopwatch runs independently.
- Absolute deadlines and start times are saved atomically in `%APPDATA%\FidraIsland\timers.json` on state changes. Wake and restart derive elapsed time from these timestamps. The UI refresh timer runs only while either clock is active.
