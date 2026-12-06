# Studio Showcase

Give your model a spin! Turn your CAD creations into little rotating showcases, right inside SolidCraft. Pick a motion, choose your lighting, and hit Run.

![Studio Showcase promotional illustration](docs/cover.png)

*Promotional illustration; the depicted UI is illustrative. See the actual output and UI below.*

![Actual looping GIF output](docs/showcase.gif)

![Actual SolidCraft screenshot](docs/screenshot.webp)

*Actual desktop capture; host labels may reflect the host language.*

[日本語](README.ja.md) · [Changelog](CHANGELOG.md)

**Version 0.3.0.** Developed against SolidCraft desktop 0.55.0; newer host versions are not yet qualified. This is an independent community plugin, not an official SolidCraft product.

## Features

- HD (1280 × 720) PNG sequences; 4–48 rendered frames and 1–24 FPS for new sequences.
- Six camera/motion presets: Hero Spin, Dramatic Reveal, Zoom Spin, Catalog Turn, Tilt Spin, Swing View.
- Seven independent lighting colors: Neutral, Warm, Cool, Neon Pulse, Warm Cool Sweep, Red & Blue, Purple & Gold.
- Three CPU light rigs, six display-stage options (including no stage), automatic CPU resource-profile selection.
- Adaptive GIF export: selectable maximum size and compression priority, preserving every frame; actual resolution may be lower.
- Resume unfinished sequences and rebuild a GIF from existing PNGs without rerendering.
- Optional CPU/GPU still preview; GPU is experimental and not used for sequences.

## Install

In SolidCraft desktop, open Preferences → Plugins → Install plugin… and select the checked release asset `studio-showcase-0.3.0.zip`. Review the requested permissions, including read/write access to a user-selected output folder and the per-package execution budget. Use a dedicated empty output folder. No external renderer or encoder and no change to global plugin settings are required. The plugin has no network permission. The build script downloads SDK files and Rust dependencies during development, not when running the installed plugin.

## Quick start

Open a model and select the single Studio Showcase entry (`render-showcase`). Choose a Mode in the shared form. The default Animation shows only motion, light color, stage, frames, playback FPS and output, with Advanced settings off. CPU Three Point, Auto profile, dark background, High GIF size and Balanced GIF priority are the hidden defaults. Enable Advanced settings to access these controls and camera options. Choose Neon Pulse for animated cyan/magenta lighting. A 48-frame sequence at 16 FPS lasts 3 seconds.

| Mode | Purpose |
|---|---|
| Animation | HD CPU animation, PNG sequence with optional GIF |
| Still image | Single HD PNG, CPU by default or experimental GPU |
| Resume paused run | Continue using the run folder name and the same unchanged model |
| Rebuild GIF | Encode from all existing PNG frames; FPS 0 preserves original speed; explicit overrides use 1–24 FPS |

All modes use the same native Run button. Resume/rebuild still require the existing run folder name. The old three standalone command IDs are no longer exposed; scripts must use `render-showcase` with `mode` (`animation`, `still`, `resume`, `rebuild`). For rebuild use `rebuild_fps`; for still advanced zoom use `still_zoom_percent`. Earlier checkpoints, including v0.2.2, remain supported.

Output is stored under the approved exports folder in a timestamped run folder. `frame_0000.png` etc. are masters; `showcase.gif` is the animation. `status.json`, `checkpoint.json`, `request.json` and `render_log.json` describe the run. A rebuild writes `reencoded.gif` and `animation_log.json` (repeated rebuilds can replace these two files), leaving the original PNGs and GIF intact.

## Known limits

- GIF is capped at 1 MiB by SDK file I/O. Maximum size is an upper bound, not a guarantee. A 48-frame colorful or zooming scene may shrink considerably. Each source PNG must also fit the 1 MiB SDK read limit for GIF conversion. PNG export itself can exceed that limit.
- GIF uses indexed colors. Balanced/Resolution may additionally hold nearby colors across frames (up to 4/8 RGB levels relative to the quantized frame); this may introduce banding or sticking. Color avoids temporal approximation, but still uses indexed color and may downscale.
- Long or complex jobs may need manual resume. If GIF fails after all PNGs are saved, choose Rebuild GIF with a lower maximum edge. Forced cancellation can leave PNG files ahead of the saved checkpoint. Resume re-renders unrecorded frames into a free filename, using `frame_####_recovered_N.png` if the usual filename exists. Rebuild GIF follows the filenames recorded in the checkpoint. If the first batch was interrupted before any checkpoint was saved, start a new run and keep the previous PNGs.
- The renderer's scene/available-memory admission remains authoritative; Auto selects a resource profile but does not guarantee large-model completion.
- Round Style is a stepped rectangle-panel approximation, not a true cylinder. Render-only stages do not change CAD geometry or material assignments. No FHD, 4K, MP4 or APNG in the supported new-run UI.
- The form and plugin messages use English. Japanese documentation is available.

## Build from source (Windows PowerShell 5.1)

Install Rust/Cargo, rustup, wasm-tools and SolidCraft CLI **0.55.0**, then run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

The script downloads the pinned SDK WIT, builds the component, validates it, runs the official CLI package check and creates `studio-showcase-0.3.0.zip`. A local SDK checkout can be specified with `-SolidCraftSource`. Keep the supplied Cargo.lock when rebuilding; verify the exact ZIP as described in `PUBLISH.md`. Do not upload this source archive as the install asset.

To uninstall, use Remove in Preferences → Plugins. Export folders are separate from the plugin installation.

## License

MIT, subject to final copyright-holder confirmation before publication. Third-party dependency notices must be reviewed against the resolved Cargo.lock before distributing the binary. See `PUBLISH.md`.
