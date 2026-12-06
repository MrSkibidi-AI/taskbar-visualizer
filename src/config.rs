//! User configuration, stored as TOML under `%APPDATA%\TaskbarVisualizer`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

const DEFAULT_ACCENT: [u8; 3] = [76, 194, 255];

/// Update feed compiled into the binary. CI sets `TASKBAR_VISUALIZER_UPDATE_URL`
/// to the repository URL so installed builds auto-update without config edits.
pub fn compiled_update_url() -> &'static str {
    option_env!("TASKBAR_VISUALIZER_UPDATE_URL").unwrap_or("")
}

pub const DEFAULT_TOML: &str = r##"# Taskbar Visualizer
# Changes are picked up when you choose "Reload config" from the tray menu
# (or press Ctrl+Alt+R).

# "wave" is the bass-reactive neon waveform with shifting lightning traces.
# "spectrum" is the bass-heavy glowing bar spectrum.
style = "wave"

# Number of spectrum bars. 0 picks a sensible value for the width.
bar_count = 0

# Extra gain applied to the waveform or spectrum, 0.1 - 4.0.
sensitivity = 1.15

# Overall opacity of the visualizer, 0.05 - 1.0.
opacity = 0.90

# "auto" follows the Windows accent colour. You can also use a hex colour,
# for example "#4CC2FF" or "#FF5C8A", or "rainbow" for an RGB gradient. Pick
# one from the tray menu to change it without editing this file.
color = "auto"

# Colours saved from the custom picker. Managed by the tray Colour menu.
custom_colors = []

# Audio output device to visualize. Empty means the Windows default device.
# The tray menu can switch this to any active output device.
audio_device = ""

# Capture a single application instead of the whole desktop mix. Empty means
# the desktop. The tray menu lists apps that currently have audio sessions.
audio_app = ""

# Tallest bar or wave as a fraction of the taskbar height (0.1 - 1.0).
max_height = 0.72

# Thickness of the waveform line (0.5 - 4.0). 1.0 is the normal line.
line_width = 1.0

# false runs across the whole taskbar and fades out behind the icons, tray and
# clock. true keeps the visualizer inside one empty gap, completely clear of
# the icons.
avoid_icons = false

# Draw across the entire taskbar with no cutouts at all, including over the
# icons and tray. Overrides avoid_icons and icon_opacity.
cover_all = false

# How visible the wave is inside the icon/tray cutout when avoid_icons = false.
# 0.0 hides it completely, 1.0 draws it at full strength over the icons.
icon_opacity = 0.0

# Soft glow around the trace. glow_intensity is 0.0 (off) - 2.0 (very strong).
glow = true
glow_intensity = 1.0

# Show a taskbar-height strip at the bottom of the screen when a fullscreen app
# hides the taskbar.
show_in_fullscreen = false

# Force-hide while a fullscreen app or game is in the foreground, even when
# show_in_fullscreen is on.
hide_in_fullscreen = false

# Start Taskbar Visualizer when you sign in to Windows.
launch_on_startup = false

# Velopack auto-update feed. Leave empty to use the URL compiled into the
# installer by CI. Set it to override, for example:
#   update_url = "https://github.com/yourname/taskbar-visualizer"
# Auto-update only works from the installed copy, not the standalone exe.
update_url = ""
auto_update = true

# The straight centre line in wave mode (also the idle shelf in spectrum mode).
idle_line = true

# Small bright caps on top of the bars (spectrum style only).
peaks = true

# Animation rate: 15, 30 or 60, or 0 for the display's native refresh rate.
fps = 60
"##;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[serde(alias = "bars")]
    Spectrum,
    Wave,
}

impl Default for Style {
    fn default() -> Self {
        Self::Wave
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub style: Style,
    pub bar_count: u32,
    pub sensitivity: f32,
    pub opacity: f32,
    pub color: String,
    pub custom_colors: Vec<String>,
    pub audio_device: String,
    pub audio_app: String,
    pub max_height: f32,
    pub line_width: f32,
    pub avoid_icons: bool,
    pub cover_all: bool,
    pub icon_opacity: f32,
    pub glow: bool,
    pub glow_intensity: f32,
    pub show_in_fullscreen: bool,
    pub hide_in_fullscreen: bool,
    pub launch_on_startup: bool,
    pub update_url: String,
    pub auto_update: bool,
    pub idle_line: bool,
    pub peaks: bool,
    pub fps: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            style: Style::Wave,
            bar_count: 0,
            sensitivity: 1.15,
            opacity: 0.90,
            color: "auto".to_string(),
            custom_colors: Vec::new(),
            audio_device: String::new(),
            audio_app: String::new(),
            max_height: 0.72,
            line_width: 1.0,
            avoid_icons: false,
            cover_all: false,
            icon_opacity: 0.0,
            glow: true,
            glow_intensity: 1.0,
            show_in_fullscreen: false,
            hide_in_fullscreen: false,
            launch_on_startup: false,
            update_url: String::new(),
            auto_update: true,
            idle_line: true,
            peaks: true,
            fps: 60,
        }
    }
}

impl Config {
    pub fn sanitize(&mut self) {
        self.bar_count = self.bar_count.min(384);
        self.sensitivity = self.sensitivity.clamp(0.1, 4.0);
        self.opacity = self.opacity.clamp(0.05, 1.0);
        self.max_height = self.max_height.clamp(0.1, 1.0);
        self.line_width = self.line_width.clamp(0.5, 4.0);
        self.icon_opacity = self.icon_opacity.clamp(0.0, 1.0);
        self.glow_intensity = self.glow_intensity.clamp(0.0, 2.0);
        self.fps = if self.fps == 0 {
            0
        } else {
            self.fps.clamp(15, 240)
        };
        if self.color.trim().is_empty() {
            self.color = "auto".to_string();
        }
        self.update_url = self.update_url.trim().to_string();

        let mut custom = Vec::new();
        for value in &self.custom_colors {
            let Some(rgb) = parse_color(value) else {
                continue;
            };
            let normalized = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            if !custom
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(&normalized))
            {
                custom.push(normalized);
            }
            if custom.len() >= 12 {
                break;
            }
        }
        self.custom_colors = custom;
    }

    pub fn accent(&self) -> [u8; 3] {
        parse_color(&self.color).unwrap_or_else(accent_color)
    }

    pub fn rainbow(&self) -> bool {
        self.color.eq_ignore_ascii_case("rainbow") || self.color.eq_ignore_ascii_case("rgb")
    }

    /// The configured feed, falling back to the URL baked in at build time.
    pub fn effective_update_url(&self) -> &str {
        if self.update_url.trim().is_empty() {
            compiled_update_url()
        } else {
            self.update_url.trim()
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("TaskbarVisualizer"))
}

pub fn default_config_path() -> PathBuf {
    data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("config.toml")
}

pub fn load(path: &Path) -> Result<Config> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("could not create {}", parent.display()))?;
        }
        std::fs::write(path, DEFAULT_TOML)
            .with_context(|| format!("could not write {}", path.display()))?;
    }

    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read {}", path.display()))?;
    let mut config: Config =
        toml::from_str(&text).with_context(|| format!("invalid config at {}", path.display()))?;
    config.sanitize();
    Ok(config)
}

/// Updates a single `key = value` line in the config file without disturbing
/// the user's comments and ordering.
pub fn update_setting(path: &Path, key: &str, value: &str) -> Result<()> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut replaced = false;

    for line in &mut lines {
        let trimmed = line.trim_start();
        if trimmed.starts_with(key) {
            let rest = &trimmed[key.len()..];
            if rest.trim_start().starts_with('=') {
                *line = format!("{key} = {value}");
                replaced = true;
                break;
            }
        }
    }

    if !replaced {
        lines.push(format!("{key} = {value}"));
    }

    std::fs::write(path, lines.join("\r\n") + "\r\n")
        .with_context(|| format!("could not write {}", path.display()))?;
    Ok(())
}

pub fn parse_color(value: &str) -> Option<[u8; 3]> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("auto") {
        return None;
    }
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_setting_replaces_and_appends() {
        let path = std::env::temp_dir().join(format!(
            "taskbar-visualizer-test-{}.toml",
            std::process::id()
        ));
        std::fs::write(&path, "# keep this\ncolor = \"auto\"\n").unwrap();

        update_setting(&path, "color", "\"#FF5C8A\"").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# keep this"));
        assert!(text.contains("color = \"#FF5C8A\""));

        update_setting(&path, "audio_device", "\"device-id\"").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("audio_device = \"device-id\""));

        let _ = std::fs::remove_file(path);
    }
}

/// Reads the Windows accent colour from the DWM registry value.
pub fn accent_color() -> [u8; 3] {
    unsafe {
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("ColorizationColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        );
        if status.is_ok() {
            let r = ((value >> 16) & 0xff) as u8;
            let g = ((value >> 8) & 0xff) as u8;
            let b = (value & 0xff) as u8;
            // DWM can report a very dark "auto" colour; keep the bars readable.
            if r as u32 + g as u32 + b as u32 > 80 {
                return [r, g, b];
            }
        }
    }
    DEFAULT_ACCENT
}
