// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Mukti
//
// Polkit-governed privileged helper for MutaraOS OS modes, Bluetooth/Waydroid power,
// on-demand APT updates, and static-whitelist toolchain/security packs.

use mutara_tuner::sysadmin::{
    execute_sysadmin_command, parse_sysadmin_args, RealCommandRunner,
};
use std::process::ExitCode;

fn main() -> ExitCode {
    // SAFETY: `umask` is async-signal-safe and ensures root-written APT keyring/list files are 0644.
    unsafe {
        libc::umask(0o022);
    }

    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = match parse_sysadmin_args(&raw_args) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("mutara-sysadmin-helper argument error: {err}");
            return ExitCode::from(2);
        }
    };

    let mut runner = RealCommandRunner;
    match execute_sysadmin_command(&cmd, &mut runner) {
        Ok(msg) => {
            if !msg.trim().is_empty() {
                println!("{msg}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("mutara-sysadmin-helper execution error: {err}");
            ExitCode::from(1)
        }
    }
}
