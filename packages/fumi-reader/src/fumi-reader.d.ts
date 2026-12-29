// Type definitions for fumi-reader: the <fumi-reader> web component.
// Kept by hand next to fumi-reader.js; test/types checks them from
// TypeScript and the browser tests check that every member exists.

// ---- CJK typography and page progression ----

/**
 * The `writing-mode` attribute: `vertical` sets the book in vertical lines
 * (縦書き, `vertical-rl`: lines run top to bottom, right to left), as most
 * Japanese and traditional Chinese books are; `horizontal` in horizontal
 * lines. Omit it to follow the book's own CSS (`writing-mode`,
 * `-epub-writing-mode`) or, for Aozora Bunko text, vertical.
 */
export type WritingMode = "vertical" | "horizontal";

/**
 * Page progression (綴じ方向). `rtl`: right-to-left binding (右綴じ), the
 * next page is on the left, as in vertical Japanese and Chinese books and
 * manga; `ltr`: left-to-right binding (左綴じ).
 */
export type PageDirection = "ltr" | "rtl";

/** `flow`: turn pages, or scroll (vertical text scrolls leftwards; comics and PDF become one strip). */
export type Flow = "paginated" | "scrolled";

/** `spread`: two-page view of fixed-layout books (`auto`: when the reader is wider than tall). */
export type SpreadMode = "auto" | "single" | "double";

/** `theme`; `auto` follows the system's light / dark setting. */
export type Theme = "light" | "sepia" | "dark" | "auto";

/** The theme in effect (`auto` resolved). */
export type ResolvedTheme = "light" | "sepia" | "dark";

/** `text-align` of paragraphs. */
export type TextAlign = "justify" | "start";

/** `margin`: a preset or a CSS inset such as `"24px 48px"`. */
export type Margin = "narrow" | "normal" | "wide" | (string & {});

/** `font-family`: `serif` (Mincho / Song / Ming), `sans-serif` (Gothic / Hei) or a CSS font list. */
export type FontFamily = "serif" | "sans-serif" | (string & {});

/**
 * Languages of the built-in controls. Any BCP 47 tag is accepted: Chinese
 * is Traditional for `zh-Hant`, `zh-TW`, `zh-HK` and `zh-MO`.
 */
export type UiLanguage = "en" | "ja" | "zh-Hans" | "zh-Hant" | "ko" | (string & {});

/**
 * The reader's attributes, typed: `setAttribute()` takes strings, so use
 * these names and values (or a framework binding built on this interface).
 * Boolean attributes are present (`true`) or absent.
 */
export interface FumiReaderAttributes {
  /** URL of the book to open. */
  src?: string;
  /** Override the book's writing mode (縦書き / 横書き). */
  "writing-mode"?: WritingMode;
  /** Override the book's page progression, e.g. for manga without metadata. */
  direction?: PageDirection;
  flow?: Flow;
  spread?: SpreadMode;
  "font-family"?: FontFamily;
  /** CSS size applied to the book's root, e.g. `"120%"`. */
  "font-size"?: string;
  /** Line spacing from 1 to 4, e.g. `"1.8"`; ruby needs about 1.7 or more to sit clear of the next line. */
  "line-height"?: string | number;
  margin?: Margin;
  "text-align"?: TextAlign;
  /** `auto` hyphenates in the book's language; CJK text breaks between characters either way. */
  hyphens?: "auto" | "none";
  theme?: Theme;
  "pdf-colors"?: "theme" | "original";
  animation?: "slide" | "none";
  "ui-lang"?: UiLanguage;
  /** URL of a TrueType/OpenType font for PDF text in fonts the file does not embed. */
  "pdf-font"?: string;
  /** Read-aloud speed, 1 = normal (0.3–4). */
  "speech-rate"?: string | number;
  /** Look-up URL for selected text; `{text}` is replaced by the selection. */
  "dictionary-url"?: string;
  controls?: boolean;
  "no-status"?: boolean;
  "no-persist"?: boolean;
  "panel-view"?: boolean;
  /** `block`: load nothing from outside the book. Set before opening. */
  "remote-content"?: "block";
}

// ---- Opening books ----

/** Formats `open()` accepts in `format` (default: detected from the contents and the file name). */
export type BookFormat =
  | "epub"
  | "fb2"
  | "fb2-zip"
  | "mobi"
  | "azw"
  | "azw3"
  | "docx"
  | "odt"
  | "rtf"
  | "doc"
  | "hwp"
  | "hwpx"
  | "djvu"
  | "mhtml"
  | "cbt"
  | "lzh"
  | "chm"
  | "umd"
  | "palmdoc"
  | "tcr"
  | "aozora"
  | "aozora-zip"
  | "text"
  | "html"
  | "html-zip"
  | "markdown"
  | "comic"
  | "cbz"
  | "cbr"
  | "cb7"
  | "pdf";

/** `book.format`: how the open book was read. */
export type OpenedFormat =
  | "epub"
  | "aozora"
  | "comic"
  | "pdf"
  | "fb2"
  | "mobi"
  | "docx"
  | "odt"
  | "rtf"
  | "doc"
  | "hwp"
  | "hwpx"
  | "djvu"
  | "mhtml"
  | "cbt"
  | "lzh"
  | "chm"
  | "umd"
  | "palmdoc"
  | "tcr"
  | "text"
  | "html"
  | "markdown";

/** What `open()` reads: a URL, a file or bytes, or image files of a comic (a picked folder). */
export type BookSource = string | URL | Blob | ArrayBuffer | ArrayBufferView | FileList | File[];

export interface OpenOptions {
  /** Skip detection. */
  format?: BookFormat;
  /** Where to start: a saved `position`, a bookmark's, or an EPUB CFI. Default: the saved position, else the beginning. */
  position?: Position | string | null;
  /**
   * For a URL: read an EPUB, CBZ or PDF in parts with HTTP range requests.
   * `"auto"` (default) when the file is 16 MiB or more; servers without
   * range support send the whole file.
   */
  partial?: boolean | "auto";
  /**
   * Comics: author-defined panels for panel view, as for `panelData`.
   * Default: the book's own `fumi-panels.json`, if any.
   */
  panels?: PanelData | string | null;
}

// ---- The open book ----

export interface TocEntry {
  label: string;
  /** Path inside the book, with a fragment; pass it to `goTo()`. */
  href: string;
  children: TocEntry[];
}

export interface Section {
  /** Path inside the book (PDF: `page-N`). */
  path: string;
  /** In the reading order (EPUB `linear="yes"`); non-linear sections are skipped by page turns. */
  linear: boolean;
  /** EPUB: the spine step of an EPUB CFI, e.g. `"/6/4[ch1]"`. */
  cfi?: string;
  /** EPUB 3: the section has a Media Overlay (recorded narration). */
  narrated?: true;
}

export interface Book {
  /** Fingerprint of the file's contents; the storage key is `fumi:<id>`. */
  id: string;
  format: OpenedFormat;
  title: string;
  /** Authors, comma-separated. */
  author: string;
  /** BCP 47 tag (`ja`, `zh-Hant`, `ko`…) when known; it picks CJK fonts, line breaking and the read-aloud voice. */
  language: string;
  /** The book's page progression: `rtl` for right-to-left binding (縦書き books, manga). */
  direction: PageDirection;
  /** Aozora Bunko: 底本 and credits as plain text lines; `""` for other formats. */
  colophon: string;
  /** Fixed layout: comics, PDF and fixed-layout EPUB (pages instead of reflowable text). */
  fixedLayout: boolean;
  /** EPUB `rendition:spread`: when fixed-layout pages pair into two-page spreads (`none` never, `both` in portrait too, `landscape` / `auto` in landscape). Absent for other formats. */
  spread?: "auto" | "none" | "landscape" | "both";
  sections: Section[];
  toc: TocEntry[];
  /** Spread placement per section: 0 auto, 1 left, 2 right, 3 alone. */
  slots: number[];
  /** Page sizes as `[w0, h0, w1, h1, …]` (comics: pixels, PDF: points). */
  sizes: number[];
  /** Relative section lengths, for whole-book progress. */
  weights: number[];
  /** Opened from a URL in parts, with range requests. */
  partial?: boolean;
}

// ---- Positions ----

/** Reflowable books: the section and page, and the page count. */
export interface ReflowLocation {
  section: number;
  page: number;
  pages: number;
}

/** Fixed layout: the spread shown and the sections (pages) on it. */
export interface FixedLocation extends ReflowLocation {
  spread: number;
  spreads: number;
  /** Section indices shown, in reading order. */
  shown: number[];
}

export type Location = ReflowLocation | FixedLocation;

/**
 * A reading position, JSON-serializable: it points at the first character
 * on the page, so it survives font, size and device changes.
 */
export interface Position {
  section: number;
  /** Fraction of the section's pages before this one. */
  fraction?: number;
  /** Path of child indices from `<body>` to the first text node on the page. */
  anchor?: number[];
  /** Character offset in that node. */
  offset?: number;
  /** EPUB: the same position as an EPUB CFI. */
  cfi?: string;
  /** 0–1 through the whole book. */
  progress?: number;
}

/** A range within a section, its ends as a highlight's: from `textBlocks()`, to `goTo()`. */
export interface TextRange {
  section: number;
  start: HighlightPoint;
  end: HighlightPoint;
}

/** One block of the book's text, from `textBlocks()`. */
export interface TextBlock extends TextRange {
  /** The text without ruby readings, white space collapsed. */
  text: string;
  /** PDF and DjVu: the line's box as fractions of the page. */
  rect?: Rect;
  /** A table cell: the table (numbered through the book), and the row and column from 0, counting spans. */
  table?: { id: number; row: number; column: number };
}

/** Targets of `goTo()`. */
export type GoToTarget =
  | Position
  | { section: number; page?: number }
  | { cfi: string }
  | SearchHit
  | TextRange
  | Bookmark
  | Highlight
  /** A TOC entry's href, a path inside the book, or `"epubcfi(…)"`. */
  | string;

/** A box: relative to the reader element in CSS pixels, unless said otherwise. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

// ---- Search, bookmarks, highlights ----

/** A full-text search match; ruby readings are not searched, case and full-/half-width forms are ignored. */
export interface SearchHit {
  section: number;
  /** Index of the match within its section. */
  occurrence: number;
  before: string;
  match: string;
  after: string;
  query: string;
}

export interface Bookmark {
  id: string;
  position: Position;
  /** Text at the top of the page. */
  label: string;
  note: string;
  /** ISO 8601. */
  created: string;
}

export type HighlightColor = "yellow" | "green" | "blue" | "pink";

/**
 * An end of a highlight. Reflowable books: the path of child indices from
 * `<body>` and the DOM offset. PDF: `path` is `[]` and `offset` counts
 * glyphs on the page (the end exclusive).
 */
export interface HighlightPoint {
  path: number[];
  offset: number;
}

export interface Highlight {
  id: string;
  /** Section (PDF: page index). */
  section: number;
  start: HighlightPoint;
  end: HighlightPoint;
  /** The text, without ruby readings (「吾輩（わがはい）は」 → 「吾輩は」); cut at 500 characters. */
  text: string;
  color: HighlightColor;
  note: string;
  created: string;
  position: Position;
  /** EPUB: the start as an EPUB CFI. */
  cfi?: string;
}

export interface Selection {
  /** The selected text, without ruby readings. */
  text: string;
  rect: Rect;
}

/** Saved per book under `fumi:<id>`. */
export interface SavedState {
  v: number;
  title: string;
  position: Position | null;
  bookmarks: Bookmark[];
  highlights: Highlight[];
  spreadShift?: boolean;
  updated: string;
}

/** A store for positions, bookmarks and highlights (default: `localStorage`). Methods may be async. */
export interface ReaderStorage {
  get(key: string): SavedState | null | undefined | Promise<SavedState | null | undefined>;
  set(key: string, value: SavedState): void | Promise<void>;
}

/** Stand-in fonts for PDF text in fonts the file does not embed: URLs of TrueType/OpenType files. */
export interface PdfFonts {
  /** Japanese sans-serif (Gothic); also Chinese and Korean sans-serif without a font of their own. */
  gothic?: string;
  /** Japanese serif (Mincho); also Chinese and Korean serif without a font of their own. */
  mincho?: string;
  /** Simplified Chinese serif (Song, e.g. SimSun). */
  "song-sc"?: string;
  /** Simplified Chinese sans-serif (Hei, e.g. SimHei). */
  "hei-sc"?: string;
  /** Traditional Chinese serif (Ming, e.g. MingLiU). */
  "ming-tc"?: string;
  /** Traditional Chinese sans-serif (Hei, e.g. Microsoft JhengHei). */
  "hei-tc"?: string;
  /** Korean serif (Batang, Myeongjo). */
  "batang-kr"?: string;
  /** Korean sans-serif (Gulim, Dotum, Gothic). */
  "gothic-kr"?: string;
  sans?: string;
  serif?: string;
  mono?: string;
}

export type PdfFontFamily = keyof PdfFonts;

/** A comic panel as fractions of the page. */
export interface Panel {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * fumi's panel metadata (version 1), the content of a comic's
 * `fumi-panels.json` sidecar: author-defined panels in reading order. A
 * page is named by its zero-based `page` index or its archive `path`.
 * Invalid entries are ignored; pages without valid ones keep detection.
 */
export interface PanelData {
  fumiPanels: 1;
  pages: Array<({ page: number; path?: never } | { path: string; page?: never }) & { panels: Panel[] }>;
}

// ---- Events ----

export interface FootnoteDetail {
  href: string;
  section: number;
  fragment: string;
  /** The note as plain text. */
  text: string;
  /** The note with plain formatting only (no attributes, images or scripts). */
  html: string;
}

export interface FumiReaderEventMap {
  /** A book was opened. */
  "fumi-load": CustomEvent<Book>;
  /** A page was shown. */
  "fumi-relocate": CustomEvent<Location>;
  "fumi-bookmarks": CustomEvent<Bookmark[]>;
  "fumi-highlights": CustomEvent<Highlight[]>;
  /** A note reference was tapped; `preventDefault()` to show it your own way. */
  "fumi-footnote": CustomEvent<FootnoteDetail>;
  /** Text was selected, or `null` when the selection went away. */
  "fumi-selection": CustomEvent<Selection | null>;
  "fumi-highlight-click": CustomEvent<{ highlight: Highlight; rect: Rect }>;
  "fumi-speech": CustomEvent<{ speaking: boolean }>;
  /** Panel view stepped; `panel` is -1 for the whole page. */
  "fumi-panel": CustomEvent<{ panel: number; count: number; page: number; source: "author" | "detected" | null }>;
  /** A PDF needs fonts it does not embed. */
  "fumi-missing-fonts": CustomEvent<{ families: PdfFontFamily[] }>;
  "fumi-error": CustomEvent<unknown>;
}

// ---- The element ----

export class FumiReader extends HTMLElement {
  static observedAttributes: string[];

  /**
   * The shown section's frame (reflowable books). Turning into the next or
   * the previous section may replace it with another frame: read it again
   * rather than keeping it.
   */
  readonly iframe: HTMLIFrameElement;

  /** The open book, or null. */
  readonly book: Book | null;
  /** Where the reader is. */
  readonly location: Location;
  /** The current position, for `goTo()` or `open(src, { position })`; null with no book. */
  readonly position: Position | null;
  /** EPUB: the position as an EPUB CFI; null for other formats. */
  readonly cfi: string | null;
  /** 0–1 through the whole book (sections weighted by length). */
  readonly progress: number;
  /** Effective page progression: the `direction` attribute, else the book's. */
  readonly direction: PageDirection;
  /** The theme in effect (`auto` resolved). */
  readonly resolvedTheme: ResolvedTheme;

  /** Opens a book. Rejects (and fires `fumi-error`) when it cannot be read. */
  open(source: BookSource, options?: OpenOptions): Promise<void>;
  next(): Promise<void>;
  prev(): Promise<void>;
  goTo(target: GoToTarget): Promise<void>;
  goToProgress(progress: number): Promise<void>;

  /** Comics, PDF and fixed layout: 1 fits the page, up to 5. */
  zoom: number;
  /** Two-page view: pair pages one later (cover alone, then 2–3, …); saved per book. */
  spreadShift: boolean;
  readonly canShiftSpreads: boolean;
  /** Object URL of a small page image (comics, PDF), or null. */
  thumbnail(index: number, width?: number): Promise<string | null>;

  /** Comics: step through each page's panels. Mirrors the `panel-view` attribute. */
  panelView: boolean;
  readonly canPanelView: boolean;
  /**
   * Author-defined panels (object or JSON text) used instead of detected ones
   * until another book opens; null goes back to the book's `fumi-panels.json`.
   */
  panelData: PanelData | string | null;
  panels(index: number): Promise<Panel[]>;

  search(query: string, options?: { limit?: number }): Promise<SearchHit[]>;
  /** Removes the search highlight and the mark on a text block. */
  clearSearch(): void;

  /**
   * The text of the whole book in reading order, one line (PDF, DjVu) or
   * paragraph, heading or table cell at a time. `goTo(block)` shows and marks
   * it. Fetches nothing but the book itself. Comics have no text.
   */
  textBlocks(): AsyncGenerator<TextBlock, void, void>;

  readonly bookmarks: Bookmark[];
  addBookmark(note?: string): Promise<Bookmark | null>;
  /** Returns whether the page is bookmarked now. */
  toggleBookmark(): Promise<boolean>;
  bookmarkHere(): Bookmark | null;
  removeBookmark(id: string): Promise<void>;

  readonly selection: Selection | null;
  clearSelection(): void;
  readonly highlights: Highlight[];
  /** Highlights the selection; null when nothing is selected. EPUB, Aozora Bunko and PDF. */
  addHighlight(options?: { color?: HighlightColor; note?: string }): Promise<Highlight | null>;
  updateHighlight(id: string, changes: { color?: HighlightColor; note?: string }): Promise<Highlight | null>;
  removeHighlight(id: string): Promise<void>;

  hideFootnote(): void;

  /** Reflowable text with narration or speech synthesis. */
  readonly canSpeak: boolean;
  /** The book has its own narration (EPUB Media Overlays). */
  readonly narrated: boolean;
  readonly speaking: boolean;
  /** Reads aloud from the top of the page; ruby words are spoken by their reading. Resolves when it stops. */
  speak(): Promise<void>;
  stopSpeaking(): void;

  /** Where positions, bookmarks and highlights are saved; null saves nothing. */
  storage: ReaderStorage | null;
  pdfFonts: PdfFonts;

  connectedCallback(): void;
  disconnectedCallback(): void;
  attributeChangedCallback(name: string, old: string | null, value: string | null): void;

  addEventListener<K extends keyof FumiReaderEventMap>(type: K, listener: (this: FumiReader, ev: FumiReaderEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener<K extends keyof HTMLElementEventMap>(type: K, listener: (this: FumiReader, ev: HTMLElementEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
  removeEventListener<K extends keyof FumiReaderEventMap>(type: K, listener: (this: FumiReader, ev: FumiReaderEventMap[K]) => unknown, options?: boolean | EventListenerOptions): void;
  removeEventListener<K extends keyof HTMLElementEventMap>(type: K, listener: (this: FumiReader, ev: HTMLElementEventMap[K]) => unknown, options?: boolean | EventListenerOptions): void;
  removeEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | EventListenerOptions): void;
}

/** CSS colours of the highlight colours. */
export const HIGHLIGHT_COLORS: Record<HighlightColor, string>;

declare global {
  interface HTMLElementTagNameMap {
    "fumi-reader": FumiReader;
  }
}
