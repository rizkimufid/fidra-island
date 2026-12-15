# ADR-0014 — Keep primary activities in the notch

- **Status:** Accepted
- **Date:** 2026-12-12

## Context

The user wants activities such as agenda, notes, hydration, file references, phone transfer, camera preview and dictation to be completed from the notch. Earlier companion windows put these actions outside the primary experience and contradicted that requirement. The root window must remain fixed at 680 × 220 logical pixels.

## Decision

Keep activity selection and primary actions inside the notch. Use a companion window only for independent desktop surfaces such as widgets and Dock. Start network, clipboard and device work only after explicit user action; stop capture and transfer work when the user leaves the activity. Keep blocking work on workers and return state through Slint event-loop upgrades.

## Consequences

### Positive

- Users can initiate and complete primary Shelf actions without opening a settings or companion window.
- Clipboard, camera, dictation and LAN transfer remain opt-in and have visible controls in the same activity surface.
- Existing fixed-window geometry and worker boundaries are preserved.

### Trade-offs & Risks

- Dense activities need compact tabs and may require scrolling or companion dialogs for operating-system pickers.
- Native camera, speech and LAN behavior still needs runtime verification on supported Windows devices.
- Desktop widgets and Dock remain separate windows because they occupy the desktop persistently.
