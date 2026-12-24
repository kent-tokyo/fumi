// How long the reader takes to do things: opening, turning a chapter,
// searching, laying out again. Chromium via Playwright, after
// scripts/build.sh and test/bench/make_large.py.
//
// Usage: node test/bench/speed.mjs [--runs 7] [--latency 40] [--json out.json] [--only name]
//
// Times are medians, in milliseconds, without the page-turn animation.
// "cold start" opens a small book in a fresh browser context (nothing
// cached) with --latency added to every response, like a network.
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { listen, rangeOf, typeOf } from "../server.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../..");
const args = process.argv.slice(2);
const opt = (name, def) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : def;
};
const RUNS = Number(opt("runs", 7));
const LATENCY = Number(opt("latency", 40));
const ONLY = opt("only", "");

let latency = 0;
const { server, base } = await listen(async (req, res) => {
  const file = path.join(root, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (!file.startsWith(root)) return res.writeHead(403).end();
  try {
    if (latency) await new Promise((r) => setTimeout(r, latency));
    const body = await fs.readFile(file);
    const headers = { "content-type": typeOf(file), "accept-ranges": "bytes", "cache-control": "max-age=3600" };
    const range = rangeOf(req, body.length);
    if (range) {
      res.writeHead(206, { ...headers, "content-range": `bytes ${range[0]}-${range[1]}/${body.length}` });
      res.end(body.subarray(range[0], range[1] + 1));
    } else {
      res.writeHead(200, headers);
      res.end(body);
    }
  } catch {
    res.writeHead(404).end();
  }
});

const LARGE = "/packages/fumi-reader/test/fixtures/large/";
const PDFS = "/crates/fumi-pdf/tests/data/real/";
const browser = await chromium.launch();
const median = (xs) => [...xs].sort((a, b) => a - b)[xs.length >> 1];
/** @type {Record<string, number[]>} */
const times = {};
const add = (name, ms) => (times[name] ??= []).push(ms);
let failed = false;

async function withPage(fn) {
  const context = await browser.newContext({ viewport: { width: 960, height: 720 } });
  const page = await context.newPage();
  page.on("pageerror", (e) => {
    failed = true;
    console.error(e.message);
  });
  await page.goto(`${base}/packages/fumi-reader/test/bench/page.html`);
  await page.evaluate(() => window.ready);
  try {
    return await fn(page);
  } finally {
    await context.close();
  }
}

/** Runs `steps` (in the page) RUNS times, after one round that is thrown away. */
async function measure(name, steps, arg) {
  if (ONLY && !name.includes(ONLY)) return;
  await withPage(async (page) => {
    for (let i = 0; i <= RUNS; i++) {
      const r = await page.evaluate(steps, arg);
      if (i) for (const [k, ms] of Object.entries(r)) add(`${name}: ${k}`, ms);
    }
  });
}

/** Opens a book of bytes and times the things a reader does with it. */
const drive = async ({ url, novel, query, turns }) => {
  const bytes = novel ? new TextEncoder().encode(window.novel()).buffer : await (await fetch(url)).arrayBuffer();
  const r = document.createElement("fumi-reader");
  r.setAttribute("no-persist", "");
  r.setAttribute("animation", "none");
  document.body.replaceChildren(r);
  const frame = () => new Promise((f) => requestAnimationFrame(() => f()));
  const out = {};
  const time = async (name, fn) => {
    const t0 = performance.now();
    const v = await fn();
    out[name] = performance.now() - t0;
    await frame();
    await new Promise((f) => setTimeout(f, 400)); // Reading time, for work done ahead.
    return v;
  };
  // The worker and its WASM module are started by a first, tiny book.
  await r.open(new TextEncoder().encode("題\n著者\n\n本文。"), { format: "text" });
  await time("open", () => r.open(bytes.slice(0)));
  await time("next page", () => r.next());
  if (turns) {
    await r.goTo({ section: 3, page: 0 });
    await time("next chapter", () => r.goTo({ section: 4, page: 0 }));
    // Reading on from the last page, which the next chapter is laid out for.
    await r.goTo({ section: 5, page: "last" });
    await new Promise((f) => setTimeout(f, 800));
    await time("next chapter from the last page", () => r.next());
    await time("previous chapter", () => r.prev());
  }
  if (!r.book.fixedLayout) {
    await time("resize", () => {
      r.style.width = "900px";
      return new Promise((f) => r.addEventListener("fumi-relocate", f, { once: true }));
    });
  }
  if (query) {
    const hits = await time("first search", () => r.search(query));
    await time("next search", () => r.search(query));
    if (!hits.length) throw new Error("no search hits");
    await time("go to hit", () => r.goTo(hits[0]));
  }
  return out;
};

await measure("Aozora text, 1 MB", drive, { novel: true, turns: true, query: "見当" });
await measure("EPUB, vertical Japanese", drive, { url: `${LARGE}vertical-ja.epub`, turns: true, query: "見当" });
await measure("CBZ, 40 pages", drive, { url: `${LARGE}manga-rtl.cbz` });
await measure("PDF, Japanese judgment", drive, { url: `${PDFS}ja-judgment.pdf`, query: "の" });
await measure("PDF, vertical Chinese", drive, { url: `${PDFS}zh-hant-vertical.pdf`, query: "之" });

for (const [name, url] of [["EPUB", `${LARGE}vertical-ja.epub`], ["PDF", `${PDFS}ja-judgment.pdf`]]) {
  const key = `Cold start, ${LATENCY} ms latency: ${name} from a URL`;
  if (ONLY && !key.includes(ONLY)) continue;
  for (let i = 0; i < RUNS; i++) {
    await withPage(async (page) => {
      latency = LATENCY;
      const r = await page.evaluate((src) => window.measure(src, "auto", 0), base + url);
      latency = 0;
      if (!r.shown) failed = true;
      add(key, r.ms);
    });
  }
}

const rows = Object.entries(times).map(([name, xs]) => ({ name, ms: median(xs), min: Math.min(...xs), max: Math.max(...xs) }));
const lines = [
  `### Reader speed (median of ${RUNS} runs, Chromium ${browser.version()})`,
  "",
  "| | Median | Range |",
  "|---|---:|---:|",
  ...rows.map((r) => `| ${r.name} | ${r.ms.toFixed(1)} ms | ${r.min.toFixed(1)}–${r.max.toFixed(1)} |`),
  "",
];
console.log(lines.join("\n"));
if (process.env.GITHUB_STEP_SUMMARY) await fs.appendFile(process.env.GITHUB_STEP_SUMMARY, `${lines.join("\n")}\n`);
if (opt("json", "")) await fs.writeFile(opt("json", ""), `${JSON.stringify(rows, null, 2)}\n`);
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
