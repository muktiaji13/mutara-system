// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Asynchronous, daemon-free worker for MutaraOS v0.3.0 Software & Updates:
// OS Environment Modes, Bluetooth radio state, on-demand APT updates, modular
// Developer Toolchains, Kali-Sec Packs, and Waydroid + Cage Android (.apk) runtime.

use crate::utils::format::sanitize_display_text;
use mutara_tuner::sysadmin::{
    parse_apt_upgradable_output, OsEnvMode, PackId, UpgradablePackage,
};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

const DEFAULT_PROFILE_BIN: &str = "/usr/local/bin/mutara-profile";
const DEFAULT_BLUETOOTH_BIN: &str = "/usr/local/bin/mutara-bluetooth";
const DEFAULT_ANDROID_BIN: &str = "/usr/local/bin/mutara-android";
const DEFAULT_SYSADMIN_HELPER_BIN: &str = "/usr/libexec/mutara-sysadmin-helper";

pub const MAX_LOG_LINES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackProbeState {
    pub id: PackId,
    pub installed_count: usize,
    pub total_count: usize,
    pub fully_installed: bool,
    pub android_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftwareStateSnapshot {
    pub active_mode: OsEnvMode,
    pub bluetooth_active: bool,
    pub upgradable: Vec<UpgradablePackage>,
    pub packs: Vec<PackProbeState>,
}

#[derive(Debug, Clone)]
pub enum SoftwareActionRequest {
    ScanState,
    ApplyMode(OsEnvMode),
    SetBluetooth(bool),
    RefreshAptAndScan,
    UpgradeAllApt,
    InstallPack(PackId),
    AndroidControl { launch: bool },
    InstallApk(PathBuf),
}

#[derive(Debug, Clone)]
pub struct SoftwareActionCompletion {
    pub snapshot: SoftwareStateSnapshot,
    pub success: bool,
    pub headline: String,
    pub log_output: String,
    pub open_log_drawer: bool,
}

pub fn resolve_active_profile_file() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("MUTARA_ACTIVE_PROFILE_FILE") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".config/mutara/active-profile"))
}

pub fn read_persisted_os_mode() -> OsEnvMode {
    resolve_active_profile_file()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| OsEnvMode::from_slug(&raw))
        .unwrap_or(OsEnvMode::Daily)
}

fn resolve_bin_override(env_key: &str, default_path: &str) -> String {
    match std::env::var(env_key) {
        Ok(raw) if !raw.trim().is_empty() => raw.trim().to_string(),
        _ => default_path.to_string(),
    }
}

fn resolve_sysadmin_helper() -> (bool, String) {
    match std::env::var("MUTARA_SYSADMIN_HELPER_BIN") {
        Ok(raw) if !raw.trim().is_empty() => (false, raw.trim().to_string()),
        _ => (true, DEFAULT_SYSADMIN_HELPER_BIN.to_string()),
    }
}

pub fn probe_bluetooth_active() -> bool {
    let bt_bin = resolve_bin_override("MUTARA_BLUETOOTH_BIN", DEFAULT_BLUETOOTH_BIN);
    if Path::new(&bt_bin).is_file() {
        if let Ok(out) = Command::new(&bt_bin).arg("status").output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            return txt.trim().eq_ignore_ascii_case("on")
                || txt.trim().eq_ignore_ascii_case("active");
        }
    }
    Command::new("systemctl")
        .args(["is-active", "--quiet", "bluetooth.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn candidate_search_dirs() -> Vec<PathBuf> {
    if let Ok(override_dir) = std::env::var("MUTARA_PROBE_PATH_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return vec![PathBuf::from(trimmed)];
        }
    }
    let mut dirs = Vec::with_capacity(8);
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        let h = PathBuf::from(home);
        dirs.push(h.join(".cargo/bin"));
        dirs.push(h.join(".local/bin"));
    }
    for sys in [
        "/usr/local/sbin",
        "/usr/local/bin",
        "/usr/sbin",
        "/usr/bin",
        "/sbin",
        "/bin",
    ] {
        dirs.push(PathBuf::from(sys));
    }
    dirs
}

fn binary_exists_in_dirs(bin_name: &str, dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|d| d.join(bin_name).is_file())
}

fn probe_android_running() -> bool {
    let android_bin = resolve_bin_override("MUTARA_ANDROID_BIN", DEFAULT_ANDROID_BIN);
    if Path::new(&android_bin).is_file() {
        if let Ok(out) = Command::new(&android_bin).arg("status").output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            return txt.trim().eq_ignore_ascii_case("running")
                || txt.trim().eq_ignore_ascii_case("active");
        }
    }
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return false;
    }
    Command::new("systemctl")
        .args(["is-active", "--quiet", "waydroid-container.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_all_packs() -> Vec<PackProbeState> {
    let dirs = candidate_search_dirs();
    let mut out = Vec::with_capacity(PackId::ALL.len());
    for id in PackId::ALL {
        let probes = id.probe_binaries();
        let total_count = probes.len();
        let installed_count = probes
            .iter()
            .filter(|b| binary_exists_in_dirs(b, &dirs))
            .count();
        let fully_installed = total_count > 0 && installed_count == total_count;
        let android_running = if id == PackId::AndroidWaydroid && fully_installed {
            probe_android_running()
        } else {
            false
        };
        out.push(PackProbeState {
            id,
            installed_count,
            total_count,
            fully_installed,
            android_running,
        });
    }
    out
}

pub fn collect_cached_apt_upgrades() -> Vec<UpgradablePackage> {
    if let Ok(sim_file) = std::env::var("MUTARA_APT_SIM_FILE") {
        let trimmed = sim_file.trim();
        if !trimmed.is_empty() {
            return fs::read_to_string(trimmed)
                .map(|txt| parse_apt_upgradable_output(&txt))
                .unwrap_or_default();
        }
    }
    match Command::new("apt-get")
        .args(["-s", "upgrade"])
        .env("LC_ALL", "C.UTF-8")
        .output()
    {
        Ok(out) => {
            let txt = String::from_utf8_lossy(&out.stdout);
            parse_apt_upgradable_output(&txt)
        }
        Err(_) => Vec::new(),
    }
}

pub fn collect_software_snapshot() -> SoftwareStateSnapshot {
    SoftwareStateSnapshot {
        active_mode: read_persisted_os_mode(),
        bluetooth_active: probe_bluetooth_active(),
        upgradable: collect_cached_apt_upgrades(),
        packs: probe_all_packs(),
    }
}

fn run_external_command(program: &str, args: &[&str]) -> (i32, String) {
    match Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .output()
    {
        Ok(out) => {
            let code = out.status.code().unwrap_or(1);
            let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
            if !out.stderr.is_empty() {
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                combined.push_str(&String::from_utf8_lossy(&out.stderr));
            }
            (code, combined)
        }
        Err(err) => (
            127,
            format!("Unable to execute {}: {}", sanitize_display_text(program), err),
        ),
    }
}

fn run_privileged_helper(args: &[&str]) -> (i32, String) {
    let (use_pkexec, helper_bin) = resolve_sysadmin_helper();
    if !Path::new(&helper_bin).is_file() {
        return (
            127,
            format!(
                "SysAdmin helper unavailable at {} (available on live MutaraOS).",
                sanitize_display_text(&helper_bin)
            ),
        );
    }
    if use_pkexec {
        let mut pk_args = Vec::with_capacity(1 + args.len());
        pk_args.push(helper_bin.as_str());
        pk_args.extend_from_slice(args);
        run_external_command("pkexec", &pk_args)
    } else {
        run_external_command(&helper_bin, args)
    }
}

pub fn clamp_log_lines(existing: &mut VecDeque<String>, incoming: &str) -> String {
    for line in incoming.lines() {
        let clean = sanitize_display_text(line);
        if clean.is_empty() {
            continue;
        }
        if existing.len() >= MAX_LOG_LINES {
            existing.pop_front();
        }
        existing.push_back(clean);
    }
    let mut out = String::new();
    for (idx, l) in existing.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(l);
    }
    out
}

fn execute_request_blocking(req: SoftwareActionRequest) -> SoftwareActionCompletion {
    match req {
        SoftwareActionRequest::ScanState => {
            let snap = collect_software_snapshot();
            let count = snap.upgradable.len();
            let headline = if count == 0 {
                "Package cache is up to date.".to_string()
            } else {
                format!("{count} package update(s) available in cached APT lists.")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: true,
                headline,
                log_output: String::new(),
                open_log_drawer: false,
            }
        }
        SoftwareActionRequest::ApplyMode(mode) => {
            let prof_bin = resolve_bin_override("MUTARA_PROFILE_BIN", DEFAULT_PROFILE_BIN);
            let (code, out) = if Path::new(&prof_bin).is_file() {
                run_external_command(&prof_bin, &["apply", mode.slug()])
            } else {
                if let Some(pfile) = resolve_active_profile_file() {
                    if let Some(parent) = pfile.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let _ = fs::write(&pfile, format!("{}\n", mode.slug()));
                }
                (
                    0,
                    format!(
                        "Saved '{}' environment mode ({}).",
                        mode.label(),
                        sanitize_display_text(&prof_bin)
                    ),
                )
            };
            let snap = collect_software_snapshot();
            let ok = code == 0;
            let headline = if ok {
                format!("Active OS mode: {} — {}", mode.label(), mode.summary())
            } else if code == 126 || code == 127 {
                format!(
                    "User-session '{}' mode applied (privileged service step skipped).",
                    mode.label()
                )
            } else {
                format!("Failed applying '{}' mode (exit {code}).", mode.label())
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: ok || code == 126,
                headline,
                log_output: out,
                open_log_drawer: !ok && code != 126,
            }
        }
        SoftwareActionRequest::SetBluetooth(enable) => {
            let bt_bin = resolve_bin_override("MUTARA_BLUETOOTH_BIN", DEFAULT_BLUETOOTH_BIN);
            let arg = if enable { "on" } else { "off" };
            let (code, out) = if Path::new(&bt_bin).is_file() {
                run_external_command(&bt_bin, &[arg])
            } else {
                run_privileged_helper(&["bluetooth", arg])
            };
            let snap = collect_software_snapshot();
            let headline = if code == 0 {
                if enable {
                    "Bluetooth service activated on demand.".to_string()
                } else {
                    "Bluetooth service stopped and radio powered off.".to_string()
                }
            } else if code == 126 {
                "Authentication dismissed — Bluetooth state unchanged.".to_string()
            } else {
                format!("Bluetooth action '{arg}' returned exit {code}.")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0 && code != 126,
            }
        }
        SoftwareActionRequest::RefreshAptAndScan => {
            let (code, out) = run_privileged_helper(&["apt-refresh"]);
            let snap = collect_software_snapshot();
            let count = snap.upgradable.len();
            let headline = if code == 0 {
                if count == 0 {
                    "APT repositories refreshed — all packages are up to date.".to_string()
                } else {
                    format!("APT repositories refreshed — {count} update(s) ready to install.")
                }
            } else if code == 126 {
                "Authentication dismissed — showing cached APT package state.".to_string()
            } else {
                format!("APT repository refresh failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 126,
            }
        }
        SoftwareActionRequest::UpgradeAllApt => {
            let (code, out) = run_privileged_helper(&["apt-upgrade"]);
            let snap = collect_software_snapshot();
            let headline = if code == 0 {
                "System package upgrade completed cleanly.".to_string()
            } else if code == 126 {
                "Authentication dismissed — system upgrade cancelled.".to_string()
            } else {
                format!("System package upgrade failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
            }
        }
        SoftwareActionRequest::InstallPack(pack) => {
            let (code, out) = if pack.requires_root_helper() {
                run_privileged_helper(&["install-pack", pack.slug()])
            } else {
                let prof_bin = resolve_bin_override("MUTARA_PROFILE_BIN", DEFAULT_PROFILE_BIN);
                let install_slug = match pack {
                    PackId::DevAgy => "agy",
                    _ => pack.slug(),
                };
                if Path::new(&prof_bin).is_file() {
                    run_external_command(&prof_bin, &["install", install_slug])
                } else {
                    (
                        127,
                        format!(
                            "mutara-profile unavailable at {} (available on live MutaraOS).",
                            sanitize_display_text(&prof_bin)
                        ),
                    )
                }
            };
            let snap = collect_software_snapshot();
            let headline = if code == 0 {
                format!("Installed '{}' successfully.", pack.title())
            } else if code == 126 {
                format!("Authentication dismissed — '{}' was not installed.", pack.title())
            } else {
                format!("Installation of '{}' returned exit {code}.", pack.title())
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
            }
        }
        SoftwareActionRequest::AndroidControl { launch } => {
            let android_bin = resolve_bin_override("MUTARA_ANDROID_BIN", DEFAULT_ANDROID_BIN);
            let (code, out) = if launch {
                if Path::new(&android_bin).is_file() {
                    match Command::new(&android_bin).arg("launch").spawn() {
                        Ok(_) => (
                            0,
                            "Launching Waydroid Android window inside Cage X11 kiosk…".to_string(),
                        ),
                        Err(e) => (1, format!("Failed launching mutara-android: {e}")),
                    }
                } else {
                    (
                        127,
                        format!(
                            "mutara-android unavailable at {}.",
                            sanitize_display_text(&android_bin)
                        ),
                    )
                }
            } else if Path::new(&android_bin).is_file() {
                run_external_command(&android_bin, &["stop"])
            } else {
                run_privileged_helper(&["android", "stop"])
            };
            let snap = collect_software_snapshot();
            let headline = if code == 0 {
                if launch {
                    "Waydroid + Cage X11 Android window launched.".to_string()
                } else {
                    "Android container stopped (0 MB background RAM).".to_string()
                }
            } else {
                format!("Android action failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: !launch || code != 0,
            }
        }
        SoftwareActionRequest::InstallApk(apk_path) => {
            let android_bin = resolve_bin_override("MUTARA_ANDROID_BIN", DEFAULT_ANDROID_BIN);
            let apk_str = apk_path.to_string_lossy().into_owned();
            let (code, out) = if Path::new(&android_bin).is_file() {
                run_external_command(&android_bin, &["install-apk", &apk_str])
            } else {
                (
                    127,
                    format!(
                        "mutara-android unavailable at {} — install Android Subsystem first.",
                        sanitize_display_text(&android_bin)
                    ),
                )
            };
            let snap = collect_software_snapshot();
            let fname = apk_path
                .file_name()
                .map(|n| sanitize_display_text(&n.to_string_lossy()))
                .unwrap_or_else(|| "package.apk".to_string());
            let headline = if code == 0 {
                format!("Installed '{fname}' into Waydroid and registered Whisker Menu launcher.")
            } else {
                format!("APK installation for '{fname}' exited with status {code}.")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
            }
        }
    }
}

pub struct SoftwareUpdatesWorker {
    busy: Arc<AtomicBool>,
    events_rx: Mutex<mpsc::Receiver<SoftwareActionCompletion>>,
    events_tx: mpsc::Sender<SoftwareActionCompletion>,
}

impl SoftwareUpdatesWorker {
    pub fn new() -> Self {
        let (events_tx, events_rx) = mpsc::channel();
        Self {
            busy: Arc::new(AtomicBool::new(false)),
            events_rx: Mutex::new(events_rx),
            events_tx,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    pub fn dispatch(&self, req: SoftwareActionRequest) -> bool {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        let tx = self.events_tx.clone();
        let busy_flag = Arc::clone(&self.busy);
        let spawned = thread::Builder::new()
            .name("mutara-swupd".to_string())
            .spawn(move || {
                let result = execute_request_blocking(req);
                busy_flag.store(false, Ordering::SeqCst);
                let _ = tx.send(result);
            });
        if spawned.is_err() {
            self.busy.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub fn try_recv(&self) -> Option<SoftwareActionCompletion> {
        let guard = match self.events_rx.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.try_recv().ok()
    }
}

impl Default for SoftwareUpdatesWorker {
    fn default() -> Self {
        Self::new()
    }
}
