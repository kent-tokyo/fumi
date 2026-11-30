# fumi-legacy

Older e-book formats for the fumi reader, still common among free and
public-domain books (especially Chinese ones):

- **CHM** (Microsoft Compiled HTML Help, `.chm`): the pages in the order of
  the table of contents (`.hhc`), which becomes the book's contents, with
  their images and styles; LZX-compressed archives are decompressed with
  [`lzxd`](https://crates.io/crates/lzxd). Pages in legacy encodings (GBK,
  Big5, Shift_JIS…, from their `<meta>` or the archive's language) are
  decoded by a function the caller provides.
- **UMD** (`.umd`, a Chinese mobile e-book format): title, author, chapters
  and cover.
- **PalmDOC** (`TEXtREAd`) and **zTXT** (Weasel Reader) `.pdb`, and **TCR**
  (Psion): extracted as plain text, for [`fumi-text`](../fumi-text).

Part of [fumi](https://github.com/kent-tokyo/fumi).
