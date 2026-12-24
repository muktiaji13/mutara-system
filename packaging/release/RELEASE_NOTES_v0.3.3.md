# Mutara System (`Mutara Control Center`) v0.3.3

Native GTK4 + Rust system management, hardware-aware tuning, and on-demand modular software suite built specifically for **MutaraOS 0.3.0+ LTS (Slate)**.

## Highlights in v0.3.3

- **Hardware-Accelerated Weston X11 Kiosk Bridge for Android (`.apk`) / Waydroid:**
  - Provisions `weston`, `xwayland`, `cage`, `waydroid`, and `lxc` inside `PackId::AndroidWaydroid` (`mutara-sysadmin-helper`) to resolve `wlroots 0.14` Intel Gen9 X11 output test failures on Ubuntu 22.04 Jammy (`1080x680` hardware-accelerated window via `kiosk-shell.so` that automatically tears down the Waydroid session on close).
  - Automatically configures `/usr/share/applications/Waydroid.desktop` to launch via `/usr/local/bin/mutara-android launch` and exposes installed `.apk` apps cleanly in the XFCE Whisker Menu under `Utility`.

## Release Assets & Verification

- `mutara-control-center_0.3.3_amd64.deb` - Native Debian/Ubuntu package
- `mutara-control-center-linux-amd64.tar.gz` - Portable `x86_64` bundle (`mutara-control-center`, `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper`, Polkit policies, icons, launcher)
- `install.sh` - Standalone SHA-256 verified installer
- `INSTALL.md` - End-user installation and verification guide
- `SHA256SUMS` - SHA-256 checksums for all release assets

Verify checksums after downloading:

```bash
sha256sum -c SHA256SUMS
```
