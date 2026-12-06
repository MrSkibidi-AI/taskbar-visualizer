# Taskbar Visualizer

A neon straight line runs along the Windows 11 taskbar while a jagged,
bass-driven waveform throws lightning bolts around it. The app captures system
audio with WASAPI loopback and paints the raw waveform plus a mirrored echo and
drifting ghost trace into a click-through overlay directly on the taskbar.

![Taskbar Visualizer](docs/taskbar.png)

Up close:

![Lightning detail](docs/detail.png)

## Just run it

Double-click **`TaskbarVisualizer.exe`**.

That is all. No installer, no virtual audio cable, no config file to create —
the exe is self-contained (it only needs DLLs that ship with Windows), writes a
config on first launch, and adds a tray icon.

## Features

- **Lightning on a straight line** — a raw oscilloscope trace, a mirrored echo
  and a drifting ghost line, all wrapped around a bright centre line. It snarls
  and jumps with the music instead of politely undulating.
- **Bass-forward** — a fast bass envelope makes kicks swell the trace while the
  peaks stay readable, so different sounds still look different.
- **Adjustable line** — Thin / Normal / Thick / Heavy / Maximum thickness.
- **Real system audio** — WASAPI loopback captures Spotify, browsers, games,
  Discord, anything playing through the output device.
- **Choose your audio source** — right-click the tray icon → **Audio source** to
  visualize the whole desktop or a single application. **Output device** picks
  which speakers/headphones the desktop mix is taken from. Both are saved.
- **Full colour control** — tray presets (accent, cyan, blue, purple, pink,
  green, orange, white, rainbow) plus a **Custom…** colour picker. Picked
  colours are saved in the Colour menu so you can switch back instantly.
- **Rainbow (RGB)** — a scrolling RGB gradient across the whole trace.
- **Optional spectrum** — set `style = "spectrum"` for glowing, colour-swept
  bars with hanging peak caps and a bass pulse.
- **Click-through overlay** — the taskbar stays fully usable; the window never
  takes focus and is hidden from Alt+Tab.
- **Runs behind the taskbar icons** — the wave paints the whole bar but is
  feathered out under the buttons, tray and clock, so the real icons stay crisp
  and the cutoffs blend away. Choose **Clear of icons** for a full-width wave
  with fully transparent icon/tray cutouts, or set how visible the wave is
  behind the icons.
- **Over everything** — optionally ignore the icon cutout completely and paint
  the line across the entire taskbar, icons and all.
- **Adjustable frame rate** — 15, 30 or 60 fps, or **Native** to match the
  display's refresh rate.
- **Glow control** — turn the halo off, or pick Low / Medium / High / Maximum.
- **Fullscreen mode** — optionally keep a taskbar-height strip pinned to the
  bottom of the screen when an app hides the taskbar. When it is off, the
  visualizer hides for real fullscreen apps; Alt+Tab and shell surfaces do not
  count as fullscreen.
- **Launch on startup** — one tray toggle registers the app for Windows sign-in.
- **Native colours** — follows the Windows accent colour, or pick any hex.
- **Multi-monitor and DPI aware** — stays on top through app switches and game
  launches. Fullscreen apps hide the visualizer unless **Show when taskbar
  hidden** is enabled.
- **Tray icon + global hotkeys**, config reload without a restart.
- **Custom icon** — the neon-wave icon appears in Explorer, the tray and the
  installer.
- **Installer + auto-update** — a Velopack installer and background updates from
  GitHub Releases (no server needed).
- **`--demo` mode** to preview the wave without playing audio.

## Clean mode

By default the wave runs across the whole taskbar and is hidden under the app
buttons, tray and clock, so it appears to pass behind them. **Clear of icons**
keeps that full-width layout but makes those cutouts fully transparent.
**Behind icons** does the same while letting you choose how much wave shows
through the cutouts.

![Clean mode](docs/taskbar-clean.png)

All three modes are in the tray under **Settings → Icon coverage**. With
**Behind icons**, **Behind-icon visibility** (or `icon_opacity`) controls how
much wave shows through the cutout: `0.0` is fully clear, `1.0` draws it over
the icons. With **Over everything**, no cutouts are applied at all.

## Build from source

Requires [Rust](https://rustup.rs) and a linker (Visual Studio Build Tools with
"Desktop development with C++", or the `x86_64-pc-windows-gnu` toolchain with
MinGW-w64).

```powershell
cargo build --release
```

The result is `target\release\TaskbarVisualizer.exe`. Copy it anywhere and run
it; no other files are required.

## Installer and auto-update

The standalone exe does not update itself. Use the Velopack installer if you
want automatic updates.

### One-time GitHub setup

1. Create a **public** GitHub repository.
2. Push this project. The workflow in `.github/workflows/release.yml` builds and
   publishes a release on every `v*` tag.
3. The CI build bakes `https://github.com/<owner>/<repo>` into the exe as the
   update feed, so installed copies need no configuration. Leave
   `update_url = ""` in `config.toml` to use it, or set `update_url` to override.
4. Publish:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

The release contains `TaskbarVisualizer-win-Setup.exe`. Install that; it updates
itself from the release feed.

### Local packaging

Requires the .NET 8 SDK and `vpk`:

```powershell
dotnet tool install -g vpk --version 1.2.161
```

Then:

```powershell
# Build the installer only
.\pack.ps1 -Version 0.1.0 -UpdateUrl https://github.com/you/taskbar-visualizer

# Build and publish to GitHub Releases
.\pack.ps1 -Version 0.1.0 -RepoUrl https://github.com/you/taskbar-visualizer -Publish
```

### How updates behave

- Checks about 45 seconds after launch, then every 12 hours.
- Downloads in the background.
- The tray shows **Update x.y.z ready** and **Restart to update**.
- Applies on normal quit, or on the next launch of the installed app.
- Only works from the installed copy. Running `target\release\TaskbarVisualizer.exe`
  reports that updates are only available from the installed build.
- Code-sign the exe and installer before distributing to avoid SmartScreen
  warnings.

## Hotkeys and tray

| Action | Shortcut |
| --- | --- |
| Quit | `Ctrl+Alt+Q` |
| Pause / resume | `Ctrl+Alt+P` |
| Reload `config.toml` | `Ctrl+Alt+R` |

Right-click the tray icon for the same actions plus a **Settings** submenu:

- **Frame rate** — 15, 30, 60 or Native (display refresh rate).
- **Icon coverage** — **Clear of icons** (full-width wave, fully clear under the
  icons/tray), **Behind icons** (full-width with adjustable under-icon
  visibility), or **Over everything** (no cutouts at all).
- **Behind-icon visibility** — None / Light / Medium / Strong / Full, controlling
  how much wave shows through the cutout (25% steps).
- **Line thickness** — Thin / Normal / Thick / Heavy / Maximum.
- **Glow** — Off / Low / Medium / High / Maximum.
- **Show when taskbar hidden** — keep a taskbar-height strip at the bottom of
  the screen over fullscreen apps. Off means the visualizer hides in fullscreen.
- **Launch on startup** — register or remove the Windows sign-in entry.
- **Reset config to defaults** — restore the stock `config.toml` after confirmation.
- **Check for updates** / **Restart to update** — GitHub Releases auto-update.

The menu also has **Audio source** (desktop or a single app), **Output device**,
**Colour** and **Open config file**. Windows 11 may hide new tray icons in the
overflow menu until you drag them out.

## Audio source

Right-click the tray icon → **Audio source**:

- **Desktop (all audio)** — the whole system mix (the default).
- **An app** — every app that currently owns an audio session, for example
  `Discord`, `Chrome`, `Spotify`, `Fortnite`, `Steam`. This uses WASAPI **process
  loopback**, so only that app (and its child processes) is visualized.

The app list is refreshed every time the menu opens. Selecting an app switches
capture immediately and writes its executable name to `config.toml` as
`audio_app`, so the choice survives restarts. If the app isn't running at
startup, the visualizer falls back to the desktop mix.

Right-click → **Output device** controls which playback endpoint is used for the
**Desktop** source (Windows default, headphones, speakers, monitor audio, virtual
outputs). App capture is independent of the selected endpoint.

Note that most apps play to the Windows default device, so a non-default output
only shows sound if something is actually playing to it. Protected/DRM audio and
some anti-cheat-protected games may not be capturable per-app; use Desktop for
those.

## Colours

Right-click the tray icon → **Colour** to pick a preset, or **Custom…** to open
the Windows colour picker. Picked colours are saved under the presets; choose
**Remove custom colour → × #RRGGBB** to delete one (with confirmation). The
selection is applied instantly and saved to `config.toml`.

## Configuration

The config lives at `%APPDATA%\TaskbarVisualizer\config.toml` and is created on
first run. Apply changes with **Reload config** or `Ctrl+Alt+R`.

| Option | Default | Description |
| --- | --- | --- |
| `style` | `"wave"` | `"wave"` for the neon lightning trace, `"spectrum"` for the bar spectrum. |
| `bar_count` | `0` | Spectrum only. `0` picks a value from the width. |
| `sensitivity` | `1.15` | Extra gain applied to the trace or spectrum (0.1 – 4.0). |
| `opacity` | `0.90` | Overall opacity (0.05 – 1.0). |
| `color` | `"auto"` | Windows accent colour, a hex value like `"#4CC2FF"`, or `"rainbow"` for an RGB gradient. |
| `custom_colors` | `[]` | Saved custom colours, managed from the tray Colour menu. |
| `audio_device` | `""` | Output device ID for desktop capture. Empty follows the Windows default; easier to pick it from the tray. |
| `audio_app` | `""` | Capture one app by executable name (e.g. `"chrome"`). Empty means the whole desktop. |
| `max_height` | `0.72` | Wave swing / tallest bar, relative to the taskbar height. |
| `line_width` | `1.0` | Waveform line thickness (0.5 – 4.0). |
| `avoid_icons` | `false` | `true` runs full-width but makes the icon/tray cutouts fully transparent (**Clear of icons**). `false` uses `icon_opacity` under them (**Behind icons**). |
| `cover_all` | `false` | `true` draws across the entire taskbar with no cutouts, including over the icons and tray. Overrides `avoid_icons` and `icon_opacity`. |
| `icon_opacity` | `0.0` | How visible the wave is in the icon/tray cutout when `avoid_icons = false` (0.0 – 1.0). |
| `glow` | `true` | Draw the soft halo around the trace and axis. |
| `glow_intensity` | `1.0` | Glow strength (0.0 – 2.0). |
| `show_in_fullscreen` | `false` | Keep a taskbar-height strip at the bottom of the screen when a fullscreen app hides the taskbar. When off, the visualizer hides in fullscreen. |
| `hide_in_fullscreen` | `false` | Force-hide in fullscreen even when `show_in_fullscreen = true`. |
| `launch_on_startup` | `false` | Register the app to start when you sign in to Windows. |
| `idle_line` | `true` | Draws the straight centre line. |
| `peaks` | `true` | Spectrum only. Bright caps above the bars. |
| `fps` | `60` | `15`, `30`, `60`, or `0` for the display's native refresh rate. |
| `update_url` | `""` | Velopack feed URL. Empty uses the URL baked in by CI. |
| `auto_update` | `true` | Check for and download updates in the background. |

Example:

```toml
style = "wave"
sensitivity = 1.5
opacity = 0.9
color = "#4CC2FF"
max_height = 0.85
line_width = 1.2
avoid_icons = false
cover_all = false
icon_opacity = 0.15
glow = true
glow_intensity = 1.2
fps = 60
```

For the bar spectrum instead of the lightning trace:

```toml
style = "spectrum"
avoid_icons = true
```

## How it works

```
WASAPI loopback (desktop mix or a single app via process loopback)
        │  float32 stereo, 48 kHz
        ▼
   mono downmix ──┬─→ 2048-point Hann FFT → 96 log-spaced bands
                  │                              │
                  │                    dB → 0..1, smoothed
                  │                              │
                  │              spectrum bars + hanging peaks
                  │
                  └─→ raw 1024-sample waveform
                            │  low-pass + compress + bass envelope
                            ▼
              straight centre line + lightning trace
              + mirrored echo + drifting ghost line
                            │
                 premultiplied BGRA DIB
                            │
                 UpdateLayeredWindow (per-pixel alpha)
```

The overlay uses `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE |
WS_EX_TOOLWINDOW | WS_EX_TOPMOST`. It is positioned from the taskbar window's
rectangle, follows DPI changes, and re-checks taskbar geometry once a second.
The background audio thread reconnects automatically if the output device
changes.

## Troubleshooting

- **The line doesn't move:** make sure audio is playing through the selected
  output device, and that the app is not paused. Try `--demo` to check the
  overlay itself.
- **A selected device is silent:** most apps play to the Windows default device.
  Pick **Default output device** in the tray menu, or change the app's output.
- **Tray menu looks stale:** the device list is rescanned every time the menu
  opens.
- **Log file:** `%APPDATA%\TaskbarVisualizer\log.txt`.
- **Icons are harder to read:** the icon and tray regions are feathered out by
  default; set `icon_opacity = 0.0` or `avoid_icons = true`, or lower `opacity`.
- **The fullscreen wave doesn't show:** exclusive-fullscreen games can draw above
  any overlay. Use borderless/windowed fullscreen, or turn the option off.
- **Nothing shows over a game:** if `hide_in_fullscreen` is `true`, the
  visualizer steps out of the way. Set it to `false` (the default) to keep it
  visible.
- **Start menu / Search:** the overlay is owned by the taskbar, so it stays
  visible on the taskbar while the Start menu and other shell dashboards are
  open. The chosen coverage mode is preserved while they are open.
- **If it ever crashes:** check `%APPDATA%\TaskbarVisualizer\crash.txt`; the
  app records panic and native exception details there.

## Limitations

- Designed for the Windows 11 bottom taskbar. Auto-hidden taskbars are not
  supported.
- Audio played in WASAPI exclusive mode, or protected by DRM, may not be
  captured. Per-app capture requires Windows 10 2004+ (all Windows 11 builds are
  fine) and may be blocked for protected games.
- The masked icon group is estimated from the Start button and notification
  area; unusual taskbar layouts may need `avoid_icons` adjusted.
- The fullscreen visualizer is a normal topmost overlay, so it appears over
  borderless/windowed fullscreen games but not over exclusive fullscreen.

## License

MIT — see [LICENSE](LICENSE).
