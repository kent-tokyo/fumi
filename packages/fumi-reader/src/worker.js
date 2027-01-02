// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, Text, detect, aozoraTextEntry, detectPanels, fingerprint, imageSize, pairSpreads, parsePanelData, sortNatural, standardizeCss } from "./wasm/fumi_wasm.js";
import { PARTIAL_MIN, PROBE, fetchRange, fetchRanges, fetchRetry, contentRange, hasZipEnd, holdOnly, missingIn, setRemoteSize } from "./range.js";

/** A module or WASM file that did not load: the next book gets a new worker. */
class LoadError extends Error {
  /** @param {string} file @param {unknown} cause */
  constructor(file, cause) {
    super(`cannot load ${file}: ${cause instanceof Error ? cause.message : cause}`);
  }
}

/** @type {Promise<unknown>} */
const ready = init({ module_or_path: new URL("./wasm/fumi_wasm_bg.wasm", import.meta.url) }).catch((err) => {
  throw new LoadError("fumi_wasm", err);
});
// Met by whoever awaits it; opening a URL fetches before it does.
ready.catch(() => {});

/**
 * Lets the Rust code decode text with the browser's tables (undefined for an
 * unknown label). @param {string} label @param {Uint8Array} bytes
 */
/** @type {any} */ (globalThis).fumiTryDecode = (/** @type {string} */ label, /** @type {Uint8Array} */ bytes) => {
  try {
    return new TextDecoder(label).decode(bytes);
  } catch {
    return undefined;
  }
};

/** @param {Uint8Array} bytes @param {string} [declared] the encoding the text says it is in */
const decodeText = (bytes, declared) => Text.decode(bytes, declared).intoString();

/** @type {Book | null} */
let book = null;

/**
 * PDF lives in its own WASM module, fetched the first time a PDF is opened.
 * @type {Promise<typeof import("./wasm/fumi_pdf_wasm.js")> | null}
 */
let pdfModule = null;
/** @type {any} */
let pdf = null;
/** Stand-in fonts for PDFs, by family; kept for later PDFs. @type {Map<string, Uint8Array>} */
const pdfFonts = new Map();

/**
 * A WASM module's glue, initialised with its WebAssembly, which is fetched
 * while the glue loads rather than after it.
 * @template {{ default(options: { module_or_path: Promise<Response> }): Promise<unknown> }} M
 * @param {Promise<M>} glue @param {URL} wasm
 */
async function loadModule(glue, wasm) {
  const response = fetch(wasm);
  // Met by init() below; it may fail first while the glue still loads.
  response.catch(() => {});
  try {
    const m = await glue;
    await m.default({ module_or_path: response });
    return m;
  } catch (err) {
    throw new LoadError(wasm.pathname.slice(wasm.pathname.lastIndexOf("/") + 1), err);
  }
}

function loadPdf() {
  pdfModule ??= loadModule(import("./wasm/fumi_pdf_wasm.js"), new URL("./wasm/fumi_pdf_wasm_bg.wasm", import.meta.url));
  return pdfModule;
}

/**
 * DjVu, loaded only when a DjVu file is opened. Its `DjvuBook` answers the
 * same calls as the PDF module's `PdfBook`, and is kept in `pdf`.
 * @type {Promise<typeof import("./wasm/fumi_djvu_wasm.js")> | null}
 */
let djvuModule = null;

function loadDjvu() {
  djvuModule ??= loadModule(import("./wasm/fumi_djvu_wasm.js"), new URL("./wasm/fumi_djvu_wasm_bg.wasm", import.meta.url));
  return djvuModule;
}

/**
 * CBR / CB7 decoders live in their own WASM module too: it repacks the pages
 * as a ZIP that the core opens like a CBZ.
 * @type {Promise<typeof import("./wasm/fumi_archive_wasm.js")> | null}
 */
let archiveModule = null;

function loadArchive() {
  archiveModule ??= loadModule(import("./wasm/fumi_archive_wasm.js"), new URL("./wasm/fumi_archive_wasm_bg.wasm", import.meta.url));
  return archiveModule;
}

/**
 * Converters from other e-book formats (FB2, MOBI, AZW3, DOC, DOCX, ODT, RTF, HWP, HWPX) to EPUB, in their own WASM
 * module as well.
 * @type {Promise<typeof import("./wasm/fumi_convert_wasm.js")> | null}
 */
let convertModule = null;

/**
 * Plain text, Markdown and HTML converters (to EPUB), in their own WASM module.
 * @type {Promise<typeof import("./wasm/fumi_text_wasm.js")> | null}
 */
let textModule = null;

function loadText() {
  textModule ??= loadModule(import("./wasm/fumi_text_wasm.js"), new URL("./wasm/fumi_text_wasm_bg.wasm", import.meta.url));
  return textModule;
}

/**
 * Older formats (CHM, UMD, PalmDOC, zTXT, TCR), in their own WASM module.
 * @type {Promise<typeof import("./wasm/fumi_legacy_wasm.js")> | null}
 */
let legacyModule = null;

function loadLegacy() {
  legacyModule ??= loadModule(import("./wasm/fumi_legacy_wasm.js"), new URL("./wasm/fumi_legacy_wasm_bg.wasm", import.meta.url));
  return legacyModule;
}

/**
 * The characters that Aozora Bunko texts give as notes, in their own WASM
 * module: the table of them is large.
 * @type {Promise<typeof import("./wasm/fumi_gaiji_wasm.js")> | null}
 */
let gaijiModule = null;

function loadGaiji() {
  gaijiModule ??= loadModule(import("./wasm/fumi_gaiji_wasm.js"), new URL("./wasm/fumi_gaiji_wasm_bg.wasm", import.meta.url));
  return gaijiModule;
}

/** Lets the converters decode text in legacy code pages (GBK, Big5, Shift_JIS…). */
function setDecoder() {
  /** @type {any} */ (globalThis).fumiDecode ??= (/** @type {string} */ label, /** @type {Uint8Array} */ bytes) => {
    try {
      return new TextDecoder(label).decode(bytes);
    } catch {
      return new TextDecoder("windows-1252").decode(bytes);
    }
  };
}

function loadConvert() {
  convertModule ??= loadModule(import("./wasm/fumi_convert_wasm.js"), new URL("./wasm/fumi_convert_wasm_bg.wasm", import.meta.url));
  return convertModule;
}

/** Frees the open book, of either module. */
function closeBook() {
  book?.free();
  book = null;
  pdf?.free();
  pdf = null;
  remote = null;
}

/**
 * Calls `open` with the chunks of `url` fetched so far, fetching what it
 * finds missing and calling it again, at most `rounds` times more.
 * @template T
 * @param {string} url @param {Map<number, Uint8Array>} chunks by offset
 * @param {number} rounds
 * @param {(ranges: Float64Array, bytes: Uint8Array) => T} open
 * @returns {Promise<T>}
 */
async function openWhenLoaded(url, chunks, rounds, open) {
  for (let round = 0; ; round++) {
    const sorted = [...chunks].sort((a, b) => a[0] - b[0]);
    const ranges = sorted.flatMap(([at, c]) => [at, at + c.length]);
    const joined = new Uint8Array(sorted.reduce((n, [, c]) => n + c.length, 0));
    let at = 0;
    for (const [, c] of sorted) {
      joined.set(c, at);
      at += c.length;
    }
    try {
      return open(new Float64Array(ranges), joined);
    } catch (err) {
      const missing = missingIn(err);
      if (!missing.length || round >= rounds) throw err;
      await fetchRanges(url, missing, (a, bytes) => chunks.set(a, bytes));
    }
  }
}

/**
 * Opens a PDF from a URL in parts: the start and the end (the trailer and
 * cross-references), then what opening asks for (the page tree and the
 * first page's boxes). Pages are fetched as they are shown; the other
 * pages' sizes come later from `pdfSizes`.
 * @param {string} url @param {number} size @param {Uint8Array} first
 * @param {Ahead | null} [ahead] the end, fetched already
 */
async function openPdfInParts(url, size, first, ahead = null) {
  const m = await loadPdf();
  /** @type {Map<number, Uint8Array>} */
  const chunks = new Map([[0, first]]);
  const tailAt = Math.max(first.length, size - PROBE);
  const tail = ahead?.at === tailAt ? ahead.bytes : await fetchRange(url, tailAt, size);
  chunks.set(tailAt, tail);
  holdOnly([[0, first.length], [tailAt, size]]);
  closeBook();
  pdf = await openWhenLoaded(url, chunks, 16, (ranges, bytes) => m.PdfBook.openSparse(size, ranges, bytes));
  remote = url;
  for (const [family, bytes] of pdfFonts) pdf.setFont(family, bytes);
  const p = pdf;
  // The outline is read now, for the contents.
  await complete(() => p.outlineJson());
  const end = new Uint8Array(size - Math.max(0, size - 2048));
  end.set(tail.subarray(tail.length - end.length));
  return { id: m.pdfId(size, first.subarray(0, 1024), end), ...pdfMetadata(p), partial: true };
}

/**
 * The end of a file, fetched by the page while the worker started.
 * @typedef {{ at: number, bytes: Uint8Array }} Ahead
 */

/** Landscape pages stand alone in two-page view. @param {ArrayLike<number>} sizes */
function pdfSlots(sizes) {
  return Array.from({ length: sizes.length / 2 }, (_, i) => (sizes[2 * i] > sizes[2 * i + 1] ? 3 : 0));
}

/** @param {any} p */
function pdfMetadata(p) {
  const n = p.pageCount;
  const sizes = [...p.pageSizes()];
  /** @param {any[]} items @returns {any[]} */
  const toc = (items) => items.map((t) => ({ label: t.label, href: `page-${t.page + 1}`, children: toc(t.children) }));
  return {
    format: "pdf",
    title: p.title,
    author: p.author,
    colophon: "",
    language: "",
    direction: "ltr",
    fixedLayout: true,
    sections: Array.from({ length: n }, (_, i) => ({ path: `page-${i + 1}`, linear: true })),
    toc: toc(JSON.parse(p.outlineJson())),
    slots: pdfSlots(sizes),
    // Page sizes in points.
    sizes,
    weights: Array.from({ length: n }, () => 1),
  };
}

/**
 * Opens Aozora Bunko text, first turning 外字 and accent notes into their
 * characters; the table for those is loaded only for a text that has them.
 * @param {Text} text @param {Uint8Array} [zip] the archive holding its images
 */
async function openAozora(text, zip) {
  if (!text.hasNotes) return text.open(zip);
  const m = await loadGaiji();
  return Book.openAozora(m.replaceNotes(text.intoString()), zip);
}

const MARKDOWN_NAME = /\.(md|markdown|mkd|mdown|mdwn)$/i;

/** @param {Book} b */
function metadata(b) {
  const sections = [];
  for (let i = 0; i < b.sectionCount; i++) {
    const cfi = b.sectionCfi(i);
    sections.push({ path: b.sectionPath(i), linear: b.sectionLinear(i), ...(b.sectionFixed(i) && { fixed: true }), ...(cfi && { cfi }), ...(b.sectionNarrated(i) && { narrated: true }) });
  }
  return {
    format: b.format,
    title: b.title,
    author: b.author,
    // Aozora Bunko: 底本 and credits, as plain text lines ("" otherwise).
    colophon: b.colophon,
    language: b.language,
    direction: b.direction,
    fixedLayout: b.fixedLayout,
    // EPUB rendition:spread: "auto", "none", "landscape" or "both".
    spread: b.renditionSpread,
    sections,
    toc: JSON.parse(b.tocJson()),
    // Spread placement per section: 0 auto, 1 left, 2 right, 3 alone.
    slots: [...b.slots()],
    // Comic page sizes as [w0, h0, w1, h1, ...].
    sizes: [...b.pageSizes()],
    // Relative section lengths, for whole-book progress.
    weights: [...b.sectionWeights()],
    // A comic's fumi-panels.json, unparsed ("" without one); the reader
    // takes it off the book.
    panelData: b.panelData,
  };
}

// ---- Loading EPUB and CBZ in parts, with HTTP range requests ----

/** The URL of the book being read in parts, if any. @type {string | null} */
let remote = null;

/**
 * Runs a read of the open book, loading what it found missing and running
 * it again, until it has everything (books read in parts).
 * @template T @param {() => T} read @returns {Promise<T>}
 */
async function complete(read) {
  for (let round = 0; ; round++) {
    let value;
    let error = null;
    try {
      value = read();
    } catch (err) {
      error = err;
    }
    const open = book ?? pdf;
    const missing = remote && open ? [...open.takeMissing()] : [];
    if (!missing.length || round >= 16) {
      if (error) throw error;
      return /** @type {T} */ (value);
    }
    const b = /** @type {any} */ (open);
    await fetchRanges(/** @type {string} */ (remote), missing, (at, bytes) => (book ?? pdf) === b && b.fill(at, bytes));
    // Another book was opened meanwhile.
    if ((book ?? pdf) !== b) throw new Error("the book was closed");
  }
}

/**
 * Opens `data`, of format `kind`, as `book`. Formats other than EPUB, Aozora
 * Bunko text and comics are converted to one of these; resolves to the name
 * of the original format then.
 * @param {string} kind @param {Uint8Array} data @param {string} name
 * @returns {Promise<string | undefined>}
 */
async function openBook(kind, data, name) {
  switch (kind) {
    case "epub":
      book = Book.openEpub(data);
      return;
    case "comic":
    case "cbz":
      book = Book.openComic(data);
      return;
    case "cbr":
    case "cb7":
    case "cbt":
    case "lzh": {
      const m = await loadArchive();
      book = Book.openComic(m.toZip(data));
      return;
    }
    case "aozora":
      book = await openAozora(Text.decode(data));
      return;
    case "aozora-zip": {
      const text = Text.decode(aozoraTextEntry(data));
      if (text.japanese) {
        book = await openAozora(text, data);
        return;
      }
      // A zipped plain text, such as Project Gutenberg's.
      await openPlainText(text, name);
      return "text";
    }
    case "text": {
      if (MARKDOWN_NAME.test(name.split(/[?#]/)[0])) return openBook("markdown", data, name);
      const text = Text.decode(data);
      if (text.japanese) {
        book = await openAozora(text);
        return;
      }
      await openPlainText(text, name);
      return "text";
    }
    case "markdown": {
      const m = await loadText();
      book = Book.openEpub(m.markdownToEpub(decodeText(data), name));
      return "markdown";
    }
    case "html": {
      const m = await loadText();
      book = Book.openEpub(m.htmlToEpub(decodeText(data, m.htmlCharset(data)), name));
      return "html";
    }
    case "mhtml": {
      const m = await loadText();
      await openBook("html-zip", m.mhtmlToZip(data), name);
      return "mhtml";
    }
    case "html-zip": {
      const m = await loadText();
      const path = m.htmlZipPath(data);
      const doc = m.zipEntry(data, path);
      book = Book.openEpub(m.htmlZipToEpub(data, path, decodeText(doc, m.htmlCharset(doc))));
      return "html";
    }
    case "fb2":
    case "fb2-zip": {
      const m = await loadConvert();
      const doc = m.fb2Document(data);
      let text;
      try {
        text = new TextDecoder(m.fb2Encoding(doc) || "utf-8").decode(doc);
      } catch {
        text = new TextDecoder("utf-8").decode(doc);
      }
      book = Book.openEpub(m.fb2ToEpub(text));
      return "fb2";
    }
    case "fodt":
    case "docx":
    case "odt": {
      const m = await loadConvert();
      book = Book.openEpub(kind === "docx" ? m.docxToEpub(data) : m.odtToEpub(data));
      return kind === "docx" ? kind : "odt";
    }
    case "rtf": {
      const m = await loadConvert();
      setDecoder();
      book = Book.openEpub(m.rtfToEpub(data));
      return kind;
    }
    case "doc":
    case "hwp": {
      const m = await loadConvert();
      setDecoder();
      book = Book.openEpub(kind === "doc" ? m.docToEpub(data) : m.hwpToEpub(data));
      return kind;
    }
    case "hwpx": {
      const m = await loadConvert();
      book = Book.openEpub(m.hwpxToEpub(data));
      return kind;
    }
    case "mobi":
    case "azw3":
    case "azw": {
      const m = await loadConvert();
      book = Book.openEpub(m.mobiToEpub(data));
      return "mobi";
    }
    case "chm":
    case "umd": {
      // Compiled HTML help and UMD books.
      const m = await loadLegacy();
      setDecoder();
      book = Book.openEpub(kind === "chm" ? m.chmToEpub(data) : m.umdToEpub(data));
      return kind;
    }
    case "palmdoc":
    case "tcr": {
      // Plain text in a Palm database or TCR file: read like a text file.
      const legacy = await loadLegacy();
      const text = Text.decode(legacy.legacyText(data));
      if (text.japanese) {
        book = await openAozora(text);
        return kind;
      }
      const title = kind === "palmdoc" ? decodeText(legacy.pdbName(data)).trim() : "";
      await openPlainText(text, title ? `${title}.pdb` : name);
      return kind;
    }
    default:
      throw new Error(kind === "zip"
        ? "not a readable book: a damaged ZIP, or one that holds no book"
        : kind === "compound"
          ? "not a readable book: not a Word or Hangul document"
          : `unsupported format: ${kind}`);
  }
}

/**
 * The formats recognised here rather than by the core module, which is kept
 * small: compound files (DOC, HWP) and HWPX, whose ZIP also has the
 * `META-INF/container.xml` of an EPUB.
 * @param {Uint8Array} data @returns {Promise<string>} "" when it is neither
 */
async function sniff(data) {
  if (isDjvu(data)) return "djvu";
  const ascii = (/** @type {number} */ from, /** @type {number} */ to) => new TextDecoder("latin1").decode(data.subarray(from, to));
  if (ascii(257, 262) === "ustar") return "cbt";
  if (/^-l[hz].-$/.test(ascii(2, 7))) return "lzh";
  const head = ascii(0, 4096);
  if (/^mime-version:/im.test(head) && /^content-type:\s*multipart\/related/im.test(head)) return "mhtml";
  if (head.includes("<office:document ") && head.includes("application/vnd.oasis.opendocument.text")) return "fodt";
  if (isHwpx(data)) return "hwpx";
  if (!COMPOUND.every((b, i) => data[i] === b)) return "";
  const m = await loadConvert();
  return m.compoundKind(data) || "compound";
}

const COMPOUND = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

/** @param {Uint8Array} data */
const isDjvu = (data) => new TextDecoder("latin1").decode(data.subarray(0, 8)) === "AT&TFORM";

/** A ZIP whose first entry, stored, is the HWPX `mimetype`. @param {Uint8Array} data */
function isHwpx(data) {
  if (data[0] !== 0x50 || data[1] !== 0x4b || data[2] !== 3 || data[3] !== 4) return false;
  const head = new TextDecoder("latin1").decode(data.subarray(30, 90));
  return head.startsWith("mimetype") && head.includes("application/hwp+zip");
}

/** @param {Text} text @param {string} name */
async function openPlainText(text, name) {
  const m = await loadText();
  book = Book.openEpub(m.textToEpub(text.intoString(), name));
}

/** The file name of a URL, percent-decoded where that is possible. @param {string} url */
function fileName(url) {
  const last = new URL(url).pathname.split("/").pop() || "";
  try {
    return decodeURIComponent(last);
  } catch {
    return last;
  }
}

const FORMATS = ["image/jpeg", "image/png", "image/gif", "image/webp", "image/avif", "image/bmp"];

const handlers = {
  /**
   * The sizes of every page of a PDF read in parts (opening reads only the
   * first page's), read in batches so pages being shown are not held up;
   * null when they were all known already.
   */
  async pdfSizes() {
    const p = pdf;
    if (!p || !remote) return null;
    if (p.loadSizes(0) === 0) return null;
    while ((await complete(() => p.loadSizes(48))) > 0) if (pdf !== p) return null;
    const sizes = [...p.pageSizes()];
    return { sizes, slots: pdfSlots(sizes) };
  },

  /** Pairs pages into spreads. @param {{ slots: number[], rtl: boolean, cover: boolean }} msg */
  spreads({ slots, rtl, cover }) {
    const flat = pairSpreads(new Uint8Array(slots), rtl, cover);
    const out = [];
    for (let i = 0; i < flat.length; i += 2) out.push(flat[i + 1] >= 0 ? [flat[i], flat[i + 1]] : [flat[i]]);
    return out;
  },

  /** The standard form of prefixed EPUB declarations. @param {{ css: string[] }} msg */
  css({ css }) {
    return standardizeCss(css);
  },

  /**
   * Author-defined panels by page index, or null for unusable data.
   * @param {{ json: string, paths: string[] }} msg
   */
  panelData({ json, paths }) {
    const flat = parsePanelData(json, paths);
    if (!flat) return null;
    /** @type {Map<number, { x: number, y: number, w: number, h: number }[]>} */
    const out = new Map();
    for (let i = 0; i < flat.length; ) {
      const [index, count] = flat.subarray(i, (i += 2));
      const panels = [];
      for (const end = i + 4 * count; i < end; i += 4) panels.push({ x: flat[i], y: flat[i + 1], w: flat[i + 2], h: flat[i + 3] });
      out.set(index, panels);
    }
    return out;
  },

  /** @param {{ names: string[] }} msg */
  sort({ names }) {
    return sortNatural(names);
  },

  /** Image sizes from leading bytes. @param {{ heads: ArrayBuffer[] }} msg */
  probe({ heads }) {
    return heads.map((h) => {
      const r = imageSize(new Uint8Array(h));
      return r ? { type: FORMATS[r[0]], width: r[1], height: r[2] } : null;
    });
  },

  /**
   * Opens a book from a URL. A large EPUB or CBZ, from a server that answers
   * range requests, is read in parts: the directory and package first, then
   * each section and image as it is shown. Anything else is downloaded.
   * `head` (the answer to the first request) and `tail` may have been
   * fetched already.
   * @param {{ url: string, format?: string, partial?: boolean | "auto", head?: { status: number, contentRange: string | null, bytes: ArrayBuffer }, tail?: { at: number, bytes: ArrayBuffer } }} msg
   */
  async openUrl({ url, format, partial = "auto", head: early, tail: earlyTail }) {
    const name = fileName(url);
    const whole = async () => {
      const res = await fetchRetry(url);
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      return handlers.open({ bytes: await res.arrayBuffer(), format, name });
    };
    const zipKind = !format || format === "epub" || format === "comic" || format === "cbz";
    if (partial === false || !(zipKind || format === "pdf")) return whole();
    let head = early;
    if (!head) {
      const res = await fetchRetry(url, { headers: { Range: `bytes=0-${PROBE - 1}` } });
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      const header = res.headers.get("Content-Range");
      const range = contentRange(header);
      // Not the start of the file after all: read it whole.
      if (res.status === 206 && (!range || range[0] !== 0)) {
        await res.body?.cancel().catch(() => {});
        return whole();
      }
      head = { status: res.status, contentRange: header, bytes: await res.arrayBuffer() };
    }
    if (head.status !== 206) return handlers.open({ bytes: head.bytes, format, name });
    const cr = contentRange(head.contentRange);
    if (!cr || cr[0] !== 0) return whole();
    const size = cr[2];
    let first = new Uint8Array(head.bytes);
    // Only the bytes Content-Range vouches for (a short body is fine: the rest is fetched later).
    if (first.length > cr[1] + 1) first = first.subarray(0, cr[1] + 1);
    setRemoteSize(size);
    const isZip = first[0] === 0x50 && first[1] === 0x4b && first[2] === 3 && first[3] === 4;
    // Converted, not read in parts, though it looks like an EPUB.
    if (!format && isHwpx(first)) return whole();
    const isPdf = (!format || format === "pdf") && new TextDecoder("latin1").decode(first.subarray(0, 1024)).includes("%PDF-");
    // The PDF module, fetched along with the rest of the file.
    if (isPdf) loadPdf().catch(() => {});
    if (!(size > 0)) return whole();
    if (first.length >= size) return handlers.open({ bytes: first.buffer, format, name });
    const ahead = earlyTail ? { at: earlyTail.at, bytes: new Uint8Array(earlyTail.bytes) } : null;
    if (isPdf && !(partial === "auto" && size < PARTIAL_MIN)) return openPdfInParts(url, size, first, ahead);
    const tail = Math.max(first.length, size - PROBE);
    const inParts = !(partial === "auto" && size < PARTIAL_MIN);
    // A ZIP after other bytes is found by its end record instead.
    const fetched = ahead?.at === tail ? ahead.bytes : null;
    const end = inParts && !isZip && !isPdf && zipKind ? (fetched ?? (await fetchRange(url, tail, size))) : null;
    if (!inParts || !(isZip || (end && hasZipEnd(end)))) {
      // Not worth reading in parts: fetch the rest.
      const all = new Uint8Array(size);
      all.set(first);
      if (end) {
        if (tail > first.length) all.set(await fetchRange(url, first.length, tail), first.length);
        all.set(end, tail);
      } else {
        all.set(await fetchRange(url, first.length, size), first.length);
      }
      return handlers.open({ bytes: all.buffer, format, name });
    }
    // The start, the end (the central directory), then whatever opening asks for.
    /** @type {Map<number, Uint8Array>} */
    const chunks = new Map([[0, first]]);
    chunks.set(tail, end ?? fetched ?? (await fetchRange(url, tail, size)));
    holdOnly([[0, first.length], [tail, size]]);
    await ready;
    closeBook();
    try {
      book = await openWhenLoaded(url, chunks, 8, (ranges, bytes) => Book.openSparse(size, ranges, bytes));
    } catch (err) {
      // Not an EPUB or a comic, or not readable in parts.
      if (!missingIn(err).length && /cannot load/.test(String(err))) return whole();
      throw err;
    }
    remote = url;
    return { id: book.id, ...metadata(book), partial: true };
  },

  /** @param {{ bytes: ArrayBuffer, format?: string, name?: string }} msg name: file name or URL, for the title and the extension */
  async open({ bytes, format, name = "" }) {
    await ready;
    const data = new Uint8Array(bytes);
    let kind = format || (await sniff(data)) || detect(data);
    closeBook();
    // A Kindle Print Replica book is a PDF in a MOBI wrapper.
    let replica = null;
    if (kind === "mobi" || kind === "azw4") {
      const pdfBytes = (await loadConvert()).printReplica(data);
      if (pdfBytes.length) {
        replica = pdfBytes;
        kind = "pdf";
      } else {
        kind = "mobi";
      }
    }
    if (kind === "pdf") {
      const m = await loadPdf();
      const source = replica ?? data;
      // From the start and end only, as for a PDF read in parts.
      const id = m.pdfId(source.length, source.subarray(0, 1024), source.subarray(Math.max(0, source.length - 2048)));
      pdf = m.PdfBook.open(source);
      for (const [family, bytes] of pdfFonts) pdf.setFont(family, bytes);
      return { id, ...pdfMetadata(pdf) };
    }
    if (kind === "djvu") {
      const m = await loadDjvu();
      const id = fingerprint(data);
      pdf = /** @type {any} */ (m.DjvuBook.open(data));
      return { id, ...pdfMetadata(pdf), format: "djvu" };
    }
    // A fingerprint of the original file keys saved positions and bookmarks,
    // also for books converted to EPUB. An EPUB or comic that is a plain ZIP
    // has it as the open book's id, without copying the file in once more.
    const zipped = (kind === "epub" || kind === "comic" || kind === "cbz") && data[0] === 0x50 && data[1] === 0x4b && data[2] === 3 && data[3] === 4;
    const hashed = zipped ? "" : fingerprint(data);
    const shownAs = await openBook(kind, data, name);
    const id = hashed || need().id;
    return { id, ...metadata(need()), ...(shownAs && { format: shownAs }) };
  },

  /**
   * Comic panels of a page image, in reading order, as page fractions.
   * @param {{ rgba: ArrayBuffer, width: number, height: number, rtl: boolean }} msg
   */
  panels({ rgba, width, height, rtl }) {
    const flat = detectPanels(new Uint8Array(rgba), width, height, rtl);
    const out = [];
    for (let i = 0; i + 3 < flat.length; i += 4) out.push({ x: flat[i], y: flat[i + 1], w: flat[i + 2], h: flat[i + 3] });
    return out;
  },

  /** @param {{ query: string, limit?: number }} msg */
  search({ query, limit = 200 }) {
    if (pdf) {
      const p = pdf;
      return complete(() => JSON.parse(p.search(query, limit)));
    }
    const b = need();
    return complete(() => JSON.parse(b.search(query, limit)));
  },

  /**
   * Renders a PDF page to fit width × height pixels.
   * @param {{ index: number, width: number, height: number }} msg
   */
  async render({ index, width, height }) {
    if (!pdf) throw new Error("no PDF is open");
    const p = pdf;
    const r = await complete(() => p.render(index, width, height));
    const w = r.width;
    const h = r.height;
    const missing = r.missing ? r.missing.split(",") : [];
    const pixels = r.take();
    r.free();
    const bitmap = await createImageBitmap(new ImageData(new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength), w, h));
    return { width: w, height: h, bitmap, missing };
  },

  /**
   * A small PNG of a PDF page.
   * @param {{ index: number, width: number, height: number }} msg
   */
  async thumbnail({ index, width, height }) {
    if (!pdf) throw new Error("no PDF is open");
    const p = pdf;
    const r = await complete(() => p.render(index, width, height));
    const w = r.width;
    const h = r.height;
    const pixels = r.take();
    r.free();
    const canvas = new OffscreenCanvas(w, h);
    /** @type {OffscreenCanvasRenderingContext2D} */ (canvas.getContext("2d")).putImageData(new ImageData(new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength), w, h), 0, 0);
    return { blob: await canvas.convertToBlob({ type: "image/png" }) };
  },

  /**
   * Downloads a stand-in font for text in fonts a PDF does not embed.
   * @param {{ family: string, url: string }} msg
   */
  async font({ family, url }) {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`font ${url}: ${res.status} ${res.statusText}`);
    const bytes = new Uint8Array(await res.arrayBuffer());
    pdfFonts.set(family, bytes);
    pdf?.setFont(family, bytes);
    return true;
  },

  /** Match rectangles on a PDF page, as page fractions. @param {{ index: number, query: string }} msg */
  async rects({ index, query }) {
    if (!pdf) return [];
    const p = pdf;
    const flat = await complete(() => p.matchRects(index, query));
    const out = [];
    for (let i = 0; i < flat.length; i += 4) out.push([flat[i], flat[i + 1], flat[i + 2], flat[i + 3]]);
    return out;
  },

  /**
   * The text layer of a PDF page: each glyph's text, the separator before
   * it ("_" none, " " word space, "n" line break), whether it is vertical,
   * and its box as page fractions (flattened [left, top, width, height]).
   * @param {{ index: number }} msg
   */
  async glyphs({ index }) {
    if (!pdf) return { text: [], sep: "", vertical: [], rects: new Float32Array(0) };
    const p = pdf;
    const json = await complete(() => p.glyphsJson(index));
    const { text, sep, vertical } = JSON.parse(json);
    return { text, sep, vertical, rects: p.glyphRects(index) };
  },

  /** Links of a PDF page: `[{ rect, uri } | { rect, page }]`. @param {{ index: number }} msg */
  async links({ index }) {
    if (!pdf) return [];
    const p = pdf;
    return JSON.parse(await complete(() => p.linksJson(index)));
  },

  /** Stand-in font families a PDF page needs, found without rendering it. @param {{ index: number }} msg */
  async neededFonts({ index }) {
    if (!pdf) return [];
    const p = pdf;
    const s = await complete(() => p.neededFonts(index));
    return s ? s.split(",") : [];
  },

  /** @param {{ text: string }} msg */
  fingerprint({ text }) {
    return fingerprint(new TextEncoder().encode(text));
  },

  /** @param {{ index: number }} msg */
  section({ index }) {
    const b = need();
    return complete(() => ({ html: b.section(index), path: b.sectionPath(index) }));
  },

  /** Media Overlay clips of a section. @param {{ index: number }} msg */
  overlay({ index }) {
    const b = need();
    return complete(() => JSON.parse(b.overlay(index)));
  },

  /** @param {{ base: string, href: string }} msg */
  async resource({ base, href }) {
    const b = need();
    const path = b.resolve(base, href);
    const bytes = await complete(() => b.resource(path));
    if (!bytes) return null;
    return { path, type: b.mediaType(path), bytes: bytes.buffer };
  },

  /** @param {{ base: string, href: string }} msg */
  locate({ base, href }) {
    if (pdf) {
      const m = /^page-(\d+)/.exec(href);
      return { section: m ? Number(m[1]) - 1 : -1, fragment: "" };
    }
    const b = need();
    const path = b.resolve(base, href);
    const hash = path.indexOf("#");
    return { section: b.sectionIndex(path), fragment: hash >= 0 ? path.slice(hash + 1) : "" };
  },
};

function need() {
  if (!book) throw new Error("no book is open");
  return book;
}

self.onmessage = async (/** @type {MessageEvent} */ e) => {
  const { id, type, ...msg } = e.data;
  try {
    // openUrl starts fetching while the core module loads, and awaits it itself.
    if (type !== "openUrl") await ready;
    const value = await /** @type {any} */ (handlers)[type](msg);
    // A book without a title (most comics): its file name, less the extension.
    if ((type === "open" || type === "openUrl") && value && !value.title) {
      const file = type === "open" ? msg.name : fileName(msg.url);
      value.title = String(file ?? "").split(/[?#]/)[0].split(/[\\/]/).pop().replace(/\.[a-z0-9]{1,5}$/i, "").replace(/_/g, " ").trim();
    }
    const transfer = value?.bytes instanceof ArrayBuffer ? [value.bytes] : value?.bitmap ? [value.bitmap] : [];
    self.postMessage({ id, ok: true, value }, { transfer });
  } catch (err) {
    const fatal = err instanceof WebAssembly.RuntimeError || err instanceof RangeError || err instanceof LoadError;
    self.postMessage({ id, ok: false, error: String(err instanceof Error ? err.message : err), fatal });
  }
};
