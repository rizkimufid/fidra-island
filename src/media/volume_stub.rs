//! No-op output volume controller on non-Windows targets.

/// Non-Windows volume controller stub.
pub struct VolumeController;

impl VolumeController {
    /// Creates a no-op controller.
    pub fn new() -> Self {
        Self
    }
    /// No output endpoint exists on this platform.
    pub fn poll(&mut self) -> Option<(f32, bool)> {
        None
    }
    /// No-op on non-Windows targets.
    pub fn set_volume(&mut self, _value: f32) {}
    /// No-op on non-Windows targets.
    pub fn toggle_mute(&mut self) {}
}
