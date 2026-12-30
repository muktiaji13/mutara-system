// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// This file is part of Mutara Control Center (org.mutara.ControlCenter).
// Licensed under the GNU General Public License v3.0 or later; see LICENSE.

use mutara_control_center::app::{is_running_as_root, run};
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V")
    {
        println!("mutara-control-center {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    // SAFETY: `geteuid` is an async-signal-safe POSIX syscall taking no arguments.
    let euid = unsafe { libc::geteuid() };
    if is_running_as_root(euid) {
        eprintln!(
            "Error: Mutara Control Center must not be run directly as root. Launch as a standard desktop user."
        );
        return ExitCode::FAILURE;
    }

    let code = run();
    if code == gtk4::glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use mutara_control_center::config::{APP_ID, APP_NAME, DEVELOPER, DEVELOPER_DOMAIN};

    #[test]
    fn cargo_and_application_metadata_are_consistent() {
        assert_eq!(env!("CARGO_PKG_NAME"), "mutara-control-center");
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.5.0");
        assert_eq!(env!("CARGO_PKG_LICENSE"), "GPL-3.0-or-later");
        assert_eq!(
            env!("CARGO_PKG_AUTHORS"),
            "Mukti <theyogapratama87@gmail.com>"
        );
        assert_eq!(APP_NAME, "Mutara Control Center");
        assert_eq!(APP_ID, "org.mutara.ControlCenter");
        assert_eq!(DEVELOPER, "Mukti");
        assert_eq!(DEVELOPER_DOMAIN, "github.com/muktiaji13");
    }

    #[test]
    fn license_file_contains_complete_official_gplv3_and_mukti_copyright() {
        let license = include_str!("../LICENSE");
        let normalized = license.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(normalized.contains("GNU GENERAL PUBLIC LICENSE Version 3, 29 June 2007"));
        assert!(normalized.contains("END OF TERMS AND CONDITIONS"));
        assert!(normalized.contains("Copyright (C) 2026 Mukti"));
        assert!(normalized
            .contains("either version 3 of the License, or (at your option) any later version"));
    }

    #[test]
    fn debian_and_desktop_metadata_match_project_identity() {
        let control = include_str!("../packaging/debian/control");
        assert!(control.contains("Package: mutara-control-center"));
        assert!(control.contains("Maintainer: Mukti <theyogapratama87@gmail.com>"));
        assert!(control.contains("Homepage: https://github.com/muktiaji13/mutara-system"));
        assert!(control.contains(
            "Recommends: desktop-file-utils, xdg-desktop-portal-gtk | xdg-desktop-portal, gsettings-desktop-schemas"
        ));

        let copyright = include_str!("../packaging/debian/copyright");
        assert!(copyright.contains("Copyright: 2026 Mukti"));
        assert!(copyright.contains("License: GPL-3.0+"));

        let desktop = include_str!("../resources/desktop/org.mutara.ControlCenter.desktop");
        assert!(desktop.contains("Name=Mutara Control Center"));
        assert!(desktop.contains("Icon=org.mutara.ControlCenter"));
        assert!(desktop.contains("StartupWMClass=org.mutara.ControlCenter"));
        assert!(desktop.contains("Terminal=false"));

        let deb_desktop = include_str!("../packaging/debian/org.mutara.ControlCenter.desktop");
        assert_eq!(desktop, deb_desktop);
    }

    #[test]
    fn cli_launch_options_parse_page_window_size_and_screenshot() {
        use mutara_control_center::app::parse_launch_options;
        use mutara_control_center::ui::PageId;

        let parsed = parse_launch_options([
            "--page",
            "task-manager",
            "--window-size",
            "900x600",
            "--screenshot-out",
            "/tmp/v020-cc-tm.png",
        ])
        .expect("valid flags")
        .expect("non-help launch options");
        assert_eq!(parsed.initial_page, Some(PageId::TaskManager));
        assert_eq!(parsed.window_size, Some((900, 600)));
        assert!(!parsed.maximize);
        assert_eq!(
            parsed.screenshot_out.as_deref(),
            Some(std::path::Path::new("/tmp/v020-cc-tm.png"))
        );
        assert!(parse_launch_options(["--page", "unknown-module"]).is_err());
        let sw = parse_launch_options(["--page", "software-updates"])
            .expect("software-updates valid")
            .expect("non-help");
        assert_eq!(sw.initial_page, Some(PageId::SoftwareUpdates));
    }

    #[test]
    fn cli_launch_options_default_to_unmaximized_spec_window_geometry() {
        use mutara_control_center::app::parse_launch_options;

        let def = parse_launch_options(std::iter::empty::<&str>())
            .expect("empty args valid")
            .expect("default launch options");
        assert!(
            !def.maximize,
            "Default desktop launch must open at 1120x700 Spec geometry, not forced maximize"
        );
        let explicit_max = parse_launch_options(["--maximize"])
            .expect("--maximize valid")
            .expect("explicit maximize");
        assert!(explicit_max.maximize);
    }
}
