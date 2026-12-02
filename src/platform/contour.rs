//! Synchronized Dynamic Island hit-test contour geometry across tucked, compact, and expanded modes.

use super::{
    COMPACT_CORNER_RADIUS, COMPACT_HEIGHT, COMPACT_HOVER_WIDTH, COMPACT_LYRIC_MAX_WIDTH,
    COMPACT_LYRIC_MIN_WIDTH, COMPACT_WIDTH, EAR_FLARE_WIDTH, EXPANDED_CORNER_RADIUS,
    EXPANDED_HEIGHT, EXPANDED_LYRICS_WIDTH, EXPANDED_WIDTH, TUCKED_CORNER_RADIUS,
    TUCKED_EAR_FLARE_WIDTH, TUCKED_HEIGHT, TUCKED_WIDTH, WINDOW_WIDTH,
};

/// Snapshot of dynamic island layout state used for hit-testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitTestState {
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
    /// Dynamic compact lyric width in logical pixels.
    pub current_lyric_width: i32,
    /// Active expanded carousel page (`0` = music/lyrics, `1` = prayer times).
    pub expanded_page: i32,
}

impl HitTestState {
    /// Returns `true` when the island should shrink into the top-edge micro-sliver.
    pub fn is_tucked(self) -> bool {
        !self.is_expanded && self.is_window_maximized && !self.lyrics_enabled && !self.prayer_alert
    }
}

/// Returns `true` if `(logical_x, logical_y)` falls inside the active Dynamic Island
/// contour (including top-edge tangential ear flares and rounded bottom corners).
pub fn is_point_in_island_contour(logical_x: i32, logical_y: i32, state: HitTestState) -> bool {
    let (island_w, island_h, flare_w, radius) = if state.is_expanded {
        let w = if state.expanded_page == 1 || state.lyrics_enabled {
            EXPANDED_LYRICS_WIDTH
        } else {
            EXPANDED_WIDTH
        };
        (w, EXPANDED_HEIGHT, EAR_FLARE_WIDTH, EXPANDED_CORNER_RADIUS)
    } else if state.is_tucked() {
        (
            TUCKED_WIDTH,
            TUCKED_HEIGHT,
            TUCKED_EAR_FLARE_WIDTH,
            TUCKED_CORNER_RADIUS,
        )
    } else {
        let w = if state.show_lyrics {
            state.current_lyric_width.clamp(
                COMPACT_LYRIC_MIN_WIDTH as i32,
                COMPACT_LYRIC_MAX_WIDTH as i32,
            )
        } else if state.is_hovered {
            COMPACT_HOVER_WIDTH
        } else {
            COMPACT_WIDTH
        };
        (w, COMPACT_HEIGHT, EAR_FLARE_WIDTH, COMPACT_CORNER_RADIUS)
    };

    let island_x = (WINDOW_WIDTH - island_w) / 2;

    if logical_y < 0 || logical_y > island_h {
        return false;
    }

    if logical_y <= flare_w {
        return logical_x >= island_x - flare_w && logical_x <= island_x + island_w + flare_w;
    }

    if logical_x < island_x || logical_x > island_x + island_w {
        return false;
    }

    if logical_y > island_h - radius {
        if logical_x < island_x + radius {
            let dx = (island_x + radius) - logical_x;
            let dy = logical_y - (island_h - radius);
            if dx * dx + dy * dy > radius * radius {
                return false;
            }
        } else if logical_x > island_x + island_w - radius {
            let dx = logical_x - (island_x + island_w - radius);
            let dy = logical_y - (island_h - radius);
            if dx * dx + dy * dy > radius * radius {
                return false;
            }
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact_state() -> HitTestState {
        HitTestState {
            is_expanded: false,
            is_hovered: false,
            show_lyrics: false,
            lyrics_enabled: false,
            is_window_maximized: false,
            prayer_alert: false,
            current_lyric_width: COMPACT_WIDTH,
            expanded_page: 0,
        }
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
        // Left flare spans x in [181, 195), y in [0, 14]
        assert!(is_point_in_island_contour(185, 6, state));
        assert!(is_point_in_island_contour(495, 14, state));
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
        assert!(is_point_in_island_contour(214, 38, state));
        assert!(is_point_in_island_contour(466, 38, state));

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

        let prayer_page = HitTestState {
            is_expanded: true,
            expanded_page: 1,
            ..compact_state()
        };
        assert!(is_point_in_island_contour(60, 100, prayer_page));
        assert!(!is_point_in_island_contour(340, 185, prayer_page));
    }

    #[test]
    fn tucked_sliver_shrinks_hit_zone_and_respects_overrides() {
        let tucked = HitTestState {
            is_window_maximized: true,
            ..compact_state()
        };
        assert!(tucked.is_tucked());
        // 116px wide -> x in [282, 398], 6px flare -> [276, 404], height 6px
        assert!(is_point_in_island_contour(340, 3, tucked));
        assert!(is_point_in_island_contour(278, 3, tucked));
        assert!(!is_point_in_island_contour(340, 7, tucked));
        assert!(!is_point_in_island_contour(250, 3, tucked));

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
}
