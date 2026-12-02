# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Tauri v2 (`2.13.0`) Rust backend + Native Win32/Direct2D/DirectWrite Windows 11 taskbar mini-toolbar (`deskband11lib 1.6.1`) + Svelte 5 Runes + TypeScript + Tailwind CSS v4 + SQLite (`rusqlite` bundled FTS5) — chosen for strict `< 50 MB` idle background RAM with zero background WebView2 processes.

## Users

Personal / solo productivity user on Windows 11 managing a single primary Google account with multiple sub-calendars (e.g., Kuliah, Event, Pribadi, Hari Libur) and Google Tasks side by side.

## Product Purpose

Standalone native Windows 11 desktop replacement for web Google Calendar so schedules never drown in browser tabs, consume minimal background RAM (`< 50 MB` idle), surface upcoming event countdowns directly in the Windows 11 taskbar, deliver full Google Calendar-parity multi-reminders with 1-click meeting joins, and work seamlessly both online and offline.

## Positioning

Combines authentic Google Calendar (Material 3 / GM3) visual familiarity with a native Win32/Direct2D Windows 11 taskbar countdown widget, on-demand WebView2 windows that release all browser RAM when closed to tray, full RFC 5545 RRULE editing + offline split-series sync queue, and 100% Google Calendar parity for per-sub-calendar & per-event multi-reminders.

## Operating Context

- Runs continuously in Windows 11 background via System Tray and `deskband11lib` taskbar mini-toolbar (with automatic Win32 Floating Mini-Pill fallback).
- Supports bilingual Indonesian (`id`, default) and English (`en`) across all WebView2 windows, tray menus, taskbar text, and WinRT Toast actions.
- Starts in Demo/Local mode immediately without OAuth; clears demo samples on first Google sign-in and offers migrating user-created local items to Google.

## Capabilities and Constraints

- Month, Week, Day, and Agenda views; 1:1 drag-drop reschedule/resize (15/30 min snap); natural language Quick-Add (`Ctrl+Alt+N` global, `C` local); Command Palette (`Ctrl+K`, instant `0ms`).
- Full web-parity Event Editor: custom RFC 5545 `RRULE` builder, attendees & `sendUpdates`, Google Meet generation, non-organizer schedule lock, offline *"This & following"* series splitting, and exact Google Calendar multi-reminder inheritance/overrides (0–5 rules, `popup`/`email`, minutes/hours/days/weeks up to 4 weeks; empty overrides stay silent).
- Google Calendar API v3 `syncToken` incremental sync (selected calendars + lazy-sync), 3-min polling + instant push + wake pull, LWW conflict capture (`sync_conflicts`, 30 days) with 1-click restore.
- Google Tasks collapsible right sidebar + optional daily due-today reminder.
- `Ctrl+K`, Quick-Add, and keyboard day navigation must render at `0ms` without motion lag; Settings provides `Animation: Full | Minimal | Off`.

## Brand Commitments

- Visual identity MUST mirror authentic Google Calendar Material 3 (GM3) — Light & Dark modes following Windows system theme with manual toggle, official Google Calendar 11-color event palette, pill controls, crisp `tabular-nums` time grids, and clean elevated cards.
- Surface mode: **Operate**.
