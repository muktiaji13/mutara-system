// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Desktop Appearance & Multitasking configuration (~/.config/mutara/desktop-ui.conf),
// symlink-safe atomic persistence, RAM Saver mode resolution, and async style reload.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualStyle {
    Solid,
    Glass,
}

impl VisualStyle {
    pub fn as_conf_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Glass => "glass",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherMode {
    Compact,
    LivePreview,
}

impl SwitcherMode {
    pub fn as_conf_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::LivePreview => "live_preview",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopLayout {
    MutaraTop,
    MacosDock,
}

impl DesktopLayout {
    pub fn as_conf_str(self) -> &'static str {
        match self {
            Self::MutaraTop => "mutara_top",
            Self::MacosDock => "macos_dock",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopUiConfig {
    pub visual_style: VisualStyle,
    pub switcher_mode: SwitcherMode,
    pub touchpad_gestures: bool,
    pub desktop_layout: DesktopLayout,
}

impl Default for DesktopUiConfig {
    fn default() -> Self {
        Self {
            visual_style: VisualStyle::Solid,
            switcher_mode: SwitcherMode::Compact,
            touchpad_gestures: true,
            desktop_layout: DesktopLayout::MutaraTop,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveDesktopUi {
    pub style: VisualStyle,
    pub switcher_mode: SwitcherMode,
    pub desktop_layout: DesktopLayout,
    pub needs_compositing: bool,
    pub ram_saver_active: bool,
}

pub const DEFAULT_GLASS_GTK4_CSS_PATH: &str =
    "/usr/share/mutara/design-system/mutara-glass-gtk4.css";

pub const BUNDLED_MUTARA_PROFILE_SH: &str = include_str!("../packaging/ota-desktop/mutara-profile");

pub const BUNDLED_MUTARA_NOTIFY_GLASS_CSS: &str = r#"/* MutaraOS OS Notification Theme (Frosted Glass) */
window#XfceNotifyWindow,
window#XfceNotifyWindow.background,
window#XfceNotifyWindow.xfce4-notifyd,
#XfceNotifyWindow,
#XfceNotifyWindow.xfce4-notifyd {
  background-color: rgba(24, 36, 58, 0.34);
  background-image: linear-gradient(160deg, rgba(76, 106, 150, 0.46), rgba(24, 36, 58, 0.34) 52%, rgba(15, 23, 42, 0.44));
  color: #F8FAFC;
  border: 1px solid rgba(226, 232, 240, 0.34);
  border-radius: 12px;
  padding: 16px 18px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

#XfceNotifyWindow:hover {
  background-color: rgba(30, 44, 70, 0.42);
  border-color: rgba(241, 245, 249, 0.48);
}

#XfceNotifyWindow label,
#XfceNotifyWindow image {
  color: #F1F5F9;
}

#XfceNotifyWindow label#summary {
  color: #F8FAFC;
  font-weight: 700;
  font-size: 13px;
}

#XfceNotifyWindow label#body {
  color: #CBD5E1;
  font-size: 12px;
}

#XfceNotifyWindow button {
  background-image: none;
  background-color: rgba(241, 245, 249, 0.12);
  color: #F8FAFC;
  border: 1px solid rgba(226, 232, 240, 0.28);
  border-radius: 8px;
  min-height: 28px;
  padding: 2px 12px;
  box-shadow: none;
}

#XfceNotifyWindow button:hover {
  background-color: rgba(59, 130, 246, 0.38);
  border-color: rgba(147, 197, 253, 0.56);
  color: #FFFFFF;
}

#XfceNotifyWindow progressbar {
  min-height: 6px;
  border-radius: 4px;
}

#XfceNotifyWindow progressbar trough {
  background-image: none;
  background-color: rgba(15, 23, 42, 0.46);
  border: 1px solid rgba(226, 232, 240, 0.22);
  border-radius: 4px;
  min-height: 6px;
}

#XfceNotifyWindow progressbar progress {
  background-image: none;
  background-color: #3B82F6;
  border: none;
  border-radius: 4px;
  min-height: 6px;
}
"#;

pub const BUNDLED_MUTARA_NOTIFY_DARK_CSS: &str = r#"/* MutaraOS OS Notification Theme (Solid Slate) */
window#XfceNotifyWindow,
window#XfceNotifyWindow.background,
window#XfceNotifyWindow.xfce4-notifyd,
#XfceNotifyWindow,
#XfceNotifyWindow.xfce4-notifyd {
  background-image: none;
  background-color: #111827;
  color: #F1F5F9;
  border: 1px solid #334155;
  border-radius: 12px;
  padding: 16px 18px;
  box-shadow: none;
}

#XfceNotifyWindow:hover {
  background-color: #182235;
  border-color: #3B82F6;
}

#XfceNotifyWindow label,
#XfceNotifyWindow image {
  color: #F1F5F9;
}

#XfceNotifyWindow label#summary {
  color: #F8FAFC;
  font-weight: 700;
  font-size: 13px;
}

#XfceNotifyWindow label#body {
  color: #94A3B8;
  font-size: 12px;
}

#XfceNotifyWindow button {
  background-image: none;
  background-color: #182235;
  color: #F1F5F9;
  border: 1px solid #334155;
  border-radius: 6px;
  min-height: 28px;
  padding: 2px 12px;
  box-shadow: none;
}

#XfceNotifyWindow button:hover {
  background-color: #2563EB;
  border-color: #3B82F6;
  color: #F8FAFC;
}

#XfceNotifyWindow progressbar {
  min-height: 6px;
  border-radius: 4px;
}

#XfceNotifyWindow progressbar trough {
  background-image: none;
  background-color: #0B0F19;
  border: 1px solid #1E293B;
  border-radius: 4px;
  min-height: 6px;
}

#XfceNotifyWindow progressbar progress {
  background-image: none;
  background-color: #3B82F6;
  border: none;
  border-radius: 4px;
  min-height: 6px;
}
"#;

pub const BUNDLED_MUTARA_GLASS_GTK3_CSS: &str = r#"/* MutaraOS Optional Frosted Glass Overlay (GTK3 / XFCE Shells) */
.xfce4-panel,
.xfce4-panel.background {
  background-color: rgba(24, 36, 58, 0.34);
  background-image: linear-gradient(180deg, rgba(71, 98, 138, 0.44), rgba(15, 23, 42, 0.30));
  border-bottom: 1px solid rgba(226, 232, 240, 0.28);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
}

.xfce4-panel button:hover {
  background-color: rgba(241, 245, 249, 0.12);
  border-color: rgba(226, 232, 240, 0.22);
}

.xfce4-panel menu,
window.popup menu,
menu,
.menu,
.context-menu,
.csd menu,
popover,
popover.background {
  background-color: rgba(17, 24, 39, 0.66);
  border: 1px solid rgba(226, 232, 240, 0.26);
  border-radius: 10px;
}

#whiskermenu-window,
#whiskermenu-window.background {
  background-color: rgba(15, 23, 42, 0.58);
  border: 1px solid rgba(226, 232, 240, 0.28);
  border-radius: 12px;
}

#whiskermenu-window scrolledwindow,
#whiskermenu-window treeview,
#whiskermenu-window iconview,
#whiskermenu-window entry {
  background-color: rgba(24, 34, 53, 0.46);
}

/* MutaraOS OS Notification Theme (Frosted Glass) */
window#XfceNotifyWindow,
window#XfceNotifyWindow.background,
window#XfceNotifyWindow.xfce4-notifyd,
#XfceNotifyWindow,
#XfceNotifyWindow.xfce4-notifyd {
  background-color: rgba(24, 36, 58, 0.34);
  background-image: linear-gradient(160deg, rgba(76, 106, 150, 0.46), rgba(24, 36, 58, 0.34) 52%, rgba(15, 23, 42, 0.44));
  color: #F8FAFC;
  border: 1px solid rgba(226, 232, 240, 0.34);
  border-radius: 12px;
  padding: 16px 18px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

#XfceNotifyWindow:hover {
  background-color: rgba(30, 44, 70, 0.42);
  border-color: rgba(241, 245, 249, 0.48);
}

#XfceNotifyWindow label,
#XfceNotifyWindow image {
  color: #F1F5F9;
}

#XfceNotifyWindow label#summary {
  color: #F8FAFC;
  font-weight: 700;
  font-size: 13px;
}

#XfceNotifyWindow label#body {
  color: #CBD5E1;
  font-size: 12px;
}

#XfceNotifyWindow button {
  background-image: none;
  background-color: rgba(241, 245, 249, 0.12);
  color: #F8FAFC;
  border: 1px solid rgba(226, 232, 240, 0.28);
  border-radius: 8px;
  min-height: 28px;
  padding: 2px 12px;
  box-shadow: none;
}

#XfceNotifyWindow button:hover {
  background-color: rgba(59, 130, 246, 0.38);
  border-color: rgba(147, 197, 253, 0.56);
  color: #FFFFFF;
}

#XfceNotifyWindow progressbar {
  min-height: 6px;
  border-radius: 4px;
}

#XfceNotifyWindow progressbar trough {
  background-image: none;
  background-color: rgba(15, 23, 42, 0.46);
  border: 1px solid rgba(226, 232, 240, 0.22);
  border-radius: 4px;
  min-height: 6px;
}

#XfceNotifyWindow progressbar progress {
  background-image: none;
  background-color: #3B82F6;
  border: none;
  border-radius: 4px;
  min-height: 6px;
}
"#;

pub const BUNDLED_PICOM_GLASS_GLX_CONF: &str = r#"# MutaraOS Frosted Glass Compositor Profile (GLX + Dual-Kawase Blur + 12px Rounded Borders)
backend = "glx";
vsync = true;
glx-no-stencil = true;
glx-no-rebind-pixmap = true;
use-damage = true;

corner-radius = 12;
round-borders = 1;
frame-opacity = 0.74;

rounded-corners-exclude = [
  "window_type = 'dock' && class_g != 'Mutara-dock'",
  "window_type = 'desktop'",
  "class_g = 'Plank'",
  "class_g = 'Mutara-osd'",
  "_NET_WM_STATE@:32a *= '_NET_WM_STATE_FULLSCREEN'"
];

blur: {
  method = "dual_kawase";
  strength = 8;
  background = true;
  background-frame = true;
  background-fixed = true;
};

blur-background-exclude = [
  "window_type = 'desktop'",
  "class_g = 'Plank'",
  "class_g = 'Xfce4-screenshooter'",
  "class_g = 'Mutara-osd'"
];

shadow = true;
shadow-radius = 16;
shadow-opacity = 0.28;
shadow-offset-x = -14;
shadow-offset-y = -10;
shadow-exclude = [
  "window_type = 'dock'",
  "window_type = 'desktop'",
  "window_type = 'notification'",
  "class_g = 'Xfce4-notifyd'",
  "class_g = 'Plank'",
  "class_g = 'Mutara-osd'",
  "_GTK_FRAME_EXTENTS@:c"
];

fading = false;
detect-rounded-corners = true;
detect-client-opacity = true;
detect-transient = true;
wintypes: {
  tooltip = { fade = false; shadow = false; opacity = 0.94; focus = true; full-shadow = false; };
  notification = { fade = false; shadow = false; opacity = 1.0; };
  dock = { shadow = false; clip-shadow-above = true; };
  dnd = { shadow = false; };
  popup_menu = { opacity = 1.0; shadow = true; };
  dropdown_menu = { opacity = 1.0; shadow = true; };
};
"#;

pub const BUNDLED_PICOM_GLASS_XRENDER_CONF: &str = r#"# MutaraOS Frosted Glass Compositor Profile (Safe XRender Software Fallback)
backend = "xrender";
vsync = false;
use-damage = true;

corner-radius = 12;
frame-opacity = 0.82;

rounded-corners-exclude = [
  "window_type = 'dock' && class_g != 'Mutara-dock'",
  "window_type = 'desktop'",
  "class_g = 'Plank'",
  "class_g = 'Mutara-osd'",
  "_NET_WM_STATE@:32a *= '_NET_WM_STATE_FULLSCREEN'"
];

shadow = false;
fading = false;
detect-rounded-corners = true;
detect-client-opacity = true;
detect-transient = true;
"#;

pub const FALLBACK_MUTARA_GLASS_GTK4_CSS: &str = r#"/* MutaraOS Optional Frosted Glass Overlay (GTK4 Native Shells) */
window.mutara-window,
window.mutara-appcenter-window {
  background-color: transparent;
}

.mutara-sidebar {
  background-color: rgba(17, 24, 39, 0.64);
  border-right: 1px solid rgba(148, 163, 184, 0.22);
}

.mc-sidebar {
  background-color: rgba(11, 15, 25, 0.64);
  border-right: 1px solid rgba(148, 163, 184, 0.22);
}

.mc-topbar {
  background-color: rgba(17, 24, 39, 0.68);
  border-bottom: 1px solid rgba(148, 163, 184, 0.22);
}

.mutara-canvas {
  background-color: rgba(11, 15, 25, 0.78);
}

.mc-workspace {
  background-color: rgba(17, 24, 39, 0.78);
}

.surface-card,
.surface-panel,
.st-card,
.st-action-bar {
  background-color: rgba(17, 24, 39, 0.72);
  border-color: rgba(148, 163, 184, 0.22);
}

.mc-card,
.mc-modal-card {
  background-color: rgba(24, 34, 53, 0.72);
  border-color: rgba(148, 163, 184, 0.22);
}

popover.background > contents,
window.dialog,
dialog > box {
  background-color: rgba(17, 24, 39, 0.78);
  border: 1px solid rgba(148, 163, 184, 0.24);
  border-radius: 10px;
}
"#;

fn resolve_xdg_config_mutara_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        let s = xdg.to_string_lossy().trim().to_string();
        if !s.is_empty() {
            return PathBuf::from(s).join("mutara");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let s = home.to_string_lossy().trim().to_string();
        if !s.is_empty() {
            return PathBuf::from(s).join(".config").join("mutara");
        }
    }
    PathBuf::from("/tmp/mutara-config")
}

pub fn desktop_ui_config_path() -> PathBuf {
    if let Ok(ov) = std::env::var("MUTARA_DESKTOP_UI_CONF") {
        let t = ov.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    resolve_xdg_config_mutara_dir().join("desktop-ui.conf")
}

pub fn active_profile_path() -> PathBuf {
    if let Ok(ov) = std::env::var("MUTARA_ACTIVE_PROFILE_FILE") {
        let t = ov.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    resolve_xdg_config_mutara_dir().join("active-profile")
}

pub fn parse_desktop_ui_text(text: &str) -> DesktopUiConfig {
    let mut cfg = DesktopUiConfig::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "visual_style" => {
                cfg.visual_style = if val.eq_ignore_ascii_case("glass") {
                    VisualStyle::Glass
                } else {
                    VisualStyle::Solid
                };
            }
            "switcher_mode" => {
                cfg.switcher_mode = if val.eq_ignore_ascii_case("live_preview") {
                    SwitcherMode::LivePreview
                } else {
                    SwitcherMode::Compact
                };
            }
            "touchpad_gestures" => {
                cfg.touchpad_gestures = !(val.eq_ignore_ascii_case("false")
                    || val == "0"
                    || val.eq_ignore_ascii_case("no"));
            }
            "desktop_layout" => {
                cfg.desktop_layout = if val.eq_ignore_ascii_case("macos_dock") {
                    DesktopLayout::MacosDock
                } else {
                    DesktopLayout::MutaraTop
                };
            }
            _ => {}
        }
    }
    cfg
}

fn open_regular_nofollow_limited(path: &Path, max_bytes: u64) -> Option<String> {
    let mut opts = fs::OpenOptions::new();
    opts.read(true).custom_flags(libc::O_NOFOLLOW);
    let file = opts.open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut buf = String::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_string(&mut buf)
        .ok()?;
    if buf.len() as u64 > max_bytes {
        return None;
    }
    Some(buf)
}

pub fn load_desktop_ui_config_from(path: &Path) -> DesktopUiConfig {
    match open_regular_nofollow_limited(path, 64 * 1024) {
        Some(txt) => parse_desktop_ui_text(&txt),
        None => DesktopUiConfig::default(),
    }
}

pub fn load_desktop_ui_config() -> DesktopUiConfig {
    load_desktop_ui_config_from(&desktop_ui_config_path())
}

pub fn save_desktop_ui_config_atomic(path: &Path, cfg: &DesktopUiConfig) -> Result<(), String> {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Refusing to overwrite symlinked config '{}'",
                path.display()
            ));
        }
    }
    let Some(parent) = path.parent() else {
        return Err("Invalid desktop-ui.conf path without parent directory".to_string());
    };
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating config dir '{}': {e}", parent.display()))?;
    if let Ok(pmeta) = fs::symlink_metadata(parent) {
        if pmeta.file_type().is_symlink() {
            return Err(format!(
                "Refusing to write into symlinked config directory '{}'",
                parent.display()
            ));
        }
    }

    let pid = std::process::id();
    let body = format!(
        "visual_style={}\nswitcher_mode={}\ntouchpad_gestures={}\ndesktop_layout={}\n",
        cfg.visual_style.as_conf_str(),
        cfg.switcher_mode.as_conf_str(),
        if cfg.touchpad_gestures {
            "true"
        } else {
            "false"
        },
        cfg.desktop_layout.as_conf_str()
    );

    let mut tmp_path = None;
    let mut file = None;
    for _ in 0..8 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".desktop-ui.conf.tmp.{pid}.{seq}"));
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&candidate)
        {
            Ok(f) => {
                tmp_path = Some(candidate);
                file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!("Failed opening temp desktop-ui.conf: {e}"));
            }
        }
    }
    let (Some(tmp_path), Some(mut file)) = (tmp_path, file) else {
        return Err("Exhausted temporary file names saving desktop-ui.conf".to_string());
    };

    if let Err(e) = (|| -> Result<(), String> {
        file.write_all(body.as_bytes())
            .map_err(|e| format!("Failed writing temp desktop-ui.conf: {e}"))?;
        let _ = file.set_permissions(fs::Permissions::from_mode(0o644));
        file.sync_all()
            .map_err(|e| format!("Failed syncing temp desktop-ui.conf: {e}"))?;
        Ok(())
    })() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(file);

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed persisting desktop-ui.conf atomically: {e}"));
    }
    Ok(())
}

pub fn read_active_profile_name(path: &Path) -> String {
    let Some(txt) = open_regular_nofollow_limited(path, 4096) else {
        return "daily".to_string();
    };
    let trimmed = txt.lines().next().unwrap_or("").trim();
    if trimmed.is_empty() {
        "daily".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn is_macos_pack_installed() -> bool {
    if let Ok(ov) = std::env::var("MUTARA_MACOS_PACK_INSTALLED") {
        let t = ov.trim();
        if t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes") {
            return true;
        }
        if t == "0" || t.eq_ignore_ascii_case("false") || t.eq_ignore_ascii_case("no") {
            return false;
        }
    }
    if let Ok(plank_ov) = std::env::var("MUTARA_PLANK_BIN") {
        let t = plank_ov.trim();
        if !t.is_empty() {
            return Path::new(t).is_file();
        }
    }
    Path::new("/var/lib/mutara/themes/macos-glass.stamp").is_file()
        || Path::new("/usr/bin/plank").is_file()
}

pub fn resolve_effective_desktop_ui_with_pack(
    cfg: &DesktopUiConfig,
    active_profile: &str,
    macos_pack_installed: bool,
) -> EffectiveDesktopUi {
    let ram_saver = active_profile.trim().eq_ignore_ascii_case("ram-saver");
    let desktop_layout = if cfg.desktop_layout == DesktopLayout::MacosDock && macos_pack_installed {
        DesktopLayout::MacosDock
    } else {
        DesktopLayout::MutaraTop
    };
    if ram_saver {
        EffectiveDesktopUi {
            style: VisualStyle::Solid,
            switcher_mode: SwitcherMode::Compact,
            desktop_layout,
            needs_compositing: false,
            ram_saver_active: true,
        }
    } else {
        EffectiveDesktopUi {
            style: cfg.visual_style,
            switcher_mode: cfg.switcher_mode,
            desktop_layout,
            needs_compositing: cfg.visual_style == VisualStyle::Glass
                || cfg.switcher_mode == SwitcherMode::LivePreview,
            ram_saver_active: false,
        }
    }
}

pub fn resolve_effective_desktop_ui(
    cfg: &DesktopUiConfig,
    active_profile: &str,
) -> EffectiveDesktopUi {
    resolve_effective_desktop_ui_with_pack(cfg, active_profile, is_macos_pack_installed())
}

pub fn load_effective_desktop_ui() -> (DesktopUiConfig, EffectiveDesktopUi) {
    let cfg = load_desktop_ui_config();
    let prof = read_active_profile_name(&active_profile_path());
    let eff = resolve_effective_desktop_ui(&cfg, &prof);
    (cfg, eff)
}

pub fn resolve_glass_gtk4_css_source() -> String {
    if let Ok(ov) = std::env::var("MUTARA_GLASS_GTK4_CSS") {
        let p = Path::new(ov.trim());
        if p.is_file() {
            if let Ok(txt) = fs::read_to_string(p) {
                if !txt.trim().is_empty() {
                    return txt;
                }
            }
        }
    }
    if let Some(data_dir) = std::env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(data_dir)
            .join("mutara")
            .join("design-system")
            .join("mutara-glass-gtk4.css");
        if p.is_file() {
            if let Ok(txt) = fs::read_to_string(&p) {
                if !txt.trim().is_empty() {
                    return txt;
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("mutara")
            .join("design-system")
            .join("mutara-glass-gtk4.css");
        if p.is_file() {
            if let Ok(txt) = fs::read_to_string(&p) {
                if !txt.trim().is_empty() {
                    return txt;
                }
            }
        }
    }
    let sys = Path::new(DEFAULT_GLASS_GTK4_CSS_PATH);
    if sys.is_file() {
        if let Ok(txt) = fs::read_to_string(sys) {
            if !txt.trim().is_empty() {
                return txt;
            }
        }
    }
    FALLBACK_MUTARA_GLASS_GTK4_CSS.to_string()
}

fn write_regular_atomic_nofollow_mode(
    path: &Path,
    contents: &str,
    mode: u32,
) -> Result<(), String> {
    static OTA_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Refusing to overwrite symlinked theme asset '{}'",
                path.display()
            ));
        }
    }
    let Some(parent) = path.parent() else {
        return Err("Invalid theme asset path without parent directory".to_string());
    };
    let mut cur = PathBuf::new();
    for comp in parent.components() {
        cur.push(comp);
        if let Ok(cmeta) = fs::symlink_metadata(&cur) {
            if cmeta.file_type().is_symlink() {
                return Err(format!(
                    "Refusing to traverse symlinked theme directory '{}'",
                    cur.display()
                ));
            }
        }
    }
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating theme dir '{}': {e}", parent.display()))?;
    if let Ok(pmeta) = fs::symlink_metadata(parent) {
        if pmeta.file_type().is_symlink() {
            return Err(format!(
                "Refusing to write into symlinked theme directory '{}'",
                parent.display()
            ));
        }
    }

    if let Some(existing) = open_regular_nofollow_limited(path, 256 * 1024) {
        let mode_ok = fs::symlink_metadata(path)
            .map(|m| (m.permissions().mode() & 0o777) == mode)
            .unwrap_or(false);
        if existing == contents && mode_ok {
            return Ok(());
        }
    }

    let pid = std::process::id();
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("asset");
    let mut tmp_path = None;
    let mut file = None;
    for _ in 0..8 {
        let seq = OTA_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{fname}.tmp.{pid}.{seq}"));
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&candidate)
        {
            Ok(f) => {
                tmp_path = Some(candidate);
                file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Failed opening temp theme asset: {e}")),
        }
    }
    let (Some(tmp_path), Some(mut file)) = (tmp_path, file) else {
        return Err("Exhausted temp file names syncing theme asset".to_string());
    };

    if let Err(e) = (|| -> Result<(), String> {
        file.write_all(contents.as_bytes())
            .map_err(|e| format!("Failed writing temp theme asset: {e}"))?;
        let _ = file.set_permissions(fs::Permissions::from_mode(mode));
        file.sync_all()
            .map_err(|e| format!("Failed syncing temp theme asset: {e}"))?;
        Ok(())
    })() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(file);

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed persisting theme asset atomically: {e}"));
    }
    Ok(())
}

fn write_regular_atomic_nofollow(path: &Path, contents: &str) -> Result<(), String> {
    write_regular_atomic_nofollow_mode(path, contents, 0o644)
}

pub fn sync_user_desktop_theme_assets_to(
    design_dir: &Path,
    themes_dir: &Path,
    mutara_cfg_dir: &Path,
) -> Result<(), String> {
    write_regular_atomic_nofollow(
        &design_dir.join("mutara-glass-gtk3.css"),
        BUNDLED_MUTARA_GLASS_GTK3_CSS,
    )?;
    write_regular_atomic_nofollow(
        &design_dir.join("mutara-glass-gtk4.css"),
        FALLBACK_MUTARA_GLASS_GTK4_CSS,
    )?;
    write_regular_atomic_nofollow(
        &design_dir.join("mutara-notify-glass.css"),
        BUNDLED_MUTARA_NOTIFY_GLASS_CSS,
    )?;
    write_regular_atomic_nofollow(
        &design_dir.join("mutara-notify-dark.css"),
        BUNDLED_MUTARA_NOTIFY_DARK_CSS,
    )?;
    write_regular_atomic_nofollow(
        &themes_dir
            .join("Mutara-Glass")
            .join("xfce-notify-4.0")
            .join("gtk.css"),
        BUNDLED_MUTARA_NOTIFY_GLASS_CSS,
    )?;
    write_regular_atomic_nofollow(
        &themes_dir
            .join("Mutara-Dark")
            .join("xfce-notify-4.0")
            .join("gtk.css"),
        BUNDLED_MUTARA_NOTIFY_DARK_CSS,
    )?;
    write_regular_atomic_nofollow(
        &mutara_cfg_dir.join("picom-glass-glx.conf"),
        BUNDLED_PICOM_GLASS_GLX_CONF,
    )?;
    write_regular_atomic_nofollow(
        &mutara_cfg_dir.join("picom-glass-xrender.conf"),
        BUNDLED_PICOM_GLASS_XRENDER_CONF,
    )?;
    Ok(())
}

pub fn sync_user_desktop_theme_assets() -> Result<(), String> {
    if std::env::var("MUTARA_SKIP_AUTO_THEME_SYNC")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || std::env::var_os("MUTARA_OSD_BIN").is_some()
        || std::env::var_os("MUTARA_DESKTOP_UI_CONF").is_some()
    {
        return Ok(());
    }
    let home_dir = std::env::var_os("HOME").and_then(|h| {
        let s = h.to_string_lossy().trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(PathBuf::from(s))
        }
    });
    let data_base = if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        let s = xdg.to_string_lossy().trim().to_string();
        if !s.is_empty() {
            Some(PathBuf::from(s))
        } else {
            None
        }
    } else {
        None
    }
    .or_else(|| home_dir.as_ref().map(|h| h.join(".local").join("share")));

    let Some(data_base) = data_base else {
        return Ok(());
    };
    let design_dir = data_base.join("mutara").join("design-system");
    let themes_dir = data_base.join("themes");
    let mutara_cfg_dir = resolve_xdg_config_mutara_dir();
    sync_user_desktop_theme_assets_to(&design_dir, &themes_dir, &mutara_cfg_dir)?;
    if let Some(h) = home_dir {
        let user_prof = h.join(".local").join("bin").join("mutara-profile");
        let _ = write_regular_atomic_nofollow_mode(&user_prof, BUNDLED_MUTARA_PROFILE_SH, 0o755);
    }
    Ok(())
}

fn resolve_mutara_osd_binary(override_bin: Option<&Path>) -> PathBuf {
    if let Some(p) = override_bin {
        return p.to_path_buf();
    }
    if let Ok(ov) = std::env::var("MUTARA_OSD_BIN") {
        let t = ov.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home)
            .join(".local")
            .join("bin")
            .join("mutara-osd");
        if local.is_file() {
            return local;
        }
    }
    let usr = PathBuf::from("/usr/bin/mutara-osd");
    if usr.is_file() {
        return usr;
    }
    PathBuf::from("mutara-osd")
}

struct ApplyWorkerState {
    pending_bin: Option<PathBuf>,
    worker_running: bool,
}

fn apply_worker_hub() -> &'static (Mutex<ApplyWorkerState>, Condvar) {
    static HUB: OnceLock<(Mutex<ApplyWorkerState>, Condvar)> = OnceLock::new();
    HUB.get_or_init(|| {
        (
            Mutex::new(ApplyWorkerState {
                pending_bin: None,
                worker_running: false,
            }),
            Condvar::new(),
        )
    })
}

pub fn trigger_apply_desktop_style_async(override_bin: Option<&Path>) {
    let allow_fallback_profile = override_bin.is_none()
        && std::env::var_os("MUTARA_OSD_BIN").is_none()
        && std::env::var_os("MUTARA_DESKTOP_UI_CONF").is_none();
    let bin = resolve_mutara_osd_binary(override_bin);
    let (lock, cvar) = apply_worker_hub();
    let Ok(mut st) = lock.lock() else {
        return;
    };
    st.pending_bin = Some(bin);
    if st.worker_running {
        cvar.notify_one();
        return;
    }
    st.worker_running = true;
    let spawn_res = std::thread::Builder::new()
        .name("mutara-apply-ui".to_string())
        .spawn(move || {
            let (lock, cvar) = apply_worker_hub();
            loop {
                let next_bin = {
                    let Ok(mut st) = lock.lock() else {
                        return;
                    };
                    if let Some(b) = st.pending_bin.take() {
                        b
                    } else {
                        st.worker_running = false;
                        cvar.notify_all();
                        return;
                    }
                };
                if allow_fallback_profile {
                    let _ = sync_user_desktop_theme_assets();
                }
                let osd_ok = Command::new(&next_bin)
                    .arg("--apply-desktop-style")
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if allow_fallback_profile && !osd_ok {
                    let prof = Path::new("/usr/local/bin/mutara-profile");
                    if prof.is_file() {
                        let _ = Command::new(prof).arg("sync-ui").status();
                    }
                }
            }
        });
    if spawn_res.is_err() {
        st.worker_running = false;
        st.pending_bin = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn config_roundtrip_symlink_guard_and_ram_saver_resolution() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sb = std::env::temp_dir().join(format!("mutara-cfg-desktop-{nanos}"));
        fs::create_dir_all(&sb).unwrap();

        let p = sb.join("desktop-ui.conf");
        assert_eq!(load_desktop_ui_config_from(&p), DesktopUiConfig::default());

        let cfg = DesktopUiConfig {
            visual_style: VisualStyle::Glass,
            switcher_mode: SwitcherMode::LivePreview,
            touchpad_gestures: false,
            desktop_layout: DesktopLayout::MacosDock,
        };
        save_desktop_ui_config_atomic(&p, &cfg).unwrap();
        assert_eq!(load_desktop_ui_config_from(&p), cfg);

        let sym = sb.join("sym-ui.conf");
        symlink(&p, &sym).unwrap();
        assert!(save_desktop_ui_config_atomic(&sym, &cfg).is_err());
        assert_eq!(
            load_desktop_ui_config_from(&sym),
            DesktopUiConfig::default()
        );

        let eff_no_plank = resolve_effective_desktop_ui_with_pack(&cfg, "daily", false);
        assert_eq!(eff_no_plank.desktop_layout, DesktopLayout::MutaraTop);

        let eff_daily = resolve_effective_desktop_ui_with_pack(&cfg, "daily", true);
        assert_eq!(eff_daily.style, VisualStyle::Glass);
        assert_eq!(eff_daily.switcher_mode, SwitcherMode::LivePreview);
        assert_eq!(eff_daily.desktop_layout, DesktopLayout::MacosDock);
        assert!(eff_daily.needs_compositing);
        assert!(!eff_daily.ram_saver_active);

        let solid_live = DesktopUiConfig {
            visual_style: VisualStyle::Solid,
            switcher_mode: SwitcherMode::LivePreview,
            touchpad_gestures: true,
            desktop_layout: DesktopLayout::MutaraTop,
        };
        let eff_solid_live = resolve_effective_desktop_ui(&solid_live, "daily");
        assert_eq!(eff_solid_live.style, VisualStyle::Solid);
        assert_eq!(eff_solid_live.switcher_mode, SwitcherMode::LivePreview);
        assert!(eff_solid_live.needs_compositing);

        let eff_default = resolve_effective_desktop_ui(&DesktopUiConfig::default(), "daily");
        assert!(!eff_default.needs_compositing);

        let eff_rs = resolve_effective_desktop_ui(&cfg, "ram-saver");
        assert_eq!(eff_rs.style, VisualStyle::Solid);
        assert_eq!(eff_rs.switcher_mode, SwitcherMode::Compact);
        assert!(!eff_rs.needs_compositing);
        assert!(eff_rs.ram_saver_active);

        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn ota_user_desktop_theme_sync_materializes_frosted_glass_notifyd_and_picom_assets() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sb = std::env::temp_dir().join(format!("mutara-ota-theme-{nanos}"));
        let design_dir = sb.join("share/mutara/design-system");
        let themes_dir = sb.join("share/themes");
        let mutara_cfg_dir = sb.join("config/mutara");

        sync_user_desktop_theme_assets_to(&design_dir, &themes_dir, &mutara_cfg_dir)
            .expect("OTA theme asset sync should succeed");

        let glass_notify =
            fs::read_to_string(themes_dir.join("Mutara-Glass/xfce-notify-4.0/gtk.css"))
                .expect("Mutara-Glass notifyd CSS written");
        assert!(glass_notify.contains("window#XfceNotifyWindow"));
        assert!(glass_notify.contains("#XfceNotifyWindow.xfce4-notifyd"));
        assert!(glass_notify.contains(
            "linear-gradient(160deg, rgba(76, 106, 150, 0.46), rgba(24, 36, 58, 0.34) 52%, rgba(15, 23, 42, 0.44))"
        ));

        let dark_notify =
            fs::read_to_string(themes_dir.join("Mutara-Dark/xfce-notify-4.0/gtk.css"))
                .expect("Mutara-Dark notifyd CSS written");
        assert!(dark_notify.contains("background-color: #111827;"));

        let glass_gtk3 = fs::read_to_string(design_dir.join("mutara-glass-gtk3.css"))
            .expect("mutara-glass-gtk3.css written");
        assert!(glass_gtk3.contains("#XfceNotifyWindow.xfce4-notifyd"));
        assert!(design_dir.join("mutara-glass-gtk4.css").is_file());
        assert!(design_dir.join("mutara-notify-glass.css").is_file());
        assert!(design_dir.join("mutara-notify-dark.css").is_file());

        let picom_glx = fs::read_to_string(mutara_cfg_dir.join("picom-glass-glx.conf"))
            .expect("picom-glass-glx.conf written");
        assert!(
            picom_glx.contains("notification = { fade = false; shadow = false; opacity = 1.0; };")
        );
        assert!(picom_glx.contains("strength = 8;"));

        // Symlink guard: must refuse overwriting a symlinked destination file
        let victim = sb.join("victim.txt");
        fs::write(&victim, "DO_NOT_TOUCH").unwrap();
        let target_css = themes_dir.join("Mutara-Glass/xfce-notify-4.0/gtk.css");
        fs::remove_file(&target_css).unwrap();
        symlink(&victim, &target_css).unwrap();
        assert!(
            sync_user_desktop_theme_assets_to(&design_dir, &themes_dir, &mutara_cfg_dir).is_err()
        );
        assert_eq!(fs::read_to_string(&victim).unwrap(), "DO_NOT_TOUCH");

        let _ = fs::remove_dir_all(&sb);
    }
}
