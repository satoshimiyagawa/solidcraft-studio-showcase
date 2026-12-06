# Studio Showcase v0.3.0 公開前チェック

対象ホストは SolidCraft desktop 0.55.0。現在の正式版候補は英語UIの1パッケージです。公開済みのv0.2.2は [GitHubのプレリリース](https://github.com/satoshimiyagawa/solidcraft-studio-showcase/releases/tag/v0.2.2) から取得できます。

## 確認済み

- [x] Cargo、プラグイン、WorkshopのバージョンとZIP名を一致させる。
- [x] 公式SDKの v0.55.0 を使用。WASMとライセンス通知を同梱したZIPを SolidCraft CLI 0.55.0 で検査し、SHA-256を出力する。
- [x] Rust 42件、既存Python参照チェック6本。v0.2.2の互換判定、復旧時の同名ファイル回避、GIFの48フレーム・24 FPS、破損PNGのファイル名表示を含む。
- [x] 英語UIで起動ボタン1個・フォーム1枚・4モードを維持する。日英の使い方を更新済み。

## デスクトップで確認

ユーザーからv0.3.0実機検証完了の報告あり。各ケースのログはこの公開準備作業では独立検証していない。以下は検証条件の記録。

| 項目 | 合格条件 |
|---|---|
| 新規／更新／削除 | 確認済みZIPを SolidCraft 0.55.0 に新規インストールし、v0.2.2から上書き更新できる。削除後も生成済みファイルを保持する。 |
| Animation | 通常CAD・メッシュ・中規模アセンブリでHD PNGを出力。48フレーム・24 FPSのケースで全48枚、GIFの再生時間約2秒、容量1 MiB以内を確認する。 |
| Still image | CPUの既定設定とGPUの試験機能で1280×720のPNGを確認する。GPUが上限に達した場合に代替設定の案内が読める。 |
| Resume | v0.2.2からの更新を含め、通常の一時停止と、チェックポイント保存後の強制停止を個別に検証。フレーム番号の欠番や再生時の重複がなく、元ファイルの上書きがない。 |
| Rebuild GIF | 保存済みのPNGから元GIFと別名で再生成する。欠落・破損・容量超過で該当ファイルが分かる。復旧名のフレームを使う。 |
| セーフティと負荷 | キャンセル、出力先権限の拒否、出力失敗を確認する。CADデータとグローバル設定への影響、前処理・PNG生成・GIF生成の時間、ピークメモリを記録する。 |
| UI | 英語で4モード・Advancedの表示が切り替わり、文字切れがなく、PNGのみのときにGIF設定が隠れる。 |

CLIに画像ホストがないため、CADモデルを使った出力と強制停止の回帰はデスクトップで確認する。SDKではプラグインの失敗時に一時保存されたチェックポイントが公開されない場合がある。初回バッチのチェックポイントが残らない実行では新しい実行フォルダーから開始する。

## 公開物と承認

- [ ] MITの権利者表記 `Studio Showcase contributors` を確定する。バンドルされた通知は依存ライブラリとSDKの対応を確認済みのv0.2.2配布物から引き継ぎ、Cargo.lockの依存関係は同一。依存関係を更新する場合は通知も更新して検査する。
- [x] 英語の紹介イメージ `docs/cover.png`、実際の `docs/showcase.gif` と `docs/screenshot.webp` を追加し、Workshopマニフェストへ登録。カバーのUIはイメージ。
- [ ] 公開前に提供画像内のモデル・ファイル名・ロゴ等の公開可否を確認する。専用プラグインアイコンは任意の改善として保留（検証済みWASM/マニフェストは変更しない）。
- [ ] 確認済みのソースと配布ZIPを `satoshimiyagawa/solidcraft-studio-showcase` の正式タグ `v0.3.0` に対応付ける。承認後に正式リリースし、公開ファイルのSHA-256を照合する。
- [ ] Workshopで登録チェックを実行し、登録とインストールを確認する。Workshopマニフェストの `package` は英語の `studio-showcase-0.3.0.zip` 1点。

[SolidCraft公式プラグインガイド](https://docs.solidcraft.io/dev/plugins.html) · [Workshopのマニフェスト仕様](https://github.com/tangency-labs/workshop-docs/blob/main/docs/manifest.md)
