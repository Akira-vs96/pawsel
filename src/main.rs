#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::path::PathBuf;

use eframe::egui::ViewportBuilder;

use pawsel::app::{self, AppOptions, PawselApp};
use pawsel::assets::pixel_art;
use pawsel::config::AppConfig;
use pawsel::platform;
#[cfg(target_os = "linux")]
use pawsel::platform::SessionBackend;

fn print_help() {
    println!(
        "Pawsel {} — Cross-platform pixel-art desktop pet companion\n\
         \n\
         USAGE:\n\
         \tpawsel [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \t--open-manager           Open the Customization Manager on startup\n\
         \t--assets-dir <PATH>      Override the Assets/Custom directory\n\
         \t--generate-assets <DIR>  Generate built-in PNG/JSON sprites and icons into <DIR>\n\
         \t--force-wayland          Use native Wayland backend instead of XWayland fallback\n\
         \t--smoke-test <SECS>      Run headless-friendly timed smoke test and exit cleanly\n\
         \t-h, --help               Print this help message\n\
         \t-V, --version            Print version information",
        pawsel::version()
    );
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut assets_dir: Option<PathBuf> = None;
    let mut open_manager = false;
    let mut force_wayland = false;
    let mut smoke_test_secs: Option<u64> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "-V" | "--version" => {
                println!("pawsel {}", pawsel::version());
                return Ok(());
            }
            "--open-manager" => open_manager = true,
            "--force-wayland" => force_wayland = true,
            "--assets-dir" => {
                if let Some(val) = args.get(i + 1) {
                    assets_dir = Some(PathBuf::from(val));
                    i += 1;
                }
            }
            "--generate-assets" => {
                let target = args
                    .get(i + 1)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("assets"));
                if let Err(err) = pixel_art::export_builtin_assets(&target) {
                    eprintln!("Asset generation failed: {err}");
                    std::process::exit(1);
                }
                println!("Generated built-in assets in {}", target.display());
                return Ok(());
            }
            "--smoke-test" => {
                let secs = args
                    .get(i + 1)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(3);
                smoke_test_secs = Some(secs);
                if args.get(i + 1).is_some_and(|s| s.parse::<u64>().is_ok()) {
                    i += 1;
                }
            }
            other => {
                log::warn!("Ignoring unknown CLI flag: {other}");
            }
        }
        i += 1;
    }

    let _backend = platform::detect_session_backend(force_wayland);
    let monitors = platform::list_monitors();
    let cfg = AppConfig::load_or_default(&AppConfig::default_config_path());
    let bounds = app::compute_target_bounds(&monitors, &cfg);

    let mut viewport = ViewportBuilder::default()
        .with_title("Pawsel Overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_position([bounds.x, bounds.y])
        .with_inner_size([bounds.width.max(320.0), bounds.height.max(240.0)]);

    let icon_img = pixel_art::generate_app_icon(64);
    viewport = viewport.with_icon(eframe::egui::IconData {
        rgba: icon_img.into_raw(),
        width: 64,
        height: 64,
    });

    // On Wayland+X11 hybrid desktops, default to XWayland for accurate always-on-top & XFixes click-through.
    #[cfg(target_os = "linux")]
    if matches!(_backend, SessionBackend::XWayland | SessionBackend::X11)
        && std::env::var_os("WINIT_UNIX_BACKEND").is_none()
        && std::env::var_os("DISPLAY").is_some()
    {
        unsafe {
            std::env::set_var("WINIT_UNIX_BACKEND", "x11");
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let app_opts = AppOptions {
        assets_dir,
        open_manager,
        force_wayland,
        smoke_test_secs,
    };

    eframe::run_native(
        "Pawsel",
        options,
        Box::new(move |_cc| Ok(Box::new(PawselApp::new(app_opts)))),
    )
}
