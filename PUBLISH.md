# Studio Showcase 公開前チェック / Release checklist

Status: **not published**. Development build is v0.2.2. The planned public version is v0.3.0, subject to final validation and approval. The version uses a numeric tag because Workshop requires a stable semantic version.

## v0.2.2 残作業

| 区分 | 完了 | 残作業 |
|---|---|---|
| P1 | 3言語のビルド、主要メッセージ・ログの整理、未使用フィールド確認、38件のRustテストと6本のPythonチェック | 最終コードレビュー、性能・メモリの計測、異常終了・キャンセル時の確認、依存ライセンスとMIT権利者の確認、4モードのデスクトップ回帰 |
| P2 | 統合UI・言語別ビルド・既知の制限を日英READMEに反映 | アイコン、カバー、紹介GIF、スクリーンショット、デスクトップでのインストール・アンインストール確認 |
| P3 | v0.2.2の言語別ZIPと公式CLI検証 | v0.3.0の確定、正式ビルドと配布ZIP、GitHubリポジトリとRelease、Workshop登録、公開後のインストール・動作確認 |

0.55.0のCLIでは3言語のZIPを検証し、日本語の再開と簡体中文のGIF再生成で、チェックポイント欠落時の表示を確認済み。Animation／Still imageはレンダリングの事前確認まで到達し、CLIに画像ホストがないため出力できなかった。出力、旧チェックポイントからの再開、統合フォームの見た目はデスクトップ版で確認する。

## 1. Source and license

- [ ] Confirm the repository owner and final copyright notice in LICENSE (provisional: Studio Showcase contributors). Existing Cargo metadata specified MIT. No license decision for another project is assumed here.
- [ ] Confirm rights to distribute the SDK-derived WIT and dependencies. Commit the supplied Cargo.lock; review resolved direct and transitive licenses and include all required notices with the distributed binary. Do not publish if attribution is incomplete.
- [ ] Confirm no customer models, machine-specific paths, output logs, credentials or secrets in the repository. Commit source, README files, LICENSE, CHANGELOG, Workshop manifest and any cover before tagging. Generated output folders and installation ZIPs are ignored. Review the staged diff.

## 2. Build and verification (Windows PowerShell 5.1)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
solidcraft-cli --plugin-limits .\plugin-limits.json plugin check .\studio-showcase-0.2.2.zip --json
Get-FileHash .\studio-showcase-0.2.2.zip -Algorithm SHA256
```

- [ ] Both build and archive check succeed; record Rust, wasm-tools and CLI versions and SHA256. Install the exact checked archive on SolidCraft 0.55.0. Confirm per-package permission approval with a dedicated exports folder. Check actual release ZIP after adding any required notices.
- [ ] Test 0.56.0 separately before advertising compatibility with that version; retain 0.55.0 as the minimum only if validated.
- [ ] Smoke tests: 24 frames / 8 FPS / Hero Spin + Neutral; 48 frames / 16 FPS; 48 frames / 24 FPS / Tilt Spin + Neon Pulse. Confirm PNG dimensions, complete frame count and GIF playback (actual GIF dimensions may vary). Verify all motion and color choices, stages, a mesh and a medium assembly.
- [ ] Resume normally paused v0.2.1 and v0.1.7 runs; verify no repeated/skipped frame and same recipe. Test rebuild with Color and Resolution. Check warnings for incomplete GIF encoding, large PNG and cancellation. Confirm original model unchanged and no global preference changes.
- [ ] Record test results in release notes. The included Python checks only validate independent reference calculations and metadata, not compiled Rust or the host.

- [ ] Verify the Japanese and Simplified Chinese forms in the desktop app, including field text, font rendering and language replacement.
- [ ] Confirm exactly one entry and correct conditional fields for all four modes; Advanced settings off/on; GPU only in Still image; PNG-only hides GIF settings. Test Resume and Rebuild using the unified form.

## 3. GitHub

Suggested repository name: `solidcraft-studio-showcase`. Owner is not yet specified; no remote repository was created by this preparation. Create a public repository and push the contents of this source directory at its root (not the enclosing directory). Optionally add `updates.github` with the exact owner/repo after confirming it and validating the resulting package. Never invent the owner or add it after building the binary without rebuilding/checking.

After confirming the above, tag the tested release commit `v0.3.0` and create a stable GitHub release (not prerelease). Attach the selected public language build as `studio-showcase-0.3.0.zip`. Decide how to distribute additional language builds before publishing. GitHub's automatically generated source archives are separate. Confirm the listed digest and test Install from URL.

## 4. Workshop

- [ ] Add a rights-cleared actual output/cover image (recommended 1200×900 or larger, 4:3) at `docs/cover.png`. Add `{ "path": "docs/cover.png", "role": "image" }` to `files` in `solidcraft-workshop.json` **before tagging**. No image entry has been added until the real image exists; Workshop permits a plugin without an image but it has no cover. The cover is optional for technical listing, recommended for release.
- [ ] Confirm the root `solidcraft-workshop.json` version, licence, permissions and release asset match the package. On https://workshop.solidcraft.io/publish sign in as the repository owner/admin, choose List from GitHub, enter owner/repo and use Check repository. Only list after checks pass.
- [ ] Verify the listing, cover, installation and actual output examples.

Official references: https://github.com/tangency-labs/workshop-docs/blob/main/docs/manifest.md and https://docs.solidcraft.io/dev/plugins.html .
