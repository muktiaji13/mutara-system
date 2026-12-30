// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Mutara Control Center v0.3.0 - Unified Software & Updates Module:
// Real OS Environment Modes, Never-Auto-On Bluetooth Toggle, On-Demand APT Updater,
// and Strictly Separated Developer Toolchains, Kali-Sec Packs & Waydroid Android (.apk) Tabs.

use crate::system::software_updates::{
    clamp_log_lines, collect_fast_software_snapshot, AptCacheScanner, FastStateScanner,
    PackProbeState, SoftwareActionCompletion, SoftwareActionRequest, SoftwareStateSnapshot,
    SoftwareUpdatesWorker, SoftwareWorkerEvent,
};
use crate::ui::components::page_header::PageHeader;
use crate::ui::components::status_badge::{BadgeTone, StatusBadge};
use crate::utils::format::sanitize_display_text;
use gtk4::glib;
use gtk4::prelude::*;
use mutara_tuner::sysadmin::{OsEnvMode, PackCategory, PackId, UpgradablePackage};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

const MAX_DISPLAYED_APT_ROWS: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftwareSubTab {
    SystemUpdates,
    DeveloperToolchains,
    KaliSecPacks,
    AndroidSubsystem,
    WindowsSubsystem,
}

impl SoftwareSubTab {
    pub const ALL: [SoftwareSubTab; 5] = [
        SoftwareSubTab::SystemUpdates,
        SoftwareSubTab::DeveloperToolchains,
        SoftwareSubTab::KaliSecPacks,
        SoftwareSubTab::AndroidSubsystem,
        SoftwareSubTab::WindowsSubsystem,
    ];

    pub fn stack_name(self) -> &'static str {
        match self {
            Self::SystemUpdates => "updates",
            Self::DeveloperToolchains => "dev-toolchains",
            Self::KaliSecPacks => "kali-sec",
            Self::AndroidSubsystem => "android-apk",
            Self::WindowsSubsystem => "windows-exe",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SystemUpdates => "Updates (APT)",
            Self::DeveloperToolchains => "Toolchains",
            Self::KaliSecPacks => "Kali-Sec",
            Self::AndroidSubsystem => "Android (.apk)",
            Self::WindowsSubsystem => "Windows (.exe)",
        }
    }
}

struct PackCardWidgets {
    id: PackId,
    default_label: &'static str,
    badge: StatusBadge,
    action_btn: gtk4::Button,
    uninstall_btn: gtk4::Button,
}

struct MutableState {
    active_mode: OsEnvMode,
    bluetooth_active: bool,
    active_tab: SoftwareSubTab,
    upgradable: Vec<UpgradablePackage>,
    packs: Vec<PackProbeState>,
    apt_generation: u64,
    apt_scan_in_flight: bool,
    job_in_flight: bool,
    headline: String,
    log_lines: VecDeque<String>,
}

struct SoftwareUpdatesInner {
    worker: Rc<SoftwareUpdatesWorker>,
    apt_scanner: AptCacheScanner,
    fast_scanner: FastStateScanner,
    poll_active: Cell<bool>,
    apt_poll_active: Cell<bool>,
    fast_poll_active: Cell<bool>,
    mode_buttons: [(OsEnvMode, gtk4::Button); 4],
    mode_summary_lbl: gtk4::Label,
    bt_badge: StatusBadge,
    bt_toggle_btn: gtk4::Button,
    tab_buttons: [(SoftwareSubTab, gtk4::Button); 5],
    tab_stack: gtk4::Stack,
    apt_status_badge: StatusBadge,
    apt_summary_lbl: gtk4::Label,
    apt_scan_btn: gtk4::Button,
    apt_refresh_btn: gtk4::Button,
    apt_upgrade_btn: gtk4::Button,
    apt_list_box: gtk4::Box,
    pack_cards: Vec<PackCardWidgets>,
    tinydroid_runtime_badge: StatusBadge,
    tinydroid_run_apk_btn: gtk4::Button,
    tinydroid_launch_btn: gtk4::Button,
    tinydroid_stop_btn: gtk4::Button,
    android_runtime_badge: StatusBadge,
    android_launch_btn: gtk4::Button,
    android_stop_btn: gtk4::Button,
    android_apk_btn: gtk4::Button,
    wine_runtime_badge: StatusBadge,
    wine_run_exe_btn: gtk4::Button,
    wine_cfg_btn: gtk4::Button,
    wine_stop_btn: gtk4::Button,
    log_card: gtk4::Box,
    log_status_lbl: gtk4::Label,
    log_close_btn: gtk4::Button,
    log_buffer: gtk4::TextBuffer,
    td_apk_chooser_hold: RefCell<Option<gtk4::FileChooserNative>>,
    apk_chooser_hold: RefCell<Option<gtk4::FileChooserNative>>,
    exe_chooser_hold: RefCell<Option<gtk4::FileChooserNative>>,
    state: RefCell<MutableState>,
}

#[derive(Clone)]
pub struct SoftwareUpdatesPage {
    root: gtk4::Box,
    inner: Rc<SoftwareUpdatesInner>,
}

impl SoftwareUpdatesPage {
    pub fn new(worker: Rc<SoftwareUpdatesWorker>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        root.set_margin_top(14);
        root.set_margin_bottom(14);
        root.set_margin_start(24);
        root.set_margin_end(24);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = PageHeader::new_simple(
            "Software & Updates",
            "On-demand OS modes, APT updates, developer toolchains, Kali-Sec packs, TinyDroid & Waydroid (.apk), and WineHQ (.exe).",
        );
        root.append(header.widget());

        let fast = collect_fast_software_snapshot();

        // 1. Top OS Environment Mode & Bluetooth On-Demand Bar
        let top_card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        top_card.add_css_class("surface-card");
        top_card.add_css_class("st-card");

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let mode_lbl = gtk4::Label::new(Some("OS MODE"));
        mode_lbl.add_css_class("inspector-section-label");
        mode_lbl.set_valign(gtk4::Align::Center);
        top_row.append(&mode_lbl);

        let mode_buttons: [(OsEnvMode, gtk4::Button); 4] = std::array::from_fn(|idx| {
            let m = OsEnvMode::ALL[idx];
            let btn = gtk4::Button::with_label(m.label());
            btn.add_css_class("st-env-btn");
            top_row.append(&btn);
            (m, btn)
        });

        let top_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        top_spacer.set_hexpand(true);
        top_row.append(&top_spacer);

        let bt_lbl = gtk4::Label::new(Some("BLUETOOTH"));
        bt_lbl.add_css_class("inspector-section-label");
        bt_lbl.set_valign(gtk4::Align::Center);
        let bt_badge = StatusBadge::new(BadgeTone::Muted, true, "Off");
        let bt_toggle_btn = gtk4::Button::with_label("Turn On");
        bt_toggle_btn.add_css_class("btn-secondary");
        top_row.append(&bt_lbl);
        top_row.append(bt_badge.widget());
        top_row.append(&bt_toggle_btn);
        top_card.append(&top_row);

        let mode_summary_lbl = gtk4::Label::new(Some(fast.active_mode.summary()));
        mode_summary_lbl.add_css_class("mono-xs-muted");
        mode_summary_lbl.set_halign(gtk4::Align::Fill);
        mode_summary_lbl.set_xalign(0.0);
        mode_summary_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        top_card.append(&mode_summary_lbl);
        root.append(&top_card);

        // 2. Segmented 5-Tab Bar
        let tab_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let tab_buttons: [(SoftwareSubTab, gtk4::Button); 5] = std::array::from_fn(|idx| {
            let t = SoftwareSubTab::ALL[idx];
            let btn = gtk4::Button::with_label(t.label());
            btn.add_css_class("st-env-btn");
            tab_bar.append(&btn);
            (t, btn)
        });
        root.append(&tab_bar);

        // 3. Scroll-Clamped Tab Stack (guarantees 900x600 / 560px min_h fit)
        let tab_stack = gtk4::Stack::new();
        tab_stack.set_hexpand(true);
        tab_stack.set_vexpand(true);
        tab_stack.set_hhomogeneous(false);
        tab_stack.set_vhomogeneous(false);

        let mut pack_cards = Vec::with_capacity(PackId::ALL.len());

        // Tab A: System Updates (APT)
        let updates_tab = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let apt_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        apt_bar.add_css_class("surface-card");
        apt_bar.add_css_class("st-card");

        let apt_status_badge = StatusBadge::new(BadgeTone::Info, true, "Ready");
        let apt_summary_lbl = gtk4::Label::new(Some(
            "On-demand APT updater (0 background auto-update timers).",
        ));
        apt_summary_lbl.add_css_class("label-sm-muted");
        apt_summary_lbl.set_hexpand(true);
        apt_summary_lbl.set_halign(gtk4::Align::Fill);
        apt_summary_lbl.set_xalign(0.0);
        apt_summary_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let apt_scan_btn = gtk4::Button::with_label("Scan Cached");
        apt_scan_btn.add_css_class("btn-secondary");
        let apt_refresh_btn = gtk4::Button::with_label("Check Updates");
        apt_refresh_btn.add_css_class("btn-secondary");
        let apt_upgrade_btn = gtk4::Button::with_label("Install All Updates");
        apt_upgrade_btn.add_css_class("btn-primary");
        apt_upgrade_btn.set_sensitive(false);

        apt_bar.append(apt_status_badge.widget());
        apt_bar.append(&apt_summary_lbl);
        apt_bar.append(&apt_scan_btn);
        apt_bar.append(&apt_refresh_btn);
        apt_bar.append(&apt_upgrade_btn);
        updates_tab.append(&apt_bar);

        let apt_list_card = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        apt_list_card.add_css_class("surface-card");
        apt_list_card.add_css_class("st-card");
        let apt_list_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        apt_list_card.append(&apt_list_box);
        updates_tab.append(&apt_list_card);
        tab_stack.add_named(
            &updates_tab,
            Some(SoftwareSubTab::SystemUpdates.stack_name()),
        );

        // Tab B: Developer Toolchains (strictly DevRust, DevNode, DevPython, DevFlutter, DevAgy)
        let dev_tab = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let dev_note = gtk4::Label::new(Some(
            "Independent developer toolchains - installing a language never installs security or Android packages.",
        ));
        dev_note.add_css_class("mono-xs-muted");
        dev_note.set_halign(gtk4::Align::Start);
        dev_note.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        dev_tab.append(&dev_note);

        for pack in PackId::ALL
            .into_iter()
            .filter(|p| p.category() == PackCategory::DeveloperToolchain)
        {
            let (card_box, widgets) = build_pack_card(pack, "Install");
            dev_tab.append(&card_box);
            pack_cards.push(widgets);
        }
        tab_stack.add_named(
            &dev_tab,
            Some(SoftwareSubTab::DeveloperToolchains.stack_name()),
        );

        // Tab C: Kali-Sec Packs (strictly SecRecon, SecWeb, SecAudit)
        let sec_tab = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let sec_note = gtk4::Label::new(Some(
            "Modular Kali-inspired security assessment packs from Ubuntu Jammy repositories (isolated from Developer Toolchains).",
        ));
        sec_note.add_css_class("mono-xs-muted");
        sec_note.set_halign(gtk4::Align::Start);
        sec_note.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        sec_tab.append(&sec_note);

        for pack in PackId::ALL
            .into_iter()
            .filter(|p| p.category() == PackCategory::KaliSecPack)
        {
            let (card_box, widgets) = build_pack_card(pack, "Install Pack");
            sec_tab.append(&card_box);
            pack_cards.push(widgets);
        }
        tab_stack.add_named(&sec_tab, Some(SoftwareSubTab::KaliSecPacks.stack_name()));

        // Tab D: Dual Android (.apk) Subsystem (Card 1: TinyDroid Lightweight Runner, Card 2: Waydroid Full Container)
        let android_tab = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let android_note = gtk4::Label::new(Some(
            "Dual Android (.apk) options - TinyDroid lightweight Wine-style runner (~39 MiB RAM) and separate Waydroid full LXC container.",
        ));
        android_note.add_css_class("mono-xs-muted");
        android_note.set_halign(gtk4::Align::Start);
        android_note.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        android_tab.append(&android_note);

        let (td_pack_box, td_pack_widgets) =
            build_pack_card(PackId::AndroidTinydroid, "Install TinyDroid");
        pack_cards.push(td_pack_widgets);
        android_tab.append(&td_pack_box);

        let td_ctrl_card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        td_ctrl_card.add_css_class("surface-card");
        td_ctrl_card.add_css_class("st-card");

        let td_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let td_hdr = gtk4::Label::new(Some("TINYDROID NATIVE X11 .APK RUNNER (--NO-TELEMETRY)"));
        td_hdr.add_css_class("inspector-section-label");
        td_hdr.set_hexpand(true);
        td_hdr.set_halign(gtk4::Align::Start);
        let tinydroid_runtime_badge = StatusBadge::new(BadgeTone::Muted, true, "Not Installed");
        td_top.append(&td_hdr);
        td_top.append(tinydroid_runtime_badge.widget());
        td_ctrl_card.append(&td_top);

        let td_desc = gtk4::Label::new(Some(
            "Recommended for low-RAM laptops (~116 MB disk, ~39 MiB active RAM, built-in ARM64 JIT, 0 MB idle RAM). Double-click any .apk in Dolphin or run directly below.",
        ));
        td_desc.add_css_class("label-sm-muted");
        td_desc.set_halign(gtk4::Align::Start);
        td_desc.set_xalign(0.0);
        td_desc.set_wrap(true);
        td_ctrl_card.append(&td_desc);

        let td_btns = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let tinydroid_run_apk_btn = gtk4::Button::with_label("Run .apk in TinyDroid...");
        tinydroid_run_apk_btn.add_css_class("btn-primary");
        let tinydroid_launch_btn = gtk4::Button::with_label("Open TinyDroid Home");
        tinydroid_launch_btn.add_css_class("btn-secondary");
        let tinydroid_stop_btn = gtk4::Button::with_label("Stop TinyDroid");
        tinydroid_stop_btn.add_css_class("btn-secondary");
        td_btns.append(&tinydroid_run_apk_btn);
        td_btns.append(&tinydroid_launch_btn);
        td_btns.append(&tinydroid_stop_btn);
        td_ctrl_card.append(&td_btns);
        android_tab.append(&td_ctrl_card);

        let (android_pack_box, android_pack_widgets) =
            build_pack_card(PackId::AndroidWaydroid, "Install Waydroid");
        pack_cards.push(android_pack_widgets);
        android_tab.append(&android_pack_box);

        let android_ctrl_card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        android_ctrl_card.add_css_class("surface-card");
        android_ctrl_card.add_css_class("st-card");

        let actrl_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let actrl_hdr = gtk4::Label::new(Some("WAYDROID FULL CONTAINER SESSION & .APK INSTALLER"));
        actrl_hdr.add_css_class("inspector-section-label");
        actrl_hdr.set_hexpand(true);
        actrl_hdr.set_halign(gtk4::Align::Start);
        let android_runtime_badge = StatusBadge::new(BadgeTone::Muted, true, "Stopped (0 MB RAM)");
        actrl_top.append(&actrl_hdr);
        actrl_top.append(android_runtime_badge.widget());
        android_ctrl_card.append(&actrl_top);

        let actrl_desc = gtk4::Label::new(Some(
            "Separate full LXC Android 13 / LineageOS container inside Cage X11 kiosk (~2.3 GB disk). Waydroid never auto-starts at boot and stops automatically on RAM Saver.",
        ));
        actrl_desc.add_css_class("label-sm-muted");
        actrl_desc.set_halign(gtk4::Align::Start);
        actrl_desc.set_xalign(0.0);
        actrl_desc.set_wrap(true);
        android_ctrl_card.append(&actrl_desc);

        let actrl_btns = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let android_launch_btn = gtk4::Button::with_label("Launch Waydroid");
        android_launch_btn.add_css_class("btn-primary");
        let android_stop_btn = gtk4::Button::with_label("Stop Container");
        android_stop_btn.add_css_class("btn-secondary");
        let android_apk_btn = gtk4::Button::with_label("Install .apk to Waydroid...");
        android_apk_btn.add_css_class("btn-secondary");
        actrl_btns.append(&android_launch_btn);
        actrl_btns.append(&android_stop_btn);
        actrl_btns.append(&android_apk_btn);
        android_ctrl_card.append(&actrl_btns);
        android_tab.append(&android_ctrl_card);

        tab_stack.add_named(
            &android_tab,
            Some(SoftwareSubTab::AndroidSubsystem.stack_name()),
        );

        // Tab E: Windows (.exe) Subsystem (WineHQ Official Stable + Direct .exe Launcher & Process Killer)
        let windows_tab = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        let (wine_pack_box, wine_pack_widgets) =
            build_pack_card(PackId::WindowsWine, "Install WineHQ Stable");
        pack_cards.push(wine_pack_widgets);
        windows_tab.append(&wine_pack_box);

        let wine_ctrl_card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        wine_ctrl_card.add_css_class("surface-card");
        wine_ctrl_card.add_css_class("st-card");

        let wctrl_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let wctrl_hdr = gtk4::Label::new(Some("WINDOWS (.EXE) RUNTIME & PROCESS CONTROL"));
        wctrl_hdr.add_css_class("inspector-section-label");
        wctrl_hdr.set_hexpand(true);
        wctrl_hdr.set_halign(gtk4::Align::Start);
        let wine_runtime_badge = StatusBadge::new(BadgeTone::Muted, true, "Not Installed");
        wctrl_top.append(&wctrl_hdr);
        wctrl_top.append(wine_runtime_badge.widget());
        wine_ctrl_card.append(&wctrl_top);

        let wctrl_desc = gtk4::Label::new(Some(
            "Double-click any .exe file in Mutara Files or use Run .exe File below. Runs with WINEDEBUG=-all, uses 0 MB idle RAM when closed, and stops automatically on RAM Saver.",
        ));
        wctrl_desc.add_css_class("label-sm-muted");
        wctrl_desc.set_halign(gtk4::Align::Start);
        wctrl_desc.set_xalign(0.0);
        wctrl_desc.set_wrap(true);
        wine_ctrl_card.append(&wctrl_desc);

        let wctrl_btns = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let wine_run_exe_btn = gtk4::Button::with_label("Run .exe File…");
        wine_run_exe_btn.add_css_class("btn-primary");
        let wine_cfg_btn = gtk4::Button::with_label("Wine Settings");
        wine_cfg_btn.add_css_class("btn-secondary");
        let wine_stop_btn = gtk4::Button::with_label("Stop Wine Processes");
        wine_stop_btn.add_css_class("btn-secondary");
        wctrl_btns.append(&wine_run_exe_btn);
        wctrl_btns.append(&wine_cfg_btn);
        wctrl_btns.append(&wine_stop_btn);
        wine_ctrl_card.append(&wctrl_btns);
        windows_tab.append(&wine_ctrl_card);

        tab_stack.add_named(
            &windows_tab,
            Some(SoftwareSubTab::WindowsSubsystem.stack_name()),
        );

        let content_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_height(false)
            .propagate_natural_width(false)
            .hexpand(true)
            .vexpand(true)
            .child(&tab_stack)
            .build();
        root.append(&content_scroll);

        // 4. Collapsible Live Output Log Drawer (flat hover-only close button)
        let log_card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        log_card.add_css_class("surface-card");
        log_card.add_css_class("st-card");
        log_card.set_visible(false);

        let log_hdr_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let log_hdr_lbl = gtk4::Label::new(Some("EXECUTION LOG"));
        log_hdr_lbl.add_css_class("inspector-section-label");
        let log_status_lbl = gtk4::Label::new(None);
        log_status_lbl.add_css_class("mono-xs-muted");
        log_status_lbl.set_hexpand(true);
        log_status_lbl.set_halign(gtk4::Align::Fill);
        log_status_lbl.set_xalign(0.0);
        log_status_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let log_close_btn = gtk4::Button::from_icon_name("window-close-symbolic");
        log_close_btn.add_css_class("mutara-flat-close");
        log_close_btn.set_tooltip_text(Some("Hide Execution Log"));

        log_hdr_row.append(&log_hdr_lbl);
        log_hdr_row.append(&log_status_lbl);
        log_hdr_row.append(&log_close_btn);
        log_card.append(&log_hdr_row);

        let log_buffer = gtk4::TextBuffer::new(None);
        let log_view = gtk4::TextView::with_buffer(&log_buffer);
        log_view.add_css_class("sm-source-view");
        log_view.set_editable(false);
        log_view.set_cursor_visible(false);
        log_view.set_monospace(true);
        log_view.set_wrap_mode(gtk4::WrapMode::WordChar);

        let log_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .height_request(96)
            .hexpand(true)
            .vexpand(false)
            .child(&log_view)
            .build();
        log_card.append(&log_scroll);
        root.append(&log_card);

        let initial_tab = match std::env::var("MUTARA_SOFTWARE_TAB")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some("windows-exe" | "windows" | "wine") => SoftwareSubTab::WindowsSubsystem,
            Some("android-apk" | "android") => SoftwareSubTab::AndroidSubsystem,
            Some("kali-sec") => SoftwareSubTab::KaliSecPacks,
            Some("dev-toolchains") => SoftwareSubTab::DeveloperToolchains,
            _ => SoftwareSubTab::SystemUpdates,
        };

        let inner = Rc::new(SoftwareUpdatesInner {
            worker,
            apt_scanner: AptCacheScanner::new(),
            fast_scanner: FastStateScanner::new(),
            poll_active: Cell::new(false),
            apt_poll_active: Cell::new(false),
            fast_poll_active: Cell::new(false),
            mode_buttons,
            mode_summary_lbl,
            bt_badge,
            bt_toggle_btn,
            tab_buttons,
            tab_stack,
            apt_status_badge,
            apt_summary_lbl,
            apt_scan_btn,
            apt_refresh_btn,
            apt_upgrade_btn,
            apt_list_box,
            pack_cards,
            tinydroid_runtime_badge,
            tinydroid_run_apk_btn,
            tinydroid_launch_btn,
            tinydroid_stop_btn,
            android_runtime_badge,
            android_launch_btn,
            android_stop_btn,
            android_apk_btn,
            wine_runtime_badge,
            wine_run_exe_btn,
            wine_cfg_btn,
            wine_stop_btn,
            log_card,
            log_status_lbl,
            log_close_btn,
            log_buffer,
            td_apk_chooser_hold: RefCell::new(None),
            apk_chooser_hold: RefCell::new(None),
            exe_chooser_hold: RefCell::new(None),
            state: RefCell::new(MutableState {
                active_mode: fast.active_mode,
                bluetooth_active: fast.bluetooth_active,
                active_tab: initial_tab,
                upgradable: Vec::new(),
                packs: fast.packs,
                apt_generation: 0,
                apt_scan_in_flight: false,
                job_in_flight: false,
                headline: "Ready - click Scan Cached or Check Updates.".to_string(),
                log_lines: VecDeque::new(),
            }),
        });

        wire_controls(&inner);
        rebuild_apt_rows(&inner);
        sync_ui(&inner);

        Self { root, inner }
    }

    pub fn widget(&self) -> &gtk4::Box {
        &self.root
    }

    pub fn request_initial_scan(&self) {
        start_fast_state_scan(&self.inner);
        start_apt_cache_scan(&self.inner);
    }

    pub fn release_inactive_buffers(&self) {
        let busy = {
            let st = self.inner.state.borrow();
            st.job_in_flight || st.apt_scan_in_flight
        };
        if busy {
            return;
        }
        {
            let mut st = self.inner.state.borrow_mut();
            st.upgradable.clear();
            st.upgradable.shrink_to_fit();
            st.log_lines.clear();
            st.log_lines.shrink_to_fit();
        }
        self.inner.log_buffer.set_text("");
        self.inner.log_card.set_visible(false);
        clear_box_children(&self.inner.apt_list_box);
    }

    pub fn active_mode_for_test(&self) -> OsEnvMode {
        self.inner.state.borrow().active_mode
    }

    pub fn is_bluetooth_active_for_test(&self) -> bool {
        self.inner.state.borrow().bluetooth_active
    }

    pub fn active_tab_for_test(&self) -> SoftwareSubTab {
        self.inner.state.borrow().active_tab
    }

    pub fn select_tab_for_test(&self, tab: SoftwareSubTab) {
        self.inner.state.borrow_mut().active_tab = tab;
        sync_ui(&self.inner);
    }

    pub fn visible_pack_cards_for_test(&self) -> Vec<PackId> {
        let tab = self.inner.state.borrow().active_tab;
        let target_cat = match tab {
            SoftwareSubTab::SystemUpdates => return Vec::new(),
            SoftwareSubTab::DeveloperToolchains => PackCategory::DeveloperToolchain,
            SoftwareSubTab::KaliSecPacks => PackCategory::KaliSecPack,
            SoftwareSubTab::AndroidSubsystem => PackCategory::AndroidSubsystem,
            SoftwareSubTab::WindowsSubsystem => PackCategory::WindowsSubsystem,
        };
        self.inner
            .pack_cards
            .iter()
            .filter(|c| c.id.category() == target_cat)
            .map(|c| c.id)
            .collect()
    }

    pub fn upgradable_count_for_test(&self) -> usize {
        self.inner.state.borrow().upgradable.len()
    }

    pub fn is_job_in_flight_for_test(&self) -> bool {
        self.inner.state.borrow().job_in_flight
    }

    pub fn log_text_for_test(&self) -> String {
        let start = self.inner.log_buffer.start_iter();
        let end = self.inner.log_buffer.end_iter();
        self.inner.log_buffer.text(&start, &end, false).to_string()
    }

    pub fn trigger_scan_cached_updates_for_test(&self) {
        start_fast_state_scan(&self.inner);
        start_apt_cache_scan(&self.inner);
    }

    pub fn trigger_mode_for_test(&self, mode: OsEnvMode) {
        dispatch_action(
            &self.inner,
            SoftwareActionRequest::ApplyMode(mode),
            &format!("Applying '{}' environment mode…", mode.label()),
        );
    }

    pub fn trigger_bluetooth_for_test(&self, enable: bool) {
        let msg = if enable {
            "Activating Bluetooth service…"
        } else {
            "Stopping Bluetooth service and blocking radio…"
        };
        dispatch_action(
            &self.inner,
            SoftwareActionRequest::SetBluetooth(enable),
            msg,
        );
    }

    pub fn trigger_install_pack_for_test(&self, pack: PackId) {
        dispatch_action(
            &self.inner,
            SoftwareActionRequest::InstallPack(pack),
            &format!("Installing '{}'...", pack.title()),
        );
    }

    pub fn trigger_uninstall_pack_for_test(&self, pack: PackId) {
        dispatch_action(
            &self.inner,
            SoftwareActionRequest::UninstallPack(pack),
            &format!("Uninstalling '{}'...", pack.title()),
        );
    }
}

fn build_pack_card(
    pack: PackId,
    default_action_label: &'static str,
) -> (gtk4::Box, PackCardWidgets) {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    card.add_css_class("surface-card");
    card.add_css_class("st-card");

    let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let title_lbl = gtk4::Label::new(Some(pack.title()));
    title_lbl.add_css_class("title-sm");
    title_lbl.set_hexpand(true);
    title_lbl.set_halign(gtk4::Align::Start);
    title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let badge = StatusBadge::new(BadgeTone::Muted, true, "Available");
    let action_btn = gtk4::Button::with_label(default_action_label);
    action_btn.add_css_class("btn-secondary");
    let uninstall_btn = gtk4::Button::with_label("Uninstall");
    uninstall_btn.add_css_class("btn-secondary");
    uninstall_btn.set_visible(false);

    top_row.append(&title_lbl);
    top_row.append(badge.widget());
    top_row.append(&action_btn);
    top_row.append(&uninstall_btn);
    card.append(&top_row);

    let desc_lbl = gtk4::Label::new(Some(pack.description()));
    desc_lbl.add_css_class("label-sm-muted");
    desc_lbl.set_halign(gtk4::Align::Start);
    desc_lbl.set_xalign(0.0);
    desc_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    card.append(&desc_lbl);

    let tools_txt = format!("Includes: {}", pack.included_tools().join(", "));
    let tools_lbl = gtk4::Label::new(Some(&tools_txt));
    tools_lbl.add_css_class("mono-xs-muted");
    tools_lbl.set_halign(gtk4::Align::Start);
    tools_lbl.set_xalign(0.0);
    tools_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    card.append(&tools_lbl);

    (
        card,
        PackCardWidgets {
            id: pack,
            default_label: default_action_label,
            badge,
            action_btn,
            uninstall_btn,
        },
    )
}

fn show_uninstall_confirm_dialog(rc: &Rc<SoftwareUpdatesInner>, btn: &gtk4::Button, pack: PackId) {
    let parent_win = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
    let win = gtk4::Window::builder()
        .title(format!("Uninstall {}", pack.title()))
        .modal(true)
        .resizable(false)
        .default_width(440)
        .build();
    if let Some(ref p) = parent_win {
        win.set_transient_for(Some(p));
    }

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.add_css_class("surface-card");
    outer.set_margin_top(16);
    outer.set_margin_bottom(16);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    let heading = gtk4::Label::new(Some(&format!("Uninstall '{}'?", pack.title())));
    heading.add_css_class("title-sm");
    heading.set_halign(gtk4::Align::Start);
    heading.set_wrap(true);
    outer.append(&heading);

    let detail_text = match pack {
        PackId::AndroidWaydroid => format!(
            "This removes Waydroid packages ({}) and permanently deletes container data under /var/lib/waydroid.",
            pack.included_tools().join(", ")
        ),
        PackId::AndroidTinydroid => {
            "This removes the TinyDroid runtime binary. Your personal Android storage under ~/.local/share/mutara-tinydroid-data is preserved.".to_string()
        }
        _ => format!(
            "This removes the selected modular pack ({}). You can reinstall it on demand at any time.",
            pack.included_tools().join(", ")
        ),
    };
    let body = gtk4::Label::new(Some(&detail_text));
    body.add_css_class("label-sm-muted");
    body.set_halign(gtk4::Align::Start);
    body.set_xalign(0.0);
    body.set_wrap(true);
    outer.append(&body);

    let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    actions.set_halign(gtk4::Align::End);
    let cancel_btn = gtk4::Button::with_label("Cancel");
    cancel_btn.add_css_class("btn-secondary");
    let confirm_btn = gtk4::Button::with_label("Uninstall");
    confirm_btn.add_css_class("btn-primary");
    actions.append(&cancel_btn);
    actions.append(&confirm_btn);
    outer.append(&actions);

    win.set_child(Some(&outer));

    let win_cancel = win.clone();
    cancel_btn.connect_clicked(move |_| {
        win_cancel.close();
    });

    let win_confirm = win.clone();
    let wk = Rc::downgrade(rc);
    confirm_btn.connect_clicked(move |_| {
        win_confirm.close();
        if let Some(inner_rc) = wk.upgrade() {
            dispatch_action(
                &inner_rc,
                SoftwareActionRequest::UninstallPack(pack),
                &format!("Uninstalling '{}'...", pack.title()),
            );
        }
    });

    win.present();
}

fn wire_controls(inner: &Rc<SoftwareUpdatesInner>) {
    for (mode, btn) in &inner.mode_buttons {
        let m = *mode;
        let wk = Rc::downgrade(inner);
        btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::ApplyMode(m),
                    &format!("Applying '{}' environment mode…", m.label()),
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.bt_toggle_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                let target_on = !rc.state.borrow().bluetooth_active;
                let msg = if target_on {
                    "Activating Bluetooth service…"
                } else {
                    "Stopping Bluetooth service…"
                };
                dispatch_action(&rc, SoftwareActionRequest::SetBluetooth(target_on), msg);
            }
        });
    }

    for (tab, btn) in &inner.tab_buttons {
        let t = *tab;
        let wk = Rc::downgrade(inner);
        btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                rc.state.borrow_mut().active_tab = t;
                sync_ui(&rc);
                start_fast_state_scan(&rc);
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.apt_scan_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                start_fast_state_scan(&rc);
                start_apt_cache_scan(&rc);
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.apt_refresh_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::RefreshAptAndScan,
                    "Refreshing APT repositories via Polkit…",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.apt_upgrade_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::UpgradeAllApt,
                    "Installing available APT package updates…",
                );
            }
        });
    }

    for card in &inner.pack_cards {
        let pack = card.id;
        let wk = Rc::downgrade(inner);
        card.action_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::InstallPack(pack),
                    &format!("Installing '{}'...", pack.title()),
                );
            }
        });

        let wk_un = Rc::downgrade(inner);
        card.uninstall_btn.connect_clicked(move |btn| {
            if let Some(rc) = wk_un.upgrade() {
                show_uninstall_confirm_dialog(&rc, btn, pack);
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.tinydroid_launch_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::TinydroidControl { launch: true },
                    "Launching TinyDroid native X11 window (--no-telemetry)...",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.tinydroid_stop_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::TinydroidControl { launch: false },
                    "Stopping active TinyDroid processes...",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.tinydroid_run_apk_btn.connect_clicked(move |btn| {
            let Some(rc) = wk.upgrade() else {
                return;
            };
            let parent_win = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
            let chooser = gtk4::FileChooserNative::new(
                Some("Select Android Package (.apk) for TinyDroid"),
                parent_win.as_ref(),
                gtk4::FileChooserAction::Open,
                Some("Run .apk"),
                Some("Cancel"),
            );
            chooser.set_modal(true);
            let apk_filter = gtk4::FileFilter::new();
            apk_filter.set_name(Some("Android Package (*.apk)"));
            apk_filter.add_pattern("*.apk");
            apk_filter.add_pattern("*.APK");
            apk_filter.add_mime_type("application/vnd.android.package-archive");
            chooser.add_filter(&apk_filter);
            chooser.set_filter(&apk_filter);

            let wk_resp = Rc::downgrade(&rc);
            chooser.connect_response(move |dlg, resp| {
                dlg.destroy();
                if let Some(rc_inner) = wk_resp.upgrade() {
                    if resp == gtk4::ResponseType::Accept {
                        if let Some(gfile) = dlg.file() {
                            if let Some(path) = gfile.path() {
                                dispatch_action(
                                    &rc_inner,
                                    SoftwareActionRequest::RunTinydroidApk(path),
                                    "Launching Android .apk in TinyDroid Runner...",
                                );
                            }
                        }
                    }
                    let _ = rc_inner.td_apk_chooser_hold.borrow_mut().take();
                }
            });
            *rc.td_apk_chooser_hold.borrow_mut() = Some(chooser.clone());
            chooser.show();
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.android_launch_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::AndroidControl { launch: true },
                    "Launching Waydroid Android inside Cage X11 window…",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.android_stop_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::AndroidControl { launch: false },
                    "Stopping Waydroid Android container…",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.android_apk_btn.connect_clicked(move |btn| {
            let Some(rc) = wk.upgrade() else {
                return;
            };
            let parent_win = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
            let chooser = gtk4::FileChooserNative::new(
                Some("Select Android Package (.apk)"),
                parent_win.as_ref(),
                gtk4::FileChooserAction::Open,
                Some("Install .apk"),
                Some("Cancel"),
            );
            chooser.set_modal(true);
            let apk_filter = gtk4::FileFilter::new();
            apk_filter.set_name(Some("Android Package (*.apk)"));
            apk_filter.add_pattern("*.apk");
            apk_filter.add_pattern("*.APK");
            apk_filter.add_mime_type("application/vnd.android.package-archive");
            chooser.add_filter(&apk_filter);
            chooser.set_filter(&apk_filter);

            let wk_resp = Rc::downgrade(&rc);
            chooser.connect_response(move |dlg, resp| {
                dlg.destroy();
                if let Some(rc_inner) = wk_resp.upgrade() {
                    if resp == gtk4::ResponseType::Accept {
                        if let Some(gfile) = dlg.file() {
                            if let Some(path) = gfile.path() {
                                dispatch_action(
                                    &rc_inner,
                                    SoftwareActionRequest::InstallApk(path),
                                    "Installing Android .apk into Waydroid…",
                                );
                            }
                        }
                    }
                    let _ = rc_inner.apk_chooser_hold.borrow_mut().take();
                }
            });
            *rc.apk_chooser_hold.borrow_mut() = Some(chooser.clone());
            chooser.show();
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.wine_run_exe_btn.connect_clicked(move |btn| {
            let Some(rc) = wk.upgrade() else {
                return;
            };
            let parent_win = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
            let chooser = gtk4::FileChooserNative::new(
                Some("Select Windows Executable (.exe)"),
                parent_win.as_ref(),
                gtk4::FileChooserAction::Open,
                Some("Run .exe"),
                Some("Cancel"),
            );
            chooser.set_modal(true);
            let exe_filter = gtk4::FileFilter::new();
            exe_filter.set_name(Some("Windows Executable (*.exe, *.msi)"));
            exe_filter.add_pattern("*.exe");
            exe_filter.add_pattern("*.EXE");
            exe_filter.add_pattern("*.msi");
            exe_filter.add_pattern("*.MSI");
            exe_filter.add_mime_type("application/x-ms-dos-executable");
            exe_filter.add_mime_type("application/x-msdownload");
            exe_filter.add_mime_type("application/vnd.microsoft.portable-executable");
            exe_filter.add_mime_type("application/x-msi");
            chooser.add_filter(&exe_filter);
            chooser.set_filter(&exe_filter);

            let wk_resp = Rc::downgrade(&rc);
            chooser.connect_response(move |dlg, resp| {
                dlg.destroy();
                if let Some(rc_inner) = wk_resp.upgrade() {
                    if resp == gtk4::ResponseType::Accept {
                        if let Some(gfile) = dlg.file() {
                            if let Some(path) = gfile.path() {
                                dispatch_action(
                                    &rc_inner,
                                    SoftwareActionRequest::RunExe(path),
                                    "Launching Windows .exe via WineHQ Stable…",
                                );
                            }
                        }
                    }
                    let _ = rc_inner.exe_chooser_hold.borrow_mut().take();
                }
            });
            *rc.exe_chooser_hold.borrow_mut() = Some(chooser.clone());
            chooser.show();
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.wine_cfg_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::WineCfg,
                    "Opening Wine Configuration (winecfg)…",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.wine_stop_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                dispatch_action(
                    &rc,
                    SoftwareActionRequest::WineStop,
                    "Stopping active Wine processes (wineserver -k)…",
                );
            }
        });
    }

    {
        let wk = Rc::downgrade(inner);
        inner.log_close_btn.connect_clicked(move |_| {
            if let Some(rc) = wk.upgrade() {
                if !rc.state.borrow().job_in_flight {
                    rc.log_card.set_visible(false);
                }
            }
        });
    }
}

fn start_fast_state_scan(inner: &Rc<SoftwareUpdatesInner>) {
    if inner.state.borrow().job_in_flight {
        return;
    }
    let _ = inner.fast_scanner.start();
    if inner.fast_poll_active.get() {
        return;
    }
    inner.fast_poll_active.set(true);
    let wk = Rc::downgrade(inner);
    glib::timeout_add_local(Duration::from_millis(25), move || {
        let Some(rc) = wk.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if let Some(fast) = rc.fast_scanner.try_recv() {
            rc.fast_poll_active.set(false);
            if !rc.state.borrow().job_in_flight {
                let mut st = rc.state.borrow_mut();
                st.active_mode = fast.active_mode;
                st.bluetooth_active = fast.bluetooth_active;
                st.packs = fast.packs;
            }
            sync_ui(&rc);
            return glib::ControlFlow::Break;
        }
        if !rc.fast_scanner.is_scanning() {
            if let Some(fast) = rc.fast_scanner.try_recv() {
                if !rc.state.borrow().job_in_flight {
                    let mut st = rc.state.borrow_mut();
                    st.active_mode = fast.active_mode;
                    st.bluetooth_active = fast.bluetooth_active;
                    st.packs = fast.packs;
                }
            }
            rc.fast_poll_active.set(false);
            sync_ui(&rc);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn start_apt_cache_scan(inner: &Rc<SoftwareUpdatesInner>) {
    let generation = {
        let st = inner.state.borrow();
        if st.apt_scan_in_flight {
            return;
        }
        st.apt_generation
    };
    if !inner.apt_scanner.start(generation) {
        return;
    }
    {
        let mut st = inner.state.borrow_mut();
        st.apt_scan_in_flight = true;
        if !st.job_in_flight {
            st.headline = "Scanning cached APT package lists…".to_string();
        }
    }
    sync_ui(inner);

    if inner.apt_poll_active.get() {
        return;
    }
    inner.apt_poll_active.set(true);
    let wk = Rc::downgrade(inner);
    glib::timeout_add_local(Duration::from_millis(40), move || {
        let Some(rc) = wk.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if let Some((done_gen, pkgs)) = rc.apt_scanner.try_recv() {
            rc.apt_poll_active.set(false);
            let mut should_rebuild = false;
            {
                let mut st = rc.state.borrow_mut();
                st.apt_scan_in_flight = false;
                if st.apt_generation == done_gen {
                    let count = pkgs.len();
                    st.upgradable = pkgs;
                    should_rebuild = true;
                    if !st.job_in_flight {
                        st.headline = if count == 0 {
                            "Package cache is up to date.".to_string()
                        } else {
                            format!("{count} package update(s) available in cached APT lists.")
                        };
                    }
                }
            }
            if should_rebuild {
                rebuild_apt_rows(&rc);
            }
            sync_ui(&rc);
            return glib::ControlFlow::Break;
        }
        if !rc.apt_scanner.is_scanning() {
            if let Some((done_gen, pkgs)) = rc.apt_scanner.try_recv() {
                rc.apt_poll_active.set(false);
                let mut should_rebuild = false;
                {
                    let mut st = rc.state.borrow_mut();
                    st.apt_scan_in_flight = false;
                    if st.apt_generation == done_gen {
                        let count = pkgs.len();
                        st.upgradable = pkgs;
                        should_rebuild = true;
                        if !st.job_in_flight {
                            st.headline = if count == 0 {
                                "Package cache is up to date.".to_string()
                            } else {
                                format!("{count} package update(s) available in cached APT lists.")
                            };
                        }
                    }
                }
                if should_rebuild {
                    rebuild_apt_rows(&rc);
                }
                sync_ui(&rc);
                return glib::ControlFlow::Break;
            }
            rc.apt_poll_active.set(false);
            rc.state.borrow_mut().apt_scan_in_flight = false;
            sync_ui(&rc);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn drain_worker_events(inner: &Rc<SoftwareUpdatesInner>) -> Option<SoftwareActionCompletion> {
    let mut completed = None;
    while let Some(ev) = inner.worker.try_recv() {
        match ev {
            SoftwareWorkerEvent::LogLine(line) => {
                let rendered = {
                    let mut st = inner.state.borrow_mut();
                    clamp_log_lines(&mut st.log_lines, &line)
                };
                inner.log_buffer.set_text(&rendered);
            }
            SoftwareWorkerEvent::Completed(done) => {
                completed = Some(done);
            }
        }
    }
    completed
}

fn dispatch_action(inner: &Rc<SoftwareUpdatesInner>, req: SoftwareActionRequest, status_msg: &str) {
    let show_log = !matches!(req, SoftwareActionRequest::ScanState);
    let touches_apt = matches!(
        req,
        SoftwareActionRequest::ScanState
            | SoftwareActionRequest::RefreshAptAndScan
            | SoftwareActionRequest::UpgradeAllApt
    );
    if !inner.worker.dispatch(req) {
        return;
    }
    let seeded_log = {
        let mut st = inner.state.borrow_mut();
        st.job_in_flight = true;
        st.headline = status_msg.to_string();
        if touches_apt {
            st.apt_generation = st.apt_generation.wrapping_add(1);
        }
        if show_log {
            st.log_lines.clear();
            Some(clamp_log_lines(&mut st.log_lines, status_msg))
        } else {
            None
        }
    };
    if let Some(seeded) = seeded_log {
        inner.log_buffer.set_text(&seeded);
        inner.log_status_lbl.set_text(status_msg);
        inner.log_card.set_visible(true);
    }
    sync_ui(inner);

    if inner.poll_active.get() {
        return;
    }
    inner.poll_active.set(true);
    let wk = Rc::downgrade(inner);
    glib::timeout_add_local(Duration::from_millis(40), move || {
        let Some(rc) = wk.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if let Some(done) = drain_worker_events(&rc) {
            rc.poll_active.set(false);
            apply_completion(&rc, done);
            return glib::ControlFlow::Break;
        }
        if !rc.worker.is_busy() {
            if let Some(done) = drain_worker_events(&rc) {
                rc.poll_active.set(false);
                apply_completion(&rc, done);
                return glib::ControlFlow::Break;
            }
            rc.poll_active.set(false);
            rc.state.borrow_mut().job_in_flight = false;
            sync_ui(&rc);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn apply_completion(inner: &Rc<SoftwareUpdatesInner>, done: SoftwareActionCompletion) {
    let SoftwareStateSnapshot {
        active_mode,
        bluetooth_active,
        upgradable,
        packs,
    } = done.snapshot;

    let mut upgradable_changed = false;
    let rendered_log = {
        let mut st = inner.state.borrow_mut();
        st.active_mode = active_mode;
        st.bluetooth_active = bluetooth_active;
        if let Some(pkgs) = upgradable {
            st.upgradable = pkgs;
            upgradable_changed = true;
        }
        st.packs = packs;
        st.job_in_flight = false;
        st.headline = done.headline.clone();
        clamp_log_lines(&mut st.log_lines, &done.headline)
    };

    inner.log_buffer.set_text(&rendered_log);
    inner.log_status_lbl.set_text(&done.headline);
    if done.open_log_drawer {
        inner.log_card.set_visible(true);
    }
    if upgradable_changed {
        rebuild_apt_rows(inner);
    }
    sync_ui(inner);
    let _ = crate::ui::theme::reload_desktop_glass_css();

    if done.delayed_fast_refresh {
        let wk = Rc::downgrade(inner);
        glib::timeout_add_local_once(Duration::from_millis(900), move || {
            if let Some(rc) = wk.upgrade() {
                start_fast_state_scan(&rc);
            }
        });
    }
}

fn clear_box_children(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn rebuild_apt_rows(inner: &SoftwareUpdatesInner) {
    clear_box_children(&inner.apt_list_box);
    let pkgs = inner.state.borrow().upgradable.clone();

    if pkgs.is_empty() {
        let empty_lbl = gtk4::Label::new(Some(
            "All installed packages are up to date with cached APT repositories.",
        ));
        empty_lbl.add_css_class("label-sm-muted");
        empty_lbl.set_halign(gtk4::Align::Start);
        empty_lbl.set_margin_top(4);
        empty_lbl.set_margin_bottom(4);
        inner.apt_list_box.append(&empty_lbl);
        return;
    }

    for pkg in pkgs.iter().take(MAX_DISPLAYED_APT_ROWS) {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row.add_css_class("st-interval-row");

        let name_lbl = gtk4::Label::new(Some(&sanitize_display_text(&pkg.name)));
        name_lbl.add_css_class("mono-sm");
        name_lbl.set_halign(gtk4::Align::Start);
        name_lbl.set_width_chars(18);
        name_lbl.set_max_width_chars(26);
        name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let ver_txt = format!(
            "{} -> {}",
            sanitize_display_text(&pkg.installed_version),
            sanitize_display_text(&pkg.candidate_version)
        );
        let ver_lbl = gtk4::Label::new(Some(&ver_txt));
        ver_lbl.add_css_class("mono-xs-muted");
        ver_lbl.set_hexpand(true);
        ver_lbl.set_halign(gtk4::Align::Fill);
        ver_lbl.set_xalign(0.0);
        ver_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let badge = if pkg.is_security {
            StatusBadge::new(BadgeTone::Warning, true, "Security")
        } else {
            StatusBadge::new(BadgeTone::Info, true, "Update")
        };

        row.append(&name_lbl);
        row.append(&ver_lbl);
        row.append(badge.widget());
        inner.apt_list_box.append(&row);
    }
}

fn set_active_cls(btn: &gtk4::Button, active: bool) {
    if active {
        btn.add_css_class("active");
    } else {
        btn.remove_css_class("active");
    }
}

fn sync_ui(inner: &SoftwareUpdatesInner) {
    let (active_mode, bt_on, active_tab, upg_count, sec_count, busy, apt_scanning, headline, packs) = {
        let st = inner.state.borrow();
        let sec = st.upgradable.iter().filter(|p| p.is_security).count();
        (
            st.active_mode,
            st.bluetooth_active,
            st.active_tab,
            st.upgradable.len(),
            sec,
            st.job_in_flight,
            st.apt_scan_in_flight,
            st.headline.clone(),
            st.packs.clone(),
        )
    };

    for (m, btn) in &inner.mode_buttons {
        set_active_cls(btn, *m == active_mode);
        btn.set_sensitive(!busy);
    }
    inner.mode_summary_lbl.set_text(active_mode.summary());

    if bt_on {
        inner.bt_badge.set_state(BadgeTone::Info, "Active");
        inner.bt_toggle_btn.set_label("Turn Off");
    } else {
        inner.bt_badge.set_state(BadgeTone::Muted, "Off");
        inner.bt_toggle_btn.set_label("Turn On");
    }
    inner.bt_toggle_btn.set_sensitive(!busy);

    for (t, btn) in &inner.tab_buttons {
        set_active_cls(btn, *t == active_tab);
    }
    inner
        .tab_stack
        .set_visible_child_name(active_tab.stack_name());

    let apt_busy = busy || apt_scanning;
    if busy {
        inner
            .apt_status_badge
            .set_state(BadgeTone::Info, "Working…");
    } else if apt_scanning {
        inner
            .apt_status_badge
            .set_state(BadgeTone::Info, "Scanning…");
    } else if upg_count == 0 {
        inner
            .apt_status_badge
            .set_state(BadgeTone::Success, "Up to Date");
    } else if sec_count > 0 {
        inner.apt_status_badge.set_state(
            BadgeTone::Warning,
            &format!("{upg_count} Updates ({sec_count} Sec)"),
        );
    } else {
        inner
            .apt_status_badge
            .set_state(BadgeTone::Info, &format!("{upg_count} Updates"));
    }
    inner.apt_summary_lbl.set_text(&headline);
    inner.apt_scan_btn.set_sensitive(!apt_busy);
    inner.apt_refresh_btn.set_sensitive(!apt_busy);
    inner
        .apt_upgrade_btn
        .set_sensitive(!apt_busy && upg_count > 0);
    inner.log_close_btn.set_sensitive(!busy);

    let mut tinydroid_installed = false;
    let mut tinydroid_running = false;
    let mut android_installed = false;
    let mut android_running = false;
    let mut wine_installed = false;
    let mut wine_running = false;

    for card in &inner.pack_cards {
        let probe = packs.iter().find(|p| p.id == card.id);
        match probe {
            Some(p) if p.fully_installed => {
                card.badge.set_state(BadgeTone::Success, "Installed");
                card.action_btn.set_label(if card.id == PackId::DevAgy {
                    "Upgrade"
                } else {
                    "Reinstall"
                });
                card.uninstall_btn.set_visible(true);
                card.uninstall_btn.set_sensitive(!busy);
                if card.id == PackId::AndroidTinydroid {
                    tinydroid_installed = true;
                    tinydroid_running = p.tinydroid_running;
                } else if card.id == PackId::AndroidWaydroid {
                    android_installed = true;
                    android_running = p.android_running;
                } else if card.id == PackId::WindowsWine {
                    wine_installed = true;
                    wine_running = p.wine_running;
                }
            }
            Some(p) if p.installed_count > 0 => {
                card.badge.set_state(
                    BadgeTone::Info,
                    &format!("{}/{} Tools", p.installed_count, p.total_count),
                );
                card.action_btn.set_label(card.default_label);
                card.uninstall_btn.set_visible(false);
            }
            _ => {
                card.badge.set_state(BadgeTone::Muted, "Available");
                card.action_btn.set_label(card.default_label);
                card.uninstall_btn.set_visible(false);
            }
        }
        card.action_btn.set_sensitive(!busy);
    }

    if !tinydroid_installed {
        inner
            .tinydroid_runtime_badge
            .set_state(BadgeTone::Muted, "Not Installed");
    } else if tinydroid_running {
        inner
            .tinydroid_runtime_badge
            .set_state(BadgeTone::Success, "Running");
    } else {
        inner
            .tinydroid_runtime_badge
            .set_state(BadgeTone::Info, "Idle (0 MB RAM)");
    }
    inner
        .tinydroid_run_apk_btn
        .set_sensitive(!busy && tinydroid_installed);
    inner
        .tinydroid_launch_btn
        .set_sensitive(!busy && tinydroid_installed);
    inner
        .tinydroid_stop_btn
        .set_sensitive(!busy && tinydroid_installed);

    if !android_installed {
        inner
            .android_runtime_badge
            .set_state(BadgeTone::Muted, "Not Installed");
    } else if android_running {
        inner
            .android_runtime_badge
            .set_state(BadgeTone::Success, "Running");
    } else {
        inner
            .android_runtime_badge
            .set_state(BadgeTone::Muted, "Stopped (0 MB RAM)");
    }
    inner
        .android_launch_btn
        .set_sensitive(!busy && android_installed);
    inner
        .android_stop_btn
        .set_sensitive(!busy && android_installed);
    inner
        .android_apk_btn
        .set_sensitive(!busy && android_installed);

    if !wine_installed {
        inner
            .wine_runtime_badge
            .set_state(BadgeTone::Muted, "Not Installed");
    } else if wine_running {
        inner
            .wine_runtime_badge
            .set_state(BadgeTone::Success, "Running (wineserver)");
    } else {
        inner
            .wine_runtime_badge
            .set_state(BadgeTone::Info, "Idle (0 MB RAM)");
    }
    inner
        .wine_run_exe_btn
        .set_sensitive(!busy && wine_installed);
    inner.wine_cfg_btn.set_sensitive(!busy && wine_installed);
    inner.wine_stop_btn.set_sensitive(!busy && wine_installed);
}
