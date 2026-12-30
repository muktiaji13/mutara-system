// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti

use mutara_tuner::sysadmin::{
    execute_sysadmin_command, parse_apt_upgradable_output, parse_sysadmin_args, CommandRunner,
    OsEnvMode, PackCategory, PackId, SysAdminCommand,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

type RecordedCall = (String, Vec<String>, Vec<(String, String)>);

#[derive(Default)]
struct MockRunner {
    calls: Vec<RecordedCall>,
    files: HashMap<PathBuf, Vec<u8>>,
    existing_paths: HashSet<PathBuf>,
}

impl MockRunner {
    fn with_existing(paths: &[&str]) -> Self {
        let mut s = Self::default();
        for p in paths {
            s.existing_paths.insert(PathBuf::from(p));
        }
        s
    }

    fn has_call(&self, prog: &str, expected_args: &[&str]) -> bool {
        self.calls.iter().any(|(p, a, _)| {
            p == prog
                && a.len() == expected_args.len()
                && a.iter().zip(expected_args.iter()).all(|(x, y)| x == y)
        })
    }

    fn index_of_call(&self, prog: &str, prefix_args: &[&str]) -> Option<usize> {
        self.calls.iter().position(|(p, a, _)| {
            p == prog
                && a.len() >= prefix_args.len()
                && a.iter().zip(prefix_args.iter()).all(|(x, y)| x == y)
        })
    }
}

impl CommandRunner for MockRunner {
    fn run(
        &mut self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<(i32, String), String> {
        self.calls.push((
            program.to_string(),
            args.iter().map(|s| (*s).to_string()).collect(),
            env.iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        ));
        Ok((0, format!("ok: {program} {}", args.join(" "))))
    }

    fn write_file(&mut self, path: &Path, data: &[u8]) -> Result<(), String> {
        self.files.insert(path.to_path_buf(), data.to_vec());
        self.existing_paths.insert(path.to_path_buf());
        Ok(())
    }

    fn file_exists(&self, path: &Path) -> bool {
        self.existing_paths.contains(path) || self.files.contains_key(path)
    }
}

#[test]
fn rejects_unknown_subcommands_arbitrary_packages_and_user_home_packs() {
    assert!(parse_sysadmin_args(std::iter::empty::<&str>()).is_err());
    assert!(parse_sysadmin_args(["exec", "sh"]).is_err());
    assert!(parse_sysadmin_args(["install-pack", "nmap"]).is_err());
    assert!(parse_sysadmin_args(["install-pack", "dev-rust"]).is_err());
    assert!(parse_sysadmin_args(["install-pack", "dev-agy"]).is_err());
    assert!(parse_sysadmin_args(["install-pack", "dev-python;id"]).is_err());
    assert!(parse_sysadmin_args(["install-pack", "--option"]).is_err());
    assert!(parse_sysadmin_args(["bluetooth", "toggle"]).is_err());
    assert!(parse_sysadmin_args(["android", "restart"]).is_err());
    assert!(parse_sysadmin_args(["apply-mode", "extreme"]).is_err());
    assert!(parse_sysadmin_args(["apt-upgrade", "extra-arg"]).is_err());

    assert_eq!(
        parse_sysadmin_args(["bluetooth", "on"]).unwrap(),
        SysAdminCommand::BluetoothSet(true)
    );
    assert_eq!(
        parse_sysadmin_args(["bluetooth", "off"]).unwrap(),
        SysAdminCommand::BluetoothSet(false)
    );
    assert_eq!(
        parse_sysadmin_args(["android", "start"]).unwrap(),
        SysAdminCommand::AndroidService { start: true }
    );
    assert_eq!(
        parse_sysadmin_args(["android", "stop"]).unwrap(),
        SysAdminCommand::AndroidService { start: false }
    );
    assert_eq!(
        parse_sysadmin_args(["apt-refresh"]).unwrap(),
        SysAdminCommand::AptRefresh
    );
    assert_eq!(
        parse_sysadmin_args(["apt-upgrade"]).unwrap(),
        SysAdminCommand::AptUpgrade
    );

    for slug in [
        "dev-node",
        "dev-python",
        "dev-cpp-gtk",
        "sec-recon",
        "sec-web",
        "sec-audit",
        "android-waydroid",
        "windows-wine",
    ] {
        let cmd = parse_sysadmin_args(["install-pack", slug]).unwrap();
        assert!(matches!(cmd, SysAdminCommand::InstallPack(_)));
        let ucmd = parse_sysadmin_args(["uninstall-pack", slug]).unwrap();
        assert!(matches!(ucmd, SysAdminCommand::UninstallPack(_)));
    }
    for user_slug in ["dev-rust", "dev-flutter", "dev-agy", "android-tinydroid"] {
        assert!(parse_sysadmin_args(["install-pack", user_slug]).is_err());
        assert!(parse_sysadmin_args(["uninstall-pack", user_slug]).is_err());
    }
}

#[test]
fn strictly_separates_developer_toolchains_kali_sec_packs_and_android_subsystem() {
    let dev: Vec<PackId> = PackId::ALL
        .into_iter()
        .filter(|p| p.category() == PackCategory::DeveloperToolchain)
        .collect();
    let sec: Vec<PackId> = PackId::ALL
        .into_iter()
        .filter(|p| p.category() == PackCategory::KaliSecPack)
        .collect();
    let android: Vec<PackId> = PackId::ALL
        .into_iter()
        .filter(|p| p.category() == PackCategory::AndroidSubsystem)
        .collect();
    let windows: Vec<PackId> = PackId::ALL
        .into_iter()
        .filter(|p| p.category() == PackCategory::WindowsSubsystem)
        .collect();

    assert_eq!(dev.len(), 6);
    assert_eq!(sec.len(), 3);
    assert_eq!(
        android,
        vec![PackId::AndroidTinydroid, PackId::AndroidWaydroid]
    );
    assert_eq!(windows, vec![PackId::WindowsWine]);

    // Review Focus #4: DevFlutter must probe real flutter+dart SDK in user-space, while DevCppGtk probes C/C++ GTK tools
    assert_eq!(PackId::DevFlutter.probe_binaries(), &["flutter", "dart"]);
    assert_eq!(
        PackId::DevCppGtk.probe_binaries(),
        &["clang", "cmake", "ninja", "pkg-config"]
    );
    assert!(!PackId::DevRust.requires_root_helper());
    assert!(!PackId::DevFlutter.requires_root_helper());
    assert!(!PackId::DevAgy.requires_root_helper());
    assert!(!PackId::AndroidTinydroid.requires_root_helper());
    assert!(PackId::DevCppGtk.requires_root_helper());
    assert!(PackId::DevNode.requires_root_helper());
    assert!(PackId::SecRecon.requires_root_helper());
    assert!(PackId::AndroidWaydroid.requires_root_helper());
    assert!(PackId::WindowsWine.requires_root_helper());

    let dev_pkgs: HashSet<&str> = dev
        .iter()
        .flat_map(|p| p.apt_packages().iter().copied())
        .collect();
    let sec_pkgs: HashSet<&str> = sec
        .iter()
        .flat_map(|p| p.apt_packages().iter().copied())
        .collect();
    assert!(
        dev_pkgs.is_disjoint(&sec_pkgs),
        "Developer Toolchains and Kali-Sec Packs must share zero APT packages"
    );
}

#[test]
fn mode_transitions_never_autostart_bluetooth_or_waydroid_and_ram_saver_stops_both() {
    let mut runner = MockRunner::with_existing(&["/usr/sbin/rfkill", "/proc/sys/vm/drop_caches"]);
    execute_sysadmin_command(
        &SysAdminCommand::ApplyMode(OsEnvMode::RamSaver),
        &mut runner,
    )
    .expect("ram-saver succeeds");

    assert!(runner.has_call("systemctl", &["stop", "bluetooth.service"]));
    assert!(runner.has_call("systemctl", &["stop", "waydroid-container.service"]));
    assert!(runner.has_call("systemctl", &["stop", "cups.service"]));
    assert!(runner.has_call("systemctl", &["stop", "avahi-daemon.service"]));
    assert!(runner.has_call("/usr/sbin/rfkill", &["block", "bluetooth"]));
    assert_eq!(
        runner
            .files
            .get(Path::new("/proc/sys/vm/drop_caches"))
            .map(Vec::as_slice),
        Some(&b"1\n"[..])
    );

    // Transitioning back to Daily, Developer, or Security must NEVER auto-start Bluetooth or Waydroid!
    runner.calls.clear();
    for mode in [OsEnvMode::Daily, OsEnvMode::Developer, OsEnvMode::Security] {
        execute_sysadmin_command(&SysAdminCommand::ApplyMode(mode), &mut runner)
            .expect("mode switch succeeds");
    }

    let forbidden_start = runner.calls.iter().any(|(prog, args, _)| {
        prog == "systemctl"
            && args.first().map(String::as_str) == Some("start")
            && args
                .iter()
                .any(|a| a.contains("bluetooth") || a.contains("waydroid") || a.contains("blueman"))
    });
    assert!(
        !forbidden_start,
        "Switching to Daily/Developer/Security must NEVER start bluetooth or waydroid automatically"
    );
}

#[test]
fn android_waydroid_pack_disables_autostart_immediately_after_init() {
    let mut runner = MockRunner::with_existing(&[
        "/usr/share/keyrings/waydroid.gpg",
        "/etc/apt/sources.list.d/waydroid.list",
    ]);
    execute_sysadmin_command(
        &SysAdminCommand::InstallPack(PackId::AndroidWaydroid),
        &mut runner,
    )
    .expect("android-waydroid install succeeds");

    let apt_idx = runner
        .index_of_call(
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
            ],
        )
        .expect("must install waydroid weston cage xwayland lxc");
    let init_idx = runner
        .index_of_call("waydroid", &["init", "-s", "VANILLA", "-f"])
        .expect("must initialize VANILLA waydroid image");
    let disable_idx = runner
        .index_of_call(
            "systemctl",
            &["disable", "--now", "waydroid-container.service"],
        )
        .expect("must immediately disable waydroid-container.service at boot");

    assert!(apt_idx < init_idx && init_idx < disable_idx);
}

#[test]
fn parses_apt_list_and_apt_get_simulated_upgradable_outputs_with_security_badges() {
    let sample_apt_list = "\
Listing... Done
firefox/mozilla 133.0.3~build1 amd64 [upgradable from: 133.0~build1]
libssl3/jammy-security,jammy-updates 3.0.2-0ubuntu1.18 amd64 [upgradable from: 3.0.2-0ubuntu1.15]
curl/jammy-updates 7.81.0-1ubuntu1.20 amd64 [upgradable from: 7.81.0-1ubuntu1.18]
";
    let parsed_a = parse_apt_upgradable_output(sample_apt_list);
    assert_eq!(parsed_a.len(), 3);
    assert_eq!(parsed_a[0].name, "firefox");
    assert_eq!(parsed_a[0].installed_version, "133.0~build1");
    assert_eq!(parsed_a[0].candidate_version, "133.0.3~build1");
    assert!(!parsed_a[0].is_security);

    assert_eq!(parsed_a[1].name, "libssl3");
    assert!(parsed_a[1].is_security);

    let sample_apt_sim = "\
Reading package lists...
Building dependency tree...
Inst openssl [3.0.2-0ubuntu1.15] (3.0.2-0ubuntu1.18 Ubuntu:22.04/jammy-security [amd64])
Inst bash [5.1-6ubuntu1] (5.1-6ubuntu1.1 Ubuntu:22.04/jammy-updates [amd64])
Conf openssl (3.0.2-0ubuntu1.18 Ubuntu:22.04/jammy-security [amd64])
";
    let parsed_b = parse_apt_upgradable_output(sample_apt_sim);
    assert_eq!(parsed_b.len(), 2);
    assert_eq!(parsed_b[0].name, "openssl");
    assert_eq!(parsed_b[0].installed_version, "3.0.2-0ubuntu1.15");
    assert_eq!(parsed_b[0].candidate_version, "3.0.2-0ubuntu1.18");
    assert!(parsed_b[0].is_security);
    assert_eq!(parsed_b[1].name, "bash");
    assert!(!parsed_b[1].is_security);
}

#[test]
fn dev_node_stages_gpg_outside_world_writable_tmp_unlinks_temp_and_passes_dpkg_confold() {
    let mut runner = MockRunner::default();
    execute_sysadmin_command(&SysAdminCommand::InstallPack(PackId::DevNode), &mut runner)
        .expect("dev-node install succeeds");

    // Zero calls may read or write inside world-writable /tmp
    for (prog, args, _) in &runner.calls {
        for arg in args {
            assert!(
                !arg.starts_with("/tmp/"),
                "Root helper must never stage GPG keys in sticky /tmp ({prog} {arg})"
            );
        }
    }
    assert!(
        runner.has_call("rm", &["-f", "/etc/apt/keyrings/.nodesource.asc.tmp"],),
        "Temporary armored NodeSource GPG key must be unlinked after dearmoring"
    );

    // Every `apt-get install` invocation must carry --force-confdef and --force-confold
    let install_calls: Vec<&Vec<String>> = runner
        .calls
        .iter()
        .filter(|(p, a, _)| p == "apt-get" && a.first().map(|s| s.as_str()) == Some("install"))
        .map(|(_, a, _)| a)
        .collect();
    assert!(install_calls.len() >= 2);
    for argv in install_calls {
        assert!(
            argv.iter().any(|x| x == "Dpkg::Options::=--force-confdef")
                && argv.iter().any(|x| x == "Dpkg::Options::=--force-confold"),
            "apt-get install missing noninteractive conffile flags: {argv:?}"
        );
    }
}

#[test]
fn windows_wine_pack_enables_i386_and_configures_winehq_jammy_without_add_apt_repository() {
    assert_eq!(PackId::from_slug("windows-wine"), Some(PackId::WindowsWine));
    assert_eq!(
        PackId::WindowsWine.category(),
        PackCategory::WindowsSubsystem
    );
    assert_eq!(
        parse_sysadmin_args(["install-pack", "windows-wine"]),
        Ok(SysAdminCommand::InstallPack(PackId::WindowsWine))
    );

    let mut runner = MockRunner::default();
    execute_sysadmin_command(
        &SysAdminCommand::InstallPack(PackId::WindowsWine),
        &mut runner,
    )
    .expect("windows-wine install succeeds");

    // Must never invoke add-apt-repository (breaks under ID=mutara) and never use /tmp
    for (prog, args, _) in &runner.calls {
        assert_ne!(
            prog, "add-apt-repository",
            "Must never invoke add-apt-repository under custom ID=mutara"
        );
        for arg in args {
            assert!(
                !arg.starts_with("/tmp/"),
                "Root helper must never stage WineHQ keys in /tmp ({prog} {arg})"
            );
        }
    }

    let i386_idx = runner
        .index_of_call("dpkg", &["--add-architecture", "i386"])
        .expect("must enable i386 multiarch for 32-bit + 64-bit Windows .exe compatibility");
    let key_idx = runner
        .index_of_call(
            "curl",
            &[
                "-4fsSL",
                "https://dl.winehq.org/wine-builds/winehq.key",
                "-o",
                "/etc/apt/keyrings/winehq-archive.key",
            ],
        )
        .expect("must fetch official WineHQ archive key into /etc/apt/keyrings");
    let upd_idx = runner
        .index_of_call("apt-get", &["update", "-o", "Acquire::ForceIPv4=true"])
        .expect("must refresh APT after configuring WineHQ Jammy source");
    let inst_idx = runner
        .index_of_call(
            "apt-get",
            &[
                "install",
                "-y",
                "--install-recommends",
                "--allow-downgrades",
                "winehq-stable",
            ],
        )
        .expect("must install winehq-stable with --allow-downgrades for Multi-Arch PPA alignment");

    assert!(i386_idx < upd_idx && key_idx < upd_idx && upd_idx < inst_idx);

    let pin_bytes = runner
        .files
        .get(Path::new(
            "/etc/apt/preferences.d/99-mutara-multiarch-ppa-guard",
        ))
        .expect(
            "must write Multi-Arch PPA guard pin so ondrej/php libgd3 never blocks i386 WineHQ",
        );
    let pin_txt = String::from_utf8_lossy(pin_bytes);
    assert!(pin_txt.contains("Package: libgd3 libgd3:i386"));
    assert!(pin_txt.contains("Pin: release o=Ubuntu"));
    assert!(pin_txt.contains("Pin-Priority: 1001"));
    assert!(pin_txt.contains("Pin: release o=LP-PPA-ondrej-php"));

    let sources_bytes = runner
        .files
        .get(Path::new("/etc/apt/sources.list.d/winehq-jammy.sources"))
        .expect("must write explicit Jammy DEB822 winehq-jammy.sources");
    let sources_txt = String::from_utf8_lossy(sources_bytes);
    assert!(sources_txt.contains("URIs: https://dl.winehq.org/wine-builds/ubuntu"));
    assert!(sources_txt.contains("Suites: jammy"));
    assert!(sources_txt.contains("Architectures: amd64 i386"));
    assert!(sources_txt.contains("Signed-By: /etc/apt/keyrings/winehq-archive.key"));

    let cups_disable_idx = runner
        .index_of_call(
            "systemctl",
            &[
                "disable",
                "--now",
                "cups.service",
                "cups.socket",
                "cups.path",
                "cups-browsed.service",
            ],
        )
        .expect("must disable newly pulled-in cups daemons to keep 0 MB idle WineHQ overhead");
    let avahi_disable_idx = runner
        .index_of_call(
            "systemctl",
            &[
                "disable",
                "--now",
                "avahi-daemon.service",
                "avahi-daemon.socket",
            ],
        )
        .expect("must disable newly pulled-in avahi-daemon to keep 0 MB idle WineHQ overhead");
    assert!(inst_idx < cups_disable_idx && inst_idx < avahi_disable_idx);

    // Pre-existing host CUPS/Avahi installations must not be disabled
    let mut pre_runner = MockRunner::with_existing(&["/usr/sbin/cupsd", "/usr/sbin/avahi-daemon"]);
    execute_sysadmin_command(
        &SysAdminCommand::InstallPack(PackId::WindowsWine),
        &mut pre_runner,
    )
    .expect("windows-wine install succeeds with pre-existing cups/avahi");
    assert!(!pre_runner.has_call("systemctl", &["disable", "--now", "cups.service"]));
    assert!(!pre_runner.has_call("systemctl", &["disable", "--now", "avahi-daemon.service"]));
}

#[test]
fn install_theme_macos_glass_activates_native_stamp_without_plank_and_uninstall_pack_cleans_up() {
    assert_eq!(PackId::ALL.len(), 12);
    assert!(parse_sysadmin_args(["install-theme"]).is_err());
    assert!(parse_sysadmin_args(["install-theme", "other"]).is_err());
    assert!(parse_sysadmin_args(["install-theme", "macos-glass", "extra"]).is_err());
    assert_eq!(
        parse_sysadmin_args(["install-theme", "macos-glass"]).unwrap(),
        SysAdminCommand::InstallThemeMacosGlass
    );

    let mut runner = MockRunner::with_existing(&["/usr/bin/udevadm"]);
    execute_sysadmin_command(&SysAdminCommand::InstallThemeMacosGlass, &mut runner)
        .expect("macos-glass theme pack install succeeds");

    assert!(
        !runner
            .calls
            .iter()
            .any(|(p, a, _)| { p == "apt-get" && a.iter().any(|arg| arg == "plank") }),
        "macos-glass must use native MutaraDock without downloading legacy plank/bamfdaemon"
    );

    let udev_bytes = runner
        .files
        .get(Path::new(
            "/etc/udev/rules.d/70-mutara-touchpad-gesture.rules",
        ))
        .expect("must ensure touchpad uaccess udev rule exists");
    assert!(String::from_utf8_lossy(udev_bytes).contains("ID_INPUT_TOUCHPAD"));

    assert!(runner
        .files
        .contains_key(Path::new("/var/lib/mutara/themes/macos-glass.stamp")));

    // Verify UninstallPack stops Waydroid, purges package, and cleans /var/lib/waydroid
    let mut un_runner = MockRunner::with_existing(&["/var/lib/waydroid"]);
    execute_sysadmin_command(
        &SysAdminCommand::UninstallPack(PackId::AndroidWaydroid),
        &mut un_runner,
    )
    .expect("uninstall android-waydroid succeeds");
    assert!(un_runner.has_call(
        "systemctl",
        &["disable", "--now", "waydroid-container.service"]
    ));
    assert!(
        un_runner
            .index_of_call("apt-get", &["remove", "--purge", "-y", "waydroid"])
            .is_some(),
        "must purge waydroid package"
    );
    assert!(
        !un_runner.has_call("apt-get", &["autoremove", "-y"]),
        "UninstallPack must never run unattended apt-get autoremove -y"
    );
    assert!(un_runner.has_call("rm", &["-rf", "/var/lib/waydroid"]));
}
