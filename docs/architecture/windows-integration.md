# Windows Platform Integration

Fidra Island relies on targeted Win32 and WinRT APIs to behave like a native OS notch overlay. This document details the exact invariants required to keep Windows behavior stable across DPI scales and display setups.

The `ui-test-profile` debug feature opens the notch expanded to the feature menu, uses `WS_EX_APPWINDOW`, removes `WS_EX_TOOLWINDOW`, activates on interaction, and makes the full root rectangle hittable so accessibility tools can enumerate and operate it. Normal debug builds and release builds retain the contour-based click-through and non-taskbar, no-activate style.

---

## 1. Cross-Process Transparent Click-Through (`WS_EX_LAYERED` + `WS_EX_TRANSPARENT` + `WM_INPUT`)

Because resizing an OS window per frame causes visible DWM stutter, Fidra Island allocates a fixed transparent bounding window (`680px x 220px` logical) and subclasses its Win32 `HWND` (`GWLP_WNDPROC`) once `winit` materializes the real `MainWindow` inside the active event loop.

### Why `WM_NCHITTEST` Alone Was Insufficient

Per Microsoft's Win32 specification, returning `HTTRANSPARENT` from `WM_NCHITTEST` only directs the window manager to continue searching underlying windows **within the same thread**. For a top-level overlay sitting above external processes (browsers, editors, File Explorer, or the desktop), Windows treats `HTTRANSPARENT` as opaque across thread/process boundaries, creating an invisible wall around the island.

### Hybrid Layered Passthrough & Raw Input Sink

Fidra Island solves cross-process click-through cleanly with zero polling timers:

1. **Layered Window Initialization:** On initialization (`try_init_overlay`), the real `HWND` (resolved deterministically via `raw-window-handle-06` rather than `EnumWindows`, which previously matched `winit`'s hidden `0x0` `THREAD_EVENT_TARGET_WINDOW_CLASS` helper window) receives `WS_EX_TOOLWINDOW | WS_EX_LAYERED` and `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)`.
2. **Dynamic `WS_EX_TRANSPARENT` Toggling (`sync_cursor_passthrough`):**
   - Outside the active island contour, `WS_EX_TRANSPARENT` is applied to `GWL_EXSTYLE` so DWM routes all mouse moves, left/right clicks, hovers, and wheel events directly to the underlying process, and a synthetic `WM_MOUSELEAVE` is posted to clear Slint hover states.
   - Inside the active contour (unless a window drag capture is active), `WS_EX_TRANSPARENT` is cleared and a synthetic `WM_MOUSEMOVE` is posted so Slint responds immediately.
   - `WM_NCHITTEST` also evaluates the exact contour (`HTCLIENT` / `HTTRANSPARENT`) as a secondary defense for same-thread queries, and `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE` so interacting with the island never steals foreground focus.
3. **Zero-CPU-Idle `WM_INPUT` (`RIDEV_INPUTSINK`):**
   - `RegisterRawInputDevices` registers `HID_USAGE_GENERIC_MOUSE` with `RIDEV_INPUTSINK` targeting the overlay `HWND`. Windows delivers `WM_INPUT` only when the physical mouse moves/clicks (0% idle CPU), allowing immediate re-entry detection when the cursor moves back over the island while `WS_EX_TRANSPARENT` is active.
   - State changes and Slint's animated width and height updates post `WM_SYNC_HITTEST` (`WM_APP + 2`) only when the corresponding atomic value changes.

### Coordinate Space, DPI Scaling & Exact Contour Geometry

Win32 screen coordinates arrive in **physical pixels**, while Slint layout dimensions are authored in **logical pixels**.

1. Convert cursor/hit-test screen coordinates to client coordinates via `ScreenToClient(hwnd, &mut pt)`.
2. Compute the window's live DPI scale factor from `GetClientRect`:
   ```text
   scale = max((rect.right - rect.left) / WINDOW_WIDTH, 1.0)
   logical_x = round(pt.x / scale)
   logical_y = round(pt.y / scale)
   ```
3. Compute the active island contour in logical pixels (`platform::is_point_in_island_contour`):
   - Expanded with lyrics, notifications, or timer: `610 x 184` (`r = 26px`, `14px` ear flares)
   - Expanded (Player only): `320 x 184` (`r = 26px`, `14px` ear flares)
   - Expanded with the page switcher revealed: the same expanded width with the bottom edge animating from `184px` to `202px`. `CURRENT_ISLAND_HEIGHT` follows the Slint shell height so the capsule becomes clickable as the new area comes into view.
   - Compact + Lyrics: `clamp(CURRENT_LYRIC_WIDTH, 280, 420) x 38` (`r = 19px`, `14px` ear flares)
   - Compact (Hovered): `310 x 38` (`r = 19px`, `14px` ear flares)
   - Prayer page uses `448 x 184`. The arrow and bottom switcher select visible page IDs.
   - A detached island starts at logical y = 10. Hit testing excludes the gap, rounded corners, and former ears. Auto-tuck is disabled while detached.
   - Compact clock uses `188 x 38`. Animated width takes precedence as Slint reports changes.
   - Compact (Detailed): `290 x 38` (`r = 19px`, `14px` ear flares)
   - Tucked meniscus (`is_tucked()`): `96 x 8` center with `22px` wings (`140px` total), when a maximized/fullscreen window occupies the display and `!lyrics_enabled && !prayer_alert`
4. Enforce tight perimeter bounds:
   - The left and right hit boundaries follow the shell's two cubic Bézier segments (inverted by bounded bisection at the pointer's logical `y`). Empty pixels beside the tapered wings and bottom corners pass through to the underlying application.

### FFI Panic Safety

All Rust logic inside `unsafe extern "system" fn window_proc` MUST stay wrapped in `std::panic::catch_unwind`. Unwinding across a Win32 FFI boundary is Undefined Behavior and immediately aborts the process.

---

## 2. Overlay Positioning & Taskbar Exclusion

- **Deferred Event-Loop Initialization (`try_init_overlay`):**
  - Slint's `winit` backend creates the physical `HWND` during `ApplicationHandler::resumed()` inside `slint::run_event_loop()`, not during `window.show()`. A self-stopping 16ms bootstrap timer invokes `platform::try_init_overlay` until `raw_window_handle::HasWindowHandle` returns `RawWindowHandle::Win32`, then stops permanently.
- **Top-Edge Centering (`position_overlay`):**
  - Reads live `window.scale_factor()` after `HWND` creation (avoiding pre-creation `1.0` fallback on high-DPI displays), multiplies `WINDOW_WIDTH` to obtain physical width, and centers against `GetSystemMetrics(SM_CXSCREEN)` at `y = 0`.
- **Tool Window Style & No-Activate Behavior:**
  - Applies `WS_EX_TOOLWINDOW | WS_EX_LAYERED` and strips `WS_EX_APPWINDOW` (with a brief `SW_HIDE` -> `SW_SHOWNOACTIVATE` cycle) so Explorer excludes the overlay from the Taskbar and Alt+Tab switcher.
  - Enforces `HWND_TOPMOST` with `SWP_NOACTIVATE` and handles `WM_MOUSEACTIVATE -> MA_NOACTIVATE` so the island never steals focus from active applications.
  - `MainWindow` sets `always-on-top: true` permanently; `is-pinned` controls *stay-expanded* behavior only.
- **On-demand local file pickers:** LRC import and Shelf file-reference selection call `GetOpenFileNameW` on worker threads. The notch stays in its active interaction state until the picker is dismissed; cancelling leaves the current draft intact.

---

## 3. Windows GSMTC Media Control

- Uses `windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager` exclusively on the background media worker thread.
- Enumerates GSMTC sessions every two seconds for an Auto/manual source picker. Manual selection uses a process-local session ID and remains selected if the session disappears; the picker then shows it as unavailable.
- Reads the default multimedia render endpoint through `IMMDeviceEnumerator` and `IAudioEndpointVolume` on the same COM MTA media worker. Master volume is sampled at most once per second while the panel is open; slider and mute commands are dispatched through `MediaCommand`. Output device switching is deferred because Windows does not provide a documented public endpoint-selection API.
- Opening media settings widens the animated inner island to `610px` even when lyrics are disabled. `MEDIA_SETTINGS_OPEN` mirrors the Slint view state into the DPI-aware Win32 hit-test contour, and `CURRENT_ISLAND_WIDTH` follows animated frames so the newly exposed area only becomes clickable when the visible island reaches it. Closing restores the prior width and click-through area.
- **Why off the main thread?** Calling WinRT `.get()` synchronously on Slint's UI thread deadlocks with the Windows COM message pump.
- **Timeline Extrapolation:** Many media players (Chrome, Spotify, Electron apps) update `TimelineProperties.Position` infrequently. Fidra Island compensates by reading `LastUpdatedTime` (`100ns` Windows FileTime ticks), adding elapsed wall-clock age while playing, and maintaining a monotonic `Instant` anchor that ignores stale re-reads.

---

## 4. Native System Telemetry

- **Clock:** `GetLocalTime` (`HH:mm`).
- **Battery:** `GetSystemPowerStatus` (`BatteryLifePercent`, `ACLineStatus == 1`).
- **Animation effects:** `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)` supplies the startup preference for carousel motion and the hover capsule.
- Countdown completion plays the system default sound through `MessageBeep`. The LRC source panel opens `GetOpenFileNameW` on an on-demand worker and validates the selected file there.
- Updates run on a 5-second timer and are deduplicated against `SystemStatusCache` so Slint only redraws when the minute or battery percentage changes.

---

## 5. System Tray, Auto-Start & Display Events

- **Native Notification Area Icon (`Shell_NotifyIconW`):**
  - Registered in `setup_window_and_tray()` with `WM_TRAYICON = WM_APP + 1` and removed cleanly via `remove_tray_icon()` (`NIM_DELETE`) on shutdown.
  - Right-click opens a native Win32 popup menu with notification enablement and message preview switches; double-click toggles overlay visibility.
  - Tray actions are dispatched to a zero-CPU blocking channel thread (`tray_rx.recv()`) which forwards UI updates via `upgrade_in_event_loop` or triggers `slint::quit_event_loop()`.
- **Windows Sign-In Auto-Start (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`):**
  - `set_launch_at_startup(bool)` writes or deletes the `FidraIsland` `REG_SZ` value pointing to the current executable.
- **Dynamic Display & DPI Changes:**
  - `window_proc` listens for `WM_DISPLAYCHANGE` and `WM_DPICHANGED` (wrapped in `catch_unwind`) and automatically re-centers the overlay at `y = 0` via `SetWindowPos`.
- **Explicit COM Initialization (`ComGuard`):**
  - The media worker thread initializes COM MTA (`CoInitializeEx(COINIT_MULTITHREADED)`) via an RAII `ComGuard` that calls `CoUninitialize()` on drop.

## Windows Notification Listener

- `RequestAccessAsync` is initiated on the Slint thread only when access is unspecified. The dedicated MTA worker waits for access and first tries `NotificationChanged`.
- If event subscription is unavailable to an unpackaged app, the worker reads toast snapshots every 1.5 seconds while enabled. The first read establishes a baseline; later reads enqueue only newly seen IDs. Polling stops immediately when the feature is disabled.
- The optional signed sparse identity package declares `uap3:userNotificationListener`; Windows 10 build 19041 or later and a trusted publisher certificate are required for package registration, but the portable snapshot path can work without it.
- A denied request disables the persisted toggle. The message preview toggle defaults off; the worker does not read notification text in that state.
- The temporary `340 x 38px` pill overrides maximized-window tucking. `NOTIFICATION_WIDTH`, `notification-active`, and the Win32 contour stay synchronized so the transparent root remains click-through.
- The expanded notification page uses the same `610 x 184px` footprint and hit-test contour as the prayer page. History is bounded to 30 items in RAM and cleared on disable or preview shutdown.

---

## 6. Event-Driven Maximized / Fullscreen Window Detection (`workspace.rs`)

To keep browser tab bars and title bars unobstructed without background polling timers (`0%` idle CPU):

- **WinEvent Hooks (`SetWinEventHook`):**
  - Registers out-of-context hooks (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`) for `EVENT_SYSTEM_FOREGROUND ..= EVENT_SYSTEM_MINIMIZEEND` and `EVENT_OBJECT_LOCATIONCHANGE` (filtered strictly to `idObject == OBJID_WINDOW && idChild == 0` so cursor/caret moves are ignored).
  - Re-evaluates automatically on `WM_DISPLAYCHANGE` / `WM_DPICHANGED`, and cleanly unhooks via `UnhookWinEvent` on shutdown.
- **Z-Order Primary Monitor Inspection:**
  - Walks top-level visible, non-minimized windows (`EnumWindows`) on the primary monitor, skipping `MAIN_HWND`, shell chrome (`Shell_TrayWnd`, etc.), tool/no-activate popups, and windows cloaked on other Virtual Desktops (`DwmGetWindowAttribute(DWMWA_CLOAKED)`).
  - Stops as soon as it reaches Desktop (`Progman` / `WorkerW` -> `maximized = false`) or the frontmost standard application window (`IsZoomed(hwnd) != 0` or `GetWindowRect` covers the monitor bounds -> `maximized = true`).
  - Mutates `is-window-maximized` and `platform::set_window_maximized` only when the boolean state transitions, triggering immediate `WM_SYNC_HITTEST` passthrough synchronization for the `96 x 8px` tucked center (`TUCKED_WIDTH x TUCKED_HEIGHT`).


## Optional Windows integrations

- The system tray opens Preferences independently from overlay visibility. Top Bar and Dock are separate Slint windows. Dock settings are available on notch page ID `10`, while `DockState` updates the same settings shown by the launcher. Dock scans switchable windows on demand and rechecks the HWND and process ID before activation. It never changes Windows taskbar visibility.
- The window procedure observes device changes and Windows brightness notifications. It releases the power notification handle at destruction. The media worker samples indicator changes while enabled, including WinINet connectivity and Caps Lock. The existing system timer reports AC changes. Brightness support depends on display hardware.
- The notch receives Winit dropped-file events only while page 7 is active. Opt-in clipboard history checks the Windows sequence number and reads text via arboard only after changes. The history stays in memory.
- WinRT MediaCapture reads color frames on a worker. Recognition uses the Windows speech recognizer. Device access may be denied by policy, app identity or user preferences. Leaving the notch activity invalidates pending results. The user chooses any local WAV for prayer alerts.
- The in-notch LAN receiver is private IPv4 only, uses a random path, asks before writing one upload of up to 16 MiB, and expires after five minutes. Leaving the activity signals cancellation. It does not manage Windows Firewall. See the [desktop guide](../guides/desktop.md) for limits.
