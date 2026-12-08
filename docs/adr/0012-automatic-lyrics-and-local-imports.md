# ADR-0012: Resolve Lyrics Through Local Imports and Catalog Fallback

- **Status:** Accepted
- **Date:** 2026-12-08

## Context

NabyScape's lyric workflow supports LRCLIB and timed local files. Fidra Island already supports LRCLIB and NetEase, but requires manual catalog changes and has no local import.

## Decision

Offer Otomatis, LRCLIB, NetEase, and LRC lokal. Automatic lookup tries local LRC, then LRCLIB and NetEase, with separate online catalog caches. Explicit choices use the selected source. Keep existing saved choices and default new preferences to Otomatis.

Use a Windows file picker on an on-demand worker. Store validated LRC separately from the expiring provider caches. Associate the import with the reported title and artist captured when the dialog opens. The media worker tracks request IDs and accepts results only for the current request.

## Consequences

- Users can recover lyrics for a missing catalog track without a music-service login.
- Automatic lookup may take longer when the first catalog misses. Local-only lookup operates offline.
- A title or artist variation in another media session can require a separate import.
