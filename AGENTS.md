# AGENTS.md — Verbum

Advanced Windows-native text expander built with Tauri v2 (Rust Win32 hook/injection engine + React/TypeScript UI) and SQLite + YAML/Espanso interop.

## Commands
- Run / Dev: `npx tauri dev` (frontend-only: `npm run dev`)
- Test (all): `cargo test --manifest-path src-tauri/Cargo.toml` and `npm test`
- Test (single): `cargo test --manifest-path src-tauri/Cargo.toml <test_name>` / `npx vitest run <file>`
- Lint / Typecheck: `npm run typecheck`
- Build / Package: `npx tauri build --no-bundle` then `npx --yes gloria-setup@latest --app stage --manifest gloria.toml --version <version> --out dist`

## Architecture
- `src-tauri/src/lib.rs` & `main.rs` — Single-instance mutex (`Global\projectGloria.Verbum.SingleInstance`), tray icon, window close-to-tray, IPC registration.
- `src-tauri/src/platform/windows/` — `WH_KEYBOARD_LL` / `WH_MOUSE_LL` / `SetWinEventHook` thread (`hook.rs`), active window & monitor inspector (`window.rs`), `CF_HTML`/`CF_DIB` clipboard snapshot/restore (`clipboard.rs`), and `SendInput`/paste injector (`injector.rs`). Keep hook callbacks strictly non-blocking.
- `src-tauri/src/engine/` — Lock-free `SnippetIndex` matcher (`matcher.rs`), recursive `{{...}}` + `boa_engine` JS + opt-in Shell/HTTP resolver (`resolver.rs`), conflict analyzer (`conflicts.rs`), backspace-undo (`undo.rs`), memory-only smart suggester (`suggester.rs`), and worker loop (`worker.rs`).
- `src-tauri/src/db/` & `interop/` — SQLite + FTS5 store (`%APPDATA%\Verbum\verbum.db`, `db/mod.rs`) and Verbum/Espanso v2 YAML importer/exporter (`interop/yaml.rs`).
- `src/` — Frameless React/TS UI: Studio (`views/`), Quick-Search Palette (`#/palette`), and Interactive Form Modal (`#/form`), communicating via `src/api/tauri.ts`.
- **Version Manifests:** `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `gloria.toml` (keep versions synced across all listed files).

## Personal Rules (Brain)
- **Git Branching:** Never create new branches or git worktrees. Always work directly on `main` until explicitly told otherwise.
- **Versioning:** Never bump versions during normal work. The user picks the version at release time and `/gloria-github-release` sets it in every version file at once; keep version files in sync with each other otherwise.
- **Commit Format:** Write one plain sentence stating what changed and why; do not use `feat:`/`fix:`/`chore:` conventional-commit prefixes.
- **Commit & Push Policy:** Never run `git commit`, `git tag`, or `git push` unless explicitly asked; never force-push to `main`. When the user says "commit and push", verify the build and tests pass, commit on `main`, and push to `origin main`. Pushing never releases anything.
- **Releases:** Releases happen only through `/gloria-github-release`, which bumps the version, pushes, runs `gh workflow run release.yml`, and watches it until the GitHub Release is live. Never create release tags or releases by hand.
- **Path Privacy:** Always use `C:\Users\you` in documentation, comments, and examples—never hardcode the local machine's real username.
- **Release Workflow:** `.github/workflows/release.yml` must be a copy of `GloriaSetup/templates/release.yml` (shared `check`/`release` jobs from `projectGloria/GloriaSetup/.github/workflows/app-{check,release}.yml@main`, plus this repo's own `build` job). Don't hand-write release workflows or pin `gloria-setup`; see `.brain/github-actions.md`.
- **Window Chrome:** Disable native OS titlebars; build an integrated frameless titlebar with drag region, double-click maximize, and custom min/max/close controls.
- **Desktop Shell Lock:** Lock the app shell to `100vw x 100vh` (`overflow: hidden`) with internal scroll panes and `user-select: none` on UI chrome.
- **Scrollbars:** Ban raw OS scrollbars; use thin (4–6px) themed scrollbars with transparent tracks and zero layout shift.
- **Interactive Controls:** Custom-style all form controls; define explicit `hover`, `active`, `focus-visible`, and `disabled` states with snappy 120–180ms transitions.

## Playbooks (Read Before Task)
- **Building & Packaging:** Read `.brain/building-the-project.md` before packaging, compiling release binaries, or building an installer.
- **GitHub Actions & Releases:** Read `.brain/github-actions.md` before creating/modifying `.github/workflows/*.yml`, setting up release automation, or debugging a failed release.

<!-- brain-sync: dbdb119dacdc -->
