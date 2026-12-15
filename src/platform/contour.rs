//! Synchronized Dynamic Island hit-test contour geometry across tucked, compact, and expanded modes.

use super::{
    COMPACT_CORNER_RADIUS, COMPACT_HEIGHT, COMPACT_HOVER_WIDTH, COMPACT_LYRIC_MAX_WIDTH,
    COMPACT_LYRIC_MIN_WIDTH, COMPACT_WIDTH, EAR_FLARE_WIDTH, EXPANDED_CORNER_RADIUS,
    EXPANDED_HEIGHT, EXPANDED_LYRICS_WIDTH, EXPANDED_WIDTH, NOTIFICATION_WIDTH,
    TUCKED_CORNER_RADIUS, TUCKED_EAR_FLARE_WIDTH, TUCKED_HEIGHT, TUCKED_WIDTH, WINDOW_WIDTH,
};

/// Snapshot of dynamic island layout state used for hit-testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitTestState {
    /// Detached rounded pill with no ear flares.
    pub floating: bool,
    /// Keep the wide status layout even while idle.
    pub detailed: bool,
    /// Whether the island is currently expanded.
    pub is_expanded: bool,
    /// Whether the pointer is currently hovering the island.
    pub is_hovered: bool,
    /// Whether compact mode is actively showing a synced lyric line.
    pub show_lyrics: bool,
    /// Whether synced lyrics are enabled in expanded mode.
    pub lyrics_enabled: bool,
    /// Whether the primary display is currently occupied by a maximized/fullscreen window.
    pub is_window_maximized: bool,
    /// Whether an imminent prayer alert is active (keeps compact poni visible).
    pub prayer_alert: bool,
    /// Whether a transient Windows notification pill is visible.
    pub notification_active: bool,
    /// Dynamic compact lyric width in logical pixels.
    pub current_lyric_width: i32,
    /// Active expanded carousel page (media, prayer, notifications, or Waktu).
    pub expanded_page: i32,
    /// Whether the wide media source and volume view is open.
    pub media_settings_open: bool,
    /// Animated inner island width, or `0` before Slint reports its first frame.
    pub current_island_width: i32,
    /// Animated inner island height, or `0` before Slint reports its first frame.
    pub current_island_height: i32,
}

impl HitTestState {
    /// Returns `true` when the island should shrink into the top-edge micro-sliver.
    pub fn is_tucked(self) -> bool {
        !self.floating
            && !self.is_expanded
            && self.is_window_maximized
            && !self.lyrics_enabled
            && !self.prayer_alert
            && !self.notification_active
    }
}

fn cubic(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
}

fn curve_x_at_y(y: f32, x: [f32; 4], ys: [f32; 4]) -> f32 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        if cubic(ys[0], ys[1], ys[2], ys[3], mid) < y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    cubic(x[0], x[1], x[2], x[3], (lo + hi) * 0.5)
}

/// Returns `true` if `(logical_x, logical_y)` falls inside the active Dynamic Island
/// silhouette. The two side curves match the endpoints of `NotchShell` in Slint.
pub fn is_point_in_island_contour(logical_x: i32, logical_y: i32, state: HitTestState) -> bool {
    let (island_w, island_h, flare_w, radius) = if state.is_expanded {
        let w = if state.expanded_page == 1 {
            super::PRAYER_WIDTH
        } else if state.expanded_page != 0 || state.lyrics_enabled || state.media_settings_open {
            EXPANDED_LYRICS_WIDTH
        } else {
            EXPANDED_WIDTH
        };
        let w = if state.current_island_width > 0 {
            state.current_island_width
        } else {
            w
        };
        // Keep the existing hover guard during expansion from compact mode.
        let h = state.current_island_height.max(EXPANDED_HEIGHT);
        (w, h, EAR_FLARE_WIDTH, EXPANDED_CORNER_RADIUS)
    } else if state.is_tucked() {
        (
            TUCKED_WIDTH,
            TUCKED_HEIGHT,
            TUCKED_EAR_FLARE_WIDTH,
            TUCKED_CORNER_RADIUS,
        )
    } else {
        let w = if state.notification_active {
            NOTIFICATION_WIDTH
        } else if state.show_lyrics {
            state.current_lyric_width.clamp(
                COMPACT_LYRIC_MIN_WIDTH as i32,
                COMPACT_LYRIC_MAX_WIDTH as i32,
            )
        } else if !state.detailed {
            super::CLOCK_WIDTH
        } else if state.is_hovered {
            COMPACT_HOVER_WIDTH
        } else {
            COMPACT_WIDTH
        };
        (w, COMPACT_HEIGHT, EAR_FLARE_WIDTH, COMPACT_CORNER_RADIUS)
    };

    let island_w = if !state.is_tucked() && state.current_island_width > 0 {
        state.current_island_width
    } else {
        island_w
    };
    if state.floating {
        let y = logical_y - super::FLOATING_GAP;
        let x = (logical_x - WINDOW_WIDTH / 2).abs();
        let r = radius.min(island_h / 2);
        let dx = (x - (island_w / 2 - r)).max(0);
        let dy = (r - y.min(island_h - y)).max(0);
        return dx * dx + dy * dy <= r * r;
    }
    if logical_y < 0 || logical_y > island_h {
        return false;
    }
    let h = island_h as f32;
    let f = flare_w as f32;
    let r = radius as f32;
    let tucked = state.is_tucked();
    let first_y = if tucked { h * 0.5 } else { (h - r).min(14.0) };
    let second_y = if tucked { first_y } else { h - r };
    let span = if tucked { f + 8.0 } else { f + r };
    let y = logical_y as f32;
    let edge = if y < first_y {
        if tucked {
            curve_x_at_y(
                y,
                [0.0, span * 0.25, span * 0.375, span * 0.5],
                [0.0, 0.0, h * 0.25, first_y],
            )
        } else {
            curve_x_at_y(
                y,
                [0.0, f * 0.57, f, f],
                [0.0, 0.0, first_y * 0.36, first_y],
            )
        }
    } else if y <= second_y {
        if tucked {
            span * 0.5
        } else {
            f
        }
    } else if tucked {
        curve_x_at_y(
            y,
            [span * 0.5, span * 0.625, span * 0.75, span],
            [second_y, h * 0.75, h, h],
        )
    } else {
        curve_x_at_y(
            y,
            [f, f, f + r * 0.42, span],
            [second_y, h - r * 0.42, h, h],
        )
    };
    let left = (WINDOW_WIDTH - island_w - 2 * flare_w) as f32 * 0.5;
    let x = logical_x as f32;
    x >= left + edge && x <= WINDOW_WIDTH as f32 - left - edge
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact_state() -> HitTestState {
        HitTestState {
            floating: false,
            detailed: true,
            is_expanded: false,
            is_hovered: false,
            show_lyrics: false,
            lyrics_enabled: false,
            is_window_maximized: false,
            prayer_alert: false,
            notification_active: false,
            current_lyric_width: COMPACT_WIDTH,
            expanded_page: 0,
            media_settings_open: false,
            current_island_width: 0,
            current_island_height: 0,
        }
    }

    #[test]
    fn detached_clock_excludes_the_gap_and_corners() {
        let s = HitTestState {
            floating: true,
            detailed: false,
            is_window_maximized: true,
            ..compact_state()
        };
        assert!(!s.is_tucked());
        assert!(!is_point_in_island_contour(340, 9, s));
        assert!(!is_point_in_island_contour(246, 10, s));
        assert!(is_point_in_island_contour(340, 10, s));
        assert!(is_point_in_island_contour(247, 29, s));
        assert!(!is_point_in_island_contour(245, 29, s));
    }

    #[test]
    fn compact_resting_contour_rejects_surrounding_wall() {
        let state = compact_state();
        // Resting compact: x in [195, 485], y in [0, 38]
        assert!(is_point_in_island_contour(340, 19, state));
        assert!(!is_point_in_island_contour(100, 19, state));
        assert!(!is_point_in_island_contour(550, 19, state));
        assert!(!is_point_in_island_contour(340, 39, state));
        assert!(!is_point_in_island_contour(340, -1, state));
    }

    #[test]
    fn top_ear_flares_only_hit_within_top_14px() {
        let state = compact_state();
        // The flare narrows continuously from x=181 at the top to x=195 at y=14.
        assert!(is_point_in_island_contour(194, 6, state));
        assert!(!is_point_in_island_contour(185, 6, state));
        assert!(!is_point_in_island_contour(495, 14, state));
        // Directly beneath left/right ear flares at y = 20 must pass through
        assert!(!is_point_in_island_contour(185, 20, state));
        assert!(!is_point_in_island_contour(495, 20, state));
    }

    #[test]
    fn bottom_rounded_corners_exclude_outer_corner_pixels() {
        let state = compact_state();
        // Bottom-left bounding corner (195, 38) and bottom-right (485, 38) are outside r=19
        assert!(!is_point_in_island_contour(195, 38, state));
        assert!(!is_point_in_island_contour(485, 38, state));
        // Inside rounded curve along bottom edge center-left / center-right
        assert!(is_point_in_island_contour(215, 38, state));
        assert!(is_point_in_island_contour(465, 38, state));

        let expanded = HitTestState {
            is_expanded: true,
            ..compact_state()
        };
        // Player-only expanded: width 320 -> x in [180, 500], height 184, r = 26
        assert!(!is_point_in_island_contour(180, 184, expanded));
        assert!(!is_point_in_island_contour(500, 184, expanded));
        assert!(is_point_in_island_contour(206, 184, expanded));
    }

    #[test]
    fn compact_lyrics_width_is_clamped_to_spec_bounds() {
        let narrow = HitTestState {
            show_lyrics: true,
            current_lyric_width: 120,
            ..compact_state()
        };
        // Clamped to 280 -> x in [200, 480]
        assert!(is_point_in_island_contour(205, 19, narrow));
        assert!(!is_point_in_island_contour(195, 19, narrow));

        let wide = HitTestState {
            show_lyrics: true,
            current_lyric_width: 600,
            ..compact_state()
        };
        // Clamped to 420 -> x in [130, 550]
        assert!(is_point_in_island_contour(135, 19, wide));
        assert!(!is_point_in_island_contour(125, 19, wide));
    }

    #[test]
    fn expanded_modes_match_player_only_and_two_column_dimensions() {
        let player_only = HitTestState {
            is_expanded: true,
            ..compact_state()
        };
        // 320px wide -> x in [180, 500], height 184px
        assert!(is_point_in_island_contour(340, 184, player_only));
        assert!(!is_point_in_island_contour(340, 185, player_only));
        assert!(!is_point_in_island_contour(100, 100, player_only));

        let with_lyrics = HitTestState {
            is_expanded: true,
            lyrics_enabled: true,
            ..compact_state()
        };
        // 610px wide -> x in [35, 645], height 184px
        assert!(is_point_in_island_contour(60, 100, with_lyrics));
        assert!(is_point_in_island_contour(620, 100, with_lyrics));
        assert!(!is_point_in_island_contour(10, 100, with_lyrics));
        assert!(!is_point_in_island_contour(340, 185, with_lyrics));

        let media_settings = HitTestState {
            is_expanded: true,
            media_settings_open: true,
            ..compact_state()
        };
        assert!(is_point_in_island_contour(60, 100, media_settings));
        assert!(!is_point_in_island_contour(10, 100, media_settings));
        let opening = HitTestState {
            current_island_width: 320,
            ..media_settings
        };
        assert!(!is_point_in_island_contour(60, 100, opening));

        let prayer_page = HitTestState {
            is_expanded: true,
            expanded_page: 1,
            ..compact_state()
        };
        assert!(!is_point_in_island_contour(60, 100, prayer_page));
        assert!(is_point_in_island_contour(117, 100, prayer_page));
        assert!(!is_point_in_island_contour(340, 185, prayer_page));
        let notification_page = HitTestState {
            is_expanded: true,
            expanded_page: 2,
            ..compact_state()
        };
        assert!(is_point_in_island_contour(60, 100, notification_page));
        assert!(!is_point_in_island_contour(10, 100, notification_page));
    }

    #[test]
    fn page_switcher_tracks_the_animated_bottom_edge_and_rounded_corners() {
        use super::super::EXPANDED_PAGE_SWITCHER_HEIGHT;

        let midpoint = (EXPANDED_HEIGHT + EXPANDED_PAGE_SWITCHER_HEIGHT) / 2;
        for height in [EXPANDED_HEIGHT, midpoint, EXPANDED_PAGE_SWITCHER_HEIGHT] {
            let expanded = HitTestState {
                is_expanded: true,
                current_island_height: height,
                ..compact_state()
            };

            assert!(is_point_in_island_contour(340, height, expanded));
            assert!(!is_point_in_island_contour(340, height + 1, expanded));
            assert!(!is_point_in_island_contour(180, height - 2, expanded));
        }

        let collapsed = HitTestState {
            current_island_height: EXPANDED_PAGE_SWITCHER_HEIGHT,
            ..compact_state()
        };
        assert!(!is_point_in_island_contour(340, midpoint, collapsed));
    }

    #[test]
    fn tucked_sliver_shrinks_hit_zone_and_respects_overrides() {
        let tucked = HitTestState {
            is_window_maximized: true,
            ..compact_state()
        };
        assert!(tucked.is_tucked());
        // 96px center -> x in [292, 388], 22px S-curve wings -> [270, 410], height 8px
        assert!(is_point_in_island_contour(340, 4, tucked));
        assert!(is_point_in_island_contour(286, 4, tucked));
        assert!(!is_point_in_island_contour(275, 4, tucked));
        assert!(!is_point_in_island_contour(340, 9, tucked));
        assert!(!is_point_in_island_contour(260, 4, tucked));

        let lyrics_override = HitTestState {
            is_window_maximized: true,
            lyrics_enabled: true,
            ..compact_state()
        };
        assert!(!lyrics_override.is_tucked());
        assert!(is_point_in_island_contour(340, 25, lyrics_override));

        let alert_override = HitTestState {
            is_window_maximized: true,
            prayer_alert: true,
            ..compact_state()
        };
        assert!(!alert_override.is_tucked());
        assert!(is_point_in_island_contour(340, 25, alert_override));

        let expanded_override = HitTestState {
            is_expanded: true,
            is_window_maximized: true,
            ..compact_state()
        };
        assert!(!expanded_override.is_tucked());
        assert!(is_point_in_island_contour(340, 150, expanded_override));
        assert!(!is_point_in_island_contour(340, 185, expanded_override));
    }

    #[test]
    fn notification_pill_uses_its_own_click_through_contour() {
        let state = HitTestState {
            notification_active: true,
            is_window_maximized: true,
            ..compact_state()
        };
        assert!(!state.is_tucked());
        assert!(is_point_in_island_contour(340, 19, state));
        assert!(!is_point_in_island_contour(160, 19, state));
        assert!(!is_point_in_island_contour(520, 19, state));
        assert!(!is_point_in_island_contour(340, 39, state));
    }
}
