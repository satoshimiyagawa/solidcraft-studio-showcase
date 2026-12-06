# Changelog

## 0.3.0 (release candidate)
- Ship one English plugin build and retain the English and Japanese guides.
- Keep v0.2.2 checkpoints resumable. Resume re-renders unrecorded frames without replacing existing exports.
- Report GIF failures in the completion message and identify missing, invalid, or oversized PNG inputs.
- Bundle the license and dependency notices and validate the install ZIP in the build script.

## 0.2.2 (development build)
- Build the same unified form in English, Japanese or Simplified Chinese.
- Localize plugin validation and progress, clarify errors and reduce per-frame log noise.
- Limit explicit GIF rebuild speed to 24 FPS. FPS 0 preserves the source timing of legacy runs.
- Preserve the v0.2.1 checkpoint recipe and remove an unused GIF decode field.

## 0.2.1 (UI release candidate, not published)
- One native entry and conditional form; four modes with optional advanced settings.
- Still image defaults to CPU Three Point; GPU remains optional.
- Prior checkpoints supported, old standalone entry IDs retired. Rendering and GIF encoder unchanged.

## 0.2.0 (release candidate, not published)
- Release packaging and bilingual documentation.
- Preserve v0.1.7 rendering and GIF behavior; accept v0.1.7 unfinished checkpoints.
- Add Workshop listing metadata and release checklist.

# Studio Showcase v0.1.7 – Independent Lighting & Temporal GIF

SolidCraft v0.55.0, HD (1280×720) fixed-studio motion. No model geometry/material edits, external renderer/encoder, or global preference changes. Existing per-plugin fuel and exports-folder approval still applies.

## Changes from v0.1.6
- Motion effect and Lighting color are now independent for CPU sequences: six motions × seven lighting colors (Neutral, Warm, Cool, Neon Pulse, Warm Cool Sweep, Red & Blue, Purple & Gold). Neutral preserves the original rig; the two animated colors retain their v0.1.6 curves. Old combined motion IDs are translated for new runs and preserved for old checkpoints. GPU/CPU still previews retain the original options. No CAD geometry or appearance changes.
- GIF compression: after exact 128-entry encoding exceeds the write cap, Balanced tries a temporal hold at RGB tolerance 4, and Resolution at tolerance 8, before lowering the edge. A pixel can retain its previous displayed palette index only if each RGB component differs from the current quantized palette color by at most the tolerance. Compare to the actually displayed frame to prevent accumulated drift. This is additional lossy processing relative to the already quantized frame, not an error bound relative to the original PNG. Color and Compact do not use temporal approximation. First frame is always complete, all frame delays are preserved, no source PNG changes. Possible slight temporal banding or sticking; compare with Color mode. The log includes temporal_rgb_tolerance and held_pixels. Additional retries can consume execution budget; rebuild-animation at a smaller maximum edge if needed.
- The v0.55.0 external file WIT exposes read-file/write-file without append/offset. The chunked storage API writes into the design's plugin storage, not the external output folder. No supported >1 MiB external GIF write path has been established; do not change global settings or CAD documents to bypass it. Per-frame palettes and foreground-weighted quantization are deferred pending regression tests. 960px at 48 frames is a target, not guaranteed.
- Recommended checks: rebuild the previous Neon Pulse PNG sequence using Resolution at High and Maximum; record the actual dimensions, bytes, tolerance and held_pixels. Compare Color at the same FPS. Then generate Tilt Spin + Neon Pulse (48 frames, 24 FPS), and compare with Neutral. Test Red & Blue and Purple & Gold with 4 frames before longer runs. Existing v0.1.6 incomplete checkpoints are accepted.

## Historical v0.1.6 changes
- GIF priority: Balanced (256 then 128 entries per edge), Resolution (256, 128, 64, 32 entries before reducing edge), Color (256 only), Compact (maximum 480 px, 64 or 32 entries). Each table reserves its last entry for transparent deltas; therefore at most 255/127/63/31 opaque colors. Dithering remains optional on short full-palette Balanced/Color attempts. Smaller palettes may introduce banding. No frames are skipped and PNG masters are unchanged. First successful file below 1 MiB wins; resolution is not guaranteed. More retry attempts can consume more guest fuel/time; use rebuild-animation with lower edge or Color if the budget runs out.
- New looping CPU lighting effects Neon Pulse (cyan/magenta) and Warm Cool Sweep (amber/blue). Color changes only; light positions and intensities retain the selected CPU rig. Existing six effects remain unchanged. No APNG or MP4.
- Both render-showcase and rebuild-animation accept GIF priority. Logs report gif_priority, palette_table_size, max_opaque_colors, actual dimensions, bytes and attempts. Previous v0.1.5 checkpoints remain accepted; missing priority defaults to Balanced.
- Test existing completed runs using rebuild-animation: High + Resolution, then High + Color. Compare reencoded.gif and animation_log.json after each run (copy them if retaining both comparisons). Test each new effect with 12 and then 48 frames.

## Retained v0.1.5 changes
- Three additional render-only stages: Slim (2.5% of subject extent), Tall (16%), and experimental stepped round-style (31 rectangular panels for normal-sized models, NOT a smooth cylinder). Existing square stage and floor remain unchanged. All stage surfaces are below the model; no engineering geometry is added.
- Two additional motion effects: Tilt Spin (360° rotation, elevation rises by up to 15° and returns, capped at 75°), Swing View (±45° rocking around the starting view). Both loop. Camera framing checks every frame; lighting positions remain independent of the pitch motion.
- Shorter field labels, GIF size hidden for PNG-only output. Command IDs and existing presets/defaults remain stable. Previous v0.1.4 checkpoints can resume with their saved stage/camera/options.
- The user verified 48-frame GIF output in v0.1.4 (720×405, approximately 984 KB) as well as mesh and mid-sized assembly support in earlier builds. New effects/stages remain unverified on the host.
- Release preparation: Japanese quick start and draft Workshop copy in RELEASE_NOTES.md. No repository or Workshop changes have been made.

## Retained v0.1.4 behavior
- Sequences: 4–48 frames (default 24), 1–24 FPS (default 8); CPU Draft, six motions and seven independent lighting colors. 48 frames at 16 FPS gives a 3-second loop; 24 FPS gives 2 seconds. All frames are real renders (no interpolation or frame dropping).
- APNG output and its encoder/UI removed. PNG-only and PNG+GIF remain. Existing APNG files are never deleted. Old incomplete GIF+APNG checkpoints resume as PNG+GIF; old APNG-only checkpoints resume as PNG-only, with an explicit log message. Previously completed runs can rebuild GIF from their PNGs.
- Long sequences (>24 frames): shared adaptive GIF palette sampled from up to 24 evenly distributed frames; encode ALL source frames with non-dithered exact indexed deltas. The reduced palette sampling is not playback frame skipping. This prioritizes spatial resolution and avoids costly dither retries; gradients may exhibit more banding. Up to 24 frames retain the prior dither-first policy. New intermediate fallback edges 720 and 560 px. No guarantee of a particular GIF output size; the 1 MiB SDK limit remains. PNGs always stay HD.
- Per-frame guest fuel/time measurements now inform the next-frame admission decision with 50% extra margin, on top of the existing emergency reserves. Successful normal pause preserves the completed frames; use resume-showcase to continue. Existing adaptive pacing, 900k status poll cap, 5T guest fuel, 128 MiB memory, and host limits unchanged. This is not a new sleep API or autonomous resume. Large scenes and long sequences may require multiple invocations. Logs include guest_fuel_used and guest_time_ms_used for each new frame.
- CPU profile Auto/Compact/Studio/Workstation preserved; the native preflight remains authoritative for geometry, available RAM, and work limits. GPU remains optional for HD stills only. No FHD/4K/MP4.

## Commands
- render-showcase: CPU sequence, optional GIF. Hero Spin, Dramatic Reveal, Zoom Spin, Catalog Turn, Tilt Spin, Swing View; independent Lighting color.
- render-preview: HD still, CPU or experimental GPU.
- resume-showcase: supply the original run folder name and same unchanged model. Uses original frame angles and render recipe, no completed-frame re-render during normal resume. If all PNGs exist and GIF is deferred, resumes encoding only. Forced host termination may not publish staged checkpoint metadata.
- rebuild-animation: supply completed run folder name, GIF maximum edge, priority, and FPS (0=original). Writes reencoded.gif and animation_log.json without changing original PNGs/GIF. If encoding repeatedly pauses, choose a lower maximum edge; no re-render required. Each PNG must fit the SDK's 1 MiB read limit.

## Build (Windows PowerShell 5.1)
Extract into a new directory, then:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

Requires Rust/Cargo, rustup, wasm-tools, and solidcraft-cli 0.55.0 on PATH. Script downloads pinned WIT, builds the WASM component, validates it, runs official plugin check and creates studio-showcase-v0.1.7-install.zip. Keep the previous working package for rollback.

## Verification order
0. Try the three new stages with render-preview (CPU Draft) or a 4-frame Hero Spin. Inspect contact, visible seams, and framing. Test Tilt Spin and Swing View with 12 frames, then 48 frames. Confirm the loop, fixed studio, no clipping, and GIF playback. Regress old Square + Hero Spin; resume a v0.1.4 unfinished run if available.
1. Regression: 24 frames, 8 FPS, Hero Spin, Three Point, CPU Auto, pedestal, Dark, PNG+GIF, High. Compare existing output and ensure no trailing images or missing frames.
2. 36 frames / 12 FPS, same settings, PNG+GIF. If paused, resume with the folder named in status.json.
3. 48 frames / 16 FPS, same settings, PNG+GIF, High. Confirm frame_0000.png through frame_0047.png, 48 GIF frames, 3-second loop, 7.5 degree steps. Inspect render_log.json and status.json for actual GIF dimensions, bytes, dithering, and guest usage. If all PNGs are saved but GIF encoding is deferred, use resume or rebuild-animation (try Standard if needed).
4. Repeat 48 frames on a mesh/assembly and another effect, then 24 FPS if desired. No guarantee of single-invocation completion.
5. Rebuild a previous complete v0.1.3 run; confirm only reencoded.gif is generated, existing APNG untouched.

## Local verification and limits
Independent Python reference checks: tests/check_delta_reference.py, tests/check_high_frame_reference.py, and tests/check_stage_motion_reference.py, tests/check_gif_priority_reference.py, and tests/check_temporal_reference.py. These test reference math and manifest/source invariants, not compiled Rust. Actual Rust/WASM toolchain and SolidCraft are not available in this environment; compilation, official plugin check and new stage/effect output are unverified. Please send status.json, checkpoint.json, render_log.json or compiler output for any failures.

SDK refs: https://github.com/tangency-labs/solidcraft/blob/v0.55.0/docs/plugins.md and https://github.com/tangency-labs/solidcraft/blob/v0.55.0/docs/render-cpu-resource-profiles.md
