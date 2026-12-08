# ADR 0010: Windows notification listener with unpackaged fallback

- **Status:** Accepted
- **Date:** 2026-12-03

## Context

Fidra Island is distributed as a portable EXE and an Inno installer. Windows' `UserNotificationListener` requires user consent. An unpackaged process may be allowed to read Action Center snapshots while rejecting `NotificationChanged` event subscription. The overlay must keep its fixed root window and click-through behavior.

## Decision

Keep the portable build available. The listener starts only after the user enables Windows Notifications in the tray. Its access request begins on the UI thread; a worker first tries event subscription and falls back to 1.5-second toast snapshot comparisons if unavailable. The first snapshot establishes a baseline. A bounded transient display queue and session-only history stay in memory. Message previews require a separate opt-in toggle and default to off. A signed sparse MSIX identity companion remains optional for event-driven releases.

## Consequences

The fallback wakes every 1.5 seconds only while enabled and can show a notification up to one polling interval later than an event listener. Release builders need a trusted code-signing certificate only for the identity companion. Notifications from apps that do not publish to the Windows notification platform are outside the listener's reach. The source name and optional preview remain in memory and are never logged or persisted.
