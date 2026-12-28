# fumi

[![CI](https://github.com/kent-tokyo/fumi/actions/workflows/ci.yml/badge.svg)](https://github.com/kent-tokyo/fumi/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/kent-tokyo/fumi/graph/badge.svg)](https://codecov.io/gh/kent-tokyo/fumi)
[![npm](https://img.shields.io/npm/v/fumi-reader)](https://www.npmjs.com/package/fumi-reader)

A fast, embeddable e-book and comic reader for every language, with
**first-class CJK typography**.

fumi reads ordinary horizontal, left-to-right books just as well, but it is
built to get Chinese, Japanese and Korean right, where most readers fall short:

- **Vertical writing** (縦書き / 直排) with correct punctuation, upright
  numerals (縦中横) and emphasis marks (傍点)
- **Ruby** (ルビ / 注音 / 루비) for readings and glosses
- **Right-to-left page progression** and **two-page spreads** for
  right-bound books and manga
- **CJK-aware text handling**: Shift_JIS text, native
  Aozora Bunko (青空文庫) support, and CJK PDFs via
  [harumi](https://github.com/kent-tokyo/harumi)

> Status: early development. EPUB, Aozora Bunko, comics and PDF open in the
> browser today; APIs will change. The web component is on npm as
> [`fumi-reader`](https://www.npmjs.com/package/fumi-reader); the crates are
> not on crates.io yet. Changes are listed in
> [CHANGELOG.md](CHANGELOG.md).

## Goals

- **Formats**: EPUB 2/3 (reflowable and fixed layout), FB2, MOBI / AZW3, CBZ / CBR / CB7 and image folders,
  PDF (via [harumi](https://github.com/kent-tokyo/harumi)), Aozora Bunko
  (青空文庫) text/XHTML, plain text, HTML and Markdown in any language
  (Project Gutenberg texts, Chinese GBK/Big5 novels…), Word (DOC and DOCX),
  OpenDocument (ODT), RTF and Hangul (HWP, HWPX) documents, and older formats: CHM, UMD,
  PalmDOC / zTXT (`.pdb`) and TCR.
- **Layout**: follows each book's own writing mode and page direction:
  horizontal or vertical text, left- or right-bound, single pages or spreads.
- **Speed first**: all parsing and conversion in Rust, compiled to native or
  WebAssembly and run off the main thread; the UI is a thin, framework-free
  web component.
- **Embeddable**: drop it into any web page from a CDN.

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.9/dist/fumi-reader.js"></script>
<fumi-reader src="/books/sample.epub"></fumi-reader>
```

Attributes, the JavaScript API, events, PDF fonts and styling are documented
in the [`fumi-reader` README](packages/fumi-reader/README.md).

## Workspace

| Crate / package | Role |
| --- | --- |
| [`fumi-core`](crates/fumi-core) | Shared types: page progression, writing mode, natural ordering |
| [`fumi-aozora`](crates/fumi-aozora) | Aozora Bunko notation to ruby-annotated XHTML |
| [`fumi-epub`](crates/fumi-epub) | EPUB container, OPF, spine and navigation |
| [`fumi-comic`](crates/fumi-comic) | CBZ / image folders, page order, spreads |
| [`fumi-archive`](crates/fumi-archive) | RAR (CBR) and 7z (CB7) comics, repacked for `fumi-comic` |
| [`fumi-fb2`](crates/fumi-fb2) | FictionBook (FB2) to EPUB 3 |
| [`fumi-mobi`](crates/fumi-mobi) | MOBI / AZW / AZW3 (KF8, DRM-free) to EPUB 3 |
| [`fumi-office`](crates/fumi-office) | Word (DOC, DOCX), OpenDocument (ODT), RTF and Hangul (HWP, HWPX) to EPUB 3 |
| [`fumi-legacy`](crates/fumi-legacy) | CHM and UMD to EPUB 3; PalmDOC / zTXT and TCR text |
| [`fumi-text`](crates/fumi-text) | Plain text (Project Gutenberg, Chinese `.txt`), Markdown and HTML to EPUB 3; language guessing |
| [`fumi-pdf`](crates/fumi-pdf) | PDF page sizes, outline, text with glyph boxes, links and rendering (on harumi) |
| [`fumi-wasm`](crates/fumi-wasm) | WebAssembly bindings |
| [`fumi-pdf-wasm`](crates/fumi-pdf-wasm) | WebAssembly bindings for PDF, loaded only when a PDF is opened |
| [`fumi-archive-wasm`](crates/fumi-archive-wasm) | WebAssembly bindings for CBR / CB7, loaded only when one is opened |
| [`fumi-convert-wasm`](crates/fumi-convert-wasm) | WebAssembly FB2 / MOBI / AZW3 / DOC / DOCX / ODT / RTF / HWP / HWPX to EPUB converters, loaded only when one is opened |
| [`fumi-text-wasm`](crates/fumi-text-wasm) | WebAssembly plain text / Markdown / HTML to EPUB converters, loaded only when one is opened |
| [`fumi-legacy-wasm`](crates/fumi-legacy-wasm) | WebAssembly CHM / UMD / PalmDOC / zTXT / TCR converters, loaded only when one is opened |
| [`packages/fumi-reader`](packages/fumi-reader) | `<fumi-reader>` web component (npm: `fumi-reader`) |

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo bench -p fumi-core
cargo build -p fumi-wasm -p fumi-pdf-wasm --target wasm32-unknown-unknown --release

# Web component: build dist/ (needs wasm-bindgen-cli matching Cargo.lock),
# then run the browser tests against generated fixtures.
packages/fumi-reader/scripts/build.sh
python3 packages/fumi-reader/test/make_fixtures.py
node packages/fumi-reader/test/e2e.mjs
```

Serve `packages/fumi-reader/` over HTTP and open `demo/index.html` to try a
book (`demo/index.html?src=URL` opens one directly).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a security problem, see
[SECURITY.md](SECURITY.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
