# ブラウザ向け電子書籍ライブラリの選び方：fumi、Epub.js、foliate-js、PDF.js

このページは fumi の開発側が書いています。他のライブラリについては、各 README を
2026-12-30 に確認した内容です。最新の状況はそれぞれ確認してください。

| ライブラリ | 用途 |
| --- | --- |
| [PDF.js](https://github.com/mozilla/pdf.js) | PDF 専用。Web 標準で作られた、Mozilla が支援するビューア。 |
| [Epub.js](https://github.com/futurepress/epub.js) | JavaScript による EPUB の表示、ページ分割、状態保存。BSD ライセンス。 |
| [foliate-js](https://github.com/johnfactotum/foliate-js) | 純 JavaScript のモジュール構成：EPUB、MOBI、KF8、FB2、CBZ、実験的な PDF（PDF.js が必要）。README によると API は未安定で、リリースはまだありません。 |
| [fumi](https://github.com/kent-tokyo/fumi) | 多形式（EPUB、PDF、DjVu、コミック、MOBI、FB2、Office 文書、青空文庫など）を 1 つの Web コンポーネントで扱います。pure Rust + WebAssembly、CJK 組版。MIT / Apache-2.0。開発初期で API は変わります。 |

## PDF.js が向く場合

PDF だけを表示し、Mozilla の PDF ビューアを使いたいとき。

## Epub.js や foliate-js が向く場合

それらが挙げる形式で足り、WASM のビルドなしで読んで直せる純 JavaScript が欲しいとき。

## fumi が向く場合

多くの形式を読書 UI つきの 1 要素で扱いたいとき。日本語・中国語・韓国語の本
（縦書き、ルビ、レガシー文字コード、青空文庫）を扱うとき。
