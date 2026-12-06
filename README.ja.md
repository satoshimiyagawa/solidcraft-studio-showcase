# Studio Showcase

作ったモデルを、ショーケースみたいに回転させよう！ 演出と照明を選んでRunするだけで、SolidCraft内から短いループアニメーションを作成できます。

[English](README.md)

![Studio Showcase 紹介イメージ](docs/cover.png)

※カバーはイメージ画像です。実際の出力・画面は以下をご覧ください。

![実際のGIF出力](docs/showcase.gif)

![実際のSolidCraft画面](docs/screenshot.webp)

**v0.3.0**。SolidCraftデスクトップ版0.55.0を基準に開発。新しいホストの互換性は未検証です。

## 主な仕様

| 項目 | 仕様 |
|---|---|
| PNG | HD 1280×720 |
| 新規アニメーション | 4～48枚・1～24fps（CPU） |
| GIF | 最大1MiB、指定解像度以下で容量に応じ自動調整 |
| カメラ演出 | Hero Spin / Dramatic Reveal / Zoom Spin / Catalog Turn / Tilt Spin / Swing View |
| 照明カラー | Neutral / Warm / Cool / Neon Pulse / Warm Cool Sweep / Red & Blue / Purple & Gold |
| 展示台 | 標準・薄型・高型・円形風・床のみ・なし |
| 静止画 | CPU / GPU（GPUは試験機能） |

## 使い方

1. Preferences → Plugins → Install plugin… からビルド済みの `studio-showcase-0.3.0.zip` をインストールし、出力フォルダの読み書きとプラグイン固有の実行予算を確認・承認します。専用の空フォルダを推奨します。グローバル設定変更は不要です。
2. モデルを開き、Studio Showcase（`render-showcase`）を起動します。1つのフォームの Mode で Animation / Still image / Resume paused run / Rebuild GIF を選択します。
3. Animation の基本設定は演出・照明カラー・展示台・フレーム数・FPS・出力形式です。詳細設定をOFFにした場合は Three Point、Auto、暗い背景、High、Balanced が適用されます。Advanced settings をONにすると詳細設定を表示します。
4. `showcase_...` フォルダのPNG連番と `showcase.gif` を確認します。48枚・16fpsは3秒です。静止画は Still image を選択し、CPU（初期値）またはGPU（試験機能）を選びます。
5. 一時停止時は同じ変更していないモデルで Resume paused run を選択し、`status.json` の `resume_folder` を入力します。GIFだけの再生成は Rebuild GIF を選び、既存フォルダ名を指定します。再生FPSの上書きは1～24で、0は元の値を使います。元のPNG/GIFは保持し、`reencoded.gif` と `animation_log.json` を生成します（再実行時は上書きする場合があります）。

旧3コマンドは個別の起動項目から削除しました。スクリプトは `render-showcase` の `mode` を指定する方式に変更してください。v0.2.2を含む旧版チェックポイントは引き続き利用できます。

## 注意事項

- GIFの1MiB制限のため、最大サイズを指定しても実際は小さくなる場合があります。フレームの間引きはしません。GIF変換に用いる各PNGもSDK読み込み上限1MiB以内である必要があります。
- Balanced/Resolutionは容量超過時に減色後の微小な色変化を抑えるため、段差や動きの違和感が出る場合があります。Colorはこの追加処理を行いません。
- 複雑なモデルや48枚の生成は手動再開が必要な場合があります。強制停止時は最新のチェックポイントが保存されない場合があります。
- 円形風展示台は矩形パネルの段付き近似です。CAD形状・材質は変更しません。
- APNG・MP4・FHD・4Kの新規出力はサポート対象外です。
- フォームとプラグインのメッセージは英語です。
- GIF再生成のFPSは1～24で指定できます。0を指定すると元の実行時のFPSを使います。

## ソースからのビルド

Rust/Cargo、rustup、wasm-tools、SolidCraft CLI 0.55.0を用意し、PowerShellで実行します。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

生成されたインストールZIPを使用してください。公開手順・検証条件は `PUBLISH.md` を参照してください。

アンインストールは Preferences → Plugins の Remove から行います。出力フォルダーはプラグインのインストール先と別です。

強制停止時にチェックポイントへ未記録のPNGが残る場合があります。再開時は未記録のフレームを再生成し、同名PNGがあれば `frame_####_recovered_N.png` に保存します。GIF再生成ではチェックポイントに記録されたPNGを使います。初回バッチでチェックポイントが保存される前に停止した場合は新規生成を開始してください。
