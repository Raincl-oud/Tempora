# Tempora — Update Sinkronisasi, Manajemen Sub-Kalender, Animasi, Popover & Rebrand

> **Status:** Spec & Master Prompt Approved (hasil `/grill-me` + `/prompt-engineer`)  
> **Tanggal:** 2026-12-06  
> **Workspace:** `tempora_rebrand_sync_subcalendars`

---

## Role
Senior Full-Stack Desktop Engineer (Rust / Tauri v2 / SQLite / Svelte 5 / Windows Win32+Direct2D) yang mengerjakan pembaruan besar untuk **Tempora** (offline-first Windows 11 client untuk Google Calendar & Google Tasks) di workspace aktif.

## Context
- **Stack:** Tauri v2 + Rust (`src-tauri/src/`), SQLite + `sync_queue` (`db/repo.rs`), Google Calendar API v3 & Tasks API v1 (`google/sync_worker.rs`, `google/calendar_api.rs`), Win32/Direct2D taskbar widget (`desktop/next_event.rs`, `desktop/d2d_renderer.rs`, `desktop/windows.rs`, `desktop/tray.rs`), dan Svelte 5 (`src/windows/MainApp.svelte`, `src/windows/PopoverApp.svelte`, `src/components/LeftSidebar.svelte`, `src/components/TasksSidebar.svelte`, `src/lib/colors.ts`, `src/app.css`).
- **Aset Logo Baru:** Sudah tersedia di `docs/assets/icon.png` (perisai perunggu "T" + jam pasir + matahari/bulan). Aset di `src-tauri/icons/` masih memakai logo lama angka "31".
- **Design & Motion Guardrails:** Google Calendar Material 3 (`DESIGN.md`) + Emil Kowalski motion grammar (hanya animasikan properti ramah GPU, patuhi `data-motion="full" | "minimal" | "off"` dan `prefers-reduced-motion`).

---

## Instructions & Requirements

### 1. Sinkronisasi Prioritas Otomatis (Google Default → Tempora Menang Saat Diedit Lokal)
- **Tanpa tombol atau toggle sync baru** di UI.
- **Idle / Pull normal:** Google Calendar tetap menjadi *source of truth*; perubahan dari HP/web otomatis masuk ke Tempora.
- **Proteksi saat Pull:** Selama suatu entitas (`Event`, `Task`, atau `Calendar` metadata/warna/reminder/hapus) masih memiliki entri aktif di `sync_queue`, proses pull (`apply_pulled_event_*`, `apply_pulled_task_*`, `upsert_remote_calendars_preserving_prefs`, dan rekonsiliasi daftar kalender) **wajib melewati/mempertahankan state lokal** tanpa menimpa balik data Tempora dan tanpa menghapus antrean.
- **Konflik Push (`409` / `412` ETag mismatch):** Ganti perilaku LWW lama di `handle_push_conflict` dengan **force-push senyap** (abaikan `If-Match` lama / dorong payload lokal Tempora agar Google Calendar mengikuti Tempora) **tanpa** membuat entry `sync_conflicts` baru dan **tanpa** memunculkan badge konflik di TopBar.
- **Edge Case `404` / `410` saat Push:**
  - Untuk `Patch` / `Update` / `ReparentException` / `Rsvp` lokal pada event/task yang ternyata sudah dihapus di Google → **auto-recreate** item tersebut di Google memakai data lokal Tempora (beserta atomic ID remap ke ID Google baru) agar edit Tempora tetap menang penuh.
  - Untuk `Delete` lokal yang mendapat `404` / `410` → anggap sudah terhapus dan selesaikan op secara sukses.
- **Pasca Push Sukses:** Setelah antrean item tersebut kosong, item kembali mengikuti pull Google secara normal.

### 2. Manajemen Sub-Kalender (Tempora → Google Calendar, Offline-First 2-Way Sync)
- **Palet Warna Kalender Resmi:** Tambahkan **24 palet warna resmi Google Calendar** (`calendarList` `colorId` `"1"`–`"24"` beserta hex & token kontras Light/Dark WCAG AA) di `src/lib/colors.ts`.
- **Tombol `+` di Header "My Calendars":** Tambahkan tombol ikon `+` rata kanan sejajar judul **"My Calendars"** di `LeftSidebar.svelte` yang membuka modal GM3 untuk membuat sub-kalender baru (Nama wajib, Deskripsi opsional, pemilih 24 warna resmi Google).
- **Menu Aksi Baris & Klik Kanan (`CalendarContextMenu`):**
  - Ganti tombol lonceng permanen per baris di `LeftSidebar.svelte` menjadi tombol `⋮` saat hover (tetap mudah diakses keyboard/focus-visible) yang membuka menu yang sama persis dengan klik kanan baris kalender.
  - Isi menu:
    1. **Rename / Edit Info** (ubah nama & deskripsi via modal).
    2. **Ganti Warna** (pemilih 24 swatch warna resmi Google Calendar).
    3. **Atur Default Reminder** (membuka `CalendarReminderModal` yang sudah ada).
    4. **Hapus / Unsubscribe Kalender** (dengan dialog konfirmasi):
       - Kalender **Primary** tidak dapat dihapus (opsi disembunyikan/disabled dengan penjelasan).
       - Hak akses `owner` → aksi **Hapus kalender** (`DELETE /calendars/{id}`).
       - Hak akses `writer` / `reader` / `freeBusyReader` → aksi **Unsubscribe / Berhenti berlangganan** (`DELETE /users/me/calendarList/{id}`).
- **Offline-First & Atomic Calendar ID Remap:**
  - Buat sub-kalender lokal langsung menyimpan ID `local_cal_<uuid>` di SQLite, mengaktifkan `is_selected = true`, dan memasukkan op `Create` ke `sync_queue`.
  - Di `sync_worker.rs`: jalankan `POST /calendars` lalu `PATCH /users/me/calendarList/{id}` (warna + default reminders), lalu lakukan **atomic `remap_calendar_id(old_id, new_id)`** yang memperbarui tabel `calendars`, `events.calendar_id`, serta `sync_queue` (`entity_id` & JSON `calendarId`/`sourceCalendarId`), dan emit `entity-remapped` ke frontend.
  - Op event atau op patch/delete kalender yang masih menargetkan `local_cal_*` wajib di-*defer* sampai op `Create` kalender induk selesai diremap (atau jika kalender lokal dibuat lalu langsung dihapus sebelum sempat push, batalkan antrean secara bersih).
  - Rename/edit (`PATCH /calendars/{id}` untuk owner atau `summaryOverride` di `calendarList` untuk non-owner), ganti warna, ubah reminder, dan hapus/unsubscribe semua masuk `sync_queue` dengan prioritas Tempora-menang.

### 3. Animasi Sidebar Task (`TasksSidebar`)
- Ubah mount/unmount langsung `{#if appStore.settings.rightSidebarOpen}` di `MainApp.svelte` menjadi persistent wrapper `.gm3-right-sidebar-wrap` yang mencerminkan pola `.gm3-left-sidebar-wrap`:
  - Lebar `288px` ↔ `0`, inner `translateX(20px)` ↔ `0`, `opacity: 0` ↔ `1`, durasi `var(--dur-drawer)` (`240ms var(--ease-drawer)`), atribut `inert={!rightSidebarOpen}` saat tertutup.
  - Patuhi penuh `data-motion="full" | "minimal" | "off"` dan `@media (prefers-reduced-motion: reduce)`.
- Tambahkan animasi mikro internal di `TasksSidebar.svelte`:
  - Transisi halus rotasi ikon chevron pada accordion task selesai.
  - Transisi buka accordion daftar task selesai (`.gm3-collapse-panel`) dan hover/check feedback yang konsisten dengan GM3.

### 4. Multi-Spotlight di Popup Mini Toolbar + Badge `+N` Pill Taskbar
- **Definisi Overlap:** Setelah memilih event spotlight utama (prioritas: focused → mulai `<15 mnt` → sedang berlangsung → terdekat berikutnya), kumpulkan seluruh event *timed* (non-cancelled, non-declined, belum selesai) pada hari lokal yang sama yang waktunya **bersinggungan (overlap)** dalam klaster waktu yang sama (`startA < endB && startB < endA`).
- **Tampilan di `PopoverApp.svelte` (380×540px):**
  - Jika hanya 1 event → tampilkan kartu spotlight tunggal yang rapi seperti sekarang.
  - Jika ≥2 event bersinggungan → tampilkan **Multi-Spotlight** dalam 1 kartu/area spotlight berisi baris-baris ringkas yang ditumpuk (masing-masing punya aksen warna kalender, badge live/countdown, judul, rentang jam, klik buka di main app, tombol Join meeting / Snooze bila ada). Batasi tinggi maksimal (~2–3 item terlihat, selebihnya scroll internal) agar daftar agenda & Quick-Add footer tetap nyaman.
  - Event yang sudah tampil di Multi-Spotlight tidak diduplikasi di daftar `Terdekat` di bawahnya.
- **Taskbar Widget (`src-tauri/src/desktop/next_event.rs`):**
  - Deteksi event lain yang sedang overlap dengan event utama taskbar; jika ada `N ≥ 1` bentrokan, tampilkan suffix ringkas `+N` di `primary_text` (mis. `Standup (+1) · 10 mnt` / `LIVE Standup (+1) · sisa 15 mnt`) dan cantumkan daftar event yang bentrok di `tooltip`.

### 5. Rebrand Total ke "Tempora" + Logo Baru + Migrasi Data Senyap
- **Identitas & Konfigurasi (100% Tempora):**
  - Ubah `productName` → `"Tempora"`, `identifier` → `"com.tempora.desktop"`, deep-link `schemes` → `["tempora"]`, nama DB → `tempora.db`, `KEYRING_SERVICE` → `"com.tempora.desktop"`, `APP_AUMID` → `"com.tempora.desktop"`, Start Menu shortcut check → `Tempora.lnk`, tray ID/tooltip → `"tempora-tray"` / `"Tempora"`.
  - Perbarui `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `index.html`, `popover.html`, `quickadd.html`, `src/lib/locales/{en,id}.ts`, `src-tauri/src/i18n.rs`, `docs/index.html`, `docs/privacy.html`, `docs/terms.html`, `README.md`, `DESIGN.md`, `PRODUCT.md`, dan test suite.
- **Auto-Migrasi Senyap 1× dari Instalasi GCalender Lama:**
  - Saat startup di `src-tauri/src/lib.rs`: jika `tempora.db` belum ada namun `%APPDATA%\com.gcalender.desktop\gcalender.db` (beserta `-wal`/`-shm` jika ada) tersedia, salin otomatis ke folder `com.tempora.desktop\tempora.db` sebelum `Db::open`.
  - Di `src-tauri/src/google/auth.rs`: jika secret (`google_oauth_client`, `google_oauth_tokens`) belum ada di keyring `"com.tempora.desktop"`, cek keyring legacy `"com.gcalender.desktop"`, salin otomatis ke `"com.tempora.desktop"`, lalu lanjutkan autentikasi secara mulus.
  - Pertahankan parsing fallback `gcalender://` di samping `tempora://` pada deep-link handler agar toast/shortcut lama tidak gagal saat masa transisi.
- **Penggantian Logo (Khusus Aset Logo Lama → Logo Baru):**
  - Gunakan `docs/assets/icon.png` sebagai master logo Tempora untuk men-generate ulang seluruh aset di `src-tauri/icons/`: `32x32.png`, `128x128.png`, dan multi-resolution `icon.ico` (16, 24, 32, 48, 64, 128, 256 px) yang dipakai ikon taskbar window, system tray, executable, WinRT toast, dan NSIS installer/uninstaller.

### 6. Opsi "Lihat Semua Agenda" di Popup Mini Toolbar (`PopoverApp.svelte`)
- Tambahkan toggle pill tersegmen **`Terdekat | Semua`** di header bagian daftar jadwal pada `PopoverApp.svelte`.
- **Mode `Terdekat` (default):** Multi-Spotlight + daftar jadwal terdekat (window 3 hari, tanpa duplikasi spotlight).
- **Mode `Semua`:**
  - Memuat seluruh agenda dari seluruh kalender terpilih dengan rentang luas (`now - 5 tahun` s/d `now + 5 tahun`, sama seperti `AgendaView` mode `all`), mencakup **acara lampau, acara mendatang, dan acara *all-day***.
  - Dikelompokkan berdasarkan tanggal (header tanggal ringkas seperti `Hari ini`, `Besok`, atau tanggal lokal) dengan penanda visual halus untuk acara yang sudah lewat.
  - **Auto-scroll otomatis ke bagian Hari Ini** (atau tanggal mendatang terdekat jika hari ini kosong) saat berpindah ke mode `Semua`.
  - Saat mode `Semua` aktif, area Multi-Spotlight diringkas/disembunyikan sementara agar daftar penuh mendapat ruang baca maksimal di tinggi 540px, dan kembali penuh saat balik ke `Terdekat`.

---

## Constraints (Yang TIDAK Boleh Dilakukan)
- **JANGAN** menambahkan tombol sync baru atau toggle prioritas sync di UI.
- **JANGAN** mengganti ikon UI Lucide (`<Calendar />` di `TopBar.svelte`, `PopoverApp.svelte`, `TasksSidebar.svelte`, dll.) dengan gambar logo Tempora — hanya ganti aset yang memang memakai logo lama "31" (`src-tauri/icons/*`, taskbar window icon, tray, exe, installer, toast).
- **JANGAN** membiarkan konflik `409/412` membuat badge konflik baru di TopBar atau menimpa balik data lokal Tempora.
- **JANGAN** mengizinkan penghapusan kalender Primary di UI maupun backend command.
- **JANGAN** menggunakan `transition: all` atau `scale(0)` pada animasi; hormati seluruh tier `data-motion`.
- **JANGAN** lupa menjalankan `npm run tauri build` setelah seluruh verifikasi & bump `VERSION.md` selesai untuk menghasilkan installer NSIS Tempora terbaru.

---

## Edge-Case Examples
1. **Offline create sub-kalender + langsung buat event di dalamnya:** User membuat kalender "Kuliah" (`local_cal_1`) saat offline, lalu langsung menambah event "UAS" di `local_cal_1`. Saat online, worker menjalankan `POST /calendars` → dapat `abc@group.calendar.google.com`, melakukan atomic remap `local_cal_1` → `abc@group.calendar.google.com` pada `calendars`, `events`, dan payload `sync_queue` event "UAS", lalu push event "UAS" ke kalender Google yang benar tanpa error 404.
2. **Edit lokal bentrok dengan edit HP + hapus di HP:** User mengedit jam event X di Tempora saat offline sementara event X diubah di HP (`412`) atau dihapus di HP (`404`). Saat online, pull tidak menimpa event X karena masih ada di `sync_queue`; push melakukan force-push (untuk `412`) atau auto-recreate + remap (untuk `404`), sehingga Google Calendar akhirnya cocok dengan versi Tempora.
3. **3 Event bersinggungan di hari yang sama:** Event A `09:00–10:30`, Event B `09:30–11:00`, Event C `10:00–10:45`, dan Event D `14:00–15:00`. Pada jam `09:15`, Multi-Spotlight menampilkan A, B, dan C secara kompak (scroll internal jika perlu), daftar `Terdekat` hanya menampilkan D, dan pill taskbar menampilkan `LIVE A (+2) · ...` dengan tooltip memuat B & C.
4. **Upgrade dari GCalender lama:** User sebelumnya sudah login Google di `com.gcalender.desktop`. Setelah install Tempora (`com.tempora.desktop`), startup otomatis menyalin `gcalender.db` → `tempora.db` dan memigrasi token keyring → user langsung masuk dengan akun Google & jadwal utuh tanpa login ulang.

---

## Verification & Acceptance Criteria
- Unit & integration tests Rust (`cargo test`):
  - Pull protection saat `sync_queue` pending (Event, Task, Calendar).
  - Push `409`/`412` force-push tanpa conflict log & push `404`/`410` auto-recreate.
  - Create/Patch/Color/Delete/Unsubscribe sub-kalender + atomic `remap_calendar_id` dengan event tertunda.
  - Taskbar `compute_taskbar_model` dengan event overlap menghasilkan badge `+N` dan tooltip lengkap.
  - Startup legacy DB & keyring migration helper + deep-link `tempora://` & fallback `gcalender://`.
- Frontend tests & typecheck (`npm test`, `npm run check` / `npm run build`).
- Verifikasi ikon `src-tauri/icons/{32x32.png,128x128.png,icon.ico}` sudah bersumber dari logo Tempora `docs/assets/icon.png` sementara ikon UI Lucide tetap utuh.
- Bump versi melalui `version-manager` (`VERSION.md` + manifest sync) lalu build final `npm run tauri build` menghasilkan installer NSIS Tempora tanpa error.
