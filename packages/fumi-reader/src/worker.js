// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, detect, aozoraTextEntry, detectPanels, fingerprint, imageSize, pairSpreads, sortNatural } from "./wasm/fumi_wasm.js";

/** @type {Promise<unknown>} */
const ready = init({ module_or_path: new URL("./wasm/fumi_wasm_bg.wasm", import.meta.url) });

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

function loadPdf() {
  pdfModule ??= import("./wasm/fumi_pdf_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_pdf_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return pdfModule;
}

/**
 * CBR / CB7 decoders live in their own WASM module too: it repacks the pages
 * as a ZIP that the core opens like a CBZ.
 * @type {Promise<typeof import("./wasm/fumi_archive_wasm.js")> | null}
 */
let archiveModule = null;

function loadArchive() {
  archiveModule ??= import("./wasm/fumi_archive_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_archive_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return archiveModule;
}

/**
 * Converters from other e-book formats (FB2, MOBI, AZW3) to EPUB, in their own WASM
 * module as well.
 * @type {Promise<typeof import("./wasm/fumi_convert_wasm.js")> | null}
 */
let convertModule = null;

function loadConvert() {
  convertModule ??= import("./wasm/fumi_convert_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_convert_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return convertModule;
}

/**
 * Opens a PDF from a URL in parts: the start and the end (the trailer and
 * cross-references), then what opening asks for (the page tree and each
 * page's boxes). Pages are fetched as they are shown.
 * @param {string} url @param {number} size @param {Uint8Array} first
 */
async function openPdfInParts(url, size, first) {
  const m = await loadPdf();
  /** @type {Map<number, Uint8Array>} */
  const chunks = new Map([[0, first]]);
  const tailAt = Math.max(first.length, size - PROBE);
  const tail = await fetchRange(url, tailAt, size);
  chunks.set(tailAt, tail);
  book?.free();
  book = null;
  pdf?.free();
  pdf = null;
  remote = null;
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
      pdf = m.PdfBook.openSparse(size, new Float64Array(ranges), joined);
      break;
    } catch (err) {
      const missing = missingIn(err);
      if (!missing.length || round >= 16) throw err;
      await fetchRanges(url, missing, (a, bytes) => chunks.set(a, bytes));
    }
  }
  remote = url;
  for (const [family, bytes] of pdfFonts) pdf.setFont(family, bytes);
  const p = pdf;
  // The outline is read now, for the contents.
  await complete(() => p.outlineJson());
  const end = new Uint8Array(size - Math.max(0, size - 2048));
  end.set(tail.subarray(tail.length - end.length));
  return { id: m.pdfId(size, first.subarray(0, 1024), end), ...pdfMetadata(p), partial: true };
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
    // Landscape pages stand alone in two-page view.
    slots: Array.from({ length: n }, (_, i) => (sizes[2 * i] > sizes[2 * i + 1] ? 3 : 0)),
    // Page sizes in points.
    sizes,
    weights: Array.from({ length: n }, () => 1),
  };
}

/** Decodes text that may be UTF-8 or Shift_JIS. @param {Uint8Array} bytes */
function decodeText(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("shift_jis").decode(bytes);
  }
}

/** @param {Book} b */
function metadata(b) {
  const sections = [];
  for (let i = 0; i < b.sectionCount; i++) {
    const cfi = b.sectionCfi(i);
    sections.push({ path: b.sectionPath(i), linear: b.sectionLinear(i), ...(cfi && { cfi }), ...(b.sectionNarrated(i) && { narrated: true }) });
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
    sections,
    toc: JSON.parse(b.tocJson()),
    // Spread placement per section: 0 auto, 1 left, 2 right, 3 alone.
    slots: [...b.slots()],
    // Comic page sizes as [w0, h0, w1, h1, ...].
    sizes: [...b.pageSizes()],
    // Relative section lengths, for whole-book progress.
    weights: [...b.sectionWeights()],
  };
}

// ---- Loading EPUB and CBZ in parts, with HTTP range requests ----

/** Files at least this large are read in parts when the server allows it. */
const PARTIAL_MIN = 16 << 20;
/** The first request: the start of the file, and whether ranges work. */
const PROBE = 64 << 10;

/** The URL of the book being read in parts, if any. @type {string | null} */
let remote = null;

/** @param {string} url @param {number} a @param {number} b end, exclusive */
async function fetchRange(url, a, b) {
  const res = await fetch(url, { headers: { Range: `bytes=${a}-${b - 1}` } });
  if (res.status !== 206) throw new Error(`range request for ${url}: ${res.status}`);
  return new Uint8Array(await res.arrayBuffer());
}

/**
 * Fetches ranges, six at a time, joining ones less than 16 KiB apart.
 * @param {string} url @param {number[]} flat [start, end, …]
 * @param {(offset: number, bytes: Uint8Array) => void} put
 */
async function fetchRanges(url, flat, put) {
  /** @type {[number, number][]} */
  const ranges = [];
  for (let i = 0; i + 1 < flat.length; i += 2) {
    const last = ranges[ranges.length - 1];
    if (last && flat[i] - last[1] < 16 << 10) last[1] = Math.max(last[1], flat[i + 1]);
    else ranges.push([flat[i], flat[i + 1]]);
  }
  let next = 0;
  const run = async () => {
    while (next < ranges.length) {
      const [a, b] = ranges[next++];
      put(a, await fetchRange(url, a, b));
    }
  };
  await Promise.all(Array.from({ length: Math.min(6, ranges.length) }, run));
}

/** `missing bytes: a-b,c-d` from an error, as [a, b, c, d]. @param {unknown} err */
function missingIn(err) {
  const m = /missing bytes: ([\d,-]+)/.exec(String(err instanceof Error ? err.message : err));
  return m ? m[1].split(",").flatMap((r) => r.split("-").map(Number)) : [];
}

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

const FORMATS = ["image/jpeg", "image/png", "image/gif", "image/webp", "image/avif", "image/bmp"];

const handlers = {
  /** Pairs pages into spreads. @param {{ slots: number[], rtl: boolean, cover: boolean }} msg */
  spreads({ slots, rtl, cover }) {
    const flat = pairSpreads(new Uint8Array(slots), rtl, cover);
    const out = [];
    for (let i = 0; i < flat.length; i += 2) out.push(flat[i + 1] >= 0 ? [flat[i], flat[i + 1]] : [flat[i]]);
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
   * @param {{ url: string, format?: string, partial?: boolean | "auto" }} msg
   */
  async openUrl({ url, format, partial = "auto" }) {
    const whole = async () => {
      const res = await fetch(url);
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      return handlers.open({ bytes: await res.arrayBuffer(), format });
    };
    const zipKind = !format || format === "epub" || format === "comic" || format === "cbz";
    if (partial === false || !(zipKind || format === "pdf")) return whole();
    const head = await fetch(url, { headers: { Range: `bytes=0-${PROBE - 1}` } });
    if (!head.ok) throw new Error(`${head.status} ${head.statusText}`);
    if (head.status !== 206) return handlers.open({ bytes: await head.arrayBuffer(), format });
    const size = Number(/\/(\d+)\s*$/.exec(head.headers.get("Content-Range") ?? "")?.[1]);
    const first = new Uint8Array(await head.arrayBuffer());
    const isZip = first[0] === 0x50 && first[1] === 0x4b && first[2] === 3 && first[3] === 4;
    const isPdf = (!format || format === "pdf") && new TextDecoder("latin1").decode(first.subarray(0, 1024)).includes("%PDF-");
    if (!(size > 0)) return whole();
    if (first.length >= size) return handlers.open({ bytes: first.buffer, format });
    if (isPdf && !(partial === "auto" && size < PARTIAL_MIN)) return openPdfInParts(url, size, first);
    if (!isZip || (partial === "auto" && size < PARTIAL_MIN)) {
      // Not worth reading in parts: fetch the rest.
      const all = new Uint8Array(size);
      all.set(first);
      all.set(await fetchRange(url, first.length, size), first.length);
      return handlers.open({ bytes: all.buffer, format });
    }
    // The start, the end (the central directory), then whatever opening asks for.
    /** @type {Map<number, Uint8Array>} */
    const chunks = new Map([[0, first]]);
    const tail = Math.max(first.length, size - PROBE);
    chunks.set(tail, await fetchRange(url, tail, size));
    book?.free();
    book = null;
    pdf?.free();
    pdf = null;
    remote = null;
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
        book = Book.openSparse(size, new Float64Array(ranges), joined);
        break;
      } catch (err) {
        const missing = missingIn(err);
        if (!missing.length || round >= 8) {
          // Not an EPUB or a comic, or not readable in parts.
          if (!missing.length && /cannot load/.test(String(err))) return whole();
          throw err;
        }
        await fetchRanges(url, missing, (a, bytes) => chunks.set(a, bytes));
      }
    }
    remote = url;
    return { id: book.id, ...metadata(book), partial: true };
  },

  /** @param {{ bytes: ArrayBuffer, format?: string }} msg */
  async open({ bytes, format }) {
    const data = new Uint8Array(bytes);
    const kind = format || detect(data);
    book?.free();
    book = null;
    remote = null;
    pdf?.free();
    pdf = null;
    if (kind === "pdf") {
      const m = await loadPdf();
      // From the start and end only, as for a PDF read in parts.
      const id = m.pdfId(data.length, data.subarray(0, 1024), data.subarray(Math.max(0, data.length - 2048)));
      pdf = m.PdfBook.open(data);
      for (const [family, bytes] of pdfFonts) pdf.setFont(family, bytes);
      return { id, ...pdfMetadata(pdf) };
    }
    if (kind === "epub") {
      book = Book.openEpub(data);
    } else if (kind === "aozora-zip") {
      book = Book.openAozora(decodeText(aozoraTextEntry(data)), data);
    } else if (kind === "comic" || kind === "cbz") {
      book = Book.openComic(data);
    } else if (kind === "cbr" || kind === "cb7") {
      const id = fingerprint(data);
      const m = await loadArchive();
      book = Book.openComic(m.toZip(data));
      return { id, ...metadata(book) };
    } else if (kind === "fb2" || kind === "fb2-zip") {
      // Converted to an EPUB; the original file keys saved positions.
      const id = fingerprint(data);
      const m = await loadConvert();
      const doc = m.fb2Document(data);
      let text;
      try {
        text = new TextDecoder(m.fb2Encoding(doc) || "utf-8").decode(doc);
      } catch {
        text = new TextDecoder("utf-8").decode(doc);
      }
      book = Book.openEpub(m.fb2ToEpub(text));
      return { id, ...metadata(book), format: "fb2" };
    } else if (kind === "mobi" || kind === "azw3" || kind === "azw") {
      const id = fingerprint(data);
      const m = await loadConvert();
      book = Book.openEpub(m.mobiToEpub(data));
      return { id, ...metadata(book), format: "mobi" };
    } else if (kind === "text" || kind === "aozora") {
      book = Book.openAozora(decodeText(data), undefined);
    } else {
      throw new Error(`unsupported format: ${kind}`);
    }
    // A content fingerprint keys saved positions and bookmarks.
    return { id: fingerprint(data), ...metadata(book) };
  },

  /** @param {{ query: string, limit?: number }} msg */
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
    await ready;
    const value = await /** @type {any} */ (handlers)[type](msg);
    const transfer = value?.bytes instanceof ArrayBuffer ? [value.bytes] : value?.bitmap ? [value.bitmap] : [];
    self.postMessage({ id, ok: true, value }, { transfer });
  } catch (err) {
    self.postMessage({ id, ok: false, error: String(err instanceof Error ? err.message : err) });
  }
};
