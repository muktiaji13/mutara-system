#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Mukti
#
# Installer for Mutara System Tuner CLI (mutara-tuner), narrowly-scoped helper
# (mutara-tuner-helper), and Polkit policy (org.mutara.SystemTuner.policy).

set -euo pipefail
umask 022

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

USER_MODE=0
PREFIX=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --user)
            USER_MODE=1
            shift
            ;;
        --prefix)
            [[ $# -ge 2 ]] || { echo "Error: --prefix requires a path" >&2; exit 1; }
            PREFIX="$2"
            shift 2
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./scripts/install-tuner.sh [--user | --prefix <DIR>]

Options:
  --user          Install mutara-tuner CLI into ~/.local/bin (no root needed)
  --prefix <DIR>  Install under explicit prefix (default: /usr when run as root)
EOF
            exit 0
            ;;
        *)
            echo "Error: Unknown argument '$1'" >&2
            exit 1
            ;;
    esac
done

if [[ "${USER_MODE}" -eq 1 ]]; then
    PREFIX="${HOME:?HOME not set}/.local"
elif [[ -z "${PREFIX}" ]]; then
    if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
        PREFIX="/usr"
    else
        echo "Error: System-wide installation requires root. Run 'sudo ./scripts/install-tuner.sh' or pass '--user'." >&2
        exit 1
    fi
fi

CLI_BIN="${REPO_ROOT}/target/release/mutara-tuner"
HELPER_BIN="${REPO_ROOT}/target/release/mutara-tuner-helper"
POLICY_SRC="${REPO_ROOT}/packaging/polkit/org.mutara.SystemTuner.policy"

if [[ ! -f "${CLI_BIN}" || ! -f "${HELPER_BIN}" ]]; then
    echo "[Mutara Tuner] Building release binaries..."
    cargo build --manifest-path "${REPO_ROOT}/Cargo.toml" -p mutara-tuner --release --locked
fi

install_safe() {
    local mode="$1"
    local src="$2"
    local dst="$3"
    local ddir
    ddir="$(dirname "${dst}")"
    mkdir -p "${ddir}"
    [[ ! -L "${ddir}" ]] || { echo "Error: Refusing symlink directory '${ddir}'" >&2; exit 1; }
    [[ ! -L "${dst}" ]] || { echo "Error: Refusing symlink file '${dst}'" >&2; exit 1; }
    local tmp="${dst}.mutara-tmp.$$"
    install -m "${mode}" "${src}" "${tmp}"
    mv -f "${tmp}" "${dst}"
}

install_safe 0755 "${CLI_BIN}" "${PREFIX}/bin/mutara-tuner"
echo "[Mutara Tuner] Installed CLI to ${PREFIX}/bin/mutara-tuner"

if [[ "${USER_MODE}" -eq 0 ]]; then
    install_safe 0755 "${HELPER_BIN}" "${PREFIX}/libexec/mutara-tuner-helper"
    install_safe 0644 "${POLICY_SRC}" "${PREFIX}/share/polkit-1/actions/org.mutara.SystemTuner.policy"
    echo "[Mutara Tuner] Installed helper to ${PREFIX}/libexec/mutara-tuner-helper"
    echo "[Mutara Tuner] Installed Polkit policy to ${PREFIX}/share/polkit-1/actions/org.mutara.SystemTuner.policy"
fi
