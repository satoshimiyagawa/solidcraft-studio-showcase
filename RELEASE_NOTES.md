# Studio Showcase v0.2.2 — development build

Create short looping showcases of CAD models with independent camera and colored studio lighting. Generate HD PNG sequences and adaptive GIFs, with up to 48 rendered frames at 24 FPS. Six motion presets, seven lighting colors, and render-only stages. No external renderer or changes to global SolidCraft preferences are required. GIF output adapts to the SDK's 1 MiB file limit, so full-size GIFs are not guaranteed. Large jobs may require manual resume. GPU is experimental and still-image only. Developed for SolidCraft desktop 0.55.0.

One launch entry and one conditional form for Animation, Still image, Resume and Rebuild GIF; Advanced settings are optional.

## 日本語

SolidCraftのモデルを短いループアニメーションとして紹介するプラグイン。6種類のカメラ演出と7種類の照明カラーを自由に組み合わせ、HD PNG連番とGIFを生成できます。最大48フレーム・24fps。GIFはSDKの1MiB制限に応じて解像度・色数を調整します。重い処理は手動再開が必要な場合があります。GPUは静止画用の試験機能です。

起動項目は1つに集約し、同一フォームで生成・再開・GIF再生成を切り替えます。

## v0.2.2 changes

- English, Japanese and Simplified Chinese builds share the single native form.
- The selected build localizes plugin validation errors and user-facing progress. Render failures summarize the native error instead of dumping the job response.
- Frame diagnostics remain in the JSON report. New explicit GIF rebuild FPS overrides are limited to 24. A value of 0 preserves the original timing.
- Earlier checkpoints, including v0.2.1, keep their original rendering recipe.

## Release gate

This is draft copy, not a statement that 0.2.2 has passed the host tests. Finalize after completing `PUBLISH.md`. No GitHub or Workshop publication performed.
