mod css;

use chalz_dock_linux::config::{
    AppConfig, DockPosition, DockStackConfig, StackColor, StackIcon, ThemePreset,
};
use chalz_dock_linux::desktop::{
    discover_applications, select_dock_entries_from, DesktopEntry,
};
use chalz_dock_linux::physics::{dock_item_scales, Spring};
use chalz_dock_linux::sys::audio::{self, AudioSnapshot};
use chalz_dock_linux::sys::media::{self, MediaCommand, MediaSnapshot};
use chalz_dock_linux::sys::system::{StatsMonitor, SystemSnapshot};
use chalz_dock_linux::sys::weather::{self, WeatherLocation, WeatherSnapshot};

use gtk4::prelude::*;
use gtk4::{
    gdk, gio, glib, Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider,
    Entry, EventControllerMotion, Image, Label, Orientation, PolicyType, Popover, PositionType,
    ProgressBar, Scale, ScrolledWindow, Separator, Stack, StackTransitionType, Switch,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const APP_ID: &str = "io.github.chals1029.ChalzDock";
const MAX_DEFAULT_DOCK_APPS: usize = 8;
const MAX_STACK_PREVIEW_ITEMS: usize = 16;

pub fn run() {
    let app = Application::builder().application_id(APP_ID).build();
    let cfg = Rc::new(RefCell::new(AppConfig::load_or_default()));
    let css_provider: Rc<RefCell<Option<CssProvider>>> = Rc::new(RefCell::new(None));

    app.connect_startup({
        let cfg = Rc::clone(&cfg);
        let css_provider = Rc::clone(&css_provider);
        move |_| {
            let provider = CssProvider::new();
            provider.load_from_string(&css::build_css(&cfg.borrow()));
            if let Some(display) = gdk::Display::default() {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
            *css_provider.borrow_mut() = Some(provider);
        }
    });

    app.connect_activate(move |app| {
        build_shell(app, Rc::clone(&cfg), Rc::clone(&css_provider));
    });

    app.run();
}

fn island_should_be_visible(cfg: &AppConfig) -> bool {
    cfg.dynamic_island_enabled && !cfg.dock_position.is_top()
}

fn select_dock_entries(cfg: &AppConfig) -> Vec<DesktopEntry> {
    select_dock_entries_from(
        discover_applications(),
        &cfg.pinned_apps,
        MAX_DEFAULT_DOCK_APPS,
    )
}

fn launch_desktop_entry(entry: &DesktopEntry) {
    let app_info = entry
        .source_path
        .as_deref()
        .and_then(gio::DesktopAppInfo::from_filename)
        .or_else(|| gio::DesktopAppInfo::new(&entry.id))
        .or_else(|| gio::DesktopAppInfo::new(&format!("{}.desktop", entry.id)));
    if let Some(info) = app_info {
        let _ = info.launch(&[], gio::AppLaunchContext::NONE);
    }
}

fn open_path_uri(path: &Path) {
    let uri = gio::File::for_path(path).uri();
    let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
}

fn open_trash_uri() {
    let _ = gio::AppInfo::launch_default_for_uri("trash:///", gio::AppLaunchContext::NONE);
}

fn run_session_command(
    program: &'static str,
    arg: &'static str,
    pop: &Popover,
    status_label: &Label,
) {
    status_label.set_visible(false);
    let outcome: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
    let outcome_bg = Arc::clone(&outcome);

    std::thread::spawn(move || {
        let res = match Command::new(program)
            .arg(arg)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
        {
            Ok(out) if out.status.success() => Ok(()),
            Ok(out) => {
                let err_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let detail = if err_txt.is_empty() {
                    format!("{program} {arg} exited with {}", out.status)
                } else {
                    format!("{program} {arg}: {err_txt}")
                };
                Err(detail)
            }
            Err(e) => Err(format!("Failed to launch {program} {arg}: {e}")),
        };

        if let Err(ref msg) = res {
            eprintln!("ChalzDock power command error: {msg}");
        }
        if let Ok(mut guard) = outcome_bg.lock() {
            *guard = Some(res);
        }
    });

    let pop_ref = pop.clone();
    let lbl_ref = status_label.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let finished = outcome.try_lock().ok().and_then(|mut g| g.take());
        match finished {
            Some(Ok(())) => {
                lbl_ref.set_visible(false);
                pop_ref.popdown();
                glib::ControlFlow::Break
            }
            Some(Err(msg)) => {
                lbl_ref.set_text(&msg);
                lbl_ref.set_visible(true);
                glib::ControlFlow::Break
            }
            None => glib::ControlFlow::Continue,
        }
    });
}

fn stack_visual_style(stack: &DockStackConfig) -> (&'static str, &'static str) {
    let resolved_icon = stack.icon.resolve_for_folder(&stack.name, &stack.path);
    let icon_name = match resolved_icon {
        StackIcon::Downloads => "folder-download-symbolic",
        StackIcon::Documents => "folder-documents-symbolic",
        StackIcon::Pictures => "folder-pictures-symbolic",
        StackIcon::Music => "folder-music-symbolic",
        StackIcon::Videos => "folder-videos-symbolic",
        _ => "folder-symbolic",
    };

    let css_class = match stack.color {
        StackColor::Blue | StackColor::Cobalt | StackColor::Teal => "chalzdock-stack-blue",
        StackColor::Violet | StackColor::Purple | StackColor::Pink => "chalzdock-stack-violet",
        StackColor::Amber | StackColor::Orange | StackColor::Gold => "chalzdock-stack-amber",
        StackColor::Emerald => "chalzdock-stack-emerald",
        StackColor::Graphite => "chalzdock-stack-blue",
        StackColor::Auto => match resolved_icon {
            StackIcon::Downloads | StackIcon::Folder => "chalzdock-stack-blue",
            StackIcon::Code | StackIcon::Games | StackIcon::Star => "chalzdock-stack-violet",
            StackIcon::Documents | StackIcon::Pictures | StackIcon::Desktop => {
                "chalzdock-stack-amber"
            }
            StackIcon::Music | StackIcon::Videos => "chalzdock-stack-emerald",
            StackIcon::Auto => "chalzdock-stack-blue",
        },
    };

    (icon_name, css_class)
}

fn list_recent_stack_entries(dir: &Path, limit: usize) -> Vec<(String, PathBuf, bool)> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<(SystemTime, String, PathBuf, bool)> = read_dir
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                return None;
            }
            let path = entry.path();
            let meta = entry.metadata().ok()?;
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some((modified, name, path, meta.is_dir()))
        })
        .collect();

    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    items
        .into_iter()
        .take(limit)
        .map(|(_, name, path, is_dir)| (name, path, is_dir))
        .collect()
}

fn popover_position_for(pos: DockPosition) -> PositionType {
    match pos {
        DockPosition::Bottom => PositionType::Top,
        DockPosition::Top => PositionType::Bottom,
        DockPosition::Left => PositionType::Right,
        DockPosition::Right => PositionType::Left,
    }
}

fn apply_dock_layout(
    win: &ApplicationWindow,
    capsule: &GtkBox,
    dividers: &[Separator],
    popovers: &[Popover],
    pos: DockPosition,
    margin: i32,
    layer_shell_ok: bool,
) {
    if layer_shell_ok {
        win.set_anchor(Edge::Bottom, pos == DockPosition::Bottom);
        win.set_anchor(Edge::Top, pos == DockPosition::Top);
        win.set_anchor(Edge::Left, pos == DockPosition::Left);
        win.set_anchor(Edge::Right, pos == DockPosition::Right);

        win.set_margin(Edge::Bottom, if pos == DockPosition::Bottom { margin } else { 0 });
        win.set_margin(Edge::Top, if pos == DockPosition::Top { margin } else { 0 });
        win.set_margin(Edge::Left, if pos == DockPosition::Left { margin } else { 0 });
        win.set_margin(Edge::Right, if pos == DockPosition::Right { margin } else { 0 });
    }

    let is_vert = pos.is_vertical();
    capsule.set_orientation(if is_vert {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    });

    let div_orient = if is_vert {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };
    for sep in dividers {
        sep.set_orientation(div_orient);
        if is_vert {
            sep.set_size_request(22, 1);
        } else {
            sep.set_size_request(1, 22);
        }
    }

    let pop_pos = popover_position_for(pos);
    for pop in popovers {
        pop.set_position(pop_pos);
    }

    win.queue_resize();
}

struct WeatherPoller {
    active: Arc<AtomicBool>,
    started: bool,
    snapshot: Arc<Mutex<Option<WeatherSnapshot>>>,
    custom_loc: Option<WeatherLocation>,
}

impl WeatherPoller {
    fn new(custom_loc: Option<WeatherLocation>) -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            started: false,
            snapshot: Arc::new(Mutex::new(None)),
            custom_loc,
        }
    }

    fn sync(&mut self, should_poll: bool) {
        self.active.store(should_poll, Ordering::Relaxed);
        if should_poll && !self.started {
            self.started = true;
            let active = Arc::clone(&self.active);
            let snapshot = Arc::clone(&self.snapshot);
            let loc = self.custom_loc.clone();

            std::thread::spawn(move || {
                let mut last_fetch: Option<Instant> = None;
                loop {
                    if active.load(Ordering::Relaxed) {
                        let due = last_fetch
                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(900));
                        if due {
                            if let Ok(snap) = weather::fetch_weather_blocking(loc.as_ref()) {
                                if let Ok(mut guard) = snapshot.lock() {
                                    *guard = Some(snap);
                                }
                            }
                            last_fetch = Some(Instant::now());
                        }
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            });
        }
    }
}

struct IslandHandles {
    window: ApplicationWindow,
    idle_clock_label: Label,
    idle_weather_icon: Image,
    idle_weather_label: Label,
    idle_dnd_icon: Image,
    media_title_label: Label,
    media_subtitle_label: Label,
    play_icon: Image,
    volume_icon: Image,
    volume_label: Label,
    expanded_weather_icon: Image,
    expanded_temp_label: Label,
    expanded_city_label: Label,
    expanded_cond_label: Label,
    expanded_weather_details: Label,
    focus_toggle_btn: Button,
    focus_toggle_label: Label,
}

struct DockHandles {
    window: ApplicationWindow,
    clock_label: Label,
    stats_label: Label,
    cc_btn: Button,
    cc_dnd_btn: Button,
    cc_dnd_badge: Label,
    cc_mute_icon: Image,
    cc_vol_scale: Scale,
    cc_vol_label: Label,
    vol_syncing: Rc<Cell<bool>>,
    sysmon_kernel_badge: Label,
    sysmon_cpu_label: Label,
    sysmon_cpu_bar: ProgressBar,
    sysmon_ram_label: Label,
    sysmon_ram_bar: ProgressBar,
    sysmon_bat_label: Label,
    sysmon_bat_bar: ProgressBar,
    settings_dnd_switch: Switch,
    dnd_syncing: Rc<Cell<bool>>,
    settings_popover: Popover,
}

struct SyncTargets {
    cfg: Rc<RefCell<AppConfig>>,
    dnd_syncing: Rc<Cell<bool>>,
    cc_btn: Button,
    cc_dnd_btn: Button,
    cc_dnd_badge: Label,
    settings_dnd_switch: Switch,
    idle_dnd_icon: Image,
    focus_toggle_btn: Button,
    focus_toggle_label: Label,
}

impl SyncTargets {
    fn set_dnd(&self, enabled: bool) {
        {
            let mut guard = self.cfg.borrow_mut();
            guard.dnd_enabled = enabled;
            let _ = guard.save();
        }
        self.apply_dnd_visuals(enabled);
    }

    fn toggle_dnd(&self) {
        let next = !self.cfg.borrow().dnd_enabled;
        self.set_dnd(next);
    }

    fn apply_dnd_visuals(&self, enabled: bool) {
        set_active_class(&self.cc_btn, enabled);
        set_active_class(&self.cc_dnd_btn, enabled);
        self.cc_dnd_badge.set_text(if enabled { "On" } else { "Off" });

        self.dnd_syncing.set(true);
        if self.settings_dnd_switch.is_active() != enabled {
            self.settings_dnd_switch.set_active(enabled);
        }
        self.dnd_syncing.set(false);

        self.idle_dnd_icon.set_visible(enabled);
        set_active_class(&self.focus_toggle_btn, enabled);
        self.focus_toggle_label.set_text(if enabled {
            "Focus Mode: Active"
        } else {
            "Focus Mode: Off"
        });
    }
}

fn set_active_class(widget: &impl IsA<gtk4::Widget>, active: bool) {
    if active {
        widget.add_css_class("active");
    } else {
        widget.remove_css_class("active");
    }
}

fn clear_box_children(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn make_styled_popover(content: &impl IsA<gtk4::Widget>, pos: PositionType) -> Popover {
    let pop = Popover::builder()
        .child(content)
        .autohide(true)
        .position(pos)
        .build();
    pop.add_css_class("chalzdock-popover");
    pop
}

fn attach_popover_to_button(btn: &Button, pop: &Popover) {
    pop.set_parent(btn);
    let pop_cleanup = pop.clone();
    btn.connect_destroy(move |_| {
        pop_cleanup.unparent();
    });
}

fn build_shell(
    app: &Application,
    cfg: Rc<RefCell<AppConfig>>,
    css_provider: Rc<RefCell<Option<CssProvider>>>,
) {
    let layer_shell_ok = gtk4_layer_shell::is_supported();
    let all_apps = discover_applications();
    let dock_entries = {
        let cfg_ref = cfg.borrow();
        select_dock_entries(&cfg_ref)
    };

    let custom_loc = cfg.borrow().weather_location.as_ref().map(|w| WeatherLocation {
        city: w.city.clone(),
        region: w.region.clone(),
        country: w.country.clone(),
        lat: w.lat,
        lon: w.lon,
    });
    let weather_poller = Rc::new(RefCell::new(WeatherPoller::new(custom_loc)));

    let dnd_state_slot: Rc<RefCell<Option<Rc<SyncTargets>>>> = Rc::new(RefCell::new(None));
    let island_window_slot: Rc<RefCell<Option<ApplicationWindow>>> = Rc::new(RefCell::new(None));

    let dock = build_dock_window(
        app,
        Rc::clone(&cfg),
        Rc::clone(&css_provider),
        &dock_entries,
        &all_apps,
        layer_shell_ok,
        Rc::clone(&dnd_state_slot),
        Rc::clone(&island_window_slot),
        Rc::clone(&weather_poller),
    );

    let settings_pop_for_island = dock.settings_popover.clone();
    let island = build_island_window(
        app,
        &cfg.borrow(),
        layer_shell_ok,
        Rc::clone(&dnd_state_slot),
        move || {
            settings_pop_for_island.popup();
        },
    );

    *island_window_slot.borrow_mut() = Some(island.window.clone());

    let sync = Rc::new(SyncTargets {
        cfg: Rc::clone(&cfg),
        dnd_syncing: Rc::clone(&dock.dnd_syncing),
        cc_btn: dock.cc_btn.clone(),
        cc_dnd_btn: dock.cc_dnd_btn.clone(),
        cc_dnd_badge: dock.cc_dnd_badge.clone(),
        settings_dnd_switch: dock.settings_dnd_switch.clone(),
        idle_dnd_icon: island.idle_dnd_icon.clone(),
        focus_toggle_btn: island.focus_toggle_btn.clone(),
        focus_toggle_label: island.focus_toggle_label.clone(),
    });
    sync.apply_dnd_visuals(cfg.borrow().dnd_enabled);
    *dnd_state_slot.borrow_mut() = Some(sync);

    dock.window.present();

    let show_island = island_should_be_visible(&cfg.borrow());
    if show_island {
        island.window.present();
    } else {
        island.window.set_visible(false);
    }
    weather_poller.borrow_mut().sync(show_island);

    // Non-blocking background polling for MPRIS + PipeWire/PulseAudio so GTK UI thread never blocks.
    let av_state: Arc<Mutex<(MediaSnapshot, AudioSnapshot)>> =
        Arc::new(Mutex::new((MediaSnapshot::default(), AudioSnapshot::default())));
    {
        let av_bg = Arc::clone(&av_state);
        std::thread::spawn(move || loop {
            let media_snap = media::query_mpris();
            let audio_snap = audio::query_audio();
            if let Ok(mut guard) = av_bg.lock() {
                *guard = (media_snap, audio_snap);
            }
            std::thread::sleep(Duration::from_secs(1));
        });
    }

    let monitor = Rc::new(RefCell::new(StatsMonitor::new()));
    let weather_snapshot = Arc::clone(&weather_poller.borrow().snapshot);
    let av_poll = Arc::clone(&av_state);
    let cfg_tick = Rc::clone(&cfg);

    let update_tick = move || {
        let sys_snap = monitor.borrow_mut().sample();
        let (media_snap, audio_snap) = av_poll
            .try_lock()
            .map(|g| g.clone())
            .unwrap_or_default();

        update_dock_telemetry(&dock, &sys_snap, &audio_snap);
        if island_should_be_visible(&cfg_tick.borrow()) {
            update_island_telemetry(&island, &sys_snap, &media_snap, &audio_snap, &weather_snapshot);
        }
        glib::ControlFlow::Continue
    };
    let _ = update_tick();
    glib::timeout_add_local(Duration::from_secs(1), update_tick);
}

fn update_dock_telemetry(dock: &DockHandles, sys_snap: &SystemSnapshot, audio_snap: &AudioSnapshot) {
    dock.clock_label.set_text(&sys_snap.clock_text);
    dock.stats_label
        .set_text(&format!("CPU {}% · RAM {}%", sys_snap.cpu_pct, sys_snap.ram_pct));

    dock.sysmon_kernel_badge
        .set_text(&format!("Kernel {}", sys_snap.kernel_version));
    dock.sysmon_cpu_label
        .set_text(&format!("{}%", sys_snap.cpu_pct));
    dock.sysmon_cpu_bar
        .set_fraction((sys_snap.cpu_pct as f64 / 100.0).clamp(0.0, 1.0));

    dock.sysmon_ram_label.set_text(&format!(
        "{:.1} / {:.1} GiB ({}%)",
        sys_snap.ram_used_gib, sys_snap.ram_total_gib, sys_snap.ram_pct
    ));
    dock.sysmon_ram_bar
        .set_fraction((sys_snap.ram_pct as f64 / 100.0).clamp(0.0, 1.0));

    if let Some(bat) = sys_snap.battery_pct {
        dock.sysmon_bat_label
            .set_text(&format!("{}% · {}", bat, sys_snap.battery_status.label()));
        dock.sysmon_bat_bar
            .set_fraction((bat as f64 / 100.0).clamp(0.0, 1.0));
        dock.sysmon_bat_bar.set_visible(true);
    } else {
        dock.sysmon_bat_label.set_text("AC Power / N/A");
        dock.sysmon_bat_bar.set_visible(false);
    }

    if audio_snap.available {
        dock.cc_mute_icon.set_icon_name(Some(if audio_snap.muted {
            "audio-volume-muted-symbolic"
        } else {
            "audio-volume-high-symbolic"
        }));
        let clamped_pct = audio_snap.volume_pct.min(100);
        if audio_snap.muted {
            dock.cc_vol_label.set_text("Mute");
        } else {
            dock.cc_vol_label.set_text(&format!("{clamped_pct}%"));
        }
        dock.vol_syncing.set(true);
        dock.cc_vol_scale.set_value(clamped_pct as f64);
        dock.vol_syncing.set(false);
    }
}

fn update_island_telemetry(
    island: &IslandHandles,
    sys_snap: &SystemSnapshot,
    media_snap: &MediaSnapshot,
    audio_snap: &AudioSnapshot,
    weather_poll: &Arc<Mutex<Option<WeatherSnapshot>>>,
) {
    island.idle_clock_label.set_text(&sys_snap.clock_text);

    if media_snap.has_session && !media_snap.title.is_empty() {
        island.media_title_label.set_text(&media_snap.title);
        let sub = if media_snap.artist.is_empty() {
            media_snap.player_name.clone()
        } else if media_snap.player_name.is_empty() {
            media_snap.artist.clone()
        } else {
            format!("{} · {}", media_snap.artist, media_snap.player_name)
        };
        island.media_subtitle_label.set_text(&sub);
    } else {
        island.media_title_label.set_text("Nothing Playing");
        island.media_subtitle_label.set_text("No active MPRIS session");
    }

    island.play_icon.set_icon_name(Some(if media_snap.is_playing {
        "media-playback-pause-symbolic"
    } else {
        "media-playback-start-symbolic"
    }));

    if audio_snap.available {
        island.volume_icon.set_icon_name(Some(if audio_snap.muted {
            "audio-volume-muted-symbolic"
        } else {
            "audio-volume-high-symbolic"
        }));
        if audio_snap.muted {
            island.volume_label.set_text("Mute");
        } else {
            island
                .volume_label
                .set_text(&format!("{}%", audio_snap.volume_pct));
        }
    }

    if let Ok(guard) = weather_poll.try_lock() {
        if let Some(ref w) = *guard {
            let icon_name = weather::wmo_symbolic_icon(w.wmo_code, w.is_day);
            island.idle_weather_icon.set_icon_name(Some(icon_name));
            island.idle_weather_label.set_text(&format!("{}°C", w.temp_c));

            island.expanded_weather_icon.set_icon_name(Some(icon_name));
            island
                .expanded_temp_label
                .set_text(&format!("{}°C", w.temp_c));
            island.expanded_city_label.set_text(&w.city);
            island.expanded_cond_label.set_text(&w.condition);
            island.expanded_weather_details.set_text(&format!(
                "Feels {}°C · H {}° / L {}° · Humidity {}% · Wind {} km/h",
                w.feels_like_c, w.high_c, w.low_c, w.humidity_pct, w.wind_kmh
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_dock_window(
    app: &Application,
    cfg: Rc<RefCell<AppConfig>>,
    css_provider: Rc<RefCell<Option<CssProvider>>>,
    entries: &[DesktopEntry],
    all_apps: &[DesktopEntry],
    layer_shell_ok: bool,
    dnd_state_slot: Rc<RefCell<Option<Rc<SyncTargets>>>>,
    island_window_slot: Rc<RefCell<Option<ApplicationWindow>>>,
    weather_poller: Rc<RefCell<WeatherPoller>>,
) -> DockHandles {
    let initial_cfg = cfg.borrow().clone();
    let win = ApplicationWindow::builder()
        .application(app)
        .title("ChalzDock")
        .decorated(false)
        .resizable(false)
        .build();
    win.add_css_class("chalzdock-transparent-win");

    let margin = initial_cfg.dock_bottom_gap.round() as i32;
    if layer_shell_ok {
        win.init_layer_shell();
        win.set_namespace("chalzdock-dock");
        win.set_layer(Layer::Top);
        win.auto_exclusive_zone_enable();
        win.set_keyboard_mode(KeyboardMode::None);
    }

    let capsule = GtkBox::builder()
        .orientation(if initial_cfg.dock_position.is_vertical() {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        })
        .spacing(7)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    capsule.add_css_class("chalzdock-capsule");

    let mut dividers: Vec<Separator> = Vec::new();
    let mut popovers: Vec<Popover> = Vec::new();
    let pop_pos = popover_position_for(initial_cfg.dock_position);

    // 1. Start / App Launcher
    let (start_btn, launcher_pop) =
        build_launcher_item(&win, all_apps, pop_pos, layer_shell_ok);
    capsule.append(&start_btn);
    popovers.push(launcher_pop);

    // 2. App Icons Band
    let base_icon_px = (initial_cfg.dock_height.round() as i32 - 12).clamp(24, 64);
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

    let sep1 = make_divider();
    dividers.push(sep1.clone());
    capsule.append(&sep1);

    // 3. Quick Utility Trio: Control Center, System Monitor, Settings
    let (
        cc_btn,
        cc_pop,
        cc_quick_settings_btn,
        cc_dnd_btn,
        cc_dnd_badge,
        cc_mute_icon,
        cc_vol_scale,
        cc_vol_label,
        vol_syncing,
    ) = build_control_center_item(pop_pos, Rc::clone(&dnd_state_slot));
    popovers.push(cc_pop.clone());

    let (
        sysmon_btn,
        sysmon_pop,
        sysmon_kernel_badge,
        sysmon_cpu_label,
        sysmon_cpu_bar,
        sysmon_ram_label,
        sysmon_ram_bar,
        sysmon_bat_label,
        sysmon_bat_bar,
    ) = build_system_monitor_item(pop_pos);
    popovers.push(sysmon_pop);

    let settings_icon = Image::from_icon_name("emblem-system-symbolic");
    settings_icon.set_pixel_size(16);
    let settings_btn = Button::builder()
        .child(&settings_icon)
        .tooltip_text("ChalzDock Settings")
        .build();
    settings_btn.add_css_class("chalzdock-util-btn");

    capsule.append(&cc_btn);
    capsule.append(&sysmon_btn);
    capsule.append(&settings_btn);

    let sep2 = make_divider();
    dividers.push(sep2.clone());
    capsule.append(&sep2);

    // 4. Glossy Folder Stacks + Trash
    for stack in &initial_cfg.dock_stacks {
        let (stack_btn, stack_pop) = build_stack_item(stack, pop_pos);
        capsule.append(&stack_btn);
        popovers.push(stack_pop);
    }

    let trash_icon = Image::from_icon_name("user-trash-symbolic");
    trash_icon.set_pixel_size(18);
    let trash_btn = Button::builder()
        .child(&trash_icon)
        .tooltip_text("Trash")
        .build();
    trash_btn.add_css_class("chalzdock-trash-btn");
    trash_btn.connect_clicked(|_| open_trash_uri());
    capsule.append(&trash_btn);

    let sep3 = make_divider();
    dividers.push(sep3.clone());
    capsule.append(&sep3);

    // 5. Telemetry & Clock
    let clock_label = Label::new(Some("--:--"));
    clock_label.add_css_class("chalzdock-label");
    let stats_label = Label::new(Some("CPU 0% · RAM 0%"));
    stats_label.add_css_class("chalzdock-muted");

    let info_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(1)
        .valign(Align::Center)
        .build();
    info_box.append(&clock_label);
    info_box.append(&stats_label);
    capsule.append(&info_box);

    // Settings Popover
    let dividers_rc = Rc::new(dividers);
    let popovers_rc = Rc::new(RefCell::new(popovers));
    let (settings_pop, settings_dnd_switch, dnd_syncing) = build_settings_popover(
        &settings_btn,
        &win,
        &capsule,
        Rc::clone(&dividers_rc),
        Rc::clone(&popovers_rc),
        Rc::clone(&cfg),
        Rc::clone(&css_provider),
        Rc::clone(&dnd_state_slot),
        Rc::clone(&island_window_slot),
        Rc::clone(&weather_poller),
        margin,
        layer_shell_ok,
        pop_pos,
    );
    popovers_rc.borrow_mut().push(settings_pop.clone());

    {
        let cc_pop_hide = cc_pop.clone();
        let settings_pop_open = settings_pop.clone();
        cc_quick_settings_btn.connect_clicked(move |_| {
            cc_pop_hide.popdown();
            settings_pop_open.popup();
        });
    }

    apply_dock_layout(
        &win,
        &capsule,
        &dividers_rc,
        &popovers_rc.borrow(),
        initial_cfg.dock_position,
        margin,
        layer_shell_ok,
    );

    // Smooth fisheye magnification
    if !icon_images.is_empty() {
        let images_rc = Rc::new(icon_images);
        let max_scale = initial_cfg.magnification_max_scale;
        let stride = (base_icon_px + 14) as f32;
        let centers: Vec<f32> = (0..images_rc.len())
            .map(|i| (i as f32 + 0.5) * stride)
            .collect();
        let springs = Rc::new(RefCell::new(vec![Spring::dock_fisheye(1.0); images_rc.len()]));

        let motion = EventControllerMotion::new();
        {
            let images_move = Rc::clone(&images_rc);
            let springs_move = Rc::clone(&springs);
            let centers_move = centers;
            let cfg_move = Rc::clone(&cfg);
            motion.connect_motion(move |_, x, y| {
                if !cfg_move.borrow().magnification_enabled {
                    for img in images_move.iter() {
                        img.set_pixel_size(base_icon_px);
                    }
                    return;
                }
                let is_vertical = cfg_move.borrow().dock_position.is_vertical();
                let pos = if is_vertical { y as f32 } else { x as f32 };
                let local_pos = pos - 44.0;
                let targets =
                    dock_item_scales(&centers_move, Some(local_pos), stride * 2.2, max_scale);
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

    DockHandles {
        window: win,
        clock_label,
        stats_label,
        cc_btn,
        cc_dnd_btn,
        cc_dnd_badge,
        cc_mute_icon,
        cc_vol_scale,
        cc_vol_label,
        vol_syncing,
        sysmon_kernel_badge,
        sysmon_cpu_label,
        sysmon_cpu_bar,
        sysmon_ram_label,
        sysmon_ram_bar,
        sysmon_bat_label,
        sysmon_bat_bar,
        settings_dnd_switch,
        dnd_syncing,
        settings_popover: settings_pop,
    }
}

fn make_divider() -> Separator {
    let sep = Separator::new(Orientation::Vertical);
    sep.add_css_class("chalzdock-divider");
    sep
}

fn build_launcher_item(
    dock_win: &ApplicationWindow,
    all_apps: &[DesktopEntry],
    pop_pos: PositionType,
    layer_shell_ok: bool,
) -> (Button, Popover) {
    let icon = Image::from_icon_name("view-app-grid-symbolic");
    icon.set_pixel_size(18);
    let start_btn = Button::builder()
        .child(&icon)
        .tooltip_text("App Launcher")
        .build();
    start_btn.add_css_class("chalzdock-start-btn");

    let root = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();

    let title = Label::new(Some("Applications"));
    title.add_css_class("chalzdock-title");
    title.set_halign(Align::Start);
    root.append(&title);

    let search = Entry::builder()
        .placeholder_text("Search applications...")
        .build();
    search.set_primary_icon_name(Some("system-search-symbolic"));
    search.add_css_class("chalzdock-search");
    root.append(&search);

    let list_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .build();

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .min_content_width(290)
        .min_content_height(240)
        .max_content_height(320)
        .child(&list_box)
        .build();
    root.append(&scroller);

    let status_label = Label::new(None);
    status_label.add_css_class("chalzdock-error");
    status_label.set_halign(Align::Start);
    status_label.set_wrap(true);
    status_label.set_max_width_chars(38);
    status_label.set_visible(false);
    root.append(&status_label);

    let power_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .homogeneous(true)
        .build();

    let pop = make_styled_popover(&root, pop_pos);
    attach_popover_to_button(&start_btn, &pop);

    let apps_rc = Rc::new(all_apps.to_vec());
    let populate_list = {
        let list_box = list_box.clone();
        let pop = pop.clone();
        let apps_rc = Rc::clone(&apps_rc);
        move |query: &str| {
            clear_box_children(&list_box);
            let q = query.trim().to_ascii_lowercase();
            let mut count = 0usize;
            for entry in apps_rc.iter() {
                if !q.is_empty()
                    && !entry.name.to_ascii_lowercase().contains(&q)
                    && !entry.exec.to_ascii_lowercase().contains(&q)
                {
                    continue;
                }
                let row_box = GtkBox::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(10)
                    .build();
                let app_icon =
                    Image::from_icon_name(entry.icon.as_deref().unwrap_or("application-x-executable"));
                app_icon.set_pixel_size(22);
                let name_lbl = Label::new(Some(&entry.name));
                name_lbl.add_css_class("chalzdock-label");
                name_lbl.set_halign(Align::Start);
                name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                row_box.append(&app_icon);
                row_box.append(&name_lbl);

                let row_btn = Button::builder().child(&row_box).build();
                row_btn.add_css_class("chalzdock-list-btn");
                let entry_clone = entry.clone();
                let pop_close = pop.clone();
                row_btn.connect_clicked(move |_| {
                    pop_close.popdown();
                    launch_desktop_entry(&entry_clone);
                });
                list_box.append(&row_btn);
                count += 1;
                if count >= 48 {
                    break;
                }
            }
            if count == 0 {
                let empty = Label::new(Some("No matching applications"));
                empty.add_css_class("chalzdock-muted");
                empty.set_margin_top(18);
                list_box.append(&empty);
            }
        }
    };

    populate_list("");

    {
        let populate = populate_list.clone();
        search.connect_changed(move |entry| {
            populate(&entry.text());
        });
    }

    let make_power_btn =
        |icon_name: &str, label_txt: &str, danger: bool, prog: &'static str, arg: &'static str| {
            let bx = GtkBox::builder()
                .orientation(Orientation::Horizontal)
                .spacing(5)
                .halign(Align::Center)
                .build();
            let ic = Image::from_icon_name(icon_name);
            ic.set_pixel_size(14);
            let lb = Label::new(Some(label_txt));
            bx.append(&ic);
            bx.append(&lb);
            let b = Button::builder().child(&bx).build();
            b.add_css_class(if danger {
                "chalzdock-danger-btn"
            } else {
                "chalzdock-list-btn"
            });
            let pop_ref = pop.clone();
            let status_ref = status_label.clone();
            b.connect_clicked(move |_| {
                run_session_command(prog, arg, &pop_ref, &status_ref);
            });
            b
        };

    power_row.append(&make_power_btn(
        "system-lock-screen-symbolic",
        "Lock",
        false,
        "loginctl",
        "lock-session",
    ));
    power_row.append(&make_power_btn(
        "system-reboot-symbolic",
        "Reboot",
        false,
        "systemctl",
        "reboot",
    ));
    power_row.append(&make_power_btn(
        "system-shutdown-symbolic",
        "Power Off",
        true,
        "systemctl",
        "poweroff",
    ));
    root.append(&power_row);

    if layer_shell_ok {
        let win_close = dock_win.clone();
        pop.connect_closed(move |_| {
            win_close.set_keyboard_mode(KeyboardMode::None);
        });
    }

    {
        let pop_open = pop.clone();
        let search_reset = search;
        let status_reset = status_label;
        let win_open = dock_win.clone();
        start_btn.connect_clicked(move |_| {
            if layer_shell_ok {
                win_open.set_keyboard_mode(KeyboardMode::OnDemand);
            }
            status_reset.set_visible(false);
            search_reset.set_text("");
            pop_open.popup();
            search_reset.grab_focus();
        });
    }

    (start_btn, pop)
}

#[allow(clippy::type_complexity)]
fn build_control_center_item(
    pop_pos: PositionType,
    dnd_state_slot: Rc<RefCell<Option<Rc<SyncTargets>>>>,
) -> (
    Button,
    Popover,
    Button,
    Button,
    Label,
    Image,
    Scale,
    Label,
    Rc<Cell<bool>>,
) {
    let icon = Image::from_icon_name("preferences-other-symbolic");
    icon.set_pixel_size(16);
    let btn = Button::builder()
        .child(&icon)
        .tooltip_text("Control Center")
        .build();
    btn.add_css_class("chalzdock-util-btn");

    let root = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .width_request(260)
        .build();

    let title = Label::new(Some("Control Center"));
    title.add_css_class("chalzdock-title");
    title.set_halign(Align::Start);
    root.append(&title);

    // Focus / DND Toggle Pill
    let dnd_inner = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .build();
    let dnd_icon = Image::from_icon_name("weather-clear-night-symbolic");
    dnd_icon.set_pixel_size(15);
    let dnd_title = Label::new(Some("Focus / Do Not Disturb"));
    dnd_title.set_hexpand(true);
    dnd_title.set_halign(Align::Start);
    let dnd_badge = Label::new(Some("Off"));
    dnd_badge.add_css_class("chalzdock-badge");
    dnd_inner.append(&dnd_icon);
    dnd_inner.append(&dnd_title);
    dnd_inner.append(&dnd_badge);

    let dnd_btn = Button::builder().child(&dnd_inner).build();
    dnd_btn.add_css_class("chalzdock-dnd-toggle");
    dnd_btn.connect_clicked(move |_| {
        if let Some(ref sync) = *dnd_state_slot.borrow() {
            sync.toggle_dnd();
        }
    });
    root.append(&dnd_btn);

    // Volume row
    let vol_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();
    let mute_icon = Image::from_icon_name("audio-volume-high-symbolic");
    mute_icon.set_pixel_size(15);
    let mute_btn = Button::builder()
        .child(&mute_icon)
        .tooltip_text("Toggle mute")
        .build();
    mute_btn.add_css_class("chalzdock-pill-btn");
    mute_btn.connect_clicked(|_| audio::toggle_mute());

    let vol_scale = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
    vol_scale.set_draw_value(false);
    vol_scale.set_hexpand(true);
    vol_scale.add_css_class("chalzdock-slider");

    let vol_label = Label::new(Some("--%"));
    vol_label.add_css_class("chalzdock-muted");
    vol_label.set_width_chars(4);

    let vol_syncing = Rc::new(Cell::new(false));
    {
        let syncing = Rc::clone(&vol_syncing);
        let lbl = vol_label.clone();
        vol_scale.connect_value_changed(move |scale| {
            if syncing.get() {
                return;
            }
            let pct = scale.value().round().clamp(0.0, 100.0) as u8;
            lbl.set_text(&format!("{pct}%"));
            audio::set_volume_pct(pct);
        });
    }

    vol_row.append(&mute_btn);
    vol_row.append(&vol_scale);
    vol_row.append(&vol_label);
    root.append(&vol_row);

    let cc_status_label = Label::new(None);
    cc_status_label.add_css_class("chalzdock-error");
    cc_status_label.set_halign(Align::Start);
    cc_status_label.set_wrap(true);
    cc_status_label.set_max_width_chars(34);
    cc_status_label.set_visible(false);
    root.append(&cc_status_label);

    // Quick Settings & Lock row
    let quick_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .homogeneous(true)
        .build();

    let quick_settings_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .halign(Align::Center)
        .build();
    let qs_icon = Image::from_icon_name("emblem-system-symbolic");
    qs_icon.set_pixel_size(14);
    quick_settings_box.append(&qs_icon);
    quick_settings_box.append(&Label::new(Some("Settings")));
    let quick_settings_btn = Button::builder().child(&quick_settings_box).build();
    quick_settings_btn.add_css_class("chalzdock-list-btn");

    let quick_lock_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .halign(Align::Center)
        .build();
    let ql_icon = Image::from_icon_name("system-lock-screen-symbolic");
    ql_icon.set_pixel_size(14);
    quick_lock_box.append(&ql_icon);
    quick_lock_box.append(&Label::new(Some("Lock")));
    let quick_lock_btn = Button::builder().child(&quick_lock_box).build();
    quick_lock_btn.add_css_class("chalzdock-list-btn");

    quick_row.append(&quick_settings_btn);
    quick_row.append(&quick_lock_btn);
    root.append(&quick_row);

    let pop = make_styled_popover(&root, pop_pos);
    attach_popover_to_button(&btn, &pop);

    let pop_lock = pop.clone();
    let status_lock = cc_status_label.clone();
    quick_lock_btn.connect_clicked(move |_| {
        run_session_command("loginctl", "lock-session", &pop_lock, &status_lock);
    });

    let pop_open = pop.clone();
    let status_reset = cc_status_label;
    btn.connect_clicked(move |_| {
        status_reset.set_visible(false);
        pop_open.popup();
    });

    (
        btn,
        pop,
        quick_settings_btn,
        dnd_btn,
        dnd_badge,
        mute_icon,
        vol_scale,
        vol_label,
        vol_syncing,
    )
}

#[allow(clippy::type_complexity)]
fn build_system_monitor_item(
    pop_pos: PositionType,
) -> (
    Button,
    Popover,
    Label,
    Label,
    ProgressBar,
    Label,
    ProgressBar,
    Label,
    ProgressBar,
) {
    let icon = Image::from_icon_name("utilities-system-monitor-symbolic");
    icon.set_pixel_size(16);
    let btn = Button::builder()
        .child(&icon)
        .tooltip_text("System Monitor")
        .build();
    btn.add_css_class("chalzdock-util-btn");

    let root = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .width_request(260)
        .build();

    let header = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .build();
    let title = Label::new(Some("System Monitor"));
    title.add_css_class("chalzdock-title");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    let kernel_badge = Label::new(Some("Kernel Linux"));
    kernel_badge.add_css_class("chalzdock-badge");
    kernel_badge.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    kernel_badge.set_max_width_chars(18);
    header.append(&title);
    header.append(&kernel_badge);
    root.append(&header);

    let make_meter = |name: &str, init_val: &str| -> (GtkBox, Label, ProgressBar) {
        let bx = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(4)
            .build();
        let row = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(6)
            .build();
        let lhs = Label::new(Some(name));
        lhs.add_css_class("chalzdock-label");
        lhs.set_hexpand(true);
        lhs.set_halign(Align::Start);
        let rhs = Label::new(Some(init_val));
        rhs.add_css_class("chalzdock-muted");
        row.append(&lhs);
        row.append(&rhs);
        let bar = ProgressBar::new();
        bar.add_css_class("chalzdock-meter");
        bx.append(&row);
        bx.append(&bar);
        (bx, rhs, bar)
    };

    let (cpu_box, cpu_label, cpu_bar) = make_meter("CPU", "0%");
    let (ram_box, ram_label, ram_bar) = make_meter("Memory", "0.0 / 0.0 GiB (0%)");
    let (bat_box, bat_label, bat_bar) = make_meter("Battery", "AC Power / N/A");

    root.append(&cpu_box);
    root.append(&ram_box);
    root.append(&bat_box);

    let pop = make_styled_popover(&root, pop_pos);
    attach_popover_to_button(&btn, &pop);

    let pop_open = pop.clone();
    btn.connect_clicked(move |_| {
        pop_open.popup();
    });

    (
        btn,
        pop,
        kernel_badge,
        cpu_label,
        cpu_bar,
        ram_label,
        ram_bar,
        bat_label,
        bat_bar,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_settings_popover(
    settings_btn: &Button,
    dock_win: &ApplicationWindow,
    capsule: &GtkBox,
    dividers: Rc<Vec<Separator>>,
    popovers: Rc<RefCell<Vec<Popover>>>,
    cfg: Rc<RefCell<AppConfig>>,
    css_provider: Rc<RefCell<Option<CssProvider>>>,
    dnd_state_slot: Rc<RefCell<Option<Rc<SyncTargets>>>>,
    island_window_slot: Rc<RefCell<Option<ApplicationWindow>>>,
    weather_poller: Rc<RefCell<WeatherPoller>>,
    margin: i32,
    layer_shell_ok: bool,
    pop_pos: PositionType,
) -> (Popover, Switch, Rc<Cell<bool>>) {
    let root = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .width_request(280)
        .build();

    let title = Label::new(Some("ChalzDock Settings"));
    title.add_css_class("chalzdock-title");
    title.set_halign(Align::Start);
    root.append(&title);

    // Position segmented control
    let pos_lbl = Label::new(Some("Dock Position"));
    pos_lbl.add_css_class("chalzdock-muted");
    pos_lbl.set_halign(Align::Start);
    root.append(&pos_lbl);

    let pos_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .homogeneous(true)
        .build();
    let pos_buttons: Rc<RefCell<Vec<(DockPosition, Button)>>> = Rc::new(RefCell::new(Vec::new()));
    let initial_pos = cfg.borrow().dock_position;
    for pos in DockPosition::ALL {
        let b = Button::with_label(pos.label());
        b.add_css_class("chalzdock-seg-btn");
        set_active_class(&b, pos == initial_pos);
        pos_row.append(&b);
        pos_buttons.borrow_mut().push((pos, b));
    }
    root.append(&pos_row);

    // Theme segmented control
    let theme_lbl = Label::new(Some("Theme"));
    theme_lbl.add_css_class("chalzdock-muted");
    theme_lbl.set_halign(Align::Start);
    root.append(&theme_lbl);

    let theme_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .homogeneous(true)
        .build();
    let theme_buttons: Rc<RefCell<Vec<(ThemePreset, Button)>>> =
        Rc::new(RefCell::new(Vec::new()));
    let initial_theme = cfg.borrow().theme;
    for theme in ThemePreset::ALL {
        let b = Button::with_label(theme.label());
        b.add_css_class("chalzdock-seg-btn");
        set_active_class(&b, theme == initial_theme);
        theme_row.append(&b);
        theme_buttons.borrow_mut().push((theme, b));
    }
    for (theme, b) in theme_buttons.borrow().iter() {
        let theme = *theme;
        let theme_buttons_ref = Rc::clone(&theme_buttons);
        let cfg_ref = Rc::clone(&cfg);
        let css_ref = Rc::clone(&css_provider);
        b.connect_clicked(move |_| {
            let css_str = {
                let mut guard = cfg_ref.borrow_mut();
                guard.theme = theme;
                let _ = guard.save();
                css::build_css(&guard)
            };
            if let Some(ref provider) = *css_ref.borrow() {
                provider.load_from_string(&css_str);
            }
            for (t, btn) in theme_buttons_ref.borrow().iter() {
                set_active_class(btn, *t == theme);
            }
        });
    }
    root.append(&theme_row);

    // Switch rows
    let make_switch_row = |label: &str, active: bool| -> (GtkBox, Switch) {
        let row = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .valign(Align::Center)
            .build();
        let lbl = Label::new(Some(label));
        lbl.add_css_class("chalzdock-label");
        lbl.set_hexpand(true);
        lbl.set_halign(Align::Start);
        let sw = Switch::builder().active(active).build();
        row.append(&lbl);
        row.append(&sw);
        (row, sw)
    };

    let (mag_row, mag_switch) = make_switch_row("Magnification", cfg.borrow().magnification_enabled);
    {
        let cfg_ref = Rc::clone(&cfg);
        mag_switch.connect_active_notify(move |sw| {
            let mut guard = cfg_ref.borrow_mut();
            guard.magnification_enabled = sw.is_active();
            let _ = guard.save();
        });
    }
    root.append(&mag_row);

    let (island_row, island_switch) =
        make_switch_row("Dynamic Island", cfg.borrow().dynamic_island_enabled);
    let sync_island_switch_sensitivity = |sw: &Switch, pos: DockPosition| {
        let top_dock = pos.is_top();
        sw.set_sensitive(!top_dock);
        sw.set_tooltip_text(if top_dock {
            Some("Hidden while Dock is positioned at Top")
        } else {
            None
        });
    };
    sync_island_switch_sensitivity(&island_switch, initial_pos);

    {
        let cfg_ref = Rc::clone(&cfg);
        let island_slot = Rc::clone(&island_window_slot);
        let poller_ref = Rc::clone(&weather_poller);
        island_switch.connect_active_notify(move |sw| {
            let enabled = sw.is_active();
            let show_island = {
                let mut guard = cfg_ref.borrow_mut();
                guard.dynamic_island_enabled = enabled;
                let _ = guard.save();
                island_should_be_visible(&guard)
            };
            poller_ref.borrow_mut().sync(show_island);
            if let Some(ref win) = *island_slot.borrow() {
                if show_island {
                    win.present();
                } else {
                    win.set_visible(false);
                }
            }
        });
    }
    root.append(&island_row);

    // Wire Position buttons now that `island_switch` and `weather_poller` exist
    for (pos, b) in pos_buttons.borrow().iter() {
        let pos = *pos;
        let pos_buttons_ref = Rc::clone(&pos_buttons);
        let cfg_ref = Rc::clone(&cfg);
        let win_ref = dock_win.clone();
        let cap_ref = capsule.clone();
        let div_ref = Rc::clone(&dividers);
        let pop_ref = Rc::clone(&popovers);
        let island_slot = Rc::clone(&island_window_slot);
        let poller_ref = Rc::clone(&weather_poller);
        let isl_sw = island_switch.clone();
        b.connect_clicked(move |_| {
            let show_island = {
                let mut guard = cfg_ref.borrow_mut();
                guard.dock_position = pos;
                let _ = guard.save();
                island_should_be_visible(&guard)
            };
            for (p, btn) in pos_buttons_ref.borrow().iter() {
                set_active_class(btn, *p == pos);
            }
            sync_island_switch_sensitivity(&isl_sw, pos);
            poller_ref.borrow_mut().sync(show_island);
            if let Some(ref win) = *island_slot.borrow() {
                if show_island {
                    win.present();
                } else {
                    win.set_visible(false);
                }
            }
            apply_dock_layout(
                &win_ref,
                &cap_ref,
                &div_ref,
                &pop_ref.borrow(),
                pos,
                margin,
                layer_shell_ok,
            );
        });
    }

    let (dnd_row, dnd_switch) = make_switch_row("Focus / Do Not Disturb", cfg.borrow().dnd_enabled);
    let dnd_syncing = Rc::new(Cell::new(false));
    {
        let syncing = Rc::clone(&dnd_syncing);
        let slot = Rc::clone(&dnd_state_slot);
        dnd_switch.connect_active_notify(move |sw| {
            if syncing.get() {
                return;
            }
            if let Some(ref sync) = *slot.borrow() {
                sync.set_dnd(sw.is_active());
            }
        });
    }
    root.append(&dnd_row);

    let pop = make_styled_popover(&root, pop_pos);
    attach_popover_to_button(settings_btn, &pop);

    let pop_open = pop.clone();
    settings_btn.connect_clicked(move |_| {
        pop_open.popup();
    });

    (pop, dnd_switch, dnd_syncing)
}

fn build_stack_item(stack: &DockStackConfig, pop_pos: PositionType) -> (Button, Popover) {
    let (icon_name, css_class) = stack_visual_style(stack);
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(18);
    let btn = Button::builder()
        .child(&icon)
        .tooltip_text(&stack.name)
        .build();
    btn.add_css_class(css_class);

    let root = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .width_request(270)
        .build();

    let title = Label::new(Some(&stack.name));
    title.add_css_class("chalzdock-title");
    title.set_halign(Align::Start);
    root.append(&title);

    let list_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .build();
    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .min_content_width(250)
        .max_content_height(300)
        .child(&list_box)
        .build();
    root.append(&scroller);

    let open_folder_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .halign(Align::Center)
        .build();
    let of_icon = Image::from_icon_name("folder-symbolic");
    of_icon.set_pixel_size(14);
    open_folder_box.append(&of_icon);
    open_folder_box.append(&Label::new(Some("Open Folder")));
    let open_folder_btn = Button::builder().child(&open_folder_box).build();
    open_folder_btn.add_css_class("chalzdock-list-btn");
    root.append(&open_folder_btn);

    let pop = make_styled_popover(&root, pop_pos);
    attach_popover_to_button(&btn, &pop);

    let folder_path = PathBuf::from(&stack.path);
    {
        let pop_close = pop.clone();
        let path_clone = folder_path.clone();
        open_folder_btn.connect_clicked(move |_| {
            pop_close.popdown();
            open_path_uri(&path_clone);
        });
    }

    {
        let pop_open = pop.clone();
        let list_ref = list_box;
        let path_clone = folder_path;
        btn.connect_clicked(move |_| {
            clear_box_children(&list_ref);
            let items = list_recent_stack_entries(&path_clone, MAX_STACK_PREVIEW_ITEMS);
            if items.is_empty() {
                let empty = Label::new(Some("Folder is empty or unavailable"));
                empty.add_css_class("chalzdock-muted");
                empty.set_margin_top(12);
                empty.set_margin_bottom(12);
                list_ref.append(&empty);
            } else {
                for (name, item_path, is_dir) in items {
                    let row_box = GtkBox::builder()
                        .orientation(Orientation::Horizontal)
                        .spacing(8)
                        .build();
                    let ic = Image::from_icon_name(if is_dir {
                        "folder-symbolic"
                    } else {
                        "text-x-generic-symbolic"
                    });
                    ic.set_pixel_size(15);
                    let lbl = Label::new(Some(&name));
                    lbl.add_css_class("chalzdock-label");
                    lbl.set_halign(Align::Start);
                    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    row_box.append(&ic);
                    row_box.append(&lbl);

                    let item_btn = Button::builder().child(&row_box).build();
                    item_btn.add_css_class("chalzdock-list-btn");
                    let pop_close = pop_open.clone();
                    item_btn.connect_clicked(move |_| {
                        pop_close.popdown();
                        open_path_uri(&item_path);
                    });
                    list_ref.append(&item_btn);
                }
            }
            pop_open.popup();
        });
    }

    (btn, pop)
}

fn build_island_window<F>(
    app: &Application,
    cfg: &AppConfig,
    layer_shell_ok: bool,
    dnd_state_slot: Rc<RefCell<Option<Rc<SyncTargets>>>>,
    on_open_settings: F,
) -> IslandHandles
where
    F: Fn() + 'static,
{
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

    let root_stack = Stack::builder()
        .transition_type(StackTransitionType::Crossfade)
        .transition_duration(180)
        .hhomogeneous(false)
        .vhomogeneous(false)
        .halign(Align::Center)
        .valign(Align::Start)
        .build();

    // 1. Glanceable Idle Pill
    let idle_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let idle_dnd_icon = Image::from_icon_name("weather-clear-night-symbolic");
    idle_dnd_icon.set_pixel_size(13);
    idle_dnd_icon.add_css_class("chalzdock-dnd-icon");
    idle_dnd_icon.set_visible(cfg.dnd_enabled);

    let idle_clock_label = Label::new(Some("--:--"));
    idle_clock_label.add_css_class("chalzdock-label");

    let idle_sep = Separator::new(Orientation::Vertical);
    idle_sep.add_css_class("chalzdock-island-sep");

    let idle_weather_icon = Image::from_icon_name("weather-few-clouds-symbolic");
    idle_weather_icon.set_pixel_size(14);
    let idle_weather_label = Label::new(Some("--°C"));
    idle_weather_label.add_css_class("chalzdock-muted");

    idle_row.append(&idle_dnd_icon);
    idle_row.append(&idle_clock_label);
    idle_row.append(&idle_sep);
    idle_row.append(&idle_weather_icon);
    idle_row.append(&idle_weather_label);

    let idle_btn = Button::builder()
        .child(&idle_row)
        .tooltip_text("Expand Dynamic Island")
        .build();
    idle_btn.add_css_class("chalzdock-island-idle");

    // 2. Expanded Dynamic Island
    let expanded_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .build();
    expanded_box.add_css_class("chalzdock-island-expanded");

    let header_bar = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .valign(Align::Center)
        .build();

    let tab_media = Button::with_label("Media");
    tab_media.add_css_class("chalzdock-tab-btn");
    tab_media.add_css_class("active");
    let tab_weather = Button::with_label("Weather");
    tab_weather.add_css_class("chalzdock-tab-btn");
    let tab_focus = Button::with_label("Focus");
    tab_focus.add_css_class("chalzdock-tab-btn");

    let header_spacer = GtkBox::new(Orientation::Horizontal, 0);
    header_spacer.set_hexpand(true);

    let gear_icon = Image::from_icon_name("emblem-system-symbolic");
    gear_icon.set_pixel_size(13);
    let gear_btn = Button::builder()
        .child(&gear_icon)
        .tooltip_text("ChalzDock Settings")
        .build();
    gear_btn.add_css_class("chalzdock-close-btn");
    gear_btn.connect_clicked(move |_| on_open_settings());

    let close_icon = Image::from_icon_name("window-close-symbolic");
    close_icon.set_pixel_size(13);
    let close_btn = Button::builder()
        .child(&close_icon)
        .tooltip_text("Collapse Dynamic Island")
        .build();
    close_btn.add_css_class("chalzdock-close-btn");

    header_bar.append(&tab_media);
    header_bar.append(&tab_weather);
    header_bar.append(&tab_focus);
    header_bar.append(&header_spacer);
    header_bar.append(&gear_btn);
    header_bar.append(&close_btn);
    expanded_box.append(&header_bar);

    let page_stack = Stack::builder()
        .transition_type(StackTransitionType::Crossfade)
        .transition_duration(150)
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();

    // Page: Media
    let media_page = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    let media_title_label = Label::new(Some("Nothing Playing"));
    media_title_label.add_css_class("chalzdock-title");
    media_title_label.set_halign(Align::Start);
    media_title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    media_title_label.set_max_width_chars(38);

    let media_subtitle_label = Label::new(Some("No active MPRIS session"));
    media_subtitle_label.add_css_class("chalzdock-muted");
    media_subtitle_label.set_halign(Align::Start);
    media_subtitle_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    media_subtitle_label.set_max_width_chars(42);

    let media_controls = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let prev_icon = Image::from_icon_name("media-skip-backward-symbolic");
    prev_icon.set_pixel_size(14);
    let prev_btn = Button::builder()
        .child(&prev_icon)
        .tooltip_text("Previous track")
        .build();
    prev_btn.add_css_class("chalzdock-pill-btn");
    prev_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::Previous));

    let play_icon = Image::from_icon_name("media-playback-start-symbolic");
    play_icon.set_pixel_size(15);
    let play_btn = Button::builder()
        .child(&play_icon)
        .tooltip_text("Play / Pause")
        .build();
    play_btn.add_css_class("chalzdock-play-btn");
    play_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::TogglePlayPause));

    let next_icon = Image::from_icon_name("media-skip-forward-symbolic");
    next_icon.set_pixel_size(14);
    let next_btn = Button::builder()
        .child(&next_icon)
        .tooltip_text("Next track")
        .build();
    next_btn.add_css_class("chalzdock-pill-btn");
    next_btn.connect_clicked(|_| media::send_mpris_command(MediaCommand::Next));

    let media_spacer = GtkBox::new(Orientation::Horizontal, 0);
    media_spacer.set_hexpand(true);

    let volume_icon = Image::from_icon_name("audio-volume-high-symbolic");
    volume_icon.set_pixel_size(13);
    let volume_label = Label::new(Some("--%"));
    let vol_inner = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(5)
        .valign(Align::Center)
        .build();
    vol_inner.append(&volume_icon);
    vol_inner.append(&volume_label);
    let volume_btn = Button::builder()
        .child(&vol_inner)
        .tooltip_text("Toggle mute")
        .build();
    volume_btn.add_css_class("chalzdock-pill-btn");
    volume_btn.connect_clicked(|_| audio::toggle_mute());

    media_controls.append(&prev_btn);
    media_controls.append(&play_btn);
    media_controls.append(&next_btn);
    media_controls.append(&media_spacer);
    media_controls.append(&volume_btn);

    media_page.append(&media_title_label);
    media_page.append(&media_subtitle_label);
    media_page.append(&media_controls);
    page_stack.add_named(&media_page, Some("media"));

    // Page: Weather
    let weather_page = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .build();
    let weather_hero = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .valign(Align::Center)
        .build();
    let expanded_weather_icon = Image::from_icon_name("weather-few-clouds-symbolic");
    expanded_weather_icon.set_pixel_size(32);
    let expanded_temp_label = Label::new(Some("--°C"));
    expanded_temp_label.add_css_class("chalzdock-temp-hero");

    let weather_meta = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(2)
        .valign(Align::Center)
        .build();
    let expanded_city_label = Label::new(Some("Locating..."));
    expanded_city_label.add_css_class("chalzdock-title");
    expanded_city_label.set_halign(Align::Start);
    let expanded_cond_label = Label::new(Some("Fetching Open-Meteo"));
    expanded_cond_label.add_css_class("chalzdock-muted");
    expanded_cond_label.set_halign(Align::Start);
    weather_meta.append(&expanded_city_label);
    weather_meta.append(&expanded_cond_label);

    weather_hero.append(&expanded_weather_icon);
    weather_hero.append(&expanded_temp_label);
    weather_hero.append(&weather_meta);

    let expanded_weather_details = Label::new(Some("Waiting for live weather telemetry..."));
    expanded_weather_details.add_css_class("chalzdock-muted");
    expanded_weather_details.set_halign(Align::Start);

    weather_page.append(&weather_hero);
    weather_page.append(&expanded_weather_details);
    page_stack.add_named(&weather_page, Some("weather"));

    // Page: Focus
    let focus_page = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    let focus_title = Label::new(Some("Focus / Do Not Disturb"));
    focus_title.add_css_class("chalzdock-title");
    focus_title.set_halign(Align::Start);
    let focus_desc = Label::new(Some("Silence distractions across your workspace."));
    focus_desc.add_css_class("chalzdock-muted");
    focus_desc.set_halign(Align::Start);

    let focus_btn_inner = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .halign(Align::Center)
        .build();
    let focus_icon = Image::from_icon_name("weather-clear-night-symbolic");
    focus_icon.set_pixel_size(15);
    let focus_toggle_label = Label::new(Some("Focus Mode: Off"));
    focus_btn_inner.append(&focus_icon);
    focus_btn_inner.append(&focus_toggle_label);
    let focus_toggle_btn = Button::builder().child(&focus_btn_inner).build();
    focus_toggle_btn.add_css_class("chalzdock-dnd-toggle");
    focus_toggle_btn.connect_clicked(move |_| {
        if let Some(ref sync) = *dnd_state_slot.borrow() {
            sync.toggle_dnd();
        }
    });

    focus_page.append(&focus_title);
    focus_page.append(&focus_desc);
    focus_page.append(&focus_toggle_btn);
    page_stack.add_named(&focus_page, Some("focus"));

    expanded_box.append(&page_stack);

    // Wire tab switching
    let wire_tab = |btn: &Button, target: &'static str| {
        let pstack = page_stack.clone();
        let tm = tab_media.clone();
        let tw = tab_weather.clone();
        let tf = tab_focus.clone();
        btn.connect_clicked(move |_| {
            pstack.set_visible_child_name(target);
            set_active_class(&tm, target == "media");
            set_active_class(&tw, target == "weather");
            set_active_class(&tf, target == "focus");
        });
    };
    wire_tab(&tab_media, "media");
    wire_tab(&tab_weather, "weather");
    wire_tab(&tab_focus, "focus");

    root_stack.add_named(&idle_btn, Some("idle"));
    root_stack.add_named(&expanded_box, Some("expanded"));
    root_stack.set_visible_child_name("idle");

    {
        let rstack = root_stack.clone();
        let win_resize = win.clone();
        idle_btn.connect_clicked(move |_| {
            rstack.set_visible_child_name("expanded");
            win_resize.queue_resize();
        });
    }
    {
        let rstack = root_stack.clone();
        let win_resize = win.clone();
        close_btn.connect_clicked(move |_| {
            rstack.set_visible_child_name("idle");
            win_resize.queue_resize();
        });
    }

    win.set_child(Some(&root_stack));

    IslandHandles {
        window: win,
        idle_clock_label,
        idle_weather_icon,
        idle_weather_label,
        idle_dnd_icon,
        media_title_label,
        media_subtitle_label,
        play_icon,
        volume_icon,
        volume_label,
        expanded_weather_icon,
        expanded_temp_label,
        expanded_city_label,
        expanded_cond_label,
        expanded_weather_details,
        focus_toggle_btn,
        focus_toggle_label,
    }
}
