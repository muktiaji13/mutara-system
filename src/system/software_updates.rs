// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Asynchronous, daemon-free worker for MutaraOS v0.3.0 Software & Updates:
// OS Environment Modes, Bluetooth radio state, on-demand APT updates, modular
// Developer Toolchains, Kali-Sec Packs, and Waydroid + Cage Android (.apk) runtime.

use crate::utils::format::sanitize_display_text;
use mutara_tuner::sysadmin::{parse_apt_upgradable_output, OsEnvMode, PackId, UpgradablePackage};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

const DEFAULT_PROFILE_BIN: &str = "/usr/local/bin/mutara-profile";
const DEFAULT_BLUETOOTH_BIN: &str = "/usr/local/bin/mutara-bluetooth";
const DEFAULT_TINYDROID_BIN: &str = "/usr/local/bin/mutara-tinydroid";
const DEFAULT_ANDROID_BIN: &str = "/usr/local/bin/mutara-android";
const DEFAULT_WINE_WRAPPER_BIN: &str = "/usr/local/bin/mutara-wine";
const DEFAULT_SYSADMIN_HELPER_BIN: &str = "/usr/libexec/mutara-sysadmin-helper";
const DEFAULT_WAYDROID_CFG_PATH: &str = "/var/lib/waydroid/waydroid.cfg";

pub const MAX_LOG_LINES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackProbeState {
    pub id: PackId,
    pub installed_count: usize,
    pub total_count: usize,
    pub fully_installed: bool,
    pub tinydroid_running: bool,
    pub android_running: bool,
    pub wine_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftwareStateSnapshot {
    pub active_mode: OsEnvMode,
    pub bluetooth_active: bool,
    pub upgradable: Option<Vec<UpgradablePackage>>,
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
    UninstallPack(PackId),
    TinydroidControl { launch: bool },
    RunTinydroidApk(PathBuf),
    AndroidControl { launch: bool },
    InstallApk(PathBuf),
    RunExe(PathBuf),
    WineCfg,
    WineStop,
}

#[derive(Debug, Clone)]
pub struct SoftwareActionCompletion {
    pub snapshot: SoftwareStateSnapshot,
    pub success: bool,
    pub headline: String,
    pub log_output: String,
    pub open_log_drawer: bool,
    pub delayed_fast_refresh: bool,
}

#[derive(Debug, Clone)]
pub enum SoftwareWorkerEvent {
    LogLine(String),
    Completed(SoftwareActionCompletion),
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
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return false;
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
    let mut dirs = Vec::with_capacity(16);
    if let Ok(td_dir) = std::env::var("MUTARA_TINYDROID_DIR") {
        let t = td_dir.trim();
        if !t.is_empty() {
            dirs.push(PathBuf::from(t));
        }
    }
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        let h = PathBuf::from(home);
        dirs.push(h.join(".cargo/bin"));
        dirs.push(h.join(".local/bin"));
        dirs.push(h.join(".gemini/bin"));
        dirs.push(h.join(".local/share/flutter/bin"));
        dirs.push(h.join(".local/share/tinydroid"));
    }
    if let Some(path_os) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&path_os) {
            if !p.as_os_str().is_empty() && !dirs.iter().any(|x| x == &p) {
                dirs.push(p);
            }
        }
    }
    for sys in [
        "/opt/flutter/bin",
        "/opt/tinydroid",
        "/usr/local/sbin",
        "/usr/local/bin",
        "/usr/sbin",
        "/usr/bin",
        "/sbin",
        "/bin",
    ] {
        let sp = PathBuf::from(sys);
        if !dirs.iter().any(|x| x == &sp) {
            dirs.push(sp);
        }
    }
    dirs
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

fn find_binary_in_dirs(bin_name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .map(|d| d.join(bin_name))
        .find(|p| is_executable_file(p))
}

fn binary_exists_in_dirs(bin_name: &str, dirs: &[PathBuf]) -> bool {
    find_binary_in_dirs(bin_name, dirs).is_some()
}

fn node_is_at_least_v20(dirs: &[PathBuf]) -> bool {
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return true;
    }
    let Some(node_bin) = find_binary_in_dirs("node", dirs) else {
        return false;
    };
    let Ok(out) = Command::new(node_bin).arg("--version").output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let trimmed = raw.trim().trim_start_matches('v');
    trimmed
        .split('.')
        .next()
        .and_then(|maj| maj.parse::<u32>().ok())
        .is_some_and(|maj| maj >= 20)
}

fn probe_tinydroid_running() -> bool {
    let td_bin = resolve_bin_override("MUTARA_TINYDROID_BIN", DEFAULT_TINYDROID_BIN);
    if Path::new(&td_bin).is_file() {
        if let Ok(out) = Command::new(&td_bin).arg("status").output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            return txt.trim().eq_ignore_ascii_case("running")
                || txt.trim().eq_ignore_ascii_case("active");
        }
    }
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return false;
    }
    Command::new("pgrep")
        .args(["-x", "tinydroid"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn stage_user_fuse_file_if_needed(input: &Path, sub_dir: &str) -> Result<PathBuf, String> {
    use std::os::unix::fs::OpenOptionsExt;

    let raw = input.to_string_lossy();
    let is_xdg_doc = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .is_some_and(|r| raw.starts_with(&format!("{}/doc/", r.trim_end_matches('/'))));
    let is_fuse = raw.starts_with("/run/user/") || raw.contains("/gvfs/") || is_xdg_doc;
    if !is_fuse {
        return Ok(input.to_path_buf());
    }
    let cache_base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".cache"))
        })
        .unwrap_or_else(std::env::temp_dir);
    let stage_dir = cache_base.join("mutara-control-center").join(sub_dir);
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed creating staging dir {}: {e}", stage_dir.display()))?;
    if fs::symlink_metadata(&stage_dir)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(true)
    {
        return Err(format!(
            "Refusing symlinked staging dir {}",
            stage_dir.display()
        ));
    }
    let fname = input
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("staged.bin");
    let safe_name: String = fname
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let leaf = if safe_name.is_empty() {
        "staged.bin"
    } else {
        safe_name.as_str()
    };
    let dst = stage_dir.join(leaf);
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dst = stage_dir.join(format!(".{leaf}.{pid}.{nanos}.tmp"));

    let mut src_f =
        fs::File::open(input).map_err(|e| format!("Failed opening portal file: {e}"))?;
    let mut tmp_f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&tmp_dst)
        .map_err(|e| format!("Failed creating staging file: {e}"))?;
    if let Err(e) = std::io::copy(&mut src_f, &mut tmp_f) {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!("Failed copying portal file: {e}"));
    }
    drop(tmp_f);
    let _ = fs::remove_file(&dst);
    if let Err(e) = fs::rename(&tmp_dst, &dst) {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!("Failed finalizing staged portal file: {e}"));
    }
    Ok(dst)
}

fn cpp_gtk_headers_exist() -> bool {
    if let Ok(raw) = std::env::var("MUTARA_PROBE_INCLUDE_DIR") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let inc = Path::new(trimmed);
            return inc.join("gtk-3.0/gtk/gtk.h").is_file() && inc.join("lzma.h").is_file();
        }
    }
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return true;
    }
    let inc = Path::new("/usr/include");
    inc.join("gtk-3.0/gtk/gtk.h").is_file() && inc.join("lzma.h").is_file()
}

fn waydroid_cfg_exists() -> bool {
    if let Ok(raw) = std::env::var("MUTARA_WAYDROID_CFG_PATH") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Path::new(trimmed).is_file();
        }
    }
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return true;
    }
    Path::new(DEFAULT_WAYDROID_CFG_PATH).is_file()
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

fn probe_wine_running() -> bool {
    let wine_bin = resolve_bin_override("MUTARA_WINE_WRAPPER_BIN", DEFAULT_WINE_WRAPPER_BIN);
    if Path::new(&wine_bin).is_file() {
        if let Ok(out) = Command::new(&wine_bin).arg("status").output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            return txt.trim().eq_ignore_ascii_case("running")
                || txt.trim().eq_ignore_ascii_case("active");
        }
    }
    if std::env::var_os("MUTARA_PROBE_PATH_DIR").is_some() {
        return false;
    }
    Command::new("pgrep")
        .args(["-x", "wineserver"])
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
        let base_installed = total_count > 0 && installed_count == total_count;
        let fully_installed = if id == PackId::AndroidWaydroid {
            base_installed && waydroid_cfg_exists()
        } else if id == PackId::DevNode {
            base_installed && node_is_at_least_v20(&dirs)
        } else if id == PackId::DevCppGtk {
            base_installed && cpp_gtk_headers_exist()
        } else {
            base_installed
        };
        let tinydroid_running = if id == PackId::AndroidTinydroid && fully_installed {
            probe_tinydroid_running()
        } else {
            false
        };
        let android_running = if id == PackId::AndroidWaydroid && fully_installed {
            probe_android_running()
        } else {
            false
        };
        let wine_running = if id == PackId::WindowsWine && fully_installed {
            probe_wine_running()
        } else {
            false
        };
        out.push(PackProbeState {
            id,
            installed_count,
            total_count,
            fully_installed,
            tinydroid_running,
            android_running,
            wine_running,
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

pub fn collect_fast_software_snapshot() -> SoftwareStateSnapshot {
    SoftwareStateSnapshot {
        active_mode: read_persisted_os_mode(),
        bluetooth_active: probe_bluetooth_active(),
        upgradable: None,
        packs: probe_all_packs(),
    }
}

pub fn collect_software_snapshot() -> SoftwareStateSnapshot {
    SoftwareStateSnapshot {
        active_mode: read_persisted_os_mode(),
        bluetooth_active: probe_bluetooth_active(),
        upgradable: Some(collect_cached_apt_upgrades()),
        packs: probe_all_packs(),
    }
}

fn emit_log_lines(tx: &mpsc::Sender<SoftwareWorkerEvent>, text: &str) {
    for line in text.lines() {
        let clean = sanitize_display_text(line);
        if !clean.is_empty() {
            let _ = tx.send(SoftwareWorkerEvent::LogLine(clean));
        }
    }
}

fn push_bounded_tail(buf: &mut VecDeque<String>, line: String) {
    if buf.len() >= MAX_LOG_LINES {
        buf.pop_front();
    }
    buf.push_back(line);
}

fn join_deque_lines(lines: &VecDeque<String>) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

fn run_external_command_streaming(
    program: &str,
    args: &[&str],
    tx: &mpsc::Sender<SoftwareWorkerEvent>,
) -> (i32, String) {
    let mut child = match Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(err) => {
            let msg = format!(
                "Unable to execute {}: {}",
                sanitize_display_text(program),
                err
            );
            emit_log_lines(tx, &msg);
            return (127, msg);
        }
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let tx_out = tx.clone();
    let tx_err = tx.clone();

    let out_handle = thread::spawn(move || {
        let mut tail = VecDeque::with_capacity(64);
        if let Some(pipe) = stdout_pipe {
            let reader = BufReader::new(pipe);
            for line_res in reader.lines() {
                match line_res {
                    Ok(line) => {
                        let clean = sanitize_display_text(&line);
                        if !clean.is_empty() {
                            let _ = tx_out.send(SoftwareWorkerEvent::LogLine(clean.clone()));
                            push_bounded_tail(&mut tail, clean);
                        }
                    }
                    Err(_) => break,
                }
            }
        }
        tail
    });

    let err_handle = thread::spawn(move || {
        let mut tail = VecDeque::with_capacity(64);
        if let Some(pipe) = stderr_pipe {
            let reader = BufReader::new(pipe);
            for line_res in reader.lines() {
                match line_res {
                    Ok(line) => {
                        let clean = sanitize_display_text(&line);
                        if !clean.is_empty() {
                            let _ = tx_err.send(SoftwareWorkerEvent::LogLine(clean.clone()));
                            push_bounded_tail(&mut tail, clean);
                        }
                    }
                    Err(_) => break,
                }
            }
        }
        tail
    });

    let code = child.wait().ok().and_then(|st| st.code()).unwrap_or(1);
    let mut merged = out_handle.join().unwrap_or_default();
    let err_tail = err_handle.join().unwrap_or_default();
    for line in err_tail {
        push_bounded_tail(&mut merged, line);
    }
    (code, join_deque_lines(&merged))
}

fn run_privileged_helper_streaming(
    args: &[&str],
    tx: &mpsc::Sender<SoftwareWorkerEvent>,
) -> (i32, String) {
    let (use_pkexec, helper_bin) = resolve_sysadmin_helper();
    if !Path::new(&helper_bin).is_file() {
        let msg = format!(
            "SysAdmin helper unavailable at {} (available on live MutaraOS).",
            sanitize_display_text(&helper_bin)
        );
        emit_log_lines(tx, &msg);
        return (127, msg);
    }
    if use_pkexec {
        let mut pk_args = Vec::with_capacity(1 + args.len());
        pk_args.push(helper_bin.as_str());
        pk_args.extend_from_slice(args);
        run_external_command_streaming("pkexec", &pk_args, tx)
    } else {
        run_external_command_streaming(&helper_bin, args, tx)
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
    join_deque_lines(existing)
}

fn spawn_detached_reaped(program: &str, args: &[&str]) -> Result<(), std::io::Error> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let _ = thread::Builder::new()
        .name("mutara-reap".to_string())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

fn execute_request_blocking(
    req: SoftwareActionRequest,
    tx: &mpsc::Sender<SoftwareWorkerEvent>,
) -> SoftwareActionCompletion {
    match req {
        SoftwareActionRequest::ScanState => {
            let snap = collect_software_snapshot();
            let count = snap.upgradable.as_ref().map(|u| u.len()).unwrap_or(0);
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
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::ApplyMode(mode) => {
            let prof_bin = resolve_bin_override("MUTARA_PROFILE_BIN", DEFAULT_PROFILE_BIN);
            let (code, out) = if Path::new(&prof_bin).is_file() {
                run_external_command_streaming(&prof_bin, &["apply", mode.slug()], tx)
            } else {
                if let Some(pfile) = resolve_active_profile_file() {
                    if let Some(parent) = pfile.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let _ = fs::write(&pfile, format!("{}\n", mode.slug()));
                }
                let msg = format!(
                    "Saved '{}' environment mode ({}).",
                    mode.label(),
                    sanitize_display_text(&prof_bin)
                );
                emit_log_lines(tx, &msg);
                (0, msg)
            };
            let snap = collect_fast_software_snapshot();
            let ok = code == 0;
            let headline = if ok {
                format!("Active OS mode: {} - {}", mode.label(), mode.summary())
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
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::SetBluetooth(enable) => {
            let bt_bin = resolve_bin_override("MUTARA_BLUETOOTH_BIN", DEFAULT_BLUETOOTH_BIN);
            let arg = if enable { "on" } else { "off" };
            let (code, out) = if Path::new(&bt_bin).is_file() {
                run_external_command_streaming(&bt_bin, &[arg], tx)
            } else {
                run_privileged_helper_streaming(&["bluetooth", arg], tx)
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                if enable {
                    "Bluetooth service activated on demand.".to_string()
                } else {
                    "Bluetooth service stopped and radio powered off.".to_string()
                }
            } else if code == 126 {
                "Authentication dismissed - Bluetooth state unchanged.".to_string()
            } else {
                format!("Bluetooth action '{arg}' returned exit {code}.")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0 && code != 126,
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::RefreshAptAndScan => {
            let (code, out) = run_privileged_helper_streaming(&["apt-refresh"], tx);
            let snap = collect_software_snapshot();
            let count = snap.upgradable.as_ref().map(|u| u.len()).unwrap_or(0);
            let headline = if code == 0 {
                if count == 0 {
                    "APT repositories refreshed - all packages are up to date.".to_string()
                } else {
                    format!("APT repositories refreshed - {count} update(s) ready to install.")
                }
            } else if code == 126 {
                "Authentication dismissed - showing cached APT package state.".to_string()
            } else {
                format!("APT repository refresh failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 126,
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::UpgradeAllApt => {
            let (code, out) = run_privileged_helper_streaming(&["apt-upgrade"], tx);
            let snap = collect_software_snapshot();
            let headline = if code == 0 {
                "System package upgrade completed cleanly.".to_string()
            } else if code == 126 {
                "Authentication dismissed - system upgrade cancelled.".to_string()
            } else {
                format!("System package upgrade failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::InstallPack(pack) => {
            let was_installed = probe_all_packs()
                .into_iter()
                .any(|p| p.id == pack && p.fully_installed);
            let (code, out) = if pack.requires_root_helper() {
                run_privileged_helper_streaming(&["install-pack", pack.slug()], tx)
            } else {
                let prof_bin = resolve_bin_override("MUTARA_PROFILE_BIN", DEFAULT_PROFILE_BIN);
                let install_slug = match pack {
                    PackId::DevAgy => "agy",
                    _ => pack.slug(),
                };
                if Path::new(&prof_bin).is_file() {
                    if pack == PackId::DevAgy && was_installed {
                        run_external_command_streaming(
                            &prof_bin,
                            &["install", install_slug, "--upgrade"],
                            tx,
                        )
                    } else {
                        run_external_command_streaming(&prof_bin, &["install", install_slug], tx)
                    }
                } else {
                    let msg = format!(
                        "mutara-profile unavailable at {} (available on live MutaraOS).",
                        sanitize_display_text(&prof_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                format!("Installed '{}' successfully.", pack.title())
            } else if code == 126 {
                format!(
                    "Authentication dismissed - '{}' was not installed.",
                    pack.title()
                )
            } else {
                format!("Installation of '{}' returned exit {code}.", pack.title())
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::UninstallPack(pack) => {
            let (code, out) = if pack.requires_root_helper() {
                run_privileged_helper_streaming(&["uninstall-pack", pack.slug()], tx)
            } else {
                let prof_bin = resolve_bin_override("MUTARA_PROFILE_BIN", DEFAULT_PROFILE_BIN);
                if Path::new(&prof_bin).is_file() {
                    run_external_command_streaming(&prof_bin, &["uninstall", pack.slug()], tx)
                } else {
                    let msg = format!(
                        "mutara-profile unavailable at {} (available on live MutaraOS).",
                        sanitize_display_text(&prof_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                format!("Uninstalled '{}' cleanly.", pack.title())
            } else if code == 126 {
                format!(
                    "Authentication dismissed - '{}' was not removed.",
                    pack.title()
                )
            } else {
                format!("Uninstall of '{}' returned exit {code}.", pack.title())
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: true,
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::TinydroidControl { launch } => {
            let td_bin = resolve_bin_override("MUTARA_TINYDROID_BIN", DEFAULT_TINYDROID_BIN);
            let (code, out) = if launch {
                if Path::new(&td_bin).is_file() {
                    match spawn_detached_reaped(&td_bin, &["launch"]) {
                        Ok(()) => {
                            let msg = "Launching TinyDroid native X11 window (--no-telemetry)..."
                                .to_string();
                            emit_log_lines(tx, &msg);
                            (0, msg)
                        }
                        Err(e) => {
                            let msg = format!("Failed launching mutara-tinydroid: {e}");
                            emit_log_lines(tx, &msg);
                            (1, msg)
                        }
                    }
                } else {
                    let msg = format!(
                        "mutara-tinydroid unavailable at {}.",
                        sanitize_display_text(&td_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            } else if Path::new(&td_bin).is_file() {
                run_external_command_streaming(&td_bin, &["stop"], tx)
            } else {
                let _ = Command::new("pkill").args(["-x", "tinydroid"]).status();
                (0, "TinyDroid processes stopped.".to_string())
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                if launch {
                    "TinyDroid native Android window launched.".to_string()
                } else {
                    "TinyDroid stopped (0 MB background RAM).".to_string()
                }
            } else {
                format!("TinyDroid action failed (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: !launch || code != 0,
                delayed_fast_refresh: launch && code == 0,
            }
        }
        SoftwareActionRequest::RunTinydroidApk(apk_path) => {
            let td_bin = resolve_bin_override("MUTARA_TINYDROID_BIN", DEFAULT_TINYDROID_BIN);
            let fname = apk_path
                .file_name()
                .map(|n| sanitize_display_text(&n.to_string_lossy()))
                .unwrap_or_else(|| "package.apk".to_string());
            let staged_res = stage_user_fuse_file_if_needed(&apk_path, "apk-stage");
            let (code, out) = match staged_res {
                Err(e) => {
                    emit_log_lines(tx, &e);
                    (1, e)
                }
                Ok(eff_apk) if !eff_apk.is_file() => {
                    let msg = format!("APK file not found: {fname}");
                    emit_log_lines(tx, &msg);
                    (1, msg)
                }
                Ok(eff_apk) if Path::new(&td_bin).is_file() => {
                    let apk_str = eff_apk.to_string_lossy().into_owned();
                    match spawn_detached_reaped(&td_bin, &["run-apk", &apk_str]) {
                        Ok(()) => {
                            let msg = format!(
                                "Launching '{fname}' in TinyDroid native X11 window (--no-telemetry)..."
                            );
                            emit_log_lines(tx, &msg);
                            (0, msg)
                        }
                        Err(e) => {
                            let msg = format!("Failed launching mutara-tinydroid: {e}");
                            emit_log_lines(tx, &msg);
                            (1, msg)
                        }
                    }
                }
                Ok(_) => {
                    let msg = format!(
                        "mutara-tinydroid unavailable at {} - install TinyDroid first.",
                        sanitize_display_text(&td_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                format!("Launched '{fname}' via TinyDroid Runner.")
            } else {
                format!("Failed running '{fname}' in TinyDroid (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0,
                delayed_fast_refresh: code == 0,
            }
        }
        SoftwareActionRequest::AndroidControl { launch } => {
            let android_bin = resolve_bin_override("MUTARA_ANDROID_BIN", DEFAULT_ANDROID_BIN);
            let (code, out) = if launch {
                if Path::new(&android_bin).is_file() {
                    match spawn_detached_reaped(&android_bin, &["launch"]) {
                        Ok(()) => {
                            let msg = "Launching Waydroid Android window inside Cage X11 kiosk…"
                                .to_string();
                            emit_log_lines(tx, &msg);
                            (0, msg)
                        }
                        Err(e) => {
                            let msg = format!("Failed launching mutara-android: {e}");
                            emit_log_lines(tx, &msg);
                            (1, msg)
                        }
                    }
                } else {
                    let msg = format!(
                        "mutara-android unavailable at {}.",
                        sanitize_display_text(&android_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            } else if Path::new(&android_bin).is_file() {
                run_external_command_streaming(&android_bin, &["stop"], tx)
            } else {
                run_privileged_helper_streaming(&["android", "stop"], tx)
            };
            let snap = collect_fast_software_snapshot();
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
                delayed_fast_refresh: launch && code == 0,
            }
        }
        SoftwareActionRequest::InstallApk(apk_path) => {
            let android_bin = resolve_bin_override("MUTARA_ANDROID_BIN", DEFAULT_ANDROID_BIN);
            let fname = apk_path
                .file_name()
                .map(|n| sanitize_display_text(&n.to_string_lossy()))
                .unwrap_or_else(|| "package.apk".to_string());
            let (code, out) = match stage_user_fuse_file_if_needed(&apk_path, "apk-stage") {
                Err(e) => {
                    emit_log_lines(tx, &e);
                    (1, e)
                }
                Ok(staged_apk) if !staged_apk.is_file() => {
                    let msg = format!("APK file not found: {fname}");
                    emit_log_lines(tx, &msg);
                    (1, msg)
                }
                Ok(staged_apk) => {
                    let is_temp_staged = staged_apk != apk_path;
                    let apk_str = staged_apk.to_string_lossy().into_owned();
                    let res = if Path::new(&android_bin).is_file() {
                        run_external_command_streaming(&android_bin, &["install-apk", &apk_str], tx)
                    } else {
                        let msg = format!(
                            "mutara-android unavailable at {} - install Android Subsystem first.",
                            sanitize_display_text(&android_bin)
                        );
                        emit_log_lines(tx, &msg);
                        (127, msg)
                    };
                    if is_temp_staged {
                        let _ = fs::remove_file(&staged_apk);
                    }
                    res
                }
            };
            let snap = collect_fast_software_snapshot();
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
                delayed_fast_refresh: false,
            }
        }
        SoftwareActionRequest::RunExe(exe_path) => {
            let wine_bin =
                resolve_bin_override("MUTARA_WINE_WRAPPER_BIN", DEFAULT_WINE_WRAPPER_BIN);
            let fname = exe_path
                .file_name()
                .map(|n| sanitize_display_text(&n.to_string_lossy()))
                .unwrap_or_else(|| "application.exe".to_string());
            let (code, out) = match stage_user_fuse_file_if_needed(&exe_path, "exe-stage") {
                Err(e) => {
                    emit_log_lines(tx, &e);
                    (1, e)
                }
                Ok(staged_exe) if !staged_exe.is_file() => {
                    let msg = format!("Executable file not found: {fname}");
                    emit_log_lines(tx, &msg);
                    (1, msg)
                }
                Ok(staged_exe) if Path::new(&wine_bin).is_file() => {
                    let exe_str = staged_exe.to_string_lossy().into_owned();
                    match spawn_detached_reaped(&wine_bin, &["run", &exe_str]) {
                        Ok(()) => {
                            let msg = format!(
                                "Launching '{fname}' via WineHQ Stable (WINEDEBUG=-all)..."
                            );
                            emit_log_lines(tx, &msg);
                            (0, msg)
                        }
                        Err(e) => {
                            let msg = format!("Failed launching mutara-wine: {e}");
                            emit_log_lines(tx, &msg);
                            (1, msg)
                        }
                    }
                }
                Ok(_) => {
                    let msg = format!(
                        "mutara-wine unavailable at {} - install WineHQ Stable first.",
                        sanitize_display_text(&wine_bin)
                    );
                    emit_log_lines(tx, &msg);
                    (127, msg)
                }
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                format!("Launched '{fname}' via WineHQ Stable (WINEDEBUG=-all).")
            } else {
                format!("Failed launching '{fname}' (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0,
                delayed_fast_refresh: code == 0,
            }
        }
        SoftwareActionRequest::WineCfg => {
            let wine_bin =
                resolve_bin_override("MUTARA_WINE_WRAPPER_BIN", DEFAULT_WINE_WRAPPER_BIN);
            let (code, out) = if Path::new(&wine_bin).is_file() {
                match spawn_detached_reaped(&wine_bin, &["cfg"]) {
                    Ok(()) => {
                        let msg = "Opening Wine Configuration (winecfg)…".to_string();
                        emit_log_lines(tx, &msg);
                        (0, msg)
                    }
                    Err(e) => {
                        let msg = format!("Failed launching winecfg: {e}");
                        emit_log_lines(tx, &msg);
                        (1, msg)
                    }
                }
            } else {
                let msg = format!(
                    "mutara-wine unavailable at {}.",
                    sanitize_display_text(&wine_bin)
                );
                emit_log_lines(tx, &msg);
                (127, msg)
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                "Opened Wine Configuration (winecfg).".to_string()
            } else {
                format!("Failed opening Wine Configuration (exit {code}).")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0,
                delayed_fast_refresh: code == 0,
            }
        }
        SoftwareActionRequest::WineStop => {
            let wine_bin =
                resolve_bin_override("MUTARA_WINE_WRAPPER_BIN", DEFAULT_WINE_WRAPPER_BIN);
            let (code, out) = if Path::new(&wine_bin).is_file() {
                run_external_command_streaming(&wine_bin, &["stop"], tx)
            } else {
                run_external_command_streaming("wineserver", &["-k"], tx)
            };
            let snap = collect_fast_software_snapshot();
            let headline = if code == 0 {
                "All Wine processes stopped (0 MB background RAM).".to_string()
            } else {
                format!("Wine stop action returned exit {code}.")
            };
            SoftwareActionCompletion {
                snapshot: snap,
                success: code == 0,
                headline,
                log_output: out,
                open_log_drawer: code != 0,
                delayed_fast_refresh: false,
            }
        }
    }
}

pub struct FastStateScanner {
    scanning: Arc<AtomicBool>,
    rx: Mutex<mpsc::Receiver<SoftwareStateSnapshot>>,
    tx: mpsc::Sender<SoftwareStateSnapshot>,
}

impl FastStateScanner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            scanning: Arc::new(AtomicBool::new(false)),
            rx: Mutex::new(rx),
            tx,
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    pub fn start(&self) -> bool {
        if self
            .scanning
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        let tx = self.tx.clone();
        let flag = Arc::clone(&self.scanning);
        let spawned = thread::Builder::new()
            .name("mutara-fastscan".to_string())
            .spawn(move || {
                let snap = collect_fast_software_snapshot();
                let _ = tx.send(snap);
                flag.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            self.scanning.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub fn try_recv(&self) -> Option<SoftwareStateSnapshot> {
        let guard = match self.rx.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.try_recv().ok()
    }
}

impl Default for FastStateScanner {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AptCacheScanner {
    scanning: Arc<AtomicBool>,
    rx: Mutex<mpsc::Receiver<(u64, Vec<UpgradablePackage>)>>,
    tx: mpsc::Sender<(u64, Vec<UpgradablePackage>)>,
}

impl AptCacheScanner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            scanning: Arc::new(AtomicBool::new(false)),
            rx: Mutex::new(rx),
            tx,
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    pub fn start(&self, generation: u64) -> bool {
        if self
            .scanning
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        let tx = self.tx.clone();
        let flag = Arc::clone(&self.scanning);
        let spawned = thread::Builder::new()
            .name("mutara-aptscan".to_string())
            .spawn(move || {
                let pkgs = collect_cached_apt_upgrades();
                let _ = tx.send((generation, pkgs));
                flag.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            self.scanning.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub fn try_recv(&self) -> Option<(u64, Vec<UpgradablePackage>)> {
        let guard = match self.rx.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.try_recv().ok()
    }
}

impl Default for AptCacheScanner {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SoftwareUpdatesWorker {
    busy: Arc<AtomicBool>,
    events_rx: Mutex<mpsc::Receiver<SoftwareWorkerEvent>>,
    events_tx: mpsc::Sender<SoftwareWorkerEvent>,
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
                let result = execute_request_blocking(req, &tx);
                let _ = tx.send(SoftwareWorkerEvent::Completed(result));
                busy_flag.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            self.busy.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub fn try_recv(&self) -> Option<SoftwareWorkerEvent> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn dev_cpp_gtk_probe_requires_gtk3_and_lzma_headers_and_fuse_staging_propagates_errors() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("mutara_cc_probe_test_{nanos}"));
        let bin_dir = root.join("bin");
        let inc_dir = root.join("include");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&inc_dir).unwrap();

        for b in ["clang", "cmake", "ninja", "pkg-config"] {
            let p = bin_dir.join(b);
            fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }

        std::env::set_var("MUTARA_PROBE_PATH_DIR", &bin_dir);
        std::env::set_var("MUTARA_PROBE_INCLUDE_DIR", &inc_dir);

        let states_no_hdr = probe_all_packs();
        let cpp_no_hdr = states_no_hdr
            .iter()
            .find(|p| p.id == PackId::DevCppGtk)
            .expect("DevCppGtk state");
        let flutter_no_hdr = states_no_hdr
            .iter()
            .find(|p| p.id == PackId::DevFlutter)
            .expect("DevFlutter state");
        assert!(
            !flutter_no_hdr.fully_installed,
            "DevFlutter must be Available when flutter/dart binaries are absent"
        );
        assert!(
            !cpp_no_hdr.fully_installed,
            "DevCppGtk must NOT report Installed when gtk.h and lzma.h headers are missing"
        );

        fs::create_dir_all(inc_dir.join("gtk-3.0/gtk")).unwrap();
        fs::write(inc_dir.join("gtk-3.0/gtk/gtk.h"), "/* gtk */\n").unwrap();
        fs::write(inc_dir.join("lzma.h"), "/* lzma */\n").unwrap();

        let states_with_hdr = probe_all_packs();
        let cpp_with_hdr = states_with_hdr
            .iter()
            .find(|p| p.id == PackId::DevCppGtk)
            .expect("DevCppGtk state");
        assert!(
            cpp_with_hdr.fully_installed,
            "DevCppGtk must report Installed once binaries + gtk.h + lzma.h exist"
        );

        std::env::remove_var("MUTARA_PROBE_PATH_DIR");
        std::env::remove_var("MUTARA_PROBE_INCLUDE_DIR");

        // Missing FUSE portal file must return Err (never silently fall back)
        let missing_fuse = Path::new("/run/user/1000/doc/nonexistent/sample.apk");
        assert!(stage_user_fuse_file_if_needed(missing_fuse, "test-stage").is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
