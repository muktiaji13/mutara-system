# Mutara System - Control Center, System Tuner & SysAdmin Suite (`org.mutara.ControlCenter`)

**Mutara System** (`v0.4.1`) adalah suite manajemen sistem native **GTK 4 + Rust** yang dirancang **khusus untuk MutaraOS** oleh **Mukti**. Repositori ini berisi tiga komponen inti sistem MutaraOS dalam satu workspace Cargo:

1. **`mutara-control-center`** (`org.mutara.ControlCenter`) - Aplikasi GUI pusat kontrol desktop MutaraOS (10 modul inti + Settings).
2. **`mutara-tuner` & `mutara-tuner-helper`** (`crates/mutara-tuner`) - Engine CLI & Polkit helper untuk inspeksi bottleneck hardware (`/proc`, `/sys`, PSI, ZRAM) dan tuning kernel/memori transaksional dengan rollback aman.
3. **`mutara-sysadmin-helper`** (`crates/mutara-tuner`) - Helper Polkit *static-whitelist* (`org.mutara.SysAdmin.policy`) untuk pergantian **OS Environment Mode**, **On-Demand Bluetooth**, **APT System Updater**, **Modular Developer Toolchains**, **Kali-Sec Packs**, runtime aplikasi **Android (`.apk`)**, dan runtime **Windows (`.exe`)**.

Dirancang khusus untuk laptop hemat daya maupun desktop standar (seperti Intel Celeron N4020 dual-core 4-8 GB RAM dengan grafis terintegrasi), seluruh suite ini berjalan **tanpa daemon latar belakang permanen (`0 MB` idle overhead saat ditutup)** dan **tanpa polling pada halaman yang tidak aktif**.

---

## Khusus MutaraOS & Arsitektur CSS Design System

> [!IMPORTANT]
> **SUITE INI DIRANCANG KHUSUS UNTUK EKOSISTEM MUTARA OS (`MutaraOS 0.4.0+ LTS Slate` berbasis Ubuntu 22.04 Jammy HWE).**
>
> - **Arsitektur Tampilan & CSS (`tokens.css` + Embedded Fallback):** Secara default, `mutara-control-center` memuat token warna terpusat MutaraOS langsung dari `/usr/share/mutara/design-system/tokens.css` (atau path override `$MUTARA_TOKENS_CSS`). Sebagai pengaman, binary Rust juga menyertakan *compile-time fallback* (`FALLBACK_MUTARA_TOKENS_CSS` di `src/ui/mod.rs`), stylesheet `resources/style.css`, serta 17 ikon vektor SVG yang ter-embed langsung di binary - sehingga tampilan **Mutara Slate Dark** tidak akan rusak meskipun file CSS eksternal belum terpasang.
> - **Ketergantungan Fitur Sistem MutaraOS:** Walaupun tab pemantauan user-space (`Dashboard`, `Device Health`, `Task Manager`, `Storage Analyzer`, `Network Monitor`, `Startup Manager`, `System Care`, `Backup & Recovery`) membaca `/proc` dan `/sys` standar Linux, fitur kontrol OS di **Software & Updates** (**OS Modes** `Daily` / `Developer` / `Security` / `RAM Saver`, **Never-Auto-On Bluetooth**, **1-Click Toolchains**, **Kali-Sec Packs**, dan **Waydroid + Weston/Cage X11 Bridge**) terintegrasi langsung dengan Polkit policy dan script sistem bawaan **MutaraOS** (`/usr/local/bin/mutara-profile`, `mutara-bluetooth`, `mutara-android`).

---

## Persyaratan Sistem (MutaraOS)

| No | Komponen / Paket | Status | Keterangan & Fungsi |
| :-: | :--- | :---: | :--- |
| **1** | **GTK 4 Runtime (`libgtk-4-1 >= 4.6` & `librsvg2-common`)** | **WAJIB** | Library grafis utama (`x86_64`, `glibc >= 2.35`, X11/Wayland) beserta SVG loader. |
| **2** | **PolicyKit (`policykit-1` / `pkexec` + Polkit Auth Agent)** | **WAJIB** | Autentikasi terukur untuk `org.mutara.SystemTuner.policy` dan `org.mutara.SysAdmin.policy`. Aplikasi utama tetap dijalankan sebagai user biasa (bukan `root`). |
| **3** | **Mutara Design System (`/usr/share/mutara/design-system/tokens.css`)** | **Bawaan MutaraOS** | Token warna terpusat MutaraOS Slate (otomatis fallback ke palet Slate internal bila file tidak ada). |
| **4** | **`xdg-desktop-portal-gtk` & `gsettings-desktop-schemas`** | **Disarankan** | Dialog pilih file native dan sinkronisasi tema gelap (`prefer-dark`) sistem. |

### Instalasi Dependensi Build di MutaraOS:

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libgtk-4-dev librsvg2-common policykit-1 cargo rustc
```

*(Untuk menjalankan pengujian UI otomatis headless, pasang juga `xvfb` dan `dbus-x11`.)*

---

## Cara Build, Pasang & Jalankan

> [!WARNING]
> **JANGAN jalankan `mutara-control-center` menggunakan `sudo`!** Jalankan aplikasi sebagai user desktop biasa; operasi sistem yang butuh hak akses root akan meminta autentikasi lewat Polkit (`pkexec`) secara otomatis.

### 1. Build & Install Langsung dari Source

```bash
git clone git@github.com:muktiaji13/mutara-system.git
cd mutara-system

# Build seluruh workspace (GUI Control Center + CLI Tuner + 2 Polkit Helpers)
nice -n 10 env CARGO_BUILD_JOBS=2 cargo build --release --workspace --locked

# Install ke sistem (/usr/bin, /usr/libexec, ikon hicolor, launcher .desktop, & Polkit policy)
sudo ./scripts/install.sh
sudo install -Dm755 target/release/mutara-sysadmin-helper /usr/libexec/mutara-sysadmin-helper
sudo install -Dm644 packaging/polkit/org.mutara.SysAdmin.policy /usr/share/polkit-1/actions/org.mutara.SysAdmin.policy
```

Atau bangun paket `.deb` native untuk MutaraOS:

```bash
./scripts/build-deb.sh
sudo apt install -y ./target/debian/mutara-control-center_0.4.1_amd64.deb
```

### 2. Menjalankan Aplikasi & CLI

```bash
# Buka GUI Mutara Control Center (atau langsung buka modul Software & Updates):
mutara-control-center
mutara-control-center --page software-updates

# Cek inspeksi hardware & analisis bottleneck lewat CLI System Tuner:
mutara-tuner inspect
mutara-tuner analyze
```

Untuk menghapus instalasi sistem tanpa menghapus konfigurasi user (`~/.config/mutara-control-center/settings.conf`) maupun arsip backup pribadi (`mutara-backup-*`):

```bash
sudo ./scripts/uninstall.sh
```

---

## Modul yang Tersedia (`v0.3.0`)

- **Dashboard:** Pemantauan CPU terkalibrasi baseline, sensor suhu opsional, pemakaian RAM, kapasitas `Root Filesystem (/`) via `statvfs`, throughput jaringan RX/TX pada default route, beban `/proc/loadavg`, dan ringkasan sistem.
- **Device Health:** Deteksi prosesor `/proc/cpuinfo`, jumlah core logis, status suhu & beban CPU, pemakaian RAM + Swap/ZRAM, kapasitas penyimpanan, informasi OS/kernel, serta ambang kesehatan terkonfigurasi.
- **Task Manager:** Koleksi proses `/proc` di thread terpisah, kalkulasi CPU % berbasis `(pid, starttime)`, badge pemakaian RAM bertingkat, tabel virtual `ListView` hemat memori, pencarian/penyortiran instan, inspektor detail proses, dan penghentian proses `SIGTERM` dengan konfirmasi.
- **Storage Analyzer:** Enumerasi volume terpasang, pemindai filesystem `O_NOFOLLOW` di background yang bisa dibatalkan, penjelajah pohon direktori terukur, dan daftar file terbesar (*Top-K*).
- **Network Monitor:** Klasifikasi antarmuka fisik/virtual, evaluasi kesehatan koneksi, grafik riwayat RX/TX berbasis Cairo, inspeksi routing & DNS, serta interval pemantauan yang bisa dijeda (`1s` / `2s` / `5s`).
- **Startup Manager:** Audit dan override non-destruktif XDG autostart (`.desktop`), inspeksi unit & timer `systemd --user`, serta audit `crontab` dan profil shell dengan penyensoran kredensial otomatis.
- **System Care:** Pemindaian diagnostik *read-only* dan pembersihan aman berbasis *opt-in* untuk Trash (`files` + `info`), thumbnail cache, file lama di `/tmp`, cache browser/aplikasi, serta cache developer dengan proteksi proses aktif & open file descriptor.
- **Backup & Recovery:** Backup selektif multi-sumber (file, folder, atau campuran) dengan deteksi duplikat/overlap, layout arsip `payload/` bebas tabrakan nama, streaming `64 KiB`, manifest bersegel SHA-256 (`manifest.v1.mutara`), verifikasi integritas mandiri, dan pemulihan non-destruktif (`SkipExisting`, `RestoreOnlyMissing`, `RestoreIntoNewDirectory`).
- **System Tuner:** Integrasi GUI penuh untuk `mutara-tuner` - profil tuning tervalidasi hardware (`Balanced`, `Low Memory`, `Power Saving`, `Performance`), transaksi backup/verifikasi/rollback atomik lewat `mutara-tuner-helper`, dan benchmark sebelum/sesudah tanpa daemon background.
- **Software & Updates (Khusus MutaraOS `v0.3.0+`):**
  - **OS Environment Modes:** Pergantian instan antara `Daily`, `Developer`, `Security`, dan `RAM Saver` (mematikan compositing XFWM4, menghentikan container/service non-esensial, memblokir radio Bluetooth, dan membersihkan pagecache bersih).
  - **Never-Auto-On Bluetooth:** Kontrol on-demand `bluetooth.service` + `rfkill` yang tidak pernah menyala otomatis saat boot.
  - **System Updates (APT):** Pemindaian cache APT tanpa timer background dan pembaruan paket sistem *on-demand* dengan streaming log real-time.
  - **Developer Toolchains:** Instalasi modular terpisah untuk `Rust (rustup)`, `Node.js 20 LTS`, `Python 3 Dev/venv/pipx`, `Flutter & CMake Desktop Deps`, dan `Google Antigravity CLI (agy)`.
  - **Kali-Sec Packs:** Paket security assessment modular dari repositori Ubuntu Jammy (`Network & Recon Core`, `Web & Endpoint Fuzzing`, `Packet & Credential Audit`) yang terisolasi penuh dari toolchain developer.
  - **Android (`.apk`) Subsystem:** Instalasi on-demand **Waydroid + Weston/Cage X11 Kiosk Bridge**, kontrol Start/Stop container (`0 MB` RAM saat berhenti), serta installer file `.apk` langsung dengan sinkronisasi Whisker Menu.
  - **Windows (`.exe`) Subsystem:** Instalasi on-demand **WineHQ Official Stable** (64-bit & 32-bit, DEB822 Jammy), launcher langsung `.exe` (`WINEDEBUG=-all`, `0 MB` idle RAM saat ditutup), konfigurasi `winecfg`, dan penghentian instan seluruh proses Wine (`wineserver -k` + otomatis saat **RAM Saver**).
- **Settings & OTA Desktop Appearance (`v0.4.1`):** Pengaturan interval refresh per halaman (`Dashboard`, `Device Health`, `Task Manager`, `Network Monitor`), pengalih instan **Desktop Appearance & Multitasking** (`Solid Slate` vs `Frosted Glass`, `Alt + Tab Compact/Live Preview`, `3-Finger Touchpad Swipe`, `Mutara Top Bar` vs `macOS Top + Dock`), sinkronisasi OTA tema notifikasi **Frosted Glass (`xfce4-notifyd` RGBA + `picom` `dual_kawase`)** tanpa perlu re-install ISO OS, dan penyimpanan atomik `O_NOFOLLOW` di `~/.config/mutara-control-center/settings.conf` serta `~/.config/mutara/desktop-ui.conf`.

---

## Verifikasi Pengembangan

Jalankan seluruh pemeriksaan kualitas dari root repositori:

```bash
cargo fmt --check
cargo check --workspace
cargo test --workspace
xvfb-run -a cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

### Pengukuran Pemakaian Memori (RSS / PSS)

```bash
./target/release/mutara-control-center &
APP_PID=$!

grep -E '^(VmRSS|RssAnon|RssFile|Threads):' "/proc/$APP_PID/status"
grep -E '^(Pss|Private_Dirty):' "/proc/$APP_PID/smaps_rollup"
```

---

## Identitas Proyek & Dokumentasi Lanjutan

| Field | Value |
|---|---|
| **Nama Suite** | Mutara System (`Mutara Control Center` + `Mutara System Tuner` + `Mutara SysAdmin Helper`) |
| **Nama Binary** | `mutara-control-center`, `mutara-tuner`, `mutara-tuner-helper`, `mutara-sysadmin-helper` |
| **Application ID** | `org.mutara.ControlCenter` |
| **Target OS** | **MutaraOS 0.3.0+ LTS (Slate)** |
| **Developer** | Mukti (`https://github.com/muktiaji13`) |
| **Lisensi** | GNU General Public License v3.0 or later (`GPL-3.0-or-later`) |

Dokumentasi teknis tambahan di dalam repositori:
- Panduan Instalasi & Distribusi Paket: [docs/INSTALL.md](docs/INSTALL.md)
- Arsitektur & Profil Mutara System Tuner: [docs/SYSTEM_TUNER.md](docs/SYSTEM_TUNER.md)
- Panduan Developer & Keamanan Helper System Tuner: [docs/SYSTEM_TUNER_DEV.md](docs/SYSTEM_TUNER_DEV.md)

## License

Copyright (C) 2026 Mukti.

This program is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License** as published by the Free Software Foundation, either **version 3** of the License, or (at your option) **any later version** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full license text.
