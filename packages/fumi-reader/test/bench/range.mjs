// Large books from a URL: how much is fetched, how long it takes and how
// much memory it takes until the first page is shown, read in parts (HTTP
// range requests) and whole. Chromium via Playwright, after
// scripts/build.sh and test/bench/make_large.py.
//
// Usage: node test/bench/range.mjs [--runs 20] [--latency 0] [--json out.json] [--only name]
//
// - bytes: bytes of the book sent before the first page was shown (the
//   same on every run; requests: how many requests that took).
// - p50 / p95: time from open() to the first page shown (text laid out,
//   comic images decoded, PDF page drawn), over the runs after one warm-up.
//   --latency adds a delay to every response of the book, like a network.
// - peak memory: the highest resident memory of the renderer processes
//   (the page and its workers, WASM included) during an open, sampled every
//   5 ms from /proc (Linux only), as the median over the runs; "+" is the
//   growth over the reader before open().
import http from "node:http";
import fs from "node:fs/promises";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const pkg = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");

const args = process.argv.slice(2);
const opt = (name, def) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : def;
};
const RUNS = Number(opt("runs", 20));
const LATENCY = Number(opt("latency", 0));
const JSON_OUT = opt("json", "");
const ONLY = opt("only", "");

// CJK first: vertical Japanese with ruby, vertical Traditional Chinese,
// right-to-left manga; then PDF and horizontal English for comparison.
const BOOKS = [
  { file: "vertical-ja.epub", label: "EPUB, vertical Japanese (ruby, rtl)" },
  { file: "vertical-zh-hant.epub", label: "EPUB, vertical Traditional Chinese (rtl)" },
  { file: "manga-rtl.cbz", label: "CBZ, right-to-left manga" },
  { file: "pages.pdf", label: "PDF, 200 pages" },
  { file: "horizontal-en.epub", label: "EPUB, horizontal English" },
].filter((b) => !ONLY || b.file.includes(ONLY));

const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip", ".cbz": "application/zip", ".pdf": "application/pdf" };
const large = path.join(pkg, "test/fixtures/large");
const sizes = Object.fromEntries(await Promise.all(BOOKS.map(async (b) => [b.file, (await fs.stat(path.join(large, b.file))).size])));
const cache = new Map();

// Bytes and requests of the book being measured.
let sent = 0;
let requests = 0;
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const file = path.join(pkg, decodeURIComponent(url.pathname));
  if (!file.startsWith(pkg)) return res.writeHead(403).end();
  const isBook = file.startsWith(large);
  try {
    let body = cache.get(file);
    if (!body) {
      body = await fs.readFile(file);
      if (isBook) cache.set(file, body);
    }
    const type = TYPES[path.extname(file)] || "application/octet-stream";
    const headers = { "content-type": type, "accept-ranges": "bytes", "cache-control": isBook ? "no-store" : "max-age=3600" };
    if (isBook && LATENCY) await new Promise((r) => setTimeout(r, LATENCY));
    const m = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range ?? "");
    let part = body;
    if (m) {
      const a = Number(m[1]);
      const b = Math.min(body.length - 1, m[2] ? Number(m[2]) : body.length - 1);
      part = body.subarray(a, b + 1);
      res.writeHead(206, { ...headers, "content-range": `bytes ${a}-${b}/${body.length}` });
    } else {
      res.writeHead(200, headers);
    }
    if (isBook) {
      sent += part.length;
      requests++;
    }
    res.end(part);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

// Resident memory of the browser's renderer processes (Linux).
const browserServer = await chromium.launchServer();
const browserPid = browserServer.process().pid;
const hasProc = process.platform === "linux";
function renderers() {
  if (!hasProc) return [];
  const out = [];
  const children = (pid) => {
    try {
      return readFileSync(`/proc/${pid}/task/${pid}/children`, "utf8").trim().split(/\s+/).filter(Boolean).map(Number);
    } catch {
      return [];
    }
  };
  const walk = (pid) => {
    for (const c of children(pid)) {
      try {
        if (readFileSync(`/proc/${c}/cmdline`, "utf8").includes("--type=renderer")) out.push(c);
      } catch {}
      walk(c);
    }
  };
  walk(browserPid);
  return out;
}
function rss(pids) {
  let kb = 0;
  for (const pid of pids) {
    try {
      kb += Number(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${pid}/status`, "utf8"))?.[1] ?? 0);
    } catch {}
  }
  return kb * 1024;
}

const browser = await chromium.connect(browserServer.wsEndpoint());
const context = await browser.newContext({ viewport: { width: 960, height: 720 } });
const errors = [];

/** One open of `file` in a fresh page; returns bytes, requests, ms and memory. */
async function run(file, partial) {
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(`${file}: ${e.message}`));
  await page.goto(`${base}/test/bench/page.html`);
  await page.evaluate(() => window.ready);
  const pids = renderers();
  const before = rss(pids);
  let peak = before;
  const timer = hasProc ? setInterval(() => (peak = Math.max(peak, rss(pids))), 5) : null;
  sent = 0;
  requests = 0;
  const result = await page.evaluate(([src, partial]) => window.measure(src, partial), [`${base}/test/fixtures/large/${file}`, partial]);
  const bytes = sent;
  const reqs = requests;
  if (timer) clearInterval(timer);
  peak = Math.max(peak, rss(pids));
  await page.close();
  return { ...result, bytes, requests: reqs, peak, grown: peak - before };
}

const quantile = (xs, q) => {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.ceil(q * s.length) - 1)];
};
const median = (xs) => quantile(xs, 0.5);
const MiB = (n) => `${(n / 2 ** 20).toFixed(1)} MiB`;

const results = [];
let failed = false;
for (const book of BOOKS) {
  for (const partial of [true, false]) {
    await run(book.file, partial); // warm-up: the WASM modules are cached after this
    const runs = [];
    for (let i = 0; i < RUNS; i++) runs.push(await run(book.file, partial));
    const ok = runs.every((r) => r.shown && r.partial === partial);
    if (!ok) failed = true;
    const ms = runs.map((r) => r.ms);
    const r = {
      file: book.file,
      label: book.label,
      size: sizes[book.file],
      mode: partial ? "parts" : "whole",
      ok,
      bytes: median(runs.map((x) => x.bytes)),
      requests: median(runs.map((x) => x.requests)),
      p50: median(ms),
      p95: quantile(ms, 0.95),
      peakRss: hasProc ? median(runs.map((x) => x.peak)) : null,
      rssGrowth: hasProc ? median(runs.map((x) => x.grown)) : null,
      runs: RUNS,
      latency: LATENCY,
    };
    results.push(r);
    console.error(`${r.ok ? "ok  " : "FAIL"} ${r.file} ${r.mode}: ${MiB(r.bytes)} in ${r.requests} requests, p50 ${r.p50.toFixed(1)} ms, p95 ${r.p95.toFixed(1)} ms${hasProc ? `, peak ${MiB(r.peakRss)} (+${MiB(r.rssGrowth)})` : ""}`);
  }
}

const lines = [
  `### Large books from a URL (${RUNS} runs after a warm-up, ${LATENCY} ms added latency, Chromium ${browser.version()})`,
  "",
  "| Book | Size | Read | Fetched before the first page | Requests | p50 | p95 | Peak memory |",
  "|---|---:|---|---:|---:|---:|---:|---:|",
  ...results.map((r) => `| ${r.label} | ${MiB(r.size)} | ${r.mode} | ${MiB(r.bytes)} (${((100 * r.bytes) / r.size).toFixed(1)}%) | ${r.requests} | ${r.p50.toFixed(1)} ms | ${r.p95.toFixed(1)} ms | ${r.peakRss === null ? "—" : `${MiB(r.peakRss)} (+${MiB(r.rssGrowth)})`} |`),
  "",
];
console.log(lines.join("\n"));
if (process.env.GITHUB_STEP_SUMMARY) await fs.appendFile(process.env.GITHUB_STEP_SUMMARY, `${lines.join("\n")}\n`);
if (JSON_OUT) await fs.writeFile(JSON_OUT, `${JSON.stringify({ chromium: browser.version(), platform: process.platform, results }, null, 2)}\n`);
if (errors.length) {
  console.error(errors.join("\n"));
  failed = true;
}
await browser.close();
await browserServer.close();
server.close();
process.exit(failed ? 1 : 0);
