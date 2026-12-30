# Extract text from EPUB, PDF and other books in the browser

`reader.textBlocks()` reads the whole open book in reading order, for example
to build a search index or to pass passages to a language model. It needs
fumi-reader 0.1.12 or later and runs in a browser (not in Node).

```js
await reader.open(file);
const passages = [];
for await (const block of reader.textBlocks()) {
  // { section, start, end, text, rect?, table?: { id, row, column } }
  passages.push(block);
}
```

- PDF and DjVu give lines, with `rect` as fractions of the page. Other formats
  give paragraphs, headings and table cells.
- Ruby readings are left out of `text`.
- Comics have no text. There is no OCR, so scanned pages without a text layer
  give nothing.
- Keep a block to show its source later: `await reader.goTo(block)` shows and
  marks it (fixed-layout EPUB pages are shown without a mark).
- Nothing is fetched but the book itself.
