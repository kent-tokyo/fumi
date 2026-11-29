# fumi-core

Core types for the [fumi](https://github.com/kent-tokyo/fumi) e-book and comic reader.

- Page progression and writing mode
- Natural ordering of file names (`p2` before `p10`)
- Zero-copy ZIP reader (stored entries borrowed, exact-size inflate, ZIP64)
- Image sizes from file headers (JPEG, PNG, GIF, WebP, AVIF, BMP) and
  two-page spread pairing
- Content fingerprint for recognising a book, and full-text search with
  case and full-/half-width folding
