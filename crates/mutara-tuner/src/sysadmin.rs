// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Hardened, static-whitelist MutaraOS SysAdmin Engine & APT Upgradable Parser.
// Zero arbitrary shell execution and panic-free error propagation.

use std::fs;
use std::path::Path;
use std::process::Command;

const SAFE_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OsEnvMode {
    Daily,
    Developer,
    Security,
    RamSaver,
}

impl OsEnvMode {
    pub const ALL: [OsEnvMode; 4] = [
        OsEnvMode::Daily,
        OsEnvMode::Developer,
        OsEnvMode::Security,
        OsEnvMode::RamSaver,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Developer => "developer",
            Self::Security => "security",
            Self::RamSaver => "ram-saver",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Developer => "Developer",
            Self::Security => "Security",
            Self::RamSaver => "RAM Saver",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Daily => "Balanced daily desktop (shadowless XRender compositing, Bluetooth & Android off by default).",
            Self::Developer => "Development mode (compositing active, SSH/container services ready, Bluetooth off).",
            Self::Security => "Hardened assessment mode (stops print/mDNS/Bluetooth/Android background services).",
            Self::RamSaver => "Maximum free RAM (suspends XFWM4 compositing, stops Bluetooth/Waydroid/Wine/print daemons, trims clean cache).",
        }
    }

    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim() {
            "daily" => Some(Self::Daily),
            "developer" => Some(Self::Developer),
            "security" => Some(Self::Security),
            "ram-saver" => Some(Self::RamSaver),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackCategory {
    DeveloperToolchain,
    KaliSecPack,
    AndroidSubsystem,
    WindowsSubsystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackId {
    DevRust,
    DevNode,
    DevPython,
    DevCppGtk,
    DevFlutter,
    DevAgy,
    SecRecon,
    SecWeb,
    SecAudit,
    AndroidTinydroid,
    AndroidWaydroid,
    WindowsWine,
}

impl PackId {
    pub const ALL: [PackId; 12] = [
        PackId::DevRust,
        PackId::DevNode,
        PackId::DevPython,
        PackId::DevCppGtk,
        PackId::DevFlutter,
        PackId::DevAgy,
        PackId::SecRecon,
        PackId::SecWeb,
        PackId::SecAudit,
        PackId::AndroidTinydroid,
        PackId::AndroidWaydroid,
        PackId::WindowsWine,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::DevRust => "dev-rust",
            Self::DevNode => "dev-node",
            Self::DevPython => "dev-python",
            Self::DevCppGtk => "dev-cpp-gtk",
            Self::DevFlutter => "dev-flutter",
            Self::DevAgy => "dev-agy",
            Self::SecRecon => "sec-recon",
            Self::SecWeb => "sec-web",
            Self::SecAudit => "sec-audit",
            Self::AndroidTinydroid => "android-tinydroid",
            Self::AndroidWaydroid => "android-waydroid",
            Self::WindowsWine => "windows-wine",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::DevRust => "Rust Toolchain (rustup)",
            Self::DevNode => "Node.js 20 LTS & npm",
            Self::DevPython => "Python 3 Dev, venv & pipx",
            Self::DevCppGtk => "C/C++ & GTK/CMake Native Build Tools",
            Self::DevFlutter => "Flutter SDK & Dart Toolchain",
            Self::DevAgy => "Google Antigravity CLI (agy)",
            Self::SecRecon => "Network & Recon Core",
            Self::SecWeb => "Web & Endpoint Fuzzing",
            Self::SecAudit => "Packet & Credential Audit",
            Self::AndroidTinydroid => "TinyDroid Lightweight .apk Runner (Default)",
            Self::AndroidWaydroid => "Waydroid Full Android Container",
            Self::WindowsWine => "WineHQ Stable Windows (.exe) Runtime",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DevRust => "User-space rustc, cargo, clippy, and rustfmt installed cleanly in ~/.cargo.",
            Self::DevNode => "Official NodeSource Node.js 20.x LTS runtime and npm package manager.",
            Self::DevPython => "Isolated Python virtual environments, pip, pipx CLI runner, and C extension headers.",
            Self::DevCppGtk => "Clang, CMake, Ninja, pkg-config, and GTK3 headers required for Linux desktop builds.",
            Self::DevFlutter => "Official Flutter stable Linux SDK (flutter and dart) in ~/.local/share/flutter with Linux desktop support.",
            Self::DevAgy => "Official Google Antigravity CLI binary in ~/.local/bin or /usr/bin.",
            Self::SecRecon => "Active/passive network discovery, packet capture, socket relay, and DNS recon tools.",
            Self::SecWeb => "High-speed directory/parameter fuzzing, SQL injection audit, and web fingerprinting.",
            Self::SecAudit => "Protocol dissection (Wireshark/TShark), offline hash auditing, and auth brute-force testing.",
            Self::AndroidTinydroid => "Lightweight user-space Android .apk runner (~15-39 MB RAM, instant native X11 window).",
            Self::AndroidWaydroid => "Containerized Android (LineageOS VANILLA + kernel binder_linux) inside a lightweight Cage X11 window with direct .apk install.",
            Self::WindowsWine => "Official WineHQ Stable 64-bit & 32-bit Windows (.exe) translation layer (WINEDEBUG=-all, 0 MB idle RAM when closed).",
        }
    }

    pub fn category(self) -> PackCategory {
        match self {
            Self::DevRust
            | Self::DevNode
            | Self::DevPython
            | Self::DevCppGtk
            | Self::DevFlutter
            | Self::DevAgy => PackCategory::DeveloperToolchain,
            Self::SecRecon | Self::SecWeb | Self::SecAudit => PackCategory::KaliSecPack,
            Self::AndroidTinydroid | Self::AndroidWaydroid => PackCategory::AndroidSubsystem,
            Self::WindowsWine => PackCategory::WindowsSubsystem,
        }
    }

    pub fn requires_root_helper(self) -> bool {
        !matches!(
            self,
            Self::DevRust | Self::DevFlutter | Self::DevAgy | Self::AndroidTinydroid
        )
    }

    pub fn included_tools(self) -> &'static [&'static str] {
        match self {
            Self::DevRust => &["rustc", "cargo", "rustup", "clippy", "rustfmt"],
            Self::DevNode => &["node", "npm", "npx"],
            Self::DevPython => &["python3-venv", "pip3", "pipx", "python3-dev"],
            Self::DevCppGtk => &["clang", "cmake", "ninja", "pkg-config", "libgtk-3-dev"],
            Self::DevFlutter => &["flutter", "dart"],
            Self::DevAgy => &["agy"],
            Self::SecRecon => &[
                "nmap",
                "tcpdump",
                "nc",
                "socat",
                "dig",
                "whois",
                "traceroute",
                "arp-scan",
            ],
            Self::SecWeb => &["gobuster", "ffuf", "sqlmap", "nikto", "whatweb"],
            Self::SecAudit => &["tshark", "wireshark", "john", "hydra"],
            Self::AndroidTinydroid => &["tinydroid", "mutara-tinydroid", "mutara-tinydroid-view"],
            Self::AndroidWaydroid => &["waydroid", "cage", "lxc", "mutara-android"],
            Self::WindowsWine => &["wine", "wine64", "winecfg", "wineserver", "mutara-wine"],
        }
    }

    pub fn apt_packages(self) -> &'static [&'static str] {
        match self {
            Self::DevRust | Self::DevFlutter | Self::DevAgy | Self::AndroidTinydroid => &[],
            Self::DevNode => &["nodejs"],
            Self::DevPython => &["python3-venv", "python3-pip", "pipx", "python3-dev"],
            Self::DevCppGtk => &[
                "clang",
                "cmake",
                "ninja-build",
                "pkg-config",
                "libgtk-3-dev",
                "liblzma-dev",
                "xz-utils",
            ],
            Self::SecRecon => &[
                "nmap",
                "tcpdump",
                "netcat-openbsd",
                "socat",
                "dnsutils",
                "whois",
                "traceroute",
                "arp-scan",
            ],
            Self::SecWeb => &["gobuster", "ffuf", "sqlmap", "nikto", "whatweb"],
            Self::SecAudit => &["tshark", "wireshark", "john", "hydra"],
            Self::AndroidWaydroid => &[
                "waydroid",
                "weston",
                "cage",
                "xwayland",
                "lxc",
                "curl",
                "ca-certificates",
            ],
            Self::WindowsWine => &["winehq-stable"],
        }
    }

    pub fn probe_binaries(self) -> &'static [&'static str] {
        match self {
            Self::DevRust => &["rustc", "cargo", "rustup", "cargo-clippy", "rustfmt"],
            Self::DevNode => &["node", "npm", "npx"],
            Self::DevPython => &["pip3", "pipx", "python3-config"],
            Self::DevCppGtk => &["clang", "cmake", "ninja", "pkg-config"],
            Self::DevFlutter => &["flutter", "dart"],
            Self::DevAgy => &["agy"],
            Self::SecRecon => &[
                "nmap",
                "tcpdump",
                "socat",
                "whois",
                "traceroute",
                "arp-scan",
            ],
            Self::SecWeb => &["gobuster", "ffuf", "sqlmap", "nikto", "whatweb"],
            Self::SecAudit => &["tshark", "wireshark", "john", "hydra"],
            Self::AndroidTinydroid => &["tinydroid"],
            Self::AndroidWaydroid => &["waydroid", "cage"],
            Self::WindowsWine => &["wine", "wineserver"],
        }
    }

    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim() {
            "dev-rust" => Some(Self::DevRust),
            "dev-node" => Some(Self::DevNode),
            "dev-python" => Some(Self::DevPython),
            "dev-cpp-gtk" => Some(Self::DevCppGtk),
            "dev-flutter" => Some(Self::DevFlutter),
            "dev-agy" => Some(Self::DevAgy),
            "sec-recon" => Some(Self::SecRecon),
            "sec-web" => Some(Self::SecWeb),
            "sec-audit" => Some(Self::SecAudit),
            "android-tinydroid" => Some(Self::AndroidTinydroid),
            "android-waydroid" => Some(Self::AndroidWaydroid),
            "windows-wine" => Some(Self::WindowsWine),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradablePackage {
    pub name: String,
    pub installed_version: String,
    pub candidate_version: String,
    pub suite: String,
    pub is_security: bool,
}

pub fn parse_apt_upgradable_output(raw: &str) -> Vec<UpgradablePackage> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Listing...")
            || trimmed.starts_with("Reading ")
            || trimmed.starts_with("Building ")
        {
            continue;
        }
        if let Some(pkg) = parse_apt_sim_inst_line(trimmed).or_else(|| parse_apt_list_line(trimmed))
        {
            out.push(pkg);
        }
    }
    out
}

fn parse_apt_sim_inst_line(line: &str) -> Option<UpgradablePackage> {
    let rest = line.strip_prefix("Inst ")?.trim();
    let mut parts = rest.splitn(2, char::is_whitespace);
    let name = parts.next()?.trim();
    if name.is_empty() {
        return None;
    }
    let tail = parts.next()?.trim();
    let installed_version = if let Some(after_lbrack) = tail.strip_prefix('[') {
        let end_b = after_lbrack.find(']')?;
        after_lbrack[..end_b].trim().to_string()
    } else {
        "none".to_string()
    };
    let open_paren = tail.find('(')?;
    let close_paren = tail[open_paren + 1..].find(')')? + open_paren + 1;
    let paren_inner = tail[open_paren + 1..close_paren].trim();
    let mut p_tokens = paren_inner.split_whitespace();
    let candidate_version = p_tokens.next()?.trim().to_string();
    let suite = p_tokens
        .next()
        .unwrap_or("jammy")
        .trim_end_matches(['[', ']'])
        .to_string();
    let is_security = suite.to_ascii_lowercase().contains("security");

    Some(UpgradablePackage {
        name: name.to_string(),
        installed_version,
        candidate_version,
        suite,
        is_security,
    })
}

fn parse_apt_list_line(line: &str) -> Option<UpgradablePackage> {
    // Format: pkg/suite1,suite2 1.2.3 amd64 [upgradable from: 1.2.0]
    let slash_idx = line.find('/')?;
    let name = line[..slash_idx].trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    let after_slash = &line[slash_idx + 1..];
    let mut ws = after_slash.split_whitespace();
    let suite = ws.next()?.trim().to_string();
    let candidate_version = ws.next()?.trim().to_string();

    let installed_version = if let Some(from_idx) = line.find("upgradable from:") {
        let after_from = &line[from_idx + "upgradable from:".len()..];
        after_from.trim().trim_end_matches(']').trim().to_string()
    } else {
        "installed".to_string()
    };
    let is_security = suite.to_ascii_lowercase().contains("security");

    Some(UpgradablePackage {
        name: name.to_string(),
        installed_version,
        candidate_version,
        suite,
        is_security,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysAdminCommand {
    ApplyMode(OsEnvMode),
    BluetoothSet(bool),
    AndroidService { start: bool },
    AptRefresh,
    AptUpgrade,
    InstallPack(PackId),
    UninstallPack(PackId),
    InstallThemeMacosGlass,
}

pub fn parse_sysadmin_args<I, S>(args: I) -> Result<SysAdminCommand, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let collected: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    match collected.as_slice() {
        [cmd, mode_str] if cmd == "apply-mode" => {
            let mode = OsEnvMode::from_slug(mode_str)
                .ok_or_else(|| format!("Unsupported OS mode '{mode_str}'"))?;
            Ok(SysAdminCommand::ApplyMode(mode))
        }
        [cmd, state] if cmd == "bluetooth" => match state.as_str() {
            "on" => Ok(SysAdminCommand::BluetoothSet(true)),
            "off" => Ok(SysAdminCommand::BluetoothSet(false)),
            _ => Err(format!(
                "Unsupported bluetooth state '{state}' (expected on|off)"
            )),
        },
        [cmd, state] if cmd == "android" => match state.as_str() {
            "start" => Ok(SysAdminCommand::AndroidService { start: true }),
            "stop" => Ok(SysAdminCommand::AndroidService { start: false }),
            _ => Err(format!(
                "Unsupported android action '{state}' (expected start|stop)"
            )),
        },
        [cmd] if cmd == "apt-refresh" => Ok(SysAdminCommand::AptRefresh),
        [cmd] if cmd == "apt-upgrade" => Ok(SysAdminCommand::AptUpgrade),
        [cmd, pack_str] if cmd == "install-pack" => {
            let pack = PackId::from_slug(pack_str)
                .ok_or_else(|| format!("Unknown or disallowed pack ID '{pack_str}'"))?;
            if !pack.requires_root_helper() {
                return Err(format!(
                    "Pack '{}' installs in user space and must not be executed as root",
                    pack.slug()
                ));
            }
            Ok(SysAdminCommand::InstallPack(pack))
        }
        [cmd, pack_str] if cmd == "uninstall-pack" => {
            let pack = PackId::from_slug(pack_str)
                .ok_or_else(|| format!("Unknown or disallowed pack ID '{pack_str}'"))?;
            if !pack.requires_root_helper() {
                return Err(format!(
                    "Pack '{}' uninstalls in user space and must not be executed as root",
                    pack.slug()
                ));
            }
            Ok(SysAdminCommand::UninstallPack(pack))
        }
        [cmd, theme_str] if cmd == "install-theme" => match theme_str.trim() {
            "macos-glass" => Ok(SysAdminCommand::InstallThemeMacosGlass),
            _ => Err(format!("Unknown or disallowed theme pack '{theme_str}'")),
        },
        _ => Err("Invalid mutara-sysadmin-helper arguments".to_string()),
    }
}

pub trait CommandRunner {
    fn run(
        &mut self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<(i32, String), String>;

    fn write_file(&mut self, path: &Path, data: &[u8]) -> Result<(), String>;

    fn file_exists(&self, path: &Path) -> bool;
}

pub struct RealCommandRunner;

impl CommandRunner for RealCommandRunner {
    fn run(
        &mut self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<(i32, String), String> {
        use std::io::{BufRead, BufReader, Write};
        use std::process::Stdio;
        use std::thread;

        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd.env_clear();
        cmd.env("PATH", SAFE_PATH);
        cmd.env("LC_ALL", "C.UTF-8");
        cmd.env("HOME", "/root");
        cmd.env("USER", "root");
        cmd.env("LOGNAME", "root");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn {program}: {e}"))?;

        let out_pipe = child.stdout.take();
        let err_pipe = child.stderr.take();

        let out_handle = thread::spawn(move || -> Vec<String> {
            let mut lines = Vec::new();
            if let Some(pipe) = out_pipe {
                let reader = BufReader::new(pipe);
                for line in reader.lines().map_while(Result::ok) {
                    println!("{line}");
                    let _ = std::io::stdout().flush();
                    lines.push(line);
                }
            }
            lines
        });

        let err_handle = thread::spawn(move || -> Vec<String> {
            let mut lines = Vec::new();
            if let Some(pipe) = err_pipe {
                let reader = BufReader::new(pipe);
                for line in reader.lines().map_while(Result::ok) {
                    eprintln!("{line}");
                    let _ = std::io::stderr().flush();
                    lines.push(line);
                }
            }
            lines
        });

        let status = child
            .wait()
            .map_err(|e| format!("Failed waiting for {program}: {e}"))?;
        let code = status.code().unwrap_or(1);

        let out_lines = out_handle.join().unwrap_or_default();
        let err_lines = err_handle.join().unwrap_or_default();
        let mut combined = out_lines.join("\n");
        if !err_lines.is_empty() {
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(&err_lines.join("\n"));
        }
        Ok((code, combined))
    }

    fn write_file(&mut self, path: &Path, data: &[u8]) -> Result<(), String> {
        if path == Path::new("/proc/sys/vm/drop_caches") {
            // SAFETY: `sync` flushes dirty buffers to disk prior to clean pagecache drop.
            unsafe {
                libc::sync();
            }
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        fs::write(path, data).map_err(|e| format!("Failed to write {}: {e}", path.display()))
    }

    fn file_exists(&self, path: &Path) -> bool {
        path.exists()
    }
}

fn run_checked(
    runner: &mut dyn CommandRunner,
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<String, String> {
    let (code, output) = runner.run(program, args, env)?;
    if code == 0 {
        Ok(output)
    } else {
        let snippet = output
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("non-zero exit");
        Err(format!("{program} exited with status {code}: {snippet}"))
    }
}

fn resolve_rfkill_path(runner: &dyn CommandRunner) -> Option<&'static str> {
    if runner.file_exists(Path::new("/usr/sbin/rfkill")) {
        Some("/usr/sbin/rfkill")
    } else if runner.file_exists(Path::new("/sbin/rfkill")) {
        Some("/sbin/rfkill")
    } else if runner.file_exists(Path::new("/usr/bin/rfkill")) {
        Some("/usr/bin/rfkill")
    } else {
        None
    }
}

pub fn execute_sysadmin_command(
    cmd: &SysAdminCommand,
    runner: &mut dyn CommandRunner,
) -> Result<String, String> {
    let base_env: [(&str, &str); 1] = [("PATH", SAFE_PATH)];
    let apt_env: [(&str, &str); 2] = [("PATH", SAFE_PATH), ("DEBIAN_FRONTEND", "noninteractive")];

    match cmd {
        SysAdminCommand::ApplyMode(mode) => match mode {
            OsEnvMode::RamSaver => {
                for svc in [
                    "bluetooth.service",
                    "waydroid-container.service",
                    "cups-browsed.service",
                    "cups.service",
                    "avahi-daemon.service",
                ] {
                    let _ = runner.run("systemctl", &["stop", svc], &base_env);
                }
                if let Some(rfkill) = resolve_rfkill_path(runner) {
                    let _ = runner.run(rfkill, &["block", "bluetooth"], &base_env);
                }
                if runner.file_exists(Path::new("/proc/sys/vm/drop_caches")) {
                    let _ = runner.write_file(Path::new("/proc/sys/vm/drop_caches"), b"1\n");
                }
                Ok("Applied RAM Saver mode (stopped Bluetooth/Waydroid/print daemons & trimmed clean cache).".to_string())
            }
            OsEnvMode::Daily => {
                if runner.file_exists(Path::new("/lib/systemd/system/cups.service"))
                    || runner.file_exists(Path::new("/usr/lib/systemd/system/cups.service"))
                {
                    let _ = runner.run("systemctl", &["start", "cups.service"], &base_env);
                }
                Ok("Applied Daily mode (Bluetooth and Android remain off until explicitly started).".to_string())
            }
            OsEnvMode::Developer => {
                for svc in ["ssh.service", "docker.service"] {
                    let lib_unit = format!("/lib/systemd/system/{svc}");
                    let usr_unit = format!("/usr/lib/systemd/system/{svc}");
                    if runner.file_exists(Path::new(&lib_unit))
                        || runner.file_exists(Path::new(&usr_unit))
                    {
                        let _ = runner.run("systemctl", &["start", svc], &base_env);
                    }
                }
                Ok("Applied Developer mode (Bluetooth and Android remain off until explicitly started).".to_string())
            }
            OsEnvMode::Security => {
                for svc in [
                    "bluetooth.service",
                    "waydroid-container.service",
                    "cups-browsed.service",
                    "cups.service",
                    "avahi-daemon.service",
                ] {
                    let _ = runner.run("systemctl", &["stop", svc], &base_env);
                }
                Ok("Applied Security mode (non-essential background network/radio services stopped).".to_string())
            }
        },
        SysAdminCommand::BluetoothSet(enable) => {
            if *enable {
                if let Some(rfkill) = resolve_rfkill_path(runner) {
                    let _ = runner.run(rfkill, &["unblock", "bluetooth"], &base_env);
                }
                run_checked(
                    runner,
                    "systemctl",
                    &["start", "bluetooth.service"],
                    &base_env,
                )?;
                Ok("Bluetooth service started.".to_string())
            } else {
                let _ = runner.run("systemctl", &["stop", "bluetooth.service"], &base_env);
                if let Some(rfkill) = resolve_rfkill_path(runner) {
                    let _ = runner.run(rfkill, &["block", "bluetooth"], &base_env);
                }
                Ok("Bluetooth service stopped and radio blocked.".to_string())
            }
        }
        SysAdminCommand::AndroidService { start } => {
            if *start {
                let _ = runner.run("modprobe", &["binder_linux"], &base_env);
                run_checked(
                    runner,
                    "systemctl",
                    &["start", "waydroid-container.service"],
                    &base_env,
                )?;
                Ok("Waydroid Android container started.".to_string())
            } else {
                let _ = runner.run(
                    "systemctl",
                    &["stop", "waydroid-container.service"],
                    &base_env,
                );
                Ok("Waydroid Android container stopped (0 MB background RAM).".to_string())
            }
        }
        SysAdminCommand::AptRefresh => {
            let out = run_checked(
                runner,
                "apt-get",
                &["update", "-o", "Acquire::ForceIPv4=true"],
                &apt_env,
            )?;
            Ok(out)
        }
        SysAdminCommand::AptUpgrade => {
            let out = run_checked(
                runner,
                "apt-get",
                &[
                    "dist-upgrade",
                    "-y",
                    "--no-install-recommends",
                    "-o",
                    "Dpkg::Options::=--force-confdef",
                    "-o",
                    "Dpkg::Options::=--force-confold",
                ],
                &apt_env,
            )?;
            Ok(out)
        }
        SysAdminCommand::InstallPack(pack) => match pack {
            PackId::DevNode => {
                let list_path = Path::new("/etc/apt/sources.list.d/nodesource.list");
                if !runner.file_exists(list_path) {
                    run_checked(
                        runner,
                        "apt-get",
                        &[
                            "install",
                            "-y",
                            "--no-install-recommends",
                            "ca-certificates",
                            "curl",
                            "gnupg",
                            "-o",
                            "Dpkg::Options::=--force-confdef",
                            "-o",
                            "Dpkg::Options::=--force-confold",
                        ],
                        &apt_env,
                    )?;
                    run_checked(
                        runner,
                        "install",
                        &["-d", "-m", "0755", "/etc/apt/keyrings"],
                        &base_env,
                    )?;
                    let tmp_key = "/etc/apt/keyrings/.nodesource.asc.tmp";
                    run_checked(
                        runner,
                        "curl",
                        &[
                            "-4fsSL",
                            "https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key",
                            "-o",
                            tmp_key,
                        ],
                        &base_env,
                    )?;
                    let dearmor_res = run_checked(
                        runner,
                        "gpg",
                        &[
                            "--batch",
                            "--yes",
                            "--dearmor",
                            "-o",
                            "/etc/apt/keyrings/nodesource.gpg",
                            tmp_key,
                        ],
                        &base_env,
                    );
                    let _ = runner.run("rm", &["-f", tmp_key], &base_env);
                    dearmor_res?;
                    runner.write_file(
                        list_path,
                        b"deb [signed-by=/etc/apt/keyrings/nodesource.gpg] https://deb.nodesource.com/node_20.x nodistro main\n",
                    )?;
                    run_checked(
                        runner,
                        "apt-get",
                        &["update", "-o", "Acquire::ForceIPv4=true"],
                        &apt_env,
                    )?;
                }
                let out = run_checked(
                    runner,
                    "apt-get",
                    &[
                        "install",
                        "-y",
                        "--no-install-recommends",
                        "nodejs",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ],
                    &apt_env,
                )?;
                Ok(out)
            }
            PackId::AndroidWaydroid => {
                let list_path = Path::new("/etc/apt/sources.list.d/waydroid.list");
                if !runner.file_exists(list_path) {
                    run_checked(
                        runner,
                        "apt-get",
                        &[
                            "install",
                            "-y",
                            "--no-install-recommends",
                            "ca-certificates",
                            "curl",
                            "gnupg",
                            "-o",
                            "Dpkg::Options::=--force-confdef",
                            "-o",
                            "Dpkg::Options::=--force-confold",
                        ],
                        &apt_env,
                    )?;
                    run_checked(
                        runner,
                        "curl",
                        &[
                            "-4fsSL",
                            "https://repo.waydro.id/waydroid.gpg",
                            "-o",
                            "/usr/share/keyrings/waydroid.gpg",
                        ],
                        &base_env,
                    )?;
                    runner.write_file(
                        list_path,
                        b"deb [signed-by=/usr/share/keyrings/waydroid.gpg] https://repo.waydro.id/ jammy main\n",
                    )?;
                    run_checked(
                        runner,
                        "apt-get",
                        &["update", "-o", "Acquire::ForceIPv4=true"],
                        &apt_env,
                    )?;
                }
                let mut log = run_checked(
                    runner,
                    "apt-get",
                    &[
                        "install",
                        "-y",
                        "--no-install-recommends",
                        "waydroid",
                        "weston",
                        "cage",
                        "xwayland",
                        "lxc",
                        "curl",
                        "ca-certificates",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ],
                    &apt_env,
                )?;
                // Rewrite upstream Waydroid.desktop so Whisker Menu opens the Weston X11 bridge on MutaraOS
                let _ = runner.write_file(
                    Path::new("/usr/share/applications/Waydroid.desktop"),
                    b"[Desktop Entry]\nType=Application\nName=Waydroid Android\nGenericName=Android Container\nComment=Open full Android screen via Mutara Waydroid Subsystem\nExec=/usr/local/bin/mutara-android launch\nIcon=waydroid\nTerminal=false\nCategories=System;Utility;\nActions=stop;\n\n[Desktop Action stop]\nName=Stop Waydroid (0 MB RAM)\nExec=/usr/local/bin/mutara-android stop\nIcon=waydroid\n",
                );
                let init_out = run_checked(
                    runner,
                    "waydroid",
                    &["init", "-s", "VANILLA", "-f"],
                    &base_env,
                )?;
                // Strict MutaraOS zero-autostart rule: disable waydroid-container.service at boot immediately!
                run_checked(
                    runner,
                    "systemctl",
                    &["disable", "--now", "waydroid-container.service"],
                    &base_env,
                )?;
                if !init_out.is_empty() {
                    log.push('\n');
                    log.push_str(&init_out);
                }
                Ok(log)
            }
            PackId::WindowsWine => {
                run_checked(runner, "dpkg", &["--add-architecture", "i386"], &base_env)?;
                // Guard Multi-Arch: same C libraries (specifically libgd3 required by libgphoto2-6:i386)
                // against amd64-only version bumps from third-party PHP PPAs (e.g. ondrej/php).
                let multiarch_pin_path =
                    Path::new("/etc/apt/preferences.d/99-mutara-multiarch-ppa-guard");
                runner.write_file(
                    multiarch_pin_path,
                    b"Package: libgd3 libgd3:i386\nPin: release o=Ubuntu\nPin-Priority: 1001\n\nPackage: *\nPin: release o=LP-PPA-ondrej-php\nPin-Priority: 100\n\nPackage: php*\nPin: release o=LP-PPA-ondrej-php\nPin-Priority: 500\n",
                )?;
                let sources_path = Path::new("/etc/apt/sources.list.d/winehq-jammy.sources");
                let key_path = Path::new("/etc/apt/keyrings/winehq-archive.key");
                if !runner.file_exists(sources_path) || !runner.file_exists(key_path) {
                    run_checked(
                        runner,
                        "apt-get",
                        &[
                            "install",
                            "-y",
                            "--no-install-recommends",
                            "ca-certificates",
                            "curl",
                            "-o",
                            "Dpkg::Options::=--force-confdef",
                            "-o",
                            "Dpkg::Options::=--force-confold",
                        ],
                        &apt_env,
                    )?;
                    run_checked(
                        runner,
                        "install",
                        &["-d", "-m", "0755", "/etc/apt/keyrings"],
                        &base_env,
                    )?;
                    run_checked(
                        runner,
                        "curl",
                        &[
                            "-4fsSL",
                            "https://dl.winehq.org/wine-builds/winehq.key",
                            "-o",
                            "/etc/apt/keyrings/winehq-archive.key",
                        ],
                        &base_env,
                    )?;
                    let _ = runner.run(
                        "chmod",
                        &["0644", "/etc/apt/keyrings/winehq-archive.key"],
                        &base_env,
                    );
                    runner.write_file(
                        sources_path,
                        b"Types: deb\nURIs: https://dl.winehq.org/wine-builds/ubuntu\nSuites: jammy\nComponents: main\nArchitectures: amd64 i386\nSigned-By: /etc/apt/keyrings/winehq-archive.key\n",
                    )?;
                }
                run_checked(
                    runner,
                    "apt-get",
                    &["update", "-o", "Acquire::ForceIPv4=true"],
                    &apt_env,
                )?;
                let had_cups = runner.file_exists(Path::new("/usr/sbin/cupsd"));
                let had_avahi = runner.file_exists(Path::new("/usr/sbin/avahi-daemon"));
                let out = run_checked(
                    runner,
                    "apt-get",
                    &[
                        "install",
                        "-y",
                        "--install-recommends",
                        "--allow-downgrades",
                        "winehq-stable",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ],
                    &apt_env,
                )?;
                // WineHQ `--install-recommends` pulls in `cups` and `avahi-daemon`; if neither was
                // pre-installed on the host, disable their background autostart to preserve 0 MB idle overhead.
                if !had_cups {
                    let _ = runner.run(
                        "systemctl",
                        &[
                            "disable",
                            "--now",
                            "cups.service",
                            "cups.socket",
                            "cups.path",
                            "cups-browsed.service",
                        ],
                        &base_env,
                    );
                }
                if !had_avahi {
                    let _ = runner.run(
                        "systemctl",
                        &[
                            "disable",
                            "--now",
                            "avahi-daemon.service",
                            "avahi-daemon.socket",
                        ],
                        &base_env,
                    );
                }
                Ok(out)
            }
            PackId::DevPython
            | PackId::DevCppGtk
            | PackId::SecRecon
            | PackId::SecWeb
            | PackId::SecAudit => {
                let pkgs = pack.apt_packages();
                let mut argv = Vec::with_capacity(7 + pkgs.len());
                argv.push("install");
                argv.push("-y");
                argv.push("--no-install-recommends");
                argv.extend_from_slice(pkgs);
                argv.push("-o");
                argv.push("Dpkg::Options::=--force-confdef");
                argv.push("-o");
                argv.push("Dpkg::Options::=--force-confold");
                let (first_code, first_out) = runner.run("apt-get", &argv, &apt_env)?;
                let out = if first_code == 0 {
                    first_out
                } else {
                    run_checked(
                        runner,
                        "apt-get",
                        &["update", "-o", "Acquire::ForceIPv4=true"],
                        &apt_env,
                    )?;
                    run_checked(runner, "apt-get", &argv, &apt_env)?
                };
                if *pack == PackId::SecAudit
                    && runner.file_exists(Path::new("/usr/bin/dumpcap"))
                    && runner.file_exists(Path::new("/usr/sbin/setcap"))
                {
                    let _ = runner.run("groupadd", &["-f", "wireshark"], &base_env);
                    let _ = runner.run("chgrp", &["wireshark", "/usr/bin/dumpcap"], &base_env);
                    let _ = runner.run("chmod", &["0750", "/usr/bin/dumpcap"], &base_env);
                    let _ = runner.run(
                        "/usr/sbin/setcap",
                        &["cap_net_raw,cap_net_admin=eip", "/usr/bin/dumpcap"],
                        &base_env,
                    );
                }
                Ok(out)
            }
            PackId::DevRust | PackId::DevFlutter | PackId::DevAgy | PackId::AndroidTinydroid => {
                Err(format!(
                    "Pack '{}' must be installed in user space without root",
                    pack.slug()
                ))
            }
        },
        SysAdminCommand::UninstallPack(pack) => match pack {
            PackId::AndroidWaydroid => {
                let _ = runner.run(
                    "systemctl",
                    &["disable", "--now", "waydroid-container.service"],
                    &base_env,
                );
                let out = run_checked(
                    runner,
                    "apt-get",
                    &[
                        "remove",
                        "--purge",
                        "-y",
                        "waydroid",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ],
                    &apt_env,
                )?;
                let _ = runner.run(
                    "rm",
                    &[
                        "-f",
                        "/usr/share/applications/Waydroid.desktop",
                        "/etc/apt/sources.list.d/waydroid.list",
                    ],
                    &base_env,
                );
                if runner.file_exists(Path::new("/var/lib/waydroid")) {
                    let _ = runner.run("rm", &["-rf", "/var/lib/waydroid"], &base_env);
                }
                Ok(out)
            }
            PackId::WindowsWine => {
                let out = run_checked(
                    runner,
                    "apt-get",
                    &[
                        "remove",
                        "--purge",
                        "-y",
                        "winehq-stable",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ],
                    &apt_env,
                )?;
                Ok(out)
            }
            PackId::DevNode
            | PackId::DevPython
            | PackId::DevCppGtk
            | PackId::SecRecon
            | PackId::SecWeb
            | PackId::SecAudit => {
                let pkgs = pack.apt_packages();
                let mut argv = Vec::with_capacity(6 + pkgs.len());
                argv.push("remove");
                argv.push("-y");
                argv.extend_from_slice(pkgs);
                argv.push("-o");
                argv.push("Dpkg::Options::=--force-confdef");
                argv.push("-o");
                argv.push("Dpkg::Options::=--force-confold");
                let out = run_checked(runner, "apt-get", &argv, &apt_env)?;
                Ok(out)
            }
            PackId::DevRust | PackId::DevFlutter | PackId::DevAgy | PackId::AndroidTinydroid => {
                Err(format!(
                    "Pack '{}' must be uninstalled in user space without root",
                    pack.slug()
                ))
            }
        },
        SysAdminCommand::InstallThemeMacosGlass => {
            runner.write_file(
                Path::new("/etc/udev/rules.d/70-mutara-touchpad-gesture.rules"),
                b"# MutaraOS 3-Finger Touchpad Gesture Device ACL (Touchpad nodes only, never keyboards)\nSUBSYSTEM==\"input\", KERNEL==\"event*\", ENV{ID_INPUT_TOUCHPAD}==\"1\", TAG+=\"uaccess\"\n",
            )?;
            if runner.file_exists(Path::new("/usr/bin/udevadm"))
                || runner.file_exists(Path::new("/bin/udevadm"))
            {
                let _ = runner.run("udevadm", &["control", "--reload-rules"], &base_env);
                let _ = runner.run(
                    "udevadm",
                    &["trigger", "--subsystem-match=input", "--action=change"],
                    &base_env,
                );
            }
            runner.write_file(
                Path::new("/var/lib/mutara/themes/macos-glass.stamp"),
                b"installed\n",
            )?;
            Ok("Activated native Mutara macOS Glass Dock & Touchpad Gestures.".to_string())
        }
    }
}
