use chalz_dock_linux::config::{AppConfig, DockPosition, ThemePreset};
use chalz_dock_linux::desktop::{discover_applications, DesktopEntry};
use chalz_dock_linux::physics::{dock_item_scales, Spring};
use chalz_dock_linux::sys::audio::{self, AudioSnapshot};
use chalz_dock_linux::sys::media::{self, MediaCommand, MediaSnapshot};
use chalz_dock_linux::sys::system::StatsMonitor;
use chalz_dock_linux::sys::weather::{self, WeatherLocation, WeatherSnapshot};

use gtk4::prelude::*;
use gtk4::{
    gdk, gio, glib, Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider,
    EventControllerMotion, Image, Label, Orientation, Separator, STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const APP_ID: &str = "io.github.chals1029.ChalzDock";
const MAX_DEFAULT_DOCK_APPS: usize = 8;

pub fn run() {
    let app = Application::builder().application_id(APP_ID).build();
    let cfg = AppConfig::load_or_default();

    app.connect_startup({
        let cfg = cfg.clone();
        move |_| {
            apply_css(&cfg);
        }
    });

    app.connect_activate(move |app| {
        build_shell(app, &cfg);
    });

    app.run();
}

fn apply_css(cfg: &AppConfig) {
    let provider = CssProvider::new();
    provider.load_from_string(&build_css(cfg));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_css(cfg: &AppConfig) -> String {
    let dock_alpha = cfg.dock_opacity.clamp(0.42, 0.94);
    let island_alpha = cfg.dynamic_island_opacity.clamp(0.50, 0.96);
    let radius = cfg.dock_corner_radius.round() as i32;
    let (bg_r, bg_g, bg_b, rim_alpha) = match cfg.theme {
        ThemePreset::SmokedObsidian => (8, 9, 11, 0.14),
        ThemePreset::LiquidGlass => (18, 19, 23, 0.22),
    };

    format!(
        r#"
window.chalzdock-transparent-win {{
    background-color: transparent;
}}

.chalzdock-capsule {{
    background-color: rgba({bg_r}, {bg_g}, {bg_b}, {dock_alpha:.2});
    border: 1px solid rgba(228, 228, 231, {rim_alpha:.2});
    border-radius: {radius}px;
    padding: 6px 10px;
}}

.chalzdock-island-capsule {{
    background-color: rgba({bg_r}, {bg_g}, {bg_b}, {island_alpha:.2});
    border: 1px solid rgba(228, 228, 231, {rim_alpha:.2});
    border-radius: 999px;
    padding: 6px 14px;
}}

button.chalzdock-app-btn {{
    background: transparent;
    background-image: none;
    box-shadow: none;
    border: 1px solid transparent;
    border-radius: 10px;
    padding: 4px;
    transition: background-color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-app-btn:hover {{
    background-color: rgba(228, 228, 231, 0.12);
    border-color: rgba(228, 228, 231, 0.18);
}}

button.chalzdock-pill-btn {{
    background: rgba(255, 255, 255, 0.08);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 999px;
    color: #E4E4E7;
    min-width: 26px;
    min-height: 26px;
    padding: 0 7px;
    font-size: 11px;
    font-weight: 600;
    transition: background-color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-pill-btn:hover {{
    background: rgba(255, 255, 255, 0.16);
    border-color: rgba(255, 255, 255, 0.26);
}}

button.chalzdock-play-btn {{
    background: #E4E4E7;
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.35);
    border-radius: 999px;
    color: #08090B;
    min-width: 26px;
    min-height: 26px;
    padding: 0 6px;
    transition: background-color 140ms ease;
}}

button.chalzdock-play-btn:hover {{
    background: #FFFFFF;
}}

.chalzdock-island-sep {{
    background-color: rgba(255, 255, 255, 0.14);
    min-width: 1px;
    min-height: 16px;
    margin: 0 2px;
}}

.chalzdock-dnd-pill {{
    background: rgba(139, 92, 246, 0.22);
    border: 1px solid rgba(167, 139, 250, 0.40);
    border-radius: 999px;
    color: #DDD6FE;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 600;
}}

.chalzdock-divider {{
    background-color: rgba(255, 255, 255, 0.10);
    min-width: 1px;
    min-height: 22px;
    margin: 0 4px;
}}

.chalzdock-label {{
    color: #E4E4E7;
    font-size: 12px;
    font-weight: 600;
}}

.chalzdock-muted {{
    color: #9EA3B0;
    font-size: 11px;
    font-weight: 500;
}}
"#
    )
}

fn select_dock_entries(cfg: &AppConfig) -> Vec<DesktopEntry> {
    let discovered = discover_applications();
    if cfg.pinned_apps.is_empty() {
        return discovered.into_iter().take(MAX_DEFAULT_DOCK_APPS).collect();
    }

    let mut selected = Vec::new();
    for pinned in &cfg.pinned_apps {
        let needle = pinned.trim().to_ascii_lowercase();
        if needle.is_empty() {
            continue;
        }
        if let Some(entry) = discovered.iter().find(|e| {
            e.id.to_ascii_lowercase() == needle
                || e.name.to_ascii_lowercase() == needle
                || e.exec.to_ascii_lowercase().starts_with(&needle)
        }) {
            if !selected.iter().any(|s: &DesktopEntry| s.id == entry.id) {
                selected.push(entry.clone());
            }
        }
    }

    if selected.is_empty() {
        discovered.into_iter().take(MAX_DEFAULT_DOCK_APPS).collect()
    } else {
        selected
    }
}

fn launch_desktop_entry(entry: &DesktopEntry) {
    let app_info = entry
        .source_path
        .as_deref()
        .and_then(gio::DesktopAppInfo::from_filename)
        .or_else(|| gio::DesktopAppInfo::new(&format!("{}.desktop", entry.id)));
    if let Some(info) = app_info {
        let _ = info.launch(&[], gio::AppLaunchContext::NONE);
    }
}

fn build_shell(app: &Application, cfg: &AppConfig) {
    let layer_shell_ok = gtk4_layer_shell::is_supported();
    let entries = select_dock_entries(cfg);

    let (dock_win, stats_label, dock_clock_label) = build_dock_window(app, cfg, &entries, layer_shell_ok);
    dock_win.present();

    let island_handles = if cfg.dynamic_island_enabled {
        let handles = build_island_window(app, cfg, layer_shell_ok);
        handles.window.present();
        Some(handles)
    } else {
        None
    };

    let weather_state: Arc<Mutex<Option<WeatherSnapshot>>> = Arc::new(Mutex::new(None));
    if cfg.dynamic_island_enabled {
        let weather_bg = Arc::clone(&weather_state);
        let custom_loc = cfg.weather_location.as_ref().map(|w| WeatherLocation {
            city: w.city.clone(),
            region: w.region.clone(),
            country: w.country.clone(),
            lat: w.lat,
            lon: w.lon,
        });
        std::thread::spawn(move || {
            loop {
                if let Ok(snap) = weather::fetch_weather_blocking(custom_loc.as_ref()) {
                    if let Ok(mut guard) = weather_bg.lock() {
                        *guard = Some(snap);
                    }
                }
                std::thread::sleep(Duration::from_secs(900));
            }
        });
    }

    let monitor = Rc::new(RefCell::new(StatsMonitor::new()));
    let weather_poll = Arc::clone(&weather_state);
    let dnd_enabled = cfg.dnd_enabled;

    glib::timeout_add_local(Duration::from_secs(1), move || {
        let sys_snap = monitor.borrow_mut().sample();
        stats_label.set_text(&format!("CPU {}% · RAM {}%", sys_snap.cpu_pct, sys_snap.ram_pct));
        dock_clock_label.set_text(&sys_snap.clock_text);

        if let Some(ref island) = island_handles {
            let mut clock_str = sys_snap.clock_text.clone();
            if let Some(bat) = sys_snap.battery_pct {
                clock_str = format!("{clock_str} · {bat}%");
            }
            island.clock_label.set_text(&clock_str);

            let media_snap: MediaSnapshot = media::query_mpris();
            island.media_label.set_text(&media_snap.display_label());
            island.play_icon.set_icon_name(Some(if media_snap.is_playing {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            }));

            let audio_snap: AudioSnapshot = audio::query_audio();
            if audio_snap.available {
                island.volume_icon.set_icon_name(Some(if audio_snap.muted {
                    "audio-volume-muted-symbolic"
                } else {
                    "audio-volume-high-symbolic"
                }));
                let vol_txt = if audio_snap.muted {
                    "Mute".to_string()
                } else {
                    format!("{}%", audio_snap.volume_pct)
                };
                island.volume_label.set_text(&vol_txt);
            }

            if let Ok(guard) = weather_poll.lock() {
                if let Some(ref w) = *guard {
                    island
                        .weather_label
                        .set_text(&format!("{}°C {}", w.temp_c, w.city));
                }
            }

            island.dnd_box.set_visible(dnd_enabled);
        }

        glib::ControlFlow::Continue
    });
}

fn build_dock_window(
    app: &Application,
    cfg: &AppConfig,
    entries: &[DesktopEntry],
    layer_shell_ok: bool,
) -> (ApplicationWindow, Label, Label) {
    let win = ApplicationWindow::builder()
        .application(app)
        .title("ChalzDock")
        .decorated(false)
        .resizable(false)
        .build();
    win.add_css_class("chalzdock-transparent-win");

    let margin = cfg.dock_bottom_gap.round() as i32;
    if layer_shell_ok {
        win.init_layer_shell();
        win.set_namespace("chalzdock-dock");
        win.set_layer(Layer::Top);
        win.auto_exclusive_zone_enable();
        win.set_keyboard_mode(KeyboardMode::None);

        let anchor_edge = match cfg.dock_position {
            DockPosition::Bottom => Edge::Bottom,
            DockPosition::Top => Edge::Top,
            DockPosition::Left => Edge::Left,
            DockPosition::Right => Edge::Right,
        };
        win.set_anchor(anchor_edge, true);
        win.set_margin(anchor_edge, margin);
    }

    let orientation = if cfg.dock_position.is_vertical() {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    };

    let capsule = GtkBox::builder()
        .orientation(orientation)
        .spacing(6)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    capsule.add_css_class("chalzdock-capsule");

    let base_icon_px = (cfg.dock_height.round() as i32 - 12).clamp(24, 64);
    let mut icon_images: Vec<Image> = Vec::with_capacity(entries.len());

    for entry in entries {
        let icon_name = entry
            .icon
            .as_deref()
            .unwrap_or("application-x-executable");
        let img = Image::from_icon_name(icon_name);
        img.set_pixel_size(base_icon_px);

        let btn = Button::builder()
            .child(&img)
            .tooltip_text(&entry.name)
            .build();
        btn.add_css_class("chalzdock-app-btn");

        let entry_clone = entry.clone();
        btn.connect_clicked(move |_| {
            launch_desktop_entry(&entry_clone);
        });

        icon_images.push(img);
        capsule.append(&btn);
    }

    if !entries.is_empty() {
        let sep = Separator::new(if cfg.dock_position.is_vertical() {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        });
        sep.add_css_class("chalzdock-divider");
        capsule.append(&sep);
    }

    let stats_label = Label::new(Some("CPU 0% · RAM 0%"));
    stats_label.add_css_class("chalzdock-muted");

    let clock_label = Label::new(Some("--:--"));
    clock_label.add_css_class("chalzdock-label");

    let info_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(1)
        .valign(Align::Center)
        .build();
    info_box.append(&clock_label);
    info_box.append(&stats_label);
    capsule.append(&info_box);

    if cfg.magnification_enabled && !icon_images.is_empty() {
        let images_rc = Rc::new(icon_images);
        let max_scale = cfg.magnification_max_scale;
        let is_vertical = cfg.dock_position.is_vertical();
        let stride = (base_icon_px + 14) as f32;
        let centers: Vec<f32> = (0..images_rc.len())
            .map(|i| (i as f32 + 0.5) * stride)
            .collect();
        let springs = Rc::new(RefCell::new(vec![Spring::dock_fisheye(1.0); images_rc.len()]));

        let motion = EventControllerMotion::new();
        {
            let images_move = Rc::clone(&images_rc);
            let springs_move = Rc::clone(&springs);
            let centers_move = centers.clone();
            motion.connect_motion(move |_, x, y| {
                let pos = if is_vertical { y as f32 } else { x as f32 };
                let targets = dock_item_scales(&centers_move, Some(pos), stride * 2.2, max_scale);
                let mut sp = springs_move.borrow_mut();
                for (i, img) in images_move.iter().enumerate() {
                    sp[i].target = targets[i];
                    sp[i].step(1.0 / 60.0);
                    let px = ((base_icon_px as f32) * sp[i].value).round() as i32;
                    img.set_pixel_size(px);
                }
            });
        }
        {
            let images_leave = Rc::clone(&images_rc);
            let springs_leave = Rc::clone(&springs);
            motion.connect_leave(move |_| {
                let mut sp = springs_leave.borrow_mut();
                for (i, img) in images_leave.iter().enumerate() {
                    sp[i].snap(1.0);
                    img.set_pixel_size(base_icon_px);
                }
            });
        }
        capsule.add_controller(motion);
    }

    win.set_child(Some(&capsule));
    (win, stats_label, clock_label)
}

struct IslandHandles {
    window: ApplicationWindow,
    clock_label: Label,
    weather_label: Label,
    media_label: Label,
    play_icon: Image,
    volume_icon: Image,
    volume_label: Label,
    dnd_box: GtkBox,
}

fn build_island_window(
    app: &Application,
    cfg: &AppConfig,
    layer_shell_ok: bool,
) -> IslandHandles {
    let win = ApplicationWindow::builder()
        .application(app)
        .title("ChalzDock Island")
        .decorated(false)
        .resizable(false)
        .build();
    win.add_css_class("chalzdock-transparent-win");

    if layer_shell_ok {
        win.init_layer_shell();
        win.set_namespace("chalzdock-island");
        win.set_layer(Layer::Top);
        win.set_anchor(Edge::Top, true);
        win.set_margin(Edge::Top, 10);
        win.set_exclusive_zone(0);
        win.set_keyboard_mode(KeyboardMode::None);
    }

    let capsule = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    capsule.add_css_class("chalzdock-island-capsule");

    let clock_label = Label::new(Some("--:--"));
    clock_label.add_css_class("chalzdock-label");

    let weather_label = Label::new(Some("Weather --°C"));
    weather_label.add_css_class("chalzdock-muted");

    let sep_left = Separator::new(Orientation::Vertical);
    sep_left.add_css_class("chalzdock-island-sep");

    let prev_icon = Image::from_icon_name("media-skip-backward-symbolic");
    prev_icon.set_pixel_size(13);
    let prev_btn = Button::builder()
        .child(&prev_icon)
        .tooltip_text("Previous track")
        .build();
    prev_btn.add_css_class("chalzdock-pill-btn");
    prev_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::Previous));

    let play_icon = Image::from_icon_name("media-playback-start-symbolic");
    play_icon.set_pixel_size(13);
    let play_btn = Button::builder()
        .child(&play_icon)
        .tooltip_text("Play / Pause")
        .build();
    play_btn.add_css_class("chalzdock-play-btn");
    play_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::TogglePlayPause));

    let next_icon = Image::from_icon_name("media-skip-forward-symbolic");
    next_icon.set_pixel_size(13);
    let next_btn = Button::builder()
        .child(&next_icon)
        .tooltip_text("Next track")
        .build();
    next_btn.add_css_class("chalzdock-pill-btn");
    next_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::Next));

    let media_label = Label::new(Some("Nothing Playing"));
    media_label.add_css_class("chalzdock-muted");
    media_label.set_max_width_chars(24);
    media_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let sep_right = Separator::new(Orientation::Vertical);
    sep_right.add_css_class("chalzdock-island-sep");

    let volume_icon = Image::from_icon_name("audio-volume-high-symbolic");
    volume_icon.set_pixel_size(13);
    let volume_label = Label::new(Some("--%"));
    let volume_inner = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(5)
        .valign(Align::Center)
        .build();
    volume_inner.append(&volume_icon);
    volume_inner.append(&volume_label);
    let volume_btn = Button::builder()
        .child(&volume_inner)
        .tooltip_text("Toggle mute")
        .build();
    volume_btn.add_css_class("chalzdock-pill-btn");
    volume_btn.connect_clicked(|_| audio::toggle_mute());

    let dnd_icon = Image::from_icon_name("weather-clear-night-symbolic");
    dnd_icon.set_pixel_size(12);
    let dnd_text = Label::new(Some("Focus"));
    let dnd_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(4)
        .valign(Align::Center)
        .build();
    dnd_box.add_css_class("chalzdock-dnd-pill");
    dnd_box.append(&dnd_icon);
    dnd_box.append(&dnd_text);
    dnd_box.set_visible(cfg.dnd_enabled);

    capsule.append(&clock_label);
    capsule.append(&weather_label);
    capsule.append(&sep_left);
    capsule.append(&prev_btn);
    capsule.append(&play_btn);
    capsule.append(&next_btn);
    capsule.append(&media_label);
    capsule.append(&sep_right);
    capsule.append(&volume_btn);
    capsule.append(&dnd_box);

    win.set_child(Some(&capsule));

    IslandHandles {
        window: win,
        clock_label,
        weather_label,
        media_label,
        play_icon,
        volume_icon,
        volume_label,
        dnd_box,
    }
}
