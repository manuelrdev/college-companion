use crate::{
    error::{AppError, Result},
    records::Profile,
    storage::{read_json_versions, safe_join, write_revision},
    workspace::Context,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeColors {
    pub primary: String,
    pub secondary: String,
    pub canvas: String,
    pub surface: String,
    pub graph_glow: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub preferred_mode: String,
    pub colors: ThemeColors,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub confidence: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    pub mode: String,
    pub active_id: String,
    pub themes: Vec<Theme>,
    pub school: Option<Theme>,
    pub dark: BTreeMap<String, String>,
    pub light: BTreeMap<String, String>,
}
type Rgb = [f64; 3];
fn rgb(text: &str) -> Result<Rgb> {
    let value = text
        .trim()
        .strip_prefix('#')
        .ok_or_else(|| invalid("Use a six-digit hex color, such as #b4a1dc."))?;
    if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("Use a six-digit hex color."));
    }
    Ok([
        u8::from_str_radix(&value[0..2], 16).unwrap() as f64 / 255.,
        u8::from_str_radix(&value[2..4], 16).unwrap() as f64 / 255.,
        u8::from_str_radix(&value[4..6], 16).unwrap() as f64 / 255.,
    ])
}
fn hex(c: Rgb) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c[0].clamp(0., 1.) * 255.).round() as u8,
        (c[1].clamp(0., 1.) * 255.).round() as u8,
        (c[2].clamp(0., 1.) * 255.).round() as u8
    )
}
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [
        a[0] * (1. - t) + b[0] * t,
        a[1] * (1. - t) + b[1] * t,
        a[2] * (1. - t) + b[2] * t,
    ]
}
fn luminance(c: Rgb) -> f64 {
    let c = c.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
pub fn contrast(a: &str, b: &str) -> Result<f64> {
    let a = luminance(rgb(a)?);
    let b = luminance(rgb(b)?);
    Ok((a.max(b) + 0.05) / (a.min(b) + 0.05))
}
fn readable(fg: Rgb, backgrounds: &[Rgb], ratio: f64) -> Rgb {
    let light =
        backgrounds.iter().map(|b| luminance(*b)).sum::<f64>() / (backgrounds.len() as f64) < 0.3;
    let target = if light { [1.; 3] } else { [0.; 3] };
    for i in 0..=100 {
        let candidate = mix(fg, target, i as f64 / 100.);
        if backgrounds.iter().all(|bg| {
            let a = luminance(candidate);
            let b = luminance(*bg);
            (a.max(b) + 0.05) / (a.min(b) + 0.05) >= ratio + 0.08
        }) {
            return candidate;
        }
    }
    target
}
fn invalid(message: &str) -> AppError {
    AppError::new("theme_validation", message)
}
impl Theme {
    pub fn validate(&self) -> Result<()> {
        crate::records::validate_text(&self.name, "Theme name", 60)?;
        if self.id.len() > 100
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(invalid("The theme ID is invalid."));
        }
        for color in [
            &self.colors.primary,
            &self.colors.secondary,
            &self.colors.canvas,
            &self.colors.surface,
            &self.colors.graph_glow,
        ] {
            rgb(color)?;
        }
        for color in [&self.colors.sidebar, &self.colors.action]
            .into_iter()
            .flatten()
        {
            rgb(color)?;
        }
        if !["dark", "light"].contains(&self.preferred_mode.as_str()) {
            return Err(invalid("Choose a dark or light base."));
        }
        Ok(())
    }
}
pub fn tokens(theme: &Theme, mode: &str) -> Result<BTreeMap<String, String>> {
    theme.validate()?;
    let dark = mode == "dark";
    let supplied_canvas = rgb(&theme.colors.canvas)?;
    let supplied_surface = rgb(&theme.colors.surface)?;
    let matches = dark == (theme.preferred_mode == "dark");
    let canvas = if matches {
        supplied_canvas
    } else {
        if dark {
            if theme.id == "school" {
                mix(rgb(&theme.colors.primary)?, [0.025; 3], 0.94)
            } else {
                mix(supplied_canvas, [0.025, 0.035, 0.055], 0.94)
            }
        } else {
            mix(supplied_canvas, [1.; 3], 0.94)
        }
    };
    let surface = if matches {
        supplied_surface
    } else {
        mix(canvas, if dark { [1.; 3] } else { [0.; 3] }, 0.04)
    };
    let normalize = |mut value: Rgb| {
        for _ in 0..100 {
            if (dark && luminance(value) <= 0.07) || (!dark && luminance(value) >= 0.80) {
                break;
            }
            value = mix(value, if dark { [0.; 3] } else { [1.; 3] }, 0.04);
        }
        value
    };
    let canvas = normalize(canvas);
    let surface = normalize(surface);
    let content_sidebar = mix(canvas, surface, 0.5);
    let elevated = mix(surface, if dark { [1.; 3] } else { [0.; 3] }, 0.045);
    let primary = readable(
        rgb(&theme.colors.primary)?,
        &[canvas, surface, content_sidebar, elevated],
        6.,
    );
    let soft = mix(primary, canvas, 0.94);
    let backgrounds = [canvas, surface, content_sidebar, elevated, soft];
    let raw_text = if dark {
        [0.93, 0.93, 0.95]
    } else {
        [0.08, 0.10, 0.14]
    };
    let text = readable(raw_text, &backgrounds, 7.);
    let muted = readable(mix(text, canvas, 0.42), &backgrounds, 4.5);
    let primary = readable(primary, &backgrounds, 4.5);
    let secondary = readable(rgb(&theme.colors.secondary)?, &backgrounds, 4.5);
    let white = [1.; 3];
    let black = [0.; 3];
    let on_accent = if (luminance(primary) + 0.05) / 0.05 >= 1.05 / (luminance(primary) + 0.05) {
        black
    } else {
        white
    };
    let border = readable(mix(text, canvas, 0.75), &backgrounds, 3.);
    let sidebar = theme
        .colors
        .sidebar
        .as_deref()
        .map(rgb)
        .transpose()?
        .unwrap_or(content_sidebar);
    let action = theme
        .colors
        .action
        .as_deref()
        .map(rgb)
        .transpose()?
        .unwrap_or(primary);
    let on_color = |color: Rgb| {
        if luminance(color) > 0.179 {
            black
        } else {
            white
        }
    };
    let sidebar_text = on_color(sidebar);
    let mut sidebar_hover = mix(sidebar, sidebar_text, 0.06);
    if contrast(&hex(sidebar_text), &hex(sidebar_hover))? < 4.6 {
        sidebar_hover = mix(
            sidebar,
            if sidebar_text == white { black } else { white },
            0.06,
        );
    }
    let sidebar_muted = readable(
        mix(sidebar_text, sidebar, 0.12),
        &[sidebar, sidebar_hover],
        4.5,
    );
    let on_action = on_color(action);
    let action_ink = readable(action, &backgrounds, 4.5);
    let branded = theme.colors.sidebar.is_some();
    let selected = if branded { action } else { soft };
    let selected_text = if branded { on_action } else { primary };
    let count_bg = mix(selected, selected_text, 0.72);
    let mut result: BTreeMap<String, String> = [
        ("--content-text", hex(text)),
        ("--content-muted", hex(muted)),
        ("--content-accent", hex(primary)),
        (
            "--sidebar-text",
            hex(if branded { sidebar_text } else { text }),
        ),
        (
            "--sidebar-muted",
            hex(if branded { sidebar_muted } else { muted }),
        ),
        ("--sidebar-border", hex(mix(sidebar, sidebar_text, 0.24))),
        (
            "--sidebar-hover",
            hex(if branded { sidebar_hover } else { soft }),
        ),
        ("--sidebar-selected", hex(selected)),
        ("--sidebar-selected-text", hex(selected_text)),
        (
            "--sidebar-selected-border",
            hex(readable(selected, &[sidebar], 3.)),
        ),
        ("--sidebar-count-bg", hex(count_bg)),
        ("--sidebar-count-text", hex(on_color(count_bg))),
        (
            "--sidebar-avatar-bg",
            hex(if branded { white } else { elevated }),
        ),
        (
            "--sidebar-avatar-text",
            hex(if branded {
                readable(sidebar, &[white], 4.5)
            } else {
                muted
            }),
        ),
        (
            "--sidebar-mark",
            hex(readable(rgb(&theme.colors.primary)?, &[white], 4.5)),
        ),
        ("--sidebar-branded", if branded { "1" } else { "0" }.into()),
        ("--action-bg", hex(action)),
        ("--action-hover", hex(mix(action, on_action, 0.06))),
        ("--action-text", hex(on_action)),
        ("--action-border", hex(readable(action, &backgrounds, 3.))),
        ("--action-soft", hex(mix(action, canvas, 0.85))),
        ("--action-ink", hex(action_ink)),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect();
    result.extend(
        [
            ("--bg-canvas", hex(canvas)),
            ("--bg-sidebar", hex(sidebar)),
            ("--bg-surface", hex(surface)),
            ("--bg-elevated", hex(elevated)),
            ("--border-subtle", hex(mix(text, canvas, 0.86))),
            ("--border-control", hex(border)),
            ("--text-primary", hex(text)),
            ("--text-muted", hex(muted)),
            ("--accent-primary", hex(primary)),
            ("--accent-secondary", hex(secondary)),
            ("--accent-soft", hex(soft)),
            (
                "--graph-glow",
                format!(
                    "color-mix(in srgb, {} 14%, transparent)",
                    hex(rgb(&theme.colors.graph_glow)?)
                ),
            ),
            ("--text-on-accent", hex(on_accent)),
            ("--focus-ring", hex(primary)),
            (
                "--status-success",
                hex(readable([0.2, 0.66, 0.4], &backgrounds, 4.5)),
            ),
            (
                "--status-warning",
                hex(readable([0.8, 0.58, 0.17], &backgrounds, 4.5)),
            ),
            (
                "--status-error",
                hex(readable([0.85, 0.25, 0.3], &backgrounds, 4.5)),
            ),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v)),
    );
    Ok(result)
}
pub fn presets() -> Vec<Theme> {
    [
        (
            "midnight-indigo",
            "Midnight Indigo",
            "dark",
            ["#b4a1dc", "#98b8aa", "#101319", "#181c25", "#b4a1dc"],
        ),
        (
            "obsidian-minimal",
            "Obsidian Minimal",
            "dark",
            ["#c6cbd5", "#a6adb7", "#090a0c", "#141519", "#b6bfce"],
        ),
        (
            "circuit-slate",
            "Circuit Slate",
            "dark",
            ["#62cee3", "#dfb568", "#151a20", "#202933", "#48cfe1"],
        ),
        (
            "deep-ocean",
            "Deep Ocean",
            "dark",
            ["#55c7ce", "#7caddd", "#0a1824", "#132a38", "#43c4d9"],
        ),
        (
            "forest-library",
            "Forest Library",
            "dark",
            ["#86c5a0", "#b4c393", "#101c18", "#1b2c24", "#78bb95"],
        ),
        (
            "crimson-study",
            "Crimson Study",
            "dark",
            ["#d793a3", "#d2b374", "#201519", "#302127", "#bb7187"],
        ),
        (
            "warm-paper",
            "Warm Paper",
            "light",
            ["#7450a2", "#426d55", "#f7f1e5", "#fffaf0", "#9868bc"],
        ),
        (
            "clean-daylight",
            "Clean Daylight",
            "light",
            ["#315db7", "#137b89", "#f7f9fc", "#ffffff", "#5f84d5"],
        ),
    ]
    .into_iter()
    .map(|(id, name, mode, c)| Theme {
        id: id.into(),
        name: name.into(),
        preferred_mode: mode.into(),
        colors: ThemeColors {
            primary: c[0].into(),
            secondary: c[1].into(),
            canvas: c[2].into(),
            surface: c[3].into(),
            graph_glow: c[4].into(),
            sidebar: None,
            action: None,
        },
        source_url: None,
        confidence: None,
    })
    .collect()
}
pub fn status(context: &Context) -> Result<Appearance> {
    let settings = context.settings()?;
    let profile: Profile = read_json_versions(&safe_join(&context.root, "profile.json")?, &[1, 2])?;
    let mut themes = presets();
    for value in settings.custom_themes {
        let theme: Theme = serde_json::from_value(value)?;
        theme.validate()?;
        themes.push(theme);
    }
    let school = settings
        .school_theme
        .map(serde_json::from_value::<Theme>)
        .transpose()?;
    if let Some(theme) = &school {
        theme.validate()?;
        themes.push(theme.clone());
    }
    let active_id = profile
        .active_theme_id
        .unwrap_or_else(|| "midnight-indigo".into());
    let selected = themes
        .iter()
        .find(|t| t.id == active_id)
        .unwrap_or(&themes[0]);
    Ok(Appearance {
        mode: settings.appearance_mode,
        active_id: selected.id.clone(),
        dark: tokens(selected, "dark")?,
        light: tokens(selected, "light")?,
        themes,
        school,
    })
}
pub fn apply(context: &Context, id: &str, mode: &str) -> Result<Appearance> {
    if !["dark", "light", "system"].contains(&mode) {
        return Err(invalid("Choose Dark, Light, or System."));
    }
    let available = status(context)?;
    if !available.themes.iter().any(|t| t.id == id) {
        return Err(invalid("Choose an available theme."));
    }
    let mut profile: Profile =
        read_json_versions(&safe_join(&context.root, "profile.json")?, &[1, 2])?;
    let expected = profile.revision_id;
    profile.active_theme_id = Some(id.into());
    profile.schema_version = 2;
    profile.parent_revision_ids = vec![expected];
    profile.revision_id = Uuid::new_v4();
    profile.writer_device_id = context.device;
    profile.updated_at = chrono::Utc::now();
    profile.validate()?;
    write_revision(&context.root, "profile.json", &profile, Some(expected))?;
    let mut settings = context.settings()?;
    settings.appearance_mode = mode.into();
    context.save_settings(&settings)?;
    status(context)
}
pub fn save_custom(context: &Context, mut theme: Theme) -> Result<Appearance> {
    theme.validate()?;
    if theme.id == "custom-new" || !theme.id.starts_with("custom-") {
        theme.id = format!("custom-{}", Uuid::new_v4());
    }
    theme.source_url = None;
    theme.confidence = None;
    let mut settings = context.settings()?;
    settings
        .custom_themes
        .retain(|v| v.get("id").and_then(|v| v.as_str()) != Some(&theme.id));
    if settings.custom_themes.len() >= 32 {
        return Err(invalid("Keep up to 32 custom themes."));
    }
    settings.custom_themes.push(serde_json::to_value(&theme)?);
    context.save_settings(&settings)?;
    apply(context, &theme.id, &theme.preferred_mode)
}
pub fn delete_custom(context: &Context, id: &str) -> Result<Appearance> {
    if !id.starts_with("custom-") {
        return Err(invalid("Only custom themes can be deleted."));
    }
    let current = status(context)?;
    if current.active_id == id {
        apply(context, "midnight-indigo", &current.mode)?;
    }
    let mut settings = context.settings()?;
    settings
        .custom_themes
        .retain(|v| v.get("id").and_then(|v| v.as_str()) != Some(id));
    context.save_settings(&settings)?;
    status(context)
}

pub mod extract;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidebar_and_action_colors_are_independent_and_legacy_themes_still_load() {
        let legacy = serde_json::to_value(presets().remove(0)).unwrap();
        assert!(legacy["colors"].get("sidebar").is_none());
        let mut theme: Theme = serde_json::from_value(legacy).unwrap();
        theme.preferred_mode = "light".into();
        theme.colors.canvas = "#ffffff".into();
        theme.colors.surface = "#ffffff".into();
        theme.colors.sidebar = Some("#cc0c2f".into());
        theme.colors.action = Some("#fcd116".into());
        for mode in ["light", "dark"] {
            let t = tokens(&theme, mode).unwrap();
            assert_eq!(t["--bg-sidebar"], "#cc0c2f");
            assert_eq!(t["--action-bg"], "#fcd116");
            for (fg, bg) in [
                ("--sidebar-text", "--bg-sidebar"),
                ("--sidebar-muted", "--bg-sidebar"),
                ("--sidebar-selected-text", "--sidebar-selected"),
                ("--sidebar-count-text", "--sidebar-count-bg"),
                ("--action-text", "--action-bg"),
            ] {
                assert!(contrast(&t[fg], &t[bg]).unwrap() >= 4.5, "{mode}: {fg}");
            }
            assert!(contrast(&t["--text-primary"], &t["--bg-canvas"]).unwrap() >= 4.5);
        }
        assert_eq!(tokens(&theme, "light").unwrap()["--bg-canvas"], "#ffffff");
        theme.colors.sidebar = Some("#ffff00".into());
        theme.colors.action = Some("#111111".into());
        let t = tokens(&theme, "light").unwrap();
        assert!(contrast(&t["--sidebar-text"], &t["--bg-sidebar"]).unwrap() >= 4.5);
        assert!(contrast(&t["--action-text"], &t["--action-bg"]).unwrap() >= 4.5);
        theme.colors.action = Some("not a color".into());
        assert!(theme.validate().is_err());
    }
    #[test]
    fn all_presets_keep_text_controls_and_buttons_readable_in_both_modes() {
        for preset in presets() {
            for mode in ["dark", "light"] {
                let t = tokens(&preset, mode).unwrap();
                for bg in [
                    "--bg-canvas",
                    "--bg-sidebar",
                    "--bg-surface",
                    "--bg-elevated",
                    "--accent-soft",
                ] {
                    assert!(contrast(&t["--text-primary"], &t[bg]).unwrap() >= 4.5);
                    assert!(contrast(&t["--text-muted"], &t[bg]).unwrap() >= 4.5);
                    assert!(contrast(&t["--accent-primary"], &t[bg]).unwrap() >= 4.5);
                    assert!(contrast(&t["--border-control"], &t[bg]).unwrap() >= 3.);
                }
                assert!(contrast(&t["--text-on-accent"], &t["--accent-primary"]).unwrap() >= 4.5);
            }
        }
        for (canvas, surface, primary) in [
            ("#000000", "#ffffff", "#ffff00"),
            ("#ffffff", "#000000", "#110000"),
            ("#ff0000", "#00ff00", "#0000ff"),
        ] {
            let mut theme = presets().remove(0);
            theme.colors.canvas = canvas.into();
            theme.colors.surface = surface.into();
            theme.colors.primary = primary.into();
            for mode in ["dark", "light"] {
                let t = tokens(&theme, mode).unwrap();
                for bg in ["--bg-canvas", "--bg-surface", "--bg-elevated"] {
                    assert!(contrast(&t["--text-primary"], &t[bg]).unwrap() >= 4.5);
                    assert!(contrast(&t["--text-muted"], &t[bg]).unwrap() >= 4.5);
                }
                assert!(contrast(&t["--text-on-accent"], &t["--accent-primary"]).unwrap() >= 4.5);
            }
        }
        assert!((contrast("#ffffff", "#000000").unwrap() - 21.).abs() < 0.001);
        assert!(rgb("#ff00<script>").is_err());
    }
}
