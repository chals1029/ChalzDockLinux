#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioSnapshot {
    pub volume_pct: u8,
    pub muted: bool,
    pub available: bool,
}

/// Parses `wpctl get-volume @DEFAULT_AUDIO_SINK@` output.
/// Examples:
/// - `Volume: 0.45`
/// - `Volume: 0.65 [MUTED]`
pub fn parse_wpctl_volume(output: &str) -> Option<AudioSnapshot> {
    let line = output.lines().find(|l| l.contains("Volume:"))?;
    let after = line.split("Volume:").nth(1)?.trim();
    let num_token = after.split_whitespace().next()?;
    let scalar = num_token.parse::<f32>().ok()?;
    if !scalar.is_finite() || scalar < 0.0 {
        return None;
    }
    let volume_pct = (scalar * 100.0).round().clamp(0.0, 150.0) as u8;
    let muted = after.to_ascii_uppercase().contains("[MUTED]");

    Some(AudioSnapshot {
        volume_pct,
        muted,
        available: true,
    })
}

/// Parses `pactl get-sink-volume @DEFAULT_SINK@` and `pactl get-sink-mute @DEFAULT_SINK@` outputs.
/// Examples:
/// - Volume: `Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / -18.06 dB`
/// - Mute: `Mute: yes`
pub fn parse_pactl_volume(volume_output: &str, mute_output: &str) -> Option<AudioSnapshot> {
    let mut sum = 0u32;
    let mut count = 0u32;

    for token in volume_output.split_whitespace() {
        if let Some(pct_str) = token.strip_suffix('%') {
            if let Ok(pct) = pct_str.parse::<u32>() {
                sum += pct.min(150);
                count += 1;
            }
        }
    }

    if count == 0 {
        return None;
    }

    let volume_pct = ((sum + count / 2) / count).min(150) as u8;
    let muted = mute_output
        .to_ascii_lowercase()
        .split("mute:")
        .nth(1)
        .is_some_and(|v| v.trim().starts_with("yes"));

    Some(AudioSnapshot {
        volume_pct,
        muted,
        available: true,
    })
}

#[cfg(target_os = "linux")]
pub fn query_audio() -> AudioSnapshot {
    use std::process::Command;

    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if let Some(snap) = parse_wpctl_volume(&stdout) {
                return snap;
            }
        }
    }

    if let (Ok(vol_out), Ok(mute_out)) = (
        Command::new("pactl")
            .args(["get-sink-volume", "@DEFAULT_SINK@"])
            .output(),
        Command::new("pactl")
            .args(["get-sink-mute", "@DEFAULT_SINK@"])
            .output(),
    ) {
        if vol_out.status.success() {
            let vol_str = String::from_utf8_lossy(&vol_out.stdout);
            let mute_str = String::from_utf8_lossy(&mute_out.stdout);
            if let Some(snap) = parse_pactl_volume(&vol_str, &mute_str) {
                return snap;
            }
        }
    }

    AudioSnapshot::default()
}

pub fn format_wpctl_volume_scalar(pct: u8) -> String {
    let clamped = pct.min(100) as f32 / 100.0;
    format!("{clamped:.2}")
}

#[cfg(target_os = "linux")]
enum AudioCmd {
    ToggleMute,
    SetVolume(u8),
}

#[cfg(target_os = "linux")]
fn run_audio_cmd(prog: &str, args: &[&str]) -> bool {
    use std::process::{Command, Stdio};

    Command::new(prog)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(target_os = "linux")]
fn apply_audio_cmd(cmd: AudioCmd) {
    match cmd {
        AudioCmd::ToggleMute => {
            if !run_audio_cmd("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]) {
                run_audio_cmd("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
            }
        }
        AudioCmd::SetVolume(pct) => {
            let scalar = format_wpctl_volume_scalar(pct);
            if !run_audio_cmd("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &scalar]) {
                let pactl_pct = format!("{}%", pct.min(100));
                run_audio_cmd("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &pactl_pct]);
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn audio_sender() -> &'static std::sync::mpsc::Sender<AudioCmd> {
    use std::sync::{mpsc, OnceLock};

    static SENDER: OnceLock<mpsc::Sender<AudioCmd>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut latest = first;
                // Coalesce queued slider drags to the latest SetVolume while preserving ToggleMute.
                while let Ok(next) = rx.try_recv() {
                    match (&latest, &next) {
                        (AudioCmd::SetVolume(_), AudioCmd::SetVolume(_)) => latest = next,
                        _ => {
                            apply_audio_cmd(latest);
                            latest = next;
                        }
                    }
                }
                apply_audio_cmd(latest);
            }
        });
        tx
    })
}

#[cfg(target_os = "linux")]
pub fn toggle_mute() {
    let _ = audio_sender().send(AudioCmd::ToggleMute);
}

#[cfg(target_os = "linux")]
pub fn set_volume_pct(pct: u8) {
    let _ = audio_sender().send(AudioCmd::SetVolume(pct.min(100)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_wpctl_volume_handles_normal_and_muted_output() {
        let normal = parse_wpctl_volume("Volume: 0.45\n").expect("valid wpctl");
        assert_eq!(normal.volume_pct, 45);
        assert!(!normal.muted);
        assert!(normal.available);

        let muted = parse_wpctl_volume("Volume: 0.68 [MUTED]\n").expect("muted wpctl");
        assert_eq!(muted.volume_pct, 68);
        assert!(muted.muted);

        let overamplified = parse_wpctl_volume("Volume: 1.80").expect("clamped wpctl");
        assert_eq!(overamplified.volume_pct, 150);
    }

    #[test]
    fn parse_pactl_volume_averages_channels_and_reads_mute() {
        let vol = "Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 39321 /  60% / -13.31 dB\n        balance 0.00";
        let snap = parse_pactl_volume(vol, "Mute: yes\n").expect("pactl output");
        assert_eq!(snap.volume_pct, 55);
        assert!(snap.muted);
        assert!(snap.available);

        let unmuted = parse_pactl_volume(vol, "Mute: no\n").expect("pactl unmuted");
        assert!(!unmuted.muted);
    }

    #[test]
    fn format_wpctl_volume_scalar_clamps_to_unit_interval() {
        assert_eq!(format_wpctl_volume_scalar(0), "0.00");
        assert_eq!(format_wpctl_volume_scalar(65), "0.65");
        assert_eq!(format_wpctl_volume_scalar(140), "1.00");
    }
}
