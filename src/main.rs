#[cfg(target_os = "linux")]
mod ui;

fn main() {
    #[cfg(target_os = "linux")]
    {
        ui::run();
    }

    #[cfg(not(target_os = "linux"))]
    {
        let cfg = chalz_dock_linux::config::AppConfig::load_or_default();
        println!(
            "ChalzDockLinux targets Wayland/Linux (GTK4 + gtk4-layer-shell). \
             Core config/desktop/physics/sys modules and `cargo test` run on all platforms \
             (config path: {}, dock position: {}).",
            chalz_dock_linux::config::config_file_path().display(),
            cfg.dock_position.label()
        );
    }
}
