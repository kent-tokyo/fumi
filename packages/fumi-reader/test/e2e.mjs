// End-to-end check in a real browser (Chromium via Playwright).
// Usage: node test/e2e.mjs [screenshot-dir]
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const pkg = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const shots = process.argv[2];

const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip", ".zip": "application/zip", ".txt": "text/plain" };
const server = http.createServer(async (req, res) => {
  const file = path.join(pkg, decodeURIComponent(new URL(req.url, "http://x").pathname));
  try {
    const body = await fs.readFile(file);
    res.writeHead(200, { "content-type": TYPES[path.extname(file)] || "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((r) => server.listen(0, r));
const base = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 900, height: 640 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

let failed = 0;
function check(name, cond, info = "") {
  console.log(`${cond ? "ok  " : "FAIL"} ${name}${info ? ` (${info})` : ""}`);
  if (!cond) failed++;
}

async function open(file) {
  await page.goto(`${base}/demo/index.html`);
  const t0 = Date.now();
  const meta = await page.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    await r.open(src);
    r.focus();
    return r.book;
  }, `${base}/test/fixtures/${file}`);
  return { meta, ms: Date.now() - t0 };
}

const frame = () => page.evaluate(() => {
  const r = document.querySelector("fumi-reader");
  const doc = r.shadowRoot.querySelector("iframe").contentDocument;
  return {
    loc: r.location,
    wm: getComputedStyle(doc.body).writingMode,
    rubies: doc.querySelectorAll("ruby rt").length,
    emphasis: doc.querySelectorAll("em.sesame_dot").length,
    imgs: [...doc.images].map((i) => ({ ok: i.complete && i.naturalWidth > 0, src: i.src.slice(0, 5) })),
    bg: getComputedStyle(doc.querySelector(".fig") || doc.body).backgroundImage.slice(0, 9),
    scroll: [doc.scrollingElement.scrollTop, doc.scrollingElement.scrollLeft],
  };
});
const relocated = () => page.evaluate(() => new Promise((r) => {
  document.querySelector("fumi-reader").addEventListener("fumi-relocate", (e) => r(e.detail), { once: true });
  setTimeout(() => r({ timeout: true }), 5000);
}));

// 1. Aozora Bunko Shift_JIS text: vertical, ruby, emphasis, pagination.
{
  const { meta, ms } = await open("neko-sjis.txt");
  check("aozora text opens", meta.title === "吾輩は猫である" && meta.author === "夏目漱石", `${ms} ms`);
  check("aozora is rtl", meta.direction === "rtl");
  check("aozora toc", meta.toc.length === 2 && meta.toc[1].label === "二");
  let f = await frame();
  check("vertical writing", f.wm === "vertical-rl", f.wm);
  check("ruby rendered", f.rubies > 10, `${f.rubies}`);
  check("emphasis dots", f.emphasis > 0);
  check("paginated", f.loc.pages > 1, `${f.loc.pages} pages`);
  if (shots) await page.screenshot({ path: `${shots}/aozora-p1.png` });
  const p = relocated();
  await page.keyboard.press("ArrowLeft"); // rtl: left = next
  const after = await p;
  f = await frame();
  check("ArrowLeft goes forward in rtl", after.page === 1 && f.scroll[0] > 0, JSON.stringify(f.scroll));
  if (shots) await page.screenshot({ path: `${shots}/aozora-p2.png` });
  await page.keyboard.press("ArrowRight");
  check("ArrowRight goes back", (await frame()).loc.page === 0);
  // Jump to the TOC entry in section 2.
  await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[1].href);
  check("toc jump", (await frame()).loc.section === 1);
}

// 2. Aozora ZIP with an inserted image.
{
  const { meta } = await open("neko_ruby.zip");
  check("aozora zip opens", meta.format === "aozora" && meta.sections.length === 2);
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  const f = await frame();
  check("zip image loads", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));
}

// 3. Vertical EPUB with stylesheet, CSS background image and nav.
{
  const { meta, ms } = await open("vertical.epub");
  check("epub opens", meta.title === "縦書きテスト" && meta.direction === "rtl", `${ms} ms`);
  let f = await frame();
  check("epub css vertical", f.wm === "vertical-rl", f.wm);
  check("epub ruby", f.rubies > 0);
  check("epub img", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));
  check("css url() rewritten", f.bg.startsWith("url(\"blo"), f.bg);
  if (shots) await page.screenshot({ path: `${shots}/epub-vertical.png` });
  const last = f.loc.pages;
  for (let i = 0; i < last; i++) {
    const p = relocated();
    await page.evaluate(() => document.querySelector("fumi-reader").next());
    await p;
  }
  f = await frame();
  check("next() crosses into section 2", f.loc.section === 1 && f.loc.page === 0, JSON.stringify(f.loc));
  await page.evaluate(() => document.querySelector("fumi-reader").prev());
  f = await frame();
  check("prev() returns to the last page of section 1", f.loc.section === 0 && f.loc.page === last - 1, JSON.stringify(f.loc));
}

// 4. Horizontal LTR EPUB.
{
  const { meta } = await open("horizontal.epub");
  check("horizontal epub is ltr", meta.direction === "ltr");
  let f = await frame();
  check("horizontal writing", f.wm === "horizontal-tb");
  check("horizontal paginated", f.loc.pages > 1, `${f.loc.pages}`);
  const p = relocated();
  await page.keyboard.press("ArrowRight");
  await p;
  f = await frame();
  check("ArrowRight goes forward in ltr", f.loc.page === 1 && f.scroll[1] > 0, JSON.stringify(f.scroll));
  if (shots) await page.screenshot({ path: `${shots}/epub-horizontal.png` });
}

check("no page errors", errors.length === 0, errors.join(" | "));
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
