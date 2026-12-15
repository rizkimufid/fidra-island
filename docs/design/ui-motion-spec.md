# UI & Motion Specification

This document is the **Single Source of Truth** for Fidra Island's visual design, dimensional geometry, motion curves, and Slint UI contracts. Any change here MUST match [`ui/main.slint`](../../ui/main.slint) and the hit-test constants in [`src/platform/mod.rs`](../../src/platform/mod.rs).

---

## 1. Dimensional Geometry (Logical Pixels)

The default idle clock is 188 × 38 with a 14px bold label and optional 16px battery ring. Playback and prayer alerts restore detailed status. Floating mode replaces the ears with a rounded black pill offset 10px below the top edge. It disables auto-tuck. System indicators temporarily use 290 × 38 for 1.8 seconds. The prayer page uses 448 × 184 with an interval bar and a stylized daily arc. Its visible countdown ticks once per second between five-second status updates. Reduced motion removes the main width, height and page transitions.

Agenda, Catatan and Air Minum use the 610 × 184 expanded content viewport within the fixed 680 × 220 root. Notes are read-only until Edit is pressed; editing pins interaction open, and Save keeps the draft until the journal worker confirms a successful write. Air Minum presents the daily total, a clamped progress bar, quick-add and undo actions, goal adjustment, reminder toggle and scrollable history without a companion window.

The eleven carousel destinations use stable IDs: Media `0`, Prayer `1`, Notifications `2`, Timer `3`, Agenda `4`, Notes `5`, Water `6`, Shelf `7`, Control Center `8`, Widget settings `9`, and Dock `10`. The feature menu wraps four cards per row across up to three rows. Settings can reorder all pages and hide any except music. The active mark is 23 × 5 and inactive dots are 5 × 5. Side arrows and scrolling use the same ordered list. Clicking Fidra opens the 710 × 530 preferences window. See the [visual audit](aya-audit.md) for representative screenshots.

Agenda, Notes, Water and Shelf use the same 610 × 184 expanded viewport within the fixed root. Shelf keeps file paths as local references and starts clipboard monitoring only after opt-in; its history remains memory-only. Shelf tabs expose file/clipboard, phone transfer and camera/dictation controls within the notch. Long-running transfer and capture sessions stop when the user leaves their tab or page.

Control Center uses the expanded viewport for media transport, volume, mute, quiet mode, floating layout, Top Bar and a shortcut to Preferences. Its page is also the destination when the desktop Top Bar is clicked.

Widget settings use the same viewport with a scrollable list and a selected-widget detail area. Visibility, position lock, always-on-top, size, theme, opacity, reset position and weather/gallery sources are changed from the notch; the widget surfaces remain independent desktop windows.

| Element | Tucked Sliver | Compact (Detailed) | Compact (Hover) | Compact (Lyrics) | Expanded (Player) | Expanded (2-Col Lyrics) |
|---|---:|---:|---:|---:|---:|---:|
| **Root Window** | `680 x 220` | `680 x 220` | `680 x 220` | `680 x 220` | `680 x 220` | `680 x 220` |
| **Island Width** | `96px` center (`140px` with wings) | `290px` | `310px` | `280px – 420px` | `320px` | `610px` (also media settings) |
| **Island Height** | `8px` | `38px` | `38px` | `38px` | `184px` (`202px` on navigation hover) | `184px` (`202px` on navigation hover) |
| **Bottom Radius** | `8px` meniscus curve | `19px` | `19px` | `19px` | `26px` | `26px` |
| **Ear Flares (L/R)** | `22px` wing, `30px` S-curve span | `14 x 14px` | `14 x 14px` | `14 x 14px` | `14 x 14px` | `14 x 14px` |

> [!IMPORTANT]
> The root `Window` dimensions (`680px x 220px`) are fixed forever. Never animate root window size.

---

## 2. Unified Obsidian Color Palette

| Token / Usage | Value |
|---|---|
| **Island Top Surface & Ear Flares** | `#09090B` (100% match for seamless bezel integration) |
| **Specular Top Hardware Rim** | `1px` `@linear-gradient(180deg, #FFFFFF28 0%, #FFFFFF05 100%)` |
| **Island Body** | `#000000` |
| **Adaptive Cover Art Ambience** | Dynamic vibrant tint extracted from album art with 600ms ease-in-out transition |
| **Island Border** | Single continuous `1px` rim path, fading from transparent to `#262936` and back |
| **Compact Pill Surface / Border** | `#14161F` / `#242938` |
| **Primary Text (Track / Active Lyric)** | `#FFFFFF` / `#F8FAFC` |
| **Secondary Text (Artist / Album)** | `#A1A1AA` |
| **Muted Metadata (Timestamps)** | `#8E8E93` |
| **Inactive Lyrics (Rest / Hover)** | `#FFFFFF45` / `#FFFFFFAA` |
| **Lyrics & Active Accent** | `#1ED760` (Spotify/live green or adaptive cover accent) |
| **Clock / Battery Healthy Accent** | `#38BDF8` (charging `#22C55E` / `#4ADE80`, low `<20%` `#EF4444`) |

---

## 3. Motion Choreography & Spring Physics

- **Bidirectional Organic Spring Curves:**
  - **Width (Expand, Collapse, Tuck, Untuck):** `cubic-bezier(0.34, 1.40, 0.64, 1.0)` (`350ms` when expanding, `340ms` when collapsing/tucking/untucking).
  - **Height, Corner Radius & Ear Flares:** `cubic-bezier(0.34, 1.36, 0.64, 1.0)` (`310ms` expand, `300ms` compact/untuck) and safety-bounded tuck spring `cubic-bezier(0.34, 1.24, 0.64, 1.0)` (`300ms` into tucked mode so `184px -> 8px` stays safely above `y = 0`). The single-path shell interpolates its side control points over `300ms` during tuck and `280ms` during expansion.
  - **Expanded Header Bezel Glide:** Top branding/toolbar row glides `y: -4px -> 7px` (`280ms` spring expand, `140ms` collapse).
- **Hover Lifecycle, Stabilizer & Maximized-Window Auto-Tuck:**
  - Expand delay on hover enter: `0ms` (instant expand from both Compact Poni and Tucked Sliver).
  - Unclipped `expand-hover-guard` (`TouchArea` matching expanded bounds) prevents mid-animation hover dropouts while morphing out of the `8px` tucked meniscus.
  - Collapse grace period on hover exit (when unpinned): `320ms`.
  - **Auto-Tuck Rule (`is-tucked`):** Shrinks to a `96 x 8px` top-edge meniscus with `22px` wings on each side (`38 x 2px` tapered accent bar) whenever the frontmost visible window on the primary display is **Maximized** or **Fullscreen**, **except** when `lyrics-enabled == true` or `prayer-alert == true` (in which case the `38px` compact poni remains visible).
  - **Seamless `CompactLayer` Bezel-Glide & Crossfade:** Compact content (`status-row` / `lyrics-row`, crossfading over `180ms`) stays mounted at `Math.max(parent.width, 280px)` to prevent horizontal squishing; tucking glides upward and fades out in `140ms`, untucking fades in with a `75ms` delay on a `240ms` spring, and the `38 x 2px` sliver indicator animates width with a `320ms` spring (`cubic-bezier(0.34, 1.45, 0.64, 1.0)`). Binding `CompactLayer.is-tucked` to `tuck-eligible` eliminates status-pill flashes during `Tucked <-> Expanded` morphs.
  - **Click-through contour:** Win32 hit-testing follows the same two side Bézier curves as the shell at each settled size, so transparent pixels around the wings and bottom corners remain clickable in the window beneath.
- **Expanded 3-Wave Cascade:**
  - **Wave 1 (Album Art + Track Info):** `delay: 35ms`, `y: -10px -> 0px`, `duration: 300ms` (`cubic-bezier(0.34, 1.32, 0.64, 1.0)`).
  - **Wave 2 (Progress Bar + Timestamps):** `delay: 75ms`, `y: -12px -> 0px`, `duration: 320ms` (`cubic-bezier(0.34, 1.32, 0.64, 1.0)`).
  - **Wave 3 (Transport Controls):** `delay: 110ms`, `y: -14px -> 0px`, `duration: 340ms` (`cubic-bezier(0.34, 1.38, 0.64, 1.0)`).
  - **Lyrics Column Unfold:** `delay: 130ms`, `x: 14px -> 0px`, `duration: 380ms`.
- **Four-Line Lyric View:**
  - Show the active lyric, one preceding entry, and two following entries. English lyrics use their measured wrapped text height instead of reserving space for romanization, balancing density in the `128px` viewport.
  - Long lyrics and romanized subtitles use `word-wrap` and expand their entries, pushing neighbors outward. The active entry remains centered, while the outer entries may clip at the viewport edge when the text needs more room.
  - All lyrics remain mounted in one vertically laid-out ribbon. The active row's measured position centers the ribbon, which scrolls over `440ms` using `cubic-bezier(0.22, 1.0, 0.36, 1.0)` when the lyric index changes. This preserves line continuity during scrolling.
  - Active text is `15px` bold; surrounding text is `12px` with distance-based opacity. Short word-synced lines retain karaoke coloring; wrapped lines show the complete lyric.
  - With lyrics enabled, the `70 x 22px` toolbar button opens the lyrics source picker in the content layer. It offers Otomatis, LRCLIB, NetEase, and LRC lokal, shows the active lyric source, and imports timed `.lrc` files for the current song.
- **Media settings stack:** The `20px` source button opens a dedicated `570 x 128px` content layer on the island's existing obsidian background, with no separate panel surface or rounded card. Player content shifts down `10px` and fades out over `160ms`; settings rise from `14px` below and fade in after `140ms` over `220ms`. Closing reverses the settings movement in `160ms` and fade in `120ms`, while player content returns over `240ms`. The island morphs from `320px` to `610px` when lyrics are off. The left `56%` lists Auto and live sessions; the right side shows volume with explicit `0%/100%` endpoints and mute. Pagination fades out while the stack is open; the top toolbar and `680 x 220px` root remain in place.
- **Expanded Carousel Slider (Media, Jadwal Sholat, Notifications, Waktu):**
  - Pages share one clipped viewport. The incoming and outgoing content slide `42px` in the navigation direction over `280ms` with `cubic-bezier(0.22, 1.0, 0.36, 1.0)` easing. The entering page fades in over `220ms` and the leaving page fades out over `150ms`. Clicking another destination can redirect the transition in progress.
  - Hovering the bottom-center dots extends the shell downward by `18px` over `230ms`. The `134 x 22px` capsule descends `12px`, leaving `8px` below its border. Music, moon, bell, and timer icons fade in after `45ms`. The hover area spans the original dots and the exposed capsule so the pointer can move down to the icons. Moving away retracts the shell over `180ms` and restores the dots.
  - Tinted highlights glide between the revealed icons over `220ms`, and the pressed icon shrinks briefly.
  - The switcher and carousel content use immediate transitions when Windows animation effects are off at startup.
- **Waktu page:** The existing `570 x 128px` viewport places an amber countdown beside the independent stopwatch. Focus and break presets run for 25 and 5 minutes. Timer bebas spans 1 to 120 minutes. Each clock has start, pause, and reset controls.
- **Contextual Notification Alert Pulse:**
  - Windows notifications temporarily use a `340 x 38px` compact pill. App name and generic “Notifikasi baru” appear for four seconds; message text appears only when the user enables previews in the tray.
  - The pill crossfades over `240ms` and uses the existing `340ms` width spring. It temporarily prevents top-edge tucking, then restores the previous media or tucked layout.
  - While expanded, the same banner appears over the expanded content without resizing the root or replacing the active page.
  - A third carousel page lists up to 30 notices from the current session, with a clear-all action. The page uses the existing `610 x 184px` expanded surface.
  - Temporary banner expansions (waktu sholat / reminder minum) pop out for 6–8 seconds with spring overshoot, then automatically retract to compact mode.
- **Tactile Micro-Interactions:**
  - `PlayPauseButton` shrinks `-3px` on press (`180ms`).
  - Progress bar track thickens `4px -> 6px` on hover (`140ms`).
  - Inactive lyric lines nudge right `+4px` and brighten on hover (`180ms`), supporting click-to-seek (`seek-to-lyric(-1 | 1)`).

---

## 4. Iconography & Asset Standards

- **Zero OS Emojis:** Never render Unicode emojis in UI markup.
- **Lucide Vector SVGs:** Store all icons in `assets/icons/*.svg` and load via Slint `@image-url("../assets/icons/<name>.svg")` with dynamic `colorize`.
- **Tangential Ear Flares:** Locked inside `island-wrapper` with `1px` overlap into `island`, scaling horizontal `flare-size` (`6px` tucked / `14px` regular) and clamped vertical height `Math.clamp(flare-height, 1px, Math.max(1px, island-height - 1.5px))` (`3.5px` tucked / `14px` regular) so flare corners never protrude below the `5px` tucked bottom radius:
  - Left: `M 0 0 C 8 0 14 5 14 14 L 14 0 Z`
  - Right: `M 0 0 L 0 14 C 0 5 6 0 14 0 Z`

## Typography

| Use | Family | Weights |
|---|---|---|
| All UI text (default) | Plus Jakarta Sans | Regular (400), Bold (700) |
| Lyric lines containing Japanese script | LINE Seed JP | Regular (400), Bold (700) |

Fonts are bundled in `assets/fonts/` (SIL OFL 1.1, license files alongside) and registered via `import` in `ui/main.slint`. Requested weights 500/600 resolve to the nearest bundled weight. Japanese detection is done in Rust (`lyrics::is_japanese`) and passed per line as `LyricRow.jp`.
# Dock notch page

Page ID `10` exposes Dock activation, launcher visibility, pinned application management and visual preferences directly inside the notch. The header keeps the launcher window separate. Two tabs divide **Preferensi** from **Sematan (N)**; the pin list is a scrollable `ListView`, with reorder and remove actions per row. Pins can be saved while the Dock is inactive. The page uses the shared Dock state and persists through the existing `dock.json` writer. Runtime tab and scroll behavior were observed at the current display scale; DPI comparison remains pending. See the [migration evidence](../workflows/notch-migration/evidence.md).
