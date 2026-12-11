use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub raw_exec: String,
    pub icon: Option<String>,
    pub terminal: bool,
    pub categories: Vec<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub source_path: Option<PathBuf>,
}

impl DesktopEntry {
    pub fn is_visible(&self) -> bool {
        !self.no_display && !self.hidden && !self.name.is_empty() && !self.exec.is_empty()
    }
}

/// Strips XDG desktop Exec field codes (`%u`, `%U`, `%f`, `%F`, `%i`, `%c`, `%k`, etc.)
/// while preserving escaped `%%` as a literal `%` and collapsing redundant whitespace.
pub fn strip_exec_field_codes(raw_exec: &str) -> String {
    let mut out = String::with_capacity(raw_exec.len());
    let mut chars = raw_exec.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '%' {
            match chars.peek().copied() {
                Some('%') => {
                    chars.next();
                    out.push('%');
                }
                Some(
                    'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'i' | 'c' | 'k' | 'v' | 'm',
                ) => {
                    chars.next();
                }
                Some(other) => {
                    chars.next();
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        } else {
            out.push(ch);
        }
    }

    // Remove empty quotes left behind if someone wrote `"%u"` or `'%F'`, then normalize spacing.
    let cleaned = out.replace("\"\"", "").replace("''", "");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses an XDG `.desktop` file's `[Desktop Entry]` section.
/// Returns `None` if it is not an `Application` entry or lacks required `Name`/`Exec`.
pub fn parse_desktop_entry(
    id: &str,
    content: &str,
    source_path: Option<PathBuf>,
) -> Option<DesktopEntry> {
    let mut in_desktop_entry = false;
    let mut entry_type: Option<String> = None;
    let mut name: Option<String> = None;
    let mut raw_exec: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut terminal = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut categories = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }

        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();

        match key {
            "Type" => entry_type = Some(val.to_string()),
            "Name" => {
                if !val.is_empty() {
                    name = Some(val.to_string());
                }
            }
            "Exec" => {
                if !val.is_empty() {
                    raw_exec = Some(val.to_string());
                }
            }
            "Icon" => {
                if !val.is_empty() {
                    icon = Some(val.to_string());
                }
            }
            "Terminal" => terminal = parse_desktop_bool(val),
            "NoDisplay" => no_display = parse_desktop_bool(val),
            "Hidden" => hidden = parse_desktop_bool(val),
            "Categories" => {
                categories = val
                    .split(';')
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            _ => {}
        }
    }

    if entry_type.as_deref() != Some("Application") {
        return None;
    }

    let name = name?;
    let raw_exec = raw_exec?;
    let exec = strip_exec_field_codes(&raw_exec);
    if exec.is_empty() {
        return None;
    }

    Some(DesktopEntry {
        id: id.to_string(),
        name,
        exec,
        raw_exec,
        icon,
        terminal,
        categories,
        no_display,
        hidden,
        source_path,
    })
}

fn parse_desktop_bool(val: &str) -> bool {
    matches!(val.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}

/// Standard XDG `.desktop` application directories in priority order (lowest -> highest).
/// Later entries override earlier entries with the same desktop ID.
pub fn default_application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    dirs.push(PathBuf::from("/usr/share/applications"));
    dirs.push(PathBuf::from("/usr/local/share/applications"));

    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        for base in std::env::split_paths(&data_dirs) {
            let app_dir = base.join("applications");
            if !dirs.contains(&app_dir) {
                dirs.push(app_dir);
            }
        }
    }

    let user_apps = if let Some(xdg_data) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        PathBuf::from(xdg_data).join("applications")
    } else if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        PathBuf::from(home).join(".local").join("share").join("applications")
    } else {
        PathBuf::from(".local").join("share").join("applications")
    };
    dirs.push(user_apps);
    dirs
}

/// Scans the given directories in order (later directories override earlier IDs),
/// filters out `NoDisplay` / `Hidden` entries (even when a user override hides a system app),
/// and returns visible applications sorted alphabetically by `name`.
pub fn scan_desktop_dirs(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut by_id: BTreeMap<String, DesktopEntry> = BTreeMap::new();

    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        collect_dir_entries(dir, dir, &mut by_id);
    }

    let mut entries: Vec<DesktopEntry> = by_id
        .into_values()
        .filter(DesktopEntry::is_visible)
        .collect();
    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

pub fn discover_applications() -> Vec<DesktopEntry> {
    scan_desktop_dirs(&default_application_dirs())
}

fn collect_dir_entries(root: &Path, current: &Path, out: &mut BTreeMap<String, DesktopEntry>) {
    let Ok(read_dir) = fs::read_dir(current) else {
        return;
    };
    for item in read_dir.flatten() {
        let path = item.path();
        if path.is_dir() {
            collect_dir_entries(root, &path, out);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let id = rel
            .to_string_lossy()
            .replace(['/', '\\'], "-");
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(entry) = parse_desktop_entry(&id, &content, Some(path)) {
            out.insert(id, entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn strip_exec_field_codes_handles_all_standard_tokens_and_escapes() {
        assert_eq!(
            strip_exec_field_codes("/usr/bin/firefox --new-window %u"),
            "/usr/bin/firefox --new-window"
        );
        assert_eq!(
            strip_exec_field_codes("env GDK_BACKEND=wayland code --reuse-window %F"),
            "env GDK_BACKEND=wayland code --reuse-window"
        );
        assert_eq!(
            strip_exec_field_codes("app %i %c %k \"%U\" --ratio=100%%"),
            "app --ratio=100%"
        );
    }

    #[test]
    fn parse_desktop_entry_extracts_fields_and_ignores_localized_or_actions() {
        let content = r#"
[Desktop Entry]
Version=1.0
Type=Application
Name=Kitty Terminal
Name[fr]=Terminal Kitty
GenericName=Terminal Emulator
Exec=kitty %U
Icon=kitty
Terminal=false
Categories=System;TerminalEmulator;
NoDisplay=false

[Desktop Action new-window]
Name=New Window
Exec=kitty --single-instance %f
"#;

        let entry = parse_desktop_entry("kitty.desktop", content, None).expect("parsed");
        assert_eq!(entry.id, "kitty.desktop");
        assert_eq!(entry.name, "Kitty Terminal");
        assert_eq!(entry.exec, "kitty");
        assert_eq!(entry.raw_exec, "kitty %U");
        assert_eq!(entry.icon.as_deref(), Some("kitty"));
        assert!(!entry.terminal);
        assert!(!entry.no_display);
        assert!(!entry.hidden);
        assert_eq!(entry.categories, vec!["System", "TerminalEmulator"]);
        assert!(entry.is_visible());
    }

    #[test]
    fn parse_desktop_entry_filters_non_applications_and_hidden() {
        let link_entry = "[Desktop Entry]\nType=Link\nName=Docs\nURL=https://example.com\n";
        assert!(parse_desktop_entry("docs.desktop", link_entry, None).is_none());

        let hidden_entry = "[Desktop Entry]\nType=Application\nName=Helper\nExec=helper %f\nNoDisplay=true\n";
        let parsed = parse_desktop_entry("helper.desktop", hidden_entry, None).expect("parses");
        assert!(!parsed.is_visible());
    }

    #[test]
    fn scan_desktop_dirs_overrides_and_sorts_cleanly() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("chalzdock_desktop_test_{nonce}"));
        let sys_dir = root.join("sys");
        let user_dir = root.join("user");
        fs::create_dir_all(&sys_dir).unwrap();
        fs::create_dir_all(&user_dir).unwrap();

        fs::write(
            sys_dir.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\nIcon=firefox\nCategories=Network;WebBrowser;\n",
        )
        .unwrap();
        fs::write(
            sys_dir.join("alacritty.desktop"),
            "[Desktop Entry]\nType=Application\nName=Alacritty\nExec=alacritty\nIcon=Alacritty\nTerminal=false\n",
        )
        .unwrap();
        fs::write(
            sys_dir.join("internal-tool.desktop"),
            "[Desktop Entry]\nType=Application\nName=Internal\nExec=internal\nNoDisplay=true\n",
        )
        .unwrap();
        // User override hides alacritty and customizes firefox
        fs::write(
            user_dir.join("alacritty.desktop"),
            "[Desktop Entry]\nType=Application\nName=Alacritty\nExec=alacritty\nHidden=true\n",
        )
        .unwrap();
        fs::write(
            user_dir.join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox Nightly\nExec=firefox-nightly %U\nIcon=firefox-nightly\n",
        )
        .unwrap();

        let entries = scan_desktop_dirs(&[sys_dir, user_dir]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "firefox.desktop");
        assert_eq!(entries[0].name, "Firefox Nightly");
        assert_eq!(entries[0].exec, "firefox-nightly");

        let _ = fs::remove_dir_all(&root);
    }
}
