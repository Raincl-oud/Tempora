# Tempora

Standalone native **Windows 11 desktop client for Google Calendar & Google Tasks** (bundled as `GCalender`) — built with **Tauri v2**, **Rust**, **Win32/Direct2D**, **Svelte 5**, and **SQLite (FTS5)**.

Designed to keep your schedule out of buried browser tabs with `< 50 MB` idle background memory, a native Windows 11 taskbar mini-toolbar, full Google Calendar multi-reminder parity, and offline-first 2-way sync.

---

## Key Features

- **Native Windows 11 Taskbar Mini-Toolbar & Tray Popover**
  - Direct2D/DirectWrite taskbar countdown widget (`deskband11lib`) with automatic Floating Mini-Pill fallback.
  - Pre-warmed keep-alive tray popover (zero white flash, theme-matched surface) featuring an up-next hero card, independently scrollable upcoming schedule, and **Type-to-Quick-Add**.
  - **2-Step Structured Quick Add** supporting **Time Range**, **All Day**, and **Task** modes via an animated 3-mode selector (`Full Fluid`, `Minimal`, `Off`).
- **Google Calendar (Material 3) Desktop Views**
  - **Day, Week, Month, and Agenda** views (with `21-day` vs `All Agenda` scope toggle) and stacked/cascading overlapping event cards.
  - Click-and-drag slot creation with live duration preview, 1:1 drag-to-reschedule and edge-resize, right-click context menu (`Edit` / `Delete`), anchored search dropdown (`Ctrl+K` FTS5), and inertia-safe 2-finger touchpad horizontal swipe.
  - Full Event Editor with custom **RFC 5545 `RRULE`** recurrence builder, offline *"This & following"* series splitting, attendees/`sendUpdates`, Google Meet creation, visibility/busy status, and official 11-color Google palette.
- **Exact Google Calendar Reminder Parity & WinRT Toasts**
  - Per-sub-calendar `defaultReminders` (2-way synced with Google Calendar) plus per-event overrides (`0–5` rules, `popup`/`email`, up to 4 weeks; empty overrides remain strictly silent).
  - Full-timestamp (epoch & timezone-aware) scheduler with same-day catch-up on boot/OS wake, multi-offset deduplication, repeatable snooze, and daily Google Tasks due reminders.
  - Dynamic Windows 11 Toast action buttons (`Join Meet`, `Join Teams`, `Join Zoom`, `Join [Platform]`, `Go to [Location]`, or `Go to Event`) plus `Snooze`.
- **Offline-First 2-Way Google Sync**
  - Google Calendar API v3 incremental `syncToken` sync (selected calendars + lazy-sync) and Google Tasks API v1 sync.
  - Loopback **OAuth 2.0 PKCE** stored securely in **Windows Credential Manager** (no tokens or secrets in plaintext files).
  - Transactional offline sync queue with atomic `local_* -> Google ID` remapping, concurrent edit preservation, cross-calendar event move, and 30-day Last-Write-Wins (LWW) conflict recovery with 1-click restore.
- **Bilingual & Polished Desktop UX**
  - Full **Indonesian (`id`)** and **English (`en`)** localization across UI, tray, taskbar widget, and WinRT notifications.
  - Light/Dark/System themes, customizable header title, and `Full | Minimal | Off` animation modes honoring `prefers-reduced-motion`.
  - Starts immediately in **Demo/Local mode** without sign-in; connecting Google cleans demo samples and offers 1-click migration for user-created local items.

---

## Tech Stack

| Layer | Technology |
| :--- | :--- |
| Desktop Shell & Backend | [Tauri v2](https://v2.tauri.app/) (`2.13.0`), Rust (`edition 2024`, MSRV `1.92`) |
| Taskbar & Windows Native | `deskband11lib`, `windows` (Win32, Direct2D, DirectWrite, WinRT Toast) |
| Frontend | [Svelte 5](https://svelte.dev/) (Runes), TypeScript, Tailwind CSS v4, Vite 8 |
| Local Storage & Search | SQLite (`rusqlite` bundled) with FTS5 full-text search |
| Recurrence & Timezones | `rrule`, `chrono`, `chrono-tz`, `iana-time-zone` |
| Credentials & Networking | `keyring` (Windows Credential Manager), `reqwest`, `tokio` |

---

## Prerequisites (Windows 11)

- **Windows 11** (64-bit) with WebView2 Runtime (pre-installed on Windows 11)
- **Node.js** `20+` and `npm`
- **Rust** `1.92+` (`rustup` with MSVC toolchain)
- **Visual Studio Build Tools** (Desktop development with C++)

---

## Getting Started

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run in development mode (launches Vite + Tauri desktop app)
npm run tauri dev

# 3. Build production Windows NSIS installer
npm run tauri build
```

The production NSIS installer is generated at:
`src-tauri/target/release/bundle/nsis/GCalender_<version>_x64-setup.exe`

---

## Connecting Your Google Account (OAuth 2.0)

GCalender does **not** ship with embedded third-party OAuth secrets. You connect using your own Google Cloud Desktop OAuth client via the built-in 3-step wizard (`Settings -> Connect Google`):

1. Open [Google Cloud Console](https://console.cloud.google.com/) and create/select a project.
2. Enable **Google Calendar API** and **Google Tasks API**.
3. Configure the OAuth consent screen (add your Google account as a test user if the app is in Testing mode).
4. Under **APIs & Services -> Credentials -> Create Credentials -> OAuth client ID**, choose **Desktop app**.
5. Paste the generated **Client ID** and **Client Secret** into GCalender's in-app setup wizard and authorize in your browser. Credentials and refresh tokens are saved exclusively in **Windows Credential Manager**.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Alt+N` | Global Quick-Add overlay (customizable in Settings) |
| `Ctrl+K` | Focus FTS5 Search dropdown |
| `C` | Create new event |
| `D` / `W` / `M` / `A` | Switch view: Day / Week / Month / Agenda |
| `T` | Jump to Today |
| `Left` / `Right` | Previous / Next period (also 2-finger horizontal touchpad swipe) |
| `S` | Toggle left sidebar |
| `R` | Sync with Google Calendar now |
| `Esc` | Close active menu, popover, modal, or drawer |

---

## Testing & Verification

```powershell
# Rust backend integration & desktop logic tests
cargo test --manifest-path src-tauri/Cargo.toml

# Svelte & TypeScript type checking
npm run check

# Frontend unit tests (Vitest)
npm test

# Frontend production bundle check
npm run build
```

---

## Project Structure

```text
tempora/
├── src/                        # Svelte 5 + TypeScript frontend
│   ├── windows/                # MainApp, PopoverApp (tray), QuickAddApp (global)
│   ├── components/             # Calendar views, modals, dropdowns, sidebars
│   └── lib/                    # Store, IPC client, layout, RRULE, swipe, i18n
├── src-tauri/                  # Rust Tauri v2 backend & native Windows layer
│   ├── src/commands/           # Tauri IPC commands (core & desktop)
│   ├── src/db/                 # SQLite migrations, repo, atomic remap, demo seed
│   ├── src/desktop/            # Direct2D taskbar widget, WinRT toasts, scheduler, tray
│   ├── src/google/             # OAuth PKCE, Calendar v3, Tasks v1, sync worker
│   ├── src/recurrence/         # RRULE expander, split-series planner, reminders
│   └── tests/                  # Integration & desktop logic test suites
├── DESIGN.md                   # GM3 + Operate design tokens & motion grammar
├── PRODUCT.md                  # Product specification & constraints
├── VERSION.md                  # Monotonic version changelog
└── LICENSE                     # MIT License
```

---

## Versioning & License

- Changelog & version history: see [`VERSION.md`](./VERSION.md) (current: `v0.31.10`).
- Licensed under the [MIT License](./LICENSE).
