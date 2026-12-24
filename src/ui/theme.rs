// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Centralized Mutara Master Design System Theme Engine (v0.2.0 Dark-only Slate identity).

use crate::config::ThemePreference;
use crate::config_desktop::{
    active_profile_path, load_desktop_ui_config, read_active_profile_name,
    resolve_effective_desktop_ui, resolve_glass_gtk4_css_source, sync_user_desktop_theme_assets,
    VisualStyle,
};
use crate::ui::icons::apply_resolved_theme_to_icons;
use crate::ui::load_css_provider;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolvedTheme {
    Dark,
}

impl ResolvedTheme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark (Mutara Slate)",
        }
    }
}

pub fn resolve_theme_from_system_values(
    _color_scheme: Option<&str>,
    _gtk_theme: Option<&str>,
    _env_gtk_theme: Option<&str>,
) -> ResolvedTheme {
    ResolvedTheme::Dark
}

pub fn resolve_theme_from_system_values_with_hint(
    _color_scheme: Option<&str>,
    _gtk_theme: Option<&str>,
    _env_gtk_theme: Option<&str>,
    _gtk_prefers_dark: Option<bool>,
) -> ResolvedTheme {
    ResolvedTheme::Dark
}

pub fn resolve_theme_preference(_pref: ThemePreference) -> ResolvedTheme {
    ResolvedTheme::Dark
}

type ThemeListenerFn = Rc<dyn Fn(ResolvedTheme)>;

struct ThemeRuntimeState {
    base_css_installed: bool,
    glass_provider: Option<gtk4::CssProvider>,
    glass_active: bool,
    preference: ThemePreference,
    resolved: ResolvedTheme,
}

thread_local! {
    static THEME_STATE: RefCell<ThemeRuntimeState> = const {
        RefCell::new(ThemeRuntimeState {
            base_css_installed: false,
            glass_provider: None,
            glass_active: false,
            preference: ThemePreference::Dark,
            resolved: ResolvedTheme::Dark,
        })
    };
    static THEME_APPLIED_ONCE: Cell<bool> = const { Cell::new(false) };
    static THEME_LISTENERS: RefCell<HashMap<u64, ThemeListenerFn>> =
        RefCell::new(HashMap::new());
}

pub struct ThemeListenerGuard(u64);

impl Drop for ThemeListenerGuard {
    fn drop(&mut self) {
        THEME_LISTENERS.with(|map| {
            map.borrow_mut().remove(&self.0);
        });
    }
}

pub fn current_theme_preference() -> ThemePreference {
    THEME_STATE.with(|st| st.borrow().preference)
}

pub fn current_resolved_theme() -> ResolvedTheme {
    THEME_STATE.with(|st| st.borrow().resolved)
}

pub fn register_theme_listener(cb: ThemeListenerFn) -> ThemeListenerGuard {
    static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);
    let id = NEXT_LISTENER_ID.fetch_add(1, Ordering::Relaxed);
    THEME_LISTENERS.with(|map| {
        map.borrow_mut().insert(id, cb);
    });
    ThemeListenerGuard(id)
}

fn apply_gtk_settings_color_scheme(gtk_settings: &gtk4::Settings) {
    if let Some(pspec) = gtk_settings.find_property("gtk-interface-color-scheme") {
        if pspec.flags().contains(glib::ParamFlags::WRITABLE) {
            if let Some(enum_class) = glib::EnumClass::with_type(pspec.value_type()) {
                if let Some(val) = enum_class.to_value_by_nick("dark") {
                    gtk_settings.set_property_from_value("gtk-interface-color-scheme", &val);
                    return;
                }
            }
        }
    }
    gtk_settings.set_gtk_application_prefer_dark_theme(true);
}

pub fn is_glass_css_active_for_test() -> bool {
    THEME_STATE.with(|st| st.borrow().glass_active)
}

pub fn reload_desktop_glass_css() -> bool {
    let _ = sync_user_desktop_theme_assets();
    let cfg = load_desktop_ui_config();
    let prof = read_active_profile_name(&active_profile_path());
    let eff = resolve_effective_desktop_ui(&cfg, &prof);
    let enable_glass = eff.style == VisualStyle::Glass;
    let display_opt = gdk::Display::default();

    THEME_STATE.with(|st_cell| {
        let mut st = st_cell.borrow_mut();
        st.glass_active = enable_glass;
        if let Some(display) = &display_opt {
            let provider = st.glass_provider.get_or_insert_with(|| {
                let p = gtk4::CssProvider::new();
                gtk4::style_context_add_provider_for_display(
                    display,
                    &p,
                    gtk4::STYLE_PROVIDER_PRIORITY_USER + 2,
                );
                p
            });
            let css = if enable_glass {
                resolve_glass_gtk4_css_source()
            } else {
                String::new()
            };
            #[allow(deprecated)]
            provider.load_from_data(&css);
        }
    });

    enable_glass
}

pub fn apply_theme_preference(_pref: ThemePreference) -> ResolvedTheme {
    let next_resolved = ResolvedTheme::Dark;
    let display_opt = gdk::Display::default();
    let mut resolved_changed = false;

    THEME_STATE.with(|st_cell| {
        let mut st = st_cell.borrow_mut();
        let first_run = !THEME_APPLIED_ONCE.get();
        resolved_changed = first_run || st.resolved != next_resolved;
        st.preference = ThemePreference::Dark;
        st.resolved = next_resolved;

        if let Some(display) = &display_opt {
            if !st.base_css_installed {
                let base_provider = load_css_provider();
                gtk4::style_context_add_provider_for_display(
                    display,
                    &base_provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
                );
                st.base_css_installed = true;
                resolved_changed = true;
            }

            if resolved_changed {
                if let Some(gtk_settings) = gtk4::Settings::default() {
                    apply_gtk_settings_color_scheme(&gtk_settings);
                }
            }
        }
        THEME_APPLIED_ONCE.set(true);
    });

    let _ = reload_desktop_glass_css();

    if resolved_changed {
        apply_resolved_theme_to_icons(next_resolved);
        let listeners: Vec<ThemeListenerFn> =
            THEME_LISTENERS.with(|map| map.borrow().values().cloned().collect());
        for cb in listeners {
            cb(next_resolved);
        }
    }

    next_resolved
}
