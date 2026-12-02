# Windows Platform Integration

Fidra Island relies on targeted Win32 and WinRT APIs to behave like a native OS notch overlay. This document details the exact invariants required to keep Windows behavior stable across DPI scales and display setups.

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
   - State changes (`set_expanded`, `set_hovered`, `set_show_lyrics`, `set_lyrics_enabled`, `set_current_lyric_width`, `set_expanded_page`) post `WM_SYNC_HITTEST` (`WM_APP + 2`) only when an atomic value actually changes.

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
   - Expanded + Lyrics or Prayer Page: `610 x 184` (`r = 26px`, `14px` ear flares)
   - Expanded (Player only): `320 x 184` (`r = 26px`, `14px` ear flares)
   - Compact + Lyrics: `clamp(CURRENT_LYRIC_WIDTH, 280, 420) x 38` (`r = 19px`, `14px` ear flares)
   - Compact (Hovered): `310 x 38` (`r = 19px`, `14px` ear flares)
   - Compact (Resting): `290 x 38` (`r = 19px`, `14px` ear flares)
   - Tucked Micro-Sliver (`is_tucked()`): `116 x 6` (`r = 5px`, `6px` ear flares) when a maximized/fullscreen window occupies the display and `!lyrics_enabled && !prayer_alert`
4. Enforce tight perimeter bounds:
   - Tangential ear flares (`14px` compact/expanded, `6px` tucked) are hit-tested **only** within `logical_y ∈ [0, flare_w]`, leaving empty areas directly beneath the flares (`logical_y > flare_w`) click-through.
   - Bottom rounded corners (`19px` compact / `26px` expanded / `5px` tucked) exclude outer corner pixels where `dx² + dy² > r²`.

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

---

## 3. Windows GSMTC Media Control

- Uses `windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager` exclusively on the background media worker thread.
- **Why off the main thread?** Calling WinRT `.get()` synchronously on Slint's UI thread deadlocks with the Windows COM message pump.
- **Timeline Extrapolation:** Many media players (Chrome, Spotify, Electron apps) update `TimelineProperties.Position` infrequently. Fidra Island compensates by reading `LastUpdatedTime` (`100ns` Windows FileTime ticks), adding elapsed wall-clock age while playing, and maintaining a monotonic `Instant` anchor that ignores stale re-reads.

---

## 4. Native System Telemetry

- **Clock:** `GetLocalTime` (`HH:mm`).
- **Battery:** `GetSystemPowerStatus` (`BatteryLifePercent`, `ACLineStatus == 1`).
- Updates run on a 5-second timer and are deduplicated against `SystemStatusCache` so Slint only redraws when the minute or battery percentage changes.

---

## 5. System Tray, Auto-Start & Display Events

- **Native Notification Area Icon (`Shell_NotifyIconW`):**
  - Registered in `setup_window_and_tray()` with `WM_TRAYICON = WM_APP + 1` and removed cleanly via `remove_tray_icon()` (`NIM_DELETE`) on shutdown.
  - Right-click opens a native Win32 popup menu (*Show/Hide*, *Synced Lyrics*, *Launch at Startup*, *Open Logs Folder*, *Quit*); double-click toggles overlay visibility.
  - Tray actions are dispatched to a zero-CPU blocking channel thread (`tray_rx.recv()`) which forwards UI updates via `upgrade_in_event_loop` or triggers `slint::quit_event_loop()`.
- **Windows Sign-In Auto-Start (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`):**
  - `set_launch_at_startup(bool)` writes or deletes the `FidraIsland` `REG_SZ` value pointing to the current executable.
- **Dynamic Display & DPI Changes:**
  - `window_proc` listens for `WM_DISPLAYCHANGE` and `WM_DPICHANGED` (wrapped in `catch_unwind`) and automatically re-centers the overlay at `y = 0` via `SetWindowPos`.
- **Explicit COM Initialization (`ComGuard`):**
  - The media worker thread initializes COM MTA (`CoInitializeEx(COINIT_MULTITHREADED)`) via an RAII `ComGuard` that calls `CoUninitialize()` on drop.

---

## 6. Event-Driven Maximized / Fullscreen Window Detection (`workspace.rs`)

To keep browser tab bars and title bars unobstructed without background polling timers (`0%` idle CPU):

- **WinEvent Hooks (`SetWinEventHook`):**
  - Registers out-of-context hooks (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`) for `EVENT_SYSTEM_FOREGROUND ..= EVENT_SYSTEM_MINIMIZEEND` and `EVENT_OBJECT_LOCATIONCHANGE` (filtered strictly to `idObject == OBJID_WINDOW && idChild == 0` so cursor/caret moves are ignored).
  - Re-evaluates automatically on `WM_DISPLAYCHANGE` / `WM_DPICHANGED`, and cleanly unhooks via `UnhookWinEvent` on shutdown.
- **Z-Order Primary Monitor Inspection:**
  - Walks top-level visible, non-minimized windows (`EnumWindows`) on the primary monitor, skipping `MAIN_HWND`, shell chrome (`Shell_TrayWnd`, etc.), tool/no-activate popups, and windows cloaked on other Virtual Desktops (`DwmGetWindowAttribute(DWMWA_CLOAKED)`).
  - Stops as soon as it reaches Desktop (`Progman` / `WorkerW` -> `maximized = false`) or the frontmost standard application window (`IsZoomed(hwnd) != 0` or `GetWindowRect` covers the monitor bounds -> `maximized = true`).
  - Mutates `is-window-maximized` and `platform::set_window_maximized` only when the boolean state transitions, triggering immediate `WM_SYNC_HITTEST` passthrough synchronization for the `116 x 6px` tucked contour (`TUCKED_WIDTH x TUCKED_HEIGHT`).

