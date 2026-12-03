# ADR-0009: Make Synced Lyrics Provider Selectable

- **Status:** Accepted
- **Date:** 2026-12-03

## Context

LRCLIB does not contain every track or lyric version. Users need to choose another synced lyric catalog without changing the media session or blocking the Slint event loop.

## Decision

Keep LRCLIB as the default and add NetEase Cloud Music as a second timestamped LRC source. Persist the selected `LyricsSource` in config and expose a compact selector in the expanded toolbar. The media worker includes the source in fetch requests and accepts results only for the active song and source. The lyric fetcher retains request deduplication and uses separate provider cache keys and directories. NetEase search requires matching title and artist, checks duration when known, then tries up to five candidates for nonempty timestamped LRC.

## Consequences

### Positive

- Users can switch catalogs for the current song without restarting or waiting on the UI thread.
- Old responses cannot overwrite lyrics from the newly selected provider.
- Cache entries from one provider cannot mask results from the other.

### Trade-offs & Risks

- NetEase's public search and lyric endpoints are outside this project's control and may change or limit requests. A missing synced lyric remains a normal no-result state for that provider.
- NetEase may not contain the same songs or timing as LRCLIB; the user chooses which catalog to display.
