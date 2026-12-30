# ブラウザで EPUB や PDF などの本文テキストを取り出す

`reader.textBlocks()` は、開いている本の全文を読む順に返します。検索インデックスの作成や、
言語モデルに渡す文章の用意に使えます。fumi-reader 0.1.12 以降が必要で、ブラウザで動きます
（Node では動きません）。

```js
await reader.open(file);
const passages = [];
for await (const block of reader.textBlocks()) {
  // { section, start, end, text, rect?, table?: { id, row, column } }
  passages.push(block);
}
```

- PDF と DjVu は行単位で、`rect` はページに対する割合です。ほかの形式は段落・見出し・表のセル単位です。
- `text` にはルビの読みを含みません。
- コミックにはテキストがありません。OCR はしないので、テキスト層のないスキャンページからは何も取れません。
- ブロックを保存しておけば、`await reader.goTo(block)` で出典の位置を表示して印を付けられます
  （固定レイアウト EPUB は表示のみ）。
- 本以外のものは取得しません。
