// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti

use crate::config::{load_config, APP_ID, APP_NAME};
use crate::ui::window::build_application_window_with_report;
use crate::ui::PageId;
use gtk4::gdk;
use gtk4::gio::ApplicationFlags;
use gtk4::glib;
use gtk4::prelude::*;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub initial_page: Option<PageId>,
    pub screenshot_out: Option<PathBuf>,
    pub window_size: Option<(i32, i32)>,
    pub maximize: bool,
    pub quit_after_ms: Option<u64>,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            initial_page: None,
            screenshot_out: None,
            window_size: None,
            maximize: false,
            quit_after_ms: None,
        }
    }
}

pub fn parse_launch_options<I, S>(args: I) -> Result<Option<LaunchOptions>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = LaunchOptions::default();
    let mut iter = args.into_iter();
    while let Some(raw_item) = iter.next() {
        let arg = raw_item.as_ref();
        match arg {
            "-h" | "--help" => {
                println!(
                    "{APP_NAME} (mutara-control-center) v{}\n\
                     USAGE:\n  \
                       mutara-control-center [OPTIONS]\n\n\
                     OPTIONS:\n  \
                       --page <slug>              Open directly on module (dashboard, device-health, task-manager,\n                             \
                                                  storage-analyzer, network-monitor, startup-manager, system-care,\n                             \
                                                  backup-recovery, system-tuner, software-updates, settings)\n  \
                       --window-size <WxH>        Set unmaximized window dimensions (e.g. 1120x700 or 900x600)\n  \
                       --no-maximize              Open unmaximized at default or requested window size\n  \
                       --screenshot-out <path>    Render live GTK4 Cairo PNG screenshot and exit 0\n  \
                       --quit-after-ms <ms>       Auto-close window after <ms> milliseconds\n  \
                       -V, --version              Print version\n  \
                       -h, --help                 Print help",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(None);
            }
            "--no-maximize" => opts.maximize = false,
            "--maximize" => opts.maximize = true,
            "--page" => {
                let slug_item = iter
                    .next()
                    .ok_or_else(|| "Missing module slug after --page".to_string())?;
                let slug = slug_item.as_ref().trim();
                let page = PageId::from_stack_name(slug)
                    .ok_or_else(|| format!("Unknown --page '{slug}'"))?;
                opts.initial_page = Some(page);
            }
            "--screenshot-out" => {
                let path_item = iter
                    .next()
                    .ok_or_else(|| "Missing output PNG path after --screenshot-out".to_string())?;
                opts.screenshot_out = Some(PathBuf::from(path_item.as_ref()));
            }
            "--window-size" => {
                let sz_item = iter
                    .next()
                    .ok_or_else(|| "Missing WxH after --window-size".to_string())?;
                let raw_sz = sz_item.as_ref().trim();
                let Some((w_str, h_str)) = raw_sz.split_once('x').or_else(|| raw_sz.split_once('X'))
                else {
                    return Err(format!("Invalid --window-size '{raw_sz}' (expected WxH)"));
                };
                let w = w_str
                    .parse::<i32>()
                    .map_err(|_| format!("Invalid width in --window-size '{raw_sz}'"))?;
                let h = h_str
                    .parse::<i32>()
                    .map_err(|_| format!("Invalid height in --window-size '{raw_sz}'"))?;
                opts.window_size = Some((w.clamp(640, 3840), h.clamp(480, 2160)));
                opts.maximize = false;
            }
            "--quit-after-ms" => {
                let ms_item = iter
                    .next()
                    .ok_or_else(|| "Missing milliseconds after --quit-after-ms".to_string())?;
                let ms = ms_item
                    .as_ref()
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| "Invalid integer for --quit-after-ms".to_string())?;
                opts.quit_after_ms = Some(ms.clamp(150, 60_000));
            }
            other => {
                return Err(format!(
                    "Unknown option '{other}'. Run 'mutara-control-center --help'."
                ));
            }
        }
    }
    Ok(Some(opts))
}

pub fn is_running_as_root(euid: u32) -> bool {
    euid == 0
}

pub fn ensure_application_identity() {
    if glib::prgname().as_deref() != Some(APP_ID) {
        glib::set_prgname(Some(APP_ID));
    }
    if glib::application_name().as_deref() != Some(APP_NAME) {
        glib::set_application_name(APP_NAME);
    }
}

pub fn register_installed_icon_theme_paths() {
    gtk4::Window::set_default_icon_name(APP_ID);

    let Some(display) = gdk::Display::default() else {
        return;
    };
    let icon_theme = gtk4::IconTheme::for_display(&display);

    // Dynamically support custom installation prefixes (<prefix>/bin/mutara-control-center -> <prefix>/share/icons)
    // without hardcoding any developer home path.
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(prefix_dir) = exe_path.parent().and_then(|bin_dir| bin_dir.parent()) {
            let candidate_icons = prefix_dir.join("share").join("icons");
            if candidate_icons.join("hicolor").is_dir() {
                let already_present = icon_theme
                    .search_path()
                    .iter()
                    .any(|p| p == &candidate_icons);
                if !already_present {
                    icon_theme.add_search_path(&candidate_icons);
                }
            }
        }
    }
}

pub fn run() -> glib::ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_launch_options(&raw_args) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => return glib::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            return glib::ExitCode::FAILURE;
        }
    };

    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    if gtk4::minor_version() >= 14 {
        if std::env::var_os("GDK_DISABLE").is_none() {
            std::env::set_var("GDK_DISABLE", "gl,vulkan");
        }
    } else if std::env::var_os("GDK_DEBUG").is_none() {
        std::env::set_var("GDK_DEBUG", "gl-disable");
    }
    if let Some(page) = opts.initial_page {
        std::env::set_var("MUTARA_INITIAL_PAGE", page.stack_name());
    }

    ensure_application_identity();
    let non_unique = opts.screenshot_out.is_some()
        || opts.quit_after_ms.is_some()
        || std::env::var("MUTARA_NON_UNIQUE").ok().as_deref() == Some("1");
    let flags = if non_unique {
        ApplicationFlags::NON_UNIQUE
    } else {
        ApplicationFlags::empty()
    };

    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();

    let opts_activate = opts.clone();
    app.connect_activate(move |app| {
        register_installed_icon_theme_paths();
        if let Some(existing) = app.active_window() {
            existing.present();
            return;
        }
        let report = load_config();
        let win = build_application_window_with_report(app, report);
        if let Some((w, h)) = opts_activate.window_size {
            win.set_width_request(w.min(860));
            win.set_height_request(h.min(560));
            win.set_default_size(w, h);
        } else if opts_activate.maximize {
            win.maximize();
        }
        win.present();

        if let Some(shot_path) = opts_activate.screenshot_out.clone() {
            let gtk_win = win.clone();
            let auto_close = opts_activate.quit_after_ms.is_none();
            let delay_ms = opts_activate
                .quit_after_ms
                .map(|ms| ms.saturating_sub(250).max(300))
                .unwrap_or(1150);
            glib::timeout_add_local(Duration::from_millis(delay_ms), move || {
                if let Some(parent) = shot_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let paintable = gtk4::WidgetPaintable::new(Some(&gtk_win));
                let w = gtk_win.width().max(1) as f64;
                let h = gtk_win.height().max(1) as f64;
                let snap = gtk4::Snapshot::new();
                gtk4::gdk::prelude::PaintableExt::snapshot(&paintable, &snap, w, h);
                if let Some(node) = snap.to_node() {
                    let renderer = gtk4::gsk::CairoRenderer::new();
                    use gtk4::gsk::prelude::GskRendererExt;
                    if renderer.realize(gtk_win.surface().as_ref()).is_ok() {
                        let tex = renderer.render_texture(&node, None);
                        let _ = gtk4::gdk::prelude::TextureExt::save_to_png(&tex, &shot_path);
                        renderer.unrealize();
                    }
                }
                if auto_close {
                    gtk_win.close();
                }
                glib::ControlFlow::Break
            });
        }

        if let Some(ms) = opts_activate.quit_after_ms {
            let gtk_win = win.clone();
            glib::timeout_add_local(Duration::from_millis(ms), move || {
                gtk_win.close();
                glib::ControlFlow::Break
            });
        }
    });

    let prog = std::env::args()
        .next()
        .unwrap_or_else(|| "mutara-control-center".to_string());
    app.run_with_args(&[prog])
}
