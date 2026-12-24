# Mutara System (`org.mutara.ControlCenter`) v0.4.1: Installation Guide

This guide covers installing, verifying, launching, and uninstalling prebuilt **Mutara System** (`mutara-control-center` `v0.4.1`, including `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper`, and OTA Frosted-Glass desktop theme assets) release packages on **MutaraOS 0.4.0+ LTS (Slate)** and compatible `x86_64` (`amd64`) Linux distributions.

> **Important:** Mutara System is designed specifically for **MutaraOS**. While its centralized Slate CSS design system includes an embedded compile-time fallback palette and icons, OS control features in **Software & Updates** require MutaraOS's Polkit policies and `/usr/local/bin/mutara-*` runtime scripts. Always launch `mutara-control-center` as your **normal desktop user** (never as `root`).

---

## 1. Verify Downloaded Release Files

Download `SHA256SUMS` into the same directory as your `.deb`, `install.sh`, or `.tar.gz` file and run:

```bash
sha256sum -c --ignore-missing SHA256SUMS
# Or, when all 4 assets are present:
sha256sum -c SHA256SUMS
```

Proceed only when every downloaded file reports **`OK`**.

---

## 2. Install or Upgrade Mutara System

### Option A: Official Mutara APT Repository / OTA Upgrade (Recommended on MutaraOS)

```bash
sudo apt update
sudo apt install -y mutara-control-center
```

### Option B: Local `.deb` Package (MutaraOS / Ubuntu / Debian)

```bash
sudo apt update
sudo apt install -y ./mutara-control-center_0.4.1_amd64.deb
```

### Option C: Standalone `install.sh` Auto-Installer

```bash
curl -fsSLO https://github.com/muktiaji13/mutara-system/releases/latest/download/install.sh
chmod +x install.sh
sudo ./install.sh
```

### Option D: Portable Linux Bundle (`mutara-control-center-linux-amd64.tar.gz`)

```bash
tar -xzf mutara-control-center-linux-amd64.tar.gz
cd mutara-control-center-0.4.1-linux-amd64
sudo ./install.sh
```

---

## 3. Runtime Dependencies

- **Required:** `glibc >= 2.34`, `libgtk-4-1 >= 4.6`, `GLib/GIO >= 2.72`, `Cairo`, `librsvg2-common`.
- **MutaraOS System Actions:** `policykit-1` (`pkexec` + Polkit authentication agent) for `org.mutara.SystemTuner.policy` and `org.mutara.SysAdmin.policy`.
- **Recommended:** `xdg-desktop-portal-gtk` and `gsettings-desktop-schemas`.

---

## 4. Launch & Uninstall

Launch as your normal desktop user:

```bash
mutara-control-center
```

Uninstall cleanly (preserving `~/.config/mutara-control-center/settings.conf` and personal `mutara-backup-*` archives):

```bash
sudo apt remove -y mutara-control-center
# or from extracted tarball:
cd mutara-control-center-0.4.1-linux-amd64
sudo ./uninstall.sh
```
