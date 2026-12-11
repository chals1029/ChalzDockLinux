use chalz_dock_linux::config::{AppConfig, ThemePreset};

struct Palette {
    capsule_bg: String,
    island_bg: String,
    popover_bg: &'static str,
    arrow_bg: &'static str,
    rim: &'static str,
    inner_sheen: &'static str,
    shadow: &'static str,
    text: &'static str,
    muted: &'static str,
}

fn palette_for(cfg: &AppConfig) -> Palette {
    let dock_alpha = cfg.dock_opacity.clamp(0.35, 0.98);
    let island_alpha = cfg.dynamic_island_opacity.clamp(0.40, 0.98);

    match cfg.theme {
        ThemePreset::LiquidGlass => {
            let cap_top = (dock_alpha * 0.74).clamp(0.25, 0.96);
            let cap_mid = dock_alpha;
            let cap_bot = (dock_alpha + 0.10).clamp(0.35, 0.98);
            let isl_top = (island_alpha * 0.74).clamp(0.28, 0.96);
            let isl_mid = island_alpha;
            let isl_bot = (island_alpha + 0.06).clamp(0.40, 0.98);
            Palette {
                capsule_bg: format!(
                    "linear-gradient(160deg, rgba(44, 48, 60, {cap_top:.2}), rgba(16, 18, 24, {cap_mid:.2}) 52%, rgba(9, 10, 14, {cap_bot:.2}))"
                ),
                island_bg: format!(
                    "linear-gradient(160deg, rgba(46, 52, 66, {isl_top:.2}), rgba(17, 19, 26, {isl_mid:.2}) 52%, rgba(9, 10, 15, {isl_bot:.2}))"
                ),
                popover_bg: "linear-gradient(165deg, rgba(36, 40, 52, 0.88), rgba(15, 17, 23, 0.94) 55%, rgba(9, 10, 14, 0.97))",
                arrow_bg: "rgba(22, 25, 34, 0.92)",
                rim: "rgba(255, 255, 255, 0.24)",
                inner_sheen: "rgba(255, 255, 255, 0.26)",
                shadow: "rgba(0, 0, 0, 0.52)",
                text: "#F4F4F5",
                muted: "#A1A7B5",
            }
        }
        ThemePreset::SmokedObsidian => {
            let cap_top = (dock_alpha + 0.08).clamp(0.42, 0.96);
            let cap_mid = (dock_alpha + 0.16).clamp(0.48, 0.98);
            let cap_bot = (dock_alpha + 0.20).clamp(0.55, 0.99);
            let isl_top = (island_alpha + 0.04).clamp(0.44, 0.96);
            let isl_mid = (island_alpha + 0.10).clamp(0.50, 0.98);
            let isl_bot = (island_alpha + 0.13).clamp(0.55, 0.99);
            Palette {
                capsule_bg: format!(
                    "linear-gradient(165deg, rgba(22, 24, 30, {cap_top:.2}), rgba(11, 12, 16, {cap_mid:.2}) 56%, rgba(6, 7, 9, {cap_bot:.2}))"
                ),
                island_bg: format!(
                    "linear-gradient(165deg, rgba(24, 26, 33, {isl_top:.2}), rgba(12, 13, 17, {isl_mid:.2}) 56%, rgba(7, 8, 10, {isl_bot:.2}))"
                ),
                popover_bg: "linear-gradient(165deg, rgba(20, 22, 28, 0.95), rgba(10, 11, 14, 0.98))",
                arrow_bg: "rgba(14, 15, 20, 0.96)",
                rim: "rgba(228, 228, 231, 0.14)",
                inner_sheen: "rgba(255, 255, 255, 0.12)",
                shadow: "rgba(0, 0, 0, 0.64)",
                text: "#E4E4E7",
                muted: "#9499A6",
            }
        }
    }
}

pub fn build_css(cfg: &AppConfig) -> String {
    let p = palette_for(cfg);
    let radius = cfg.dock_corner_radius.round().clamp(6.0, 28.0) as i32;
    let expanded_radius = (radius + 8).clamp(16, 28);

    format!(
        r#"
window.chalzdock-transparent-win {{
    background-color: transparent;
}}

.chalzdock-capsule {{
    background-color: transparent;
    background-image: {capsule_bg};
    border: 1px solid {rim};
    box-shadow: inset 0 1px 0 {inner_sheen}, 0 12px 32px {shadow};
    border-radius: {radius}px;
    padding: 7px 12px;
}}

button.chalzdock-start-btn {{
    min-width: 36px;
    min-height: 36px;
    padding: 0;
    border-radius: 11px;
    background-color: transparent;
    background-image: linear-gradient(160deg, rgba(255, 255, 255, 0.20), rgba(228, 228, 231, 0.08));
    border: 1px solid rgba(255, 255, 255, 0.24);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.34);
    text-shadow: none;
    -gtk-icon-shadow: none;
    color: {text};
    transition: background-color 150ms ease, border-color 150ms ease;
}}

button.chalzdock-start-btn:hover {{
    background-image: linear-gradient(160deg, rgba(255, 255, 255, 0.30), rgba(228, 228, 231, 0.14));
    border-color: rgba(255, 255, 255, 0.38);
}}

button.chalzdock-app-btn {{
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid transparent;
    border-radius: 11px;
    padding: 4px;
    transition: background-color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-app-btn:hover {{
    background-color: rgba(255, 255, 255, 0.14);
    border-color: rgba(255, 255, 255, 0.22);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.20);
}}

button.chalzdock-util-btn {{
    min-width: 32px;
    min-height: 32px;
    padding: 0;
    border-radius: 999px;
    background-color: rgba(255, 255, 255, 0.09);
    background-image: none;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18);
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.18);
    color: {text};
    transition: background-color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-util-btn:hover {{
    background-color: rgba(255, 255, 255, 0.18);
    border-color: rgba(255, 255, 255, 0.32);
    color: #FFFFFF;
}}

button.chalzdock-util-btn.active {{
    background-color: rgba(139, 92, 246, 0.28);
    border-color: rgba(167, 139, 250, 0.56);
    color: #EDE9FE;
}}

button.chalzdock-stack-blue,
button.chalzdock-stack-violet,
button.chalzdock-stack-amber,
button.chalzdock-stack-emerald {{
    min-width: 36px;
    min-height: 36px;
    padding: 0;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.34);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.42), 0 4px 12px rgba(0, 0, 0, 0.36);
    text-shadow: none;
    -gtk-icon-shadow: none;
    color: #FFFFFF;
    transition: border-color 140ms ease;
}}

button.chalzdock-stack-blue {{
    background-color: #2563EB;
    background-image: linear-gradient(180deg, #38BDF8, #2563EB);
}}

button.chalzdock-stack-blue:hover {{
    background-image: linear-gradient(180deg, #60A5FA, #1D4ED8);
    border-color: rgba(255, 255, 255, 0.55);
}}

button.chalzdock-stack-violet {{
    background-color: #7C3AED;
    background-image: linear-gradient(180deg, #A78BFA, #7C3AED);
}}

button.chalzdock-stack-violet:hover {{
    background-image: linear-gradient(180deg, #C4B5FD, #6D28D9);
    border-color: rgba(255, 255, 255, 0.55);
}}

button.chalzdock-stack-amber {{
    background-color: #D97706;
    background-image: linear-gradient(180deg, #FBBF24, #D97706);
}}

button.chalzdock-stack-amber:hover {{
    background-image: linear-gradient(180deg, #FCD34D, #B45309);
    border-color: rgba(255, 255, 255, 0.55);
}}

button.chalzdock-stack-emerald {{
    background-color: #059669;
    background-image: linear-gradient(180deg, #34D399, #059669);
}}

button.chalzdock-stack-emerald:hover {{
    background-image: linear-gradient(180deg, #6EE7B7, #047857);
    border-color: rgba(255, 255, 255, 0.55);
}}

button.chalzdock-trash-btn {{
    min-width: 36px;
    min-height: 36px;
    padding: 0;
    border-radius: 10px;
    background-color: rgba(161, 161, 170, 0.20);
    background-image: linear-gradient(180deg, rgba(244, 244, 245, 0.24), rgba(113, 113, 122, 0.28));
    border: 1px solid rgba(255, 255, 255, 0.26);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.34), 0 4px 10px rgba(0, 0, 0, 0.30);
    text-shadow: none;
    -gtk-icon-shadow: none;
    color: {text};
    transition: border-color 140ms ease;
}}

button.chalzdock-trash-btn:hover {{
    background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.32), rgba(161, 161, 170, 0.34));
    border-color: rgba(255, 255, 255, 0.42);
    color: #FFFFFF;
}}

.chalzdock-island-idle,
button.chalzdock-island-idle {{
    min-height: 32px;
    border-radius: 999px;
    padding: 5px 14px;
    background-color: transparent;
    background-image: {island_bg};
    border: 1px solid {rim};
    box-shadow: inset 0 1px 0 {inner_sheen}, 0 10px 26px {shadow};
    text-shadow: none;
    -gtk-icon-shadow: none;
    color: {text};
    transition: border-color 150ms ease;
}}

button.chalzdock-island-idle:hover {{
    border-color: rgba(255, 255, 255, 0.38);
}}

.chalzdock-island-expanded {{
    min-width: 400px;
    border-radius: {expanded_radius}px;
    padding: 12px 16px;
    background-color: transparent;
    background-image: {island_bg};
    border: 1px solid {rim};
    box-shadow: inset 0 1px 0 {inner_sheen}, 0 16px 40px {shadow};
    color: {text};
}}

button.chalzdock-tab-btn {{
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid transparent;
    border-radius: 999px;
    color: {muted};
    padding: 4px 11px;
    min-height: 24px;
    font-size: 11px;
    font-weight: 600;
    transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-tab-btn:hover {{
    background-color: rgba(255, 255, 255, 0.09);
    color: {text};
}}

button.chalzdock-tab-btn.active {{
    background-color: rgba(255, 255, 255, 0.18);
    border-color: rgba(255, 255, 255, 0.26);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.26);
    color: #FFFFFF;
}}

button.chalzdock-pill-btn {{
    background-color: rgba(255, 255, 255, 0.09);
    background-image: none;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16);
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    color: {text};
    min-width: 30px;
    min-height: 30px;
    padding: 0 9px;
    font-size: 11px;
    font-weight: 600;
    transition: background-color 140ms ease, border-color 140ms ease;
}}

button.chalzdock-pill-btn:hover {{
    background-color: rgba(255, 255, 255, 0.18);
    border-color: rgba(255, 255, 255, 0.30);
    color: #FFFFFF;
}}

button.chalzdock-play-btn {{
    background-color: #E4E4E7;
    background-image: none;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.30);
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.45);
    border-radius: 999px;
    color: #08090B;
    min-width: 34px;
    min-height: 34px;
    padding: 0;
    transition: background-color 140ms ease;
}}

button.chalzdock-play-btn:hover {{
    background-color: #FFFFFF;
}}

button.chalzdock-close-btn {{
    background-color: rgba(255, 255, 255, 0.07);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 999px;
    color: {muted};
    min-width: 24px;
    min-height: 24px;
    padding: 0;
}}

button.chalzdock-close-btn:hover {{
    background-color: rgba(255, 255, 255, 0.18);
    color: #FFFFFF;
}}

.chalzdock-island-sep {{
    background-color: rgba(255, 255, 255, 0.18);
    min-width: 1px;
    min-height: 14px;
    margin: 0 3px;
}}

.chalzdock-divider {{
    background-color: rgba(255, 255, 255, 0.14);
    min-width: 1px;
    min-height: 1px;
    margin: 2px 4px;
}}

.chalzdock-dnd-icon {{
    color: #C4B5FD;
}}

.chalzdock-dnd-pill,
button.chalzdock-dnd-toggle {{
    background-color: rgba(255, 255, 255, 0.08);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    color: {text};
    padding: 6px 12px;
    font-size: 12px;
    font-weight: 600;
}}

button.chalzdock-dnd-toggle:hover {{
    background-color: rgba(255, 255, 255, 0.15);
}}

.chalzdock-dnd-pill.active,
button.chalzdock-dnd-toggle.active {{
    background-color: rgba(139, 92, 246, 0.28);
    border-color: rgba(167, 139, 250, 0.56);
    color: #EDE9FE;
}}

popover.chalzdock-popover {{
    background-color: transparent;
    border: none;
    box-shadow: none;
}}

popover.chalzdock-popover > arrow {{
    background-color: {arrow_bg};
    border: 1px solid {rim};
}}

popover.chalzdock-popover > contents {{
    background-color: transparent;
    background-image: {popover_bg};
    border: 1px solid {rim};
    box-shadow: inset 0 1px 0 {inner_sheen}, 0 16px 40px {shadow};
    border-radius: 20px;
    padding: 14px;
    color: {text};
}}

entry.chalzdock-search {{
    background-color: rgba(255, 255, 255, 0.08);
    background-image: none;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.10);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 12px;
    color: {text};
    padding: 6px 10px;
    min-height: 32px;
}}

entry.chalzdock-search:focus {{
    border-color: rgba(96, 165, 250, 0.72);
    background-color: rgba(255, 255, 255, 0.11);
}}

button.chalzdock-list-btn {{
    background-color: rgba(255, 255, 255, 0.04);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid transparent;
    border-radius: 10px;
    color: {text};
    padding: 6px 10px;
    transition: background-color 120ms ease, border-color 120ms ease;
}}

button.chalzdock-list-btn:hover {{
    background-color: rgba(255, 255, 255, 0.13);
    border-color: rgba(255, 255, 255, 0.20);
    color: #FFFFFF;
}}

button.chalzdock-danger-btn {{
    background-color: rgba(239, 68, 68, 0.14);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(248, 113, 113, 0.30);
    border-radius: 10px;
    color: #FECACA;
    padding: 6px 10px;
}}

button.chalzdock-danger-btn:hover {{
    background-color: rgba(239, 68, 68, 0.28);
    border-color: rgba(248, 113, 113, 0.55);
    color: #FFFFFF;
}}

button.chalzdock-seg-btn {{
    background-color: rgba(255, 255, 255, 0.06);
    background-image: none;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 10px;
    color: {muted};
    padding: 5px 10px;
    font-size: 11px;
    font-weight: 600;
}}

button.chalzdock-seg-btn:hover {{
    background-color: rgba(255, 255, 255, 0.13);
    color: {text};
}}

button.chalzdock-seg-btn.active {{
    background-color: rgba(56, 189, 248, 0.24);
    border-color: rgba(96, 165, 250, 0.55);
    color: #FFFFFF;
}}

progressbar.chalzdock-meter > trough {{
    background-color: rgba(255, 255, 255, 0.10);
    border-radius: 999px;
    min-height: 7px;
}}

progressbar.chalzdock-meter > trough > progress {{
    background-image: linear-gradient(90deg, #38BDF8, #818CF8);
    border-radius: 999px;
    min-height: 7px;
}}

scale.chalzdock-slider > trough {{
    background-color: rgba(255, 255, 255, 0.14);
    border-radius: 999px;
    min-height: 6px;
}}

scale.chalzdock-slider > trough > highlight {{
    background-image: linear-gradient(90deg, #E4E4E7, #38BDF8);
    border-radius: 999px;
    min-height: 6px;
}}

scale.chalzdock-slider > trough > slider {{
    background-color: #FFFFFF;
    background-image: none;
    border: 1px solid rgba(0, 0, 0, 0.25);
    border-radius: 999px;
    min-width: 14px;
    min-height: 14px;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
}}

.chalzdock-title {{
    color: {text};
    font-size: 13px;
    font-weight: 700;
}}

.chalzdock-label {{
    color: {text};
    font-size: 12px;
    font-weight: 600;
}}

.chalzdock-muted {{
    color: {muted};
    font-size: 11px;
    font-weight: 500;
}}

.chalzdock-temp-hero {{
    color: #FFFFFF;
    font-size: 24px;
    font-weight: 700;
}}

.chalzdock-badge {{
    background-color: rgba(255, 255, 255, 0.10);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    padding: 2px 8px;
    color: {muted};
    font-size: 10px;
    font-weight: 600;
}}

.chalzdock-error {{
    color: #FCA5A5;
    font-size: 11px;
    font-weight: 600;
}}
"#,
        capsule_bg = p.capsule_bg,
        island_bg = p.island_bg,
        popover_bg = p.popover_bg,
        arrow_bg = p.arrow_bg,
        rim = p.rim,
        inner_sheen = p.inner_sheen,
        shadow = p.shadow,
        text = p.text,
        muted = p.muted,
        radius = radius,
        expanded_radius = expanded_radius,
    )
}
