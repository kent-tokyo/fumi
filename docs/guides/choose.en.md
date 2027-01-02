# Choosing a browser e-book library: fumi, Epub.js, foliate-js, PDF.js

This page is written by the fumi project. The notes about other libraries come
from their own READMEs, read on 2026-12-30; check those for the current state.

| Library | What it is for |
| --- | --- |
| [PDF.js](https://github.com/mozilla/pdf.js) | PDF only. Mozilla-supported viewer built with web standards. |
| [Epub.js](https://github.com/futurepress/epub.js) | EPUB rendering, pagination and persistence in JavaScript. BSD license. |
| [foliate-js](https://github.com/johnfactotum/foliate-js) | Pure JavaScript, modular: EPUB, MOBI, KF8, FB2, CBZ, experimental PDF (with PDF.js). Its README says the API is not stable and there is no release yet. |
| [fumi](https://github.com/kent-tokyo/fumi) | One web component for many formats (EPUB, PDF, DjVu, comics, MOBI, FB2, Office documents, Aozora Bunko and more), pure Rust compiled to WebAssembly, CJK typography. MIT or Apache-2.0. Early development: APIs change. |

## Pick PDF.js when

You only show PDF files and want Mozilla's PDF viewer.

## Pick Epub.js or foliate-js when

You only need the formats they list and prefer a pure JavaScript library that
you can read and change without a WASM build.

## Pick fumi when

You want one element for many formats with a built-in reading UI, or your books
are Japanese, Chinese or Korean (vertical writing, ruby, legacy encodings,
Aozora Bunko).
