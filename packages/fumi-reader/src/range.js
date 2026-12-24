// @ts-check
// Fetching a book in parts with HTTP range requests.

/** Files at least this large are read in parts when the server allows it. */
export const PARTIAL_MIN = 16 << 20;
/** The first request: the start of the file, and whether ranges work. */
export const PROBE = 64 << 10;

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
export async function fetchRetry(url, init) {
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
export function contentRange(header) {
  const m = /^\s*bytes\s+(\d+)-(\d+)\/(\d+|\*)\s*$/i.exec(header ?? "");
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}

/** The size of the book being read in parts, to check answers against. */
let remoteSize = NaN;

/** @param {number} size */
export function setRemoteSize(size) {
  remoteSize = size;
}

/**
 * Bytes a to b (exclusive) of `url`. Each 206 answer must say, in
 * Content-Range, that it starts where it was asked to and fits the file,
 * and bring the bytes it says: a server may send less than was asked (the
 * rest is asked for next), but never other bytes. A connection that drops,
 * a short body or a transient status is asked again, from where it stopped.
 * @param {string} url @param {number} a @param {number} b end, exclusive
 */
export async function fetchRange(url, a, b) {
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
export function holdOnly(ranges) {
  held = ranges.map(([a, b]) => ({ a, b, done: Promise.resolve() }));
}

/**
 * Fetches ranges, six at a time, joining ones less than 16 KiB apart and
 * skipping bytes already fetched (waiting for those still on their way).
 * @param {string} url @param {number[]} flat [start, end, …]
 * @param {(offset: number, bytes: Uint8Array) => void} put
 */
export async function fetchRanges(url, flat, put) {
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
export function missingIn(err) {
  const m = /missing bytes: ([\d,-]+)/.exec(String(err instanceof Error ? err.message : err));
  return m ? m[1].split(",").flatMap((r) => r.split("-").map(Number)) : [];
}

/**
 * Whether `bytes`, the end of a file, hold a ZIP end of central directory
 * record (signature, then a comment that runs to the end).
 * @param {Uint8Array} bytes
 */
export function hasZipEnd(bytes) {
  for (let i = bytes.length - 22; i >= 0 && i >= bytes.length - 22 - 0xffff; i--) {
    if (bytes[i] === 0x50 && bytes[i + 1] === 0x4b && bytes[i + 2] === 5 && bytes[i + 3] === 6) return true;
  }
  return false;
}

/**
 * The first request for a book, and the end of one that will be read in
 * parts, made by the page while the worker starts so that they need not
 * wait for it. Null when the worker should ask itself: it reports errors.
 * @param {string} url @param {boolean | "auto"} partial
 * @returns {Promise<{ head: { status: number, contentRange: string | null, bytes: ArrayBuffer }, tail?: { at: number, bytes: ArrayBuffer } } | null>}
 */
export async function fetchAhead(url, partial) {
  try {
    const res = await fetch(url, { headers: { Range: `bytes=0-${PROBE - 1}` } });
    const header = res.headers.get("Content-Range");
    const range = contentRange(header);
    if (!res.ok || (res.status === 206 && (!range || range[0] !== 0))) {
      await res.body?.cancel().catch(() => {});
      return null;
    }
    const bytes = await res.arrayBuffer();
    const head = { status: res.status, contentRange: header, bytes };
    const size = res.status === 206 && range ? range[2] : NaN;
    if (!(size > bytes.byteLength) || (partial === "auto" && size < PARTIAL_MIN)) return { head };
    setRemoteSize(size);
    const at = Math.max(Math.min(bytes.byteLength, (range?.[1] ?? 0) + 1), size - PROBE);
    const tail = await fetchRange(url, at, size).catch(() => null);
    return { head, ...(tail && { tail: { at, bytes: tail.buffer } }) };
  } catch {
    return null;
  }
}
