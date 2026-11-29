// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, detect, aozoraTextEntry, fingerprint, imageSize, pairSpreads, sortNatural } from "./wasm/fumi_wasm.js";

/** @type {Promise<unknown>} */
const ready = init({ module_or_path: new URL("./wasm/fumi_wasm_bg.wasm", import.meta.url) });

/** @type {Book | null} */
let book = null;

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
    sections.push({ path: b.sectionPath(i), linear: b.sectionLinear(i) });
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
  open({ bytes, format }) {
    const data = new Uint8Array(bytes);
    const kind = format || detect(data);
    book?.free();
    book = null;
    if (kind === "epub") {
      book = Book.openEpub(data);
    } else if (kind === "aozora-zip") {
      book = Book.openAozora(decodeText(aozoraTextEntry(data)), data);
    } else if (kind === "comic" || kind === "cbz") {
      book = Book.openComic(data);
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
    return JSON.parse(need().search(query, limit));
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
    const value = /** @type {any} */ (handlers)[type](msg);
    const transfer = value && value.bytes instanceof ArrayBuffer ? [value.bytes] : [];
    self.postMessage({ id, ok: true, value }, { transfer });
  } catch (err) {
    self.postMessage({ id, ok: false, error: String(err instanceof Error ? err.message : err) });
  }
};
