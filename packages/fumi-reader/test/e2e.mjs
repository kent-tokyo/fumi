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

const TYPES = { ".cbz": "application/zip", ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip", ".zip": "application/zip", ".txt": "text/plain" };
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

async function open(file, { keepStorage = false } = {}) {
  await page.goto(`${base}/demo/index.html`);
  if (!keepStorage) await page.evaluate(() => localStorage.clear());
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

// 5. Right-to-left manga CBZ: spreads, cover alone, landscape page alone.
const paged = () => page.evaluate(() => {
  const r = document.querySelector("fumi-reader");
  const box = r.shadowRoot.querySelector(".spread");
  const shown = [...box.children].filter((e) => !e.classList.contains("pending"));
  return {
    loc: r.location,
    status: r.shadowRoot.querySelector(".status").textContent,
    kinds: shown.map((e) => e.tagName),
    xs: shown.map((e) => Math.round(e.getBoundingClientRect().left)),
    sizes: shown.map((e) => [Math.round(e.getBoundingClientRect().width), Math.round(e.getBoundingClientRect().height)]),
    loaded: shown.every((e) => e.tagName !== "IMG" || (e.complete && e.naturalWidth > 0)),
    fxl: shown.filter((e) => e.tagName === "DIV").map((e) => {
      const img = e.querySelector("iframe").contentDocument?.images[0];
      return !!img && img.complete && img.naturalWidth > 0;
    }),
  };
});
const setAttr = (name, value) => page.evaluate(([n, v]) => {
  const r = document.querySelector("fumi-reader");
  return new Promise((res) => {
    r.addEventListener("fumi-relocate", () => res(), { once: true });
    v === null ? r.removeAttribute(n) : r.setAttribute(n, v);
  });
}, [name, value]);
{
  const { meta, ms } = await open("manga.cbz");
  check("cbz opens", meta.format === "comic" && meta.title === "Neko #1" && meta.author === "fumi", `${ms} ms`);
  check("cbz is rtl and fixed", meta.direction === "rtl" && meta.fixedLayout && meta.sections.length === 10);
  check("natural page order", meta.sections[1].path === "neko/p2.png" && meta.sections[9].path === "neko/p10.png");
  let f = await paged();
  check("cover alone", JSON.stringify(f.loc.shown) === "[0]" && f.loaded, JSON.stringify(f));
  if (shots) await page.screenshot({ path: `${shots}/manga-cover.png` });
  const p = relocated();
  await page.keyboard.press("ArrowLeft");
  await p;
  f = await paged();
  check("ArrowLeft opens the 2-3 spread", JSON.stringify(f.loc.shown) === "[1,2]" && f.loaded, JSON.stringify(f.loc));
  check("first page on the right in rtl", f.xs[0] > f.xs[1], JSON.stringify(f.xs));
  check("status shows the pair", f.status === "2–3 / 10", f.status);
  if (shots) await page.screenshot({ path: `${shots}/manga-spread.png` });
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 5 }));
  f = await paged();
  check("landscape page alone", JSON.stringify(f.loc.shown) === "[5]", JSON.stringify(f.loc));
  check("spreads", f.loc.spreads === 6, `${f.loc.spreads}`);
  await setAttr("spread", "single");
  f = await paged();
  check("single mode keeps the page", f.loc.spreads === 10 && JSON.stringify(f.loc.shown) === "[5]", JSON.stringify(f.loc));
  await setAttr("spread", null);
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await setAttr("direction", "ltr");
  f = await paged();
  check("direction override flips the spread", f.xs[0] < f.xs[1], JSON.stringify(f.xs));
}

// 6. Fixed-layout EPUB with page-spread properties.
{
  const { meta } = await open("fxl.epub");
  check("fxl epub", meta.fixedLayout && meta.direction === "rtl" && JSON.stringify(meta.slots) === "[1,2,1,2,1]");
  let f = await paged();
  check("fxl cover alone", JSON.stringify(f.loc.shown) === "[0]" && f.fxl.every(Boolean), JSON.stringify(f));
  await page.evaluate(() => document.querySelector("fumi-reader").next());
  f = await paged();
  check("fxl spread", JSON.stringify(f.loc.shown) === "[1,2]" && f.fxl.length === 2 && f.fxl.every(Boolean), JSON.stringify(f));
  check("fxl pages scaled to fit", f.sizes.every(([w, h]) => h <= 640 && Math.abs(w / h - 0.75) < 0.02), JSON.stringify(f.sizes));
  check("fxl right page first", f.xs[0] > f.xs[1], JSON.stringify(f.xs));
  if (shots) await page.screenshot({ path: `${shots}/fxl-spread.png` });
  await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[0].href);
  f = await paged();
  check("fxl toc jump", f.loc.shown.includes(2), JSON.stringify(f.loc));
}

// 7. A folder of loose images.
{
  await page.goto(`${base}/demo/index.html`);
  const meta = await page.evaluate(async () => {
    const make = async (name, w, h) => {
      const c = new OffscreenCanvas(w, h);
      c.getContext("2d").fillRect(0, 0, w, h);
      return new File([await c.convertToBlob({ type: "image/png" })], name, { type: "image/png" });
    };
    const files = [await make("p10.png", 30, 40), await make("p2.png", 30, 40), await make("p1.png", 30, 40), new File(["x"], "notes.txt")];
    const r = document.querySelector("fumi-reader");
    r.setAttribute("spread", "single");
    await r.open(files);
    return r.book;
  });
  check("folder of images", meta.format === "images" && meta.sections.map((s) => s.path).join() === "p1.png,p2.png,p10.png", JSON.stringify(meta.sections));
  const f = await paged();
  check("folder page shown", f.loaded && f.kinds[0] === "IMG");
}

// 8. Reading position: saved, restored, stable across font size changes.
const reader = (fn, arg) => page.evaluate(fn, arg);
const settle = () => page.waitForTimeout(600);
{
  const { meta } = await open("horizontal.epub");
  check("book id", /^[0-9a-f]{16}$/.test(meta.id), meta.id);
  for (let i = 0; i < 3; i++) await reader(() => document.querySelector("fumi-reader").next());
  await settle();
  const saved = await reader((id) => JSON.parse(localStorage.getItem(`fumi:${id}`)), meta.id);
  check("position saved", saved?.position?.section === 0 && Array.isArray(saved.position.anchor), JSON.stringify(saved?.position));
  const { meta: again } = await open("horizontal.epub", { keepStorage: true });
  let loc = await reader(() => document.querySelector("fumi-reader").location);
  check("position restored", again.id === meta.id && loc.page === 3, JSON.stringify(loc));

  // The first character on screen stays on screen when the font grows.
  const visible = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    const pos = r.position;
    return { pos, page: r.location.page };
  });
  const before = await visible();
  await reader(() => {
    const r = document.querySelector("fumi-reader");
    return new Promise((res) => {
      r.addEventListener("fumi-relocate", res, { once: true });
      r.setAttribute("font-size", "150%");
    });
  });
  const stillVisible = await reader((pos) => {
    const r = document.querySelector("fumi-reader");
    const frame = r.shadowRoot.querySelector("iframe");
    const doc = frame.contentDocument;
    let node = doc.body;
    for (const i of pos.anchor) node = node.childNodes[i];
    const range = doc.createRange();
    range.setStart(node, pos.offset);
    range.setEnd(node, pos.offset + 1);
    const rect = range.getClientRects()[0];
    return { left: rect.left, width: frame.clientWidth, page: r.location.page, pages: r.location.pages };
  }, before.pos);
  check("anchor survives font size change", stillVisible.left >= 0 && stillVisible.left < stillVisible.width && stillVisible.page !== before.page, JSON.stringify(stillVisible));

  // Bookmarks.
  const bm = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const events = [];
    r.addEventListener("fumi-bookmarks", (e) => events.push(e.detail.length));
    const b = await r.addBookmark("note");
    const again = await r.addBookmark();
    return { b, same: again.id === b.id, here: !!r.bookmarkHere(), events, count: r.bookmarks.length };
  });
  check("bookmark added", bm.count === 1 && bm.same && bm.here && bm.b.label.length > 5 && bm.b.note === "note", JSON.stringify(bm));
  check("fumi-bookmarks event", JSON.stringify(bm.events) === "[1]", JSON.stringify(bm.events));
  const moved = await reader(async (b) => {
    const r = document.querySelector("fumi-reader");
    await r.next();
    const away = r.bookmarkHere();
    await r.goTo(b.position);
    return { away, back: r.bookmarkHere()?.id === b.id };
  }, bm.b);
  check("goTo(bookmark.position)", moved.away === null && moved.back, JSON.stringify(moved));
  await open("horizontal.epub", { keepStorage: true });
  const kept = await reader(() => document.querySelector("fumi-reader").bookmarks.length);
  check("bookmarks persist", kept === 1, `${kept}`);
  const toggled = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(r.bookmarks[0].position);
    const off = await r.toggleBookmark();
    return { off, n: r.bookmarks.length };
  });
  check("toggleBookmark removes", toggled.off === false && toggled.n === 0, JSON.stringify(toggled));
}

// 9. Comics remember the page; no-persist and custom storage.
{
  await open("manga.cbz");
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 7 }));
  await settle();
  await open("manga.cbz", { keepStorage: true });
  const loc = await reader(() => document.querySelector("fumi-reader").location);
  check("comic page restored", loc.shown.includes(7), JSON.stringify(loc));

  await page.goto(`${base}/demo/index.html`);
  const res = await reader(async (src) => {
    localStorage.clear();
    const r = document.querySelector("fumi-reader");
    r.setAttribute("no-persist", "");
    await r.open(src);
    await r.next();
    await r.addBookmark();
    await new Promise((res) => setTimeout(res, 600));
    const plain = localStorage.length;
    r.removeAttribute("no-persist");
    const calls = [];
    const db = new Map([[`fumi:${r.book.id}`, { position: { section: 1 }, bookmarks: [] }]]);
    r.storage = {
      get: async (k) => (calls.push(`get ${k.slice(0, 5)}`), db.get(k)),
      set: async (k, v) => (calls.push(`set ${v.position.section}`), db.set(k, v)),
    };
    await r.open(src);
    const start = r.location.section;
    await r.next();
    await new Promise((res) => setTimeout(res, 600));
    return { plain, start, calls };
  }, `${base}/test/fixtures/vertical.epub`);
  check("no-persist stores nothing", res.plain === 0, `${res.plain}`);
  check("custom storage", res.start === 1 && res.calls[0] === "get fumi:" && res.calls.at(-1)?.startsWith("set"), JSON.stringify(res));
}

// 10. Vertical text: the anchor also survives a font size change.
{
  await open("neko-sjis.txt");
  await reader(() => document.querySelector("fumi-reader").next());
  const pos = await reader(() => document.querySelector("fumi-reader").position);
  await reader(() => {
    const r = document.querySelector("fumi-reader");
    return new Promise((res) => {
      r.addEventListener("fumi-relocate", res, { once: true });
      r.setAttribute("font-size", "140%");
    });
  });
  const v = await reader((pos) => {
    const r = document.querySelector("fumi-reader");
    const frame = r.shadowRoot.querySelector("iframe");
    const doc = frame.contentDocument;
    let node = doc.body;
    for (const i of pos.anchor) node = node.childNodes[i];
    const range = doc.createRange();
    range.setStart(node, pos.offset);
    range.setEnd(node, pos.offset + 1);
    const rect = range.getClientRects()[0];
    return { top: rect.top, height: frame.clientHeight, loc: r.location };
  }, pos);
  check("vertical anchor survives font size change", Array.isArray(pos.anchor) && v.top >= 0 && v.top < v.height, JSON.stringify({ pos, v }));
}

check("no page errors", errors.length === 0, errors.join(" | "));
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
