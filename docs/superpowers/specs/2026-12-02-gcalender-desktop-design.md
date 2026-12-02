# Design Doc: GCalender — Standalone Windows Google Calendar App

**Tanggal:** 2026-12-02  
**Ukuran Proyek:** Full Project (Aplikasi Desktop Windows Mandiri)  
**Status:** Disetujui & Terverifikasi (`/grill-me` selesai)

---

## 1. General (Inti Produk & Arah Utama)

### Intent & Masalah yang Diselesaikan
Google Calendar versi web sering tenggelam di antara puluhan tab browser, memaksa browser tetap terbuka (boros RAM) hanya untuk memantau jadwal, serta membuat notifikasi pengingat mudah terlewat. **GCalender** adalah aplikasi desktop **Windows 11 mandiri** yang sangat irit RAM di background (`< 50 MB` total sistem), selalu siap di taskbar & system tray, menampilkan hitungan mundur event terdekat langsung di taskbar Windows 11, dan menghadirkan pengalaman kalender lengkap yang tetap akrab seperti Google Calendar asli.

### Target Pengguna & Pola Pemakaian
- **Pengguna utama:** Personal / solo productivity.
- **Konfigurasi akun:** 1 akun Google utama (mendukung banyak sub-kalender di dalamnya: Kerja, Pribadi, Libur, dll.).
- **Alur harian:** Memantau agenda terdekat sekilas di taskbar, menerima pengingat Windows native dengan 1-klik Join Google Meet/Zoom, mencatat atau mengedit jadwal lengkap (termasuk event berulang kompleks) secara online maupun offline, serta mengelola Google Tasks berdampingan dengan kalender.

### Goals
1. **Super Irit RAM di Background (`< 50 MB` total sistem):** Saat idle di tray/taskbar, **tidak ada proses WebView2 yang dibiarkan aktif** — mini-toolbar taskbar dirender native oleh Rust (Win32/Direct2D), dan jendela WebView2 (`main`, `popover`, `quickadd`) dibuat *on-demand* lalu dihancurkan saat ditutup (~150–300 ms saat dibuka, ditukar dengan RAM super rendah).
2. **Akrab Tapi Lebih Baik:** Mempertahankan bahasa desain **Google Calendar asli (Material 3 / GM3)** sehingga tanpa kurva belajar, namun dengan fitur desktop native yang lengkap.
3. **Editor & Sync Setara Web — Andal Online & Offline:** Mendukung editor event penuh (peserta, link Google Meet, pengingat kustom, custom RFC 5545 `RRULE` builder, serta pemecahan seri *"Acara ini & selanjutnya"* baik online maupun offline) dengan cache SQLite lokal dan pemulihan konflik yang aman.
4. **Langsung Bisa Dicoba Tanpa Kehilangan Data:** Mode Demo/Lokal instan sebelum login Google; saat login Google, data contoh demo dibersihkan sementara event/tugas buatan user sendiri ditawarkan untuk dimigrasi ke kalender utama Google.
5. **Bilingual Indonesia & Inggris:** Pengaturan bahasa antarmuka menyeluruh (ID default / EN) untuk seluruh jendela UI, menu tray, taskbar widget, dan tombol notifikasi Windows.

### Non-Goals (v1)
- Dukungan login multi-akun Google secara bersamaan (disiapkan untuk iterasi berikutnya).
- Fitur administrasi ruang rapat / booking resource korporat tingkat lanjut.
- Packaging dan pengujian macOS/Linux untuk rilis v1 (fokus penuh pada Windows 11).
- Membungkus mentah halaman web `calendar.google.com`.

### Anti-Goals (Hal yang Dianggap Gagal Meski Teknisnya Jalan)
- Proses background memakan RAM besar seperti browser/Electron (`> 50 MB` saat idle di tray/taskbar).
- Kehilangan perubahan lokal secara diam-diam saat sinkronisasi offline mengalami konflik, token kedaluwarsa, atau saat transisi dari Mode Demo/Lokal ke akun Google.
- Integrasi taskbar Windows 11 yang crash ketika Windows Update mengubah shell taskbar (wajib fallback otomatis ke floating pill native Win32).
- Animasi berlebihan yang menghambat shortcut keyboard berfrekuensi tinggi (`Ctrl+K`, Quick-Add, navigasi tanggal).

---

## 2. More Specific (Fitur, Alur, Edge-Cases & Arsitektur)

### A. Core Features (MVP)
1. **Tampilan Kalender Lengkap:**
   - **Month, Week, Day, dan Agenda** view dengan navigasi cepat (tombol toolbar & shortcut `D`, `W`, `M`, `A`, `T` untuk Hari Ini).
   - Baris khusus *All-Day / Multi-Day* yang rapi di atas grid 24 jam, serta perhitungan kolom otomatis untuk event bertumpuk/bentrok.
2. **Natural Language Quick-Add & Global Shortcut:**
   - Dapat dipicu dari aplikasi mana pun di Windows (default `Ctrl+Alt+N`, dapat diubah di Settings) maupun dari dalam app (`C`).
   - Memahami input bahasa Indonesia & Inggris (contoh: `"Meeting desain besok 14:00"`, `"Standup tiap Senin 09:00 30m"`), menampilkan pratinjau hasil parsing sebelum disimpan.
3. **Editor Event Penuh Setara Web, Sub-Kalender, Drag-Drop & RSVP:**
   - Daftar sub-kalender Google di sidebar kiri dengan toggle tampil/sembunyi dan warna resmi masing-masing.
   - **Editor Event Penuh:** judul, tanggal/jam & zona waktu, all-day, lokasi, deskripsi, warna event, sub-kalender, **tambah/hapus peserta + pengiriman undangan (`sendUpdates`)**, **buat tautan Google Meet (`conferenceDataVersion=1`)**, **multi-pengingat per-event persis Google Calendar (`reminders.useDefault` & hingga 5 `reminders.overrides` dengan pilihan Notifikasi/Email + satuan menit/jam/hari/minggu)**, **pengaturan default pengingat per sub-kalender** (mis. sub-kalender *"Kuliah"* vs *"Event"* punya jadwal & jumlah pengingat berbeda), dan **Custom RFC 5545 `RRULE` Builder** (preset Harian/Mingguan/Bulanan/Tahunan + aturan kustom seperti *"tiap Selasa ke-2 hingga tanggal/jumlah tertentu"*).
   - **Perilaku Offline & Hak Akses Editor:** Saat offline, opsi **Buat Google Meet** dan **Kirim undangan peserta** tetap dapat dicentang dengan label jelas *"Tertunda hingga online"* lalu dieksekusi otomatis saat koneksi pulih. Untuk event di mana user bukan organizer (dan `guestsCanModify=false`), field jadwal/RRULE otomatis dikunci dan hanya mengizinkan ubah RSVP, warna, serta pengingat pribadi.
   - **Manajemen Seri Berulang (Online & Offline):** Edit/hapus/reschedule event berulang memunculkan pilihan *Hanya acara ini* / *Acara ini & selanjutnya* / *Semua acara* — termasuk dukungan **offline** untuk pemecahan seri (*"Acara ini & selanjutnya"*) melalui transaksi berantai di `sync_queue`.
   - Drag-and-drop 1:1 untuk memindahkan jam/hari dan resize durasi dengan snap 15/30 menit.
   - Respon undangan (RSVP: **Ya / Mungkin / Tidak**) langsung dari panel detail.
4. **Windows 11 Taskbar Mini-Toolbar (Native Win32/Direct2D) + Tray Popover:**
   - **Mini-Toolbar di Taskbar Windows 11 (Zero WebView2 Idle):** Dirender langsung oleh Rust memakai **Win32 + Direct2D / DirectWrite** (mengikuti DPI scaling & Light/Dark mode Windows) dan ditanam ke taskbar Windows 11 via crate `deskband11lib` (`TaskbarContentHost` native HWND).
   - **Aturan Prioritas Tampilan Taskbar:** `Sedang Berlangsung -> Berikutnya Hari Ini -> Pertama Besok` (jika sedang meeting tampilkan status live mis. `Live: Standup · sisa 18 mnt`, namun otomatis diambil alih oleh event berikutnya jika mulai `< 15 mnt` lagi; event All-Day tidak menimpa event berjam; jika hari ini habis tampilkan event pertama besok mis. `Besok 09:00 · Review`, dan fallback `Kosong hari ini` bila besok juga kosong).
   - **Fallback Otomatis (Native Win32):** Jika Windows Shell menolak host taskbar (mis. setelah Windows Update mayor), otomatis beralih ke **Floating Mini-Pill native Win32/Direct2D** di dekat tepi taskbar + Jump List/Tooltip taskbar tanpa crash, dengan indikator status jelas di Settings.
   - **Tray Popover (On-Demand WebView2):** Klik mini-toolbar taskbar atau ikon system tray langsung membuat/menampilkan panel ringkas Svelte 5 (~360×480 px) tepat di atas taskbar berisi: kartu hero event terdekat + countdown, daftar **3–5 event terdekat** (hari ini/besok), tombol 1-klik **Join Meet/Zoom**, dan input **Quick-Add**. Jendela dihancurkan saat kehilangan fokus/ditutup agar RAM kembali `< 50 MB`.
5. **Notifikasi Desktop Native Windows (100% Sama dengan Sistem Pengingat Google Calendar) + 1-Klik Join Meeting & Pengingat Tasks:**
   - Penjadwal notifikasi berjalan 100% di backend Rust menggunakan WinRT Toast XML native.
   - **Sistem Pengingat Identik Google Calendar (Per Sub-Kalender & Per Event):**
     - **Default per Sub-Kalender (`calendarList.defaultReminders`):** Setiap sub-kalender (mis. *"Kuliah"*, *"Event"*, *"Pribadi"*, *"Hari Libur"*) menyimpan dan menyinkronkan **daftar pengingat default-nya sendiri** (0 hingga **5 pengingat** per sub-kalender, bisa diedit 2-arah via `calendarList.patch` di Settings sub-kalender, lengkap dengan pilihan metode **Notifikasi (`popup`) / Email (`email`)** serta satuan **menit / jam / hari / minggu** hingga batas resmi Google `40.320` menit / 4 minggu, plus opsi pengingat bawaan All-Day per sub-kalender).
     - **Override per Event (`reminders.useDefault` & `reminders.overrides[]`):** Jika `useDefault = true`, event mewarisi **seluruh** daftar pengingat dari sub-kalendernya (mis. masuk sub-kalender *"Kuliah"* otomatis berbunyi sesuai jumlah & waktu default *"Kuliah"*; masuk *"Event"* mengikuti default *"Event"*). Jika `useDefault = false`, hanya daftar `overrides[]` milik event tersebut (0–5 pengingat) yang dijalankan—dan jika kosong, event benar-benar hening (tanpa fallback paksa yang mengganggu kalender seperti Hari Libur).
     - **Eksekusi Multi-Pengingat & Deduplikasi:** Hanya metode `popup` yang memunculkan Windows Toast (metode `email` tetap disimpan & disinkronkan ke server Google). Setiap offset pengingat dilacak unik per `(event_id, instance_start, reminder_minutes)` di tabel `fired_reminders` SQLite sehingga 1 event dapat berbunyi berkali-kali sesuai jadwalnya (mis. 1 hari sebelum -> 1 jam sebelum -> 10 menit sebelum) tanpa dobel walau app restart atau PC bangun dari sleep.
     - Event dengan status RSVP `Tidak` (`declined`) otomatis dibisukan.
   - **Interaksi Klik & Tombol Aksi Toast:** Klik isi notifikasi langsung membuka **Tray Popover ringan** (terfokus pada event terkait, tanpa membangunkan jendela utama demi kecepatan & hemat RAM). Tombol aksi: **"Gabung Meeting"** (muncul otomatis jika terdeteksi link Google Meet / Zoom / Teams dari `conferenceData`, `hangoutLink`, `location`, atau `description`) + **"Tunda 5 mnt"** (durasi snooze bisa diatur di Settings).
   - **Pengingat Google Tasks:** Opsi notifikasi harian untuk tugas yang jatuh tempo hari ini (default pukul `08:00`, dapat diubah atau dimatikan di Settings).
6. **Sinkronisasi 2-Arah Google Calendar (OAuth 2.0 PKCE) + Auto-Start + Mode Demo & Migrasi:**
   - Google OAuth 2.0 PKCE Desktop (loopback `127.0.0.1:<ephemeral_port>`), menyimpan token secara aman di **Windows Credential Manager** (`keyring`).
   - **Wizard Setup 3 Menit di Dalam App:** Memandu user memasukkan Google Cloud Desktop OAuth Client ID/Secret gratis pribadinya sekali saja.
   - **Mode Demo / Lokal & Transisi Aman ke Google:** Setiap item di SQLite melacak asal data (`provenance`: `demo` | `local` | `google`). Saat user pertama kali menghubungkan akun Google, seluruh data contoh `demo` dihapus bersih, lalu muncul dialog konfirmasi yang menawarkan **migrasi/upload** semua event & tugas `local` buatan user ke kalender utama Google (dengan remapping ID lokal -> Google ID secara atomik).
   - **Auto-Start & Minimize to Tray:** Otomatis berjalan di background saat login Windows (`tauri-plugin-autostart`, opsional di Settings). Menutup jendela utama (`X`) menghancurkan WebView2 `main` sambil menjaga engine Rust + tray + taskbar toolbar tetap aktif `< 50 MB`; keluar penuh lewat menu tray.

### B. Expansion Features (Dipilih User — Terintegrasi Rapi)
1. **Mode Offline, Sinkronisasi `syncToken` & Pemulihan Konflik:**
   - **Arsitektur Sync (`syncToken` + Ekspansi RRULE Lokal di Rust):** Karena v1 mendukung editor `RRULE` penuh dan pemecahan seri offline, backend Rust menyinkronkan **event master mentah (`rrule`, `exdate`, `rdate`) + exception overrides** menggunakan `syncToken` resmi Google Calendar API v3 **hanya untuk sub-kalender yang dicentang aktif** (dengan *lazy-sync* otomatis saat sub-kalender lain dicentang), lalu mengekspansi instance per rentang tampilan/notifikasi secara lokal di Rust (`rrule` + `chrono-tz`).
   - **Jadwal Polling:** Polling background otomatis setiap **3 menit**, ditambah *push* instan saat ada perubahan lokal dan *pull* instan saat jendela dibuka atau Windows bangun dari sleep/hibernate.
   - **Antrean Offline Transaksional (`sync_queue`):** Mendukung operasi tunggal maupun rantai dependensi multi-langkah (`txn_group_id`, `step_index`) untuk pemecahan seri *"Acara ini & selanjutnya"* offline (1. patch `UNTIL` master lama -> 2. insert master baru -> 3. re-parent exception masa depan).
   - **Pemulihan Konflik LWW (`sync_conflicts`):** Saat konflik terjadi (perubahan remote lebih baru berdasarkan `updated`/`etag`), strategi *Last-Write-Wins* diterapkan agar sync tidak macet, namun **snapshot perubahan lokal yang tertimpa selalu disimpan ke tabel `sync_conflicts` (retensi 30 hari)** dengan badge di header/Settings + tombol 1-klik **"Pulihkan versi lokal"** (plus toast jika app sedang terbuka).
2. **Sidebar Google Tasks (To-Do):**
   - Panel kanan yang dapat dibuka/tutup tersinkronisasi dengan Google Tasks API (`tasks/v1`): daftar tugas, buat/edit/centang, atur tanggal jatuh tempo, dan tampilkan tugas bertanggal di strip *All-Day*.
3. **Command Palette (`Ctrl+K`) & Pencarian Lokal Instan:**
   - Pencarian instan FTS5 di SQLite lokal untuk event & tugas, lompat ke tanggal (`"15 Des"`, `"minggu depan"`), ganti view, ubah tema/densitas/animasi/bahasa, atau pemicu sync manual.
4. **Mini-Kalender Bulan + Daftar `Up Next` di Sidebar Kiri** & **Density Toggle (`Compact` vs `Comfortable`)**.
5. **Bilingual UI (Indonesia & Inggris):**
   - Kamus i18n bersama (JSON/bundle yang dibaca Rust & Svelte 5) sehingga pergantian bahasa di Settings langsung memperbarui seluruh jendela Svelte, menu system tray, teks taskbar toolbar Win32, dan label tombol Windows Toast.

### C. Key Flows & Edge Cases
- **Lifecycle Memori `< 50 MB`:** Saat jendela `main`, `popover`, atau `quickadd` ditutup, jendela WebView2 tersebut dihancurkan (*destroyed*, bukan sekadar `hide()`) agar `msedgewebview2.exe` tidak menahan RAM di background. Saat dibuka kembali, jendela baru dibuat *on-demand* (~150–300 ms) dan langsung membaca state instan dari cache SQLite Rust.
- **OS Sleep / Wake-Up:** Scheduler Rust memantau lompatan waktu (*wall-clock jump* / event resume Windows) untuk langsung menyegarkan countdown taskbar Win32 dan memicu pengingat yang sempat terlewat.
- **Explorer.exe Restart:** Host HWND `Deskband11Lib` otomatis melepas dan memasang ulang mini-toolbar Win32 saat `explorer.exe` restart; bila gagal, otomatis mengaktifkan fallback floating pill Win32.
- **Token Expired / Revoked (`invalid_grant`):** Silent refresh otomatis; jika dicabut user, aplikasi tetap berjalan normal pada cache lokal & antrean offline sambil menampilkan banner "Hubungkan ulang akun Google".
- **Prasyarat Environment Lokal & Packaging:** Mesin lokal sudah memiliki **Node.js v24 + npm**, **Visual Studio C++ Build Tools**, **WebView2 Runtime**, dan **`winget`**. Hanya **Rust (`rustup`/`cargo`)** yang belum terpasang dan akan diinstall otomatis via `winget` di Langkah 0. Hasil akhir dipaketkan sebagai **installer Windows NSIS (`.exe`)** untuk pemakaian pribadi di PC ini.

### D. Evaluasi Pendekatan Teknis & Pilihan Arsitektur

| Pendekatan | Kelebihan | Trade-off | Keputusan |
|---|---|---|---|
| **Tauri v2 (Rust backend + Win32/Direct2D native taskbar widget) + Svelte 5 Runes (on-demand WebView2) + SQLite** | Background idle strictly **`< 50 MB` total sistem** (0 WebView2 saat idle), UI utama & editor penuh sangat cepat dibangun dengan Svelte 5 Runes, akses native Win32/Direct2D/Credential Manager/Toast, ekspansi RRULE cepat di Rust. | Perlu install Rust + VS C++ Build Tools sekali; ~150–300 ms jeda saat membuka Popover/Quick-Add dari posisi idle; perlu modul renderer Win32/Direct2D khusus untuk mini-toolbar taskbar. | **Dipilih** |
| **Tauri v2 + Multi-WebView2 Preloaded (`Deskband11Lib` webview)** | Popover/Quick-Add 0 ms, taskbar widget pakai HTML/CSS. | WebView2 aktif permanen di taskbar memakan ~80–150 MB+ RAM total sistem (melampaui target `< 50 MB`). | Tidak dipilih |
| **Pure Rust + Rune (`anomalyco/rune`)** | 100% native GPU (`wgpu`) tanpa WebView2 sama sekali. | Masih pre-release (`dev` branch), seluruh editor kalender kompleks (`RRULE`, drag-drop, command palette) & Win32 tray/taskbar harus ditulis dari nol. | Tidak dipilih |
| **Electron + React/TypeScript** | Jalan langsung di Node v24 tanpa Rust. | RAM ~100–150 MB+ tidak memenuhi target utility taskbar super irit. | Tidak dipilih |

**Arsitektur Modul Inti:**
- **Rust Core (`src-tauri/`):**
  - `db/`: SQLite (`rusqlite`) menyimpan `calendars`, `events` (master + exception + `provenance`), `tasks` (`provenance`), `sync_state` (`syncToken`), `sync_queue` (mendukung `txn_group_id` + `step_index`), `sync_conflicts`, `settings`, dan indeks FTS5.
  - `recurrence/`: Engine ekspansi RFC 5545 `RRULE` + `EXDATE`/`RDATE` + zona waktu (`rrule` + `chrono-tz`) serta logika pemecahan seri (*split series*) untuk mode online & offline.
  - `google/`: OAuth 2.0 PKCE loopback, Windows Credential Manager (`keyring`), Google Calendar API v3 (`syncToken`, `conferenceDataVersion=1`, `sendUpdates`), Google Tasks API v1, migrator data lokal -> Google, dan offline queue flusher.
  - `desktop/`: System Tray manager, **Native Win32/Direct2D Taskbar Mini-Toolbar** (via HWND `Deskband11Lib` + fallback Floating Pill Win32), on-demand WebView2 window lifecycle manager (`main`, `popover`, `quickadd`), Global Shortcut listener, Windows Toast scheduler (Event + Daily Task), Auto-Start.
  - `i18n/`: Kamus bersama `id` / `en` untuk string native Rust (tray, taskbar widget, toast) dan diteruskan ke frontend.
- **Svelte 5 Runes UI (`src/`):**
  - Entrypoints on-demand ringan: `main`, `popover`, `quickadd` dengan state `$state`/`$derived`/`$effect` yang dihidrasi instan dari Rust IPC.

---

## 3. Themes & Design (Selaras Impeccable — Operate Mode & Google Calendar GM3)

### Visual Direction & Mode
- **Surface Mode:** *Operate* — keterbacaan instan, kepadatan informasi seimbang, konsistensi desktop Windows, dan presisi detail.
- **Identitas Visual:** **Menyamai Google Calendar asli (Material 3 / GM3)** — tata letak akrab, tombol pill membulat lembut, permukaan berlapis bersih, dan warna kalender autentik Google Calendar (termasuk keselarasan warna & tipografi pada mini-toolbar Win32/Direct2D di taskbar).
- **Tema Light / Dark:** Default mengikuti pengaturan Light/Dark mode Windows secara otomatis (termasuk taskbar widget Direct2D), dengan opsi manual (`Sistem`, `Terang`, `Gelap`).

### Palet Warna & Tipografi
- **Light Mode (GM3):**
  - Canvas grid: `#FFFFFF` | Surface sidebar & top bar: `#F8FAFD` | Elevated popover/card: `#FFFFFF` dengan border `#DADCE0` & shadow halus.
  - Primary Accent: `#1A73E8` (hover `#1765CC`, container `#D3E3FD`) | Garis `Now`: `#EA4335`.
  - Teks utama: `#1F1F1F` | Teks sekunder: `#444746`.
- **Dark Mode (GM3):**
  - Canvas grid: `#131314` | Surface sidebar & top bar: `#1E1F20` | Elevated popover/card: `#282A2C` dengan border `#3C4043`.
  - Primary Accent: `#8AB4F8` (container `#004A77`) | Garis `Now`: `#F28B82`.
  - Teks utama: `#E3E3E3` | Teks sekunder: `#C4C7C5`.
- **11 Warna Resmi Google Calendar:** Pemetaan presisi untuk *Tomato, Flamingo, Tangerine, Banana, Sage, Basil, Peacock, Blueberry, Lavender, Grape, Graphite* lengkap dengan pasangan Light & Dark berkontras minimal WCAG AA.
- **Tipografi:** Sans-serif bersih berproporsi Google Sans (`Plus Jakarta Sans` / `Inter` dengan fallback `Segoe UI Variable`; taskbar DirectWrite memakai `Segoe UI Variable`), wajib menggunakan `tabular-nums` pada label jam grid, countdown taskbar, dan tanggal mini-kalender.

### Tata Letak & Elemen Khas
1. **Top Bar (GM3):** Tombol toggle sidebar, tombol pill `Hari Ini`/`Today`, navigasi `< >`, judul periode aktif, pencarian (`Ctrl+K`), indikator status sync + badge konflik bila ada, pemilih view (`Hari/Minggu/Bulan/Agenda`), **Density Toggle (`Compact` / `Comfortable`)**, dan ikon Settings.
2. **Sidebar Kiri (Collapsible):** Tombol utama `+ Buat` berbentuk pill, **Mini-Kalender Bulan**, kartu **`Up Next`** (agenda terdekat + countdown), serta daftar checkbox **Sub-Kalender** berkode warna.
3. **Grid Kalender Utama:** **Garis waktu `Now` real-time** dan **kartu event berkode warna** dengan status visual jelas (berlangsung, akan mulai <15 mnt, bentrok, undangan ditolak bergaris coret).
4. **Panel Detail Event Slide-Over & Modal Editor Penuh:** Klik event membuka slide-over detail di sisi kanan (judul, waktu, warna, tombol **Gabung Meeting**, peserta & RSVP instan); klik Edit membuka editor lengkap termasuk **Custom RRULE Builder**, manajemen peserta, Google Meet generator, dan pengingat per-event.
5. **Sidebar Kanan Google Tasks:** Rail ringkas ala Google Calendar untuk mengelola daftar tugas berdampingan dengan jadwal.

### Responsivitas & Aksesibilitas
- Mendukung Windows Snap layout (jendela sempit mulai `720px` dengan sidebar auto-collapse).
- Tray Popover ringkas (`~360×480px`) dan taskbar widget Direct2D mendukung DPI scaling Windows 100%–200%.
- Navigasi keyboard lengkap, `:focus-visible` tegas, serta semantik ARIA untuk grid kalender, dialog, dan popover.

---

## 4. Animation (Selaras Emil Kowalski Skills — Material Fluid + Toggle Animation)

### Motion Personality & Kontrol Pengguna
- **Default Personality:** **Material Fluid** — perpindahan panel, popover, dan transisi view terasa mulus dan responsif.
- **Toggle Animation di Settings:** Kontrol eksplisit **`Animasi: Penuh (Fluid) | Minimal | Mati`** (`Full | Minimal | Off`). Default awal membaca `prefers-reduced-motion` OS (jika aktif -> `Minimal`), dan bisa diganti kapan saja.
- **Batas Ketat Produktivitas:** Aksi keyboard berfrekuensi sangat tinggi (**Command Palette `Ctrl+K`**, **Global Quick-Add**, dan loncatan cepat antar-hari via panah keyboard) tetap **instan (`0ms`)** pada UI begitu jendela siap agar alur kerja harian tidak pernah terasa lambat.

### Kurva, Durasi & Guardrail Performa
- **Properti GPU-only:** Hanya `transform`, `opacity`, dan `clip-path` (dilarang menganimasikan `width`, `height`, `top`, `left`, `margin`, atau `transition: all`).
- **Tanpa `scale(0)`:** Semua elemen masuk dari `scale(0.95–0.97)` + `opacity: 0` dengan `transform-origin` mengarah ke pemicunya.
- **Kurva Terkalibrasi:**
  - `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`
  - `--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)`
  - `--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1)`
- **Durasi Ringkas:** `120–180ms` untuk popover/feedback/indikator tab; `200–240ms` untuk Panel Detail Slide-Over & view crossfade.
- **Interruptible:** Memakai CSS transitions (bukan keyframes yang restart dari nol) untuk toggle cepat, toast, dan checkbox Tasks. Hover gating via `@media (hover: hover) and (pointer: fine)`.

### Daftar Interaksi & Gerak
1. **[Core] Panel Detail Slide-Over & Tray Popover:** Panel Detail meluncur halus dari sisi kanan (`--ease-drawer`, 240ms) dan keluar ke arah sama; Tray Popover muncul dari tepi bawah-kanan (`translateY(8px) scale(0.96)` -> normal, 180ms `--ease-out`).
2. **[Core] Drag-Drop Reschedule 1:1:** Kartu event mengikuti pointer langsung via `transform: translate3d(...)` dengan bayangan angkat ringan dan snap tegas ke slot 15/30 menit.
3. **[Expansion] Perpindahan View, Indikator Pill & Undo Toast:** Crossfade/slide arah halus (`<= 180ms`) saat berpindah view/periode via klik, indikator pill aktif bergeser mulus, dan Undo Toast meluncur masuk/keluar simetris dari bawah layar.
4. **[Expansion] Micro-Feedback Google Tasks:** Animasi centang SVG ringkas (~160ms) saat menandai tugas selesai tanpa memblokir klik beruntun.

---

## 5. Open / Left to Builder (Detail Implementasi yang Diserahkan ke Tahap Build)
- Pemilihan versi persis crate Rust (`tauri`, `rusqlite`, `keyring`, `reqwest`, `rrule`, `chrono-tz`, `windows`, `tauri-plugin-notification`, `tauri-plugin-global-shortcut`, `tauri-plugin-autostart`, `deskband11lib` / HWND host binding) dan paket npm (`svelte`, `tailwindcss`, ikon Material Symbols / `lucide-svelte`).
- Skema detail migrasi SQLite dan definisi indeks FTS5.
- Cakupan persis pola frasa parser bahasa natural (ID + EN) untuk Quick-Add v1.
- Desain detail aset ikon aplikasi (`.ico` / ikon tray) dan konfigurasi bundler installer Windows (`NSIS` / `MSI`).
- Pemetaan shortcut keyboard sekunder di luar shortcut inti (`Ctrl+K`, `Ctrl+Alt+N`, `C`, `D/W/M/A/T`, `Esc`).
