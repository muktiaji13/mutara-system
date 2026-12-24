# Mutara System (`Mutara Control Center`) v0.3.1

Native GTK4 + Rust system management, hardware-aware tuning, and on-demand modular software suite built specifically for **MutaraOS 0.3.0+ LTS (Slate)**.

## Highlights in v0.3.1

- **On-Demand Windows (`.exe`) WineHQ Official Stable Subsystem:**
  - 1-click installation of **WineHQ Official Stable** (64-bit + 32-bit multiarch via explicit DEB822 `/etc/apt/sources.list.d/winehq-jammy.sources` & `/etc/apt/keyrings/winehq-archive.key`, `0 MB` pre-installed overhead).
  - Dedicated **Windows (`.exe`)** sub-tab in **Software & Updates** with live `wineserver` runtime badge (`Idle (0 MB RAM)` / `Running`), non-blocking **Run `.exe` File…** picker (`WINEDEBUG=-all`), **Wine Settings (`winecfg`)**, and **Stop Wine Processes (`wineserver -k`)**.
  - Automatic `wineserver -k` teardown on **RAM Saver** mode and direct `.exe` double-click integration in **Mutara Files** via `/usr/local/bin/mutara-wine`.
- **Compact 5-Tab Segmented Navigation:** Fits cleanly inside `min_w = 860px` (`1366x768` displays) alongside the 11-route sidebar.

## Release Assets & Verification

- `mutara-control-center_0.3.1_amd64.deb` - Native Debian/Ubuntu package
- `mutara-control-center-linux-amd64.tar.gz` - Portable `x86_64` bundle (`mutara-control-center`, `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper`, Polkit policies, icons, launcher)
- `install.sh` - Standalone SHA-256 verified installer
- `INSTALL.md` - End-user installation and verification guide
- `SHA256SUMS` - SHA-256 checksums for all release assets

Verify checksums after downloading:

```bash
sha256sum -c SHA256SUMS
```
