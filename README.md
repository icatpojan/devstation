# DevStation

**DevStation** adalah aplikasi desktop berbasis **Rust**, **Tauri 2**, dan **React/TypeScript** yang menjadi pusat kendali lingkungan pengembangan lokal (*local development environment manager*) di komputer Anda.

---

## Fitur Utama

- **Sites & Domain Lokal (`.test`)**
  - *Park* folder induk (setiap sub-folder otomatis menjadi `<nama>.test`) atau *Link* folder proyek tertentu.
  - Deteksi otomatis framework (Laravel, WordPress, Symfony, CodeIgniter, Next.js, Nuxt, SvelteKit, Vite, PHP, Static).
  - Konfigurasi versi PHP dan Node.js berbeda per proyek, reverse proxy (mis. Vite/Next dev server), custom web root, serta editor `.env` bawaan.
  - Sinkronisasi otomatis file `hosts` Windows.
- **HTTPS Lokal (Trusted Local CA)**
  - Membuat Root CA lokal dan sertifikat TLS per domain (`*.test`) secara otomatis dengan `rcgen`.
  - Pemasangan CA ke *Windows CurrentUser Root Store* dalam satu klik.
- **Web Server & Manajer Versi Runtime**
  - Mengunduh dan menjalankan **Nginx** beserta pool FastCGI (`php-cgi`) untuk setiap versi PHP yang terpasang.
  - Menginstal, menghapus, dan mengganti versi default **PHP** (Windows NTS) dan **Node.js**.
  - Mengatur ekstensi PHP (`curl`, `mbstring`, `pdo_mysql`, `xdebug`, dll.) serta editor `php.ini` (mode Quick & Raw).
- **Layanan Database & Pendukung**
  - Instalasi, inisialisasi data, konfigurasi, *start/stop/restart*, pengaturan port, dan *autostart* untuk:
    - **MySQL** (`8.4`, `8.0`)
    - **MariaDB** (`11.4`, `10.11`)
    - **PostgreSQL** (`17.2`, `16.6`)
    - **MongoDB** (`8.0`, `7.0`)
    - **Redis** (`7.4`, `5.0`)
    - **Meilisearch** (`1.12`, `1.11`)
- **Built-in SMTP Mail Catcher**
  - Server SMTP lokal di `127.0.0.1:2525` yang menangkap seluruh email development tanpa mengirimnya ke luar.
  - Dilengkapi preview HTML, plain text, header, raw `.eml`, tombol **Start/Stop** langsung, serta tombol **Send Test Email**.
- **Live Log Viewer**
  - Memantau log Nginx, PHP errors/FastCGI, database/services, dan log aplikasi (`storage/logs/*.log`) secara *real-time* dengan filter teks.
- **CLI Shims (`hf`)**
  - Menyediakan shim otomatis untuk `php`, `composer`, `node`, `npm`, `npx`, `corepack`, `mysql`, `mysqldump`, `mariadb`, `psql`, `pg_dump`, `redis-cli`, dll. yang menyesuaikan versi berdasarkan direktori proyek (`.php-version`, `.node-version`, `.nvmrc`, atau pengaturan site).

---

## Persyaratan Sistem

- **OS**: Windows 10 / 11 (x64)
- **Untuk membangun dari source**:
  - [Rust & Cargo](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)
  - Visual Studio C++ Build Tools (Desktop development with C++)
  - [Node.js](https://nodejs.org/) (v18+) & npm

---

## Instalasi & Menjalankan

### 1. Clone & Instal Dependensi Frontend
```powershell
git clone <url-repo-anda> devstation
cd devstation
npm install
```

### 2. Jalankan dalam Mode Development
```powershell
npm run tauri dev
```
Perintah ini akan menjalankan dev server Vite dan membuka jendela aplikasi desktop **DevStation**.

### 3. Build Versi Standalone (`.exe`)
```powershell
npm run build
cargo build --release -p hf-cli -p devstation
```
Binary hasil build berada di:
- `target\release\devstation.exe` (aplikasi desktop DevStation)
- `target\release\hf.exe` (CLI shim, otomatis disalin ke `%USERPROFILE%\.devstation\bin\`)

---

## Panduan Pemakaian

### Setup Awal di Dashboard
1. Buka tab **Overview** dan ikuti **Environment Checklist**:
   - **Install Nginx** dan minimal satu versi **PHP** di tab **PHP, Node & Web**.
   - Klik **Install Composer** untuk memasang `composer.phar`.
   - Klik **Add to PATH** agar perintah `php`, `composer`, `node`, `npm`, `mysql`, `psql`, dll. dikenali di terminal.
   - Klik **Trust Local CA** agar domain HTTPS (`.test`) langsung dipercaya oleh browser.
2. Buka tab **Sites**:
   - Klik **Park Folder** untuk mendaftarkan folder induk proyek Anda (mis. `C:\Users\nama\Sites`), atau **Link Folder** untuk proyek tunggal.
   - Klik tombol **Start** pada **Web Server** di pojok kiri bawah sidebar.
   - Klik nama domain (mis. `myapp.test`) untuk membukanya langsung di browser.

### Mengelola Layanan Database
1. Buka tab **Services**.
2. Pilih versi layanan (MySQL, MariaDB, PostgreSQL, MongoDB, Redis, atau Meilisearch) lalu klik **Install**.
3. Setelah terpasang, Anda dapat mengatur **Port**, **Autostart**, mengedit file konfigurasi (`my.ini`, `postgresql.conf`, `redis.conf`, dll.), melihat log, serta menyalin *connection string*.

### Menguji SMTP Mail Catcher
- Pastikan **SMTP Catcher** berstatus aktif di tab **Mail Catcher** (atau klik tombol **Start** di halaman tersebut).
- Arahkan konfigurasi aplikasi Anda ke:
  ```env
  MAIL_MAILER=smtp
  MAIL_HOST=127.0.0.1
  MAIL_PORT=2525
  ```
- Anda dapat langsung menguji pengiriman melalui:
  - Tombol **Send Test Email** di tab **Mail Catcher**, atau
  - Script PowerShell: `powershell -ExecutionPolicy Bypass -File .\test\test-smtp.ps1`
  - Script PHP: `php .\test\test-smtp.php`

### Menggunakan CLI (`hf`)
```powershell
hf sites                 # Daftar semua site terdaftar
hf park                  # Park folder saat ini
hf link myapp            # Link folder saat ini sebagai myapp.test
hf isolate php 8.4       # Kunci site saat ini ke PHP 8.4
hf use php 8.4           # Tulis file .php-version di folder saat ini
hf secure myapp          # Aktifkan HTTPS untuk myapp
hf which php             # Cek binary PHP yang aktif di direktori ini
```

---

## Struktur Proyek & Lokasi Data

- `crates/hf-core` — Library inti Rust (manajer runtime, supervisor proses, Nginx + PHP-CGI, sertifikat TLS, hosts, SMTP mail catcher, log tailer, shims).
- `crates/hf-cli` — Binary CLI `hf`.
- `src-tauri` — Backend Tauri 2 & ikon system tray.
- `src/` — Dashboard frontend React + TypeScript.
- `test/` — Script pengujian SMTP (`test-smtp.ps1`, `test-smtp.php`).
- **Direktori Data Lokal**: `%USERPROFILE%\.devstation` (dapat diubah via environment variable `DEVSTATION_HOME`).

---

## Lisensi

Proyek ini dilisensikan di bawah **MIT License** — lihat file [LICENSE](LICENSE) untuk detail lengkap.
