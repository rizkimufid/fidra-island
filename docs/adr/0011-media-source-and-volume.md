# ADR 0011: Select GSMTC Sessions and Control Default Output Volume

- Status: Accepted
- Date: 2026-12-04

## Context

GSMTC provides playback sessions but no master output volume. Users need to choose a specific player when several sessions exist and adjust Windows audio without leaving the island.

## Decision

Enumerate GSMTC sessions on the media worker every two seconds. Keep Auto as the default; a manually chosen process-local session ID remains selected if its session disappears, with an unavailable indication. Read and change the default multimedia render endpoint through the documented Core Audio `IAudioEndpointVolume` API on the same worker. Do not switch output devices until a supported public API is available.

## Consequences

The session list and volume state update without blocking Slint. Manual IDs do not persist across launches. Volume changes apply to the Windows default output, not only to the selected media application. The media settings view temporarily expands the inner island to `610px`, while Win32 hit-testing follows its animated width inside the fixed root window.
