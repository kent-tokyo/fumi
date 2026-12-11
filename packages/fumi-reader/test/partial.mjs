// Regression tests for books read in parts (HTTP range requests), CJK
// first: a vertical Japanese EPUB, a right-to-left manga CBZ, then a PDF.
// Each is opened from the middle (as when a reader comes back to it), under
// a well-behaved server and under faults: answers shorter than asked, bodies
// cut short, dropped connections and 503s, which must be recovered from;
// and wrong Content-Range offsets or a file that changed size, which must
// fail rather than show the wrong bytes.
//
// Checked: the right page is shown, from the right bytes (text, image
// colour, PDF text layer); the book has the same id as when read whole; it
// stays on that page after the background fetching; every 206 the browser
// received carried as many bytes as its Content-Range says; no byte is sent
// twice (except to retry a dropped answer); and a byte budget for the first
// page and for everything fetched until the reader is idle.
// Timings are reported (job summary), not asserted.
//
// Usage: node test/partial.mjs [--latency 20], after scripts/build.sh and
// test/make_fixtures.py.
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const pkg = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const LATENCY = Number(args[args.indexOf("--latency") + 1] || 20);

const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip", ".cbz": "application/zip", ".pdf": "application/pdf" };
const fixtures = path.join(pkg, "test/fixtures");

/** The fault the server plays: see FAULTS. */
let mode = "clean";
/** Book requests of the current open: { a, b, status, sent, t }. */
let log = [];
let n = 0;
/** Starts of ranges already failed once. */
let faulted = new Set();

const FAULTS = {
  // Each answer at most 24 KiB, with a Content-Range that says so (allowed by HTTP).
  short: "answers of at most 24 KiB",
  // Every third answer stops halfway with no Content-Length: the body ends early but cleanly.
  cut: "every third body cut short",
  // Every third answer drops the connection halfway.
  drop: "every third connection dropped",
  // Every third request answered 503.
  busy: "every third request 503",
};

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const file = path.join(pkg, decodeURIComponent(url.pathname));
  if (!file.startsWith(pkg)) return res.writeHead(403).end();
  const isBook = file.startsWith(fixtures);
  let body;
  try {
    body = await fs.readFile(file);
  } catch {
    return res.writeHead(404).end();
  }
  const type = TYPES[path.extname(file)] || "application/octet-stream";
  const headers = { "content-type": type, "accept-ranges": "bytes", "cache-control": isBook ? "no-store" : "max-age=3600" };
  const m = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range ?? "");
  if (!isBook || !m) {
    res.writeHead(200, headers);
    return res.end(body);
  }
  if (LATENCY) await new Promise((r) => setTimeout(r, LATENCY));
  const k = ++n;
  const a = Number(m[1]);
  let b = Math.min(body.length - 1, m[2] ? Number(m[2]) : body.length - 1);
  const entry = { a, b, status: 206, sent: 0, t: performance.now() };
  log.push(entry);
  // Faults that need a retry hit every third request, but not the first
  // (the start of the file) nor a retry: the same bytes fail at most once.
  const third = k > 1 && k % 3 === 0 && !faulted.has(a);
  if (third && (mode === "busy" || mode === "cut" || mode === "drop")) faulted.add(a);
  if (mode === "busy" && third) {
    entry.status = 503;
    return res.writeHead(503, { "retry-after": "0" }).end();
  }
  if (mode === "short") b = Math.min(b, a + (24 << 10) - 1);
  let from = a;
  let total = body.length;
  if (mode === "wrong" && k > 1) from = a + 1; // other bytes than asked for
  if (mode === "resized" && k > 1) total = body.length + 1; // the file changed
  const part = body.subarray(from, b + 1);
  res.writeHead(206, { ...headers, "content-range": `bytes ${from}-${from + part.length - 1}/${total}` });
  if ((mode === "cut" || mode === "drop") && third && part.length > 1) {
    const half = part.subarray(0, part.length >> 1);
    entry.sent = half.length;
    if (mode === "cut") return res.end(half);
    res.write(half);
    await new Promise((r) => setTimeout(r, 5));
    return res.destroy();
  }
  entry.sent = part.length;
  res.end(part);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 960, height: 720 } });

// What the browser received: 206 answers whose body does not match their Content-Range.
const received = { checked: 0, bad: [] };
context.on("response", async (r) => {
  if (r.status() !== 206 || !r.url().includes("/test/fixtures/")) return;
  const m = /^bytes (\d+)-(\d+)\/\d+$/.exec(r.headers()["content-range"] ?? "");
  let len;
  try {
    len = (await r.body()).length;
  } catch {
    return; // dropped on purpose, or already gone
  }
  if (mode !== "clean" && mode !== "short") return;
  received.checked++;
  if (!m || Number(m[2]) - Number(m[1]) + 1 !== len) received.bad.push(`${r.headers()["content-range"]}: ${len} bytes`);
});

let failures = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || !detail ? "" : ` — ${detail}`}`);
  if (!ok) failures++;
}

/** Bytes sent more than once (asked for again). */
function overlap(entries) {
  const spans = entries.filter((e) => e.sent > 0).map((e) => [e.a, e.a + e.sent]).sort((x, y) => x[0] - y[0]);
  let twice = 0;
  let end = 0;
  for (const [a, b] of spans) {
    if (a < end) twice += Math.min(b, end) - a;
    end = Math.max(end, b);
  }
  return twice;
}

/** Waits until no book request has come for `quiet` ms (at most 15 s). */
async function idle(quiet = 600) {
  const t0 = performance.now();
  let seen = -1;
  let since = performance.now();
  while (performance.now() - t0 < 15000) {
    if (log.length !== seen) {
      seen = log.length;
      since = performance.now();
    } else if (performance.now() - since >= quiet) return;
    await new Promise((r) => setTimeout(r, 50));
  }
}

const BOOKS = [
  {
    file: "big-ja.epub",
    label: "EPUB, vertical Japanese (rtl)",
    at: 6,
    firstBudget: 0.3,
    totalBudget: 0.45,
    // Chapter 7, laid out vertically, with its picture.
    shown: () => {
      const r = document.querySelector("fumi-reader");
      const doc = r.shadowRoot.querySelector("iframe").contentDocument;
      const img = doc?.images[0];
      return {
        section: r.location.section,
        text: doc?.querySelector("h1")?.textContent,
        vertical: doc ? getComputedStyle(doc.documentElement).writingMode : "",
        img: img ? [img.complete, img.naturalWidth] : null,
        direction: r.book.direction,
      };
    },
    want: { section: 6, text: "第7章", vertical: "vertical-rl", img: [true, 40], direction: "rtl" },
  },
  {
    file: "big-rtl.cbz",
    label: "CBZ, right-to-left manga",
    at: 12,
    firstBudget: 0.3,
    totalBudget: 0.6,
    // Page 13 is drawn in its own colour (130, 125, 100).
    shown: async () => {
      const r = document.querySelector("fumi-reader");
      const box = r.shadowRoot.querySelector(".spread");
      const imgs = [...box.querySelectorAll("img")];
      await Promise.all(imgs.map((i) => i.decode().catch(() => {})));
      const colours = imgs.map((img) => {
        const c = document.createElement("canvas");
        c.width = c.height = 1;
        const g = c.getContext("2d");
        g.drawImage(img, 150, 225, 1, 1, 0, 0, 1, 1);
        return [...g.getImageData(0, 0, 1, 1).data.slice(0, 3)].join(",");
      });
      return { shown: r.location.shown, direction: r.book.direction, page13: colours.includes("130,125,100") };
    },
    want: { direction: "rtl", page13: true },
    ok: (got) => got.shown?.includes(12),
  },
  {
    file: "big.pdf",
    label: "PDF, 20 pages",
    at: 12,
    firstBudget: 0.3,
    totalBudget: 0.55,
    shown: () => {
      const r = document.querySelector("fumi-reader");
      const text = [...r.shadowRoot.querySelectorAll(".spread > .pdf-page:not(.pending) .sr")].map((e) => e.textContent);
      return { shown: r.location.shown, page13: text.includes("Big page 13 cat") };
    },
    want: { page13: true },
    ok: (got) => got.shown?.includes(12),
  },
];

const MiB = (x) => `${(x / 2 ** 20).toFixed(2)} MiB`;
const rows = [];

for (const book of BOOKS) {
  const size = (await fs.stat(path.join(fixtures, book.file))).size;
  const src = `${base}/test/fixtures/${book.file}`;
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`${base}/test/bench/page.html`);
  await page.evaluate(() => window.ready);

  /** Opens the book from section `at` in a new reader; resolves when it is shown. */
  const open = (options) =>
    page.evaluate(
      async ([src, options, shownSrc]) => {
        document.querySelector("fumi-reader")?.remove();
        const r = document.createElement("fumi-reader");
        r.setAttribute("no-persist", "");
        document.body.append(r);
        const t0 = performance.now();
        try {
          await r.open(src, options);
        } catch (err) {
          return { error: String(err?.message ?? err) };
        }
        // The page on screen: its text laid out, images decoded, PDF drawn.
        const shown = new Function(`return (${shownSrc})()`);
        let got;
        for (let i = 0; i < 300; i++) {
          got = await shown();
          if (got.page13 || got.text) break;
          await new Promise((res) => setTimeout(res, 20));
        }
        return { ms: performance.now() - t0, id: r.book.id, partial: r.book.partial, got };
      },
      [src, options, book.shown.toString()],
    );
  const whole = await open({ partial: false });

  for (const m of ["clean", ...Object.keys(FAULTS)]) {
    mode = m;
    log = [];
    n = 0;
    faulted = new Set();
    const r = await open({ partial: true, position: { section: book.at } });
    const first = log.reduce((s, e) => s + e.sent, 0);
    const firstReqs = log.length;
    await idle();
    const settled = await page.evaluate(() => document.querySelector("fumi-reader").location?.section);
    const after = r.error ? null : await page.evaluate(book.shown);
    const total = log.reduce((s, e) => s + e.sent, 0);
    const name = `${book.file} ${m === "clean" ? "" : `(${FAULTS[m]}) `}`;
    const got = r.got ?? {};
    const right = !r.error && Object.entries(book.want).every(([k, v]) => JSON.stringify(got[k]) === JSON.stringify(v)) && (!book.ok || book.ok(got));
    check(`${name}opens in parts at page ${book.at + 1}`, right && r.partial === true, JSON.stringify(r));
    check(`${name}same id as read whole`, r.id === whole.id, `${r.id} ${whole.id}`);
    // Background fetching (PDF page sizes, neighbouring pages) does not move the reader.
    const stays = after && Object.entries(book.want).every(([k, v]) => JSON.stringify(after[k]) === JSON.stringify(v)) && (!book.ok || book.ok(after));
    check(`${name}stays at page ${book.at + 1} after background fetching`, stays && settled === (book.file.endsWith(".epub") ? book.at : settled), JSON.stringify({ settled, after }));
    if (m !== "drop") check(`${name}no byte fetched twice`, overlap(log) === 0, `${overlap(log)} bytes`);
    if (m === "clean") {
      check(`${name}first page within ${book.firstBudget * 100}% of the file`, first <= size * book.firstBudget, `${first} of ${size}`);
      check(`${name}everything until idle within ${book.totalBudget * 100}% of the file`, total <= size * book.totalBudget, `${total} of ${size}`);
    }
    if (m === "busy") check(`${name}503s asked again`, log.some((e) => e.status === 503));
    rows.push({ book: book.label, mode: m, ms: r.ms ?? NaN, first, firstReqs, total, reqs: log.length, size });
  }

  // Wrong bytes must fail, not show.
  for (const m of ["wrong", "resized"]) {
    mode = m;
    log = [];
    n = 0;
    faulted = new Set();
    const r = await open({ partial: true, position: { section: book.at } });
    const failed = Boolean(r.error) && /asked for bytes/.test(r.error);
    check(`${book.file} ${m === "wrong" ? "bytes other than asked for" : "a file that changed size"}: open fails`, failed, JSON.stringify(r));
  }
  mode = "clean";
  check(`${book.file} no page errors`, errors.length === 0, errors.join("; "));
  await page.close();
}
check(`every 206 received carried the bytes its Content-Range says (${received.checked})`, received.checked > 0 && received.bad.length === 0, `${received.checked} checked; ${received.bad.slice(0, 5).join("; ")}`);

const lines = [
  `### Books in parts, resumed from the middle (${LATENCY} ms added latency, Chromium ${browser.version()})`,
  "",
  "| Book | Server | First page | Fetched before it | Requests | Fetched until idle | Requests |",
  "|---|---|---:|---:|---:|---:|---:|",
  ...rows.map((r) => `| ${r.book} | ${r.mode === "clean" ? "normal" : FAULTS[r.mode]} | ${r.ms.toFixed(0)} ms | ${MiB(r.first)} (${((100 * r.first) / r.size).toFixed(0)}%) | ${r.firstReqs} | ${MiB(r.total)} (${((100 * r.total) / r.size).toFixed(0)}%) | ${r.reqs} |`),
  "",
];
console.log(`\n${lines.join("\n")}`);
if (process.env.GITHUB_STEP_SUMMARY) await fs.appendFile(process.env.GITHUB_STEP_SUMMARY, `${lines.join("\n")}\n`);
await browser.close();
server.close();
console.log(failures ? `${failures} failed` : "all passed");
process.exit(failures ? 1 : 0);
