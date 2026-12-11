# ChalzDockLinux Privacy Policy

ChalzDockLinux is a local-first Linux desktop utility distributed under the GNU General Public License v3.0.

- **No telemetry or analytics:** ChalzDockLinux does not collect, track, sell, or send usage analytics, crash reports, or telemetry to the developer.
- **Local desktop data only:** Preferences (`$XDG_CONFIG_HOME/chalzdock/config.json` or `~/.config/chalzdock/config.json`), discovered `.desktop` launchers, local MPRIS media metadata, PipeWire/PulseAudio volume state, and `/proc`/`/sys` hardware telemetry remain strictly local to your Linux machine.
- **Network requests (Weather feature, active by default when Dynamic Island is enabled):**
  - When Dynamic Island weather is active, ChalzDockLinux queries public forecast data from Open-Meteo (`api.open-meteo.com`).
  - When no custom `weather_location` is configured in `config.json`, startup resolves approximate city coordinates via IP geolocation (`ipwho.is`) before querying Open-Meteo. Setting a custom `weather_location` skips IP geolocation.

For questions or privacy concerns, open an issue at https://github.com/chals1029/ChalzDockLinux/issues.
