// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti

pub mod components;
pub mod icons;
pub mod pages;
pub mod sidebar;
pub mod theme;
pub mod window;

use crate::ui::icons::IconName;
use std::path::Path;

const SYSTEM_TOKENS_CSS_PATH: &str = "/usr/share/mutara/design-system/tokens.css";

// Compile-time fallback synchronized with `design-system/tokens.json` (used before OS install).
const FALLBACK_MUTARA_TOKENS_CSS: &str = r#"/* Fallback Mutara Design System tokens.css */
@define-color bg_primary #0B0F19;
@define-color bg_surface #111827;
@define-color bg_elevated #182235;
@define-color bg_hover #1E293B;
@define-color bg_active #243247;

@define-color glass_panel alpha(@bg_primary, 0.9);
@define-color glass_floating alpha(@bg_surface, 0.94);

@define-color accent_primary #2563EB;
@define-color accent_primary_hover #3B82F6;
@define-color accent_primary_active #1D4ED8;
@define-color accent_subtle alpha(@accent_primary, 0.18);
@define-color accent_secondary #06B6D4;

@define-color fg_primary #F1F5F9;
@define-color fg_secondary #94A3B8;
@define-color fg_disabled #64748B;
@define-color fg_on_accent #F8FAFC;

@define-color border_subtle #1E293B;
@define-color border_control #334155;
@define-color border_focus #3B82F6;
@define-color border_glass alpha(@fg_secondary, 0.16);

@define-color danger_color #DC2626;
@define-color danger_hover #EF4444;
@define-color success_color #10B981;
@define-color warning_color #D97706;
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageId {
    Dashboard,
    DeviceHealth,
    TaskManager,
    StorageAnalyzer,
    NetworkMonitor,
    StartupManager,
    SystemCare,
    BackupRecovery,
    SystemTuner,
    SoftwareUpdates,
    Settings,
}

impl PageId {
    pub const CORE_MODULES: [PageId; 10] = [
        PageId::Dashboard,
        PageId::DeviceHealth,
        PageId::TaskManager,
        PageId::StorageAnalyzer,
        PageId::NetworkMonitor,
        PageId::StartupManager,
        PageId::SystemCare,
        PageId::BackupRecovery,
        PageId::SystemTuner,
        PageId::SoftwareUpdates,
    ];

    pub const ALL_NAV: [PageId; 11] = [
        PageId::Dashboard,
        PageId::DeviceHealth,
        PageId::TaskManager,
        PageId::StorageAnalyzer,
        PageId::NetworkMonitor,
        PageId::StartupManager,
        PageId::SystemCare,
        PageId::BackupRecovery,
        PageId::SystemTuner,
        PageId::SoftwareUpdates,
        PageId::Settings,
    ];

    pub fn stack_name(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::DeviceHealth => "device-health",
            Self::TaskManager => "task-manager",
            Self::StorageAnalyzer => "storage-analyzer",
            Self::NetworkMonitor => "network-monitor",
            Self::StartupManager => "startup-manager",
            Self::SystemCare => "system-care",
            Self::BackupRecovery => "backup-recovery",
            Self::SystemTuner => "system-tuner",
            Self::SoftwareUpdates => "software-updates",
            Self::Settings => "settings",
        }
    }

    pub fn from_stack_name(name: &str) -> Option<Self> {
        Self::ALL_NAV.into_iter().find(|p| p.stack_name() == name)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::DeviceHealth => "Device Health",
            Self::TaskManager => "Task Manager",
            Self::StorageAnalyzer => "Storage Analyzer",
            Self::NetworkMonitor => "Network Monitor",
            Self::StartupManager => "Startup Manager",
            Self::SystemCare => "System Care",
            Self::BackupRecovery => "Backup & Recovery",
            Self::SystemTuner => "System Tuner",
            Self::SoftwareUpdates => "Software & Updates",
            Self::Settings => "Settings",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Dashboard => IconName::Dashboard,
            Self::DeviceHealth => IconName::MonitorHeart,
            Self::TaskManager => IconName::Memory,
            Self::StorageAnalyzer => IconName::HardDrive,
            Self::NetworkMonitor => IconName::Lan,
            Self::StartupManager => IconName::RocketLaunch,
            Self::SystemCare => IconName::Build,
            Self::BackupRecovery => IconName::Backup,
            Self::SystemTuner => IconName::DeveloperBoard,
            Self::SoftwareUpdates => IconName::Update,
            Self::Settings => IconName::Settings,
        }
    }

    pub fn is_core_module(self) -> bool {
        !matches!(self, Self::Settings)
    }
}

fn load_tokens_css_source() -> String {
    if let Ok(override_path) = std::env::var("MUTARA_TOKENS_CSS") {
        let p = Path::new(override_path.trim());
        if p.is_file() {
            if let Ok(txt) = std::fs::read_to_string(p) {
                if txt.contains("@define-color bg_primary") {
                    return txt;
                }
            }
        }
    }
    let sys_path = Path::new(SYSTEM_TOKENS_CSS_PATH);
    if sys_path.is_file() {
        if let Ok(txt) = std::fs::read_to_string(sys_path) {
            if txt.contains("@define-color bg_primary") {
                return txt;
            }
        }
    }
    FALLBACK_MUTARA_TOKENS_CSS.to_string()
}

pub fn build_combined_stylesheet() -> String {
    let tokens = load_tokens_css_source();
    let app_css = include_str!("../../resources/style.css");
    let mut combined = String::with_capacity(tokens.len() + app_css.len() + 2);
    combined.push_str(&tokens);
    combined.push('\n');
    combined.push_str(app_css);
    combined
}

pub fn load_css_provider() -> gtk4::CssProvider {
    let provider = gtk4::CssProvider::new();
    let combined = build_combined_stylesheet();
    #[allow(deprecated)]
    provider.load_from_data(&combined);
    provider
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::icons::{render_svg_markup, IconName, IconTone};

    #[test]
    fn page_ids_preserve_core_modules_plus_separate_settings_route() {
        assert_eq!(PageId::CORE_MODULES.len(), 10);
        assert!(PageId::CORE_MODULES.iter().all(|p| p.is_core_module()));
        assert!(PageId::CORE_MODULES.contains(&PageId::SoftwareUpdates));
        assert_eq!(PageId::ALL_NAV.len(), 11);
        assert_eq!(PageId::ALL_NAV[10], PageId::Settings);
        assert!(!PageId::Settings.is_core_module());

        for page in PageId::ALL_NAV {
            assert_eq!(PageId::from_stack_name(page.stack_name()), Some(page));
        }
    }

    #[test]
    fn svg_templates_substitute_semantic_hex_colors_cleanly() {
        for icon in IconName::ALL {
            let rendered = render_svg_markup(icon, IconTone::Primary);
            assert!(rendered.contains("<svg"));
            assert!(!rendered.contains("currentColor"));
            assert!(rendered.contains("#3B82F6"));
        }
    }

    #[test]
    fn theme_resolution_enforces_centralized_mutara_dark_slate_identity() {
        use crate::ui::icons::render_svg_markup_for_theme;
        use crate::ui::theme::{
            resolve_theme_from_system_values, resolve_theme_from_system_values_with_hint,
            ResolvedTheme,
        };

        assert_eq!(
            resolve_theme_from_system_values(Some("prefer-dark"), Some("Mutara-Dark"), None),
            ResolvedTheme::Dark
        );
        assert_eq!(
            resolve_theme_from_system_values_with_hint(
                Some("prefer-light"),
                Some("Adwaita"),
                None,
                Some(false)
            ),
            ResolvedTheme::Dark
        );
        assert_eq!(
            resolve_theme_from_system_values(None, None, None),
            ResolvedTheme::Dark
        );

        let dark_refresh = render_svg_markup_for_theme(
            IconName::Refresh,
            IconTone::OnSurface,
            ResolvedTheme::Dark,
        );
        assert!(dark_refresh.contains("#F1F5F9"));
        let combined = build_combined_stylesheet();
        assert!(combined.contains("@define-color bg_primary #0B0F19;"));
        assert!(combined.contains("button.mutara-flat-close"));
    }
}
