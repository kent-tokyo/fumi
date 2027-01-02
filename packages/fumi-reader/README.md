# fumi-reader

`<fumi-reader>`: a fast, embeddable e-book reader web component with
first-class CJK typography (vertical writing, ruby, right-to-left books).
Parsing runs in pure Rust (no C or C++, dependencies included) compiled to
WebAssembly, in a worker. Source, the Rust crates and the changelog:
[github.com/kent-tokyo/fumi](https://github.com/kent-tokyo/fumi).

[Live demo](https://kent-tokyo.github.io/fumi/demo.html) · [日本語](https://kent-tokyo.github.io/fumi/ja.html) ·
[简体中文](https://kent-tokyo.github.io/fumi/zh-hans.html) · [繁體中文](https://kent-tokyo.github.io/fumi/zh-hant.html) ·
[한국어](https://kent-tokyo.github.io/fumi/ko.html)

Guides: [embedding](https://kent-tokyo.github.io/fumi/guides/embed.en.html) ·
[Japanese vertical text](https://kent-tokyo.github.io/fumi/guides/japanese.en.html) ·
[comics](https://kent-tokyo.github.io/fumi/guides/comics.en.html) ·
[text extraction](https://kent-tokyo.github.io/fumi/guides/extract-text.en.html) ·
[choosing a library](https://kent-tokyo.github.io/fumi/guides/choose.en.html)

Use it when a web page needs to show a book file (EPUB, PDF, CBZ, MOBI,
Aozora Bunko and more) without converting it on a server. It does not open
DRM-protected books, and it must be imported on the client.

```sh
npm install fumi-reader
```

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.13/dist/fumi-reader.js"></script>
<fumi-reader src="/books/neko.zip" controls style="height: 80vh"></fumi-reader>
```

With `controls`, tapping the middle of the page (or the small ⋯ button in the
bottom corner, which is always there) shows a toolbar with the
table of contents, page thumbnails (comics and PDF), bookmarks, highlights
and notes, full-text search, read-aloud, a position
slider and display settings (pages or scrolling, text size, font, line spacing, margins,
alignment, writing mode, one or two pages,
light / sepia / dark / system, page-turn animation, voice speed) behind the
**Aa** button; on phones they open as a sheet from the bottom. The controls (and
`<fumi-catalog>`) are labelled in English, Japanese, Chinese (Simplified and
Traditional) or Korean, following the browser's preferred languages; Chinese
is Traditional for `zh-Hant`, `zh-TW`, `zh-HK` and `zh-MO`. Other languages get
English. `ui-lang` (`en`, `ja`, `zh-Hans`, `zh-Hant`, `ko`, or any tag such as
`zh-TW`) picks one. Without it the element is bare, for embedders who build their own UI
on the API below.

Supported now:

- EPUB 2/3, reflowable (paginated along the book's writing mode) and fixed
  layout (pages scaled to fit, two-page spreads from `page-spread-*` and
  `rendition:spread`), with obfuscated fonts (IDPF and Adobe) and the
  prefixed `-epub-` vertical-writing properties (`-epub-writing-mode`,
  tate-chu-yoko, emphasis dots) in every browser
- FB2 (FictionBook), as `.fb2` or `.fb2.zip`, in UTF-8 or the encoding it
  declares (such as windows-1251); converted to EPUB by a separate WASM
  module fetched only when one is opened
- Kindle books without DRM: MOBI, AZW and AZW3 (KF8), converted to EPUB by
  the same module
- Aozora Bunko text, as `.txt` (UTF-8 or Shift_JIS) or the distributed
  `.zip` with illustrations
- Plain text in any language, as `.txt` or a `.zip` holding one: the
  encoding is detected (UTF-8, UTF-16, GB18030/GBK, HZ, Big5, Shift_JIS,
  EUC-JP, ISO-2022-JP, EUC-KR, windows-1251, KOI8-R or windows-1250/1252/1254;
  a few broken bytes are tolerated) and so is the language (Simplified or Traditional
  Chinese, Japanese, Korean, English and other European languages), which
  sets the typesetting. Project Gutenberg texts lose their licence header and
  footer and keep their title, author and language; hard-wrapped lines become
  paragraphs, verse keeps its lines, and chapter headings (`CHAPTER IV`,
  `第十二回`, `第三章`, `卷一`…) split the book and fill the contents. Japanese
  text is read as Aozora Bunko text (vertical, with ruby).
- HTML, as a single `.html` file or a ZIP of one with its images and styles
  (Project Gutenberg `-h.zip`, calibre HTMLZ): split into chapters at its
  headings, with in-book links kept working and Project Gutenberg's licence
  boilerplate removed
- Markdown (`.md`, or `format: "markdown"`): CommonMark with tables,
  footnotes and strikethrough; YAML front matter `title`, `author` and `lang`
  become the metadata
- Word (`.docx`), OpenDocument Text (`.odt`) and RTF documents: headings
  become chapters and the contents; bold, italic, underline, lists, tables,
  links and bookmarks, images, footnotes and endnotes (as pop-up notes), ruby
  and vertical writing (Word `tbRl` sections, ODT `tb-rl` pages) are kept;
  RTF text in legacy code pages (GBK, Big5, Shift_JIS…) is decoded.
  Converted by the module that converts FB2 and MOBI
- Word 97-2003 (`.doc`) documents (headings, formatting, tables, inline
  pictures, footnotes and vertical text) and Hangul documents (`.hwp` 5.0 and
  `.hwpx`: outline headings, formatting, tables, pictures, footnotes, and
  equations shown as their script), by the same module. Encrypted and
  distribution-only documents are not opened
- DjVu scans (`.djvu`): pages rendered in the browser with their outline,
  text layer (search, selection, highlights) and links, by a module fetched
  only when one is opened. They are read whole, not in parts
- Older formats, converted by a module fetched only when one is opened:
  CHM (compiled HTML help: its pages, images and styles, in the order and
  with the contents of its table of contents, legacy encodings decoded), UMD
  (Chinese mobile books: title, author, chapters and cover), and the text of
  PalmDOC / zTXT `.pdb` books and TCR files, read like a plain text file
- MHTML (web pages saved in one file), Word templates and macro documents
  (`.dotx`, `.docm`), flat OpenDocument (`.fodt`) and Kindle Print Replica
  (AZW4, shown as its PDF)
- Plain text, HTML and Markdown are converted to EPUB by a module of their
  own, fetched only when one is opened
- Comics: CBZ / ZIP of images (JPEG, PNG, GIF, WebP, AVIF, BMP), CBR (RAR),
  CBT (tar), LZH and CB7 (7z, decoded by a separate WASM module fetched only when one is
  opened), or a folder of image files. Pages are in natural order (`p2` before `p10`); the
  cover and landscape (already two-page) scans are shown alone; right-to-left
  reading comes from `ComicInfo.xml` (`Manga` = `YesAndRightToLeft`) or the
  `direction` attribute.
- PDF, rendered in pure Rust by [harumi](https://github.com/kent-tokyo/harumi):
  pages scaled to fit and re-rendered sharp at the screen's resolution,
  two-page spreads (landscape pages alone), the outline as the contents,
  full-text search with the matches marked on the page, text selection,
  copy, highlights and notes, links (web addresses open in a new tab, links
  inside the document go to their page), and annotations such as stamps and
  filled-in forms drawn on the page. The PDF engine is a
  separate WASM module (about 1.06 MB gzipped), downloaded only when a PDF is
  opened. For text in fonts the PDF does not embed, see
  [PDF fonts](#pdf-fonts).

## Bundlers and Content-Security-Policy

`import "fumi-reader"` works in an app built with Vite or webpack 5: the
worker and the WASM files become part of the build. With Vite 7 or earlier,
add `worker: { format: "es" }` to the Vite config. If the worker or a WASM
file cannot be loaded, `open()` rejects and fires `fumi-error`.

A page with a Content-Security-Policy needs at least:

```
script-src 'self' 'wasm-unsafe-eval';
frame-src blob:;
style-src 'self' blob: 'unsafe-inline';
img-src 'self' blob:;
font-src 'self' blob:;
media-src 'self' blob:;
```

Books are shown in `blob:` frames with their own styles, images and fonts.
From a CDN, also allow its origin in `script-src` and `connect-src`, and add
`worker-src blob:` with that origin.

## Attributes

| Attribute | Meaning |
| --- | --- |
| `src` | URL of the book to open |
| `writing-mode` | `vertical` or `horizontal` to override the book; omit to follow it |
| `flow` | `paginated` (default) or `scrolled`: reflowable books scroll through each section (down for horizontal text, leftwards for vertical text) instead of turning pages; comics and PDF become one vertical strip of pages (webtoon style), loaded as they scroll into view |
| `font-family` | `serif` (Mincho), `sans-serif` (Gothic) or a CSS font list; omit to follow the book. Code keeps its own font |
| `line-height` | Line spacing, e.g. `1.8` (1–4); omit to follow the book |
| `margin` | Page margins of reflowable books: `narrow`, `normal` (default), `wide`, or a CSS inset such as `24px 48px` |
| `text-align` | `justify` or `start` (ragged) for paragraphs; omit to follow the book |
| `hyphens` | `auto` to hyphenate words at line ends (in the book's language), `none` to never; omit to follow the book |
| `font-size` | CSS size applied to the book's root, e.g. `120%` |
| `direction` | `rtl` or `ltr` to override the book's page progression (e.g. for manga without metadata) |
| `spread` | `auto` (two pages when the reader is wider than tall, or as the EPUB's `rendition:spread` asks: `none` keeps one page, `both` pairs pages in portrait too), `single` or `double`; fixed-layout books only |
| `no-status` | Hide the page indicator |
| `no-persist` | Do not save the reading position and bookmarks |
| `controls` | Show the built-in toolbar and panels |
| `ui-lang` | Language of the built-in controls: `en`, `ja`, `zh-Hans`, `zh-Hant` or `ko` (or a tag such as `zh-TW`, `ko-KR`); omit to follow the browser |
| `theme` | `light` (default), `sepia`, `dark`, or `auto` to follow the system's light/dark setting (and its changes); see [Themes](#themes) |
| `pdf-colors` | `theme` (default: PDF pages follow the theme) or `original` (pages keep their own colours) |
| `animation` | `slide` (default) or `none`; page turns never animate when the system asks for reduced motion |
| `remote-content` | `block`: images, styles, fonts and media that a book links to on the web are not loaded, so that opening it tells no server who is reading. Set it before opening a book. By default they load (without a referrer) |
| `pdf-font` | URL of a TrueType/OpenType font for PDF text in fonts the file does not embed (see [PDF fonts](#pdf-fonts)) |
| `speech-rate` | Read-aloud speed, `1` = normal (0.3–4) |
| `dictionary-url` | Look-up URL for selected text in the built-in menu; `{text}` is replaced by the selection, e.g. `https://jisho.org/search/{text}` |

## Large books from a URL

An EPUB, CBZ or PDF opened from a URL of 16 MiB or more is read in parts when the
server answers range requests: the start and end of the file (with the ZIP
directory) first, then the package documents, then each section, image and
comic page as it is shown, searched or prefetched. Comics also fetch the
first 64 KiB of every page when they open, for the page sizes that decide
spreads. A PDF reads its cross-reference tables and the first page's
dictionary when it opens, the other pages' sizes in the background, and
each page's content, fonts and images as the page is shown or searched.
Servers without range support simply send the whole file.
Every `206` answer is checked against its `Content-Range`: a server may
send less than was asked (the rest is asked for next), but an answer that
starts elsewhere or gives another file size fails the read rather than
show the wrong bytes. A dropped connection, a body cut short or a `408`,
`429` or `5xx` answer is asked again, from where it stopped, up to four
times.
Cross-origin servers must allow the `Range` request header and expose
`Content-Range`. `partial: true` reads in parts whatever the size,
`partial: false` never.

## API

```js
const reader = document.querySelector("fumi-reader");
await reader.open(fileOrBlobOrUrlOrBytes);   // optional { format: "epub" | "fb2" | "mobi" | "doc" | "docx" | "odt" | "rtf" | "hwp" | "hwpx" | "chm" | "umd" | "palmdoc" | "tcr" | "aozora" | "text" | "html" | "markdown" | "comic" | "cbr" | "cb7" | "pdf" | "djvu" | "mhtml" | "cbt" | "lzh" }
await reader.open(input.files);              // a folder of images (<input webkitdirectory>)
await reader.open(url, { partial: true });   // EPUB / CBZ / PDF in parts with range requests (default "auto": 16 MiB or more)
reader.book;        // { title, author, language, direction, sections, toc, colophon, ... }
reader.book.colophon; // Aozora Bunko: 底本 and credits as plain text lines ("" for other formats)
reader.next(); reader.prev();
reader.goTo(reader.book.toc[0].href);        // or { section, page }
reader.location;    // { section, page, pages }; fixed layout adds { spread, spreads, shown }
reader.position;    // JSON-serializable position, for goTo() or open(src, { position })
reader.cfi;         // EPUB: the position as an EPUB CFI, e.g. "epubcfi(/6/4[ch1]!/4/2/1:10)"
reader.goTo("epubcfi(/6/4[ch1]!/4/2/1:10)"); // or { cfi }, or open(src, { position: cfi })
reader.progress;    // 0–1 through the whole book (sections weighted by length)
await reader.goToProgress(0.5);
reader.zoom = 2;    // comics, PDF and fixed layout: 1 fits the page, up to 5
reader.spreadShift = true; // two-page view: pair pages one later (cover + page 2, …); saved per book
reader.canShiftSpreads;    // true while two pages are shown side by side
await reader.thumbnail(3);                   // object URL of a small page image (comics, PDF), or null

// Full-text search (ruby readings excluded; case and full-/half-width ignored)
const hits = await reader.search("猫");      // [{ section, occurrence, before, match, after, query }]
await reader.goTo(hits[3]);                  // shows the page and highlights the matches
reader.clearSearch();

// The whole text in reading order, without ruby readings: lines of a PDF or
// DjVu page (with `rect`, in page fractions), else paragraphs, headings and table cells
for await (const block of reader.textBlocks()) {
  // { section, start, end, text, rect?, table?: { id, row, column } }
}
await reader.goTo({ section, start, end }); // shows and marks a block; clearSearch() removes the mark

// Bookmarks
await reader.addBookmark("optional note"); // { id, position, label, note, created }
await reader.toggleBookmark();               // add here, or remove the one on this page
reader.bookmarks;                            // all bookmarks of the open book
reader.bookmarkHere();                       // the bookmark on the shown page, or null
await reader.removeBookmark(id);
reader.goTo(bookmark.position);

// Highlights and notes (EPUB, Aozora Bunko and PDF)
reader.selection;                            // { text, rect } of the selected text, or null
await reader.addHighlight({ color: "green", note: "" }); // from the selection; yellow, green, blue or pink
reader.highlights;                           // [{ id, section, start, end, text, color, note, created, position, cfi }]
await reader.updateHighlight(id, { color, note });
await reader.removeHighlight(id);
reader.goTo(highlight.position);
reader.clearSelection();

// Read aloud (Web Speech API), from the top of the shown page
reader.canSpeak;    // false for comics / fixed layout, or without narration and speech synthesis
reader.narrated;    // the book has its own narration (EPUB Media Overlays)
reader.speak();     // reads on, turning pages and sections; resolves when it stops
reader.speaking;
reader.stopSpeaking();
```

### TypeScript

The package ships its types (`fumi-reader` and `fumi-reader/catalog`), so
the element, the API above and every event's `detail` are typed:

```ts
import "fumi-reader";
import type { FumiReaderAttributes, Position } from "fumi-reader";

const reader = document.createElement("fumi-reader"); // FumiReader
const cjk: FumiReaderAttributes = { "writing-mode": "vertical", direction: "rtl", "font-family": "serif", "ui-lang": "ja" };
for (const [name, value] of Object.entries(cjk)) reader.setAttribute(name, String(value));
reader.addEventListener("fumi-relocate", (e) => console.log(e.detail.section, e.detail.page));
await reader.open("/books/neko.zip");
const saved: Position | null = reader.position;
```

Events: `fumi-load` (book opened), `fumi-relocate` (page shown, detail is
the location), `fumi-bookmarks` (bookmarks changed, detail is the list),
`fumi-highlights` (highlights changed, detail is the list),
`fumi-footnote` (a note link was tapped, detail is `{ href, section,
fragment, text, html }`; cancel it with `preventDefault()` to show the note
your own way instead of the built-in pop-up),
`fumi-selection` (text selected, detail is `{ text, rect }` with the rect
relative to the reader, or null when the selection goes away),
`fumi-highlight-click` (a highlight tapped, detail is `{ highlight, rect }`),
`fumi-speech` (reading aloud started or stopped, detail is `{ speaking }`),
`fumi-missing-fonts` (a PDF needs fonts it does not embed, see below),
`fumi-error`.

## PDF fonts

Many PDFs, Japanese ones especially, name fonts such as MS Mincho, Ryumin or
Helvetica without embedding them. A browser cannot lend the reader its
system fonts, so that text is left out unless you supply stand-in fonts
(TrueType or OpenType files you host, for example IPAex or Noto Sans/Serif
CJK):

```js
reader.pdfFonts = {
  gothic: "/fonts/ipaexg.ttf",   // Japanese sans-serif (Gothic)
  mincho: "/fonts/ipaexm.ttf",   // Japanese serif (Mincho)
  "song-sc": "/fonts/NotoSerifSC-Regular.otf", // Simplified Chinese serif
  sans: "/fonts/sans.ttf",       // also: serif, mono
};
```

Chinese and Korean text has families of its own, chosen from the font's
character collection (Adobe-GB1, CNS1, Korea1), its CMap and its name:
`"song-sc"` / `"hei-sc"` (Simplified Chinese), `"ming-tc"` / `"hei-tc"`
(Traditional Chinese) and `"batang-kr"` / `"gothic-kr"` (Korean), serif /
sans-serif. Without a font of its own, such text uses `mincho` (serif) or
`gothic` (sans-serif), so Chinese PDFs are not drawn with Japanese glyph
shapes once you set a Chinese font. Text in non-embedded Chinese and Korean
CID fonts without a `/ToUnicode` map is also extracted (search, selection,
copy, reading aloud), and vertical CMaps are drawn vertically.

or one font for everything with `<fumi-reader pdf-font="/fonts/ipaexg.ttf">`.
A font is downloaded only when a page needs it, before the page is drawn
(the page's fonts are found without rendering it). A font of any family stands in for families that have none, so a
single CJK font (which also covers Latin) is usually enough. Without fonts,
the reader fires `fumi-missing-fonts` with `{ families }` (`"gothic"`,
`"mincho"`, `"sans"`, `"serif"`, `"mono"` or one of the Chinese and Korean
families above) so you can offer them.

## Themes

The theme colours the reader, its toolbar and panels, and the book:
reflowable text takes the theme's text and link colours on the theme's
background. Changing the theme recolours in place, without laying the book
out again, so the page stays where it is. `reader.resolvedTheme` gives the
theme in effect (`auto` resolved to `light` or `dark`).

PDF pages follow too, with CSS on the GPU and no re-render: sepia tints the
paper (white becomes the page colour, ink stays dark) and dark inverts the
lightness and turns the hues back, so white paper turns dark grey, black
text light grey, and red stays red. Photos are inverted as well; for a PDF
of mostly pictures set `pdf-colors="original"` (also in the settings
panel). The dark filter can be replaced with the `--fumi-pdf-dark-filter`
custom property, e.g. `invert(1) hue-rotate(180deg)` for pure black.

Comics and fixed-layout EPUB pages keep their own colours on the theme's
background.

## Page turns and reading aloud

Page turns slide the way the eye moves: right to left in left-to-right
books, left to right in right-to-left ones. Jumps (contents, search,
bookmarks, the slider) are instant.

Read-aloud speaks one sentence at a time and highlights it, turning pages
and moving into the next section as it goes. Words with ruby are spoken by
their reading (`<ruby>吾輩<rt>わがはい</rt></ruby>` is read as わがはい), so
names and rare kanji are pronounced as the book intends. The voice follows
the language of each passage: its `lang` / `xml:lang`, else the book's
language (`dc:language`, or the language guessed for plain text). The voice
is the best match among the platform's voices: same language, then the same
region and script. Chinese is read by a Mandarin voice for its script
(`zh-Hant` / `zh-TW` by a Taiwan voice, `zh` / `zh-Hans` by a Mainland one),
and by a Cantonese voice only for `yue` or Hong Kong text. Without a matching
voice the browser chooses one from the language. Turning a page by hand or
jumping stops it.

EPUB 3 books with Media Overlays are read in their own recorded narration
instead: each narrated fragment is highlighted while its audio clip plays,
pages turn to follow it, and `speech-rate` sets the playback speed. Sections
without an overlay fall back to speech synthesis. (Fixed-layout books are not
narrated yet.)

## Footnotes

Tapping a note reference shows the note in a pop-up next to it instead of
jumping away, whether the note sits in the same file or in an endnotes
file. Note references are links marked `epub:type="noteref"` or
`role="doc-noteref"`, and, for older books, short markers such as `1`,
`*1`, `[1]` or `注1` and links in superscript. The pop-up offers "Go to
note"; Escape, a tap elsewhere or turning the page closes it. Only plain
formatting is copied from the note (no attributes, images or scripts).

## Highlights and notes

Select text in an EPUB, Aozora Bunko or PDF book to highlight it. With
`controls`, a menu appears over the selection: four highlight colours, a
note, copy, search the book for the selection, look it up (when
`dictionary-url` is set) and share (where the browser can). Tapping a
highlight opens the same menu to change its colour, edit its note or remove
it, and the Highlights tab of the panel lists them all with their notes.
`h` highlights the selection in yellow.

On PDF pages, drag over text with a mouse, double-click a word, or hold a
finger on a word (then drag to extend). Ctrl+C / ⌘C copies the selection.
A PDF highlight's `start.offset` and `end.offset` count glyphs on its page
(`section`), the end exclusive.

Selected text, copied text and highlight text leave out ruby readings, so
copying 「吾輩（わがはい）は」 gives 「吾輩は」. Without `controls`, build your own
menu on the `fumi-selection` and `fumi-highlight-click` events. Highlights
are saved with the reading position (below) and survive font size and
window changes.

## Accessibility

The reader is a region named after the open book, and the book's pages are
real HTML in a titled frame, so screen readers read the text as it is laid
out. Comic and PDF pages are named "Page N", and a PDF page's text and links
are there for screen readers too. Page turns are announced through
the status line (a polite live region; hidden with `no-status`). The built-in
controls are buttons and form fields with names, the panel tabs follow the
ARIA tab pattern (arrow keys, Home, End), dialogs close with Escape, and muted
text meets WCAG AA contrast in the light, sepia and dark themes. The browser
tests check the reader and its panels with axe-core. Put `<fumi-reader>`
inside your page's `<main>` (or another landmark).

## Panel view

With `panel-view` (or `reader.panelView = true`, or "Panel by panel" in the
built-in settings), turning pages in a comic steps through each page's
panels first. Each panel is zoomed to fill the view, and the page turns
after its last panel. Panels are found in the page image along its gutters,
the rows and columns of the margin colour, light or dark. They come in
reading order: top to bottom, and right to left in right-to-left books.
Diagonal or overlapping panels stay together as one. Pages without gutters
are shown whole.

- `panels(index)` resolves to a page's panels as fractions of the page
  (`{ x, y, w, h }`), detected once and cached.
- `canPanelView` says whether the open book has image pages. Panel view is
  off for PDF, EPUB and the scrolled strip.
- `fumi-panel` fires on each step with `{ panel, count, page, source }`.
  `panel` is -1 for the whole page; `source` is `"author"` or `"detected"`.

### Author-defined panels

A comic can give its panels and their reading order itself, for layouts
detection cannot split (diagonal, overlapping or gutter-crossing panels):
put a `fumi-panels.json` in the CBZ / CBR / CB7 (next to the images, or
among loose image files opened together), or pass the same data as
`open(src, { panels })` or `reader.panelData`. This is a fumi extension,
not part of ComicInfo.xml.

```json
{
  "fumiPanels": 1,
  "pages": [
    { "page": 0, "panels": [
      { "x": 0.52, "y": 0.03, "w": 0.45, "h": 0.40 },
      { "x": 0.03, "y": 0.03, "w": 0.46, "h": 0.40 },
      { "x": 0.03, "y": 0.35, "w": 0.94, "h": 0.62 }
    ] },
    { "path": "p004.jpg", "panels": [] }
  ]
}
```

- `fumiPanels` is the version, 1. Other versions are ignored.
- A page is named by `page` (zero-based, in reading order) or `path` (its
  path in the archive; a bare file name when it is unique).
- `panels` are visited in the order listed, whatever the page direction.
  Each is a rectangle in fractions of the page image, from its top left
  corner. `[]` shows the page whole.
- Invalid entries (coordinates that are not finite numbers, sizes that are
  not positive, rectangles outside the page, unknown pages, repeats) are
  ignored. Pages without valid panels, and books without the file, keep
  detection. At most 256 panels per page are read.
- `reader.panelData` set by the page wins over the book's file until
  another book is opened; `null` goes back to the book's file.

## OPDS catalogs

`<fumi-catalog>` browses an OPDS catalog, OPDS 1.x (Atom) or OPDS 2.0
(JSON), and opens the chosen book in a reader:

```html
<script type="module" src="fumi-catalog.js"></script>
<fumi-catalog src="https://example.org/opds" reader="reader"></fumi-catalog>
<fumi-reader id="reader" controls></fumi-reader>
```

It lists navigation entries, publications (cover, authors, summary and one
button per format the reader opens, the best first: EPUB, FB2, MOBI, comics,
PDF), grouped shelves, next and previous pages, and search through
OpenSearch descriptions or templated links. Feeds that have no search of
their own keep the one from where they were reached. Back returns to the
previous feed.

- `src`: the catalog; `reader`: id of the `<fumi-reader>` that opens books;
  `credentials`: the fetch credentials mode (for example `include`).
- `load(url)`, `back()`, `search(terms)`, `open(publication, link?)` and
  the `catalog` property.
- Events: `fumi-catalog-load` (`{ catalog }`), `fumi-catalog-open`
  (cancelable, `{ url, format, publication, link }`: cancel it to open the
  book another way) and `fumi-catalog-error` (`{ error }`).
- The same module exports `loadCatalog()`, `parseOpds()`, `searchUrl()`,
  `searchCatalog()`, `bestAcquisition()` and `formatOf()` for embedders who
  build their own catalog UI.

The page must be able to fetch the catalog and its books: a catalog on
another origin has to allow CORS. Buy and subscribe links are not offered.
Large public-domain catalogs such as Project Gutenberg
(`https://www.gutenberg.org/ebooks.opds/`) and Wikisource
(`https://ws-export.wmcloud.org/opds/en/Ready_for_export.xml`, other
languages likewise) send no CORS headers, so a page can browse them only
through a proxy on its own origin; Standard Ebooks' feeds ask for a Patrons
Circle login.
`demo/catalog.html?src=…` shows a catalog next to a reader.

## Saving the reading position

The reader remembers where each book was left and reopens it there. The
position and the book's bookmarks and highlights are saved in `localStorage` under
`fumi:<id>`, where `id` (`reader.book.id`) is a fingerprint of the file's
contents, so the same file is recognised wherever it is loaded from.

A position points at the first character on the page (a path to a text node
and an offset), not at a page number, so it stays correct when the font
size, the window size or the device changes.

- `no-persist` attribute: keep nothing.
- `reader.storage = { get(key), set(key, value) }`: use your own store, for
  example to sync with a server. Both methods may be async; `value` is a
  JSON-serializable object `{ v, title, position, bookmarks, highlights, updated }`.
  `null` disables saving.

Keys: the left and right arrows, PageUp/PageDown and Space turn pages; with
`controls`, `t` opens the contents, `g` the page thumbnails, `/` search, `b`
toggles a bookmark, `h` highlights the selection, `r` reads aloud, `m` the toolbar and Escape closes; for
right-to-left books the left arrow goes forward. Clicking the left or right
third of the page and the mouse wheel turn pages too, and so do horizontal
swipes on touch screens.

Zoom (comics, PDF, fixed layout): pinch, Ctrl+wheel (or a trackpad pinch),
double-click the middle of the page, or `+` / `-` / `0`. While zoomed in,
drag or scroll to move around; double-click or `0` fits the page again, and
turning the page resets the zoom. PDF pages are re-rendered sharp at the
new size.

Styling: `--fumi-background`, `--fumi-color`, `--fumi-muted` and
`--fumi-margin` (reflowable) and `--fumi-spread-margin` (fixed layout)
custom properties, and `::part(status)` / `::part(spread)`.
