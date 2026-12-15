# Aya Notch 1.2.7.0 and Fidra Island

Observed on Windows 2026-12-12. The target was the installed x64 Ayasa package. Evidence came from its manifest, privacy notice, preference key names and visible free-mode windows. No trial, license activation or private service access was used. Screenshots are documentation only and are excluded from the executable. Captures containing personal media, location or unrelated desktop content were omitted.

## Measurements and gaps

| Area | Evidence and status | Fidra implementation |
|---|---|---|
| Compact | Observed black shell around 188 × 36 screen pixels, left 16px ring and centered bold clock | 188 × 38 logical pixels at rest. Existing detailed, alert and lyric variants remain |
| Expanded | Observed worship panel around 448 × 158 with small side arrows, lower dots, highlighted time, solar arc and city action | Prayer page 448 × 184 with second countdown, six times including sunrise, progress bar, arc and location button |
| Motion | Observed intermediate widths during collapse and expansion. Exact curve and timing unmeasured | Retained spring curves, optional reduced motion and 320ms delayed dismissal |
| Display | Observed display picker, size presets, movement lock and ring choices | Floating and attached mode, show or hide battery ring. Automatic primary display placement. No display picker or matching scale presets |
| Settings | Observed 860 × 852, dark sidebar around 230px, blue selection and grouped switches | 710 × 530 companion, 190px sidebar, Indonesian labels and shortcuts |
| HUD | Observed battery, network, volume, brightness and Caps Lock preferences | Combined opt-in switch, device change messages. Hardware behavior unverified |
| Daily | Settings and package evidence | Dated agenda, notes, water goal and hourly reminders. No full calendar grid |
| Shelf | Observed file paths, reset and clipboard limit controls | Persistent references, text history fixed at 20, controls for clearing and disabling |
| Devices and phone | Package privacy notice and Windows capabilities | Camera preview, single-utterance speech, phone uploads. End-to-end device verification pending |
| Desktop | Pro labels and saved configuration keys only | 11 widgets, Dock with initials, control center and top bar. Native taskbar remains unchanged |
| Other | Unverified free or Pro flows include wallpaper, teleprompter, standby, shortcuts, layout import and export and tray details | No parity claim for these flows. Finance excluded |

## Reference views

[Aya indicators](screenshots/aya-hud.jpg) and [Aya shelf preferences](screenshots/aya-shelf.jpg).

## Fidra debug observations

The initial settings sidebar was centered over the controls. Explicitly anchoring the sidebar fixed it on the observed screen. Opened the music overlay and navigated to the prayer view using its right arrow. The header and the two columns stayed within the shell. Opened the following panels without granting device permissions or starting a sharing session.

[Preferences](screenshots/fidra-settings.jpg) · [Navigation](screenshots/fidra-pages.jpg) · [Agenda](screenshots/fidra-daily.jpg) · [Water](screenshots/fidra-water.jpg) · [Widgets](screenshots/fidra-widgets.jpg) · [Shelf](screenshots/fidra-shelf.jpg) · [Transfer](screenshots/fidra-transfer.jpg)

The [release settings](screenshots/fidra-settings.jpg) include the Control Center shortcut. The release build displayed the current track, battery, clock and volume in Control Center. Toggled floating mode and Top Bar on and off. The Top Bar displayed shared track, clock and battery values. Opened Dock, observed running-app initials and [Dock preferences](screenshots/fidra-dock.jpg), then disabled it. Other screenshots are from the intermediate debug build.

## Release measurements

The release executable built on Windows measured 27,927,552 bytes, up 3,865,600 bytes (16.1%) from the existing binary. After exercising panels and closing Control Center, with Preferences still visible and media paused, a 10.085-second sample used 109.375 milliseconds of process CPU time (roughly 1.08% of one logical core). Working set was 213,204,992 bytes (203.3 MiB) and private memory was 219,623,424 bytes. This single warm sample does not establish cold-start cost, minimized idle usage or a performance change versus the previous build.

## Remaining checks

- Compare attached, detached, hover, click-through, pin, full-screen tuck and drag across 100%, 125%, 150% and 200% DPI and multiple displays.
- Exercise sleep and resume, Explorer restart, notification access denial, missing camera, language support, offline weather, adhan playback, clipboard changes, and transfers from a physical phone.
- Compare startup, idle CPU and memory using the same machine and configuration. The pre-existing release binary was 24,061,952 bytes. Its exact source revision was not verified.
