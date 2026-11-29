# fumi

A fast, embeddable e-book and comic reader for any language. Alongside
ordinary horizontal, left-to-right books, it handles vertical writing, ruby
annotations, right-to-left page progression and two-page spreads, so
Japanese, Chinese and other CJK books and manga display correctly too.

> Status: early development (M0/M1). APIs will change.

## Goals

- **Formats**: EPUB 2/3 (reflowable and fixed layout), CBZ and image folders,
  PDF (via [harumi](https://github.com/kent-tokyo/harumi)), and Aozora Bunko
  (青空文庫) text/XHTML.
- **Layout**: follows each book's own writing mode and page direction:
  horizontal or vertical text, left- or right-bound, single pages or spreads.
- **Speed first**: all parsing and conversion in Rust, compiled to native or
  WebAssembly and run off the main thread; the UI is a thin, framework-free
  web component.
- **Embeddable**: drop it into any web page from a CDN.

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader/dist/fumi.js"></script>
<fumi-reader src="/books/sample.epub"></fumi-reader>
```

## Workspace

| Crate / package | Role |
| --- | --- |
| [`fumi-core`](crates/fumi-core) | Shared types: page progression, writing mode, natural ordering |
| [`fumi-aozora`](crates/fumi-aozora) | Aozora Bunko notation to ruby-annotated XHTML |
| [`fumi-epub`](crates/fumi-epub) | EPUB container, OPF, spine and navigation |
| [`fumi-comic`](crates/fumi-comic) | CBZ / image folders, page order, spreads |
| [`fumi-wasm`](crates/fumi-wasm) | WebAssembly bindings |
| [`packages/fumi-reader`](packages/fumi-reader) | `<fumi-reader>` web component (npm: `fumi-reader`) |

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo bench -p fumi-core
cargo build -p fumi-wasm --target wasm32-unknown-unknown --release
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
