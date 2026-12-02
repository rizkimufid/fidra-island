# ADR-0008: Cross-Process Layered Click-Through & Deferred `HWND` Initialization

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

Two interacting bugs caused Fidra Island's fixed `680px x 220px` transparent root window to behave like an invisible wall blocking clicks, hovers, and scrolling over underlying desktop applications around and beneath the Dynamic Island:

1. **Premature `HWND` Lookup Before Event Loop Entry:** In Slint `1.18.1` (`winit 0.30.13`), calling `window.show()` before `slint::run_event_loop()` only records visibility in `WindowAttributes`; the real `MainWindow` Win32 `HWND` is not created until `ApplicationHandler::resumed()` runs inside `run_event_loop()`. Meanwhile, `winit` creates a hidden `0x0` `THREAD_EVENT_TARGET_WINDOW_CLASS` helper window with `WS_VISIBLE | WS_POPUP`. `EnumWindows` matched that `0x0` helper window instead of `MainWindow`, leaving the real `680x220` `always-on-top` window un-subclassed, missing `WS_EX_TOOLWINDOW`, and centered with a pre-creation `scale_factor` of `1.0`.
2. **Same-Thread Limitation of `WM_NCHITTEST -> HTTRANSPARENT`:** Per Win32 documentation, returning `HTTRANSPARENT` from `WM_NCHITTEST` only delegates hit-testing to underlying windows belonging to the **same thread**. Across threads/processes (external browsers, editors, Explorer, desktop), Windows stops hit-testing and treats the transparent viewport as opaque.
3. **Contour Over-Approximation:** Applying `EAR_FLARE_WIDTH` (`14px`) across the entire island height and adding `4px` below `EXPANDED_HEIGHT` created unnecessary blocking zones beneath the top ear flares and below the bottom rounded corners.

## Decision

1. **Deterministic Deferred `HWND` Initialization (`raw-window-handle-06`):**
   - Enable Slint's `raw-window-handle-06` feature and extract the exact Win32 `HWND` via `HasWindowHandle` inside a self-stopping `16ms` bootstrap timer running inside `slint::run_event_loop()`.
   - Once the real `HWND` exists, center the window using live monitor DPI, store `MAIN_HWND`, configure extended styles, subclass `GWLP_WNDPROC`, register raw mouse input, sync initial passthrough, and register the system tray icon, then immediately stop the timer.
2. **Dynamic `WS_EX_LAYERED` + `WS_EX_TRANSPARENT` + `WM_INPUT` (`RIDEV_INPUTSINK`):**
   - Initialize the `HWND` with `WS_EX_LAYERED | WS_EX_TOOLWINDOW` and `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)`.
   - Register `HID_USAGE_GENERIC_MOUSE` with `RIDEV_INPUTSINK` so `WM_INPUT` wakes `sync_cursor_passthrough` only on physical mouse activity (zero idle CPU).
   - Toggle `WS_EX_TRANSPARENT` based on whether the cursor lies inside `platform::is_point_in_island_contour`, synthesizing `WM_MOUSELEAVE` on exit and `WM_MOUSEMOVE` on entry so Slint hover states stay synchronized, while preserving active drags (`GetCapture() == hwnd`) and posting `WM_SYNC_HITTEST` when island dimensions change.
   - Return `MA_NOACTIVATE` on `WM_MOUSEACTIVATE` so clicking island controls never steals focus from underlying applications.
3. **Exact Geometric Contour (`src/platform/mod.rs`):**
   - Restrict the `14px` left/right ear-flare hit zone strictly to `logical_y <= 14`, remove the `+ 4` expanded overhang (`184px`), and exclude outer pixels outside the `19px` (compact) / `26px` (expanded) bottom corner radii.

## Consequences

### Positive
- True OS-level cross-process click-through everywhere outside the visible Dynamic Island silhouette.
- Accurate high-DPI window centering, working taskbar exclusion (`WS_EX_TOOLWINDOW`), working tray *Show/Hide*, and zero focus-stealing on island clicks.
- Zero background polling timers (event-driven via `WM_INPUT` and state-change notifications).

### Trade-offs & Risks
- `RegisterRawInputDevices` with `RIDEV_INPUTSINK` receives mouse activity events while running, requiring fast, branch-minimal hit-test evaluation inside `sync_cursor_passthrough` (wrapped in `std::panic::catch_unwind`).
- Contour math in `src/platform/mod.rs` MUST remain strictly synchronized with `ui/main.slint` and `ui/components/ear_flares.slint`.
