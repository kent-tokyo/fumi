# fumi：縦書き・ルビに強い、埋め込み型の電子書籍・コミックリーダー

[English](README.md) · 日本語 · [简体中文](README.zh-Hans.md) · [繁體中文](README.zh-Hant.md) · [한국어](README.ko.md)

fumi（npm パッケージ名は fumi-reader）は、自分のサイトに本を表示したい開発者向けのオープンソース Web コンポーネントです。HTML タグ 1 つで EPUB、PDF、コミックなどを開けます。解析は pure Rust のコードを WebAssembly にしてブラウザ内で行うため、サーバー側の変換は不要です。

[動くデモ](https://kent-tokyo.github.io/fumi/demo.html) · [API ドキュメント（英語）](packages/fumi-reader/README.md) · [npm](https://www.npmjs.com/package/fumi-reader) · [Web](https://kent-tokyo.github.io/fumi/ja.html)

## 使い方

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.12/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub" controls style="height: 80vh"></fumi-reader>
```

```sh
npm install fumi-reader
```

## 特徴

- 縦書き、縦中横、傍点
- ルビ（ふりがな）
- 右綴じと見開き表示（漫画向け）
- Shift_JIS、EUC-JP、GB18030、Big5、EUC-KR などの文字コード
- 青空文庫のテキストと ZIP
- 検索、しおり、ハイライト、メモ、読み上げ、テーマ、OPDS カタログ
- フレームワーク不要、TypeScript の型定義つき
- pure Rust：解析・変換・描画の処理は、依存ライブラリまで含めてすべて Rust。C / C++ は使っていません
- コアの WebAssembly は gzip で 172 KB 未満。ほかの形式は必要なときだけ読み込み
- textBlocks() で本の全文テキストを取り出せます（検索や言語モデル向け）
- Vite や webpack 5 でのバンドルに対応

## 対応形式

EPUB 2/3, PDF, DjVu, CBZ, CBR, CB7, CBT, LZH, MOBI, AZW3, AZW4, FB2, TXT, HTML, MHTML, Markdown, DOC, DOCX, ODT, FODT, RTF, HWP, HWPX, CHM, UMD, PalmDOC, TCR, Aozora Bunko

## できないこと

- DRM がかかった本（Adobe DRM、LCP、Kindle の DRM など）は開けません。
- 本を表示する部品です。蔵書管理や編集の機能はありません。
- ブラウザで動きます。サーバーサイドレンダリングではなくクライアント側で読み込んでください。
- PDF に埋め込まれていないフォントの文字は、フォントを指定しないと表示されません。

## ガイド

- [Web アプリに EPUB / PDF ビューアを組み込む（HTML、Vite、React、Vue）](docs/guides/embed.ja.md)
- [ルビつきの縦書きを表示する（EPUB・青空文庫）](docs/guides/japanese.ja.md)
- [CBZ・漫画の Web ビューア（CBR、CB7 も対応）](docs/guides/comics.ja.md)
- [ブラウザで EPUB や PDF などの本文テキストを取り出す](docs/guides/extract-text.ja.md)
- [ブラウザ向け電子書籍ライブラリの選び方：fumi、Epub.js、foliate-js、PDF.js](docs/guides/choose.ja.md)

## FAQ

### Web ページに EPUB を表示するには？

fumi-reader.js をモジュールとして読み込み、高さを指定した `<fumi-reader src="book.epub" controls></fumi-reader>` を置きます。上の「使い方」がそのまま動く例です。

### ルビつきの縦書きを表示できますか？

できます。本の指定に従い、`writing-mode="vertical"` で縦書きを強制することもできます。

### 青空文庫のファイルは読めますか？

読めます。配布されている ZIP、テキスト、XHTML に対応しています。

### React や Vue で使えますか？

標準のカスタム要素なので、HTML 要素が使える環境で使えます。open() などは要素の参照から呼び出します。

### 選んだファイルはアップロードされますか？

されません。ブラウザ内で読み込みます。

### ライセンスは？

MIT と Apache-2.0 のどちらかを選べます。
