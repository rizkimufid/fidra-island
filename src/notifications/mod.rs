//! Windows notification listener and transient island presentation.

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::{request_access, start, Command};

#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(not(target_os = "windows"))]
pub(crate) use stub::{request_access, start, Command};
