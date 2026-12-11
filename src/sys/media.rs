#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    #[default]
    Stopped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaSnapshot {
    pub has_session: bool,
    pub player_name: String,
    pub status: PlaybackStatus,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            has_session: false,
            player_name: String::new(),
            status: PlaybackStatus::Stopped,
            is_playing: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            art_url: None,
            position_secs: 0.0,
            duration_secs: 0.0,
        }
    }
}

impl MediaSnapshot {
    pub fn progress_ratio(&self) -> f64 {
        if self.duration_secs <= 0.0 {
            return 0.0;
        }
        (self.position_secs / self.duration_secs).clamp(0.0, 1.0)
    }

    pub fn display_label(&self) -> String {
        if !self.has_session || self.title.is_empty() {
            return "Nothing Playing".to_string();
        }
        if self.artist.is_empty() {
            self.title.clone()
        } else {
            format!("{} — {}", self.title, self.artist)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
}

/// Parses a tab-delimited `playerctl metadata --format` line:
/// `{{playerName}}\t{{status}}\t{{title}}\t{{artist}}\t{{album}}\t{{mpris:artUrl}}\t{{position}}\t{{mpris:length}}`
/// Note: MPRIS reports `position` and `mpris:length` in microseconds.
pub fn parse_playerctl_line(raw: &str) -> Option<MediaSnapshot> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('\t').collect();
    if parts.len() < 4 {
        return None;
    }

    let player_name = parts.first().copied().unwrap_or("").trim().to_string();
    let status = match parts
        .get(1)
        .copied()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "playing" => PlaybackStatus::Playing,
        "paused" => PlaybackStatus::Paused,
        _ => PlaybackStatus::Stopped,
    };
    let title = parts.get(2).copied().unwrap_or("").trim().to_string();
    let artist = parts.get(3).copied().unwrap_or("").trim().to_string();
    let album = parts.get(4).copied().unwrap_or("").trim().to_string();
    let art_url = parts
        .get(5)
        .copied()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let position_secs = parts
        .get(6)
        .copied()
        .and_then(parse_mpris_microseconds)
        .unwrap_or(0.0);
    let duration_secs = parts
        .get(7)
        .copied()
        .and_then(parse_mpris_microseconds)
        .unwrap_or(0.0);

    if status == PlaybackStatus::Stopped && title.is_empty() {
        return None;
    }

    Some(MediaSnapshot {
        has_session: true,
        player_name,
        status,
        is_playing: status == PlaybackStatus::Playing,
        title,
        artist,
        album,
        art_url,
        position_secs,
        duration_secs,
    })
}

/// Parses `playerctl metadata` key-value output (fallback format when lines come from D-Bus / playerctl dump).
pub fn parse_mpris_metadata_block(raw: &str, status_str: &str, position_secs: f64) -> Option<MediaSnapshot> {
    let mut player_name = String::new();
    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();
    let mut art_url: Option<String> = None;
    let mut duration_secs = 0.0;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut tokens = trimmed.splitn(3, char::is_whitespace);
        let Some(player) = tokens.next() else {
            continue;
        };
        let Some(key) = tokens.next() else {
            continue;
        };
        let val = tokens.next().unwrap_or("").trim();
        if player_name.is_empty() && !player.is_empty() {
            player_name = player.to_string();
        }
        match key {
            "xesam:title" => title = val.to_string(),
            "xesam:artist" => artist = val.to_string(),
            "xesam:album" => album = val.to_string(),
            "mpris:artUrl" if !val.is_empty() => art_url = Some(val.to_string()),
            "mpris:length" => {
                if let Some(secs) = parse_mpris_microseconds(val) {
                    duration_secs = secs;
                }
            }
            _ => {}
        }
    }

    let status = match status_str.trim().to_ascii_lowercase().as_str() {
        "playing" => PlaybackStatus::Playing,
        "paused" => PlaybackStatus::Paused,
        _ => PlaybackStatus::Stopped,
    };

    if title.is_empty() && status == PlaybackStatus::Stopped {
        return None;
    }

    Some(MediaSnapshot {
        has_session: true,
        player_name,
        status,
        is_playing: status == PlaybackStatus::Playing,
        title,
        artist,
        album,
        art_url,
        position_secs: position_secs.max(0.0),
        duration_secs,
    })
}

fn parse_mpris_microseconds(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let micros = trimmed.parse::<f64>().ok()?;
    if !micros.is_finite() || micros < 0.0 {
        return None;
    }
    Some(micros / 1_000_000.0)
}

#[cfg(target_os = "linux")]
pub fn query_mpris() -> MediaSnapshot {
    use std::process::Command;

    let fmt = "{{playerName}}\t{{status}}\t{{title}}\t{{artist}}\t{{album}}\t{{mpris:artUrl}}\t{{position}}\t{{mpris:length}}";
    let Ok(output) = Command::new("playerctl")
        .args(["metadata", "--format", fmt])
        .output()
    else {
        return MediaSnapshot::default();
    };

    if !output.status.success() {
        return MediaSnapshot::default();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(parse_playerctl_line)
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn media_sender() -> &'static std::sync::mpsc::Sender<MediaCommand> {
    use std::process::{Command, Stdio};
    use std::sync::{mpsc, OnceLock};

    static SENDER: OnceLock<mpsc::Sender<MediaCommand>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<MediaCommand>();
        std::thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                let arg = match cmd {
                    MediaCommand::TogglePlayPause => "play-pause",
                    MediaCommand::Next => "next",
                    MediaCommand::Previous => "previous",
                };
                let _ = Command::new("playerctl")
                    .arg(arg)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
        tx
    })
}

#[cfg(target_os = "linux")]
pub fn send_mpris_command(cmd: MediaCommand) {
    let _ = media_sender().send(cmd);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_playerctl_line_extracts_playing_track_and_progress() {
        let line = "spotify\tPlaying\tMidnight City\tM83\tHurry Up, We're Dreaming\thttps://i.scdn.co/image/abc\t120000000\t240000000";
        let snap = parse_playerctl_line(line).expect("valid mpris line");

        assert!(snap.has_session);
        assert_eq!(snap.player_name, "spotify");
        assert_eq!(snap.status, PlaybackStatus::Playing);
        assert!(snap.is_playing);
        assert_eq!(snap.title, "Midnight City");
        assert_eq!(snap.artist, "M83");
        assert_eq!(snap.album, "Hurry Up, We're Dreaming");
        assert_eq!(snap.art_url.as_deref(), Some("https://i.scdn.co/image/abc"));
        assert!((snap.position_secs - 120.0).abs() < 1e-6);
        assert!((snap.duration_secs - 240.0).abs() < 1e-6);
        assert!((snap.progress_ratio() - 0.5).abs() < 1e-6);
        assert_eq!(snap.display_label(), "Midnight City — M83");
    }

    #[test]
    fn parse_playerctl_line_handles_paused_and_missing_art_or_duration() {
        let line = "firefox\tPaused\tLo-fi Beats\tChilledCow\t\t\t\t";
        let snap = parse_playerctl_line(line).expect("paused line");
        assert!(!snap.is_playing);
        assert_eq!(snap.status, PlaybackStatus::Paused);
        assert!(snap.art_url.is_none());
        assert_eq!(snap.progress_ratio(), 0.0);
    }

    #[test]
    fn parse_mpris_metadata_block_handles_dbus_key_values() {
        let block = "\
spotify mpris:trackid             '/org/mpris/MediaPlayer2/track/1'
spotify mpris:length              215000000
spotify mpris:artUrl              file:///home/alice/.cache/art.png
spotify xesam:album               Random Access Memories
spotify xesam:artist              Daft Punk
spotify xesam:title               Instant Crush
";
        let snap = parse_mpris_metadata_block(block, "Playing", 43.0).expect("parsed block");
        assert_eq!(snap.player_name, "spotify");
        assert_eq!(snap.title, "Instant Crush");
        assert_eq!(snap.artist, "Daft Punk");
        assert!((snap.duration_secs - 215.0).abs() < 1e-6);
        assert!((snap.progress_ratio() - 0.2).abs() < 1e-6);
    }
}
