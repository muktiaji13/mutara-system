# Mutara System (`Mutara Control Center`) v0.3.2

Native GTK4 + Rust system management, hardware-aware tuning, and on-demand modular software suite built specifically for **MutaraOS 0.3.0+ LTS (Slate)**.

## Highlights in v0.3.2

- **Multi-Arch PPA Pinning for Seamless WineHQ Stable Installation alongside PHP 8.3 (`ppa:ondrej/php`):**
  - Resolves `winehq-stable` (`11.0.0.0~jammy-1`) `Multi-Arch: same` dependency conflicts on systems running local Pterodactyl Panel (`ppa:ondrej/php`), where `libgd3:amd64` (`2.3.3-13+ubuntu22.04.1+deb.sury.org+1`) lacked a matching `i386` build required by `wine-stable-i386` -> `libgphoto2-6:i386`.
  - Automatically stages `/etc/apt/preferences.d/99-mutara-multiarch-ppa-guard` to keep `libgd3` (`amd64` + `i386`) and non-PHP shared C libraries aligned to official Ubuntu Jammy (`Pin-Priority: 1001` / `100`) while keeping all `php*` packages at `500`, and invokes `apt-get install -y --install-recommends --allow-downgrades winehq-stable` safely without affecting Pterodactyl Panel's PHP 8.3 runtime.
- **Zero-Daemon-Bloat Guard for WineHQ Recommended Dependencies:**
  - Automatically stops and disables newly pulled-in `cups` and `avahi-daemon` background units when installing `winehq-stable` (unless pre-installed by the user), keeping idle RAM overhead at `0 MB`.

## Release Assets & Verification

- `mutara-control-center_0.3.2_amd64.deb` — Native Debian/Ubuntu package
- `mutara-control-center-linux-amd64.tar.gz` — Portable `x86_64` bundle (`mutara-control-center`, `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper`, Polkit policies, icons, launcher)
- `install.sh` — Standalone SHA-256 verified installer
- `INSTALL.md` — End-user installation and verification guide
- `SHA256SUMS` — SHA-256 checksums for all release assets

Verify checksums after downloading:

```bash
sha256sum -c SHA256SUMS
```
