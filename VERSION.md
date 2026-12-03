# Version Tracker

Current: **0.25.4**

## History
- 2026-12-03 | **0.25.4** (from 0.19.4) | `+0M +6m +0f` | Updated code/application
  - `minor`: Redesign seluruh dropdown menu bergaya Antigravity dengan indikator centang aktif, efek hover, dan animasi buka-tutup
  - `minor`: Interaksi klik & drag slot kalender dengan blok preview durasi dan popup Quick Create bergaya Google Calendar
  - `minor`: Tampilan pengaturan event ringkas (collapsed/compact by default) dan urutan field ala Google Calendar pada popup editor
  - `minor`: Layout event berpotongan bergaya menumpuk (stacked/cascading) dengan celah pemisah visual
  - `minor`: Perbesar tinggi header aplikasi dan baris tanggal kalender agar lebih lega
  - `minor`: Perlebar search bar memanjang full-width di kontainer header dengan buffer kiri-kanan rapi
- 2026-12-03 | **0.19.4** (from 0.8.0) | `+0M +11m +4f` | Updated code/application
  - `minor`: Custom nama header aplikasi melalui inline click-to-edit dan Settings (sinkron dengan title window)
  - `minor`: Hasil pencarian anchored dropdown tepat di bawah search bar (menggantikan command modal penuh)
  - `minor`: Penggabungan view switcher Day/Week/Month/Agenda ke dalam satu dropdown menu
  - `minor`: Animasi transisi slide/collapse saat membuka dan menutup sidebar kiri
  - `minor`: Animasi transisi geser (slide) saat navigasi tanggal/periode kalender
  - `minor`: Floating event preview popup, active card highlight, dan animasi transisi pindah antar event
  - `minor`: Click-outside pada area kalender/sidebar untuk menutup sidebar detail event terlebih dahulu
  - `minor`: Menu klik kanan (context menu) pada kartu event dengan aksi Edit dan Hapus
  - `minor`: Type-to-Quick-Add auto-focus pada taskbar mini toolbar saat langsung mengetik
  - `minor`: Catch-up otomatis pengingat due hari ini saat boot/bangun dengan dedup anti-spam per hari
  - `minor`: Tombol aksi notifikasi dinamis sesuai platform meeting (Meet/Teams/Zoom/Discord/dll.), lokasi, atau Go to Event
  - `fix`: Konsistensi toggle nonaktifkan animasi pada seluruh transisi lama dan baru termasuk timer JS dan OS reduced motion
  - `fix`: Hilangkan white flash saat membuka mini toolbar lewat pre-warm keep-alive WebView2 dan background warna tema
  - `fix`: Sinkronkan toggle animasi off ke taskbar mini toolbar dan layout host native
  - `fix`: Cegah crash saat spam buka-tutup mini toolbar dengan atomic transition lock, debounce, dan hide/show lifecycle
- 2026-12-03 | **0.8.0** (from 0.1.0) | `+0M +7m +0f` | Initial complete GCalender standalone Windows 11 release
  - `minor`: Implement standalone GM3 calendar views (Month, Week, Day, Agenda) with 11 Google colors, live Now line, and 1:1 drag-drop reschedule and resize
  - `minor`: Add native Win32/Direct2D Windows 11 taskbar mini-toolbar (deskband11lib) with automatic Floating Mini-Pill fallback and next-event priority countdown
  - `minor`: Add on-demand WebView2 Tray Popover, bilingual ID/EN Natural Language Global Quick-Add (Ctrl+Alt+N), and System Tray achieving <50 MB idle RAM
  - `minor`: Add full Event Editor with custom RFC 5545 RRULE builder, attendees/Google Meet actions, non-organizer locks, and offline This-and-Following split-series queue
  - `minor`: Add exact Google Calendar multi-reminder parity (0-5 per-sub-calendar defaultReminders & per-event overrides) with WinRT Toast Join/Snooze actions and daily Tasks alerts
  - `minor`: Add 2-way Google Calendar v3 syncToken & Tasks v1 OAuth 2.0 PKCE sync (Windows Credential Manager) with LWW conflict recovery and Demo-to-Google migration wizard
  - `minor`: Add Ctrl+K FTS5 Command Palette, collapsible Google Tasks sidebar, bilingual ID/EN switcher, and Material Fluid animation mode controls
