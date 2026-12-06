# Contributing to Tempora

Thanks for taking the time to contribute! Below are the guidelines for setting up Tempora locally, verifying changes, and submitting pull requests.

## Prerequisites
- **Windows 11 x64** (with Microsoft Edge WebView2 Runtime)
- **Node.js 20+** and **npm**
- **Rust 1.92+** (with MSVC build tools for Tauri v2)

## Local Setup
```bash
git clone https://github.com/Raincl-oud/Tempora.git
cd Tempora
npm install
```

## Development & Verification
```bash
# Run Tauri desktop app in development mode
npm run tauri dev

# Run frontend unit tests (Vitest)
npm test

# Run TypeScript & Svelte diagnostics
npm run check

# Run Rust backend & desktop tests
cargo test --manifest-path src-tauri/Cargo.toml

# Build production Windows NSIS installer
npm run tauri build
```

## Branch & Commit Conventions
- Create a descriptive branch from `main` (e.g., `feat/subcalendar-sync`, `fix/popover-spotlight`).
- Follow [Conventional Commits](https://www.conventionalcommits.org/):
  - `feat(<scope>):` new user-facing feature
  - `fix(<scope>):` bug fix
  - `docs:` documentation or README/screenshot updates
  - `refactor(<scope>):` code restructure without behavior change
  - `test(<scope>):` test additions or updates
  - `chore:` tooling, dependencies, or version sync
- Keep each commit focused on one logical change.

## Pull Request Checklist
- [ ] Frontend (`npm test`, `npm run check`) and backend (`cargo test --manifest-path src-tauri/Cargo.toml`) checks pass locally.
- [ ] No secrets, `.env` files, or large binary artifacts (`>50MB`) are committed.
- [ ] Documentation (`README.md`, `VERSION.md`, and updated screenshots for major UI changes) reflects user-facing updates.
- [ ] PR description explains **what** changed and **why**.
