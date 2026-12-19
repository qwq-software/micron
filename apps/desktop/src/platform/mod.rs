//! Native services, bundled fonts and user preferences.

pub(crate) mod fonts;
#[cfg(target_os = "macos")]
pub(crate) mod native_input;
pub(crate) mod settings;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod updates;
