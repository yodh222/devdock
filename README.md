# DevDock

**DevDock** adalah aplikasi desktop local web development environment modern yang terinspirasi dari **Laragon**, dibangun menggunakan **Rust + Tauri v2 + React + Tailwind CSS**.

Dirancang dengan UI/UX **modern, clean, minimalist, dan informative** serta alur kerja **1-click** untuk segala kebutuhan development harian di Windows.

## Fitur Utama

- **1-Click Service & Runtime Manager**:
  - Start / Stop / Restart All Services dari sidebar, dashboard, maupun Windows System Tray.
  - Download, install, update, uninstall, dan switch versi **Python (3.14/3.13/3.12/3.11 + pip & venv), Nginx, Apache, PHP (8.4/8.3/8.2), MariaDB, Redis, Node.js, Mailpit, dan Composer** langsung dari satu tempat.
  - **Check Upstream Updates** real-time (Python, PHP, Node.js, Mailpit, Composer) dengan tombol **1-Click Update / Update All**.
  - **1-Click Starter Stack** untuk setup pertama kali secara instan.
- **Auto-Shim Global PATH & Environment Variables Manager**:
  - Sistem **Dynamic CLI Shims** (`%LOCALAPPDATA%\DevDock\shims`) yang dipin di posisi `#1` Windows User `PATH` (`REG_EXPAND_SZ` + Win32 `WM_SETTINGCHANGE` broadcast).
  - Switch versi di DevDock (misal **Python 3.12 → 3.13**, **PHP 8.3 → 8.4**, atau **Node 20 → 22**) langsung mengubah versi di **semua terminal — bahkan terminal yang sudah terbuka di VS Code / PowerShell / CMD / Git Bash** tanpa perlu restart terminal!
  - Editor terpusat untuk melihat active shims, mengatur prioritas Windows User `PATH`, serta menambah/mengedit/menghapus **Windows User Environment Variables**.
- **Auto Virtual Hosts & Local SSL (Pure Rust)**:
  - Auto-detect folder di direktori project (`%USERPROFILE%\DevDock\www` atau folder custom) menjadi domain lokal `https://<project>.test`.
  - Auto-detect framework (**Laravel, Symfony, WordPress, Vite, Next.js, PHP, Static**) termasuk pengaturan `public/` document root otomatis.
  - Generate Root CA & sertifikat TLS lokal langsung di Rust (`rcgen`), plus **1-Click Trust Root CA** ke Windows User Root Store (tanpa butuh UAC/Admin).
  - Sinkronisasi otomatis ke Windows `hosts` file.
- **Quick Create App & Dev Tools**:
  - Scaffold **Laravel, WordPress, Vite + React TS, Next.js, Symfony, atau Blank PHP** dengan 1 klik.
  - **Isolated Dev Terminal** (Windows Terminal / PowerShell) dengan `PATH` terisolasi sesuai versi aktif PHP, Node, Composer, MariaDB.
  - 1-Click buka project di Browser, VS Code, Terminal, Explorer, atau **Mailpit Inbox** (`:8025`).
  - **Global Command Palette (`Ctrl+K`)** untuk akses cepat semua aksi.
- **Port Conflict Doctor & PHP Extensions**:
  - Pemindai port TCP Windows real-time — deteksi bentrok port (`80, 443, 3306, 6379, 8025, 9000`) dengan **1-Click Kill Process** atau ganti port.
  - Toggle ekstensi PHP (`ext/php_*.dll`) dan tuning cepat `php.ini` dengan auto-reload PHP-CGI.
  - **1-Click Sync Windows User PATH** agar `php`, `composer`, `node`, `npm`, `mysql` langsung tersedia secara global.
- **Live Log Viewer & System Tray**:
  - Pantau log Nginx, PHP-CGI, MariaDB, Redis, Mailpit, dan DevDock secara real-time.
  - Minimize ke Windows System Tray dan kontrol penuh langsung dari tray.

## Arsitektur Penyimpanan (AppData Terpusat)

- **Managed Runtimes, Config, Certs & Data**: `%LOCALAPPDATA%\DevDock\`
  - `bin/` — Binary portable per versi
  - `shims/` — Dynamic CLI shims untuk live version switching di semua terminal
  - `etc/` — Konfigurasi Nginx, Apache, MariaDB, Redis
  - `data/` — Volume persisten database (aman saat upgrade versi)
  - `certs/` — Local Root CA & sertifikat SSL per site
  - `logs/` — Log seluruh service
  - `config.json` — Konfigurasi DevDock
- **Projects Root (default)**: `%USERPROFILE%\DevDock\www` (dapat diubah di Settings)

## Menjalankan & Build

```powershell
# Install dependencies frontend
npm install

# Jalankan mode development (Vite + Tauri desktop window)
npm run tauri dev

# Build aplikasi desktop Windows (.exe / MSI / NSIS installer)
npm run tauri build
```
