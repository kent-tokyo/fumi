// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, detect, aozoraTextEntry } from "./wasm/fumi_wasm.js";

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
  };
}

const handlers = {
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
    } else if (kind === "text" || kind === "aozora") {
      book = Book.openAozora(decodeText(data), undefined);
    } else {
      throw new Error(`unsupported format: ${kind}`);
    }
    return metadata(book);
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
