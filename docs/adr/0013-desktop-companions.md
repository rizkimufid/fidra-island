# ADR-0013 — Keep desktop tools in optional companion windows

- **Status** Superseded by ADR-0014
- **Date** 2026-12-12

## Context

The 680 × 220 overlay needs stable geometry and pointer passthrough. A file shelf, a journal and movable widgets need independent focus and more room.

## Decision

Keep a single Slint event loop. Let companion windows share the main media and status model through weak handles. Store layout, file references and journal data in separate JSON files. Use the existing Rust Windows bindings for native device support. Enable the Slint Winit extension for drops and use qrcodegen for local session links.

## Consequences

### Positive

The primary overlay keeps its Win32 contour and retains its existing music and lyrics workers. Camera, dictation and LAN sharing require explicit activation.

### Trade-offs and risks

The Winit extension ties dropped-file support to a backend-specific API. The additional views increase binary size. HTTP sessions require a trusted LAN. Windows permissions and capabilities vary across packaged and unpackaged builds. Leave the taskbar untouched until recovery after crashes and Explorer restarts is verified.
