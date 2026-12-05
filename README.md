<div align="center">

<img src="src-tauri/icons/128x128.png" alt="Tempora Icon" width="88" height="88" />

# Tempora

**A standalone, ultra-lightweight Windows 11 desktop client for Google Calendar & Google Tasks.**

Native Win32/Direct2D taskbar countdown · Keep-alive tray popover · Exact Google Calendar multi-reminder parity · Offline-first 2-way sync

<p>
  <a href="https://github.com/Raincl-oud/Tempora/releases/tag/v0.31.10">
    <img src="https://img.shields.io/badge/version-v0.31.10-1A73E8?style=flat-square" alt="Version v0.31.10" />
  </a>
  <img src="https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?style=flat-square&logo=windows11&logoColor=white" alt="Windows 11" />
  <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/Rust-1.92%2B-DEA584?style=flat-square&logo=rust&logoColor=black" alt="Rust" />
  <img src="https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
  <a href="./LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-33B679?style=flat-square" alt="MIT License" />
  </a>
</p>

<p>
  <a href="#screenshots">Screenshots</a> •
  <a href="#highlights">Highlights</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#getting-started">Getting Started</a> •
  <a href="#google-oauth-setup">OAuth Setup</a> •
  <a href="#shortcuts--gestures">Shortcuts</a> •
  <a href="./VERSION.md">Changelog</a>
</p>

<br />

<img src="docs/screenshots/main-dark.png" alt="Tempora Dark Mode Week View with Google Tasks Sidebar" width="100%" />

</div>

---

## Why Tempora?

Browser tabs bury your schedule and burn hundreds of megabytes of RAM just to keep a calendar open. **Tempora** (bundled as `GCalender`) brings authentic **Google Calendar Material 3 (GM3)** to Windows 11 as a native desktop app that stays under **50 MB idle background RAM**, lives directly on your Windows 11 taskbar, and keeps working seamlessly offline.

---

## Screenshots

<table>
  <tr>
    <td width="70%" valign="top" align="center">
      <img src="docs/screenshots/main-light.png" alt="Tempora Light Mode Week View" width="100%" />
      <br />
      <sub><strong>Light Mode Week View</strong> — GM3 light theme, stacked overlapping cards, live Up Next countdown, and all-day task strip</sub>
    </td>
    <td width="30%" valign="top" align="center">
      <img src="docs/screenshots/popover-dark.png" alt="Tempora Windows 11 Taskbar Tray Popover" width="100%" />
      <br />
      <sub><strong>Taskbar Tray Popover</strong> — Up Next hero card, scrollable schedule, and 2-step 3-mode Quick Add (Time Range / All Day / Task)</sub>
    </td>
  </tr>
</table>

---

## Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Taskbar Mini-Toolbar & Tray Popover</h3>
      <ul>
        <li><strong>Native Win32 / Direct2D widget</strong> embedded in the Windows 11 taskbar (<code>deskband11lib</code>) with automatic Floating Mini-Pill fallback.</li>
        <li><strong>Pre-warmed keep-alive popover</strong> with zero white flash, up-next hero countdown, independently scrollable upcoming list, and <strong>Type-to-Quick-Add</strong>.</li>
        <li><strong>2-Step Structured Quick Add</strong> with an animated 3-mode selector: <strong>Time Range</strong>, <strong>All Day</strong>, and <strong>Task</strong>.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>Full Calendar & Editor Experience</h3>
      <ul>
        <li><strong>Day, Week, Month & Agenda</strong> views (<code>21-day</code> or <code>All Agenda</code> scope) with stacked/cascading overlapping event cards.</li>
        <li>Click-and-drag slot creation, 1:1 drag-to-reschedule & edge-resize, right-click context menu, anchored <code>Ctrl+K</code> FTS5 search, and inertia-safe 2-finger touchpad swipe.</li>
        <li>Custom <strong>RFC 5545 <code>RRULE</code></strong> builder, offline <em>"This &amp; following"</em> series splitting, Google Meet creation, attendees, visibility/busy status, and the official 11-color Google palette.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Exact Google Reminder Parity</h3>
      <ul>
        <li>Per-sub-calendar <code>defaultReminders</code> (2-way synced) plus per-event overrides (<code>0–5</code> rules, <code>popup</code>/<code>email</code>, up to 4 weeks; empty overrides stay strictly silent).</li>
        <li>Full-timestamp epoch scheduler with same-day boot/wake catch-up, multi-offset deduplication, repeatable snooze, and daily Google Tasks due alerts.</li>
        <li>Dynamic <strong>Windows 11 WinRT Toast</strong> actions: <code>Join Meet</code>, <code>Join Teams</code>, <code>Join Zoom</code>, <code>Join [Platform]</code>, <code>Go to [Location]</code>, or <code>Go to Event</code>.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>Offline-First 2-Way Sync & Polish</h3>
      <ul>
        <li>Incremental Google Calendar v3 <code>syncToken</code> sync + Google Tasks v1 sync via loopback <strong>OAuth 2.0 PKCE</strong> stored in <strong>Windows Credential Manager</strong>.</li>
        <li>Transactional sync queue with atomic <code>local_* → Google ID</code> remapping, concurrent edit preservation, cross-calendar move, and 30-day LWW conflict recovery.</li>
        <li>Bilingual <strong>Indonesian (<code>id</code>)</strong> &amp; <strong>English (<code>en</code>)</strong>, Light/Dark/System themes, custom header title, and <code>Full | Minimal | Off</code> motion modes.</li>
      </ul>
    </td>
  </tr>
</table>

> [!TIP]
> **Instant Demo Mode:** Launch Tempora immediately without signing in to explore realistic bilingual sample calendars (`Kuliah`, `Event`, `Pribadi`, `Hari Libur`). When you connect Google later, demo samples are wiped cleanly and any local items you created can be migrated in 1 click.

---

## Architecture

```mermaid
flowchart LR
    subgraph UI["On-Demand WebView2 UI (Svelte 5 + TS)"]
        Main["Main Calendar Window"]
        Popover["Keep-Alive Tray Popover"]
        QuickAdd["Global Quick-Add (Ctrl+Alt+N)"]
    end

    subgraph Native["Native Windows 11 Layer (Rust)"]
        Taskbar["Win32 / Direct2D Taskbar Widget"]
        Scheduler["Full-Epoch Reminder Scheduler"]
        Toast["WinRT Toast Notifications"]
        Tray["System Tray & Global Shortcuts"]
    end

    subgraph Core["Offline-First Core (Rust)"]
        SQLite["SQLite + FTS5 + Atomic ID Remap"]
        RRULE["RFC 5545 RRULE Expander & Splitter"]
        Sync["Background Sync Queue & LWW Worker"]
        Keyring["Windows Credential Manager (PKCE)"]
    end

    subgraph Cloud["Google APIs"]
        GCal["Google Calendar API v3"]
        GTasks["Google Tasks API v1"]
    end

    UI <--> Core
    Native <--> Core
    Scheduler --> Toast
    Sync <--> Keyring
    Sync <--> GCal
    Sync <--> GTasks
    Core --> SQLite
    Core --> RRULE
```

---

## Tech Stack

| Layer | Stack |
| :--- | :--- |
| **Desktop & Backend** | [Tauri v2](https://v2.tauri.app/) (`2.13.0`), Rust (`edition 2024`, MSRV `1.92`), `tokio`, `reqwest` |
| **Windows Native** | `deskband11lib` (`1.6.1`), `windows` (Win32, Direct2D, DirectWrite, WinRT Toast) |
| **Frontend** | [Svelte 5](https://svelte.dev/) (Runes), TypeScript, Tailwind CSS v4, Vite 8, `lucide-svelte` |
| **Storage & Search** | SQLite (`rusqlite` bundled) with FTS5 full-text search |
| **Recurrence & Time** | `rrule`, `chrono`, `chrono-tz`, `iana-time-zone` |
| **Security** | `keyring` (Windows Credential Manager) + Loopback OAuth 2.0 PKCE |

---

## Getting Started

### Prerequisites

- **Windows 11 (x64)** with WebView2 Runtime (pre-installed on Windows 11)
- **Node.js `20+`** and `npm`
- **Rust `1.92+`** (`rustup` with MSVC toolchain)
- **Visual Studio Build Tools** (*Desktop development with C++*)

### Install, Run & Build

```powershell
# 1. Clone the repository
git clone https://github.com/Raincl-oud/Tempora.git
cd Tempora

# 2. Install frontend dependencies
npm install

# 3. Start in development mode
npm run tauri dev

# 4. Build the production Windows NSIS installer
npm run tauri build
```

> [!NOTE]
> The production installer is generated at `src-tauri/target/release/bundle/nsis/GCalender_<version>_x64-setup.exe` with `deskband11lib.dll` bundled automatically via `src-tauri/build.rs`.

---

## Google OAuth Setup

Tempora contains **zero embedded credentials or secrets**. Connect your account in ~3 minutes using your own free Google Cloud Desktop OAuth client inside **Settings → Connect Google**:

<details>
<summary><strong>Step-by-step Google Cloud Console setup</strong></summary>

1. Open [Google Cloud Console](https://console.cloud.google.com/) and create (or select) a project.
2. Enable **Google Calendar API** and **Google Tasks API** under *APIs & Services → Library*.
3. Configure the **OAuth consent screen** (*External* or *Internal*); if kept in *Testing* mode, add your Gmail address under **Test users**.
4. Go to **APIs & Services → Credentials → Create Credentials → OAuth client ID** and select **Desktop app**.
5. Copy your **Client ID** and **Client Secret** into Tempora's in-app setup wizard and finish browser authorization.
6. Your credentials and OAuth tokens are persisted exclusively in **Windows Credential Manager**.

</details>

---

## Shortcuts & Gestures

| Input | Action |
| :--- | :--- |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>N</kbd> | Open Global Quick-Add overlay *(customizable in Settings)* |
| <kbd>Ctrl</kbd> + <kbd>K</kbd> | Focus anchored FTS5 search bar |
| <kbd>C</kbd> | Create new event |
| <kbd>D</kbd> / <kbd>W</kbd> / <kbd>M</kbd> / <kbd>A</kbd> | Switch view: Day / Week / Month / Agenda |
| <kbd>T</kbd> | Jump to Today |
| <kbd>←</kbd> / <kbd>→</kbd> or **2-finger swipe** | Navigate previous / next period |
| <kbd>S</kbd> | Toggle left sidebar |
| <kbd>R</kbd> | Sync with Google Calendar now |
| <kbd>Esc</kbd> | Dismiss active menu, popover, modal, or drawer |

---

## Development & Verification

```powershell
# Rust integration & desktop scheduler/taskbar tests
cargo test --manifest-path src-tauri/Cargo.toml

# Svelte & TypeScript diagnostics
npm run check

# Frontend unit tests (Vitest)
npm test

# Production frontend bundle check
npm run build
```

<details>
<summary><strong>Project Structure</strong></summary>

```text
Tempora/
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

</details>

---

<div align="center">

See [`VERSION.md`](./VERSION.md) for the full release history · Licensed under the [MIT License](./LICENSE)

</div>
