# ChalzDockLinux

Wayland-native **Liquid Glass Dock** and **Dynamic Island** companion for Linux in pure Rust, sharing the config schema, spring physics, and smoked-obsidian platinum aesthetic of [ChalzDock](https://github.com/chals1029/ChalzDock).

## Supported Environments

- **Wayland compositors with `zwlr_layer_shell_v1`:** Hyprland, Sway, River, Wayfire, Labwc, and Niri.
- **KDE Plasma (Wayland) / X11 / GNOME:** Gracefully falls back to standard undecorated floating windows when `gtk4_layer_shell::is_supported()` is `false`.

## Architecture

- `src/config.rs` — Cross-platform ChalzDock JSON config schema (`DockPosition`, `dock_height`, `dnd_enabled`, `dynamic_island_enabled`, `weather_location`, `dock_stacks`) stored at `$XDG_CONFIG_HOME/chalzdock/config.json` (fallback `~/.config/chalzdock/config.json`).
- `src/desktop.rs` — XDG `.desktop` entry parser (`Name`, `Exec` field-code stripping `%u`/`%U`/`%f`/`%F`, `Icon`, `NoDisplay`/`Hidden`, `Terminal`, `Categories`) scanning system and user application directories.
- `src/physics.rs` — Critically damped / lightly underdamped `Spring` physics and cosine-falloff dock magnification math.
- `src/sys/` — Cross-platform testable parsers with Linux runtime adapters:
  - `media.rs` — MPRIS (`playerctl` / D-Bus) metadata & playback status parser.
  - `audio.rs` — PipeWire (`wpctl`) & PulseAudio (`pactl`) volume/mute parser.
  - `weather.rs` — Keyless Open-Meteo JSON & geocoding parser.
  - `system.rs` — `/proc/stat` CPU %, `/proc/meminfo` RAM %, and `/sys/class/power_supply` battery parsers.
- `src/ui/mod.rs` — Native GTK4 + `gtk4-layer-shell` Dock and Dynamic Island capsule (`#[cfg(target_os = "linux")]`).

## System Dependencies

### Ubuntu / Debian (24.04+)

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-4-dev libwayland-dev wayland-protocols
```

If your distro release does not package `libgtk4-layer-shell-dev` (e.g. Ubuntu 24.04 Noble), install `gtk4-layer-shell` from source:

```bash
sudo apt-get install -y meson ninja-build gobject-introspection libgirepository1.0-dev
git clone --branch v1.0.4 --depth 1 https://github.com/wmww/gtk4-layer-shell.git
cd gtk4-layer-shell && meson setup build -Dvapi=false -Dintrospection=false && ninja -C build && sudo ninja -C build install && sudo ldconfig
```

### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf gtk4 gtk4-layer-shell playerctl wireplumber
```

### Fedora

```bash
sudo dnf install gcc pkgconf-pkg-config gtk4-devel gtk4-layer-shell-devel playerctl wireplumber
```

## Build & Test

```bash
# Run cross-platform core unit tests (works on Linux, Windows, and macOS)
cargo test

# Lint all targets
cargo clippy --all-targets

# Build and run on Linux Wayland
cargo build --release
./target/release/chalzdock
```

## Release Sync with ChalzDock

This repository automatically builds and publishes `chalzdock-linux-x86_64.tar.gz` + `SHA256SUMS.txt` on `v*` tag pushes, manual `workflow_dispatch`, and `repository_dispatch` (`windows-release`) events triggered when [chals1029/ChalzDock](https://github.com/chals1029/ChalzDock) publishes a new Windows release.

## License

GNU General Public License v3.0 — see [LICENSE](LICENSE).
