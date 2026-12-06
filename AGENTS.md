# Taskbar Visualizer — project instructions

## Branch and worktree rules

- **Never commit directly to `main`.** Create a branch such as `feat/…`,
  `fix/…`, `docs/…`, or `chore/…`.
- **One task per branch and per worktree.** Do not run two OpenCode agents in
  the same working directory.
- Start from an up-to-date `main`, then create the branch:
  `git fetch origin && git switch main && git pull --ff-only && git switch -c fix/short-name`.
- Use a separate worktree for parallel work, for example:
  `git worktree add ../taskbar-visualizer-fix -b fix/short-name origin/main`.
  Open OpenCode in that directory, or ask it to move the session there.
- Rebase before opening or updating a pull request:
  `git fetch origin && git rebase origin/main`.

## Verification

Run these before every commit/PR:

```powershell
cargo fmt --check
cargo test
cargo build --release
```

Preview rendering with `cargo run -- --demo`; use `--config <path>` for a
throwaway config instead of editing `%APPDATA%\TaskbarVisualizer\config.toml`.

## Do not do these in a feature PR

- Do not bump `version` in `Cargo.toml`; the maintainer does that for releases.
- Do not create or push tags. Tags starting with `v` trigger the release
  workflow and publish an installer/auto-update.
- Do not commit `target/`, `dist/`, `Releases/`, `TaskbarVisualizer.exe`, or
  crash logs. `.gitignore` already covers them.
- Do not commit generated screenshots unless the visible UI changed.
- Do not rewrite or force-push `main`.

## Code conventions

- Keep changes small and focused; avoid drive-by refactors.
- Match the existing module naming and style; run `cargo fmt`.
- User-facing options need: config default, `DEFAULT_TOML` entry, migration key
  in `migrate_config`, tray/menu plumbing if applicable, and README updates.
- Preserve config compatibility: use `#[serde(default)]` and append missing keys
  through `migrate_config` rather than renaming existing keys.
- The overlay must stay click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT |
  WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`). Do not inject into Explorer or call
  `SetWindowBand`; the taskbar ownership approach is intentional.
- Keep the three coverage modes distinct:
  - `avoid_icons = true` → **Clear of icons**: full width, fully transparent
    cutouts.
  - `avoid_icons = false` → **Behind icons**: full width, `icon_opacity` under
    the cutouts.
  - `cover_all = true` → **Over everything**: full width, no cutouts.
- Never write settings into the install directory; config belongs in
  `%APPDATA%\TaskbarVisualizer`.

## Module map

- `src/main.rs` — app loop, tray menu, hotkeys, config application, update UI.
- `src/config.rs` — TOML config, defaults, migration helpers.
- `src/render.rs` — waveform/spectrum drawing, colours, glow, cutout masking.
- `src/overlay.rs` — layered windows, taskbar spans/cutouts, ownership.
- `src/audio.rs` — WASAPI loopback/process capture, FFT bands, waveform.
- `src/update.rs` — Velopack update checks.
- `src/crash.rs` — panic and native-exception logging.
- `.github/workflows/ci.yml` — fmt/test/build on PRs and `main`.
- `.github/workflows/release.yml` — tags only; maintainer release path.

## Reporting

If a change touches preferences, update the README configuration table and any
tray descriptions. If it changes visuals, refresh `docs/taskbar.png`,
`docs/detail.png`, and `docs/taskbar-clean.png` only when they are stale.
