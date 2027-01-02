// @ts-check
/**
 * <fumi-reader>: an embeddable e-book reader.
 *
 * Parsing and conversion run in Rust/WebAssembly inside a Web Worker; this
 * file only moves pages around. Each section is shown in a sandboxed iframe
 * (the book's scripts removed and blocked by a content security policy) and
 * paginated with CSS multi-column layout: columns run
 * left/right for horizontal text and top/bottom for vertical text, so pages
 * always break between lines.
 *
 * Fixed-layout books (comics and fixed-layout EPUB) are shown a page or a
 * two-page spread at a time instead: images directly, EPUB pages as iframes
 * scaled to fit.
 *
 * Attributes: src, writing-mode ("vertical" | "horizontal"), font-size (CSS
 * length or percentage), direction ("ltr" | "rtl", overrides the book),
 * spread ("auto" | "single" | "double"), theme ("light" | "sepia" | "dark" |
 * "auto", which follows the system), pdf-colors ("theme" | "original"),
 * controls (built-in toolbar, contents, search and bookmarks panels),
 * animation ("slide" | "none"), speech-rate (read-aloud speed, 1 = normal),
 * pdf-font (URL of a TrueType/OpenType font for text in fonts a PDF does
 * not embed; see also the pdfFonts property),
 * flow ("paginated" | "scrolled": scroll through each section instead of
 * turning pages; comics and PDF become one vertical strip of pages), font-family ("serif" | "sans-serif" | a CSS font list), line-height
 * (number), margin ("narrow" | "normal" | "wide" | CSS inset), text-align
 * ("justify" | "start"), hyphens ("auto" | "none"), dictionary-url (lookup URL for selected text, "{text}" is replaced),
 * no-status, no-persist.
 * Events: fumi-load, fumi-relocate, fumi-bookmarks, fumi-highlights,
 * fumi-footnote (cancelable: the built-in note pop-up), fumi-selection, fumi-highlight-click, fumi-speech, fumi-missing-fonts,
 * fumi-error.
 *
 * The reading position, bookmarks and highlights of each book are saved (by default in
 * localStorage, keyed by a fingerprint of the file's contents) and the
 * position is restored when the same book is opened again. Positions point
 * at a character in the text, so they survive font size and window changes.
 */

import { fetchAhead } from "./range.js";
import { Controls } from "./ui.js";
import { stringsOf, translator } from "./i18n.js";
import { STYLE, THEMES, MARGINS, typographyCss } from "./styles.js";
import { findMatches, nodePath, nodeAt, cfiSteps, cfiSplit, cfiParse, cfiResolve, rangeText } from "./positions.js";
import { glyphAt, spanRects, spanText, wordAt, GENERIC_PDF_FONT, SEPARATORS } from "./pdf-text.js";
import { safeBlob, sanitizeDocument, emptyNoscripts, addPolicy, serializeHtml } from "./sanitize.js";
import { isNoteref, noteOf, sanitizeNote } from "./footnotes.js";
import { ReadAloud } from "./read-aloud.js";
import { Strip } from "./strip.js";
import { textBlocks } from "./text-blocks.js";

export { glyphAt, spanRects, spanText, wordAt };

/** @typedef {import("./pdf-text.js").PdfGlyphs} PdfGlyphs */

const XHTML_NS = "http://www.w3.org/1999/xhtml";
const XML_NS = "http://www.w3.org/XML/1998/namespace";
const XLINK_NS = "http://www.w3.org/1999/xlink";
// Not `new URL("./worker.js", import.meta.url)`: bundlers would copy the
// worker as a plain file, apart from the one they build for `createWorker`.
const HERE = import.meta.url;

let warmed = false;

/**
 * Starts fetching what the worker loads once it runs (its modules and the
 * core WASM) into the HTTP cache, so that they do not wait for it, one
 * round trip after another.
 */
function warmWorker() {
  if (warmed) return;
  warmed = true;
  for (const file of ["./range.js", "./wasm/fumi_wasm.js", "./wasm/fumi_wasm_bg.wasm"]) {
    // Read to the end, so that the response is kept.
    fetch(new URL(file, import.meta.url))
      .then((res) => res.arrayBuffer())
      .catch(() => {});
  }
}

/**
 * A section's document with everything that could run removed.
 * @param {string} html
 */
function parseContent(html) {
  let type = "application/xhtml+xml";
  let doc = new DOMParser().parseFromString(html, type);
  // Not XML, or an <html> root in no namespace (HTML written without
  // xmlns, which would show as bare text): read as HTML. SVG documents stay.
  const bare = doc.documentElement.namespaceURI === null && doc.documentElement.localName.toLowerCase() === "html";
  if (doc.getElementsByTagName("parsererror").length || bare) {
    type = "text/html";
    doc = new DOMParser().parseFromString(html, type);
  }
  // The book's own scripts never run. The section frame allows scripts
  // only so that the reader's listeners fire in it (WebKit runs no event
  // listeners at all in a frame sandboxed without allow-scripts, so taps,
  // swipes and selection did nothing in Safari). Everything that could
  // run is removed, and a content security policy blocks whatever is left.
  sanitizeDocument(doc);
  // Parsed here with scripting off, a <noscript> holds markup; the frame
  // reads it as raw text, which its own contents could end early.
  if (type === "text/html") emptyNoscripts(doc);
  return { doc, type };
}

/**
 * A section's document as the frame will read it, without its resources:
 * nodes are where `#prepare` leaves them, and nothing is loaded.
 * @param {string} html
 */
function shownDocument(html) {
  const { doc, type } = parseContent(html);
  addPolicy(doc, CSP);
  const text = type === "text/html" ? serializeHtml(doc, CSP) : new XMLSerializer().serializeToString(doc);
  return new DOMParser().parseFromString(text, type);
}

/** Whether a format is shown as rendered pages with a text layer. @param {string | undefined} format */
const paged = (format) => format === "pdf" || format === "djvu";

let warmedPdf = false;

/** Starts fetching the PDF module, for a book that looks like a PDF. */
function warmPdf() {
  if (warmedPdf) return;
  warmedPdf = true;
  for (const file of ["./wasm/fumi_pdf_wasm.js", "./wasm/fumi_pdf_wasm_bg.wasm"]) {
    fetch(new URL(file, import.meta.url))
      .then((res) => res.arrayBuffer())
      .catch(() => {});
  }
}

function createWorker() {
  warmWorker();
  // Module workers must be same-origin. When this file is served from a CDN,
  // start the worker from a same-origin blob that imports the real module.
  const url = new URL("./worker.js", HERE);
  if (url.origin === location.origin) {
    // Written out in full: bundlers (Vite, webpack) find the worker, its
    // modules and its WASM files by this expression.
    return new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  }
  const boot = new Blob([`import ${JSON.stringify(url.href)};`], { type: "text/javascript" });
  return new Worker(URL.createObjectURL(boot), { type: "module" });
}

class Rpc {
  /** @param {Worker} worker */
  constructor(worker) {
    this.worker = worker;
    this.seq = 0;
    /** @type {Map<number, {resolve: (v: any) => void, reject: (e: Error) => void}>} */
    this.pending = new Map();
    /** A trap inside WebAssembly leaves its memory unusable: the next book gets a new worker. */
    this.broken = false;
    /** Why the worker cannot run, once known. @type {Error | null} */
    this.failed = null;
    let answered = false;
    // A worker or one of its modules that cannot be loaded (a missing file,
    // a server's HTML fallback, a content security policy) never answers.
    worker.onerror = () => {
      if (answered) return;
      this.broken = true;
      this.failed = new Error("cannot load the reader's worker: check that worker.js and the files next to it are served, and that the Content-Security-Policy allows them");
      for (const p of this.pending.values()) p.reject(this.failed);
      this.pending.clear();
    };
    worker.onmessage = (e) => {
      answered = true;
      const { id, ok, value, error, fatal } = e.data;
      if (fatal) this.broken = true;
      const p = this.pending.get(id);
      if (!p) return;
      this.pending.delete(id);
      ok ? p.resolve(value) : p.reject(new Error(error));
    };
  }

  /** @param {string} type @param {object} msg @param {Transferable[]} [transfer] */
  call(type, msg = {}, transfer = []) {
    if (this.failed) return Promise.reject(this.failed);
    const id = ++this.seq;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.worker.postMessage({ id, type, ...msg }, transfer);
    });
  }
}

// Space between page columns. It is never on screen (the viewport is one
// column wide) but keeps glyph overhang, such as the tail of a "j" that
// starts a line, from bleeding into the neighbouring page.
const GAP = 64;

/**
 * Where positions and bookmarks are kept. Methods may return promises.
 * @typedef {{ get(key: string): any, set(key: string, value: any): any }} FumiStorage
 */

/** @type {FumiStorage} */
const LOCAL_STORAGE = {
  get(key) {
    try {
      return JSON.parse(localStorage.getItem(key) || "null");
    } catch {
      return null;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(key, JSON.stringify(value));
    } catch {
      // Private mode or quota exceeded: positions are simply not kept.
    }
  },
};

/** The system's dark-mode preference, for `theme="auto"`. */
const DARK_QUERY = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;

/** Highlight colours: background painted over the text, by name. */
export const HIGHLIGHT_COLORS = /** @type {Record<string, string>} */ ({
  yellow: "rgba(255, 212, 0, 0.42)",
  green: "rgba(98, 214, 120, 0.40)",
  blue: "rgba(96, 165, 250, 0.40)",
  pink: "rgba(255, 112, 170, 0.36)",
});

const IMAGE_NAME = /\.(?:jpe?g|png|gif|webp|avif|bmp)$/i;
/** How many spreads to keep decoded on each side of the current one. */
const KEEP = 3;

const CSP = "script-src 'none'; object-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; base-uri 'none'; form-action 'none'";
/** Added for `remote-content="block"`: nothing from outside the book loads. */
const CSP_LOCAL = "default-src blob: data:; style-src blob: data: 'unsafe-inline'";
/** Links in a section, SVG `xlink:href` ones included. */
const LINKS = "a[*|href], area[href]";
const ABSOLUTE = /^(?:[a-z][a-z0-9+.-]*:|#|\/\/)/i;
/** Declarations that the worker gives a standard form. */
const EPUB_CSS = /-(?:epub|webkit)-/i;
const CSS_URL = /url\(\s*(?:"([^"\n]*)"|'([^'\n]*)'|([^\s'"()]+))\s*\)|@import\s+(['"])([^'"\n]+)\4/g;

export class FumiReader extends HTMLElement {
  static observedAttributes = ["src", "flow", "writing-mode", "font-size", "font-family", "line-height", "margin", "text-align", "hyphens", "direction", "spread", "theme", "controls", "pdf-font", "panel-view", "remote-content"];

  /** The theme in effect: `auto` resolved against the system setting. */
  get resolvedTheme() {
    const t = this.getAttribute("theme");
    if (t === "auto") return DARK_QUERY?.matches ? "dark" : "light";
    return t === "sepia" || t === "dark" ? t : "light";
  }

  /**
   * Applies the theme without laying the book out again (colours do not
   * move text): marks the host for the PDF styles and rewrites the book
   * page's colour rules.
   */
  #applyTheme = () => {
    const theme = this.resolvedTheme;
    if (this.dataset.theme !== theme) this.dataset.theme = theme;
    const doc = this.iframe?.contentDocument;
    const style = doc?.getElementById("fumi-theme");
    if (!style) return;
    const c = THEMES[theme];
    let css = c ? `html, body { color: ${c.color} !important; background: transparent !important; }\na:link, a:visited { color: ${c.link} !important; }\n` : "";
    // A colour scheme matching the host's keeps the iframe from painting an opaque backdrop.
    css += `:root { color-scheme: ${theme === "dark" ? "dark" : "light"}; }\n`;
    if (style.textContent !== css) style.textContent = css;
  };

  #rpc = /** @type {Rpc | null} */ (null);
  #book = /** @type {any} */ (null);
  #section = 0;
  #page = 0;
  #pages = 1;
  /**
   * The direction the section advances in on screen: "y" (down: vertical
   * text when paginated, horizontal text when scrolled), "x" (rightwards) or
   * "-x" (leftwards: right-to-left text when paginated, vertical-rl text
   * when scrolled).
   * @type {"y" | "x" | "-x"}
   */
  #axis = "x";
  /** Distance between the starts of two pages along the axis, in pixels. */
  #stride = 1;
  #scrolled = false;
  #scrollTimer = 0;
  #lastScroll = 0;
  #token = 0;
  #docUrl = "";
  /** @type {Map<string, Promise<string>>} resource path -> blob URL */
  #urls = new Map();
  #lastWheel = 0;
  /** Zoom of fixed-layout pages (1 = fit) and the pan offset in pixels. */
  #zoom = 1;
  #pan = { x: 0, y: 0 };
  /** Panels found on each comic page, as page fractions. @type {Map<number, {x: number, y: number, w: number, h: number}[]>} */
  #panels = new Map();
  /** The panel shown in panel view, or -1 for the whole spread. */
  #panel = -1;
  /** The book's own panel sidecar (fumi-panels.json), as text or null. */
  #bookPanelData = /** @type {string | null} */ (null);
  /** Panel metadata set with `panelData` or `open(…, { panels })`. */
  #userPanelData = /** @type {unknown} */ (null);
  /** Author-defined panels per page, validated, or null to detect them. */
  #authorPanels = /** @type {Map<number, {x: number, y: number, w: number, h: number}[]> | null} */ (null);
  /** Settled once `#authorPanels` is up to date. */
  #panelsRead = Promise.resolve();
  /** Active pointers on the spread, for drag and pinch. @type {Map<number, { x: number, y: number }>} */
  #pointers = new Map();
  #gesture = { zoom: 1, dist: 0, moved: false };
  #zoomTimer = 0;
  #resize = /** @type {ResizeObserver | null} */ (null);
  // Fixed-layout (paged) state.
  #paged = false;
  /** An EPUB holding both reflowable and fixed-layout sections: the mode follows the section shown. */
  #mixed = false;
  /** @type {number[][]} section indices shown together, in reading order */
  #spreads = [];
  #spread = 0;
  #double = false;
  /** @type {ElementInternals | null} */
  #internals = null;
  /** Two-page spreads pair one page later (saved per book). */
  #shift = false;
  /** @type {File[] | null} pages opened from local image files */
  #files = null;
  /** @type {Map<number, string>} */
  #fileUrls = new Map();
  /**
   * Rendered PDF pages: index → { px: rendered pixel size key, bitmap }.
   * @type {Map<number, { px: string, bitmap: Promise<{ width: number, height: number, bitmap: ImageBitmap, missing: string[] }> }>}
   */
  #pdfPages = new Map();
  #pdfRefresh = 0;
  /** Thumbnail object URLs by page. @type {Map<number, Promise<string | null>>} */
  #thumbs = new Map();
  /** @type {Record<string, string>} */
  #pdfFonts = {};
  /** Font loads already started, by family and URL. @type {Map<string, Promise<boolean>>} */
  #fontLoads = new Map();
  /** Families reported missing (once per book). */
  #reportedFonts = new Set();
  /** Stand-in font families each PDF page needs, by page. @type {Map<number, Promise<string[]>>} */
  #neededFonts = new Map();
  /** Text layers of PDF pages, by page (loaded as pages are shown). @type {Map<number, Promise<PdfGlyphs>>} */
  #glyphLoads = new Map();
  /** @type {Map<number, PdfGlyphs>} */
  #glyphs = new Map();
  /**
   * Text selected on a PDF page: glyphs from `min(a0, focus)` to
   * `max(a1, focus)` (a0..a1: where the selection started).
   * @type {{ page: number, a0: number, a1: number, focus: number } | null}
   */
  #pdfSel = null;
  /** A text drag on a PDF page in progress (or just ended). @type {{ wrap: HTMLElement, page: number, id: number, x: number, y: number, moved: boolean, anchor?: number } | null} */
  #textDrag = null;
  /** A touch held on PDF text, which selects a word when held long enough. @type {{ timer: number, id: number, x: number, y: number } | null} */
  #press = null;
  // Persistence.
  /** @type {FumiStorage | null | undefined} undefined: the default */
  #storage = undefined;
  /** @type {any[]} */
  #bookmarks = [];
  /** @type {any[]} */
  #highlights = [];
  /** The last non-empty text selection in the book. @type {Range | null} */
  #selRange = null;
  #selTimer = 0;
  #saveTimer = 0;
  /** @type {{ query: string } | null} */
  #search = null;
  /** How many times `open()` has been called. */
  #opened = 0;
  /**
   * The range marked by the last `goTo()` of a text block.
   * @type {{ section: number, start: { path: number[], offset: number }, end: { path: number[], offset: number } } | null}
   */
  #target = null;
  /** @type {Controls | null} */
  #controls = null;
  #touch = { x: 0, y: 0, t: 0, n: 0 };
  /** When a touch on a section was last handled as a tap, so that its click is ignored. */
  #tapped = -Infinity;
  /** Where that tap was, in the frame's coordinates. */
  #tapPoint = { x: 0, y: 0 };
  #animating = false;

  constructor() {
    super();
    // The reader is a labelled region (named after the book once one opens).
    this.#internals = this.attachInternals?.() ?? null;
    if (this.#internals) {
      this.#internals.role = "region";
      this.#internals.ariaRoleDescription = "book reader";
      this.#internals.ariaLabel = "Book";
    }
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${STYLE}</style><div class="page"><iframe sandbox="allow-same-origin allow-scripts" title="Book"></iframe></div><div class="spread" part="spread"></div><div class="strip" part="strip"></div><div class="status" part="status" role="status" aria-live="polite" aria-atomic="true"></div><div class="note-pop" part="footnote" role="dialog" aria-label="Note" hidden><div class="body"></div><div class="actions"><button class="go">Go to note</button><button class="close">Close</button></div></div>`;
    this.spreadBox = /** @type {HTMLElement} */ (root.querySelector(".spread"));
    this.spreadBox.addEventListener("click", (e) => {
      if (this.#gesture.moved) return;
      if (this.#pdfSel) return this.clearSelection();
      const r = this.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width;
      // Zoomed in, the sides of the page are content to look at, not buttons.
      // (In panel view the sides still step through the panels.)
      const turns = this.#zoom === 1 || this.#panel >= 0;
      if (x < 1 / 3 && turns) this.#turn("left");
      else if (x > 2 / 3 && turns) this.#turn("right");
      else if (x >= 1 / 3 && x <= 2 / 3) this.#controls?.toggle();
    });
    this.spreadBox.addEventListener("dblclick", (e) => {
      const r = this.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width;
      if (this.#zoom > 1) this.#setZoom(1);
      else if (x >= 1 / 3 && x <= 2 / 3) this.#setZoom(2.5, e.clientX, e.clientY);
    });
    this.spreadBox.addEventListener("wheel", (e) => this.#onWheel(e), { passive: false });
    this.#wirePointers(this.spreadBox);
    this.#wireSwipe(this.spreadBox);
    this.notePop = /** @type {HTMLElement} */ (root.querySelector(".note-pop"));
    this.notePop.querySelector(".close")?.addEventListener("click", () => this.hideFootnote());
    this.notePop.querySelector(".go")?.addEventListener("click", () => {
      const href = this.notePop.dataset.href || "";
      this.hideFootnote();
      if (href) this.#follow(href);
    });
    this.stripBox = /** @type {HTMLElement} */ (root.querySelector(".strip"));
    this.stripBox.addEventListener("scroll", () => this.#strip.onScroll(), { passive: true });
    this.stripBox.addEventListener("click", (e) => {
      if (this.#pdfSel) return this.clearSelection();
      const r = this.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width;
      if (x < 1 / 3) this.#turn("left");
      else if (x > 2 / 3) this.#turn("right");
      else this.#controls?.toggle();
    });
    this.iframe = /** @type {HTMLIFrameElement} */ (root.querySelector("iframe"));
    this.status = /** @type {HTMLElement} */ (root.querySelector(".status"));
    this.pageBox = /** @type {HTMLElement} */ (root.querySelector(".page"));
    // Taps on the page margins, around the book's frame, turn pages too:
    // on a phone the edges of the screen are where the thumb goes.
    this.addEventListener("click", (e) => {
      const t = e.composedPath()[0];
      if ((t !== this && t !== this.pageBox) || this.#paged || this.#strip.active || !this.#book) return;
      // WebKit can send the click of a tap already handled in the book's
      // frame (late, and to the element around it) instead.
      const f = this.iframe.getBoundingClientRect();
      if (performance.now() - this.#tapped < 1000 && Math.hypot(e.clientX - f.left - this.#tapPoint.x, e.clientY - f.top - this.#tapPoint.y) < 24) return;
      if (!this.notePop.hidden) return this.hideFootnote();
      const r = this.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width;
      if (x < 1 / 3) this.#turn("left");
      else if (x > 2 / 3) this.#turn("right");
      else this.#controls?.toggle();
    });
    this.addEventListener("keydown", (e) => this.#onKey(e));
    // Copy text selected on a PDF page.
    this.addEventListener("copy", (e) => {
      const sel = this.#pdfSel && this.#pdfSelection();
      if (!sel || !e.clipboardData) return;
      e.clipboardData.setData("text/plain", sel.text);
      e.preventDefault();
    });
  }

  connectedCallback() {
    // Focusable for the keyboard. Set here, not in the constructor, so that
    // document.createElement("fumi-reader") works (a new element must not
    // have attributes).
    if (!this.hasAttribute("tabindex")) this.tabIndex = 0;
    // The footnote pop-up's labels, in the user's language.
    const t = translator(stringsOf(this));
    this.notePop.setAttribute("aria-label", t("Note"));
    /** @type {HTMLElement} */ (this.notePop.querySelector(".go")).textContent = t("Go to note");
    /** @type {HTMLElement} */ (this.notePop.querySelector(".close")).textContent = t("Close");
    if (this.hasAttribute("controls")) this.#controls ??= new Controls(this, /** @type {ShadowRoot} */ (this.shadowRoot));
    this.#resize = new ResizeObserver(() => this.#relayout());
    this.#resize.observe(this);
    // The page area can change without the element resizing (controls and
    // the status line shown or hidden): pages sized to the display area
    // (device-width / device-height) follow it.
    this.#resize.observe(this.spreadBox);
    DARK_QUERY?.addEventListener("change", this.#applyTheme);
    this.#applyTheme();
    // Save a pending position while the page (and the book's iframe) still exists.
    addEventListener("pagehide", this.#onPageHide);
  }

  #onPageHide = () => this.#flushSave();

  disconnectedCallback() {
    removeEventListener("pagehide", this.#onPageHide);
    DARK_QUERY?.removeEventListener("change", this.#applyTheme);
    this.stopSpeaking();
    this.#flushSave();
    this.#resize?.disconnect();
    this.#rpc?.worker.terminate();
    this.#rpc = null;
    this.#clearUrls();
    this.#clearPaged();
  }

  /** @param {string} name @param {string | null} old @param {string | null} value */
  attributeChangedCallback(name, old, value) {
    if (old === value) return;
    if (name === "controls") {
      if (value !== null) this.#controls ??= new Controls(this, /** @type {ShadowRoot} */ (this.shadowRoot));
      return;
    }
    if (name === "pdf-font") return this.#retryFonts();
    if (name === "theme") return this.#applyTheme();
    if (name === "panel-view") {
      if (this.#panel >= 0) this.#setZoom(1);
      this.#panel = -1;
      return;
    }
    // Read as each section is prepared: set it before opening a book.
    if (name === "remote-content") return;
    if (name === "margin") this.#applyMargin();
    if (name === "src" && value) this.open(value).catch(() => {});
    else if (this.#book && this.#paged && (name === "direction" || name === "spread" || name === "flow")) this.#repaginate();
    else if (this.#book) this.#relayout();
  }

  /**
   * Fonts for text in fonts a PDF names but does not embed, by family:
   * `{ gothic, mincho, sans, serif, mono }` and, for Chinese and Korean,
   * `"song-sc"`, `"hei-sc"`, `"ming-tc"`, `"hei-tc"`, `"batang-kr"` and
   * `"gothic-kr"` (URLs of TrueType/OpenType fonts). A font is downloaded
   * only when a page needs it. A Chinese or Korean family without a font
   * uses `mincho` (serif) or `gothic` (sans-serif); a font of any family
   * also stands in for families without one. The `pdf-font` attribute
   * sets one font for all.
   * @param {Record<string, string>} fonts
   */
  set pdfFonts(fonts) {
    this.#pdfFonts = { ...fonts };
    this.#retryFonts();
  }

  /** Fetches fonts for families already reported missing, now that some are set. */
  #retryFonts() {
    if (!paged(this.#book?.format) || !this.#reportedFonts.size) return;
    const families = [...this.#reportedFonts];
    this.#reportedFonts.clear();
    this.#needFonts(families);
  }

  get pdfFonts() {
    return { ...this.#pdfFonts };
  }

  /** Metadata of the open book (title, author, direction, toc…). */
  get book() {
    return this.#book;
  }

  /** Current position: section index, page within the section and page count. */
  get location() {
    if (this.#paged) {
      return {
        section: this.#section,
        page: 0,
        pages: 1,
        spread: this.#spread,
        spreads: this.#spreads.length,
        shown: this.#spreads[this.#spread] ?? [],
      };
    }
    return { section: this.#section, page: this.#page, pages: this.#pages };
  }

  /**
   * The current reading position, serializable as JSON. Pass it to `goTo()`
   * or `open(src, { position })` to return here.
   */
  get position() {
    if (!this.#book) return null;
    const n = this.#book.sections.length;
    if (this.#paged && !this.#mixed) return { section: this.#section, progress: n > 1 ? this.#section / (n - 1) : 0 };
    const fraction = this.#pages > 1 ? this.#page / this.#pages : 0;
    const anchor = this.#captureAnchor();
    const cfi = this.#cfiAt(this.#section, anchor && cfiSteps(anchor.node, anchor.offset));
    return {
      section: this.#section,
      fraction,
      ...(anchor && { anchor: anchor.path, offset: anchor.offset }),
      ...(cfi && { cfi }),
      progress: this.progress,
    };
  }

  /**
   * The current location as an EPUB CFI (`epubcfi(/6/4[ch1]!/4/2/1:10)`),
   * for exchanging positions with other EPUB readers; null for other formats.
   * `goTo()` and `open(src, { position })` accept one back.
   */
  get cfi() {
    if (!this.#book) return null;
    if (this.#paged) return this.#cfiAt(this.location.section, null);
    const anchor = this.#captureAnchor();
    return this.#cfiAt(this.#section, anchor && cfiSteps(anchor.node, anchor.offset));
  }

  /**
   * @param {number} section
   * @param {{ steps: string[], offset: number | null } | null} point
   */
  #cfiAt(section, point) {
    const base = this.#book?.sections[section]?.cfi;
    if (!base) return null;
    if (!point) return `epubcfi(${base})`;
    return `epubcfi(${base}!${point.steps.join("")}${point.offset === null ? "" : `:${point.offset}`})`;
  }

  /**
   * An EPUB CFI as a position: the section, plus the path in its document,
   * resolved once the document is loaded. A range CFI names its start.
   * @param {string} cfi
   * @returns {{ section: number, cfi: string } | null}
   */
  #fromCfi(cfi) {
    const m = /^\s*epubcfi\((.*)\)\s*$/s.exec(cfi);
    if (!m || !this.#book) return null;
    const parts = cfiSplit(m[1], ",");
    const [pkg, ...rest] = cfiSplit(parts.length === 3 ? parts[0] + parts[1] : parts[0], "!");
    const spine = cfiParse(pkg).steps;
    const item = spine[1];
    if (!item) return null;
    const sections = this.#book.sections;
    let section = sections.findIndex((/** @type {any} */ s) => s.cfi && cfiParse(s.cfi).steps[1]?.index === item.index);
    if (item.id) {
      const byId = sections.findIndex((/** @type {any} */ s) => s.cfi && cfiParse(s.cfi).steps[1]?.id === item.id);
      if (byId >= 0) section = byId;
    }
    return section < 0 ? null : { section, cfi: rest.join("!") };
  }

  /** How far through the book the current page is, from 0 to 1. */
  get progress() {
    if (!this.#book) return 0;
    const n = this.#book.sections.length;
    if (this.#paged && !this.#mixed) return n > 1 ? this.#section / (n - 1) : 0;
    const w = this.#weights();
    const total = w.reduce((a, b) => a + b, 0);
    const done = w.slice(0, this.#section).reduce((a, b) => a + b, 0);
    const within = this.#pages > 1 ? this.#page / (this.#pages - 1) : 0;
    return Math.min(1, (done + within * w[this.#section]) / total);
  }

  /**
   * Goes to a point in the book from 0 (start) to 1 (end), weighting
   * sections by their length.
   * @param {number} progress
   */
  async goToProgress(progress) {
    if (!this.#book) return;
    this.stopSpeaking();
    const n = this.#book.sections.length;
    const p = Math.min(1, Math.max(0, progress));
    if (this.#paged && !this.#mixed) return this.#renderSpread(this.#spreadOf(Math.round(p * (n - 1))));
    const w = this.#weights();
    let target = p * w.reduce((a, b) => a + b, 0);
    let i = 0;
    while (i < n - 1 && target > w[i]) target -= w[i++];
    const within = Math.min(1, target / w[i]);
    if (i === this.#section) return this.#show(Math.round(within * (this.#pages - 1)));
    await this.#render(i, { fraction: within });
  }

  #weights() {
    const w = this.#book.weights;
    return Array.isArray(w) && w.length === this.#book.sections.length ? w : this.#book.sections.map(() => 1);
  }

  /**
   * Searches the whole book. Each result has the section, the match with
   * some text around it, and can be passed to `goTo()` to show and
   * highlight it. Ruby readings are not searched; case and full-/half-width
   * forms are ignored.
   * @param {string} query
   * @param {{ limit?: number }} [options]
   */
  async search(query, { limit = 200 } = {}) {
    if (!this.#book || !query.trim()) return [];
    const hits = await this.#call("search", { query, limit });
    return hits.map((/** @type {any} */ h) => ({ ...h, query }));
  }

  /**
   * The text of the whole book in reading order, one block at a time: lines
   * of a PDF or DjVu page, paragraphs, headings and table cells elsewhere.
   * Ruby readings are left out. Each block can be passed to `goTo()` to
   * show and mark it. Nothing is fetched but the book itself (the rest of
   * one opened from a URL in parts). Ends early when another book opens.
   * Comics have no text.
   * @returns {AsyncGenerator<{ section: number, start: { path: number[], offset: number }, end: { path: number[], offset: number }, text: string, rect?: { x: number, y: number, width: number, height: number }, table?: { id: number, row: number, column: number } }, void, void>}
   */
  async *textBlocks() {
    const book = this.#book;
    if (!book || book.format === "comic") return;
    // Another book may be opening before `this.book` changes.
    const opened = this.#opened;
    const stale = () => opened !== this.#opened;
    const count = { tables: 0 };
    for (let section = 0; section < book.sections.length; section++) {
      if (stale()) return;
      let blocks;
      if (paged(book.format)) {
        const glyphs = /** @type {PdfGlyphs} */ (await this.#call("glyphs", { index: section }));
        blocks = [];
        for (let from = 0, i = 1; i <= glyphs.text.length; i++) {
          if (i < glyphs.text.length && glyphs.sep[i] !== "n") continue;
          const text = spanText(glyphs, from, i - 1).trim();
          const [box] = spanRects(glyphs, from, i - 1);
          if (text && box) {
            const [x, y, width, height] = box;
            blocks.push({ start: { path: [], offset: from }, end: { path: [], offset: i }, text, rect: { x, y, width, height } });
          }
          from = i;
        }
      } else {
        const { html } = await this.#call("section", { index: section });
        if (stale()) return;
        blocks = textBlocks(shownDocument(html), count);
      }
      for (const block of blocks) {
        if (stale()) return;
        yield { section, ...block };
      }
    }
  }

  /** Removes the search highlight and the mark on a text block. */
  clearSearch() {
    this.#search = null;
    this.#unmark();
    this.iframe.contentWindow?.CSS?.highlights?.delete("fumi-search");
    for (const el of /** @type {ShadowRoot} */ (this.shadowRoot).querySelectorAll(".hit")) el.remove();
  }

  /** Bookmarks of the open book, oldest first. */
  get bookmarks() {
    return this.#bookmarks.map((b) => ({ ...b }));
  }

  /**
   * Where positions and bookmarks are saved: an object with `get(key)` and
   * `set(key, value)` (either may return a promise), or null to disable.
   * Defaults to localStorage unless the `no-persist` attribute is set.
   */
  get storage() {
    if (this.#storage !== undefined) return this.#storage;
    return this.hasAttribute("no-persist") ? null : LOCAL_STORAGE;
  }

  set storage(value) {
    this.#storage = value;
  }

  /**
   * Bookmarks the current page. Returns the new bookmark, or the existing
   * one if this page is already bookmarked.
   * @param {string} [note]
   */
  async addBookmark(note = "") {
    if (!this.#book) return null;
    const here = this.bookmarkHere();
    if (here) return here;
    const position = this.position;
    const bookmark = {
      id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
      position,
      label: this.#excerpt() || `${this.#section + 1}`,
      note,
      created: new Date().toISOString(),
    };
    this.#bookmarks.push(bookmark);
    await this.#bookmarksChanged();
    return { ...bookmark };
  }

  /** @param {string} id */
  async removeBookmark(id) {
    const before = this.#bookmarks.length;
    this.#bookmarks = this.#bookmarks.filter((b) => b.id !== id);
    if (this.#bookmarks.length !== before) await this.#bookmarksChanged();
  }

  /** Adds a bookmark here, or removes the one on this page. Returns whether the page is now bookmarked. */
  async toggleBookmark() {
    const here = this.bookmarkHere();
    if (here) {
      await this.removeBookmark(here.id);
      return false;
    }
    return Boolean(await this.addBookmark());
  }

  /** The bookmark on the page being shown, if any. */
  bookmarkHere() {
    for (const b of this.#bookmarks) {
      const p = b.position;
      if (this.#paged) {
        if ((this.#spreads[this.#spread] ?? []).includes(p.section)) return { ...b };
      } else if (p.section === this.#section && this.#pageOfPosition(p) === this.#page) {
        return { ...b };
      }
    }
    return null;
  }

  // ---- Highlights and notes ----

  /** Highlights of the open book, in reading order. */
  get highlights() {
    return this.#highlights.map((h) => ({ ...h }));
  }

  /**
   * The text selected in the book (reflowable books only), or null:
   * `{ text, rect }` with the rect relative to the reader element.
   */
  get selection() {
    if (paged(this.#book?.format)) return this.#pdfSelection();
    const range = this.#liveSelection() ?? this.#selRange;
    if (!range) return null;
    const text = rangeText(range);
    return text ? { text, rect: this.#hostRect(range) } : null;
  }

  /** The selection inside the current section, if any. */
  #liveSelection() {
    const doc = this.iframe.contentDocument;
    const sel = doc?.getSelection();
    if (this.#paged || !doc?.body || !sel || sel.isCollapsed || !sel.rangeCount) return null;
    const range = sel.getRangeAt(0);
    return doc.body.contains(range.commonAncestorContainer) ? range : null;
  }

  /** Clears the text selection in the book. */
  clearSelection() {
    if (this.#pdfSel) {
      const page = this.#pdfSel.page;
      this.#pdfSel = null;
      this.#repaintPdf(page);
      this.dispatchEvent(new CustomEvent("fumi-selection", { detail: null }));
    }
    this.iframe.contentDocument?.getSelection()?.removeAllRanges();
    if (this.#selRange) {
      this.#selRange = null;
      this.dispatchEvent(new CustomEvent("fumi-selection", { detail: null }));
    }
  }

  /**
   * Highlights the selected text and returns the new highlight
   * (`{ id, section, start, end, text, color, note, created, position }`),
   * or null when nothing is selected. Reflowable books only.
   * @param {{ color?: string, note?: string }} [options] color: a key of
   *   HIGHLIGHT_COLORS (default "yellow")
   */
  async addHighlight({ color = "yellow", note = "" } = {}) {
    if (paged(this.#book?.format)) return this.#addPdfHighlight(color, note);
    const doc = this.iframe.contentDocument;
    const range = this.#liveSelection() ?? this.#selRange;
    if (!this.#book || !doc?.body || !range) return null;
    const start = nodePath(doc.body, range.startContainer);
    const end = nodePath(doc.body, range.endContainer);
    const text = rangeText(range);
    if (!start || !end || !text) return null;
    const highlight = {
      id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
      section: this.#section,
      start: { path: start, offset: range.startOffset },
      end: { path: end, offset: range.endOffset },
      text: text.length > 500 ? `${text.slice(0, 500)}…` : text,
      color: HIGHLIGHT_COLORS[color] ? color : "yellow",
      note,
      created: new Date().toISOString(),
      position: { section: this.#section, anchor: start, offset: range.startOffset },
      ...(this.#rangeCfi(range) && { cfi: this.#rangeCfi(range) }),
    };
    this.#highlights.push(highlight);
    this.#sortHighlights();
    this.clearSelection();
    await this.#highlightsChanged();
    return { ...highlight };
  }

  /**
   * Changes a highlight's colour or note.
   * @param {string} id @param {{ color?: string, note?: string }} changes
   */
  async updateHighlight(id, { color, note } = {}) {
    const h = this.#highlights.find((x) => x.id === id);
    if (!h) return null;
    if (color && HIGHLIGHT_COLORS[color]) h.color = color;
    if (typeof note === "string") h.note = note;
    await this.#highlightsChanged();
    return { ...h };
  }

  /** @param {string} id */
  async removeHighlight(id) {
    const before = this.#highlights.length;
    this.#highlights = this.#highlights.filter((h) => h.id !== id);
    if (this.#highlights.length !== before) await this.#highlightsChanged();
  }

  #sortHighlights() {
    /** @param {number[]} a @param {number[]} b */
    const cmp = (a, b) => {
      for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] - b[i];
      return a.length - b.length;
    };
    this.#highlights.sort((a, b) => a.section - b.section || cmp(a.start.path, b.start.path) || a.start.offset - b.start.offset);
  }

  async #highlightsChanged() {
    const doc = this.iframe.contentDocument;
    if (doc && !this.#paged) this.#paintHighlights(doc);
    if (paged(this.#book?.format)) this.#repaintPdf();
    this.dispatchEvent(new CustomEvent("fumi-highlights", { detail: this.highlights }));
    clearTimeout(this.#saveTimer);
    await this.#save();
  }

  /**
   * A range CFI (`epubcfi(/6/4!/4/2,/1:3,/1:9)`) for a range in the current section.
   * @param {Range} range
   */
  #rangeCfi(range) {
    const base = this.#book?.sections[this.#section]?.cfi;
    if (!base) return null;
    const a = cfiSteps(range.startContainer, range.startOffset);
    const b = cfiSteps(range.endContainer, range.endOffset);
    let common = 0;
    // Keep at least one step on each side.
    while (common < a.steps.length - 1 && common < b.steps.length - 1 && a.steps[common] === b.steps[common]) common++;
    const local = (/** @type {typeof a} */ p) => p.steps.slice(common).join("") + (p.offset === null ? "" : `:${p.offset}`);
    return `epubcfi(${base}!${a.steps.slice(0, common).join("")},${local(a)},${local(b)})`;
  }

  /** The DOM range of a highlight in the current section's document. @param {any} h @param {Document} doc */
  #rangeOf(h, doc) {
    if (h.section !== this.#section || !doc.body) return null;
    const a = nodeAt(doc.body, h.start.path);
    const b = nodeAt(doc.body, h.end.path);
    if (!a || !b) return null;
    try {
      const range = doc.createRange();
      range.setStart(a, h.start.offset);
      range.setEnd(b, h.end.offset);
      return range;
    } catch {
      return null;
    }
  }

  /** Paints this section's highlights with the CSS Custom Highlight API. @param {Document} doc */
  #paintHighlights(doc) {
    const win = /** @type {any} */ (doc.defaultView);
    if (!win?.CSS?.highlights || !win.Highlight) return;
    /** @type {Record<string, Range[]>} */
    const byColor = {};
    const noted = [];
    for (const h of this.#highlights) {
      const range = this.#rangeOf(h, doc);
      if (!range) continue;
      (byColor[h.color] ??= []).push(range);
      if (h.note) noted.push(range);
    }
    for (const color of Object.keys(HIGHLIGHT_COLORS)) {
      const ranges = byColor[color];
      if (ranges?.length) win.CSS.highlights.set(`fumi-mark-${color}`, new win.Highlight(...ranges));
      else win.CSS.highlights.delete(`fumi-mark-${color}`);
    }
    if (noted.length) win.CSS.highlights.set("fumi-note", new win.Highlight(...noted));
    else win.CSS.highlights.delete("fumi-note");
  }

  /** The highlight under a point of the content document, if any. @param {Document} doc @param {number} x @param {number} y */
  #highlightAt(doc, x, y) {
    const d = /** @type {any} */ (doc);
    let node = null;
    let offset = 0;
    const pos = d.caretPositionFromPoint?.(x, y);
    if (pos) {
      node = pos.offsetNode;
      offset = pos.offset;
    } else {
      const r = d.caretRangeFromPoint?.(x, y);
      if (r) {
        node = r.startContainer;
        offset = r.startOffset;
      }
    }
    if (!node) return null;
    for (const h of this.#highlights) {
      const range = this.#rangeOf(h, doc);
      if (!range) continue;
      try {
        // The caret only says which character is near; the boxes say whether
        // the click was on the highlighted text itself.
        if (range.isPointInRange(node, offset)) {
          for (const rect of range.getClientRects()) {
            if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom) return { h, range };
          }
        }
      } catch {
        // Point in another document or detached node.
      }
    }
    return null;
  }

  /** A range's bounding box relative to the reader element. @param {Range} range */
  #hostRect(range) {
    const r = range.getBoundingClientRect();
    const f = this.iframe.getBoundingClientRect();
    const h = this.getBoundingClientRect();
    const { W, H } = this.#host;
    // Clip to the visible page (a selection may run onto the next one).
    const left = Math.max(0, r.left);
    const top = Math.max(0, r.top);
    const right = Math.min(W, r.right);
    const bottom = Math.min(H, r.bottom);
    const ox = f.left - h.left;
    const oy = f.top - h.top;
    return { x: ox + left, y: oy + top, width: Math.max(0, right - left), height: Math.max(0, bottom - top) };
  }

  /** Reports selection changes, settled, as fumi-selection events. */
  #onSelectionChange() {
    clearTimeout(this.#selTimer);
    this.#selTimer = window.setTimeout(() => {
      const range = this.#liveSelection();
      const text = range ? rangeText(range) : "";
      if (range && text) {
        this.#selRange = range.cloneRange();
        this.dispatchEvent(new CustomEvent("fumi-selection", { detail: { text, rect: this.#hostRect(range) } }));
      } else if (this.#selRange) {
        this.#selRange = null;
        this.dispatchEvent(new CustomEvent("fumi-selection", { detail: null }));
      }
    }, 200);
  }

  /** Effective page progression: the `direction` attribute or the book's. */
  get direction() {
    const d = this.getAttribute("direction");
    return d === "rtl" || d === "ltr" ? d : this.#book?.direction || "ltr";
  }

  /**
   * Opens a book from a URL, Blob/File, ArrayBuffer or typed array, or a
   * comic from a list of image files (such as a folder picked with
   * `<input type="file" webkitdirectory>`).
   * @param {string | URL | Blob | ArrayBuffer | ArrayBufferView | FileList | File[]} source
   * @param {{ format?: string, position?: any, partial?: boolean | "auto", panels?: unknown }} [options] panels: author-defined
   *   comic panels, as for `panelData` (default: the book's fumi-panels.json, if any); format: "epub" |
   *   "fb2" | "fb2-zip" | "mobi" | "doc" | "docx" | "odt" | "rtf" | "hwp" | "hwpx" | "aozora" | "aozora-zip" | "text" | "markdown" | "html" | "html-zip" | "comic" |
   *   "cbr" | "cb7" | "pdf" | "djvu" (default: detected from the contents and the file name); position: where to start (default: the
   *   saved position, else the beginning); partial: for a URL, read an EPUB or
   *   CBZ in parts with range requests ("auto": when it is 16 MiB or more)
   */
  async open(source, options = {}) {
    this.stopSpeaking();
    try {
      this.#flushSave();
      this.#clearPaged();
      this.#clearUrls();
      this.#bookmarks = [];
      this.#highlights = [];
      this.#opened++;
      this.#target = null;
      this.#shift = false;
      this.#selRange = null;
      this.#panels = new Map();
      this.#panel = -1;
      this.#bookPanelData = null;
      this.#userPanelData = options.panels ?? null;
      this.#authorPanels = null;
      this.hideFootnote();
      if (this.#rpc?.broken) {
        this.#rpc.worker.terminate();
        this.#rpc = null;
        this.#fontLoads.clear();
      }
      if (Array.isArray(source) || (typeof FileList !== "undefined" && source instanceof FileList)) {
        this.#book = await this.#openFiles(/** @type {File[]} */ ([...source]));
        this.dataset.format = this.#book.format;
        this.#takePanelData();
        const saved = await this.#loadSaved();
        await this.#startPaged(this.#position(options.position) ?? saved?.position);
        this.#named();
        this.dispatchEvent(new CustomEvent("fumi-load", { detail: this.#book }));
        return;
      }
      const cold = !this.#rpc;
      const rpc = (this.#rpc ??= new Rpc(createWorker()));
      let bytes;
      if (typeof source === "string" || source instanceof URL) {
        // The worker fetches it: a large EPUB or CBZ only in parts.
        const url = new URL(source, document.baseURI).href;
        const partial = options.partial ?? "auto";
        const { format } = options;
        // A new worker takes a while to start: the first requests are made meanwhile.
        const inParts = partial !== false && (!format || ["epub", "comic", "cbz", "pdf"].includes(format));
        if (cold && (format === "pdf" || (!format && /\.pdf$/i.test(new URL(url).pathname)))) warmPdf();
        const ahead = cold && inParts ? await fetchAhead(url, partial) : null;
        if (ahead && new TextDecoder("latin1").decode(ahead.head.bytes.slice(0, 1024)).includes("%PDF-")) warmPdf();
        const transfer = ahead ? [ahead.head.bytes, ...(ahead.tail ? [ahead.tail.bytes] : [])] : [];
        this.#book = await rpc.call("openUrl", { url, format, partial, ...ahead }, transfer);
      } else if (source instanceof Blob) {
        bytes = await source.arrayBuffer();
      } else if (ArrayBuffer.isView(source)) {
        bytes = source.buffer.slice(source.byteOffset, source.byteOffset + source.byteLength);
      } else {
        bytes = source.slice(0);
      }
      const name = typeof File !== "undefined" && source instanceof File ? source.name : "";
      if (bytes) this.#book = await rpc.call("open", { bytes, format: options.format, name }, [bytes]);
      this.dataset.format = this.#book.format;
      this.#takePanelData();
      const saved = await this.#loadSaved();
      const start = this.#position(options.position) ?? saved?.position;
      if (this.#book.format === "epub") {
        const fixed = this.#book.sections.filter((/** @type {any} */ s) => s.fixed).length;
        this.#book.fixedLayout = fixed === this.#book.sections.length && fixed > 0;
        this.#mixed = fixed > 0 && !this.#book.fixedLayout;
      }
      if (this.#book.fixedLayout) {
        await this.#startPaged(start);
        if (paged(this.#book.format) && this.#book.partial) this.#pdfSizes(this.#book);
      } else if (start && this.#book.sections[start.section]) {
        await this.#render(start.section, start);
      } else {
        const first = this.#book.sections.findIndex((/** @type {any} */ s) => s.linear);
        await this.#render(Math.max(0, first), 0);
      }
      this.#named();
      this.dispatchEvent(new CustomEvent("fumi-load", { detail: this.#book }));
    } catch (err) {
      this.dispatchEvent(new CustomEvent("fumi-error", { detail: err }));
      throw err;
    }
  }

  /**
   * A position as given to `open()` or `goTo()`, with an EPUB CFI (a string
   * or `{ cfi }`) turned into a section and a path to resolve.
   * @param {any} pos
   */
  #position(pos) {
    if (typeof pos === "string") return this.#fromCfi(pos);
    if (pos && typeof pos.cfi === "string" && typeof pos.section !== "number") return this.#fromCfi(pos.cfi);
    return pos;
  }

  /** Names the reader region and the page frame after the open book. */
  #named() {
    const title = this.#book?.title || "Book";
    if (this.#internals) this.#internals.ariaLabel = title;
    this.iframe.title = title;
  }

  /** Turns to the next page (or the start of the next section). */
  async next() {
    if (!this.#book) return;
    // Panel view steps through the panels of the last spread too.
    if (!this.#canTurn(1) && !(this.#paged && this.panelView)) return;
    this.stopSpeaking();
    if (this.#scrolled && !this.#paged && !this.#atEdge(1)) return this.#scrollStep(1);
    if (this.#strip.active) return this.#strip.step(1);
    if (await this.#panelStep(1)) return;
    if (!this.#canTurn(1)) return;
    await this.#animate(1, async () => {
      if (this.#paged) return this.#renderSpread(this.#spread + 1);
      if (!this.#scrolled && this.#page + 1 < this.#pages) return this.#show(this.#page + 1);
      await this.#render(this.#step(this.#section, 1), 0);
    });
  }

  /** Turns to the previous page (or the end of the previous section). */
  async prev() {
    if (!this.#book) return;
    // Panel view steps through the panels of the last spread too.
    if (!this.#canTurn(-1) && !(this.#paged && this.panelView)) return;
    this.stopSpeaking();
    if (this.#scrolled && !this.#paged && !this.#atEdge(-1)) return this.#scrollStep(-1);
    if (this.#strip.active) return this.#strip.step(-1);
    if (await this.#panelStep(-1)) return;
    if (!this.#canTurn(-1)) return;
    await this.#animate(-1, async () => {
      if (this.#paged) return this.#renderSpread(this.#spread - 1, "last");
      if (!this.#scrolled && this.#page > 0) return this.#show(this.#page - 1);
      await this.#render(this.#step(this.#section, -1), "last");
    });
  }

  /** @param {number} dir */
  #canTurn(dir) {
    if (this.#strip.active) return !this.#strip.atEdge(dir);
    if (this.#paged) return this.#spread + dir >= 0 && this.#spread + dir < this.#spreads.length;
    if (this.#scrolled && !this.#atEdge(dir)) return true;
    if (dir > 0 ? this.#page + 1 < this.#pages : this.#page > 0) return true;
    return this.#step(this.#section, dir) >= 0;
  }

  #animates() {
    const a = this.getAttribute("animation");
    if (a === "none" || this.#animating || (this.#scrolled && !this.#paged)) return false;
    return typeof this.pageBox.animate === "function" && !matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  /**
   * Runs a page turn with a short slide: the old page slides out the way the
   * reader's eye moves (left in left-to-right books, right in right-to-left
   * ones) and the new one slides in from the other side.
   * @param {number} dir 1 forward, -1 back
   * @param {() => Promise<unknown>} turn
   */
  async #animate(dir, turn) {
    if (!this.#animates()) return turn();
    const el = this.#paged ? this.spreadBox : this.pageBox;
    const dx = ((dir > 0) === (this.direction === "rtl") ? 1 : -1) * 32;
    this.#animating = true;
    try {
      await el
        .animate([{ transform: "none", opacity: 1 }, { transform: `translateX(${dx}px)`, opacity: 0 }], {
          duration: 90,
          easing: "ease-in",
        })
        .finished.catch(() => {});
      el.style.opacity = "0";
      await turn();
    } finally {
      el.style.opacity = "";
      this.#animating = false;
    }
    el.animate([{ transform: `translateX(${-dx}px)`, opacity: 0 }, { transform: "none", opacity: 1 }], {
      duration: 150,
      easing: "ease-out",
    });
  }

  /**
   * Goes to a section and page, a saved `position` (or a bookmark's), a
   * path such as a TOC entry's href, or an EPUB CFI (`"epubcfi(…)"` or
   * `{ cfi }`).
   * @param {{ section: number, page?: number, fraction?: number, anchor?: number[], offset?: number } | { cfi: string } | string} target
   */
  async goTo(target) {
    if (!this.#book) return;
    this.stopSpeaking();
    this.#unmark();
    // A text block (not a highlight, which is marked already).
    if (typeof target === "object" && target && "start" in target && "end" in target && !("color" in target)) {
      const { section, start, end } = /** @type {any} */ (target);
      this.#target = { section, start, end };
      if (this.#paged || paged(this.#book.format)) {
        await this.#renderSpread(this.#spreadOf(section));
        return this.#repaintPdf();
      }
      return this.#render(section, 0);
    }
    if ((typeof target === "string" && target.trimStart().startsWith("epubcfi(")) || (typeof target === "object" && target && "cfi" in target && !("section" in target))) {
      const pos = this.#position(target);
      if (!pos) return;
      target = pos;
    }
    if (typeof target === "string") {
      // TOC hrefs are full paths inside the book.
      const { section, fragment } = await this.#call("locate", { base: "", href: target });
      if (section < 0) return;
      if (this.#paged) return this.#renderSpread(this.#spreadOf(section));
      await this.#render(section, 0, fragment);
      return;
    }
    if (this.#paged) {
      if ("occurrence" in target && "query" in target) this.#search = { query: /** @type {any} */ (target).query };
      return this.#renderSpread(this.#spreadOf(target.section));
    }
    if ("occurrence" in target && "query" in target) await this.#render(target.section, target);
    else if ("anchor" in target || "fraction" in target || "cfi" in target) await this.#render(target.section, target);
    else await this.#render(target.section, target.page ?? 0);
  }

  #unmark() {
    this.#target = null;
    this.iframe.contentWindow?.CSS?.highlights?.delete("fumi-target");
    for (const el of /** @type {ShadowRoot} */ (this.shadowRoot).querySelectorAll(".found")) el.remove();
  }

  /** Paints the marked text block, if it is in this section, and returns its range. @param {Document} doc */
  #paintTarget(doc) {
    const win = /** @type {any} */ (doc.defaultView);
    win?.CSS?.highlights?.delete("fumi-target");
    const range = this.#target && this.#rangeOf(this.#target, doc);
    if (range && win?.CSS?.highlights && win.Highlight) win.CSS.highlights.set("fumi-target", new win.Highlight(range));
    return range || null;
  }

  /** @param {number} from @param {number} dir */
  #step(from, dir) {
    const sections = this.#book.sections;
    for (let i = from + dir; i >= 0 && i < sections.length; i += dir) {
      if (sections[i].linear) return i;
    }
    return -1;
  }

  /** @param {string} type @param {object} msg */
  #call(type, msg) {
    if (!this.#rpc) throw new Error("no book is open");
    return this.#rpc.call(type, msg);
  }

  /**
   * @param {number} index
   * @param {number | "last" | { fraction?: number, anchor?: number[], offset?: number, query?: string, occurrence?: number }} page
   * @param {string} [fragment]
   */
  async #render(index, page, fragment = "") {
    if (this.#mixed) {
      if (this.#book.sections[index]?.fixed) return this.#enterPaged(index);
      this.#leavePaged();
    }
    const token = ++this.#token;
    const back = this.#back?.index === index ? this.#back : null;
    const loaded = back && (await back.ready);
    if (token !== this.#token) return;
    const kept = this.#kept?.index === index && !this.#scrolled ? this.#kept : null;
    if (kept) {
      this.#kept = null;
      // The chapter being left is the next one again: keep it laid out.
      this.#dropBack();
      this.#back = { index: this.#section, frame: this.#swapIn(kept, "back"), url: this.#keptUrl, ready: Promise.resolve(true), cancel: () => {} };
    } else if (loaded && back === this.#back) {
      this.#back = null;
      const forward = index === this.#step(this.#section, 1) && !this.#scrolled;
      this.#dropKept();
      if (forward) this.#kept = { index: this.#section, frame: this.#swapIn(back, "kept"), url: this.#keptUrl };
      else this.#swapIn(back, "");
    } else {
      this.#dropKept();
      const ahead = this.#ahead?.index === index ? await this.#ahead.ready : null;
      const { text, type } = ahead ?? (await this.#load(index));
      if (token !== this.#token) return;

      const url = URL.createObjectURL(new Blob([text], { type }));
      await new Promise((resolve) => {
        this.iframe.onload = resolve;
        this.iframe.src = url;
      });
      if (this.#docUrl) URL.revokeObjectURL(this.#docUrl);
      this.#docUrl = url;
      if (token !== this.#token) return;
      if (!this.iframe.contentDocument) throw new Error("cannot show the book: the page's Content-Security-Policy must allow blob: in frame-src");
      // Styled for pages before its first layout is used, so that the
      // section is not laid out twice.
      this.#layout();
      await contentReady(/** @type {Document} */ (this.iframe.contentDocument));
      if (token !== this.#token) return;
    }
    const doc = /** @type {Document} */ (this.iframe.contentDocument);
    this.#section = index;
    this.#layout();
    this.#wire(doc);

    let p = page === "last" ? this.#pages - 1 : typeof page === "number" ? page : this.#pageOfPosition(page);
    const hit = typeof page === "object" && page.query !== undefined && page.occurrence !== undefined ? page : null;
    if (hit) this.#search = { query: /** @type {string} */ (hit.query) };
    const matches = this.#highlight(doc, (hit?.occurrence ?? -1) + 1);
    const r = hit && matches[/** @type {number} */ (hit.occurrence)]?.getClientRects()[0];
    if (r) p = this.#pageOfRect(r);
    this.#paintHighlights(doc);
    const marked = this.#paintTarget(doc)?.getClientRects()[0];
    // Only on the way there: page turns within the section keep their page.
    if (marked && page === 0) p = this.#pageOfRect(marked);
    if (this.#selRange) {
      this.#selRange = null;
      this.dispatchEvent(new CustomEvent("fumi-selection", { detail: null }));
    }
    const target = fragment ? doc.getElementById(fragment) : null;
    if (target) p = this.#pageOf(target);
    this.#show(p);
    this.#readAhead(index);
  }

  /** A section's document, ready to show. @param {number} index */
  async #load(index) {
    const { html, path } = await this.#call("section", { index });
    return this.#prepare(html, path, this.#prefill);
  }

  /**
   * The section after the one being read, prepared ahead.
   * @type {{ index: number, ready: Promise<{ text: string, type: string } | null> } | null}
   */
  #ahead = null;
  #aheadTimer = 0;

  /**
   * Once the reader is idle, prepares the next section and its resources, so
   * that turning into it does not wait for them.
   * @param {number} index the section just shown
   */
  #readAhead(index) {
    clearTimeout(this.#aheadTimer);
    this.#aheadTimer = setTimeout(() => {
      const next = this.#step(index, 1);
      if (next < 0 || this.#ahead?.index === next || this.#book?.sections[next]?.fixed) return;
      // A failure is left for the turn itself to meet and report.
      this.#ahead = { index: next, ready: this.#load(next).catch(() => null) };
      this.#layAhead();
    }, 200);
  }

  /**
   * The next section, already loaded and laid out in a hidden frame behind
   * the one shown, so that turning into it only swaps the frames.
   * @type {{ index: number, frame: HTMLIFrameElement, url: string, ready: Promise<boolean>, cancel: () => void } | null}
   */
  #back = null;

  /**
   * The section read before this one, still laid out in a hidden frame, so
   * that turning back into it only swaps the frames.
   * @type {{ index: number, frame: HTMLIFrameElement, url: string } | null}
   */
  #kept = null;
  /** The blob URL of the frame `#swapIn` took out of view. */
  #keptUrl = "";

  #dropKept() {
    const kept = this.#kept;
    if (!kept) return;
    this.#kept = null;
    kept.frame.remove();
    if (kept.url) URL.revokeObjectURL(kept.url);
  }

  /** Fills the hidden frame once the end of the section is near. */
  #layAhead() {
    const ahead = this.#ahead;
    if (!ahead || this.#scrolled || this.#paged || this.#pages - this.#page > 10) return;
    if (ahead.index !== this.#step(this.#section, 1) || this.#back?.index === ahead.index) return;
    this.#dropBack();
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-same-origin allow-scripts");
    frame.title = this.iframe.title;
    frame.className = "back";
    frame.setAttribute("aria-hidden", "true");
    frame.tabIndex = -1;
    frame.style.width = this.iframe.style.width;
    frame.style.height = this.iframe.style.height;
    /** @type {(ok: boolean) => void} */
    let done = () => {};
    const ready = new Promise((resolve) => (done = resolve));
    const back = { index: ahead.index, frame, url: "", ready, cancel: () => done(false) };
    this.#back = back;
    ahead.ready.then(async (loaded) => {
      if (!loaded || this.#back !== back) return done(false);
      back.url = URL.createObjectURL(new Blob([loaded.text], { type: loaded.type }));
      await new Promise((resolve) => {
        frame.onload = resolve;
        frame.src = back.url;
        // Added after the frame shown, so that it stays the first one.
        this.pageBox.append(frame);
      });
      const doc = frame.contentDocument;
      if (!doc || this.#back !== back) return done(false);
      await contentReady(doc);
      // Lays the pages out now rather than at the turn.
      void doc.documentElement.scrollWidth;
      done(true);
    }).catch(() => done(false));
  }

  /**
   * Shows a hidden frame in place of the current one, which is kept hidden
   * with the class `keep` (its URL in `#keptUrl`) or, without one, removed.
   * @param {{ frame: HTMLIFrameElement, url: string }} next
   * @param {"back" | "kept" | ""} keep
   * @returns {HTMLIFrameElement} the frame taken out of view
   */
  #swapIn(next, keep) {
    const old = this.iframe;
    const focused = this.shadowRoot?.activeElement === old;
    const { frame } = next;
    frame.className = "";
    frame.removeAttribute("aria-hidden");
    frame.removeAttribute("tabindex");
    frame.title = old.title;
    this.iframe = frame;
    if (keep) {
      old.contentDocument?.getSelection()?.removeAllRanges();
      // Marks are painted again when it is shown; reading aloud or search may have stopped meanwhile.
      /** @type {any} */ (old.contentWindow)?.CSS?.highlights?.clear();
      old.className = keep;
      old.setAttribute("aria-hidden", "true");
      old.tabIndex = -1;
      this.#keptUrl = this.#docUrl;
    } else {
      old.remove();
      if (this.#docUrl) URL.revokeObjectURL(this.#docUrl);
    }
    this.#docUrl = next.url;
    if (focused) this.focus({ preventScroll: true });
    return old;
  }

  #dropBack() {
    const back = this.#back;
    if (!back) return;
    this.#back = null;
    back.cancel();
    back.frame.remove();
    if (back.url) URL.revokeObjectURL(back.url);
  }

  /**
   * Rewrites a content document so that it can be shown from a blob URL:
   * scripts removed, resources replaced by blob URLs, layout style added.
   * @param {string} html
   * @param {string} path
   * @param {string} [layout] styles to start the layout style with
   */
  async #prepare(html, path, layout = "") {
    const { doc, type } = parseContent(html);
    // Lazy images (saved web pages) would load only once scrolled into view,
    // which pages never are: their size is needed for the layout.
    for (const img of doc.querySelectorAll("img[loading], iframe[loading]")) img.removeAttribute("loading");

    /** @type {Promise<void>[]} */
    const jobs = [];
    /** @param {Element} el @param {string} attr @param {string | null} [ns] */
    const rewrite = (el, attr, ns = null) => {
      const href = ns ? el.getAttributeNS(ns, attr) : el.getAttribute(attr);
      if (!href || ABSOLUTE.test(href)) return;
      jobs.push(
        this.#resourceUrl(path, href).then((u) => {
          if (!u) return;
          ns ? el.setAttributeNS(ns, attr, u) : el.setAttribute(attr, u);
        }),
      );
    };
    for (const el of doc.querySelectorAll("[src]")) rewrite(el, "src");
    for (const el of doc.querySelectorAll("link[href]")) {
      if (/stylesheet/i.test(el.getAttribute("rel") || "")) rewrite(el, "href");
    }
    for (const el of doc.getElementsByTagNameNS("http://www.w3.org/2000/svg", "image")) {
      if (el.hasAttributeNS(XLINK_NS, "href")) rewrite(el, "href", XLINK_NS);
      else rewrite(el, "href");
    }
    const styled = [...doc.querySelectorAll("[style]")].filter((el) => EPUB_CSS.test(el.getAttribute("style") || ""));
    if (styled.length) {
      const css = styled.map((el) => el.getAttribute("style") || "");
      jobs.push(this.#call("css", { css }).then((/** @type {string[]} */ fixed) => styled.forEach((el, i) => el.setAttribute("style", fixed[i]))));
    }
    for (const el of doc.getElementsByTagName("style")) {
      const css = el.textContent || "";
      jobs.push(this.#rewriteCss(css, path).then((c) => void (el.textContent = c)));
    }
    await Promise.all(jobs);

    // The book's language, where the document does not give its own: it
    // picks CJK glyph variants (Chinese, Japanese, Korean), hyphenation
    // dictionaries and quotation marks. EPUB Reading Systems must not
    // assume a content document's language from the package (W3C test
    // pkg-lang_but_not_content), so for EPUB only Chinese, Japanese and
    // Korean are applied: without it Han characters take the wrong
    // country's glyphs, and older CJK books rarely mark their documents.
    // Books converted from other formats are fumi's own documents.
    const root = doc.documentElement;
    const lang = this.#book?.language;
    const cjkOrOwn = this.#book?.format !== "epub" || /^(?:ja|zh|ko)\b/i.test(lang || "");
    if (lang && lang !== "und" && cjkOrOwn && !root.getAttribute("lang") && !root.getAttributeNS(XML_NS, "lang")) {
      root.setAttribute("lang", lang);
      if (type !== "text/html") root.setAttributeNS(XML_NS, "xml:lang", lang);
    }
    let csp = CSP;
    if (this.getAttribute("remote-content") === "block") csp += `; ${CSP_LOCAL}`;
    addPolicy(doc, csp);
    const head = /** @type {Element} */ (doc.head || doc.documentElement.firstElementChild);
    const style = doc.createElementNS(XHTML_NS, "style");
    style.setAttribute("id", "fumi-layout");
    style.textContent = layout;
    head.appendChild(style);
    const theme = doc.createElementNS(XHTML_NS, "style");
    theme.setAttribute("id", "fumi-theme");
    head.appendChild(theme);

    const text = type === "text/html" ? serializeHtml(doc, csp) : new XMLSerializer().serializeToString(doc);
    return { text, type };
  }

  /** @param {string} base @param {string} href @returns {Promise<string>} */
  #resourceUrl(base, href) {
    const key = `${base}\n${href}`;
    let url = this.#urls.get(key);
    if (!url) {
      url = this.#call("resource", { base, href }).then(async (res) => {
        if (!res) return "";
        if (res.type === "text/css") {
          const css = await this.#rewriteCss(new TextDecoder().decode(res.bytes), res.path);
          return URL.createObjectURL(new Blob([css], { type: "text/css" }));
        }
        return URL.createObjectURL(safeBlob(res.bytes, res.type));
      });
      this.#urls.set(key, url);
    }
    return url;
  }

  /** @param {string} css @param {string} base */
  async #rewriteCss(css, base) {
    if (EPUB_CSS.test(css)) [css] = await this.#call("css", { css: [css] });
    /** @type {Map<string, string>} */
    const found = new Map();
    for (const m of css.matchAll(CSS_URL)) {
      const href = m[1] ?? m[2] ?? m[3] ?? m[5];
      if (href && !ABSOLUTE.test(href)) found.set(href, "");
    }
    await Promise.all([...found.keys()].map(async (h) => found.set(h, await this.#resourceUrl(base, h))));
    return css.replace(CSS_URL, (all, double, single, bare, _q, imp) => {
      const u = double ?? single ?? bare;
      const href = u ?? imp;
      const blob = found.get(href);
      if (!blob) return all;
      return u !== undefined ? `url("${blob}")` : `@import "${blob}"`;
    });
  }

  /** Applies pagination styles and measures the page count. */
  #layout() {
    const doc = this.iframe.contentDocument;
    if (!doc) return;
    const style = /** @type {HTMLStyleElement | null} */ (doc.getElementById("fumi-layout"));
    if (!style) return;
    this.#applyTheme();
    // Snap the viewport to whole pixels: a fractional width would let a
    // sliver of the next column show at the edge.
    this.iframe.style.width = this.iframe.style.height = "";
    const rect = this.iframe.getBoundingClientRect();
    const W = Math.floor(rect.width);
    const H = Math.floor(rect.height);
    this.iframe.style.width = `${W}px`;
    this.iframe.style.height = `${H}px`;

    let css = "html { touch-action: manipulation; -webkit-tap-highlight-color: transparent; -webkit-text-size-adjust: 100%; text-size-adjust: 100%; }\n";
    const mode = this.getAttribute("writing-mode");
    if (mode === "vertical") css += "html, body { writing-mode: vertical-rl !important; }\n";
    if (mode === "horizontal") css += "html, body { writing-mode: horizontal-tb !important; }\n";
    const size = this.getAttribute("font-size");
    if (size && CSS.supports("font-size", size)) css += `html { font-size: ${size} !important; }\n`;
    css += typographyCss(this);
    css += "::highlight(fumi-search), ::highlight(fumi-target) { background-color: rgba(255, 196, 0, 0.55); color: inherit; }\n";
    css += "::highlight(fumi-speech) { background-color: rgba(96, 165, 250, 0.35); color: inherit; }\n";
    for (const [name, bg] of Object.entries(HIGHLIGHT_COLORS)) css += `::highlight(fumi-mark-${name}) { background-color: ${bg}; color: inherit; }\n`;
    css += "::highlight(fumi-note) { text-decoration: underline dotted 2px; text-underline-offset: 3px; }\n";
    // A document that loaded with these styles (and the last section's
    // pagination) keeps them, so that it is not laid out again.
    if (!style.textContent?.startsWith(css)) style.textContent = css;

    // Paginate on the root: give it the body's writing mode so that the
    // columns run along the body's inline axis.
    const body = doc.body || doc.documentElement;
    const wm = getComputedStyle(body).writingMode;
    const vertical = wm.startsWith("vertical") || wm.startsWith("sideways");
    this.#scrolled = this.getAttribute("flow") === "scrolled";
    clearTimeout(this.#scrollTimer);
    let pages;
    if (this.#scrolled) {
      // One long strip along the block axis, scrolled by the reader.
      this.#axis = !vertical ? "y" : wm.endsWith("lr") ? "x" : "-x";
      pages = `html { margin: 0 !important; padding: 0 !important; scrollbar-width: none;
  ${vertical ? `height: ${H}px !important; width: auto !important; overflow: auto hidden !important;` : `width: ${W}px !important; height: auto !important; overflow: hidden auto !important;`}
  columns: auto !important; }
html::-webkit-scrollbar { display: none; }
body { margin: 0 !important; }
img, svg, video { max-width: ${W}px; max-height: ${H}px; object-fit: contain; }\n`;
    } else {
      this.#axis = vertical ? "y" : getComputedStyle(body).direction === "rtl" ? "-x" : "x";
      pages = `html { margin: 0 !important; padding: 0 !important;
  width: ${W}px !important; height: ${H}px !important; overflow: hidden !important;
  column-width: ${vertical ? H : W}px !important; column-gap: ${GAP}px !important; column-fill: auto !important; }
body { margin: 0 !important; }
img, svg, video { max-width: ${W}px; max-height: ${H}px; object-fit: contain; }\n`;
    }
    // The next section loads with everything but the writing mode, which is
    // read from its own styles.
    this.#prefill = css + pages;
    css += `${pages}html { writing-mode: ${wm} !important; }\n`;
    // Set only when it changes: setting it again would lay the section out again.
    if (style.textContent !== css) style.textContent = css;

    const root = /** @type {Element} */ (doc.scrollingElement || doc.documentElement);
    const span = this.#axis === "y" ? H : W;
    const extent = this.#axis === "y" ? root.scrollHeight : root.scrollWidth;
    if (this.#scrolled) {
      // A page is a screen, less a little overlap so that a line is not lost between them.
      this.#stride = Math.max(1, span - Math.min(48, Math.round(span * 0.08)));
      this.#pages = Math.max(1, Math.ceil(Math.max(0, extent - span) / this.#stride) + 1);
    } else {
      this.#stride = span + GAP;
      this.#pages = Math.max(1, Math.round((extent + GAP) / this.#stride));
    }
    this.#host = { W, H };
  }

  #host = { W: 1, H: 1 };
  #prefill = "";

  /** Applies the `margin` attribute to the page box (reflowable books). */
  #applyMargin() {
    const m = (this.getAttribute("margin") || "").trim();
    const inset = MARGINS[m] ?? (/^[\d.\s%a-z()+-]+$/i.test(m) && !/[;{}]/.test(m) ? m : "");
    this.pageBox.style.inset = inset;
  }

  /** @param {Element} el */
  #pageOf(el) {
    const r = el.getBoundingClientRect();
    return this.#pageAt(this.#axis === "-x" ? r.right : this.#axis === "x" ? r.left : r.top);
  }

  /**
   * The page holding a point, given by its viewport coordinate along the
   * axis (x for "x"/"-x", y for "y").
   * @param {number} c
   */
  #pageAt(c) {
    const p = Math.floor((this.#offsetOf(c) + 0.5) / this.#stride);
    return Math.min(this.#pages - 1, Math.max(0, p));
  }

  /** Distance of a viewport coordinate from the start of the section, along the axis. @param {number} c */
  #offsetOf(c) {
    const win = /** @type {Window} */ (this.iframe.contentWindow);
    if (this.#axis === "y") return c + win.scrollY;
    if (this.#axis === "x") return c + win.scrollX;
    return this.#host.W - c - win.scrollX;
  }

  /** How far the section is scrolled along the axis. */
  #scrollPos() {
    const win = this.iframe.contentWindow;
    if (!win) return 0;
    return this.#axis === "y" ? win.scrollY : this.#axis === "x" ? win.scrollX : -win.scrollX;
  }

  /** @param {number} pos */
  #scrollTo(pos) {
    const win = this.iframe.contentWindow;
    if (!win) return;
    if (this.#axis === "y") win.scrollTo({ top: pos, left: 0, behavior: "instant" });
    else win.scrollTo({ left: this.#axis === "-x" ? -pos : pos, top: 0, behavior: "instant" });
  }

  /** Whether a scrolled section is at its start (-1) or end (1). @param {number} dir */
  #atEdge(dir) {
    const doc = this.iframe.contentDocument;
    if (!doc) return true;
    const root = /** @type {Element} */ (doc.scrollingElement || doc.documentElement);
    const max = this.#axis === "y" ? root.scrollHeight - root.clientHeight : root.scrollWidth - root.clientWidth;
    const pos = this.#scrollPos();
    return dir > 0 ? pos >= max - 2 : pos <= 2;
  }

  /** @param {number} page */
  #show(page) {
    if (!this.iframe.contentWindow) return;
    this.#page = Math.min(this.#pages - 1, Math.max(0, page));
    // Well into this section: the one before is unlikely to be gone back to.
    if (this.#kept && this.#page >= 10) this.#dropKept();
    this.#scrollTo(this.#page * this.#stride);
    this.#located();
  }

  // ---- Footnotes ----

  /**
   * Shows the note a noteref link points at in a pop-up next to the link,
   * unless a fumi-footnote listener cancels the event. Falls back to
   * following the link when the note cannot be found.
   * @param {Element} link @param {string} href
   */
  async #footnote(link, href) {
    const doc = this.iframe.contentDocument;
    if (!doc) return;
    const { section, fragment } = await this.#locate(href);
    if (section < 0 || !fragment) return this.#follow(href);
    /** @type {Element | null} */
    let target = null;
    if (section === this.#section) {
      target = doc.getElementById(fragment);
    } else {
      const { html } = await this.#call("section", { index: section });
      let other = new DOMParser().parseFromString(html, "application/xhtml+xml");
      if (other.getElementsByTagName("parsererror").length) other = new DOMParser().parseFromString(html, "text/html");
      target = other.getElementById(fragment);
    }
    const note = target && noteOf(target);
    const body = note && sanitizeNote(note);
    const text = body?.textContent?.replace(/\s+/g, " ").trim() ?? "";
    if (!body || !text) return this.#follow(href);
    const holder = document.createElement("div");
    holder.append(body);
    const event = new CustomEvent("fumi-footnote", { cancelable: true, detail: { href, section, fragment, text, html: holder.innerHTML } });
    if (!this.dispatchEvent(event)) return;

    const pop = this.notePop;
    /** @type {HTMLElement} */ (pop.querySelector(".body")).replaceChildren(...holder.childNodes);
    pop.dataset.href = href;
    pop.hidden = false;
    pop.scrollTop = 0;
    // Below the link when there is room, else above it; always inside the reader.
    const range = doc.createRange();
    range.selectNode(link);
    const r = this.#hostRect(range);
    const W = this.clientWidth;
    const H = this.clientHeight;
    const w = pop.offsetWidth;
    const h = pop.offsetHeight;
    const x = Math.min(Math.max(12, r.x + r.width / 2 - w / 2), Math.max(12, W - w - 12));
    let y = r.y + r.height + 8;
    if (y + h > H - 12) y = r.y - h - 8;
    pop.style.left = `${x}px`;
    pop.style.top = `${Math.min(Math.max(12, y), Math.max(12, H - h - 12))}px`;
    /** @type {HTMLElement} */ (pop.querySelector(".go")).focus({ preventScroll: true });
  }

  /** Closes the footnote pop-up. */
  hideFootnote() {
    if (this.notePop.hidden) return;
    this.notePop.hidden = true;
    this.focus();
  }

  /** Updates the status line after moving, and reports and saves the place. */
  #located() {
    this.hideFootnote();
    const n = this.#book.sections.length;
    this.status.textContent = `${this.#page + 1} / ${this.#pages}` + (n > 1 ? ` · ${this.#section + 1} / ${n}` : "");
    this.dispatchEvent(new CustomEvent("fumi-relocate", { detail: this.location }));
    this.#scheduleSave();
    this.#layAhead();
  }

  /** Scrolled flow: the reader scrolled; work out the page from where it is now. */
  #onScroll() {
    if (!this.#scrolled) return;
    this.#lastScroll = performance.now();
    clearTimeout(this.#scrollTimer);
    this.#scrollTimer = window.setTimeout(() => {
      if (!this.#scrolled || this.#paged) return;
      const page = this.#atEdge(1) ? this.#pages - 1 : Math.min(this.#pages - 1, Math.floor((this.#scrollPos() + 2) / this.#stride));
      this.#page = page;
      this.#located();
    }, 120);
  }

  /** Scrolled flow: moves a screen forward or back within the section. @param {number} dir */
  #scrollStep(dir) {
    const pos = Math.max(0, this.#scrollPos() + dir * this.#stride);
    this.#scrollTo(pos);
    this.#page = this.#atEdge(1) ? this.#pages - 1 : Math.min(this.#pages - 1, Math.floor((pos + 2) / this.#stride));
    this.#located();
  }

  #relayout() {
    if (this.#strip.active) return;
    if (this.#paged) {
      const mode = this.getAttribute("spread") || "auto";
      if (mode === "auto" && this.#wantsDouble() !== this.#double) this.#repaginate();
      else this.#fitFixed();
      return;
    }
    if (!this.#book || !this.iframe.contentDocument) return;
    // The hidden frames were laid out for the old size or settings.
    this.#dropBack();
    this.#dropKept();
    // Keep the first character on screen in view across the new layout.
    const anchor = this.#captureAnchor();
    const fraction = this.#pages > 1 ? this.#page / this.#pages : 0;
    this.#layout();
    this.#show(this.#pageOfPosition({ fraction, ...(anchor && { anchor: anchor.path, offset: anchor.offset }) }));
  }

  /** @type {WeakSet<Document>} */
  #wired = new WeakSet();

  /** Wires input handlers inside the content document. @param {Document} doc */
  #wire(doc) {
    // A frame kept from before is wired already.
    if (this.#wired.has(doc)) return;
    this.#wired.add(doc);
    doc.addEventListener("keydown", (e) => this.#onKey(e));
    doc.addEventListener("click", (e) => {
      // A touch already handled as a tap (see #wireSwipe).
      if (performance.now() - this.#tapped < 700) return e.preventDefault();
      this.#onDocTap(doc, e);
    });
    doc.addEventListener("wheel", (e) => this.#onWheel(e), { passive: false });
    doc.addEventListener("selectionchange", () => this.#onSelectionChange());
    doc.addEventListener("scroll", () => this.#onScroll(), { passive: true });
    // Copy what the reader sees: without ruby readings in between.
    doc.addEventListener("copy", (e) => {
      const range = this.#liveSelection();
      if (!range || !e.clipboardData) return;
      e.clipboardData.setData("text/plain", rangeText(range));
      e.preventDefault();
    });
    this.#wireSwipe(doc);
  }

  /**
   * A tap (or click) on a section: follows links, opens footnotes and
   * highlights, else turns the page (sides) or shows the controls (middle).
   * @param {Document} doc
   * @param {{ target: EventTarget | null, clientX: number, clientY: number, preventDefault(): void }} e
   */
  #onDocTap(doc, e) {
    const link = /** @type {Element} */ (e.target).closest?.(LINKS);
    if (link) {
      e.preventDefault();
      const href = link.getAttribute("href") ?? link.getAttributeNS(XLINK_NS, "href") ?? "";
      if (!/^[a-z][a-z0-9+.-]*:/i.test(href)) {
        if (isNoteref(link)) this.#footnote(link, href);
        else this.#follow(href);
      }
      return;
    }
    if (!this.notePop.hidden) return this.hideFootnote();
    if (doc.getSelection()?.toString()) return;
    const hit = this.#highlightAt(doc, e.clientX, e.clientY);
    if (hit) {
      this.dispatchEvent(new CustomEvent("fumi-highlight-click", { detail: { highlight: { ...hit.h }, rect: this.#hostRect(hit.range) } }));
      return;
    }
    const x = e.clientX / this.#host.W;
    if (x < 1 / 3) this.#turn("left");
    else if (x > 2 / 3) this.#turn("right");
    else this.#controls?.toggle();
  }

  /**
   * Highlights every match of the active search in a section document (the
   * first 1000, or `atLeast` when the match to show is further on) and
   * returns their ranges.
   * @param {Document} doc @param {number} atLeast
   */
  #highlight(doc, atLeast) {
    const win = /** @type {any} */ (doc.defaultView);
    const paints = Boolean(win?.CSS?.highlights && win.Highlight);
    if (paints) win.CSS.highlights.delete("fumi-search");
    if (!this.#search) return [];
    const matches = findMatches(doc, this.#search.query, Math.max(1000, atLeast));
    if (paints && matches.length) win.CSS.highlights.set("fumi-search", new win.Highlight(...matches.slice(0, 1000)));
    return matches;
  }

  /**
   * Turns pages with horizontal swipes on touch screens. On a section
   * document, short taps are handled here too: iOS Safari sends no click for
   * a tap on plain text when only the document listens for clicks.
   * @param {Document | HTMLElement} target
   */
  #wireSwipe(target) {
    target.addEventListener("touchstart", (e) => {
      const t = /** @type {TouchEvent} */ (e).changedTouches[0];
      this.#touch = { x: t.clientX, y: t.clientY, t: performance.now(), n: /** @type {TouchEvent} */ (e).touches.length };
    }, { passive: true });
    target.addEventListener("touchend", (e) => {
      const te = /** @type {TouchEvent} */ (e);
      const t = te.changedTouches[0];
      const dx = t.clientX - this.#touch.x;
      const dy = t.clientY - this.#touch.y;
      const dt = performance.now() - this.#touch.t;
      if (target.nodeType === Node.DOCUMENT_NODE && this.#touch.n === 1 && !te.touches.length && Math.hypot(dx, dy) < 10 && dt < 500) {
        const el = /** @type {Element} */ (te.target);
        // Links keep their own click (iOS sends one for them).
        if (el?.closest?.(LINKS) || this.#zoom > 1) return;
        this.#tapped = performance.now();
        this.#tapPoint = { x: t.clientX, y: t.clientY };
        this.#onDocTap(/** @type {Document} */ (target), { target: el, clientX: t.clientX, clientY: t.clientY, preventDefault() {} });
        return;
      }
      // Not while zoomed in (dragging pans), pinching, or scrolling a scrolled section.
      if (this.#zoom > 1 || te.touches.length || this.#gesture.dist || this.#textDrag) return;
      if (this.#scrolled && !this.#paged) return;
      if (Math.abs(dx) > 40 && Math.abs(dx) > 2 * Math.abs(dy) && dt < 800) {
        // Swiping left reveals what is to the right, and vice versa.
        this.#turn(dx < 0 ? "right" : "left");
      }
    }, { passive: true });
  }

  /** @param {WheelEvent} e */
  #onWheel(e) {
    if (this.#scrolled && !this.#paged && !e.ctrlKey) return this.#onScrollWheel(e);
    if (this.#strip.active) return;
    e.preventDefault();
    if (this.#paged && e.ctrlKey) {
      // Ctrl+wheel, and trackpad pinches, zoom at the pointer.
      this.#setZoom(this.#zoom * Math.exp(-e.deltaY * 0.01), e.clientX, e.clientY);
      return;
    }
    if (this.#paged && this.#zoom > 1) {
      this.#panBy(-e.deltaX, -e.deltaY);
      return;
    }
    const now = performance.now();
    if (now - this.#lastWheel < 250) return;
    this.#lastWheel = now;
    const d = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
    if (d > 0) this.next();
    else if (d < 0) this.prev();
  }

  /**
   * Scrolled flow: the wheel scrolls the section (a vertical wheel moves
   * vertical text along its lines' axis), and at either end, once the
   * scrolling has settled, moves on to the next or previous section.
   * @param {WheelEvent} e
   */
  #onScrollWheel(e) {
    const d = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
    if (this.#axis !== "y" && Math.abs(e.deltaY) >= Math.abs(e.deltaX)) {
      e.preventDefault();
      this.iframe.contentWindow?.scrollBy({ left: this.#axis === "-x" ? -e.deltaY : e.deltaY, top: 0, behavior: "instant" });
    }
    const dir = d > 0 ? 1 : d < 0 ? -1 : 0;
    const now = performance.now();
    if (!dir || !this.#atEdge(dir) || now - this.#lastScroll < 400 || now - this.#lastWheel < 700) return;
    this.#lastWheel = now;
    e.preventDefault();
    dir > 0 ? this.next() : this.prev();
  }

  /**
   * The section and fragment a link in the current section points at.
   * @param {string} href
   * @returns {Promise<{ section: number, fragment: string }>}
   */
  async #locate(href) {
    // A bare fragment stays in this section.
    if (href.startsWith("#")) {
      let fragment = href.slice(1);
      try {
        fragment = decodeURIComponent(fragment);
      } catch {
        // Keep it as written.
      }
      return { section: this.#section, fragment };
    }
    const base = this.#book.sections[this.#section].path;
    return this.#call("locate", { base, href });
  }

  /** @param {string} href */
  async #follow(href) {
    const { section, fragment } = await this.#locate(href);
    if (section === this.#section && fragment) {
      const el = this.iframe.contentDocument?.getElementById(fragment);
      if (el) this.#show(this.#pageOf(el));
    } else if (section >= 0) {
      await this.#render(section, 0, fragment);
    }
  }

  /** @param {"left" | "right"} side */
  #turn(side) {
    // In a right-to-left book the next page is on the left.
    const forward = (side === "left") === (this.direction === "rtl");
    return forward ? this.next() : this.prev();
  }

  /** @param {KeyboardEvent} e */
  #onKey(e) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === "Escape" && !this.notePop.hidden) {
      this.hideFootnote();
      e.preventDefault();
      return;
    }
    const ui = this.#controls?.key(e);
    if (ui === "ignore") return;
    if (ui === "handled") {
      e.preventDefault();
      return;
    }
    switch (e.key) {
      case "ArrowLeft":
        this.#turn("left");
        break;
      case "ArrowRight":
        this.#turn("right");
        break;
      case "ArrowDown":
      case "ArrowUp": {
        if (this.#strip.active) {
          this.stripBox.scrollTop += e.key === "ArrowDown" ? 48 : -48;
          break;
        }
        if (!this.#scrolled || this.#paged) return;
        const step = (e.key === "ArrowDown" ? 1 : -1) * 48;
        if (this.#atEdge(Math.sign(step))) step > 0 ? this.next() : this.prev();
        else this.#scrollTo(Math.max(0, this.#scrollPos() + step));
        break;
      }
      case "PageDown":
      case " ":
        this.next();
        break;
      case "PageUp":
        this.prev();
        break;
      case "+":
      case "=":
        if (!this.#paged) return;
        this.#setZoom(this.#zoom * 1.25);
        break;
      case "-":
        if (!this.#paged) return;
        this.#setZoom(this.#zoom / 1.25);
        break;
      case "0":
        if (!this.#paged) return;
        this.#setZoom(1);
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  /**
   * A small image of a page of a comic or PDF, as an object URL owned by
   * the reader (valid until another book is opened). Null for other books.
   * @param {number} index section (page) index
   * @param {number} [width] CSS pixels
   * @returns {Promise<string | null>}
   */
  thumbnail(index, width = 120) {
    const book = this.#book;
    if (!book?.fixedLayout || !book.sections[index]) return Promise.resolve(null);
    let url = this.#thumbs.get(index);
    if (!url) {
      url = this.#makeThumbnail(index, width).catch(() => null);
      this.#thumbs.set(index, url);
    }
    return url;
  }

  /** @param {number} index @param {number} width */
  async #makeThumbnail(index, width) {
    let blob = null;
    if (paged(this.#book.format)) {
      const px = Math.round(width * Math.min(2, globalThis.devicePixelRatio || 1));
      blob = (await this.#call("thumbnail", { index, width: px, height: px * 2 })).blob;
    } else if (this.#files) {
      blob = this.#files[index];
    } else if (this.#book.format === "comic") {
      const r = await this.#call("resource", { base: "", href: this.#book.sections[index].path });
      if (r) blob = new Blob([r.bytes], { type: r.type });
    }
    return blob ? URL.createObjectURL(blob) : null;
  }

  // ---- Panel view (comics) ----

  /**
   * Panel view: turning pages steps through each comic page's panels,
   * zoomed to fill the view, before moving on (attribute `panel-view`).
   */
  get panelView() {
    return this.hasAttribute("panel-view");
  }

  set panelView(on) {
    this.toggleAttribute("panel-view", Boolean(on));
  }

  /**
   * Author-defined panels for panel view: fumi's panel metadata, as an
   * object or JSON text (`{ "fumiPanels": 1, "pages": [{ "page": 0,
   * "panels": [{ "x", "y", "w", "h" }…] }…] }`, see `panel_data.rs` in fumi-core), or null.
   * Listed panels are visited in their order instead of the detected ones;
   * pages without valid entries keep detection. Setting it overrides the
   * book's own `fumi-panels.json` until another book is opened; null goes
   * back to the book's own. Reading it gives the data set, or null.
   */
  get panelData() {
    return this.#userPanelData;
  }

  set panelData(data) {
    this.#userPanelData = data ?? null;
    this.#applyPanelData();
  }

  /** Takes the panel sidecar the worker read with the book. */
  #takePanelData() {
    const book = this.#book;
    this.#bookPanelData = book?.panelData || null;
    if (book) delete book.panelData;
    this.#applyPanelData();
  }

  #applyPanelData() {
    this.#authorPanels = null;
    this.#panels = new Map();
    if (this.#panel >= 0) this.#setZoom(1);
    this.#panel = -1;
    this.#panelsRead = this.#readPanelData();
  }

  async #readPanelData() {
    const book = this.#book;
    const user = this.#userPanelData;
    const own = this.#bookPanelData;
    if (!book || (user == null && own == null)) return;
    const paths = book.sections.map((/** @type {{ path: string }} */ s) => s.path);
    // Data the page set that is unusable gives way to the book's own.
    for (const data of [user, own]) {
      if (data == null) continue;
      let found = null;
      try {
        found = await this.#rpc.call("panelData", { json: typeof data === "string" ? data : JSON.stringify(data), paths });
      } catch {
        // No JSON, or the book was closed.
      }
      if (book !== this.#book || user !== this.#userPanelData || own !== this.#bookPanelData) return;
      if (found) {
        this.#authorPanels = found;
        return;
      }
    }
  }

  /** Whether panel view applies to the book shown (image pages, not a strip). */
  get canPanelView() {
    return Boolean(this.#book && this.#paged && !this.#strip.active && (this.#files || this.#book.format === "comic"));
  }

  /**
   * The panels of page `index` in reading order, as fractions of the page
   * ({ x, y, w, h }); empty when none were found. The author's (see
   * `panelData`) when given for the page, else detected from the image
   * along its gutters, then cached.
   * @param {number} index
   */
  async panels(index) {
    await this.#panelsRead;
    const authored = this.#authorPanels?.get(index);
    if (authored) return authored.map((r) => ({ ...r }));
    const known = this.#panels.get(index);
    if (known) return known;
    const img = /** @type {HTMLImageElement | null} */ ([...this.spreadBox.children].find((el) => el instanceof HTMLImageElement && el.dataset.index === String(index)) ?? null);
    let found = /** @type {{x: number, y: number, w: number, h: number}[]} */ ([]);
    try {
      let source = img;
      if (!source) {
        source = new Image();
        source.src = await this.#imageUrl(index);
        await source.decode();
      }
      const k = Math.min(1, 512 / Math.max(source.naturalWidth, source.naturalHeight));
      const w = Math.max(1, Math.round(source.naturalWidth * k));
      const h = Math.max(1, Math.round(source.naturalHeight * k));
      const canvas = new OffscreenCanvas(w, h);
      const ctx = /** @type {OffscreenCanvasRenderingContext2D} */ (canvas.getContext("2d", { willReadFrequently: true }));
      ctx.drawImage(source, 0, 0, w, h);
      const rgba = ctx.getImageData(0, 0, w, h).data;
      found = await this.#rpc.call("panels", { rgba: rgba.buffer, width: w, height: h, rtl: this.direction === "rtl" }, [rgba.buffer]);
      // The URL stays: it is the cached one the page is shown with later.
    } catch {
      found = [];
    }
    this.#panels.set(index, found);
    return found;
  }

  /**
   * In panel view, moves to the next (1) or previous (-1) panel of the
   * spread shown. Returns false when the page should turn instead: past the
   * last panel, or back from the whole page.
   * @param {number} dir
   */
  async #panelStep(dir) {
    if (!this.panelView || !this.canPanelView) return false;
    const pages = this.#spreads[this.#spread] ?? [];
    const spread = this.#spread;
    /** @type {{ page: number, rect: {x: number, y: number, w: number, h: number} }[]} */
    const all = [];
    for (const p of pages) for (const rect of await this.panels(p)) all.push({ page: p, rect, author: Boolean(this.#authorPanels?.has(p)) });
    if (spread !== this.#spread || !all.length) return false;
    const next = this.#panel + dir;
    if (next >= all.length || (this.#panel < 0 && dir < 0)) {
      if (this.#panel >= 0) this.#setZoom(1);
      this.#panel = -1;
      return false;
    }
    this.#panel = next;
    if (next < 0) {
      this.#animateZoom(() => this.#setZoom(1));
    } else {
      const { page, rect } = all[next];
      this.#animateZoom(() => this.#zoomToPanel(page, rect));
    }
    this.dispatchEvent(new CustomEvent("fumi-panel", { detail: { panel: this.#panel, count: all.length, page: next < 0 ? pages[0] : all[next].page, source: next < 0 ? null : all[next].author ? "author" : "detected" } }));
    return true;
  }

  /** @param {() => void} change */
  #animateZoom(change) {
    const box = this.spreadBox;
    if (!globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
      box.style.transition = "transform 0.3s ease";
      box.addEventListener("transitionend", () => (box.style.transition = ""), { once: true });
      setTimeout(() => (box.style.transition = ""), 400);
    }
    change();
  }

  /**
   * Zooms so `rect` (fractions of page `index`) fills the view.
   * @param {number} index @param {{x: number, y: number, w: number, h: number}} rect
   */
  #zoomToPanel(index, rect) {
    const box = this.spreadBox;
    const el = /** @type {HTMLElement | undefined} */ ([...box.children].find((c) => /** @type {HTMLElement} */ (c).dataset.index === String(index)));
    if (!el) return;
    // Layout positions, unaffected by the current transform.
    const z0 = this.#zoom;
    const b = box.getBoundingClientRect();
    const e = el.getBoundingClientRect();
    const left = (e.left - b.left) / z0;
    const top = (e.top - b.top) / z0;
    const pw = rect.w * el.offsetWidth;
    const ph = rect.h * el.offsetHeight;
    const u = left + (rect.x + rect.w / 2) * el.offsetWidth - box.offsetWidth / 2;
    const v = top + (rect.y + rect.h / 2) * el.offsetHeight - box.offsetHeight / 2;
    const z = Math.min(5, Math.max(1, Math.min(box.offsetWidth / (pw * 1.06), box.offsetHeight / (ph * 1.06))));
    this.#zoom = z;
    this.#pan = { x: -u * z, y: -v * z };
    this.#applyZoom();
  }

  // ---- Zoom (fixed layout) ----

  /** Zoom of comic, PDF and fixed-layout pages: 1 fits the page, up to 5. */
  get zoom() {
    return this.#zoom;
  }

  set zoom(z) {
    this.#setZoom(z);
  }

  /**
   * Zooms to `z`, keeping the point under (clientX, clientY) in place
   * (default: the centre).
   * @param {number} z @param {number} [clientX] @param {number} [clientY]
   */
  #setZoom(z, clientX, clientY) {
    if (!this.#paged || this.#strip.active) return;
    const zoom = Math.min(5, Math.max(1, z));
    const r = this.getBoundingClientRect();
    // The point relative to the spread's centre, which the scale is about.
    const box = this.spreadBox;
    const cx = box.offsetLeft + box.offsetWidth / 2;
    const cy = box.offsetTop + box.offsetHeight / 2;
    const px = clientX === undefined ? 0 : clientX - r.left - cx;
    const py = clientY === undefined ? 0 : clientY - r.top - cy;
    const k = zoom / this.#zoom;
    this.#pan = { x: px - (px - this.#pan.x) * k, y: py - (py - this.#pan.y) * k };
    this.#zoom = zoom;
    this.#applyZoom();
    // Sharper PDF pages once the zoom settles.
    clearTimeout(this.#zoomTimer);
    if (paged(this.#book?.format)) this.#zoomTimer = window.setTimeout(() => this.#refreshPdf(), 200);
  }

  /** @param {number} dx @param {number} dy */
  #panBy(dx, dy) {
    this.#pan = { x: this.#pan.x + dx, y: this.#pan.y + dy };
    this.#applyZoom();
  }

  #applyZoom() {
    const box = this.spreadBox;
    const z = this.#zoom;
    // Keep the pages covering the view: pan at most to their edges.
    const pages = /** @type {HTMLElement[]} */ ([...box.querySelectorAll(":scope > :not(.pending)")]);
    const w = pages.reduce((sum, p) => sum + p.offsetWidth, 0);
    const h = Math.max(0, ...pages.map((p) => p.offsetHeight));
    const mx = Math.max(0, (w * z - box.offsetWidth) / 2);
    const my = Math.max(0, (h * z - box.offsetHeight) / 2);
    this.#pan = { x: Math.min(mx, Math.max(-mx, this.#pan.x)), y: Math.min(my, Math.max(-my, this.#pan.y)) };
    if (z === 1) this.#pan = { x: 0, y: 0 };
    box.style.transform = z === 1 ? "" : `translate(${this.#pan.x}px, ${this.#pan.y}px) scale(${z})`;
    this.toggleAttribute("data-zoomed", z > 1);
  }

  /** Drag to pan when zoomed; pinch with two fingers to zoom. @param {HTMLElement} target */
  #wirePointers(target) {
    target.addEventListener("pointerdown", (e) => {
      if (!this.#paged) return;
      this.#pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (this.#pointers.size === 1) this.#gesture = { zoom: this.#zoom, dist: 0, moved: false };
      if (this.#pointers.size === 2) {
        const [a, b] = [...this.#pointers.values()];
        this.#gesture = { zoom: this.#zoom, dist: Math.hypot(a.x - b.x, a.y - b.y), moved: true };
      }
    });
    target.addEventListener("pointermove", (e) => {
      const last = this.#pointers.get(e.pointerId);
      if (!last) return;
      const now = { x: e.clientX, y: e.clientY };
      this.#pointers.set(e.pointerId, now);
      if (this.#pointers.size === 2 && this.#gesture.dist) {
        const [a, b] = [...this.#pointers.values()];
        const dist = Math.hypot(a.x - b.x, a.y - b.y);
        this.#setZoom((this.#gesture.zoom * dist) / this.#gesture.dist, (a.x + b.x) / 2, (a.y + b.y) / 2);
      } else if (this.#pointers.size === 1 && this.#zoom > 1) {
        const dx = now.x - last.x;
        const dy = now.y - last.y;
        if (Math.abs(dx) + Math.abs(dy) > 0) {
          if (!this.#gesture.moved && Math.hypot(dx, dy) < 3) return void this.#pointers.set(e.pointerId, last);
          this.#gesture.moved = true;
          target.classList.add("dragging");
          target.setPointerCapture?.(e.pointerId);
          this.#panBy(dx, dy);
        }
      }
    });
    const end = (/** @type {PointerEvent} */ e) => {
      this.#pointers.delete(e.pointerId);
      target.classList.remove("dragging");
      if (!this.#pointers.size) {
        // Let the click that ends a drag or pinch through only after it is ignored.
        setTimeout(() => {
          if (!this.#pointers.size) this.#gesture = { zoom: this.#zoom, dist: 0, moved: false };
        }, 0);
      }
    };
    target.addEventListener("pointerup", end);
    target.addEventListener("pointercancel", end);
  }

  // ---- Fixed layout: comics and fixed-layout EPUB ----

  /** @param {{ section?: number } | null} [start] */
  async #startPaged(start) {
    this.#paged = true;
    this.toggleAttribute("data-paged", true);
    await this.#computeSpreads();
    const section = start?.section ?? 0;
    await this.#renderSpread(this.#spreadOf(section < this.#book.sections.length ? section : 0));
  }

  #wantsDouble() {
    const mode = this.getAttribute("spread") || "auto";
    if (mode !== "auto") return mode === "double";
    // The book's own rendition:spread: "none" keeps one page, "both" pairs
    // pages in portrait too (unless the reader is phone-narrow), "landscape"
    // and "auto" pair them in landscape.
    const book = this.#book?.spread;
    if (book === "none") return false;
    const r = this.getBoundingClientRect();
    if (book === "both" && r.width >= 480) return true;
    return r.width > r.height;
  }

  /** Shows a fixed-layout section of a mixed book. @param {number} index */
  async #enterPaged(index) {
    this.#paged = true;
    this.toggleAttribute("data-paged", true);
    await this.#computeSpreads();
    await this.#renderSpread(this.#spreadOf(index));
  }

  /** Back from a fixed-layout section to reflowable text. */
  #leavePaged() {
    if (!this.#paged) return;
    this.#zoom = 1;
    this.#applyZoom();
    this.#paged = false;
    this.removeAttribute("data-paged");
    for (const el of [...this.spreadBox.children]) this.#dropPage(el);
  }

  async #computeSpreads() {
    this.#strip.setup();
    this.#double = !this.#strip.active && this.#wantsDouble();
    const n = this.#book.sections.length;
    this.#spreads = this.#double
      ? await this.#call("spreads", {
          // A reflowable section never shares a spread.
          slots: this.#mixed ? this.#book.slots.map((/** @type {number} */ v, /** @type {number} */ i) => (this.#book.sections[i].fixed ? v : 3)) : this.#book.slots,
          rtl: this.direction === "rtl",
          cover: !this.#shift,
        })
      : Array.from({ length: n }, (_, i) => [i]);
  }

  async #repaginate() {
    const page = this.#section;
    await this.#computeSpreads();
    await this.#renderSpread(this.#spreadOf(page));
  }

  /** @param {number} section */
  #spreadOf(section) {
    return Math.max(0, this.#spreads.findIndex((s) => s.includes(section)));
  }

  /**
   * Shows spread `index` (clamped).
   * @param {number} index
   * @param {0 | "last"} [page] where to land in a reflowable section of a mixed book
   */
  async #renderSpread(index, page = 0) {
    if (index < 0 || index >= this.#spreads.length) return;
    if (this.#mixed && !this.#book.sections[this.#spreads[index][0]].fixed) return this.#render(this.#spreads[index][0], page);
    if (this.#strip.active) return this.#strip.goTo(index);
    const token = ++this.#token;
    const pages = this.#spreads[index];
    const box = this.spreadBox;
    const els = await Promise.all(pages.map((p) => this.#pageElement(p)));
    if (token !== this.#token) {
      for (const el of els) this.#dropPage(el);
      return;
    }
    for (const el of [...box.children]) if (!els.includes(/** @type {HTMLElement} */ (el))) this.#dropPage(el);
    for (const el of els) el.classList.remove("pending");
    box.classList.toggle("rtl", this.direction === "rtl");
    box.classList.toggle("two", pages.length === 2);
    if (index !== this.#spread && this.#zoom !== 1) {
      this.#zoom = 1;
      this.#applyZoom();
    }
    if (index !== this.#spread) this.#panel = -1;
    this.#spread = index;
    this.#section = pages[0];
    if (this.#pdfSel && !pages.includes(this.#pdfSel.page)) this.clearSelection();
    this.#fitFixed();

    const n = this.#book.sections.length;
    const shown = pages.map((p) => p + 1).sort((a, b) => a - b);
    this.status.textContent = `${shown.join("–")} / ${n}`;
    this.dispatchEvent(new CustomEvent("fumi-relocate", { detail: this.location }));
    this.#scheduleSave();
    this.#prefetch(index);
  }

  /**
   * Builds the element for one page, appended to the spread box hidden
   * (iframes must be in the document to load, and moving them reloads them).
   * @param {number} index
   * @returns {Promise<HTMLElement>}
   */
  async #pageElement(index) {
    const box = this.spreadBox;
    if (paged(this.#book.format)) return this.#pdfPage(index);
    if (this.#files || this.#book.format === "comic") {
      const img = new Image();
      img.className = "pending";
      img.alt = `Page ${index + 1}`;
      img.dataset.index = String(index);
      img.draggable = false;
      img.src = await this.#imageUrl(index);
      await img.decode().catch(() => {});
      img.dataset.w = String(img.naturalWidth || 1);
      img.dataset.h = String(img.naturalHeight || 1);
      box.append(img);
      return img;
    }
    // Fixed-layout EPUB page.
    const { html, path } = await this.#call("section", { index });
    const { text, type } = await this.#prepare(html, path);
    const url = URL.createObjectURL(new Blob([text], { type }));
    const wrap = document.createElement("div");
    wrap.className = "fxl-page pending";
    wrap.dataset.url = url;
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-same-origin");
    frame.title = `page ${index + 1}`;
    wrap.append(frame);
    box.append(wrap);
    await new Promise((resolve) => {
      frame.onload = resolve;
      frame.src = url;
    });
    const doc = frame.contentDocument;
    if (doc) {
      await imagesReady(doc);
      const [w, h] = viewportOf(doc, this.spreadBox.clientWidth, this.spreadBox.clientHeight);
      wrap.dataset.w = String(w);
      wrap.dataset.h = String(h);
      // device-width / device-height follow the display area as it resizes.
      const meta = doc.querySelector('meta[name="viewport"]')?.getAttribute("content") || "";
      wrap.dataset.device = (/width\s*=\s*device-width/i.test(meta) ? "w" : "") + (/height\s*=\s*device-height/i.test(meta) ? "h" : "");
    }
    return wrap;
  }

  /**
   * Opening a PDF in parts reads only the first page's size, standing in
   * for the others: once every size is read, lays the book out again if
   * any differs.
   * @param {any} book
   */
  async #pdfSizes(book) {
    const r = await this.#call("pdfSizes", {}).catch(() => null);
    if (!r || this.#book !== book) return;
    const changed =
      r.sizes.some((/** @type {number} */ v, /** @type {number} */ i) => Math.abs(v - book.sizes[i]) > 0.01) ||
      r.slots.some((/** @type {number} */ v, /** @type {number} */ i) => v !== book.slots[i]);
    book.sizes = r.sizes;
    book.slots = r.slots;
    if (changed) await this.#repaginate();
  }

  /** Pixel box PDF pages are rendered to fit: the whole spread area, at device resolution. */
  #pdfPixels() {
    // Device pixels times the zoom, within a sane raster size.
    const scale = Math.min(3, globalThis.devicePixelRatio || 1) * this.#zoom;
    const fit = Math.min(scale, 8192 / Math.max(1, this.spreadBox.clientWidth, this.spreadBox.clientHeight));
    const w = Math.max(1, Math.round(this.spreadBox.clientWidth * fit));
    const h = Math.max(1, Math.round(this.spreadBox.clientHeight * fit));
    return { w, h, key: `${w}x${h}` };
  }

  /** Renders (or reuses) a PDF page bitmap. @param {number} index */
  #pdfBitmap(index) {
    const { w, h, key } = this.#pdfPixels();
    const cached = this.#pdfPages.get(index);
    if (cached && cached.px === key) return cached.bitmap;
    if (cached) cached.bitmap.then((b) => b.bitmap.close()).catch(() => {});
    const bitmap = this.#call("render", { index, width: w, height: h });
    this.#pdfPages.set(index, { px: key, bitmap });
    bitmap.catch(() => this.#pdfPages.delete(index));
    return bitmap;
  }

  /** @param {number} index @returns {Promise<HTMLElement>} */
  async #pdfPage(index) {
    const wrap = document.createElement("div");
    wrap.className = "pdf-page pending";
    wrap.setAttribute("role", "img");
    wrap.setAttribute("aria-label", `Page ${index + 1}`);
    const sizes = this.#book.sizes;
    wrap.dataset.w = String(sizes[2 * index] || 612);
    wrap.dataset.h = String(sizes[2 * index + 1] || 792);
    wrap.dataset.index = String(index);
    const canvas = document.createElement("canvas");
    wrap.append(canvas);
    await this.#paintPdf(wrap);
    this.spreadBox.append(wrap);
    this.#wirePdfText(wrap);
    await this.#pdfLayers(wrap).catch(() => {});
    if (this.#search) await this.#pdfHits(wrap, this.#search.query);
    return wrap;
  }

  /** Draws a PDF page's bitmap into its canvas. @param {HTMLElement} wrap */
  async #paintPdf(wrap) {
    const index = Number(wrap.dataset.index);
    await this.#fontsFor(index);
    const { width, height, bitmap, missing } = await this.#pdfBitmap(index);
    if (missing.length) this.#needFonts(missing);
    // A PDF read in parts may have guessed the page's size: the bitmap has
    // its true shape.
    const w = Number(wrap.dataset.w);
    if (width && height && Math.abs(w / Number(wrap.dataset.h) - width / height) > 0.005) {
      const h = (w * height) / width;
      wrap.dataset.h = String(h);
      if (this.#book?.sizes) this.#book.sizes[2 * index + 1] = h;
      if (!wrap.classList.contains("pending")) this.#fitFixed();
    }
    const canvas = /** @type {HTMLCanvasElement} */ (wrap.querySelector("canvas"));
    canvas.width = width;
    canvas.height = height;
    canvas.getContext("2d")?.drawImage(bitmap, 0, 0);
    wrap.dataset.px = this.#pdfPixels().key;
  }

  /** Marks search matches on a PDF page. @param {HTMLElement} wrap @param {string} query */
  async #pdfHits(wrap, query) {
    const rects = /** @type {number[][]} */ (await this.#call("rects", { index: Number(wrap.dataset.index), query }));
    for (const el of wrap.querySelectorAll(".hit")) el.remove();
    for (const [x, y, w, h] of rects) {
      const el = document.createElement("div");
      el.className = "hit";
      el.style.cssText = `left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${h * 100}%`;
      wrap.append(el);
    }
  }

  // ---- PDF text: selection, highlights and links ----

  /**
   * Fetches the stand-in fonts a PDF page needs before it is drawn, when
   * a URL is set for them (so the page is drawn once, with its text).
   * @param {number} index
   */
  async #fontsFor(index) {
    let needed = this.#neededFonts.get(index);
    if (!needed) {
      needed = this.#call("neededFonts", { index }).catch(() => []);
      this.#neededFonts.set(index, needed);
    }
    const loads = [];
    for (const wanted of await needed) {
      const [family, url] = this.#fontFor(wanted);
      if (!url) continue;
      const key = `${family}\n${url}`;
      let load = this.#fontLoads.get(key);
      if (!load) {
        load = this.#call("font", { family, url: new URL(url, document.baseURI).href }).then(
          () => true,
          (err) => {
            this.dispatchEvent(new CustomEvent("fumi-error", { detail: err }));
            return false;
          },
        );
        this.#fontLoads.set(key, load);
      }
      loads.push(load);
    }
    await Promise.all(loads);
  }

  /** The text layer of a PDF page. @param {number} index @returns {Promise<PdfGlyphs>} */
  #glyphsOf(index) {
    let load = this.#glyphLoads.get(index);
    if (!load) {
      const book = this.#book;
      load = this.#call("glyphs", { index }).then((/** @type {PdfGlyphs} */ g) => {
        if (book === this.#book) this.#glyphs.set(index, g);
        return g;
      });
      load.catch(() => this.#glyphLoads.delete(index));
      this.#glyphLoads.set(index, load);
      // Keep the text of the pages near the reader only.
      if (this.#glyphLoads.size > 48) {
        const oldest = /** @type {number} */ (this.#glyphLoads.keys().next().value);
        this.#glyphLoads.delete(oldest);
        this.#glyphs.delete(oldest);
      }
    }
    return load;
  }

  /** Adds the links, highlights and readable text of a PDF page. @param {HTMLElement} wrap */
  async #pdfLayers(wrap) {
    const index = Number(wrap.dataset.index);
    const book = this.#book;
    const [glyphs, links] = await Promise.all([this.#glyphsOf(index), this.#call("links", { index })]);
    if (book !== this.#book || !wrap.isConnected) return;
    for (const el of wrap.querySelectorAll(":scope > :is(a.link, .sr)")) el.remove();
    const text = glyphs.text.map((t, i) => (i ? SEPARATORS[glyphs.sep[i]] ?? "" : "") + t).join("");
    if (text.trim()) {
      // The page's text for screen readers (the canvas is only pixels).
      const sr = document.createElement("div");
      sr.className = "sr";
      sr.textContent = text;
      wrap.append(sr);
    }
    for (const link of /** @type {{ rect: number[], uri?: string, page?: number }[]} */ (links)) {
      const a = document.createElement("a");
      a.className = "link";
      const [x, y, w, h] = link.rect;
      a.style.cssText = `left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${h * 100}%`;
      if (link.uri !== undefined) {
        // Only web and mail addresses: never javascript: or local files.
        if (!/^(https?:|mailto:)/i.test(link.uri)) continue;
        a.href = link.uri;
        a.target = "_blank";
        a.rel = "noopener noreferrer";
        a.setAttribute("aria-label", link.uri);
        a.title = link.uri;
      } else if (typeof link.page === "number") {
        const page = link.page;
        a.href = `#page-${page + 1}`;
        a.setAttribute("aria-label", `Page ${page + 1}`);
        a.addEventListener("click", (e) => {
          e.preventDefault();
          this.goTo({ section: page });
        });
      } else continue;
      a.addEventListener("click", (e) => e.stopPropagation());
      a.addEventListener("pointerdown", (e) => e.stopPropagation());
      wrap.append(a);
    }
    if (text.trim() || links.length) {
      wrap.setAttribute("role", "group");
    }
    this.#paintPdfMarks(wrap);
  }

  /** Repaints highlights and the selection on the shown PDF pages (or one page). @param {number} [page] */
  #repaintPdf(page) {
    for (const wrap of /** @type {HTMLElement[]} */ ([.../** @type {ShadowRoot} */ (this.shadowRoot).querySelectorAll(".pdf-page")])) {
      if (page === undefined || Number(wrap.dataset.index) === page) this.#paintPdfMarks(wrap);
    }
  }

  /** Paints a PDF page's highlights and selection. @param {HTMLElement} wrap */
  #paintPdfMarks(wrap) {
    const index = Number(wrap.dataset.index);
    const glyphs = this.#glyphs.get(index);
    let layer = /** @type {HTMLElement | null} */ (wrap.querySelector(":scope > .marks"));
    if (!glyphs) return layer?.replaceChildren();
    if (!layer) {
      layer = document.createElement("div");
      layer.className = "marks";
      wrap.querySelector("canvas")?.after(layer);
    }
    const boxes = [];
    for (const h of this.#highlights) {
      if (h.section !== index) continue;
      for (const [x, y, w, ht] of spanRects(glyphs, h.start.offset, h.end.offset - 1)) {
        const el = document.createElement("div");
        el.className = h.note ? "mark noted" : "mark";
        el.style.cssText = `left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${ht * 100}%;background:${HIGHLIGHT_COLORS[h.color] ?? HIGHLIGHT_COLORS.yellow}`;
        boxes.push(el);
      }
    }
    const t = this.#target;
    if (t && t.section === index) {
      for (const [x, y, w, ht] of spanRects(glyphs, t.start.offset, t.end.offset - 1)) {
        const el = document.createElement("div");
        el.className = "found";
        el.style.cssText = `left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${ht * 100}%`;
        boxes.push(el);
      }
    }
    const s = this.#pdfSel;
    if (s && s.page === index) {
      for (const [x, y, w, ht] of spanRects(glyphs, Math.min(s.a0, s.focus), Math.max(s.a1, s.focus))) {
        const el = document.createElement("div");
        el.className = "sel";
        el.style.cssText = `left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${ht * 100}%`;
        boxes.push(el);
      }
    }
    layer.replaceChildren(...boxes);
  }

  /** The PDF selection as `{ text, rect }`, or null. */
  #pdfSelection() {
    const s = this.#pdfSel;
    const glyphs = s && this.#glyphs.get(s.page);
    if (!s || !glyphs) return null;
    const from = Math.min(s.a0, s.focus);
    const to = Math.max(s.a1, s.focus);
    const text = spanText(glyphs, from, to);
    if (!text.trim()) return null;
    return { text, rect: this.#pdfRect(s.page, spanRects(glyphs, from, to)) };
  }

  /**
   * The box around page-fraction rects of a shown PDF page, relative to
   * the reader element.
   * @param {number} page @param {number[][]} rects
   */
  #pdfRect(page, rects) {
    const wrap = /** @type {HTMLElement | null} */ (/** @type {ShadowRoot} */ (this.shadowRoot).querySelector(`.pdf-page[data-index="${page}"]`));
    const h = this.getBoundingClientRect();
    if (!wrap || !rects.length) return { x: 0, y: 0, width: 0, height: 0 };
    const r = wrap.getBoundingClientRect();
    const left = Math.min(...rects.map((q) => q[0]));
    const top = Math.min(...rects.map((q) => q[1]));
    const right = Math.max(...rects.map((q) => q[0] + q[2]));
    const bottom = Math.max(...rects.map((q) => q[1] + q[3]));
    // Clip to the reader (a zoomed or scrolled page reaches past it).
    const x0 = Math.max(0, r.left + left * r.width - h.left);
    const y0 = Math.max(0, r.top + top * r.height - h.top);
    const x1 = Math.min(h.width, r.left + right * r.width - h.left);
    const y1 = Math.min(h.height, r.top + bottom * r.height - h.top);
    return { x: x0, y: y0, width: Math.max(0, x1 - x0), height: Math.max(0, y1 - y0) };
  }

  /** @param {string} color @param {string} note */
  async #addPdfHighlight(color, note) {
    const s = this.#pdfSel;
    const glyphs = s && this.#glyphs.get(s.page);
    if (!s || !glyphs) return null;
    const from = Math.min(s.a0, s.focus);
    const to = Math.max(s.a1, s.focus);
    const text = spanText(glyphs, from, to);
    if (!text.trim()) return null;
    const highlight = {
      id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
      section: s.page,
      // Glyph indices on the page (end exclusive), like DOM range offsets.
      start: { path: [], offset: from },
      end: { path: [], offset: to + 1 },
      text: text.length > 500 ? `${text.slice(0, 500)}…` : text,
      color: HIGHLIGHT_COLORS[color] ? color : "yellow",
      note,
      created: new Date().toISOString(),
      position: { section: s.page },
    };
    this.#highlights.push(highlight);
    this.#sortHighlights();
    this.clearSelection();
    await this.#highlightsChanged();
    return { ...highlight };
  }

  /** A pointer's place on a PDF page, as page fractions. @param {HTMLElement} wrap @param {{ clientX: number, clientY: number }} e */
  #pagePoint(wrap, e) {
    const r = wrap.getBoundingClientRect();
    return [(e.clientX - r.left) / Math.max(1, r.width), (e.clientY - r.top) / Math.max(1, r.height)];
  }

  #selectionChanged() {
    const sel = this.#pdfSelection();
    this.dispatchEvent(new CustomEvent("fumi-selection", { detail: sel }));
  }

  /**
   * Text selection on a PDF page: drag with a mouse, or hold a finger on
   * a word (then drag to extend). Double-click selects a word.
   * @param {HTMLElement} wrap
   */
  #wirePdfText(wrap) {
    if (wrap.dataset.wired) return;
    wrap.dataset.wired = "1";
    const glyphAtEvent = (/** @type {PointerEvent | MouseEvent} */ e, /** @type {number} */ near) => {
      const glyphs = this.#glyphs.get(Number(wrap.dataset.index));
      if (!glyphs) return -1;
      const [fx, fy] = this.#pagePoint(wrap, e);
      return glyphAt(glyphs, fx, fy, near);
    };
    const select = (/** @type {number} */ a0, /** @type {number} */ a1, /** @type {number} */ focus) => {
      const page = Number(wrap.dataset.index);
      const old = this.#pdfSel?.page;
      this.#pdfSel = { page, a0, a1, focus };
      if (old !== undefined && old !== page) this.#repaintPdf(old);
      this.#paintPdfMarks(wrap);
    };
    const capture = (/** @type {number} */ id) => {
      try {
        wrap.setPointerCapture(id);
      } catch {
        // The pointer is already up.
      }
    };
    const word = (/** @type {number} */ i) => {
      const glyphs = /** @type {PdfGlyphs} */ (this.#glyphs.get(Number(wrap.dataset.index)));
      return wordAt(glyphs, i);
    };
    wrap.addEventListener("pointerdown", (e) => {
      if (/** @type {Element} */ (e.target).closest?.("a")) return;
      if (e.pointerType === "mouse" && e.button !== 0) return;
      const i = glyphAtEvent(e, 0.004);
      if (i < 0) return;
      if (e.pointerType === "mouse") {
        // Dragging on text selects it, instead of panning the page.
        e.stopPropagation();
        const s = this.#pdfSel;
        const page = Number(wrap.dataset.index);
        if (e.shiftKey && s && s.page === page) {
          select(s.a0, s.a1, i);
          this.#textDrag = { wrap, page, id: e.pointerId, x: e.clientX, y: e.clientY, moved: true };
        } else {
          this.#textDrag = { wrap, page, id: e.pointerId, x: e.clientX, y: e.clientY, moved: false, anchor: i };
        }
        capture(e.pointerId);
        return;
      }
      // Touch: a long press selects the word under the finger.
      if (this.#press) clearTimeout(this.#press.timer);
      const id = e.pointerId;
      const { clientX: x, clientY: y } = e;
      this.#press = {
        id,
        x,
        y,
        timer: window.setTimeout(() => {
          this.#press = null;
          const [a, b] = word(i);
          select(a, b, a);
          // The finger now selects: no pan, swipe or tap for this touch.
          this.#pointers.delete(id);
          this.#gesture.moved = true;
          this.#textDrag = { wrap, page: Number(wrap.dataset.index), id, x, y, moved: true };
          capture(id);
          this.#selectionChanged();
          navigator.vibrate?.(10);
        }, 450),
      };
    });
    wrap.addEventListener("pointermove", (e) => {
      if (this.#press && this.#press.id === e.pointerId && Math.hypot(e.clientX - this.#press.x, e.clientY - this.#press.y) > 8) {
        clearTimeout(this.#press.timer);
        this.#press = null;
      }
      const d = this.#textDrag;
      if (d && d.id === e.pointerId && d.wrap === wrap) {
        e.stopPropagation();
        if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 3) return;
        const i = glyphAtEvent(e, Infinity);
        if (i < 0) return;
        if (!d.moved) {
          d.moved = true;
          const a = /** @type {number} */ (d.anchor);
          select(a, a, i);
        } else if (this.#pdfSel) select(this.#pdfSel.a0, this.#pdfSel.a1, i);
        return;
      }
      if (e.pointerType === "mouse" && !e.buttons) wrap.style.cursor = glyphAtEvent(e, 0.004) >= 0 ? "text" : "";
    });
    const end = (/** @type {PointerEvent} */ e) => {
      if (this.#press?.id === e.pointerId) {
        clearTimeout(this.#press.timer);
        this.#press = null;
      }
      const d = this.#textDrag;
      if (!d || d.id !== e.pointerId) return;
      if (!d.moved) {
        // A plain click on text: a tap, as anywhere else.
        this.#textDrag = null;
        return;
      }
      this.#selectionChanged();
      // Let the click (and touchend) that ends the drag see it, then forget it.
      setTimeout(() => {
        if (this.#textDrag === d) this.#textDrag = null;
      }, 0);
    };
    wrap.addEventListener("pointerup", end);
    wrap.addEventListener("pointercancel", end);
    wrap.addEventListener("click", (e) => {
      if (this.#textDrag?.moved) {
        e.stopPropagation();
        return;
      }
      if (this.#pdfSel) return;
      // A click on a highlight opens it.
      const index = Number(wrap.dataset.index);
      const glyphs = this.#glyphs.get(index);
      if (!glyphs) return;
      const [fx, fy] = this.#pagePoint(wrap, e);
      for (const h of this.#highlights) {
        if (h.section !== index) continue;
        const rects = spanRects(glyphs, h.start.offset, h.end.offset - 1);
        if (rects.some(([x, y, w, ht]) => fx >= x && fx <= x + w && fy >= y && fy <= y + ht)) {
          e.stopPropagation();
          this.dispatchEvent(new CustomEvent("fumi-highlight-click", { detail: { highlight: { ...h }, rect: this.#pdfRect(index, rects) } }));
          return;
        }
      }
    });
    wrap.addEventListener("dblclick", (e) => {
      const i = glyphAtEvent(e, 0.004);
      if (i < 0) return;
      // Select the word, instead of zooming.
      e.stopPropagation();
      const [a, b] = word(i);
      select(a, b, a);
      this.#selectionChanged();
    });
  }

  /**
   * The family to load a stand-in font into, and its URL, for a family a
   * PDF page needs: its own font, else (for a Chinese or Korean family)
   * the Japanese serif / sans-serif one, which harumi uses in its place,
   * else the `pdf-font` attribute or any font set.
   * @param {string} family
   * @returns {[string, string | undefined]}
   */
  #fontFor(family) {
    if (this.#pdfFonts[family]) return [family, this.#pdfFonts[family]];
    const generic = GENERIC_PDF_FONT[family] ?? family;
    return [generic, this.#pdfFonts[generic] || this.getAttribute("pdf-font") || Object.values(this.#pdfFonts).find(Boolean)];
  }

  /**
   * Fetches stand-in fonts for families a PDF page could not draw, then
   * renders the shown pages again.
   * @param {string[]} families
   */
  async #needFonts(families) {
    const book = this.#book;
    const loads = [];
    const unset = [];
    for (const needed of families) {
      const [family, url] = this.#fontFor(needed);
      if (!url) {
        unset.push(needed);
        continue;
      }
      const key = `${family}\n${url}`;
      if (this.#fontLoads.has(key)) continue;
      const load = this.#call("font", { family, url: new URL(url, document.baseURI).href }).then(
        () => true,
        (err) => {
          this.dispatchEvent(new CustomEvent("fumi-error", { detail: err }));
          return false;
        },
      );
      this.#fontLoads.set(key, load);
      loads.push(load);
    }
    const fresh = unset.filter((f) => !this.#reportedFonts.has(f));
    if (fresh.length) {
      for (const f of fresh) this.#reportedFonts.add(f);
      this.dispatchEvent(new CustomEvent("fumi-missing-fonts", { detail: { families: fresh } }));
    }
    if (!loads.length || !(await Promise.all(loads)).some(Boolean) || book !== this.#book) return;
    for (const entry of this.#pdfPages.values()) entry.bitmap.then((b) => b.bitmap.close()).catch(() => {});
    this.#pdfPages.clear();
    for (const wrap of /** @type {HTMLElement[]} */ ([...this.spreadBox.querySelectorAll(".pdf-page")])) {
      await this.#paintPdf(wrap).catch(() => {});
    }
    this.#prefetchPdf(this.#spread);
  }

  /** Re-renders the shown PDF pages after the reader grew (sharper text). */
  #refreshPdf() {
    const token = ++this.#pdfRefresh;
    requestAnimationFrame(async () => {
      if (token !== this.#pdfRefresh) return;
      const key = this.#pdfPixels().key;
      for (const wrap of /** @type {HTMLElement[]} */ ([...this.spreadBox.querySelectorAll(".pdf-page")])) {
        if (wrap.dataset.px !== key) await this.#paintPdf(wrap).catch(() => {});
      }
    });
  }

  /** @param {Element} el */
  #dropPage(el) {
    const url = /** @type {HTMLElement} */ (el).dataset?.url;
    if (url) URL.revokeObjectURL(url);
    el.remove();
  }

  /** Scales the shown pages, with one common factor, to fit the spread box. */
  #fitFixed() {
    const box = this.spreadBox;
    const pages = /** @type {HTMLElement[]} */ ([...box.querySelectorAll(":scope > :not(.pending)")]);
    if (!pages.length) return;
    const W = box.clientWidth;
    const H = box.clientHeight;
    for (const p of pages) {
      const d = p.dataset.device || "";
      if (d.includes("w")) p.dataset.w = String(Math.max(1, Math.floor(W / pages.length)));
      if (d.includes("h")) p.dataset.h = String(Math.max(1, H));
    }
    // A page alone in two-page view that asks for one side of the spread
    // (page-spread-left / -right) keeps that half, the other left empty
    // (W3C test lay-fxl-page-spread-right).
    const shown = this.#spreads[this.#spread] || [];
    const slot = this.#double && pages.length === 1 && shown.length === 1 ? this.#book?.slots?.[shown[0]] : 0;
    const sided = slot === 1 || slot === 2;
    const totalW = pages.reduce((sum, p) => sum + Number(p.dataset.w), 0) * (sided ? 2 : 1);
    const maxH = Math.max(...pages.map((p) => Number(p.dataset.h)));
    const scale = Math.min(W / totalW, H / maxH);
    for (const p of pages) {
      const w = Number(p.dataset.w);
      const h = Number(p.dataset.h);
      p.style.width = `${Math.floor(w * scale)}px`;
      p.style.height = `${Math.floor(h * scale)}px`;
      p.style.marginLeft = slot === 2 ? `${Math.floor(w * scale)}px` : "";
      p.style.marginRight = slot === 1 ? `${Math.floor(w * scale)}px` : "";
      if (p.tagName === "IMG") continue;
      if (p.classList.contains("pdf-page")) {
        // Sharper pages when the reader grew noticeably since rendering.
        const [rw] = (p.dataset.px || "0x0").split("x").map(Number);
        if (this.#pdfPixels().w > rw * 1.15) this.#refreshPdf();
        continue;
      }
      const frame = /** @type {HTMLIFrameElement} */ (p.firstElementChild);
      frame.style.width = `${w}px`;
      frame.style.height = `${h}px`;
      frame.style.transform = `scale(${scale})`;
    }
  }

  /** @param {number} index */
  #imageUrl(index) {
    if (this.#files) {
      let url = this.#fileUrls.get(index);
      if (!url) {
        url = URL.createObjectURL(this.#files[index]);
        this.#fileUrls.set(index, url);
      }
      return Promise.resolve(url);
    }
    return this.#resourceUrl("", this.#book.sections[index].path);
  }

  /** Warms up neighbouring spreads and releases distant ones. @param {number} index */
  #prefetch(index) {
    if (paged(this.#book.format)) return this.#prefetchPdf(index);
    if (!(this.#files || this.#book.format === "comic")) return;
    const keep = new Set();
    for (let i = Math.max(0, index - KEEP); i <= Math.min(this.#spreads.length - 1, index + KEEP); i++) {
      for (const p of this.#spreads[i]) keep.add(p);
    }
    for (const i of [index + 1, index + 2, index - 1]) {
      for (const p of this.#spreads[i] ?? []) {
        const gen = this.#urlGen;
        this.#imageUrl(p)
          .then((u) => {
            // Skip when the URLs have been revoked since (another book is opening).
            if (!u || this.#urlGen !== gen) return;
            const img = new Image();
            img.src = u;
            img.decode().catch(() => {});
          })
          .catch(() => {});
      }
    }
    const sections = this.#book.sections;
    for (const [i, url] of this.#fileUrls) {
      if (!keep.has(i)) {
        URL.revokeObjectURL(url);
        this.#fileUrls.delete(i);
      }
    }
    if (!this.#files) {
      for (let i = 0; i < sections.length; i++) {
        if (keep.has(i)) continue;
        const key = `\n${sections[i].path}`;
        const url = this.#urls.get(key);
        if (url) {
          url.then((u) => u && URL.revokeObjectURL(u));
          this.#urls.delete(key);
        }
      }
    }
  }

  /** Renders the next spread ahead and releases distant pages. @param {number} index */
  #prefetchPdf(index) {
    const keep = new Set();
    for (let i = Math.max(0, index - KEEP); i <= Math.min(this.#spreads.length - 1, index + KEEP); i++) {
      for (const p of this.#spreads[i]) keep.add(p);
    }
    for (const [i, entry] of this.#pdfPages) {
      if (keep.has(i)) continue;
      entry.bitmap.then((b) => b.bitmap.close()).catch(() => {});
      this.#pdfPages.delete(i);
    }
    // One at a time in the worker: the next spread first, then the previous.
    for (const i of [index + 1, index - 1]) for (const p of this.#spreads[i] ?? []) this.#pdfBitmap(p).catch(() => {});
  }

  /** Opens loose image files as a comic. @param {File[]} list */
  async #openFiles(list) {
    const name = (/** @type {File} */ f) => f.webkitRelativePath || f.name;
    const files = list.filter((f) => IMAGE_NAME.test(f.name) && !f.name.startsWith("."));
    if (!files.length) throw new Error("no images among the files");
    const sidecar = list.find((f) => f.name === "fumi-panels.json");
    this.#rpc ??= new Rpc(createWorker());
    const rpc = this.#rpc;
    const names = /** @type {string[]} */ (await rpc.call("sort", { names: files.map(name) }));
    const byName = new Map(files.map((f) => [name(f), f]));
    const sorted = names.map((n) => /** @type {File} */ (byName.get(n)));
    const heads = await Promise.all(sorted.map((f) => f.slice(0, 65536).arrayBuffer()));
    const sizes = /** @type {({ width: number, height: number } | null)[]} */ (await rpc.call("probe", { heads }, heads));
    this.#files = sorted;
    const id = await rpc.call("fingerprint", {
      text: sorted.map((f) => `${name(f)}\t${f.size}\t${f.lastModified}`).join("\n"),
    });
    const dirs = new Set(names.map((n) => (n.includes("/") ? n.slice(0, n.indexOf("/")) : "")));
    return {
      id,
      format: "images",
      title: dirs.size === 1 ? [...dirs][0] : "",
      author: "",
      language: "",
      direction: "ltr",
      fixedLayout: true,
      sections: names.map((path) => ({ path, linear: true })),
      toc: [],
      slots: sizes.map((s) => (s && s.width > s.height ? 3 : 0)),
      sizes: sizes.flatMap((s) => (s ? [s.width, s.height] : [0, 0])),
      panelData: sidecar && sidecar.size <= 8 * 1024 * 1024 ? await sidecar.text().catch(() => "") : "",
    };
  }

  #clearPaged() {
    for (const url of this.#thumbs.values()) url.then((u) => u && URL.revokeObjectURL(u));
    this.#thumbs.clear();
    this.#zoom = 1;
    this.#applyZoom();
    this.#paged = false;
    this.#mixed = false;
    this.removeAttribute("data-paged");
    this.#spreads = [];
    this.#spread = 0;
    this.#files = null;
    for (const url of this.#fileUrls.values()) URL.revokeObjectURL(url);
    this.#fileUrls.clear();
    for (const entry of this.#pdfPages.values()) entry.bitmap.then((b) => b.bitmap.close()).catch(() => {});
    this.#pdfPages.clear();
    this.#reportedFonts.clear();
    this.#neededFonts.clear();
    this.#glyphLoads.clear();
    this.#glyphs.clear();
    this.#pdfSel = null;
    this.#textDrag = null;
    for (const el of [...this.spreadBox.children]) this.#dropPage(el);
    this.#strip.teardown();
  }

  // ---- Comics and PDF as one vertical strip (flow="scrolled") ----

  #strip = this.#createStrip();

  /** Comics, image folders and PDF scroll as a strip; fixed-layout EPUB keeps pages. */
  #wantsStrip() {
    const f = this.#book?.format;
    return this.#paged && this.getAttribute("flow") === "scrolled" && (f === "comic" || f === "images" || paged(f));
  }

  #createStrip() {
    const reader = this;
    return new Strip({
      get box() {
        return reader.stripBox;
      },
      get book() {
        return reader.#book;
      },
      get wanted() {
        return reader.#wantsStrip();
      },
      get section() {
        return reader.#section;
      },
      keep: KEEP,
      clearSpread: () => {
        this.#zoom = 1;
        this.#applyZoom();
        for (const el of [...this.spreadBox.children]) this.#dropPage(el);
      },
      shown: (shown) => this.toggleAttribute("data-strip", shown),
      fontsFor: (index) => this.#fontsFor(index),
      render: (index, width, height) => this.#call("render", { index, width, height }),
      needFonts: (families) => this.#needFonts(families),
      addTextLayers: async (el) => {
        this.#wirePdfText(el);
        await this.#pdfLayers(el).catch(() => {});
        if (this.#search) await this.#pdfHits(el, this.#search.query);
      },
      imageUrl: (index) => this.#imageUrl(index),
      releaseUrls: (index, settled) => this.#releasePageUrls(index, settled),
      located: (index) => this.#stripLocated(index),
      failed: (err) => this.dispatchEvent(new CustomEvent("fumi-error", { detail: err })),
    });
  }

  /** @param {number} index @param {Promise<unknown>} settled when the page's image is done with its URL */
  #releasePageUrls(index, settled) {
    const url = this.#fileUrls.get(index);
    if (url) {
      this.#fileUrls.delete(index);
      settled.then(() => URL.revokeObjectURL(url));
    }
    const key = `\n${this.#book?.sections[index]?.path}`;
    const blob = this.#urls.get(key);
    if (blob) {
      this.#urls.delete(key);
      settled.then(() => blob).then((u) => u && URL.revokeObjectURL(u));
    }
  }

  /** @param {number} index */
  #stripLocated(index) {
    this.#section = index;
    this.#spread = index;
    this.status.textContent = `${index + 1} / ${this.#book.sections.length}`;
    this.dispatchEvent(new CustomEvent("fumi-relocate", { detail: this.location }));
    this.#scheduleSave();
  }

  /**
   * Whether two-page spreads pair pages one later than usual: the cover joins
   * the next page and every later pair moves by one, for scans whose
   * spreads come out split. Remembered per book.
   */
  get spreadShift() {
    return this.#shift;
  }

  set spreadShift(value) {
    if (Boolean(value) === this.#shift) return;
    this.#shift = Boolean(value);
    if (!this.#book) return;
    if (this.#paged && this.#double) this.#repaginate();
    this.#scheduleSave();
  }

  /** Whether two pages are shown side by side now, so `spreadShift` applies. */
  get canShiftSpreads() {
    return Boolean(this.#book) && this.#paged && this.#double;
  }

  // ---- Read aloud ----

  #readAloud = this.#createReadAloud();

  #createReadAloud() {
    const reader = this;
    return new ReadAloud({
      get book() {
        return reader.#book;
      },
      get paged() {
        return reader.#paged;
      },
      get iframe() {
        return reader.iframe;
      },
      get section() {
        return reader.#section;
      },
      get page() {
        return reader.#page;
      },
      captureAnchor: () => this.#captureAnchor(),
      pageOfRect: (rect) => this.#pageOfRect(rect),
      show: (page) => this.#show(page),
      nextSection: () => this.#step(this.#section, 1),
      render: (section) => this.#render(section, 0),
      overlay: (section) => this.#call("overlay", { index: section }),
      resourceUrl: (path) => this.#resourceUrl("", path),
      rateAttribute: () => this.getAttribute("speech-rate"),
      changed: (speaking) => this.dispatchEvent(new CustomEvent("fumi-speech", { detail: { speaking } })),
    });
  }

  /**
   * Whether read-aloud is available for the open book: reflowable text, with
   * the book's own narration (EPUB Media Overlays) or speech synthesis.
   */
  get canSpeak() {
    return this.#readAloud.canSpeak;
  }

  /** Whether the book has its own narration (EPUB Media Overlays). */
  get narrated() {
    return this.#readAloud.narrated;
  }

  /** Whether the book is being read aloud. */
  get speaking() {
    return this.#readAloud.speaking;
  }

  /**
   * Reads the book aloud from the top of the current page, sentence by
   * sentence, highlighting each sentence and turning pages (and sections)
   * as it goes. Sections with a Media Overlay play the book's own recorded
   * narration, highlighting each narrated fragment; others use speech
   * synthesis, where words with ruby are spoken by their reading, so names
   * and rare kanji are pronounced as the book intends. Stops at the end of
   * the book, on stopSpeaking(), or when the reader turns pages by hand.
   */
  speak() {
    return this.#readAloud.speak();
  }

  /** Stops reading aloud. */
  stopSpeaking() {
    this.#readAloud.stop();
  }

  // ---- Positions and bookmarks ----

  /**
   * Finds the first character on the current page, as a path of child
   * indices from <body> to a text node (or image) plus a character offset.
   * @returns {{ path: number[], offset: number, node: Node } | null}
   */
  #captureAnchor() {
    const doc = this.iframe.contentDocument;
    if (this.#paged || !doc?.body) return null;
    const { W, H } = this.#host;
    const axis = this.#axis;
    // Whether a box lies entirely before (or after) what is on screen.
    const before = (/** @type {DOMRect} */ r) =>
      axis === "y" ? r.bottom <= 0.5 : axis === "-x" ? r.left >= W - 0.5 : r.right <= 0.5;
    const after = (/** @type {DOMRect} */ r) =>
      axis === "y" ? r.top >= H - 0.5 : axis === "-x" ? r.right <= 0.5 : r.left >= W - 0.5;
    const range = doc.createRange();

    /** @param {Node} parent @param {number[]} path */
    const find = (parent, path) => {
      const kids = parent.childNodes;
      for (let i = 0; i < kids.length; i++) {
        const node = kids[i];
        if (node.nodeType === Node.TEXT_NODE) {
          const text = /** @type {Text} */ (node);
          if (!text.data.trim()) continue;
          range.selectNodeContents(text);
          const rects = [...range.getClientRects()];
          if (!rects.length || rects.every(before)) continue;
          // Binary search for the first character not on an earlier page.
          let lo = 0;
          let hi = text.length - 1;
          while (lo < hi) {
            const mid = (lo + hi) >> 1;
            range.setStart(text, mid);
            range.setEnd(text, mid + 1);
            const r = range.getClientRects()[0];
            if (r && before(r)) lo = mid + 1;
            else hi = mid;
          }
          return { path: [...path, i], offset: lo, node: text };
        }
        if (node.nodeType !== Node.ELEMENT_NODE) continue;
        const el = /** @type {Element} */ (node);
        if (el.localName === "rt" || el.localName === "rp") continue;
        const r = el.getBoundingClientRect();
        if (r.width === 0 && r.height === 0 && getComputedStyle(el).display !== "contents") continue;
        if (before(r)) continue;
        if (after(r) || /^(img|svg|image|video)$/.test(el.localName)) return { path: [...path, i], offset: 0, node: el };
        const hit = find(el, [...path, i]);
        if (hit) return hit;
      }
      return null;
    };
    return find(doc.body, []);
  }

  /**
   * The page of the current section that a saved position points at.
   * @param {{ fraction?: number, anchor?: number[], offset?: number, cfi?: string }} pos
   */
  #pageOfPosition(pos) {
    const doc = this.iframe.contentDocument;
    if (doc?.body && typeof pos.cfi === "string" && !Array.isArray(pos.anchor)) {
      const at = pos.cfi.includes("!") || pos.cfi.startsWith("/") ? cfiParse(pos.cfi.slice(pos.cfi.indexOf("!") + 1)) : null;
      const hit = at && at.steps.length ? cfiResolve(doc, at.steps, at.offset) : null;
      const path = hit && (doc.body.contains(hit.node) ? nodePath(doc.body, hit.node) : null);
      if (hit && path) pos = { ...pos, anchor: path, offset: hit.offset };
    }
    if (doc?.body && Array.isArray(pos.anchor)) {
      /** @type {Node | null} */
      let node = doc.body;
      for (const i of pos.anchor) node = node?.childNodes[i] ?? null;
      if (node) {
        let rect;
        if (node.nodeType === Node.TEXT_NODE) {
          const text = /** @type {Text} */ (node);
          const at = Math.min(pos.offset ?? 0, Math.max(0, text.length - 1));
          const range = doc.createRange();
          range.setStart(text, at);
          range.setEnd(text, Math.min(text.length, at + 1));
          rect = range.getClientRects()[0];
        } else if (node.nodeType === Node.ELEMENT_NODE) {
          rect = /** @type {Element} */ (node).getClientRects()[0];
        }
        if (rect) return this.#pageOfRect(rect);
      }
    }
    return Math.round((pos.fraction ?? 0) * this.#pages);
  }

  /** @param {DOMRect} r */
  #pageOfRect(r) {
    return this.#pageAt(this.#axis === "y" ? r.top + r.height / 2 : r.left + r.width / 2);
  }

  /** A short text from the top of the current page, for bookmark labels. */
  #excerpt() {
    if (this.#paged) {
      const shown = (this.#spreads[this.#spread] ?? []).map((p) => p + 1).sort((a, b) => a - b);
      return `p. ${shown.join("–")}`;
    }
    const a = this.#captureAnchor();
    if (!a) return "";
    let text = a.node.nodeType === Node.TEXT_NODE ? /** @type {Text} */ (a.node).data.slice(a.offset) : "";
    // Continue into following text until the label is long enough.
    const doc = /** @type {Document} */ (this.iframe.contentDocument);
    const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => (n.parentElement?.closest("rt, rp") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    walker.currentNode = a.node;
    for (let n = walker.nextNode(); n && text.length < 60; n = walker.nextNode()) text += /** @type {Text} */ (n).data;
    text = text.replace(/\s+/g, " ").trim();
    return text.length > 40 ? `${text.slice(0, 40)}…` : text;
  }

  #key() {
    return this.#book?.id ? `fumi:${this.#book.id}` : "";
  }

  async #loadSaved() {
    const store = this.storage;
    const key = this.#key();
    if (!store || !key) return null;
    try {
      const saved = await store.get(key);
      this.#bookmarks = Array.isArray(saved?.bookmarks) ? saved.bookmarks : [];
      this.#highlights = Array.isArray(saved?.highlights) ? saved.highlights : [];
      this.#shift = saved?.spreadShift === true;
      return saved;
    } catch {
      return null;
    }
  }

  #scheduleSave() {
    clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => this.#save(), 400);
  }

  #flushSave() {
    if (!this.#saveTimer) return;
    clearTimeout(this.#saveTimer);
    this.#save();
  }

  async #save() {
    this.#saveTimer = 0;
    const store = this.storage;
    const key = this.#key();
    if (!store || !key) return;
    try {
      await store.set(key, {
        v: 1,
        title: this.#book.title,
        position: this.position,
        bookmarks: this.#bookmarks,
        highlights: this.#highlights,
        spreadShift: this.#shift,
        updated: new Date().toISOString(),
      });
    } catch {
      // A failing custom store must not break reading.
    }
  }

  async #bookmarksChanged() {
    this.dispatchEvent(new CustomEvent("fumi-bookmarks", { detail: this.bookmarks }));
    clearTimeout(this.#saveTimer);
    await this.#save();
  }

  /** Bumped whenever resource URLs are revoked. */
  #urlGen = 0;

  #clearUrls() {
    this.#urlGen++;
    clearTimeout(this.#aheadTimer);
    this.#ahead = null;
    this.#dropBack();
    this.#dropKept();
    this.#prefill = "";
    for (const p of this.#urls.values()) p.then((u) => u && URL.revokeObjectURL(u), () => {});
    this.#urls.clear();
  }
}


/**
 * Waits, briefly, for a section's fonts and images before laying it out.
 * @param {Document} doc
 */
async function contentReady(doc) {
  await Promise.race([doc.fonts?.ready, new Promise((r) => setTimeout(r, 1500))]);
  await imagesReady(doc);
}

/**
 * Waits for a document's images to load, up to a few seconds: an image from
 * a slow or unreachable server must not hold the page back.
 * @param {Document} doc
 */
function imagesReady(doc) {
  const pending = [...doc.images].filter((img) => !img.complete).map((img) => img.decode().catch(() => {}));
  if (!pending.length) return Promise.resolve();
  return Promise.race([Promise.all(pending), new Promise((r) => setTimeout(r, 3000))]);
}

/**
 * The layout size of a fixed-layout page: from `<meta name="viewport">`,
 * an SVG root, or the first image. `device-width` / `device-height` take
 * the display area's size (W3C test lay-fxl-xhtml-icb_device_sizes); the
 * first declaration of each wins and units are ignored.
 * @param {Document} doc
 * @param {number} [deviceWidth]
 * @param {number} [deviceHeight]
 * @returns {[number, number]}
 */
function viewportOf(doc, deviceWidth = 0, deviceHeight = 0) {
  const meta = doc.querySelector('meta[name="viewport"]')?.getAttribute("content") || "";
  const dim = (/** @type {string} */ name, /** @type {number} */ device) => {
    const v = new RegExp(`(?:^|[\\s,;])${name}\\s*=\\s*([\\w.-]+)`, "i").exec(meta)?.[1] || "";
    return v.toLowerCase() === `device-${name}` ? device : parseFloat(v);
  };
  const w = dim("width", deviceWidth);
  const h = dim("height", deviceHeight);
  if (w > 0 && h > 0) return [w, h];
  const svg = doc.querySelector("svg");
  const box = svg?.getAttribute("viewBox")?.trim().split(/[\s,]+/).map(Number);
  if (box && box[2] > 0 && box[3] > 0) return [box[2], box[3]];
  const img = doc.images[0];
  if (img && img.naturalWidth > 0) return [img.naturalWidth, img.naturalHeight];
  return [1000, 1414];
}

if (!customElements.get("fumi-reader")) customElements.define("fumi-reader", FumiReader);
