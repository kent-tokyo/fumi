# ルビつきの縦書きを表示する（EPUB・青空文庫）

fumi は本が指定する組み方向とページ方向に従うので、縦書き・右綴じの本は設定なしで
表示できます。ルビ、縦中横、傍点に対応しています。

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/neko.zip" controls ui-lang="ja" style="height: 80vh"></fumi-reader>
```

## 青空文庫のファイル

配布されている `.zip`（挿絵つき）と `.txt`（UTF-8 / Shift_JIS）をそのまま開けます。
ルビ、傍点、見出し、返り点などの注記は実際のマークアップに変換されます。

## 本の指定を上書きする

- `writing-mode="vertical"` / `"horizontal"`：組み方向
- `direction="rtl"` / `"ltr"`：ページ方向
- `font-family="serif"`（明朝）/ `"sans-serif"`（ゴシック）

## 検索・コピー・読み上げ

検索とコピーではルビの読みを除きます。読み上げではルビの読みで発音します。

[デモで試す](https://kent-tokyo.github.io/fumi/demo.html)
