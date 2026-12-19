# Mutara System (`Mutara Control Center`) v0.3.0

Native GTK4 + Rust system management, hardware-aware tuning, and on-demand modular software suite built specifically for **MutaraOS 0.3.0 LTS (Slate)**.

## Highlights in v0.3.0

- **MutaraOS Centralized Slate Design System:** Integrates directly with `/usr/share/mutara/design-system/tokens.css` with a compile-time embedded Slate CSS & SVG icon fallback so the UI remains crisp across live and installed environments.
- **Unified Software & Updates Module (`mutara-sysadmin-helper`):**
  - **OS Environment Modes:** Instant transitions across `Daily`, `Developer`, `Security`, and `RAM Saver`.
  - **Never-Auto-On Bluetooth:** Strictly on-demand `bluetooth.service` + `rfkill` radio control (`0 MB` idle overhead at boot).
  - **On-Demand APT System Updater:** Cached upgradable scan and Polkit-authenticated system upgrades with live log streaming and zero background update timers.
  - **Modular Developer Toolchains & Kali-Sec Packs:** Strictly isolated 1-click installation for Rust, Node.js 20 LTS, Python 3 Dev/pipx, Flutter/CMake desktop deps, Google Antigravity CLI (`agy`), and modular Kali-Sec packs.
  - **Android (`.apk`) Subsystem:** On-demand Waydroid + Cage X11 Kiosk runtime with Start/Stop container control and direct `.apk` package installation.
- **Low-Memory GTK4 Performance:** Tabular virtualized `Task Manager` (`0` per-row `ProgressBar` allocations), active-page-only polling, and automatic buffer release on inactive tabs.

## Release Assets & Verification

- `mutara-control-center_0.3.0_amd64.deb` — Native Debian/Ubuntu package (compatible with Ubuntu 24.04 / MutaraOS builds)
- `mutara-control-center-linux-amd64.tar.gz` — Portable `x86_64` bundle (`mutara-control-center`, `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper`, Polkit policies, icons, launcher)
- `install.sh` — Standalone SHA-256 verified installer
- `INSTALL.md` — End-user installation and verification guide
- `SHA256SUMS` — SHA-256 checksums for all release assets

Verify checksums after downloading:

```bash
sha256sum -c SHA256SUMS
```
