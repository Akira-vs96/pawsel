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

fn print_help() {
    println!(
        "Pawsel {} — Cross-platform pixel-art desktop pet companion\n\
         \n\
         USAGE:\n\
         \tpawsel [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \t--open-manager           Open the Customization Manager on startup (default)\n\
         \t--background             Start silently in the tray without opening the Manager\n\
         \t--assets-dir <PATH>      Override the Assets/Custom directory\n\
         \t--generate-assets <DIR>  Generate built-in PNG/JSON sprites and icons into <DIR>\n\
         \t--force-wayland          Use native Wayland backend instead of XWayland fallback\n\
         \t--fps-log                Log rolling overlay FPS every 2 seconds\n\
         \t--smoke-test <SECS>      Run headless-friendly timed smoke test and exit cleanly\n\
         \t-h, --help               Print this help message\n\
         \t-V, --version            Print version information",
        pawsel::version()
    );
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,zbus=warn"))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut assets_dir: Option<PathBuf> = None;
    let mut open_manager = true;
    let mut force_wayland = false;
    let mut fps_log = false;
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
            "--background" | "--tray-only" | "--minimized" => open_manager = false,
            "--force-wayland" => force_wayland = true,
            "--fps-log" => fps_log = true,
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

    let single_instance = if smoke_test_secs.is_none() {
        match platform::single_instance::acquire(open_manager) {
            platform::single_instance::SingleInstanceOutcome::Primary(guard) => Some(guard),
            platform::single_instance::SingleInstanceOutcome::AlreadyRunningNotified => {
                log::info!("Pawsel is already running; notified existing instance.");
                return Ok(());
            }
        }
    } else {
        None
    };

    let backend = platform::detect_session_backend(force_wayland);
    let monitors = platform::list_monitors();
    let cfg = AppConfig::load_or_default(&AppConfig::default_config_path());
    let bounds = app::compute_target_bounds(&monitors, &cfg);
    let dpi_scale = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .map(|m| m.scale_factor)
        .unwrap_or(1.0)
        .max(1.0);

    let mut viewport = ViewportBuilder::default()
        .with_title("Pawsel Overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_position([bounds.x / dpi_scale, bounds.y / dpi_scale])
        .with_inner_size([
            (bounds.width / dpi_scale).max(320.0),
            (bounds.height / dpi_scale).max(240.0),
        ]);
    if cfg.system.always_on_top {
        viewport = viewport.with_always_on_top();
    }

    let icon_img = pixel_art::generate_app_icon(64);
    viewport = viewport.with_icon(eframe::egui::IconData {
        rgba: icon_img.into_raw(),
        width: 64,
        height: 64,
    });

    // winit 0.29+ removed WINIT_UNIX_BACKEND and always prefers WAYLAND_DISPLAY when set.
    // On hybrid Wayland+X11 desktops, unset WAYLAND_DISPLAY/WAYLAND_SOCKET before creating
    // the event loop so winit runs on XWayland with reliable always-on-top & SHAPE click-through.
    #[cfg(target_os = "linux")]
    if backend == pawsel::platform::SessionBackend::XWayland
        && std::env::var_os("DISPLAY").is_some()
    {
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("WAYLAND_SOCKET");
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: false,
            ..Default::default()
        },
        ..Default::default()
    };

    let app_opts = AppOptions {
        assets_dir,
        open_manager,
        force_wayland,
        fps_log,
        smoke_test_secs,
        backend,
        single_instance,
    };

    eframe::run_native(
        "Pawsel",
        options,
        Box::new(move |_cc| Ok(Box::new(PawselApp::new(app_opts)))),
    )
}
