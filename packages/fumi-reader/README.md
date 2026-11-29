# fumi-reader

`<fumi-reader>`: a fast, embeddable e-book reader web component with
first-class CJK typography (vertical writing, ruby, right-to-left books).
Parsing runs in Rust compiled to WebAssembly, in a worker. Not published to
npm yet; see the [repository README](../../README.md).

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader/dist/fumi-reader.js"></script>
<fumi-reader src="/books/neko.zip" style="height: 80vh"></fumi-reader>
```

Supported now:

- EPUB 2/3, reflowable (paginated along the book's writing mode) and fixed
  layout (pages scaled to fit, two-page spreads from `page-spread-*`)
- Aozora Bunko text, as `.txt` (UTF-8 or Shift_JIS) or the distributed
  `.zip` with illustrations
- Comics: CBZ / ZIP of images (JPEG, PNG, GIF, WebP, AVIF, BMP) or a folder
  of image files. Pages are in natural order (`p2` before `p10`); the
  cover and landscape (already two-page) scans are shown alone; right-to-left
  reading comes from `ComicInfo.xml` (`Manga` = `YesAndRightToLeft`) or the
  `direction` attribute.

## Attributes

| Attribute | Meaning |
| --- | --- |
| `src` | URL of the book to open |
| `writing-mode` | `vertical` or `horizontal` to override the book; omit to follow it |
| `font-size` | CSS size applied to the book's root, e.g. `120%` |
| `direction` | `rtl` or `ltr` to override the book's page progression (e.g. for manga without metadata) |
| `spread` | `auto` (two pages when the reader is wider than tall), `single` or `double`; fixed-layout books only |
| `no-status` | Hide the page indicator |

## API

```js
const reader = document.querySelector("fumi-reader");
await reader.open(fileOrBlobOrUrlOrBytes);   // optional { format: "epub" | "aozora" | "comic" }
await reader.open(input.files);              // a folder of images (<input webkitdirectory>)
reader.book;        // { title, author, language, direction, sections, toc, ... }
reader.next(); reader.prev();
reader.goTo(reader.book.toc[0].href);        // or { section, page }
reader.location;    // { section, page, pages }; fixed layout adds { spread, spreads, shown }
```

Events: `fumi-load` (book opened), `fumi-relocate` (page shown, detail is
the location), `fumi-error`.

Keys: the left and right arrows, PageUp/PageDown and Space turn pages; for right-to-left books the
left arrow goes forward. Clicking the left or right third of the page and
the mouse wheel turn pages too.

Styling: `--fumi-background`, `--fumi-color`, `--fumi-muted` and
`--fumi-margin` (reflowable) and `--fumi-spread-margin` (fixed layout)
custom properties, and `::part(status)` / `::part(spread)`.
