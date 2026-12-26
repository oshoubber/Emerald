#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
#[cfg(test)]
#[path = "../vendor/eframe/src/native/frame_deadline.rs"]
mod frame_deadline;
mod graphics;
mod hardware;
mod keyboard;
mod macros;
mod model;
mod service;
mod storage;
mod wave_launch;
mod windows;
fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/emerald.png"))
        .expect("compiled Emerald icon")
}
mod updater;
fn main() -> eframe::Result {
    use windows::resume;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(resume::CHECK)) {
        resume::check();
        return Ok(());
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--install-update")) {
        let result = updater::handoff::helper(&std::env::args().collect::<Vec<_>>());
        std::process::exit(i32::from(result.is_err()));
    }
    // The elevated helper never opens the UI or starts device streams.
    if let Some(pause) = windows::razer_services::helper_request() {
        std::process::exit(windows::razer_services::change(pause));
    }
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsString::from("--extend-razer-pause")])
    {
        std::process::exit(i32::from(windows::razer_services::extend_pause().is_err()));
    }
    if std::env::args().any(|v| v == "--inspect") {
        match hardware::discover() {
            Ok(all) => {
                for d in all {
                    println!(
                        "{} ({:04X}, {}) {:?} {}\n  {:?}",
                        d.name,
                        d.pid,
                        d.connection,
                        d.effects,
                        d.note,
                        hardware::read(&d)
                    );
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let snapshot = std::env::var_os("EMERALD_SNAPSHOT").is_some() || app::controller_demo();
    let start_hidden = !snapshot && std::env::args_os().any(|a| a == windows::startup::TRAY_ARG);
    let instance = if snapshot {
        None
    } else {
        let recovery = std::env::args().nth(1).as_deref() == Some(resume::RECOVERED);
        match windows::tray::Instance::claim(start_hidden || recovery)
            .map_err(|error| eframe::Error::AppCreation(error.into()))?
        {
            Some(instance) => {
                resume::record(if recovery {
                    "restart after wake"
                } else {
                    "start"
                });
                let previous = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |info| {
                    if let Some(loc) = info.location() {
                        let file = loc.file().rsplit(['/', '\\']).next().unwrap_or("unknown");
                        resume::record(&format!("panic {file}:{}", loc.line()));
                    }
                    previous(info);
                }));
                Some(instance)
            }
            None => return Ok(()),
        }
    };
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size(
            if instance.is_none() && std::env::args().any(|a| a == "--compact") {
                [900., 638.]
            } else {
                [1280., 800.]
            },
        )
        .with_min_inner_size([900., 638.])
        .with_decorations(false)
        // Winit enables Win32 desktop alpha for the final corner cutouts.
        .with_transparent(true)
        .with_resizable(true)
        .with_visible(!start_hidden)
        .with_icon(window_icon());
    let viewport = if snapshot && std::env::var_os("EMERALD_OFFSCREEN").is_some() {
        viewport
            .with_active(false)
            .with_position([-10000., -10000.])
    } else {
        viewport
    };
    let mut tray = None;
    let result = eframe::run_native(
        "Emerald",
        eframe::NativeOptions {
            viewport,
            // The transparent desktop window is composited by Windows.
            // Pace UI draws with the event timer instead of a second GL wait.
            vsync: false,
            centered: !snapshot || std::env::var_os("EMERALD_OFFSCREEN").is_none(),
            ..Default::default()
        },
        Box::new(|cc| {
            // Let winit initialize process DPI awareness before creating the tray window.
            if instance.is_some() {
                tray = Some(windows::tray::Tray::attach(cc, start_hidden)?);
            }
            Ok(Box::new(app::App::new(cc)))
        }),
    );
    if tray.is_some() {
        if result.is_err() {
            resume::record("window or renderer error");
            drop(tray);
            std::process::exit(resume::RENDER_ERROR);
        }
        resume::record("normal exit");
    }
    drop(tray);
    result
}
