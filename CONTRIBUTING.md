# Contributing

Thanks for helping with Taskbar Visualizer. The app is Windows-only and built
with Rust; keep changes focused and test them locally.

## 1. Fork and clone

Fork `NASAModded/taskbar-visualizer` on GitHub, then:

```powershell
git clone https://github.com/YOURNAME/taskbar-visualizer.git
cd taskbar-visualizer
git remote add upstream https://github.com/NASAModded/taskbar-visualizer.git
```

If you are a collaborator with write access, still work on a branch and open a
pull request instead of pushing to `main`.

## 2. One branch, one worktree

Never work directly on `main`. Start from upstream:

```powershell
git fetch upstream
git switch main
git reset --hard upstream/main
git switch -c fix/short-description
```

For parallel work, give each branch its own directory:

```powershell
git worktree add ../taskbar-visualizer-fix -b fix/short-description upstream/main
```

Open OpenCode in that worktree directory. One branch = one worktree = one
OpenCode session. Do not point two agents at the same working directory.

## 3. Use OpenCode safely

- `AGENTS.md` contains the rules the agent follows: no direct `main` commits,
  no version bumps, no tags, required checks, and config migration rules.
- Keep the agent on the task branch. If it tries to commit to `main`, stop it.
- Use `--demo` and a throwaway config for visual tests:

```powershell
cargo run -- --demo --config .\tmp-config.toml
```

- Run the checks before committing:

```powershell
cargo fmt --check
cargo test
cargo build --release
```

- Do not create release tags. Only the maintainer does that.

## 4. Open a pull request

```powershell
git push -u origin fix/short-description
```

Open a PR against `NASAModded/taskbar-visualizer:main`. Include:

- What changed and why.
- What you tested (real audio, `--demo`, tray menu, Start menu, fullscreen).
- Any config or migration impact.
- Screenshots only if the visible UI changed.

CI runs `cargo fmt --check`, `cargo test`, and `cargo build --release` on every
PR. A maintainer merges after review.

## 5. Keep your branch current

Before updating a PR:

```powershell
git fetch upstream
git rebase upstream/main
git push --force-with-lease
```

Use `--force-with-lease`, never a plain force push.

## 6. Getting each other's merged changes

`main` is the shared integration branch. After a PR is merged, **both** people
update their local copy before starting anything new:

```powershell
git switch main
git pull --ff-only origin main
```

If you are working from a fork, sync the fork too:

```powershell
git fetch upstream
git switch main
git reset --hard upstream/main
git push origin main
```

Then update any open feature branch:

```powershell
git fetch origin
git rebase origin/main
```

Keep the main worktree and each OpenCode worktree separate. Update `main` in
the main worktree, then rebase each feature worktree against it.

## 7. What "both get changes" means for releases

- A merge to `main` is immediately available to both of you via
  `git pull`, and CI runs on it.
- The installed app does **not** auto-update from `main`. Auto-update only uses
  tagged GitHub releases (`v*`), which the maintainer creates.
- To try each other's merged code before a release, build locally:

```powershell
cargo build --release
```

- Do not tag a release just to share a test build. Push a branch and let the
  other person check it out, or use a draft/pre-release if you both agree.

## Avoiding conflicts

- One branch per feature; avoid mixing unrelated changes.
- Keep PRs small and merge them quickly.
- Avoid both editing the same large files (`src/main.rs`, `src/render.rs`,
  `src/config.rs`) at the same time. If you must, agree who goes first and let
  the other rebase afterwards.
- Do not bump `Cargo.toml` versions or edit release tags in a feature PR.
- Do not edit `docs/*.png` unless the UI actually changed.
- When a conflict happens, rebase locally, resolve it in your branch, run the
  checks again, and update the PR. Do not force-push `main`.

## Release process (maintainer only)

1. Merge PRs into `main`.
2. Bump `version` in `Cargo.toml` and commit.
3. Tag and push:

```powershell
git tag v0.1.6
git push origin v0.1.6
```

The tag triggers the installer build and GitHub release. Installed copies
auto-update from that release.

## Code style

- Run `cargo fmt`.
- Match the surrounding module style.
- Update `README.md` for new config options or tray commands.
- Add the new key to `DEFAULT_TOML` and `migrate_config` so existing configs
  keep working.
- Preserve the click-through, no-focus overlay behaviour.
