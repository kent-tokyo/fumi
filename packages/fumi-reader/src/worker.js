// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, detect, aozoraTextEntry, fingerprint, imageSize, pairSpreads, sortNatural } from "./wasm/fumi_wasm.js";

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
    sections.push({ path: b.sectionPath(i), linear: b.sectionLinear(i), ...(cfi && { cfi }) });
  }
  return {
    format: b.format,
    title: b.title,
    author: b.author,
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

  /** @param {{ bytes: ArrayBuffer, format?: string }} msg */
  async open({ bytes, format }) {
    const data = new Uint8Array(bytes);
    const kind = format || detect(data);
    book?.free();
    book = null;
    pdf?.free();
    pdf = null;
    if (kind === "pdf") {
      const id = fingerprint(data);
      const m = await loadPdf();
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
    } else if (kind === "text" || kind === "aozora") {
      book = Book.openAozora(decodeText(data), undefined);
    } else {
      throw new Error(`unsupported format: ${kind}`);
    }
    // A content fingerprint keys saved positions and bookmarks.
    return { id: fingerprint(data), ...metadata(book) };
  },

  /** @param {{ query: string, limit?: number }} msg */
  search({ query, limit = 200 }) {
    return JSON.parse((pdf ?? need()).search(query, limit));
  },

  /**
   * Renders a PDF page to fit width × height pixels.
   * @param {{ index: number, width: number, height: number }} msg
   */
  async render({ index, width, height }) {
    if (!pdf) throw new Error("no PDF is open");
    const r = pdf.render(index, width, height);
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
    const r = pdf.render(index, width, height);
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
  rects({ index, query }) {
    if (!pdf) return [];
    const flat = pdf.matchRects(index, query);
    const out = [];
    for (let i = 0; i < flat.length; i += 4) out.push([flat[i], flat[i + 1], flat[i + 2], flat[i + 3]]);
    return out;
  },

  /** @param {{ text: string }} msg */
  fingerprint({ text }) {
    return fingerprint(new TextEncoder().encode(text));
  },

  /** @param {{ index: number }} msg */
  section({ index }) {
    const b = need();
    return { html: b.section(index), path: b.sectionPath(index) };
  },

  /** @param {{ base: string, href: string }} msg */
  resource({ base, href }) {
    const b = need();
    const path = b.resolve(base, href);
    const bytes = b.resource(path);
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
