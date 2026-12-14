// @ts-check
// Runs the Rust/WASM core off the main thread. Every message is answered
// with { id, ok, value } or { id, ok: false, error }.

import init, { Book, detect, aozoraTextEntry, detectPanels, fingerprint, imageSize, pairSpreads, sortNatural, textLanguage } from "./wasm/fumi_wasm.js";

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
 * Converters from other e-book formats (FB2, MOBI, AZW3, DOCX, ODT, RTF) to EPUB, in their own WASM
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
  textModule ??= import("./wasm/fumi_text_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_text_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return textModule;
}

/**
 * Older formats (CHM, UMD, PalmDOC, zTXT, TCR), in their own WASM module.
 * @type {Promise<typeof import("./wasm/fumi_legacy_wasm.js")> | null}
 */
let legacyModule = null;

function loadLegacy() {
  legacyModule ??= import("./wasm/fumi_legacy_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_legacy_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return legacyModule;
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
  convertModule ??= import("./wasm/fumi_convert_wasm.js").then(async (m) => {
    await m.default({ module_or_path: new URL("./wasm/fumi_convert_wasm_bg.wasm", import.meta.url) });
    return m;
  });
  return convertModule;
}

/**
 * Opens a PDF from a URL in parts: the start and the end (the trailer and
 * cross-references), then what opening asks for (the page tree and the
 * first page's boxes). Pages are fetched as they are shown; the other
 * pages' sizes come later from `pdfSizes`.
 * @param {string} url @param {number} size @param {Uint8Array} first
 */
async function openPdfInParts(url, size, first) {
  const m = await loadPdf();
  /** @type {Map<number, Uint8Array>} */
  const chunks = new Map([[0, first]]);
  const tailAt = Math.max(first.length, size - PROBE);
  const tail = await fetchRange(url, tailAt, size);
  chunks.set(tailAt, tail);
  holdOnly([[0, first.length], [tailAt, size]]);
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
 * Common characters of Chinese and Japanese text (both scripts) and CJK
 * punctuation: decoding with the right legacy encoding yields many of them,
 * a wrong one almost none.
 */
const FREQUENT = new Set(
  "的一是不了在人有我他这這个個们們中来來上大为為和国國地到以说說时時要就出会會可也你对對生能而子那得于於着著下自之年过過发發后後作里裡用道行所然家种種事成方多经經么麼去法学學如都同现現当當没沒动動面起看定天分还還进進好小部其些主样樣理心她本前开開把日見见月王曰今無无與与長长書书三女已" +
    "，。、「」『』：；！？“”‘’《》（）…—　",
);

/**
 * The legacy encoding of non-UTF-8 text: the CJK encoding that decodes the
 * start of it into the most common characters, else windows-1252 (older
 * Project Gutenberg texts are ISO-8859-1).
 * @param {Uint8Array} bytes
 */
function guessEncoding(bytes) {
  const sample = bytes.subarray(0, 64 * 1024);
  let best = "windows-1252";
  let bestScore = 0.15;
  for (const enc of ["gb18030", "big5", "shift_jis", "euc-kr"]) {
    let text;
    try {
      text = new TextDecoder(enc, { fatal: true }).decode(sample, { stream: true });
    } catch {
      continue;
    }
    let n = 0;
    let hit = 0;
    for (const ch of text) {
      const c = /** @type {number} */ (ch.codePointAt(0));
      if (c < 0x80) continue;
      n++;
      if (FREQUENT.has(ch) || (enc === "shift_jis" && c >= 0x3041 && c <= 0x30fa) || (enc === "euc-kr" && c >= 0xac00 && c <= 0xd7a3)) hit++;
    }
    const score = n ? hit / n : 0;
    if (score > bestScore) {
      best = enc;
      bestScore = score;
    }
  }
  return best;
}

/**
 * Decodes text: the declared encoding if any, a byte order mark, UTF-8, or
 * else the most likely legacy encoding (GB18030, Big5, Shift_JIS, EUC-KR or
 * windows-1252).
 * @param {Uint8Array} bytes
 * @param {string} [declared]
 */
function decodeText(bytes, declared) {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be").decode(bytes);
  if (declared) {
    try {
      return new TextDecoder(declared).decode(bytes);
    } catch {
      // Unknown label: detect.
    }
  }
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // Not UTF-8.
  }
  // UTF-16 without a byte order mark: ASCII text has every other byte zero.
  let even = 0;
  let odd = 0;
  const n = Math.min(bytes.length, 4096) & ~1;
  for (let i = 0; i < n; i += 2) {
    if (bytes[i] === 0) even++;
    if (bytes[i + 1] === 0) odd++;
  }
  if (n >= 64 && odd > n / 6 && even < n / 50) return new TextDecoder("utf-16le").decode(bytes);
  if (n >= 64 && even > n / 6 && odd < n / 50) return new TextDecoder("utf-16be").decode(bytes);
  return new TextDecoder(guessEncoding(bytes)).decode(bytes);
}

/** Whether decoded text is Japanese (opened as Aozora Bunko text). @param {string} text */
function isJapanese(text) {
  if (text.includes("［＃")) return true;
  // A Project Gutenberg text: Aozora notation (ruby in 《》) takes the Aozora
  // path; hard-wrapped Japanese without it reads better as plain text, whose
  // converter joins the lines (and sets Japanese vertically).
  const head = text.slice(0, 32768);
  if (/^\*{3} ?START OF (THE|THIS) PROJECT GUTENBERG/im.test(head)) {
    return /^Language:\s*Japanese/im.test(head) && /[\u3041-\u30ff\u4e00-\u9fff]《[\u3041-\u30ff]{1,20}》/.test(text);
  }
  return textLanguage(text.slice(0, 65536)) === "ja";
}

const MARKDOWN_NAME = /\.(md|markdown|mkd|mdown|mdwn)$/i;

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

/** Files at least this large are read in parts when the server allows it. */
const PARTIAL_MIN = 16 << 20;
/** The first request: the start of the file, and whether ranges work. */
const PROBE = 64 << 10;

/**
 * Whether `bytes`, the end of a file, hold a ZIP end of central directory
 * record (signature, then a comment that runs to the end).
 * @param {Uint8Array} bytes
 */
function hasZipEnd(bytes) {
  for (let i = bytes.length - 22; i >= 0 && i >= bytes.length - 22 - 0xffff; i--) {
    if (bytes[i] === 0x50 && bytes[i + 1] === 0x4b && bytes[i + 2] === 5 && bytes[i + 3] === 6) return true;
  }
  return false;
}

/** The URL of the book being read in parts, if any. @type {string | null} */
let remote = null;

/** Statuses worth asking again for: timeouts, overload and server errors. */
const TRANSIENT = new Set([408, 425, 429, 500, 502, 503, 504]);
/** Tries per request after a network error or a transient status. */
const TRIES = 4;

const pause = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));

/** A failure that asking again may fix. */
class Transient extends Error {}

/**
 * fetch(), asked again (up to TRIES times, waiting longer each time) after
 * a network error or a transient status.
 * @param {string} url @param {RequestInit} [init]
 */
async function fetchRetry(url, init) {
  for (let i = 1; ; i++) {
    try {
      const res = await fetch(url, init);
      if (!TRANSIENT.has(res.status) || i >= TRIES) return res;
      await res.body?.cancel().catch(() => {});
    } catch (err) {
      // A network error (TypeError); an abort is not asked again.
      if (i >= TRIES || (err instanceof DOMException && err.name === "AbortError")) throw err;
    }
    await pause(50 * 2 ** i);
  }
}

/** `bytes a-b/size` as [a, b, size] (size NaN for `*`). @param {string | null} header */
function contentRange(header) {
  const m = /^\s*bytes\s+(\d+)-(\d+)\/(\d+|\*)\s*$/i.exec(header ?? "");
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}

/** The size of the book being read in parts, to check answers against. */
let remoteSize = NaN;

/**
 * Bytes a to b (exclusive) of `url`. Each 206 answer must say, in
 * Content-Range, that it starts where it was asked to and fits the file,
 * and bring the bytes it says: a server may send less than was asked (the
 * rest is asked for next), but never other bytes. A connection that drops,
 * a short body or a transient status is asked again, from where it stopped.
 * @param {string} url @param {number} a @param {number} b end, exclusive
 */
async function fetchRange(url, a, b) {
  const out = new Uint8Array(b - a);
  let at = a;
  let failures = 0;
  while (at < b) {
    try {
      // Past the HTTP cache: Chromium lets one request at a time read or
      // write a URL's cache entry, which would make the parallel range
      // requests take turns. The worker keeps what it fetched.
      const res = await fetch(url, { headers: { Range: `bytes=${at}-${b - 1}` }, cache: "no-store" });
      if (TRANSIENT.has(res.status)) {
        await res.body?.cancel().catch(() => {});
        throw new Transient(`range request for ${url}: ${res.status}`);
      }
      if (res.status !== 206) throw new Error(`range request for ${url}: ${res.status}`);
      const cr = contentRange(res.headers.get("Content-Range"));
      if (!cr || cr[0] !== at || cr[1] < cr[0] || cr[1] >= b || (Number.isFinite(cr[2]) && cr[2] !== remoteSize)) {
        await res.body?.cancel().catch(() => {});
        throw new Error(`range request for ${url}: asked for bytes ${at}-${b - 1} of ${remoteSize}, got ${res.headers.get("Content-Range") ?? "no Content-Range"}`);
      }
      let body;
      try {
        body = new Uint8Array(await res.arrayBuffer());
      } catch (err) {
        throw new Transient(String(err));
      }
      const want = cr[1] - cr[0] + 1;
      if (body.length > want) throw new Error(`range request for ${url}: ${body.length} bytes for ${res.headers.get("Content-Range")}`);
      out.set(body, at - a);
      at += body.length;
      // A body cut short: the rest is asked for next; only one with nothing in it counts as a failure.
      if (!body.length) throw new Transient(`range request for ${url}: 0 of ${want} bytes`);
      failures = 0;
    } catch (err) {
      // fetch() rejects with a TypeError when the connection fails.
      if (!(err instanceof Transient || err instanceof TypeError) || ++failures >= TRIES) throw err;
      await pause(50 * 2 ** failures);
    }
  }
  return out;
}

/**
 * Byte ranges of the book being read in parts that were fetched (or are
 * being fetched), so they are not fetched again: the HTTP cache is skipped,
 * and readers ask for whole entries whose start they already read.
 * @type {{ a: number, b: number, done: Promise<unknown> }[]}
 */
let held = [];

/** Starts over for another book, holding `ranges`. @param {[number, number][]} ranges */
function holdOnly(ranges) {
  held = ranges.map(([a, b]) => ({ a, b, done: Promise.resolve() }));
}

/**
 * Fetches ranges, six at a time, joining ones less than 16 KiB apart and
 * skipping bytes already fetched (waiting for those still on their way).
 * @param {string} url @param {number[]} flat [start, end, …]
 * @param {(offset: number, bytes: Uint8Array) => void} put
 */
async function fetchRanges(url, flat, put) {
  /** @type {Set<Promise<unknown>>} */
  const waits = new Set();
  /** @type {[number, number][]} */
  let wanted = [];
  for (let i = 0; i + 1 < flat.length; i += 2) wanted.push([flat[i], flat[i + 1]]);
  for (const h of held) {
    wanted = wanted.flatMap(([a, b]) => {
      if (h.b <= a || h.a >= b) return [[a, b]];
      waits.add(h.done);
      return /** @type {[number, number][]} */ ([[a, Math.min(b, h.a)], [Math.max(a, h.b), b]]).filter(([x, y]) => x < y);
    });
  }
  wanted.sort((x, y) => x[0] - y[0]);
  /** @type {[number, number][]} */
  const ranges = [];
  for (const [a, b] of wanted) {
    const last = ranges[ranges.length - 1];
    if (last && a - last[1] < 16 << 10) last[1] = Math.max(last[1], b);
    else ranges.push([a, b]);
  }
  const mine = held;
  const jobs = ranges.map(([a, b]) => {
    /** @type {(v?: unknown) => void} */
    let finish = () => {};
    const entry = { a, b, done: new Promise((r) => (finish = r)) };
    mine.push(entry);
    return { a, b, entry, finish };
  });
  let next = 0;
  /** @type {unknown[]} */
  const errors = [];
  const run = async () => {
    while (next < jobs.length) {
      const { a, b, entry, finish } = jobs[next++];
      try {
        put(a, await fetchRange(url, a, b));
      } catch (err) {
        // Not fetched after all: another read may try again.
        const i = mine.indexOf(entry);
        if (i >= 0) mine.splice(i, 1);
        errors.push(err);
      } finally {
        finish();
      }
    }
  };
  await Promise.all([...Array.from({ length: Math.min(6, jobs.length) }, run), ...waits]);
  if (errors.length) throw errors[0];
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
    const name = decodeURIComponent(new URL(url).pathname.split("/").pop() || "");
    const whole = async () => {
      const res = await fetchRetry(url);
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      return handlers.open({ bytes: await res.arrayBuffer(), format, name });
    };
    const zipKind = !format || format === "epub" || format === "comic" || format === "cbz";
    if (partial === false || !(zipKind || format === "pdf")) return whole();
    const head = await fetchRetry(url, { headers: { Range: `bytes=0-${PROBE - 1}` } });
    if (!head.ok) throw new Error(`${head.status} ${head.statusText}`);
    if (head.status !== 206) return handlers.open({ bytes: await head.arrayBuffer(), format, name });
    const cr = contentRange(head.headers.get("Content-Range"));
    // Not the start of the file after all: read it whole.
    if (!cr || cr[0] !== 0) {
      await head.body?.cancel().catch(() => {});
      return whole();
    }
    const size = cr[2];
    let first = new Uint8Array(await head.arrayBuffer());
    // Only the bytes Content-Range vouches for (a short body is fine: the rest is fetched later).
    if (first.length > cr[1] + 1) first = first.subarray(0, cr[1] + 1);
    remoteSize = size;
    const isZip = first[0] === 0x50 && first[1] === 0x4b && first[2] === 3 && first[3] === 4;
    const isPdf = (!format || format === "pdf") && new TextDecoder("latin1").decode(first.subarray(0, 1024)).includes("%PDF-");
    if (!(size > 0)) return whole();
    if (first.length >= size) return handlers.open({ bytes: first.buffer, format, name });
    if (isPdf && !(partial === "auto" && size < PARTIAL_MIN)) return openPdfInParts(url, size, first);
    const tail = Math.max(first.length, size - PROBE);
    const inParts = !(partial === "auto" && size < PARTIAL_MIN);
    // A ZIP after other bytes is found by its end record instead.
    const end = inParts && !isZip && !isPdf && zipKind ? await fetchRange(url, tail, size) : null;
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
    chunks.set(tail, end ?? (await fetchRange(url, tail, size)));
    holdOnly([[0, first.length], [tail, size]]);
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

  /** @param {{ bytes: ArrayBuffer, format?: string, name?: string }} msg name: file name or URL, for the title and the extension */
  async open({ bytes, format, name = "" }) {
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
      const text = decodeText(aozoraTextEntry(data));
      if (isJapanese(text)) {
        book = Book.openAozora(text, data);
      } else {
        // A zipped plain text, such as Project Gutenberg's.
        const m = await loadText();
        book = Book.openEpub(m.textToEpub(text, name));
        return { id: fingerprint(data), ...metadata(book), format: "text" };
      }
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
    } else if (kind === "docx" || kind === "odt" || kind === "rtf") {
      // Word, OpenDocument and RTF documents, converted to an EPUB.
      const id = fingerprint(data);
      const m = await loadConvert();
      if (kind === "rtf") {
        setDecoder();
        book = Book.openEpub(m.rtfToEpub(data));
      } else {
        book = Book.openEpub(kind === "docx" ? m.docxToEpub(data) : m.odtToEpub(data));
      }
      return { id, ...metadata(book), format: kind };
    } else if (kind === "chm" || kind === "umd") {
      // Compiled HTML help and UMD books, converted to an EPUB.
      const id = fingerprint(data);
      const m = await loadLegacy();
      setDecoder();
      book = Book.openEpub(kind === "chm" ? m.chmToEpub(data) : m.umdToEpub(data));
      return { id, ...metadata(book), format: kind };
    } else if (kind === "palmdoc" || kind === "tcr") {
      // Plain text in a Palm database or TCR file: read like a text file.
      const id = fingerprint(data);
      const legacy = await loadLegacy();
      const text = decodeText(legacy.legacyText(data));
      if (isJapanese(text)) {
        book = Book.openAozora(text, undefined);
        return { id, ...metadata(book), format: kind };
      }
      const title = kind === "palmdoc" ? decodeText(legacy.pdbName(data)).trim() : "";
      const m = await loadText();
      book = Book.openEpub(m.textToEpub(text, title ? `${title}.pdb` : name));
      return { id, ...metadata(book), format: kind };
    } else if (kind === "mobi" || kind === "azw3" || kind === "azw") {
      const id = fingerprint(data);
      const m = await loadConvert();
      book = Book.openEpub(m.mobiToEpub(data));
      return { id, ...metadata(book), format: "mobi" };
    } else if (kind === "aozora") {
      book = Book.openAozora(decodeText(data), undefined);
    } else if (kind === "html" || kind === "html-zip") {
      // Converted to an EPUB; the original file keys saved positions.
      const id = fingerprint(data);
      const m = await loadText();
      if (kind === "html") {
        book = Book.openEpub(m.htmlToEpub(decodeText(data, m.htmlCharset(data)), name));
      } else {
        const path = m.htmlZipPath(data);
        const doc = m.zipEntry(data, path);
        book = Book.openEpub(m.htmlZipToEpub(data, path, decodeText(doc, m.htmlCharset(doc))));
      }
      return { id, ...metadata(book), format: "html" };
    } else if (kind === "markdown" || (kind === "text" && MARKDOWN_NAME.test(name.split(/[?#]/)[0]))) {
      const id = fingerprint(data);
      const m = await loadText();
      book = Book.openEpub(m.markdownToEpub(decodeText(data), name));
      return { id, ...metadata(book), format: "markdown" };
    } else if (kind === "text") {
      const text = decodeText(data);
      if (isJapanese(text)) {
        book = Book.openAozora(text, undefined);
      } else {
        const id = fingerprint(data);
        const m = await loadText();
        book = Book.openEpub(m.textToEpub(text, name));
        return { id, ...metadata(book), format: "text" };
      }
    } else {
      throw new Error(kind === "zip" ? "not a readable book: a damaged ZIP, or one that holds no book" : `unsupported format: ${kind}`);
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
    // A book without a title (most comics): its file name, less the extension.
    if ((type === "open" || type === "openUrl") && value && !value.title) {
      const file = type === "open" ? msg.name : decodeURIComponent(new URL(msg.url).pathname.split("/").pop() || "");
      value.title = String(file ?? "").split(/[?#]/)[0].split(/[\\/]/).pop().replace(/\.[a-z0-9]{1,5}$/i, "").replace(/_/g, " ").trim();
    }
    const transfer = value?.bytes instanceof ArrayBuffer ? [value.bytes] : value?.bitmap ? [value.bitmap] : [];
    self.postMessage({ id, ok: true, value }, { transfer });
  } catch (err) {
    self.postMessage({ id, ok: false, error: String(err instanceof Error ? err.message : err) });
  }
};
