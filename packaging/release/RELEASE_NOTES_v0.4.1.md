# Mutara Control Center v0.4.1 (OTA Frosted-Glass Notifications & Desktop Theme Sync)

Over-the-Air (OTA) desktop update for existing `MutaraOS v0.4.0` installations and Ubuntu 22.04 Jammy (`GLIBC <= 2.35`) systems. Upgrades OS notifications (`xfce4-notifyd`) and desktop theme synchronization to true 32-bit RGBA Frosted Glass without modifying or re-downloading the `v0.4.0` OS ISO.

## Highlights

- **True 32-Bit RGBA Frosted-Glass OS Notifications (`xfce4-notifyd`):**
  - Ships dedicated `Mutara-Glass` and `Mutara-Dark` `xfce-notify-4.0/gtk.css` themes (`12px` rounded ice-slate frosted gradient, luminous specular glass rim, crisp `#F8FAFC` typography, styled action buttons, and progress bars).
  - Keeps `xfce4-notifyd` `/initial-opacity` at `1.0` so notification text and vector icons remain 100% sharp while `picom` `dual_kawase` (`strength = 8`, `background-fixed = true`) blurs the desktop behind the translucent RGBA surface.
  - Updates `picom-glass-glx.conf` with `notification = { fade = false; shadow = false; opacity = 1.0; };` and shadow exclusions to eliminate rectangular shadow boxes around rounded notification corners.
- **Automatic OTA Theme & Profile Synchronization:**
  - Bundles `/usr/local/bin/mutara-profile`, `/etc/xdg/mutara/picom-glass-{glx,xrender}.conf`, `/usr/share/mutara/design-system/*.css`, and `/usr/share/themes/Mutara-{Dark,Glass}/xfce-notify-4.0/gtk.css` inside `mutara-control-center_0.4.1_amd64.deb`, with automatic live-session `mutara-profile sync-ui` activation during `postinst`.
  - Adds symlink-safe `O_NOFOLLOW` user-session theme asset synchronization in `config_desktop.rs` (`~/.local/share/themes/Mutara-{Glass,Dark}/xfce-notify-4.0/gtk.css`, `~/.local/share/mutara/design-system/*.css`, and `~/.config/mutara/picom-glass-*.conf`) so standalone `.tar.gz` and `--user` installs receive the exact same Frosted Glass notification upgrade.
- **Typography & Governance Hygiene:**
  - Removes legacy em-dash characters across UI strings and documentation in favor of clean ASCII punctuation.
  - Built natively against Ubuntu 22.04 Jammy (`GLIBC <= 2.35`, `libgtk-4-1 >= 4.6`) for direct installation via `Mutara App Center` and the signed Mutara APT Repository (`https://muktiaji13.github.io/mutara-apt-repo`).

## OTA Installation on Existing MutaraOS v0.4.0 Systems

Update directly from **Mutara App Center**, or run:

```bash
sudo apt update
sudo apt install -y mutara-control-center
```

## Verification

```bash
sha256sum -c SHA256SUMS
```
