// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Persistent 176px Mutara Control Center Left Sidebar (v0.2.0 Master Design System).

use crate::system::host::HostSummary;
use crate::ui::icons::{icon_image, set_icon_tone, IconTone};
use crate::ui::PageId;
use gtk4::prelude::*;
use std::rc::Rc;

struct NavEntryWidgets {
    page: PageId,
    button: gtk4::Button,
    icon: gtk4::Image,
}

#[derive(Clone)]
pub struct SidebarView {
    root: gtk4::Box,
    entries: Rc<Vec<NavEntryWidgets>>,
}

impl SidebarView {
    pub fn new(host: &HostSummary, on_select: impl Fn(PageId) + 'static) -> Self {
        let on_select = Rc::new(on_select);

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        root.add_css_class("mutara-sidebar");
        root.set_width_request(176);
        root.set_hexpand(false);
        root.set_vexpand(true);

        let header_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let section_lbl = gtk4::Label::new(Some("MUTARA SYSTEM"));
        section_lbl.add_css_class("sidebar-section-header");
        section_lbl.set_halign(gtk4::Align::Start);
        let subtitle_lbl = gtk4::Label::new(Some("Control Center"));
        subtitle_lbl.add_css_class("sidebar-subtitle");
        subtitle_lbl.set_halign(gtk4::Align::Start);
        header_box.append(&section_lbl);
        header_box.append(&subtitle_lbl);
        root.append(&header_box);

        let nav_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        let mut entries = Vec::with_capacity(PageId::ALL_NAV.len());

        for page in PageId::CORE_MODULES {
            let entry = build_nav_button(page, &on_select);
            nav_box.append(&entry.button);
            entries.push(entry);
        }

        let nav_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_height(false)
            .propagate_natural_width(false)
            .vexpand(true)
            .hexpand(false)
            .child(&nav_box)
            .build();
        root.append(&nav_scroll);

        let settings_wrap = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        settings_wrap.add_css_class("sidebar-nav-separator");
        let settings_entry = build_nav_button(PageId::Settings, &on_select);
        settings_wrap.append(&settings_entry.button);
        root.append(&settings_wrap);
        entries.push(settings_entry);

        let footer = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        footer.add_css_class("sidebar-footer");

        let host_lbl = gtk4::Label::new(Some(&host.hostname));
        host_lbl.add_css_class("mono-sm");
        host_lbl.set_halign(gtk4::Align::Start);
        host_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        host_lbl.set_max_width_chars(18);

        let os_lbl = gtk4::Label::new(Some(&host.os_pretty_name));
        os_lbl.add_css_class("label-sm-muted");
        os_lbl.set_halign(gtk4::Align::Start);
        os_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        os_lbl.set_max_width_chars(20);

        let kernel_lbl = gtk4::Label::new(Some(&format!("Linux {}", host.kernel_release)));
        kernel_lbl.add_css_class("mono-xs-muted");
        kernel_lbl.set_halign(gtk4::Align::Start);
        kernel_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        kernel_lbl.set_max_width_chars(18);

        footer.append(&host_lbl);
        footer.append(&os_lbl);
        footer.append(&kernel_lbl);
        root.append(&footer);

        let view = Self {
            root,
            entries: Rc::new(entries),
        };
        view.set_active(PageId::Dashboard);
        view
    }

    pub fn widget(&self) -> &gtk4::Box {
        &self.root
    }

    pub fn set_active(&self, active: PageId) {
        for entry in self.entries.iter() {
            if entry.page == active {
                entry.button.add_css_class("active");
                set_icon_tone(&entry.icon, entry.page.icon(), IconTone::Primary);
            } else {
                entry.button.remove_css_class("active");
                set_icon_tone(&entry.icon, entry.page.icon(), IconTone::Muted);
            }
        }
    }
}

fn build_nav_button(page: PageId, on_select: &Rc<impl Fn(PageId) + 'static>) -> NavEntryWidgets {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let icon = icon_image(page.icon(), IconTone::Muted, 16);
    let lbl = gtk4::Label::new(Some(page.title()));
    lbl.set_halign(gtk4::Align::Start);
    lbl.set_hexpand(true);
    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    row.append(&icon);
    row.append(&lbl);

    let button = gtk4::Button::new();
    button.add_css_class("nav-item");
    button.set_child(Some(&row));

    let cb = on_select.clone();
    button.connect_clicked(move |_| cb(page));

    NavEntryWidgets { page, button, icon }
}
