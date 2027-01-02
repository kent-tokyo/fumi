# Changelog

All notable changes to fumi are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
aims to follow [Semantic Versioning](https://semver.org/) once released.

The `fumi-reader` npm package is versioned on its own (tags
`fumi-reader-vX.Y.Z`). Nothing has been published to crates.io yet; every
crate is at `0.0.1` in the repository.

## [Unreleased]

### Changed

- harumi 1.37.1, quick-xml 0.43 and delharc 0.6.3. In PDFs, words in justified
  or letter-spaced lines are no longer split, text in GBK, Symbol and Type 3
  fonts is read correctly, and hostile images can no longer force huge
  allocations.

## [fumi-reader 0.1.13] - 2027-01-02

### Added

- Guides (embedding, Japanese vertical text, comics, text extraction, choosing a
  library) in English and Japanese; the site also has the API page and
  `llms-full.txt`.

### Changed

- The text processing that was still JavaScript is now Rust: detecting a
  text's encoding, Aozora Bunko 外字 and accent notes, the standard form of
  prefixed EPUB CSS, and `fumi-panels.json`. The `fumi-core`, `fumi-aozora` and
  `fumi-epub` crates offer them to native code too. The core module's budget
  goes from 152 KB to 172 KB gzipped; the characters for 外字 are in a module
  of their own, `fumi_gaiji_wasm`, loaded only for a text that needs it.
- harumi 1.33.4 and sevenz-rust2 0.30. PDFs whose CJK fonts use predefined
  Unicode CMaps without `/ToUnicode` map to the right glyphs and text, more
  text is found in others, and crafted PDFs can no longer exhaust memory. The
  budget for the PDF module is now 1.6 MB gzipped (it is about 1.59 MB, up
  from 1.27 MB, mostly for a new CJK table). It is still loaded only when a PDF is opened.

### Fixed

- DOCX: a content control after a list no longer moves ahead of the list.

## [fumi-reader 0.1.12] - 2026-12-29

### Fixed

- Built into an app with a bundler (Vite, webpack), the worker and its WASM
  files are now part of the build. They were missing, and `open()` never
  settled. Vite 7 and earlier need `worker: { format: "es" }`.
- `open()` rejects, and fires `fumi-error`, when the worker or a WASM file
  cannot be loaded, or the page's Content-Security-Policy blocks the book's
  frame.

### Added

- `reader.textBlocks()` reads the text of the whole book in reading order, as
  lines (PDF, DjVu) or paragraphs, headings and table cells (everything else),
  without ruby readings. Table cells come with their table, row and column, PDF
  and DjVu lines with their box. `reader.goTo(block)` shows and marks a block
  (not in fixed-layout EPUB pages, which are only shown). Nothing is fetched
  but the book itself. Comics have no text.

## [fumi-reader 0.1.11] - 2026-12-28

### Added

- CBT (tar) and LZH comics, saved web pages (MHTML), flat OpenDocument
  (`.fodt`) and Kindle Print Replica (AZW4) books.
- DjVu scans, shown like a PDF: outline, search, selection, highlights and
  links from the text layer. The DjVu module is fetched only when one is
  opened.
- Word 97-2003 (`.doc`) and Hangul (`.hwp` 5.0, `.hwpx`) documents, converted
  to EPUB by the module fetched for other documents. Headings, formatting,
  tables, pictures, footnotes and page breaks are kept.

## [fumi-reader 0.1.10] - 2026-12-28

### Added

- A public site with descriptions in English, Japanese, Chinese and Korean and
  a live demo (https://kent-tokyo.github.io/fumi/), translated READMEs,
  `llms.txt` (also in the npm package), `AGENTS.md` and `context7.json`.
- `remote-content="block"` on `<fumi-reader>`: images, styles, fonts and
  media that a book links to on the web are not loaded.

### Security

- HTML chapters are checked again after being written out, so that markup
  which parses differently the second time cannot keep an event handler, and
  form controls can no longer hide attributes from the sanitizer.
- SVG `xlink:href`, `<area>` and MathML links can no longer replace the page
  shown with another site; what a book loads is sent no referrer.
- Crafted Aozora Bunko texts no longer overflow the stack; several parsers,
  the CSS rewriting and OPDS parsing no longer take quadratic time on crafted
  input; EPUB, comic and 7z opening bound what they read again and again.
- XML media types are never given to a book's blob URLs as such, and
  templated OPDS links must make web addresses.

### Changed

- Opening a book from a URL on a new reader starts fetching its beginning
  and end while the worker starts, and the WebAssembly modules of other
  formats are fetched along with their code. A first open over a slow
  connection is about 100 ms faster per 40 ms of latency.
- Turning back into the chapter just read is now almost instant: its frame is
  kept until the next one is well under way. `reader.iframe` can be a
  different element after such a turn.
- A chapter is styled for pages before it is first laid out, instead of being
  laid out twice.

## [fumi-reader 0.1.9] - 2026-12-25

### Added

- Aozora Bunko 外字 given by their JIS X 0213 position (第3水準1-84-77) are
  shown as the character instead of ※, and accented letters written in 〔〕
  become the letters.
- Aozora Bunko kanbun marks (返り点, 送り仮名), left-side 傍点・傍線・ルビ,
  small superscripts and subscripts, 割り注, 罫囲み and `ここから` headings
  and bold are shown. The core module grows by about 1.5 KB gzipped, and its
  size budget goes from 150 KB to 152 KB.

### Changed

- Going to a search result no longer reads the whole chapter again for every
  match, so it takes a fraction of a second instead of seconds in chapters
  with many matches.
- Turning into the next chapter is faster: the chapter is prepared while the
  current one is read, and loads already paginated.
- Turning from the end of a chapter into the next one is now almost instant:
  the chapter is laid out in a hidden frame while the last pages are read.
  `reader.iframe` can be a different element after such a turn.
- The worker's modules and the core WebAssembly are fetched at the same time
  as the worker, which saves round trips when a book is first opened.
- A book opened from a URL starts downloading while the WebAssembly modules
  load, and an EPUB or comic is no longer copied a second time to identify it.

### Fixed

- EPUBs that mix fixed-layout and reflowable sections show each section in
  its own layout instead of the whole book in one.
- Text in EUC-JP, ISO-2022-JP, HZ, windows-1251, KOI8-R, windows-1250
  (Polish, Czech, …) and windows-1254 (Turkish) is now decoded instead of
  shown garbled.
- A few broken bytes no longer make a whole UTF-8 or CJK text unreadable.
- ASCII-only text in UTF-16 without a byte order mark is no longer taken for
  UTF-8 and shown with a stray character after every letter.
- Chinese, Japanese and Korean text in UTF-16 without a byte order mark is
  recognised.
- Modern Chinese text in GB18030 / GBK is no longer taken for Korean (EUC-KR).

## [fumi-reader 0.1.8] - 2026-12-23

### Security

- An SVG image in a book is rewritten without scripts, so opening it in a
  new tab can no longer run script with the embedding page's origin.
  Resources a browser would run as a page are served as plain bytes.
- A damaged or hostile book can no longer make the parsers allocate
  gigabytes, overflow the stack, run for minutes or panic. ZIP entries,
  decompressed text, archive contents and nesting depth have limits.
- `<fumi-catalog credentials="include">` sends credentials only to the
  catalog's own origin, and feed links that are not http(s) (or inline
  images) are ignored.

### Fixed

- After a crash inside WebAssembly, the next book opens in a new worker.
- URLs with a stray `%` open.

## [fumi-reader 0.1.7] - 2026-12-14

### Changed

- Search is more forgiving with CJK text: the vertical presentation forms of
  punctuation (︵︶﹁﹂︑… as vertical PDFs give them) match the ordinary
  ones, CJK compatibility ideographs (U+F900…, U+2F800…) match the unified
  ideographs, and every kind of space (em space, no-break space…) matches a
  space. The core module grows by about 5 KB gzipped.
- PDF fonts named SimSun or *MyeongJo / Gungsuh count as serif (mincho).

### Fixed

- Panel view stepped through no panels on the last page of a comic.
- `panels(index)` for a page not shown yet released that page's image, so
  it failed to show when turned to.
- Books read in parts check every `206` answer against its `Content-Range`
  and the bytes received: a short answer is completed by asking for the
  rest, and an answer for other bytes or another file size fails instead of
  being read as the bytes asked for. Dropped connections, bodies cut short
  and `408` / `429` / `5xx` answers are asked again (up to four tries, from
  where they stopped) instead of failing the open or the page.

Checked against real books from Project Gutenberg (English, Japanese and
Chinese EPUB 3/EPUB 2, plain text, HTML), Wikibooks and Wikisource
(saved pages, REST HTML, PDF and ws-export EPUB) and archive.org comics:

- Plain text: Chinese chapter lines inside wrapped text, without blank lines
  around them or underlined by hyphens, are chapters (`第四回`, with its
  title from the next line), as are classical chapter names (`學而第一`);
  prose starting with a chapter number (`第四回中…`) stays prose, and two
  chapter lines in a row (a contents list) are no heading. Gutenberg's 紅樓夢
  lists 120 chapters instead of 40.
- Japanese and Chinese plain text (Gutenberg's 羅生門, 紅樓夢) is set
  vertically, right to left; Korean stays horizontal.
  Gutenberg texts in Aozora notation (刺靑) lose the licence header and
  footer and take their title and author from it.
- Gutenberg EPUBs made from plain text, whose contents list only the
  licence, get their chapters from the text (anchors inserted where a
  chapter line sits inside a paragraph), when the whole book is at hand.
- MediaWiki pages (Wikibooks saved from the browser, printable, or the REST
  API's HTML): the article alone without menus, edit links, navigation
  boxes and the site's scripts; the page name as the title; MathML shown;
  images and links made absolute; chapters at the article's headings.
- Lazy images (`loading="lazy"`) no longer stop a section from opening, and
  waiting for images is capped at 3 seconds.
- HTML written without the XHTML namespace that parses as XML is read as
  HTML (its head was shown as text).
- Comics without `ComicInfo.xml` are titled by their file name.

### Added

- Author-defined comic panels for panel view (#51): a `fumi-panels.json`
  in a CBZ / CBR / CB7 (or among loose image files), `open(src, { panels })`
  or `reader.panelData` lists each page's panels as rectangles in
  fractions of the page, visited in the order listed, so overlapping,
  diagonal and gutter-crossing compositions read as the author meant.
  Invalid entries are ignored, and pages without valid ones keep
  detection. `fumi-panel` events tell `source: "author" | "detected"`. A
  fumi extension, documented in the README; not part of ComicInfo.xml.
- `test/partial.mjs`: regression tests for reading in parts, resumed from
  the middle of a vertical Japanese EPUB, a right-to-left manga and a PDF,
  under short answers, cut bodies, dropped connections, 503s and wrong
  `Content-Range`s. The range benchmark also opens each book from the
  middle and reports the bytes fetched until the reader is idle.
- Ground-truth tests with three real public-domain PDFs whose CJK fonts are
  not embedded: a Japanese court judgment (Shift_JIS, MS-Mincho), a vertical
  Traditional Chinese law on a rotated page and a Korean decree
  (`UniKS-UCS2-H`). They check text, search hits, copied text and selection
  rectangles; what harumi still gets wrong is recorded as ignored tests
  (harumi #189–#193).

## [fumi-reader 0.1.6] - 2026-12-11

### Added

- PDF stand-in fonts per script: `pdfFonts` takes `"song-sc"`, `"hei-sc"`
  (Simplified Chinese), `"ming-tc"`, `"hei-tc"` (Traditional Chinese),
  `"batang-kr"` and `"gothic-kr"` (Korean), chosen from the font's character
  collection, CMap and name (harumi #184). Without one, such text uses
  `mincho` or `gothic` as before; `fumi-missing-fonts` names the script's
  family.

### Changed

- harumi 1.29.0 with its Adobe-GB1, CNS1 and Korea1 CID tables: text in
  non-embedded Chinese and Korean CID fonts without `/ToUnicode` is drawn
  and can be searched, selected and copied (Identity-H/V, `Uni…-UCS2`,
  `GBK-EUC`, `ETen-B5`, `KSCms-UHC`…; harumi #181, #182), and the CMap `V`
  is drawn vertically (#183). The PDF module grows by about 58 KB gzipped;
  release builds now strip symbols, which more than offsets it.
- A PDF read in parts opens after reading only the first page's boxes: the
  other pages take its size until theirs are read, in the background after
  the first page is shown (or when the page is shown), and the book is laid
  out again if any differs. Opening the 200-page benchmark PDF with 20 ms
  latency takes 3 requests and about 0.16 s instead of 202 requests and
  4.6 s.
- Range requests skip the browser's HTTP cache, which in Chromium let only
  one request for a URL run at a time, and never fetch bytes the reader
  already holds. Comic pages are first read 16 KiB deep for their sizes
  (64 KiB only when that is not enough). The right-to-left manga CBZ of the
  benchmark opens in parts in about 0.3 s instead of 1.0 s, fetching 1.4 MiB
  instead of 3.3 MiB (20 ms latency).
- harumi 1.28.1: non-embedded standard 14 fonts without `/Widths` advance by
  their AFM widths, so selection and highlight boxes line up with the drawn
  text; PDFs with GBK, Big5 and EUC-KR encoded CJK text render; annotations
  without appearance streams and function / mesh shadings are drawn. The
  budget for the PDF module is now 1.25 MB gzipped (it is about 1.2 MB).

## [fumi-reader 0.1.5] - 2026-12-11

### Added

- EPUB fonts obfuscated with the IDPF or Adobe algorithm
  (`META-INF/encryption.xml`) are de-obfuscated and shown.
- Fixed-layout EPUBs follow `rendition:spread`: `none` keeps one page, `both`
  pairs pages in portrait too, `landscape` and `auto` pair them in landscape.
- Browser tests after the W3C EPUB Reading Systems tests (font obfuscation,
  prefixed vertical-writing CSS, tate-chu-yoko, emphasis dots, ruby, page
  progression, spreads, navigation), run in Chromium, WebKit and Firefox.
- TypeScript types for `fumi-reader` and `fumi-reader/catalog`
  (`dist/*.d.ts`, through `types` and the `exports` conditions): `open()`
  and its options, the book, locations and positions, search hits,
  bookmarks, highlights, storage, every `fumi-*` event's `detail`
  (`addEventListener("fumi-relocate", e => e.detail.section)`), and the
  attributes, with the CJK settings spelled out (`WritingMode`,
  `PageDirection`, fonts, `ui-lang`). `document.createElement("fumi-reader")`
  is typed as `FumiReader`. CI type-checks an embedding with TypeScript 5.9
  and 7.
- A benchmark of large books from a URL (`test/bench/`): vertical Japanese
  and Traditional Chinese EPUB, a right-to-left manga CBZ, a PDF and a
  horizontal English EPUB of 18–28 MiB, each read in parts and whole, with
  the bytes fetched before the first page, p50 / p95 time and peak memory.

### Fixed

- Vertical Japanese and Chinese books styled only with prefixed properties
  (`-epub-writing-mode`, `-epub-text-combine`, `-epub-text-emphasis-*`,
  `-epub-text-orientation`, `-webkit-` forms, `-epub-fullwidth`) render the
  same in every engine: each gains its standard form, in stylesheets, `<style>`
  and `style` attributes. Firefox ignored them, so such books ran horizontal.
- Without `page-progression-direction`, books whose primary writing mode is
  `vertical-rl` (in any language, not only Japanese) and books in a
  right-to-left script (Arabic, Hebrew, Persian, Urdu…) read right to left.
- An EPUB after other bytes (a download wrapper's text, or another ZIP)
  opened as plain text. A file that does not start with a ZIP header is now
  checked for a central directory at its end and opened as an EPUB (or
  another ZIP book) when it names one, still read in parts from a URL. A
  damaged ZIP fails with a clear error.
- Read-aloud picks its voice per passage: a `lang` / `xml:lang` on the text
  wins over the book's language, and the voice matches region and script
  (Chinese books in Traditional characters get a Taiwan Mandarin voice rather
  than the first Chinese voice, which could be Cantonese).

## [fumi-reader 0.1.4] - 2026-12-01

### Added

- The built-in controls, the footnote pop-up and `<fumi-catalog>` are labelled
  in Chinese (Simplified and Traditional) and Korean as well as English and
  Japanese. The language follows the browser's preferred languages (Chinese is
  Traditional for `zh-Hant`, `zh-TW`, `zh-HK` and `zh-MO`), or `ui-lang`,
  which `<fumi-catalog>` now accepts too. The tables live in `i18n.js`.

### Fixed

- `document.createElement("fumi-reader")` threw ("The result must not have
  attributes"): the constructor set `tabindex`. It is now set when the element
  is connected.

## [fumi-reader 0.1.3] - 2026-12-01

### Added

- Older formats, converted by a new WASM module loaded only when one is
  opened (new crates `fumi-legacy` and `fumi-legacy-wasm`): CHM (compiled HTML
  help, LZX-compressed, with its contents and legacy encodings), UMD (Chinese
  mobile books, with chapters and cover), and PalmDOC / zTXT `.pdb` and TCR
  text, read like plain text. Plain PalmDOC books were previously opened as
  MOBI and lost their line breaks.
- Word (DOCX), OpenDocument Text (ODT) and RTF documents, converted to EPUB
  by the converter module (new crate `fumi-office`): headings as chapters and
  contents, character formatting, lists, tables, links and bookmarks,
  images, footnotes and endnotes, ruby, vertical writing, and RTF text in
  legacy code pages.
- OPDS: DOCX, ODT and RTF acquisition links.
- Plain text in any language: the encoding is detected (UTF-8, UTF-16,
  GB18030/GBK, Big5, Shift_JIS, EUC-KR, windows-1252) and so is the language
  (Simplified/Traditional Chinese, Japanese, Korean, English and other
  European languages). Project Gutenberg texts lose their licence header and
  footer and keep their title, author and language; hard-wrapped lines become
  paragraphs, verse keeps its lines, `_italics_` and scene breaks are kept, and
  chapter headings (`CHAPTER IV`, `第十二回`, `第三章`, `卷一`…) split the book
  and fill the contents. Japanese text is still read as Aozora Bunko text.
- HTML books, single files or zipped with their images (Project Gutenberg
  `-h.zip`, calibre HTMLZ), split into chapters with in-book links kept, and
  Markdown (CommonMark with tables and footnotes, front matter metadata).
- New crates `fumi-text` (the converters) and `fumi-text-wasm` (a WebAssembly
  module fetched only when such a book is opened).
- The book's language is set on documents that do not declare one, so that
  Chinese, Japanese and Korean text gets the right glyphs and Western text the
  right hyphenation; a `hyphens` attribute (`auto` / `none`) and a
  Hyphenation display setting.
- OPDS: HTML and Markdown acquisition links.

### Fixed

- ZIP archives with bytes prepended to them open: Project Gutenberg's EPUBs
  start with another ZIP segment, so the offsets they record were off and
  opening failed with "missing META-INF/container.xml" (#32). The central
  directory and entries are found where they really are, as Info-ZIP and
  Python's `zipfile` do; range loading asks for the right bytes too.

## [fumi-reader 0.1.2] - 2026-11-30

### Fixed

- iPhone and iPad (and Safari on the Mac): tapping or swiping a book did
  nothing, so pages did not turn and the menu did not open. WebKit runs no
  event listeners in a frame sandboxed without `allow-scripts`; the section
  frame now allows scripts, while the book's own scripts are still removed and
  a content security policy blocks anything left (`script-src 'none'`). Nested
  frames, plug-ins and `<meta http-equiv>` are removed from book content too.
- Taps on plain text are detected from touch events, since iOS Safari sends no
  click for them.

### Added

- A small ⋯ menu button, always shown with `controls`, so the menu can be found
  without knowing to tap the middle of the page.
- Display settings behind an **Aa** button; on narrow screens they open as a
  bottom sheet. Touch targets are at least 44 px on touch screens, and the bars
  keep clear of the notch and home indicator.
- Japanese labels for the built-in controls, chosen from the browser's
  language or the new `ui-lang` attribute.
- The demo page folds its extra controls behind "More" on phones.
- Phone tests (`test/mobile.mjs`) in Chromium and WebKit with touch.

## [fumi-reader 0.1.1] - 2026-11-30

### Added

- Aozora Bunko: the colophon (底本, input and proofreading credits, dates and
  the production note) is shown at the end of the last section, where it is
  also searched, and is available as plain text in `reader.book.colophon`
  (`AozoraBook::colophon_text()` in Rust), whether the book was opened from a
  ZIP or a text file (#27).

## [fumi-reader 0.1.0] - 2026-11-30

First release of `fumi-reader` on npm, with everything below.

### Added

#### Formats and parsing (Rust)

- Cargo workspace with `fumi-core`, `fumi-aozora`, `fumi-epub`,
  `fumi-comic`, `fumi-pdf`, `fumi-wasm` and `fumi-pdf-wasm`, dual-licensed
  MIT OR Apache-2.0 ([#2]).
- `fumi-core`: page progression and writing mode types, natural ordering
  (`p2` before `p10`), and a zero-copy ZIP reader (stored entries borrowed,
  exact-size inflate, ZIP64) ([#2]).
- `fumi-aozora`: Aozora Bunko (青空文庫) text, ZIP and XHTML to XHTML with
  ruby, emphasis marks, headings and TOC, indentation, bottom alignment,
  page breaks, images and Unicode gaiji; optional Shift_JIS decoding; about
  120 MiB/s ([#2]).
- `fumi-epub`: EPUB 2/3 container, OPF metadata, manifest and spine
  (`page-progression-direction`, `rendition:layout`, `page-spread-*`, cover
  image), and the TOC from the EPUB 3 nav document or the EPUB 2 NCX, with
  content read lazily from the archive ([#2]).
- `fumi-core`: image sizes read from file headers (JPEG, PNG, GIF, WebP,
  AVIF, BMP) without decoding, partial inflation, and two-page spread
  pairing (cover alone, landscape pages alone, explicit left/right) ([#4]).
- `fumi-comic`: CBZ reader with natural page order, `ComicInfo.xml` (title,
  writer, right-to-left manga, double pages) and spreads; a 300-page
  archive opens in about 0.09 ms ([#4]).
- `fumi-core`: `fingerprint()`, a stable 64-bit content hash used to
  recognise a book wherever it is loaded from ([#5]).
- `fumi-core`: full-text search with case and full-/half-width folding;
  `fumi-epub`: body text without ruby readings, scripts and styles ([#6]).
- `fumi-pdf`: PDF page sizes, outline, page text search with match
  rectangles, and rendering through the pure-Rust renderer of
  [harumi](https://crates.io/crates/harumi) 1.25 ([#8]).
- `fumi-pdf`: `Pdf::set_font` for stand-in fonts, and the font families a
  page is missing reported from `render()` (CJK names, including
  Shift_JIS-encoded ones, map to Gothic or Mincho) ([#9]).
- `fumi-pdf` on harumi 1.27: `Pdf::glyphs` (one box per glyph, with the
  word spaces and line breaks between them), `span_text` / `span_rects`,
  `links` (web addresses and pages of the document), `needed_fonts` (found
  without rendering), the outline from harumi's own reader (named
  destinations, GoTo actions), and exact search match boxes. Pages are drawn
  with their annotations (stamps, ink, filled-in forms) ([#21]).
- `fumi-archive`: RAR (`.cbr`, RAR 1.5 to 7) and 7z (`.cb7`) comics, with
  page images and `ComicInfo.xml` extracted in one pass (solid archives
  included) and repacked as a stored ZIP for `fumi-comic` ([#17]).
- `fumi-fb2`: FictionBook 2 to EPUB 3: metadata and cover, one document per
  top-level section, nested contents, poems, epigraphs, tables, note bodies
  with working note links, and embedded images ([#20]).
- `fumi-core`: `zip::write_stored` writes an uncompressed ZIP ([#20]).
- `fumi-mobi`: DRM-free MOBI, AZW and AZW3 (KF8) to EPUB 3: PalmDOC and
  HUFF/CDIC text, EXTH metadata and cover, images and embedded fonts; KF8
  files rebuilt from their skeleton and fragment tables with `kindle:pos`,
  `kindle:embed` and `kindle:flow` resolved; MOBI 6 split at page breaks
  with `filepos` links and `recindex` images; contents from the NCX index;
  encrypted books rejected ([#22]).

#### WebAssembly and `<fumi-reader>`

- `fumi-wasm`: book API over EPUB and Aozora Bunko (metadata, sections as
  XHTML, resources, TOC, format detection) ([#3]); comics ([#4]); search
  and section weights for whole-book progress ([#6]).
- `<fumi-reader>` web component: parsing in a worker, each section in a
  sandboxed iframe, paginated with CSS columns along the book's writing
  mode (vertical or horizontal); page turns by keys, clicks and wheel that
  follow the page progression, right-to-left aware ([#3]).
- Fixed-layout mode for comics, image folders and fixed-layout EPUB: one
  page or a two-page spread scaled to fit, with neighbouring pages
  prefetched; `direction` and `spread` attributes ([#4]).
- Reading position saved per book (in `localStorage` by default, keyed by
  fingerprint) and restored on reopening; positions point at a character,
  so they survive font and window size changes. Bookmarks API and
  `fumi-bookmarks` event, `position`, `goTo(position)`, `no-persist` and a
  pluggable `storage` ([#5]).
- `search()`, highlighted results with `goTo(result)`, `clearSearch()`,
  `progress` and `goToProgress()`, light / sepia / dark themes and swipe
  page turns ([#6]).
- `controls` attribute: built-in toolbar and side panel with contents,
  bookmarks, search, a position slider and display settings, with keyboard
  shortcuts ([#6]).
- Page-turn slide animation in the reading direction (`animation="none"`
  and `prefers-reduced-motion` turn it off) ([#7]).
- Read-aloud with the Web Speech API: `speak()`, `stopSpeaking()`,
  `speaking`, `canSpeak` and the `fumi-speech` event; sentence highlighting,
  automatic page turns, ruby spoken by its reading; `speech-rate`
  attribute ([#7]).
- PDF: pages rendered to canvas at device resolution, spreads, the outline
  as contents and search with marks on the page. The PDF engine is a
  separate WASM module (`fumi-pdf-wasm`), fetched only when a PDF is opened
  ([#8]).
- PDF fonts: `pdfFonts` property and `pdf-font` attribute for text in fonts
  the file does not embed; fonts are fetched only when a page needs them,
  and `fumi-missing-fonts` names the families otherwise ([#9]).
- Zoom for comics, PDF and fixed layout (pinch, Ctrl+wheel, double-click,
  `+` / `-` / `0`, panning) with sharp PDF re-rendering, and `reader.zoom`.
  Page thumbnails tab in the controls panel and `reader.thumbnail(index)`
  ([#10]).
- Highlights and notes for reflowable books: `addHighlight`,
  `updateHighlight`, `removeHighlight`, `highlights`, saved with the
  position; a menu over selected text (four colours, note, copy, search,
  dictionary look-up via `dictionary-url`, share), a Highlights tab, and
  `fumi-selection` / `fumi-highlight-click` events. Copying leaves out ruby
  readings ([#14]).
- Typography settings for reflowable books: `font-family` (Mincho / Gothic
  presets or a font list), `line-height`, `margin` and `text-align`
  attributes, with matching rows in the display settings ([#15]).
- Scrolled flow for reflowable books (`flow="scrolled"`): each section is
  one strip scrolled down (horizontal text) or leftwards (vertical text),
  with the wheel, keys, `next()` / `prev()` moving a screen at a time and
  carrying on into the next or previous section at either end. Comics,
  image folders and PDF scroll as one vertical strip of pages (webtoon
  style), loading pages near the screen and releasing distant ones ([#16]).
- Footnote pop-ups: note references (`epub:type="noteref"`,
  `doc-noteref`, or short superscript markers in older books) show the note
  next to the link, from the same file or another one, with a "Go to note"
  link; `fumi-footnote` lets embedders show notes their own way ([#16]).
- CBR and CB7 comics open like CBZ, detected from their contents. Their
  decoders are a separate WASM module (`fumi-archive-wasm`), fetched only
  when such a comic is opened ([#17]).
- FB2 books (`.fb2` and `.fb2.zip`, in UTF-8 or the encoding they declare,
  such as windows-1251) open as EPUBs, converted by a separate WASM module
  (`fumi-convert-wasm`) fetched only when one is opened ([#20]).
- MOBI, AZW and AZW3 books open as EPUBs, converted by the same module
  ([#22]).
- `spreadShift`: two-page spreads can pair one page later (the cover joins
  page 2), for scans whose spreads come out split; remembered per book, with
  a "Page pairs" row in the display settings ([#18]).
- EPUB CFI for exchanging positions with other EPUB readers: `cfi` (and
  `position.cfi`) for the current place, a range CFI on each new highlight,
  and `goTo()` / `open(src, { position })` accepting one, with id
  assertions preferred over stale steps; `fumi-epub` records the CFI steps
  of `<spine>` and each `<itemref>` ([#18]).
- Large EPUB and CBZ files opened from a URL are read in parts with HTTP
  range requests (`open(url, { partial })`, automatic from 16 MiB): the
  directory and package first, then sections and pages as they are needed.
  `fumi-core`: sparse ZIP archives (`ZipArchive::sparse`, `fill`,
  `ZipError::Missing` naming the bytes to load), and `Epub::open_sparse` /
  `Comic::open_sparse` ([#18]).
- EPUB Media Overlays: read-aloud plays the book's recorded narration,
  highlighting each fragment and turning pages with it (`narrated`).
  `fumi-epub`: `media-overlay` on manifest items, SMIL parsing with clock
  values, and `Epub::overlay()` ([#18]).
- Accessibility: the reader is a labelled region named after the book;
  page images and PDF pages are named "Page N"; the page status is a polite
  live region; panel tabs follow the ARIA tab pattern with arrow keys;
  muted text meets WCAG AA contrast in every theme. The browser tests run
  axe-core over the reader and its panels ([#19]).
- Large PDFs opened from a URL are read in parts with HTTP range requests
  (harumi's `LazyDocument`), like EPUB and CBZ: the cross-references and
  page boxes first, then each page as it is shown or searched. A PDF's id
  now comes from its size, start and end, so it is the same read whole or
  in parts. `fumi-pdf`: `Pdf::open_sparse`, `fill`, `take_missing`; CI's
  budget for the PDF module is 1.1 MB gzipped ([#23]).
- PDF text: select with a mouse drag, a double-click or a long press, copy,
  highlight and add notes (saved with the book like other highlights, and
  shown in the menu and the Highlights tab), and follow links (web addresses
  in a new tab, only `http(s):` and `mailto:`; in-document links go to their
  page). Each page's text and links are exposed to screen readers. Stand-in
  fonts a page needs are fetched before it is drawn ([#21]).
- `<fumi-catalog>` (`fumi-reader/catalog`): OPDS 1.x and 2.0 catalogs with
  navigation, shelves, paging, OpenSearch and templated search, opening a
  book's best format in a `<fumi-reader>`; `loadCatalog()`, `parseOpds()`
  and `searchUrl()` for custom catalog UIs ([#24]).
- Panel view for comics (`panel-view`, `panelView`, `panels()`,
  `fumi-panel`): pages are zoomed panel by panel in reading order before
  turning. `fumi-core::panels` finds panels by recursive cuts along
  light or dark gutters ([#25]).

### Changed

- Layout defaults are neutral: left-to-right and horizontal unless the book
  says otherwise; EPUB uses right-to-left only for a `vertical-rl` primary
  writing mode ([#2]).
- CI runs every check in a single job, so it waits for a runner once;
  documentation-only changes skip CI ([#11]).
- ZIP-based books (EPUB, CBZ, Aozora ZIP) are fingerprinted from their
  central directory, so a book read in parts keeps the same saved position
  as when downloaded whole ([#18]).

### Fixed

- Links to a fragment of the same file (`href="#id"`) did nothing; they
  now go to the target ([#16]).

[Unreleased]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.7...HEAD
[fumi-reader 0.1.7]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.6...fumi-reader-v0.1.7
[fumi-reader 0.1.6]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.5...fumi-reader-v0.1.6
[fumi-reader 0.1.5]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.4...fumi-reader-v0.1.5
[fumi-reader 0.1.4]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.3...fumi-reader-v0.1.4
[fumi-reader 0.1.3]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.2...fumi-reader-v0.1.3
[fumi-reader 0.1.2]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.1...fumi-reader-v0.1.2
[fumi-reader 0.1.1]: https://github.com/kent-tokyo/fumi/compare/fumi-reader-v0.1.0...fumi-reader-v0.1.1
[fumi-reader 0.1.0]: https://github.com/kent-tokyo/fumi/commits/fumi-reader-v0.1.0
[#2]: https://github.com/kent-tokyo/fumi/pull/2
[#3]: https://github.com/kent-tokyo/fumi/pull/3
[#4]: https://github.com/kent-tokyo/fumi/pull/4
[#5]: https://github.com/kent-tokyo/fumi/pull/5
[#6]: https://github.com/kent-tokyo/fumi/pull/6
[#7]: https://github.com/kent-tokyo/fumi/pull/7
[#8]: https://github.com/kent-tokyo/fumi/pull/8
[#9]: https://github.com/kent-tokyo/fumi/pull/9
[#10]: https://github.com/kent-tokyo/fumi/pull/10
[#11]: https://github.com/kent-tokyo/fumi/pull/11
[#14]: https://github.com/kent-tokyo/fumi/pull/14
[#15]: https://github.com/kent-tokyo/fumi/pull/15
[#16]: https://github.com/kent-tokyo/fumi/pull/16
[#17]: https://github.com/kent-tokyo/fumi/pull/17
[#18]: https://github.com/kent-tokyo/fumi/pull/18
[#19]: https://github.com/kent-tokyo/fumi/pull/19
[#20]: https://github.com/kent-tokyo/fumi/pull/20
[#21]: https://github.com/kent-tokyo/fumi/pull/21
[#22]: https://github.com/kent-tokyo/fumi/pull/22
[#23]: https://github.com/kent-tokyo/fumi/pull/23
[#24]: https://github.com/kent-tokyo/fumi/pull/24
[#25]: https://github.com/kent-tokyo/fumi/pull/25
