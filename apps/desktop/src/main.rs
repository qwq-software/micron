//! Runs the Rust application directly on the machine's native backend.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use platform_linux as platform;
#[cfg(target_os = "macos")]
use platform_macos as platform;
#[cfg(target_os = "windows")]
use platform_windows as platform;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    let mode = std::env::args().nth(1);
    if matches!(mode.as_deref(), Some("--mcp")) {
        std::process::exit(if micron::local_mcp::stdio().is_ok() {
            0
        } else {
            1
        });
    }
    env_logger::init();
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn micron_set_dock_icon(data: *const u8, len: usize);
        }
        static ICON: &[u8] = include_bytes!("../icons/Micron.png");
        // Static bytes remain valid until AppKit consumes the queued request.
        unsafe { micron_set_dock_icon(ICON.as_ptr(), ICON.len()) }
    }
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<micron::App>()),
        platform::AppOptions {
            title: "Micron".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "app.micron.editor".to_owned(),
            size: (1440, 900),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("Run this binary on macOS, Windows or Linux.");
