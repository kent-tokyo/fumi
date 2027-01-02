// End-to-end check in a real browser (Chromium via Playwright).
// Usage: node test/e2e.mjs [screenshot-dir]
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { serve } from "./server.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const pkg = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const shots = process.argv[2];

// Range requests, logged per file, for books read in parts.
const ranges = [];
const { server, base } = await serve(pkg, { onRange: (r) => ranges.push(r) });

const browser = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });
const page = await browser.newPage({ viewport: { width: 900, height: 640 } });
const errors = [];
// A stand-in for speech synthesis: records what is spoken and "speaks" each
// utterance in a few milliseconds.
await page.addInitScript(() => {
  window.__spoken = [];
  window.__spokenLang = [];
  let current = null;
  window.SpeechSynthesisUtterance = class {
    constructor(text) {
      this.text = text;
    }
  };
  const done = (u) => {
    if (current === u) current = null;
    u.onend?.();
  };
  Object.defineProperty(window, "speechSynthesis", {
    value: {
      speak(u) {
        current = u;
        window.__spoken.push(u.text);
        window.__spokenLang.push(`${u.lang ?? ""}|${u.voice?.lang ?? ""}`);
        setTimeout(() => done(u), 3);
      },
      cancel() {
        if (current) done(current);
      },
      getVoices: () => [
        { name: "en", lang: "en-US", default: true },
        { name: "ja", lang: "ja-JP" },
        { name: "zh", lang: "zh-CN" },
      ],
    },
  });
});
page.on("pageerror", (e) => errors.push(e.message));
let pdfModuleRequests = 0;
let archiveModuleRequests = 0;
page.on("request", (r) => r.url().endsWith("fumi_archive_wasm_bg.wasm") && archiveModuleRequests++);
page.on("request", (r) => r.url().includes("fumi_pdf_wasm") && pdfModuleRequests++);
page.on("console", (m) => m.type() === "error" && errors.push(m.text() + (process.env.DEBUG ? ` @${m.location().url} [after: ${lastCheck}]` : "")));

let failed = 0;
let lastCheck = "";
function check(name, cond, info = "") {
  lastCheck = name;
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
  const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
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
  const back = relocated();
  await page.keyboard.press("ArrowRight");
  await back;
  check("ArrowRight goes back", (await frame()).loc.page === 0);
  // Jump to the TOC entry in section 2.
  await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[1].href);
  check("toc jump", (await frame()).loc.section === 1);
}

// 2. Aozora ZIP with an inserted image.
{
  const { meta } = await open("neko_ruby.zip");
  check("aozora zip opens", meta.format === "aozora" && meta.sections.length === 2);
  check("aozora colophon metadata", meta.colophon === "底本：テスト", JSON.stringify(meta.colophon));
  const hits = await page.evaluate(() => document.querySelector("fumi-reader").search("底本"));
  check("aozora colophon searchable", hits.length === 1 && hits[0].section === 1, JSON.stringify(hits));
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
      const img = e.querySelector("iframe:not(.back, .kept)").contentDocument?.images[0];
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

// 5b. CBR (RAR 5) and CB7 (7z): repacked by the archive module, then read
// like the CBZ.
{
  check("archive module not fetched for CBZ", archiveModuleRequests === 0);
  for (const file of ["manga.cbr", "manga.cb7"]) {
    const { meta, ms } = await open(file);
    check(`${file} opens`, meta.format === "comic" && meta.title === "Neko #1" && meta.direction === "rtl", `${ms} ms`);
    check(`${file} pages in order`, meta.sections.length === 10 && meta.sections[1].path === "neko/p2.png" && meta.slots[5] === 3, JSON.stringify(meta.slots));
    const f = await paged();
    check(`${file} cover shows`, JSON.stringify(f.loc.shown) === "[0]" && f.loaded, JSON.stringify(f));
  }
  check("archive module fetched for CBR / CB7", archiveModuleRequests > 0);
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
    const frame = r.shadowRoot.querySelector("iframe:not(.back, .kept)");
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
    const frame = r.shadowRoot.querySelector("iframe:not(.back, .kept)");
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

// 11. Full-text search: ruby excluded, case/width folded, jump + highlight.
{
  await open("neko-sjis.txt");
  const r1 = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const cat = await r.search("猫");
    const ruby = await r.search("わがはい");
    return { n: cat.length, first: cat[0], last: cat.at(-1), ruby: ruby.length };
  });
  check("search finds matches", r1.n > 10 && r1.first.match === "猫" && r1.first.before.length > 0, JSON.stringify(r1.first));
  check("ruby readings are not searched", r1.ruby === 0);
  const jumped = await reader(async (hit) => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(hit);
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    const hl = win.CSS.highlights.get("fumi-search");
    // The highlighted range for this hit must be on screen.
    const ranges = [...hl];
    const visible = ranges.some((rg) => {
      const b = rg.getClientRects()[0];
      return b && b.top >= 0 && b.bottom <= win.innerHeight && b.left >= 0 && b.right <= win.innerWidth;
    });
    return { section: r.location.section, ranges: ranges.length, visible };
  }, r1.last);
  check("goTo(result) shows and highlights it", jumped.section === r1.last.section && jumped.ranges > 0 && jumped.visible, JSON.stringify(jumped));
  await open("horizontal.epub");
  const fold = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    return [(await r.search("QUICK")).length, (await r.search("ｑｕｉｃｋ")).length, (await r.search("quick", { limit: 5 })).length];
  });
  check("case and width folding", fold[0] > 50 && fold[0] === fold[1] && fold[2] === 5, JSON.stringify(fold));
}

// 12. Built-in controls: toolbar, contents, search panel, settings, slider.
{
  await open("vertical.epub");
  const ui = (fn, arg) => page.evaluate(fn, arg);
  await ui(() => document.querySelector("fumi-reader").setAttribute("controls", ""));
  // Tap the middle of the page.
  const box = await page.locator("fumi-reader").boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  let open1 = await ui(() => document.querySelector("fumi-reader").hasAttribute("data-ui-open"));
  check("center tap shows the toolbar", open1);
  if (shots) await page.screenshot({ path: `${shots}/ui-toolbar.png` });
  await page.keyboard.press("t");
  const toc = await ui(() => {
    const root = document.querySelector("fumi-reader").shadowRoot;
    return { hidden: root.querySelector(".panel").hidden, items: [...root.querySelectorAll(".toc button")].map((b) => b.textContent) };
  });
  check("t opens the contents panel", !toc.hidden && toc.items.length === 2, JSON.stringify(toc));
  if (shots) await page.screenshot({ path: `${shots}/ui-toc.png` });
  await page.locator("fumi-reader .toc button >> nth=1").click();
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.section === 1, null, { timeout: 5000 }).catch(() => {});
  let loc = await ui(() => document.querySelector("fumi-reader").location);
  check("contents entry jumps", loc.section === 1, JSON.stringify(loc));
  await page.keyboard.press("/");
  await page.keyboard.type("吾輩");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".results li").length > 0);
  const res = await ui(() => {
    const root = document.querySelector("fumi-reader").shadowRoot;
    return { count: root.querySelector(".count").textContent, first: root.querySelector(".results li")?.textContent };
  });
  check("search panel lists results", /results/.test(res.count) && res.first.includes("吾輩"), JSON.stringify(res));
  if (shots) await page.screenshot({ path: `${shots}/ui-search.png` });
  await page.locator("fumi-reader .results button >> nth=0").click();
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.section === 0, null, { timeout: 5000 }).catch(() => {});
  loc = await ui(() => document.querySelector("fumi-reader").location);
  check("search result jumps", loc.section === 0, JSON.stringify(loc));
  // Settings.
  await ui(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".panel").hidden = true);
  await page.locator('fumi-reader [data-act="settings"]').click();
  await page.locator('fumi-reader [data-size="1"]').click();
  await page.locator('fumi-reader select[data-attr="theme"]').selectOption("dark");
  await page.waitForTimeout(300);
  const st = await ui(() => {
    const r = document.querySelector("fumi-reader");
    const body = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body;
    return { size: r.getAttribute("font-size"), theme: r.getAttribute("theme"), color: getComputedStyle(body).color, bg: getComputedStyle(r).backgroundColor };
  });
  check("settings change size and theme", st.size === "110%" && st.theme === "dark" && st.color === "rgb(214, 214, 214)" && st.bg === "rgb(22, 23, 26)", JSON.stringify(st));
  if (shots) await page.screenshot({ path: `${shots}/ui-dark.png` });
  // Theme changes recolour in place: same page, same page count.
  const before = await ui(() => document.querySelector("fumi-reader").location);
  const themed = await ui(async () => {
    const r = document.querySelector("fumi-reader");
    const body = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body;
    r.setAttribute("theme", "sepia");
    await new Promise((res) => requestAnimationFrame(res));
    return { color: getComputedStyle(body).color, loc: r.location };
  });
  check("theme change keeps the page", themed.color === "rgb(75, 59, 42)" && JSON.stringify(themed.loc) === JSON.stringify(before), JSON.stringify({ themed, before }));
  // "auto" follows the system colour scheme, live.
  const auto = async (scheme) => {
    await page.emulateMedia({ colorScheme: scheme });
    return ui(async () => {
      const r = document.querySelector("fumi-reader");
      r.setAttribute("theme", "auto");
      await new Promise((res) => requestAnimationFrame(res));
      const body = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body;
      return { resolved: r.resolvedTheme, data: r.dataset.theme, color: getComputedStyle(body).color, bg: getComputedStyle(r).backgroundColor };
    });
  };
  let a = await auto("dark");
  check("auto theme follows dark system", a.resolved === "dark" && a.data === "dark" && a.color === "rgb(214, 214, 214)" && a.bg === "rgb(22, 23, 26)", JSON.stringify(a));
  a = await auto("light");
  check("auto theme follows light system", a.resolved === "light" && a.bg === "rgb(255, 255, 255)" && a.color !== "rgb(214, 214, 214)", JSON.stringify(a));
  await page.emulateMedia({ colorScheme: null });
  await ui(() => document.querySelector("fumi-reader").setAttribute("theme", "dark"));
  // Slider to the end.
  await ui(() => {
    const s = document.querySelector("fumi-reader").shadowRoot.querySelector(".slider");
    s.value = "1000";
    s.dispatchEvent(new Event("change"));
  });
  await page.waitForTimeout(300);
  loc = await ui(() => ({ ...document.querySelector("fumi-reader").location, p: document.querySelector("fumi-reader").progress }));
  check("slider goes to the end", loc.section === 1 && loc.page === loc.pages - 1 && loc.p === 1, JSON.stringify(loc));
  await page.keyboard.press("Escape");
  open1 = await ui(() => document.querySelector("fumi-reader").hasAttribute("data-ui-open"));
  check("Escape hides the toolbar", !open1);
}

// 9. Page-turn animation and read-aloud.
{
  await open("horizontal.epub");
  const animated = () => reader(async () => {
    const r = document.querySelector("fumi-reader");
    let n = 0;
    const orig = Element.prototype.animate;
    Element.prototype.animate = function (...a) {
      n++;
      return orig.apply(this, a);
    };
    await r.next();
    Element.prototype.animate = orig;
    return { n, page: r.location.page };
  });
  let a = await animated();
  check("page turn slides", a.n === 2 && a.page === 1, JSON.stringify(a));
  await reader(() => document.querySelector("fumi-reader").setAttribute("animation", "none"));
  a = await animated();
  check("animation=none turns at once", a.n === 0 && a.page === 2, JSON.stringify(a));

  await open("neko-sjis.txt");
  const events = await reader(() => {
    const r = document.querySelector("fumi-reader");
    window.__speechEvents = [];
    r.addEventListener("fumi-speech", (e) => window.__speechEvents.push(e.detail.speaking));
    r.speak();
    return r.canSpeak;
  });
  await page.waitForFunction(() => window.__spoken.length > 5, null, { timeout: 5000 }).catch(() => {});
  let sp = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    return { speaking: r.speaking, spoken: window.__spoken.slice(0, 6), hl: win.CSS.highlights.has("fumi-speech") };
  });
  check("read aloud starts", events && sp.speaking && sp.hl, JSON.stringify(sp));
  check("ruby read by its reading", sp.spoken.some((t) => t === "わがはいは猫である。") && !sp.spoken.some((t) => t.includes("吾輩")), JSON.stringify(sp.spoken));
  check("sentences split", sp.spoken.includes("名前はまだ無い。"), JSON.stringify(sp.spoken));
  const langs = await page.evaluate(() => window.__spokenLang.slice(0, 3));
  check("read aloud in the book's language and voice", langs.length > 0 && langs.every((l) => l === "ja|ja-JP"), JSON.stringify(langs));
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.page > 0, null, { timeout: 5000 }).catch(() => {});
  check("reading turns pages", (await reader(() => document.querySelector("fumi-reader").location.page)) > 0);
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.section === 1, null, { timeout: 15000 }).catch(() => {});
  sp = await reader(() => ({ loc: document.querySelector("fumi-reader").location, speaking: document.querySelector("fumi-reader").speaking }));
  check("reading continues into the next section", sp.loc.section === 1 && sp.speaking, JSON.stringify(sp));
  sp = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const before = r.location.page;
    await r.prev();
    await new Promise((res) => setTimeout(res, 50));
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    return { speaking: r.speaking, hl: win.CSS.highlights.has("fumi-speech"), events: window.__speechEvents, moved: r.location.page !== before };
  });
  check("turning by hand stops reading", !sp.speaking && !sp.hl && sp.moved && JSON.stringify(sp.events) === "[true,false]", JSON.stringify(sp));
  // Starts where the reader is.
  const from = await reader(async () => {
    window.__spoken = [];
    const r = document.querySelector("fumi-reader");
    r.speak();
    await new Promise((res) => setTimeout(res, 30));
    r.stopSpeaking();
    return { first: window.__spoken[0], page: r.location.page };
  });
  check("reading starts on the current page", typeof from.first === "string" && from.first.length > 0 && !from.first.includes("吾輩"), JSON.stringify(from));
}

// 10. PDF (rendered by harumi in its own WASM module, loaded on demand).
{
  check("PDF module not loaded for other books", pdfModuleRequests === 0, `${pdfModuleRequests}`);
  const { meta, ms } = await open("sample.pdf");
  check("pdf opens", meta.format === "pdf" && meta.title === "Sample" && meta.author === "fumi" && meta.sections.length === 3, `${ms} ms`);
  check("pdf module loaded on demand", pdfModuleRequests > 0);
  check("pdf outline", meta.toc.length === 2 && meta.toc[0].label === "Part one" && meta.toc[0].children[0].href === "page-2", JSON.stringify(meta.toc));
  const pdfView = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    const pages = [...r.shadowRoot.querySelectorAll(".spread > .pdf-page:not(.pending)")];
    return {
      loc: r.location,
      pages: pages.map((p) => {
        const c = p.querySelector("canvas");
        const px = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
        let dark = 0;
        for (let i = 0; i < px.length; i += 4) if (px[i] < 100) dark++;
        const b = p.getBoundingClientRect();
        return { w: b.width, h: b.height, cw: c.width, dark, hits: p.querySelectorAll(".hit").length };
      }),
    };
  });
  let v = await pdfView();
  check("pdf page painted", v.pages.length === 1 && v.pages[0].dark > 100 && Math.abs(v.pages[0].w / v.pages[0].h - 400 / 600) < 0.02, JSON.stringify(v));
  check("pdf rendered at device resolution", v.pages[0].cw >= Math.floor(v.pages[0].w) - 1, JSON.stringify(v.pages));
  if (shots) await page.screenshot({ path: `${shots}/pdf.png` });
  await reader(() => document.querySelector("fumi-reader").next());
  v = await pdfView();
  check("pdf next page", JSON.stringify(v.loc.shown) === "[1]", JSON.stringify(v.loc));
  await reader(() => document.querySelector("fumi-reader").goTo("page-3"));
  v = await pdfView();
  check("pdf outline jump, landscape page alone", JSON.stringify(v.loc.shown) === "[2]" && v.pages[0].w > v.pages[0].h, JSON.stringify(v));
  const hits = await reader(() => document.querySelector("fumi-reader").search("CAT"));
  check("pdf search", hits.length === 2 && hits[1].section === 1 && hits[1].match === "cat", JSON.stringify(hits));
  await reader((h) => document.querySelector("fumi-reader").goTo(h), hits[0]);
  v = await pdfView();
  check("pdf search jump highlights", JSON.stringify(v.loc.shown) === "[0]" && v.pages[0].hits === 1, JSON.stringify(v));
  await reader(() => document.querySelector("fumi-reader").clearSearch());
  v = await pdfView();
  check("pdf highlight cleared", v.pages[0].hits === 0);
  // Themes recolour PDF pages with CSS (no re-render), unless pdf-colors="original".
  const pdfTheme = (attrs) => reader((attrs) => {
    const r = document.querySelector("fumi-reader");
    for (const [k, v] of Object.entries(attrs)) v === null ? r.removeAttribute(k) : r.setAttribute(k, v);
    const wrap = r.shadowRoot.querySelector(".spread > .pdf-page:not(.pending)");
    const c = wrap.querySelector("canvas");
    return { filter: getComputedStyle(c).filter, blend: getComputedStyle(c).mixBlendMode, bg: getComputedStyle(wrap).backgroundColor };
  }, attrs);
  let t = await pdfTheme({ theme: "dark" });
  check("pdf dark theme inverts the page", t.filter.includes("invert") && t.bg === "rgb(0, 0, 0)", JSON.stringify(t));
  if (shots) await page.screenshot({ path: `${shots}/pdf-dark.png` });
  t = await pdfTheme({ theme: "sepia" });
  check("pdf sepia theme tints the paper", t.filter === "none" && t.blend === "multiply" && t.bg === "rgb(244, 236, 216)", JSON.stringify(t));
  t = await pdfTheme({ theme: "dark", "pdf-colors": "original" });
  check("pdf-colors=original keeps the page", t.filter === "none" && t.bg === "rgb(255, 255, 255)", JSON.stringify(t));
  await pdfTheme({ theme: null, "pdf-colors": null });
}

// 10b. PDF text: selection, copy, highlights, notes and links.
{
  await open("links.pdf");
  // Page-fraction point to page coordinates.
  const at = (fx, fy) => reader(([fx, fy]) => {
    const wrap = document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending)");
    const b = wrap.getBoundingClientRect();
    return { x: b.left + fx * b.width, y: b.top + fy * b.height };
  }, [fx, fy]);
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".pdf-page .sr"), null, { timeout: 5000 }).catch(() => {});
  const layer = await reader(() => {
    const wrap = document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending)");
    return {
      text: wrap.querySelector(".sr")?.textContent,
      role: wrap.getAttribute("role"),
      links: [...wrap.querySelectorAll("a.link")].map((a) => ({ href: a.getAttribute("href"), target: a.target, rel: a.rel })),
    };
  });
  check("pdf page text for screen readers", layer.text === "Read the cat book\nNext page" && layer.role === "group", JSON.stringify(layer));
  check(
    "pdf links: web and in-document, no scripts",
    layer.links.length === 2 && layer.links[0].href === "https://example.com/cats" && layer.links[0].rel.includes("noopener") && layer.links[1].href === "#page-2",
    JSON.stringify(layer.links),
  );
  // Drag across the first line (glyphs are 20 pt boxes from x = 50 pt).
  const sel = page.evaluate(() => new Promise((res) => {
    document.querySelector("fumi-reader").addEventListener("fumi-selection", (e) => res(e.detail), { once: true });
    setTimeout(() => res(null), 3000);
  }));
  let a = await at(0.13, 0.155);
  let b = await at(0.31, 0.155);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move(b.x, b.y, { steps: 6 });
  await page.mouse.up();
  const detail = await sel;
  let state = await reader(() => {
    const r = document.querySelector("fumi-reader");
    return { sel: r.selection, boxes: r.shadowRoot.querySelectorAll(".pdf-page .sel").length, shown: r.location.shown, menu: !r.shadowRoot.querySelector(".selmenu")?.hidden };
  });
  check("pdf drag selects text", detail?.text === "Read the" && state.sel?.text === "Read the" && state.boxes === 1 && detail.rect.width > 50, JSON.stringify({ detail, state }));
  check("pdf selection does not turn the page", JSON.stringify(state.shown) === "[0]" && state.menu, JSON.stringify(state));
  const copied = await reader(() => {
    const data = new DataTransfer();
    const e = new ClipboardEvent("copy", { clipboardData: data, bubbles: true, cancelable: true });
    document.querySelector("fumi-reader").dispatchEvent(e);
    return { text: data.getData("text/plain"), prevented: e.defaultPrevented };
  });
  check("pdf copy", copied.text === "Read the" && copied.prevented, JSON.stringify(copied));
  const h = await reader(() => document.querySelector("fumi-reader").addHighlight({ color: "green" }));
  state = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const marks = [...r.shadowRoot.querySelectorAll(".pdf-page .mark")];
    return { sel: r.selection, marks: marks.length, bg: marks[0] && getComputedStyle(marks[0]).backgroundColor, saved: r.highlights.length };
  });
  check("pdf highlight", h?.text === "Read the" && h.section === 0 && h.start.offset === 0 && h.end.offset === 8 && state.marks === 1 && /98, 214, 120/.test(state.bg) && !state.sel, JSON.stringify({ h, state }));
  const clicked = page.evaluate(() => new Promise((res) => {
    document.querySelector("fumi-reader").addEventListener("fumi-highlight-click", (e) => res(e.detail.highlight.id), { once: true });
    setTimeout(() => res(null), 3000);
  }));
  a = await at(0.2, 0.155);
  await page.mouse.click(a.x, a.y);
  check("click on a pdf highlight opens it", (await clicked) === h.id);
  await reader((id) => document.querySelector("fumi-reader").updateHighlight(id, { note: "a note" }), h.id);
  check("pdf highlight with a note is marked", await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".pdf-page .mark.noted").length === 1));
  // Highlights are saved with the book and painted again when it is reopened.
  await open("links.pdf", { keepStorage: true });
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".pdf-page .mark").length === 1, null, { timeout: 5000 }).catch(() => {});
  state = await reader(() => ({ n: document.querySelector("fumi-reader").highlights.length, marks: document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".pdf-page .mark").length }));
  check("pdf highlights are restored", state.n === 1 && state.marks === 1, JSON.stringify(state));
  // Double-click selects a word (and does not zoom).
  a = await at(0.37, 0.155);
  await page.mouse.dblclick(a.x, a.y);
  await page.waitForTimeout(100);
  state = await reader(() => ({ sel: document.querySelector("fumi-reader").selection?.text, zoom: document.querySelector("fumi-reader").zoom }));
  check("pdf double-click selects a word", state.sel === "cat" && state.zoom === 1, JSON.stringify(state));
  // Holding a finger on a word selects it.
  state = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    r.clearSelection();
    const wrap = r.shadowRoot.querySelector(".spread > .pdf-page:not(.pending)");
    const box = wrap.getBoundingClientRect();
    const opts = { pointerId: 7, pointerType: "touch", isPrimary: true, bubbles: true, composed: true, clientX: box.left + 0.29 * box.width, clientY: box.top + 0.155 * box.height };
    wrap.querySelector("canvas").dispatchEvent(new PointerEvent("pointerdown", opts));
    await new Promise((res) => setTimeout(res, 600));
    wrap.dispatchEvent(new PointerEvent("pointerup", opts));
    return { sel: r.selection?.text, shown: r.location.shown };
  });
  check("pdf long press selects a word", state.sel === "the" && JSON.stringify(state.shown) === "[0]", JSON.stringify(state));
  // A click elsewhere clears the selection without turning the page.
  a = await at(0.5, 0.8);
  await page.mouse.click(a.x, a.y);
  await page.waitForTimeout(100);
  state = await reader(() => ({ sel: document.querySelector("fumi-reader").selection, shown: document.querySelector("fumi-reader").location.shown }));
  check("pdf click clears the selection", state.sel === null && JSON.stringify(state.shown) === "[0]", JSON.stringify(state));
  // An in-document link goes to its page.
  await page.locator('fumi-reader a.link[href="#page-2"]').click();
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.shown?.[0] === 1, null, { timeout: 5000 }).catch(() => {});
  check("pdf link to a page", JSON.stringify(await reader(() => document.querySelector("fumi-reader").location.shown)) === "[1]");
  if (shots) await page.screenshot({ path: `${shots}/pdf-text.png` });
}

// 10c. Fonts a PDF needs are fetched before its pages are drawn.
{
  await page.goto(`${base}/demo/index.html`);
  const r = await reader(async ([src, font]) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    let missing = 0;
    r.addEventListener("fumi-missing-fonts", () => missing++);
    r.pdfFonts = { sans: font };
    await r.open(src);
    const c = r.shadowRoot.querySelector(".spread > .pdf-page:not(.pending) canvas");
    const px = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let dark = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i] < 100) dark++;
    return { missing, dark };
  }, [`${base}/test/fixtures/sample.pdf`, `${base}/test/fixtures/box.ttf`]);
  check("pdf fonts fetched before the first draw", r.missing === 0 && r.dark > 9000, JSON.stringify(r));
}

// 11. PDF text in fonts the file does not embed: reported, then drawn with a
// font fetched on demand.
{
  const darkPixels = () => reader(() => {
    const c = document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending) canvas");
    const px = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let dark = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i] < 100) dark++;
    return dark;
  });
  await page.goto(`${base}/demo/index.html`);
  const missing = await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    const got = new Promise((res) => {
      r.addEventListener("fumi-missing-fonts", (e) => res(e.detail.families), { once: true });
      setTimeout(() => res(null), 5000);
    });
    await r.open(src);
    return got;
  }, `${base}/test/fixtures/sample.pdf`);
  check("missing PDF fonts reported", JSON.stringify(missing) === '["sans"]', JSON.stringify(missing));
  const before = await darkPixels();
  let fontRequests = 0;
  page.on("request", (r) => r.url().endsWith("box.ttf") && fontRequests++);
  // Setting a font redraws the shown page with it.
  await reader((url) => {
    document.querySelector("fumi-reader").pdfFonts = { gothic: url };
  }, `${base}/test/fixtures/box.ttf`);
  await page.waitForFunction((n) => {
    const c = document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending) canvas");
    const px = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let dark = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i] < 100) dark++;
    return dark > n + 500;
  }, before, { timeout: 5000 }).catch(() => {});
  const after = await darkPixels();
  check("PDF text drawn with a stand-in font", after > before + 500 && fontRequests === 1, `${before} → ${after}, ${fontRequests} request(s)`);
}

// 11b. Chinese, Korean and Japanese PDF text in CID fonts the file does not
// embed, without /ToUnicode (harumi #181-#184): each script reports its own
// font family, its text is found, and with only the Japanese fonts set it
// is drawn with them, vertical CMaps down the page.
{
  await page.goto(`${base}/demo/index.html`);
  // Bounding box of a page's dark pixels (null while it is not drawn).
  const inkOf = (index) => reader((index) => {
    const wrap = document.querySelector("fumi-reader").shadowRoot.querySelector(`.spread > .pdf-page[data-index="${index}"]:not(.pending)`);
    const c = wrap?.querySelector("canvas");
    if (!c || !c.width) return null;
    const px = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -1, -1];
    for (let i = 0; i < px.length; i += 4) {
      if (px[i] >= 100) continue;
      const x = (i / 4) % c.width, y = Math.floor(i / 4 / c.width);
      x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
    }
    return x1 < 0 ? { w: 0, h: 0 } : { w: x1 - x0, h: y1 - y0 };
  }, index);
  const families = await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    const seen = new Set();
    r.addEventListener("fumi-missing-fonts", (e) => e.detail.families.forEach((f) => seen.add(f)));
    await r.open(src);
    for (let i = 0; i < 5; i++) {
      await r.goTo({ section: i });
      await new Promise((res) => setTimeout(res, 300));
    }
    return [...seen].sort();
  }, `${base}/test/fixtures/cjk.pdf`);
  check("cjk pdf: a font family per script", JSON.stringify(families) === '["batang-kr","gothic-kr","hei-tc","mincho","song-sc"]', JSON.stringify(families));
  const hits = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const at = async (q) => (await r.search(q)).map((h) => h.section ?? h.index);
    return { zh: await at("中文"), ko: await at("한글"), ja: await at("日本") };
  });
  check("cjk pdf: text extracted without /ToUnicode", JSON.stringify(hits) === '{"zh":[0,1],"ko":[2,3],"ja":[4]}', JSON.stringify(hits));
  await reader((url) => {
    document.querySelector("fumi-reader").pdfFonts = { mincho: url, gothic: url };
  }, `${base}/test/fixtures/box.ttf`);
  const shapes = [];
  for (let i = 0; i < 5; i++) {
    await reader((i) => document.querySelector("fumi-reader").goTo({ section: i }), i);
    let ink = null;
    for (let t = 0; t < 50 && !(ink?.w > 0); t++) {
      await page.waitForTimeout(100);
      ink = await inkOf(i);
    }
    shapes.push(!ink?.w ? "none" : ink.h > ink.w ? "vertical" : "horizontal");
  }
  check("cjk pdf: drawn with the Japanese fonts, vertical CMaps down the page", JSON.stringify(shapes) === '["horizontal","horizontal","horizontal","vertical","vertical"]', JSON.stringify(shapes));
  if (shots) await page.screenshot({ path: `${shots}/pdf-cjk.png` });
}

// 12. Zooming fixed-layout pages: API, Ctrl+wheel, double-click, drag to pan.
{
  await open("sample.pdf");
  const z = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    const box = r.shadowRoot.querySelector(".spread");
    const c = box.querySelector(".pdf-page:not(.pending) canvas");
    return { zoom: r.zoom, t: box.style.transform, zoomed: r.hasAttribute("data-zoomed"), shown: r.location.shown, cw: c.width };
  });
  const z0 = await z();
  await reader(() => { document.querySelector("fumi-reader").zoom = 2; });
  await page.waitForTimeout(500);
  let zz = await z();
  check("zoom API scales the page", zz.zoom === 2 && zz.zoomed && /scale\(2\)/.test(zz.t), JSON.stringify(zz));
  check("zoomed PDF re-rendered sharper", zz.cw > z0.cw * 1.5, `${z0.cw} → ${zz.cw}`);
  const box = await page.locator("fumi-reader").boundingBox();
  await page.mouse.click(box.x + 20, box.y + box.height / 2);
  await page.waitForTimeout(200);
  zz = await z();
  check("side click does not turn while zoomed", JSON.stringify(zz.shown) === "[0]", JSON.stringify(zz.shown));
  const t0 = zz.t;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 80, box.y + box.height / 2 + 60, { steps: 5 });
  await page.mouse.up();
  zz = await z();
  check("drag pans when zoomed", zz.t !== t0 && /translate/.test(zz.t) && JSON.stringify(zz.shown) === "[0]", `${t0} → ${zz.t}`);
  await page.locator("fumi-reader").dblclick({ position: { x: box.width / 2, y: box.height / 2 } });
  zz = await z();
  check("double-click resets zoom", zz.zoom === 1 && !zz.zoomed && zz.t === "", JSON.stringify(zz));
  await page.locator("fumi-reader").dblclick({ position: { x: box.width / 2, y: box.height / 2 } });
  zz = await z();
  check("double-click zooms in", zz.zoom === 2.5, JSON.stringify(zz));
  await page.keyboard.press("0");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, -100);
  await page.keyboard.up("Control");
  await page.waitForTimeout(100);
  zz = await z();
  check("ctrl+wheel zooms", zz.zoom > 1.5, JSON.stringify(zz));
  await page.keyboard.press("ArrowRight");
  await page.waitForTimeout(400);
  zz = await z();
  check("turning resets zoom", zz.zoom === 1 && JSON.stringify(zz.shown) === "[1]", JSON.stringify(zz));
}

// 13. Page thumbnails panel (comics and PDF).
{
  await page.goto(`${base}/demo/index.html`);
  await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    await r.open(src);
    r.focus();
  }, `${base}/test/fixtures/manga.cbz`);
  await page.keyboard.press("g");
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".pages img").length >= 4, null, { timeout: 5000 }).catch(() => {});
  let th = await reader(() => {
    const root = document.querySelector("fumi-reader").shadowRoot;
    const imgs = [...root.querySelectorAll(".pages img")];
    return {
      tab: !root.querySelector('[data-tab="pages"]').hidden,
      tiles: root.querySelectorAll(".pages li").length,
      loaded: imgs.filter((i) => i.complete && i.naturalWidth > 0).length,
      current: root.querySelector(".pages button.current")?.dataset.index,
    };
  });
  check("pages panel lists comic pages", th.tab && th.tiles === 10 && th.loaded >= 4 && th.current === "0", JSON.stringify(th));
  if (shots) await page.screenshot({ path: `${shots}/ui-pages.png` });
  await page.locator('fumi-reader .pages button[data-index="5"]').click();
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.shown?.includes(5), null, { timeout: 5000 }).catch(() => {});
  th = await reader(() => ({ shown: document.querySelector("fumi-reader").location.shown, current: document.querySelector("fumi-reader").shadowRoot.querySelector(".pages button.current")?.dataset.index }));
  check("thumbnail jumps to the page", th.shown.includes(5) && th.current === "5", JSON.stringify(th));
  const pdfThumb = await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    await r.open(src);
    const url = await r.thumbnail(2);
    const img = new Image();
    img.src = url;
    await img.decode();
    return { w: img.naturalWidth, h: img.naturalHeight, epubTab: false };
  }, `${base}/test/fixtures/sample.pdf`);
  // Let the panel's thumbnails finish loading before the next book replaces
  // them (their blob URLs are revoked then).
  await page.waitForFunction(() => {
    const tiles = [...document.querySelector("fumi-reader").shadowRoot.querySelectorAll(".pages li")];
    return tiles.length > 0 && tiles.every((li) => li.querySelector("img")?.complete);
  }, null, { timeout: 5000 });
  check("PDF thumbnail", pdfThumb.w > pdfThumb.h && pdfThumb.w >= 100, JSON.stringify(pdfThumb));
  const reflow = await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    await r.open(src);
    return { tab: !r.shadowRoot.querySelector('[data-tab="pages"]').hidden, thumb: await r.thumbnail(0) };
  }, `${base}/test/fixtures/horizontal.epub`);
  check("no pages tab for reflowable books", !reflow.tab && reflow.thumb === null, JSON.stringify(reflow));
}

// 14. Highlights and notes; the selection menu.
{
  await open("neko-sjis.txt");
  // Select a paragraph that has ruby: the text read excludes the readings.
  const sel = await reader(() => new Promise((resolve) => {
    const r = document.querySelector("fumi-reader");
    const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const ruby = doc.querySelector("ruby");
    const range = doc.createRange();
    range.selectNodeContents(ruby.parentElement);
    r.addEventListener("fumi-selection", (e) => resolve({ detail: e.detail, rt: ruby.querySelector("rt").textContent, base: ruby.firstChild.textContent }), { once: true });
    doc.getSelection().removeAllRanges();
    doc.getSelection().addRange(range);
    setTimeout(() => resolve({ timeout: true }), 3000);
  }));
  check("fumi-selection reports the selected text without ruby", sel.detail?.text.includes(sel.base) && !sel.detail.text.includes(sel.base + sel.rt) && sel.detail.rect.width > 0, JSON.stringify(sel).slice(0, 200));
  const added = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const events = [];
    r.addEventListener("fumi-highlights", (e) => events.push(e.detail.length));
    const h = await r.addHighlight({ color: "green" });
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    return { h, events, painted: win.CSS.highlights.get("fumi-mark-green")?.size ?? 0, cleared: win.document.getSelection().isCollapsed, none: await r.addHighlight() };
  });
  check("addHighlight from the selection", added.h?.color === "green" && added.h.text.length > 3 && added.painted === 1 && added.cleared && added.none === null && JSON.stringify(added.events) === "[1]", JSON.stringify(added).slice(0, 300));
  await reader((id) => document.querySelector("fumi-reader").updateHighlight(id, { note: "メモ" }), added.h.id);
  const { meta } = await open("neko-sjis.txt", { keepStorage: true });
  const kept = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(r.highlights[0].position);
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    return { n: r.highlights.length, note: r.highlights[0].note, green: win.CSS.highlights.get("fumi-mark-green")?.size ?? 0, noted: win.CSS.highlights.get("fumi-note")?.size ?? 0 };
  });
  check("highlights and notes persist and repaint", meta && kept.n === 1 && kept.note === "メモ" && kept.green === 1 && kept.noted === 1, JSON.stringify(kept));

  // The built-in menu: select, pick a colour; tap the highlight, remove it.
  await reader(() => document.querySelector("fumi-reader").setAttribute("controls", ""));
  await reader(async () => {
    const r = document.querySelector("fumi-reader");
    for (const h of r.highlights) await r.removeHighlight(h.id);
    const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT, { acceptNode: (n) => (n.data.trim().length > 12 && !n.parentElement.closest("rt, h1, h2, h3") ? 1 : 3) });
    const text = walker.nextNode();
    const range = doc.createRange();
    range.setStart(text, 2);
    range.setEnd(text, 8);
    doc.getSelection().removeAllRanges();
    doc.getSelection().addRange(range);
  });
  await page.waitForFunction(() => !document.querySelector("fumi-reader").shadowRoot.querySelector(".selmenu").hidden, null, { timeout: 3000 }).catch(() => {});
  const menu = await reader(() => {
    const root = document.querySelector("fumi-reader").shadowRoot;
    const m = root.querySelector(".selmenu");
    const vis = (s) => !m.querySelector(s).hidden;
    return { shown: !m.hidden, remove: vis('[data-sel="remove"]'), search: vis('[data-sel="search"]'), lookup: vis('[data-sel="lookup"]') };
  });
  check("selection shows the menu", menu.shown && !menu.remove && menu.search && !menu.lookup, JSON.stringify(menu));
  if (shots) await page.screenshot({ path: `${shots}/ui-selection.png` });
  await page.locator('fumi-reader .selmenu .swatch[data-color="blue"]').click();
  const viaMenu = await reader(() => {
    const r = document.querySelector("fumi-reader");
    return { n: r.highlights.length, color: r.highlights[0]?.color, hidden: r.shadowRoot.querySelector(".selmenu").hidden };
  });
  check("menu swatch highlights", viaMenu.n === 1 && viaMenu.color === "blue" && viaMenu.hidden, JSON.stringify(viaMenu));
  const at = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const range = [...doc.defaultView.CSS.highlights.get("fumi-mark-blue")][0];
    const rect = range.getClientRects()[0];
    const f = r.shadowRoot.querySelector("iframe:not(.back, .kept)").getBoundingClientRect();
    return { x: f.left + rect.left + rect.width / 2, y: f.top + rect.top + Math.min(rect.height / 2, 8) };
  });
  await page.mouse.click(at.x, at.y);
  await page.waitForFunction(() => !document.querySelector("fumi-reader").shadowRoot.querySelector(".selmenu").hidden, null, { timeout: 3000 }).catch(() => {});
  const tapped = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const m = r.shadowRoot.querySelector(".selmenu");
    return { shown: !m.hidden, remove: !m.querySelector('[data-sel="remove"]').hidden, pressed: m.querySelector('.swatch[aria-pressed="true"]')?.dataset.color, ui: r.hasAttribute("data-ui-open") };
  });
  check("tapping a highlight opens its menu", tapped.shown && tapped.remove && tapped.pressed === "blue" && !tapped.ui, JSON.stringify(tapped));
  await page.locator('fumi-reader .selmenu [data-sel="note"]').click();
  await page.keyboard.type("note text");
  await page.locator('fumi-reader .selmenu button[type="submit"]').click();
  await page.keyboard.press("t");
  await page.locator('fumi-reader [data-tab="notes"]').click();
  const pane = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const items = [...r.shadowRoot.querySelectorAll(".notes li")];
    return { n: items.length, memo: items[0]?.querySelector(".memo")?.textContent, note: r.highlights[0]?.note };
  });
  check("note saved and listed in the highlights pane", pane.n === 1 && pane.memo === "note text" && pane.note === "note text", JSON.stringify(pane));
  if (shots) await page.screenshot({ path: `${shots}/ui-highlights.png` });
  await page.locator('fumi-reader .notes li button[aria-label="Remove highlight"]').click();
  const gone = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    return { n: r.highlights.length, painted: win.CSS.highlights.has("fumi-mark-blue") };
  });
  check("highlight removed", gone.n === 0 && !gone.painted, JSON.stringify(gone));
}

// 15. Typography settings: font, line spacing, margins, alignment.
{
  await open("horizontal.epub");
  const typo = (attrs) => reader(async (attrs) => {
    const r = document.querySelector("fumi-reader");
    for (const [k, v] of Object.entries(attrs)) v === null ? r.removeAttribute(k) : r.setAttribute(k, v);
    await new Promise((res) => setTimeout(res, 300));
    const frame = r.shadowRoot.querySelector("iframe:not(.back, .kept)");
    const p = frame.contentDocument.querySelector("p");
    const cs = getComputedStyle(p);
    return { pages: r.location.pages, font: cs.fontFamily, lh: parseFloat(cs.lineHeight) / parseFloat(cs.fontSize), align: cs.textAlign, width: frame.getBoundingClientRect().width };
  }, attrs);
  const plain = await typo({});
  const set = await typo({ "font-family": "serif", "line-height": "2.4", "text-align": "justify" });
  check("font, line spacing and alignment apply", /Mincho|serif/.test(set.font) && Math.abs(set.lh - 2.4) < 0.05 && set.align === "justify" && set.pages > plain.pages, JSON.stringify({ plain, set }));
  const wide = await typo({ margin: "wide" });
  const narrow = await typo({ margin: "narrow" });
  check("margins change the text area", wide.width < plain.width && narrow.width > plain.width, `${narrow.width} > ${plain.width} > ${wide.width}`);
  const bad = await typo({ "font-family": "x } body { display: none", "line-height": "99", margin: "1px; color: red" });
  const shown = await reader(() => getComputedStyle(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body).display);
  check("bad typography values are ignored", shown !== "none" && !(bad.lh > 2.3) && bad.width === plain.width, JSON.stringify({ bad, shown }));
  const reset = await typo({ "font-family": null, "line-height": null, margin: null, "text-align": null });
  check("typography resets", reset.pages === plain.pages && reset.font === plain.font && reset.width === plain.width, JSON.stringify(reset));
  await reader(() => document.querySelector("fumi-reader").setAttribute("controls", ""));
  const ui = await reader(async (src) => {
    const r = document.querySelector("fumi-reader");
    const shownFor = () => [...r.shadowRoot.querySelectorAll(".settings .reflow")].filter((l) => !l.hidden).length;
    const epub = shownFor();
    await r.open(src);
    return { epub, comic: shownFor() };
  }, `${base}/test/fixtures/manga.cbz`);
  check("typography settings only for reflowable books", ui.epub === 5 && ui.comic === 0, JSON.stringify(ui));
}

// 16. Scrolled flow: one long strip per section instead of pages.
{
  const state = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    const root = win.document.scrollingElement;
    return { loc: r.location, x: win.scrollX, y: win.scrollY, sw: root.scrollWidth, sh: root.scrollHeight, cw: root.clientWidth, ch: root.clientHeight, cols: getComputedStyle(root).columnWidth };
  });
  await open("horizontal.epub");
  await reader(() => document.querySelector("fumi-reader").setAttribute("flow", "scrolled"));
  await settle();
  let st = await state();
  check("horizontal text scrolls down", st.cols === "auto" && st.sh > st.ch * 2 && st.sw === st.cw && st.loc.pages > 1, JSON.stringify(st));
  await reader(() => document.querySelector("fumi-reader").next());
  st = await state();
  check("next() scrolls about a screen", st.y > st.ch * 0.8 && st.y < st.ch && st.loc.page === 1, JSON.stringify(st));
  // Scrolling by hand updates the location.
  const moved = relocated();
  await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow.scrollTo(0, 100000));
  const end = await moved;
  check("scrolling to the end updates the page", end.page === end.pages - 1, JSON.stringify(end));
  const before = (await state()).loc.section;
  await reader(() => document.querySelector("fumi-reader").next());
  st = await state();
  check("next() at the end opens the next section at its top", st.loc.section === before + 1 && st.y === 0, JSON.stringify(st));
  await reader(() => document.querySelector("fumi-reader").prev());
  st = await state();
  check("prev() at the top opens the previous section at its end", st.loc.section === before && st.y > 0 && st.y >= st.sh - st.ch - 2, JSON.stringify(st));
  // The place on screen survives switching back to pages.
  await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow.scrollTo(0, 0));
  for (let i = 0; i < 3; i++) await reader(() => document.querySelector("fumi-reader").next());
  const anchor = await reader(() => document.querySelector("fumi-reader").position);
  await reader(() => document.querySelector("fumi-reader").removeAttribute("flow"));
  await settle();
  const paged = await reader(() => document.querySelector("fumi-reader").position);
  st = await state();
  check("switching to pages keeps the place", st.cols !== "auto" && paged.section === anchor.section && st.loc.page === 2, JSON.stringify({ anchor, paged, loc: st.loc }));

  // Vertical text scrolls leftwards; the wheel moves it.
  await open("neko-sjis.txt");
  await reader(() => document.querySelector("fumi-reader").setAttribute("flow", "scrolled"));
  await settle();
  st = await state();
  check("vertical text scrolls sideways", st.sw > st.cw * 2 && st.sh === st.ch && st.x === 0, JSON.stringify(st));
  await reader(() => document.querySelector("fumi-reader").next());
  st = await state();
  check("next() moves vertical text left", st.x < -st.cw * 0.8 && st.loc.page === 1, JSON.stringify(st));
  const box = await page.locator("fumi-reader").boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  const x0 = st.x;
  await page.mouse.wheel(0, 200);
  await page.waitForTimeout(300);
  st = await state();
  check("wheel scrolls vertical text", Math.abs(st.x - (x0 - 200)) < 2, `${x0} -> ${st.x}`);
}

// 17. Comics and PDF as one vertical strip (flow="scrolled").
{
  await open("manga.cbz");
  const strip = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    const box = r.shadowRoot.querySelector(".strip");
    return {
      on: r.hasAttribute("data-strip"),
      pages: box.children.length,
      loaded: [...box.children].filter((c) => c.querySelector("img, canvas")).length,
      top: box.scrollTop,
      max: box.scrollHeight - box.clientHeight,
      loc: r.location,
      spreadShown: getComputedStyle(r.shadowRoot.querySelector(".spread")).display,
    };
  });
  await reader(() => document.querySelector("fumi-reader").setAttribute("flow", "scrolled"));
  await page.waitForTimeout(500);
  let st = await strip();
  check("comic strip shows every page", st.on && st.pages === 10 && st.loaded >= 2 && st.loaded < 10 && st.spreadShown === "none" && st.max > 0, JSON.stringify(st));
  if (shots) await page.screenshot({ path: `${shots}/strip.png` });
  await reader(() => document.querySelector("fumi-reader").next());
  await page.waitForTimeout(300);
  st = await strip();
  check("next() scrolls the strip", st.top > 100 && st.loc.section >= 0, JSON.stringify(st));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 6 }));
  await page.waitForTimeout(500);
  st = await strip();
  check("goTo a page scrolls to it and loads it", st.loc.section === 6 && st.loaded >= 2, JSON.stringify(st));
  const saved = await reader(() => document.querySelector("fumi-reader").position);
  check("strip position", saved.section === 6, JSON.stringify(saved));
  await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".strip").scrollTo(0, 0));
  await page.waitForTimeout(400);
  st = await strip();
  check("scrolling the strip updates the location", st.loc.section === 0, JSON.stringify(st.loc));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 4 }));
  await reader(() => document.querySelector("fumi-reader").removeAttribute("flow"));
  await page.waitForTimeout(500);
  st = await strip();
  check("back to pages keeps the page", !st.on && st.pages === 0 && st.loc.shown.includes(4), JSON.stringify(st));

  await open("sample.pdf");
  await reader(() => document.querySelector("fumi-reader").setAttribute("flow", "scrolled"));
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".strip canvas"), null, { timeout: 10000 }).catch(() => {});
  const pdf = await reader(() => {
    const c = document.querySelector("fumi-reader").shadowRoot.querySelector(".strip canvas");
    return { w: c?.width ?? 0, h: c?.height ?? 0, cls: c?.parentElement.className };
  });
  check("PDF strip renders pages", pdf.w > 100 && pdf.h > 50 && pdf.cls === "pdf-page", JSON.stringify(pdf));
}

// 18. Footnotes pop up next to their noteref.
{
  await open("notes.epub");
  const clickLink = async (sel) => {
    const at = await reader((sel) => {
      const r = document.querySelector("fumi-reader");
      const f = r.shadowRoot.querySelector("iframe:not(.back, .kept)");
      const a = f.contentDocument.querySelector(sel);
      const rect = a.getBoundingClientRect();
      const fr = f.getBoundingClientRect();
      return { x: fr.left + rect.left + rect.width / 2, y: fr.top + rect.top + rect.height / 2 };
    }, sel);
    await page.mouse.click(at.x, at.y);
    await page.waitForTimeout(300);
    return reader(() => {
      const r = document.querySelector("fumi-reader");
      const pop = r.shadowRoot.querySelector(".note-pop");
      return { shown: !pop.hidden, text: pop.querySelector(".body").textContent.trim(), attrs: pop.querySelector(".body [onclick]") !== null, loc: r.location };
    });
  };
  let note = await clickLink("#r1");
  check("noteref in the same file pops up its aside", note.shown && note.text.startsWith("The first note") && !note.attrs && note.loc.section === 0, JSON.stringify(note));
  if (shots) await page.screenshot({ path: `${shots}/footnote.png` });
  await page.keyboard.press("Escape");
  note = await reader(() => !document.querySelector("fumi-reader").shadowRoot.querySelector(".note-pop").hidden);
  check("Escape closes the note", note === false);
  note = await clickLink('a[href="notes.xhtml#n2"]');
  check("noteref to another file pops up that note", note.shown && note.text === "The second note, in another file." && note.loc.section === 0, JSON.stringify(note));
  note = await clickLink("#r3");
  check("superscript link without epub:type is a note too", note.shown && note.text.includes("The third note.") && note.loc.section === 0, JSON.stringify(note));
  await page.locator("fumi-reader .note-pop .go").click();
  await page.waitForFunction(() => document.querySelector("fumi-reader").location.section === 1, null, { timeout: 5000 }).catch(() => {});
  const went = await reader(() => ({ loc: document.querySelector("fumi-reader").location, hidden: document.querySelector("fumi-reader").shadowRoot.querySelector(".note-pop").hidden }));
  check("Go to note follows the link", went.loc.section === 1 && went.hidden, JSON.stringify(went));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 0 }));
  note = await clickLink('a[href="notes.xhtml#top"]');
  check("plain links still navigate", !note.shown && note.loc.section === 1, JSON.stringify(note));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 0 }));
  const custom = await reader(() => {
    const r = document.querySelector("fumi-reader");
    window.__notes = [];
    r.addEventListener("fumi-footnote", (e) => { window.__notes.push(e.detail.text); e.preventDefault(); }, { once: true });
  });
  note = await clickLink("#r1");
  const seen = await reader(() => window.__notes);
  check("fumi-footnote can replace the pop-up", !note.shown && seen.length === 1 && seen[0].startsWith("The first note") && note.loc.section === 0, JSON.stringify({ note, seen }));
  check("note content never runs handlers", await reader(() => window.__pwned === undefined));
}

// 19. Shifting two-page spreads by one page, remembered per book.
{
  await open("manga.cbz");
  const state = () => page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    return { shift: r.spreadShift, can: r.canShiftSpreads, loc: r.location, row: !r.shadowRoot.querySelector(".settings .shift").hidden };
  });
  let s = await state();
  check("spreads can be shifted in two-page view", s.can && s.row && !s.shift, JSON.stringify(s));
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 2 }));
  s = await state();
  check("normal pairs: 2-3", JSON.stringify(s.loc.shown) === "[1,2]", JSON.stringify(s.loc));
  const moved = relocated();
  await page.evaluate(() => { const r = document.querySelector("fumi-reader"); r.shadowRoot.querySelector("select[data-shift]").value = "1"; r.shadowRoot.querySelector("select[data-shift]").dispatchEvent(new Event("change")); });
  await moved;
  s = await state();
  check("shifted: the cover joins page 2, keeping the page", s.shift && JSON.stringify(s.loc.shown) === "[0,1]" && s.loc.spreads === 6, JSON.stringify(s.loc));
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 3 }));
  s = await state();
  check("shifted pairs: 3-4", JSON.stringify(s.loc.shown) === "[2,3]", JSON.stringify(s.loc));
  await page.waitForTimeout(600);
  await open("manga.cbz", { keepStorage: true });
  s = await state();
  check("shift is remembered for the book", s.shift && JSON.stringify(s.loc.shown) === "[2,3]", JSON.stringify(s));
  await open("manga.cb7", { keepStorage: true });
  s = await state();
  check("other books are not shifted", !s.shift, JSON.stringify(s));
  await setAttr("spread", "single");
  s = await state();
  check("no shift row in one-page view", !s.can && !s.row, JSON.stringify(s));
}

// 20. EPUB CFI: read, followed, and accepted by open().
{
  const { meta } = await open("horizontal.epub");
  check("sections carry their spine CFI", meta.sections[0].cfi === "/6/2[c1]" && meta.sections[1].cfi === "/6/4[c2]", JSON.stringify(meta.sections));
  const at = (cfi) => page.evaluate(async (c) => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(c);
    return r.location;
  }, cfi);
  let loc = await at("epubcfi(/6/4[c2]!/4/2[s2])");
  check("goTo an element CFI", loc.section === 1 && loc.page === 0, JSON.stringify(loc));
  loc = await at("epubcfi(/6/2[c2]!/4/2)");
  check("the id assertion wins over a stale step", loc.section === 1, JSON.stringify(loc));
  const here = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    await r.goTo({ section: 1, page: 3 });
    return { cfi: r.cfi, pos: r.position, loc: r.location };
  });
  check("cfi of the current page", /^epubcfi\(\/6\/4\[c2\]!\/4\/\d+\/1:\d+\)$/.test(here.cfi) && here.pos.cfi === here.cfi, JSON.stringify(here));
  await at({ section: 0 });
  loc = await at({ cfi: here.cfi });
  check("goTo({ cfi }) returns to the page", loc.section === 1 && loc.page === here.loc.page, JSON.stringify(loc));
  const reopened = await page.evaluate(async ([src, cfi]) => {
    localStorage.clear();
    const r = document.querySelector("fumi-reader");
    await r.open(src, { position: cfi });
    return r.location;
  }, [`${base}/test/fixtures/horizontal.epub`, here.cfi]);
  check("open() starts at a CFI", reopened.section === 1 && reopened.page === here.loc.page, JSON.stringify(reopened));
  const hl = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    await r.goTo({ section: 0 });
    const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const text = doc.querySelector("p").firstChild;
    const range = doc.createRange();
    range.setStart(text, 4);
    range.setEnd(text, 9);
    doc.getSelection().removeAllRanges();
    doc.getSelection().addRange(range);
    const h = await r.addHighlight();
    await r.goTo({ section: 1 });
    await r.goTo(h.cfi);
    return { cfi: h.cfi, text: h.text, loc: r.location };
  });
  check("highlights carry a range CFI", hl.cfi === "epubcfi(/6/2[c1]!/4/4,/1:4,/1:9)" && hl.text === "quick", JSON.stringify(hl));
  check("a range CFI goes to its start", hl.loc.section === 0, JSON.stringify(hl.loc));
  await open("manga.cbz");
  check("no CFI for comics", await page.evaluate(() => document.querySelector("fumi-reader").cfi) === null);
}

// 21. Large EPUB and CBZ from a URL, read in parts with range requests.
{
  const openUrl = (file, options) => page.evaluate(async ([src, options]) => {
    localStorage.clear();
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    await r.open(src, options);
    return r.book;
  }, [`${base}/test/fixtures/${file}`, options]);
  const fetched = (file) => ranges.filter((r) => r.file === file).reduce((n, r) => n + r.b - r.a + 1, 0);
  const size = async (file) => (await fs.stat(path.join(pkg, "test/fixtures", file))).size;
  await page.goto(`${base}/demo/index.html`);
  ranges.length = 0;
  const epub = await openUrl("big.epub", { partial: true });
  const shown = await page.evaluate(() => {
    const doc = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    return { h1: doc.querySelector("h1")?.textContent, img: [...doc.images].every((i) => i.complete && i.naturalWidth > 0) };
  });
  const epubSize = await size("big.epub");
  check("large EPUB opens in parts", epub.partial && epub.sections.length === 10 && shown.h1 === "Chapter 1" && shown.img, JSON.stringify(shown));
  check("only the parts needed are fetched", fetched("big.epub") < epubSize * 0.4, `${fetched("big.epub")} of ${epubSize}`);
  const later = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(r.book.toc[0].href);
    const doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const hits = await r.search("chapter 9.");
    return { h1: doc.querySelector("h1")?.textContent, hits: hits.length };
  });
  check("other sections load when shown or searched", later.h1 === "Chapter 5" && later.hits > 0, JSON.stringify(later));
  const whole = await openUrl("big.epub", { partial: false });
  check("same id whether read in parts or whole", whole.id === epub.id && !whole.partial, `${whole.id} ${epub.id}`);
  ranges.length = 0;
  const cbz = await openUrl("big.cbz", { partial: true });
  const f = await paged();
  const cbzSize = await size("big.cbz");
  check("large CBZ opens in parts", cbz.partial && cbz.sections.length === 20 && f.loaded && JSON.stringify(f.loc.shown) === "[0]", JSON.stringify(f));
  check("CBZ pages are fetched as shown", fetched("big.cbz") < cbzSize * 0.6, `${fetched("big.cbz")} of ${cbzSize}`);
  ranges.length = 0;
  const bigPdf = await openUrl("big.pdf", { partial: true });
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending) .sr"), null, { timeout: 5000 }).catch(() => {});
  const pdfShown = await page.evaluate(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".spread > .pdf-page:not(.pending) .sr")?.textContent);
  const pdfSize = await size("big.pdf");
  check("large PDF opens in parts", bigPdf.partial && bigPdf.sections.length === 20 && pdfShown === "Big page 1 cat", JSON.stringify({ partial: bigPdf.partial, n: bigPdf.sections.length, pdfShown }));
  check("PDF pages are fetched as shown", fetched("big.pdf") < pdfSize * 0.3, `${fetched("big.pdf")} of ${pdfSize}`);
  const pdfLater = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    const hits = await r.search("cat");
    await r.goTo({ section: 12 });
    // Page 13 (a two-page spread may show it beside page 12).
    const sr = () => [...r.shadowRoot.querySelectorAll(".spread > .pdf-page:not(.pending) .sr")].map((e) => e.textContent).find((t) => t === "Big page 13 cat");
    for (let i = 0; i < 50 && !sr(); i++) await new Promise((res) => setTimeout(res, 100));
    return { hits: hits.length, last: hits.at(-1)?.section, text: sr() };
  });
  check("PDF search and later pages load in parts", pdfLater.hits === 20 && pdfLater.last === 19 && pdfLater.text === "Big page 13 cat", JSON.stringify(pdfLater));
  const wholePdf = await openUrl("big.pdf", { partial: false });
  check("same PDF id whether read in parts or whole", wholePdf.id === bigPdf.id && !wholePdf.partial, `${wholePdf.id} ${bigPdf.id}`);
  const plain = await openUrl("big.epub?norange", { partial: true });
  check("servers without ranges send it whole", !plain.partial && plain.sections.length === 10);
}

// 22. Media Overlays: the book's own narration, fragment by fragment.
{
  const { meta } = await open("narrated.epub");
  check("narrated sections are marked", meta.sections[0].narrated === true);
  const heard = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    const win = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentWindow;
    const seen = [];
    const t0 = performance.now();
    const timer = setInterval(() => {
      const h = win.CSS.highlights.get("fumi-speech");
      const text = h ? [...h][0]?.toString() : null;
      if (text && seen[seen.length - 1]?.text !== text) seen.push({ text, at: Math.round(performance.now() - t0) });
    }, 20);
    const canSpeak = r.canSpeak && r.narrated;
    await r.speak();
    clearInterval(timer);
    return { canSpeak, seen, total: Math.round(performance.now() - t0), speaking: r.speaking, left: win.CSS.highlights.has("fumi-speech") };
  });
  const texts = heard.seen.map((s) => s.text).join(" | ");
  check("narration highlights each fragment in turn", heard.canSpeak && texts === "First sentence. | Second sentence. | Third sentence.", JSON.stringify(heard));
  check("clips follow their timing", heard.seen[1]?.at >= 350 && heard.seen[2]?.at >= 850 && heard.total >= 1300 && heard.total < 4000, JSON.stringify(heard.seen) + ` ${heard.total}`);
  check("narration ends cleanly", !heard.speaking && !heard.left);
  const stopped = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    const t0 = performance.now();
    const done = r.speak();
    await new Promise((res) => setTimeout(res, 300));
    r.stopSpeaking();
    await done;
    return Math.round(performance.now() - t0);
  });
  check("stopSpeaking stops the narration", stopped < 800, `${stopped} ms`);
}

// 22b. FictionBook (FB2) in windows-1251, plain and zipped.
{
  const { meta } = await open("onegin.fb2");
  check("fb2 metadata", meta.format === "fb2" && meta.title === "Евгений Онегин" && meta.author === "Александр Пушкин" && meta.direction === "ltr", JSON.stringify({ format: meta.format, title: meta.title, author: meta.author }));
  check("fb2 sections and nested contents", meta.sections.length === 4 && meta.toc.length === 3 && meta.toc[0].children?.[0]?.label === "Строфа II", JSON.stringify(meta.toc));
  let f = await frame();
  check("fb2 cover image loads", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  const ch = await reader(() => {
    const doc = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    return { h: doc.querySelector("h2")?.textContent, lang: doc.documentElement.lang, ref: doc.querySelector('a[role="doc-noteref"]')?.getAttribute("href") };
  });
  check("fb2 chapter text decoded from windows-1251", ch.h === "Глава первая" && ch.lang === "ru" && ch.ref === "fumi-section-3.xhtml#n1", JSON.stringify(ch));
  const hits = await reader(() => document.querySelector("fumi-reader").search("честных"));
  check("fb2 is searchable", hits.length > 0 && hits[0].section === 1, `${hits.length}`);
  const zipped = await open("onegin.fb2.zip");
  check("fb2.zip opens the same book", zipped.meta.format === "fb2" && zipped.meta.title === "Евгений Онегин" && zipped.meta.sections.length === 4);
}

// 22b2. Free e-books in plain text, HTML and Markdown, converted to EPUB.
{
  const doc = () => reader(() => {
    const d = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    return { lang: d.documentElement.lang, h: d.querySelector("h1, h2")?.textContent, p: d.querySelector("p")?.textContent, text: d.body.textContent };
  });
  const pg = await open("gutenberg.txt");
  check("gutenberg text metadata (ISO-8859-1 decoded)", pg.meta.format === "text" && pg.meta.title === "Café Stories" && pg.meta.author === "Émile Durand" && pg.meta.language === "en", JSON.stringify({ format: pg.meta.format, title: pg.meta.title, author: pg.meta.author, language: pg.meta.language }));
  check("gutenberg chapters", pg.meta.sections.length === 4 && pg.meta.toc.map((t) => t.label).join("|") === "CHAPTER I.|CHAPTER II.|CHAPTER III.", JSON.stringify(pg.meta.toc));
  let d = await doc();
  check("gutenberg licence removed", !/START OF|General Terms/.test(d.text) && d.lang === "en", JSON.stringify(d));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  d = await doc();
  check("gutenberg wrapped lines joined", d.h === "CHAPTER I." && d.p?.startsWith("It was a bright cold day in April, and the clocks were striking thirteen. Winston"), JSON.stringify(d));
  const hy = await reader(() => getComputedStyle(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("p")).hyphens);
  check("english text hyphenates", hy === "auto", hy);
  const pgz = await open("gutenberg-0.zip");
  check("zipped gutenberg text", pgz.meta.format === "text" && pgz.meta.title === "Café Stories" && pgz.meta.sections.length === 4, JSON.stringify({ format: pgz.meta.format, title: pgz.meta.title }));

  const u16 = await open("gutenberg-utf16le.txt");
  check("UTF-16 text without a byte order mark", u16.meta.format === "text" && u16.meta.title === "Cafe Stories" && u16.meta.sections.length === 4, JSON.stringify({ format: u16.meta.format, title: u16.meta.title, n: u16.meta.sections.length }));
  const u16ja = await open("neko-utf16le.txt");
  check("Japanese UTF-16 text without a byte order mark", u16ja.meta.title === "吾輩は猫である" && u16ja.meta.direction === "rtl", JSON.stringify({ title: u16ja.meta.title, direction: u16ja.meta.direction }));

  await open("gaiji.txt");
  const gaiji = await doc();
  check("Aozora 外字 and accent notes become characters", gaiji.p === "挘とCafé。", JSON.stringify(gaiji.p));

  const gbk = await open("sanguo-gbk.txt");
  check("GBK novel decoded", gbk.meta.format === "text" && gbk.meta.language === "zh-Hans" && gbk.meta.author === "羅貫中" && gbk.meta.toc.map((t) => t.label.replace(/\s/g, "")).join("|") === "第一回宴桃园豪杰三结义|第二回张翼德怒鞭督邮", JSON.stringify({ language: gbk.meta.language, toc: gbk.meta.toc }));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  d = await doc();
  check("GBK paragraphs, zh-Hans", d.lang === "zh-Hans" && d.p?.startsWith("话说天下大势"), JSON.stringify({ lang: d.lang, p: d.p?.slice(0, 10) }));
  check("Chinese text is vertical, right to left", gbk.meta.direction === "rtl", JSON.stringify({ direction: gbk.meta.direction }));
  const big5 = await open("sanguo-big5.txt");
  check("Big5 novel decoded", big5.meta.language === "zh-Hant" && big5.meta.toc[0]?.label.replace(/\s/g, "") === "第一回宴桃園豪傑三結義", JSON.stringify({ language: big5.meta.language, toc: big5.meta.toc }));
  const hits = await reader(() => document.querySelector("fumi-reader").search("張翼德"));
  check("Big5 novel is searchable", hits.length > 0 && hits[0].section === 2, `${hits.length}`);

  const carol = await open("carol-h.zip");
  check("gutenberg html zip metadata", carol.meta.format === "html" && carol.meta.title === "A Christmas Carol" && carol.meta.author === "Charles Dickens" && carol.meta.sections.length === 3, JSON.stringify({ format: carol.meta.format, title: carol.meta.title, author: carol.meta.author, n: carol.meta.sections.length }));
  d = await doc();
  check("html boilerplate removed", !/Licence/.test(d.text) && d.h === "A CHRISTMAS CAROL", JSON.stringify(d.h));
  const link = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("p.toc a")?.getAttribute("href"));
  check("html in-book link points at its chapter", link === "fumi-section-2.xhtml#stave2", link);
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  const f = await frame();
  const color = await reader(() => getComputedStyle(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("h2")).color);
  check("html image and style load", f.imgs.length === 1 && f.imgs[0].ok && color === "rgb(120, 20, 20)", JSON.stringify({ imgs: f.imgs, color }));

  const md = await open("notes.md");
  check("markdown", md.meta.format === "markdown" && md.meta.title === "Field Notes" && md.meta.author === "A. Writer" && md.meta.sections.length === 2 && md.meta.toc.map((t) => t.label).join("|") === "Spring|Summer", JSON.stringify({ format: md.meta.format, title: md.meta.title, toc: md.meta.toc }));
  const table = await reader(() => Boolean(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("table td")));
  check("markdown table", table);
}

// 22b2b. Real-world shapes: a Wikibooks page saved from the browser, Project
// Gutenberg's Japanese text and Chinese EPUB, a comic without ComicInfo.xml.
{
  const iframeDoc = () => reader(() => {
    const d = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const math = d.querySelector("math");
    const img = d.querySelector("img");
    return { wm: getComputedStyle(d.body).writingMode, text: d.body.textContent, math: math ? math.getBoundingClientRect().width : -1, lazy: d.querySelectorAll("img[loading]").length, img: img ? img.complete && img.naturalWidth > 0 : null };
  });
  const wiki = await open("wiki-page.zip");
  check("wiki page opens despite a lazy image", wiki.meta.format === "html" && wiki.ms < 6000, `${wiki.ms} ms`);
  check("wiki page titled without the site name", wiki.meta.title === "LaTeX/Mathematics", wiki.meta.title);
  check("wiki page chapters", wiki.meta.toc[0]?.label === "LaTeX/Mathematics" && wiki.meta.toc[0].children.map((t) => t.label).join("|") === "Symbols|Greek letters", JSON.stringify(wiki.meta.toc));
  const chrome = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    const n = async (q) => (await r.search(q)).length;
    return { jump: await n("Jump to content"), edit: await n("[edit]"), nav: await n("Book navigation"), cats: await n("Categories"), retrieved: await n("Retrieved from") };
  });
  check("wiki menus, edit links and boxes removed", Object.values(chrome).every((v) => v === 0), JSON.stringify(chrome));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  let d = await iframeDoc();
  check("wiki maths shown as MathML, the lazy image loaded", d.math > 0 && d.lazy === 0 && d.img === true && !d.text.includes("SVG"), JSON.stringify({ math: d.math, lazy: d.lazy, img: d.img }));

  const ja = await open("rashomon-pg.txt");
  check("gutenberg Japanese text: vertical, right to left", ja.meta.format === "text" && ja.meta.title === "羅生門" && ja.meta.language === "ja" && ja.meta.direction === "rtl", JSON.stringify({ format: ja.meta.format, title: ja.meta.title, language: ja.meta.language, direction: ja.meta.direction }));
  d = await iframeDoc();
  check("gutenberg Japanese lines joined", d.wm === "vertical-rl" && d.text.includes("待っていた。広い門") && !/START OF|General Terms/.test(d.text), d.wm);

  const hlm = await open("hongloumeng-pg.epub");
  const labels = hlm.meta.toc.map((t) => t.label);
  check("gutenberg Chinese epub: chapters found in the text", labels.length === 3 && labels[0].startsWith("第一回") && labels[1] === "第二回\u3000賈夫人仙逝揚州城　冷子興演說榮國府" && /LICENSE/.test(labels[2]), JSON.stringify(labels));
  await reader((h) => document.querySelector("fumi-reader").goTo(h), hlm.meta.toc[1].href);
  await page.waitForTimeout(300);
  const at = await reader(() => {
    const r = document.querySelector("fumi-reader");
    const d = r.shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    return { page: r.location.page, anchor: Boolean(d.getElementById("fumi-ch-2")) };
  });
  check("chapter inside a paragraph is reachable", at.anchor && at.page > 0, JSON.stringify(at));

  const comic = await open("Restless_Gun_1045.cbz");
  check("comic without ComicInfo titled by its file name", comic.meta.format === "comic" && comic.meta.title === "Restless Gun 1045", comic.meta.title);
}

// 22b3. Word, OpenDocument and RTF documents, converted to EPUB.
{
  const docx = await open("leaves.docx");
  check("docx metadata and chapters", docx.meta.format === "docx" && docx.meta.title === "Leaves of Grass" && docx.meta.author === "Walt Whitman" && docx.meta.language === "en" && docx.meta.toc.map((t) => t.label).join("|") === "Song of Myself|Children of Adam", JSON.stringify({ format: docx.meta.format, title: docx.meta.title, language: docx.meta.language, toc: docx.meta.toc }));
  const f = await frame();
  check("docx image loads", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));
  const note = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector('a[role="doc-noteref"]')?.getAttribute("href"));
  check("docx footnote reference", note === "fumi-notes.xhtml#fn1", note);

  const odt = await open("daodejing.odt");
  check("odt metadata, vertical and right-to-left", odt.meta.format === "odt" && odt.meta.title === "道德經" && odt.meta.author === "老子" && odt.meta.language === "zh-Hant" && odt.meta.direction === "rtl" && odt.meta.sections.length === 2, JSON.stringify({ format: odt.meta.format, title: odt.meta.title, language: odt.meta.language, direction: odt.meta.direction }));
  const wm = await reader(() => getComputedStyle(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body).writingMode);
  check("odt tb-rl page is vertical", wm === "vertical-rl", wm);
  const zh = await reader(async () => {
    window.__spokenLang = [];
    const r = document.querySelector("fumi-reader");
    r.speak();
    await new Promise((res) => setTimeout(res, 60));
    r.stopSpeaking();
    return window.__spokenLang.slice(0, 3);
  });
  check("Chinese book read aloud in Chinese", zh.length > 0 && zh.every((l) => l === "zh-Hant|zh-CN"), JSON.stringify(zh));

  const rtf = await open("sanguo.rtf");
  check("rtf metadata and GBK text", rtf.meta.format === "rtf" && rtf.meta.title === "Sanguo" && rtf.meta.language === "zh-Hans" && rtf.meta.toc[0]?.label === "第一回", JSON.stringify({ format: rtf.meta.format, title: rtf.meta.title, language: rtf.meta.language, toc: rtf.meta.toc }));
  const p = await reader(() => {
    const el = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("p");
    return { text: el?.textContent, bold: el?.querySelector("b")?.textContent };
  });
  check("rtf paragraph decoded with bold", /^话说天下大势，分久必合，合久必分。 ?bold$/.test(p.text || "") && p.bold === "bold", JSON.stringify(p));
}

// 22b3b. Word 97-2003 (.doc) and Hangul (.hwp, .hwpx) documents.
{
  const textOf = () => reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body.textContent);
  const doc = await open("headings.doc");
  check("doc metadata and chapters", doc.meta.format === "doc" && doc.meta.title === "銀河鉄道の夜" && doc.meta.language === "ja" && doc.meta.toc[0]?.label === "第一章 午後の授業", JSON.stringify({ format: doc.meta.format, title: doc.meta.title, language: doc.meta.language, toc: doc.meta.toc }));
  const hwp = await open("report.hwp");
  check("hwp metadata and text", hwp.meta.format === "hwp" && hwp.meta.language === "ko" && /2027년 문서 데이터/.test((await textOf()) || ""), JSON.stringify({ format: hwp.meta.format, title: hwp.meta.title, language: hwp.meta.language }));
  const hwpx = await open("plan.hwpx");
  check("hwpx is not read as an EPUB", hwpx.meta.format === "hwpx" && hwpx.meta.title === "연구 계획서" && /첫 문단/.test((await textOf()) || ""), JSON.stringify({ format: hwpx.meta.format, title: hwpx.meta.title }));
}

// 22b3c. DjVu: rendered pages with a text layer, like a PDF.
{
  const djvu = await open("scan.djvu");
  check("djvu metadata, pages and outline", djvu.meta.format === "djvu" && djvu.meta.title === "銀河鉄道の夜" && djvu.meta.sections.length === 2 && djvu.meta.toc.map((t) => t.label).join("|") === "第一章|第二章", JSON.stringify({ format: djvu.meta.format, title: djvu.meta.title, pages: djvu.meta.sections.length }));
  await page.waitForFunction(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".pdf-page:not(.pending) canvas"), null, { timeout: 10000 });
  const hits = await reader(() => document.querySelector("fumi-reader").search("鉄道"));
  check("djvu text is searchable", hits.length === 1 && hits[0].section === 0, JSON.stringify(hits));
}

// 22b3d. CBT and LZH comics, a saved web page (MHTML), flat ODT and a Kindle
// Print Replica book (AZW4).
{
  const bodyText = () => reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body.textContent);
  const cbz = await open("manga.cbz");
  for (const file of ["manga.cbt", "manga.lzh"]) {
    const comic = await open(file);
    check(`${file} opens with the pages of the CBZ`, comic.meta.sections.length === cbz.meta.sections.length && comic.meta.sizes.join() === cbz.meta.sizes.join(), JSON.stringify({ format: comic.meta.format, pages: comic.meta.sections.length }));
  }
  const mht = await open("saved.mhtml");
  const mf = await frame();
  check("mhtml title, text and picture", mht.meta.format === "mhtml" && mht.meta.title === "网页存档" && /保存的网页/.test((await bodyText()) || "") && mf.imgs.length === 1 && mf.imgs[0].ok, JSON.stringify({ format: mht.meta.format, title: mht.meta.title, imgs: mf.imgs }));
  const fodt = await open("notes.fodt");
  const ff = await frame();
  check("fodt text and inline picture", fodt.meta.format === "odt" && /単一ファイルの文書/.test((await bodyText()) || "") && ff.imgs.length === 1 && ff.imgs[0].ok, JSON.stringify({ format: fodt.meta.format, imgs: ff.imgs }));
  const azw4 = await open("replica.azw4");
  check("azw4 opens as its PDF", azw4.meta.format === "pdf" && azw4.meta.sections.length === 3, JSON.stringify({ format: azw4.meta.format, pages: azw4.meta.sections.length }));
}

// 22b4. Older formats: PalmDOC, TCR, UMD and CHM, by the legacy module.
{
  const pdb = await open("expectations.pdb");
  check("palmdoc title from the database name, chapters", pdb.meta.format === "palmdoc" && pdb.meta.title === "Great Expectations" && pdb.meta.language === "en" && pdb.meta.toc.map((t) => t.label).join("|") === "CHAPTER I|CHAPTER II", JSON.stringify({ format: pdb.meta.format, title: pdb.meta.title, language: pdb.meta.language, toc: pdb.meta.toc }));
  const para = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("p")?.textContent);
  check("palmdoc windows-1252 text joined into paragraphs", /^My father's family name .* Pip\. Café\.$/.test(para || ""), para);

  const tcr = await open("fables.tcr");
  const tcrText = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.body.textContent);
  check("tcr phrases expanded", tcr.meta.format === "tcr" && /A hungry fox saw some grapes hanging from the vine\./.test(tcrText || ""), JSON.stringify({ format: tcr.meta.format, text: tcrText?.slice(0, 120) }));

  const umd = await open("sanguo.umd");
  check("umd metadata and chapters", umd.meta.format === "umd" && umd.meta.title === "三国演义" && umd.meta.author === "罗贯中" && umd.meta.language === "zh-Hans" && umd.meta.toc.map((t) => t.label).join("|") === "第一回|第二回", JSON.stringify({ format: umd.meta.format, title: umd.meta.title, author: umd.meta.author, language: umd.meta.language, toc: umd.meta.toc }));
  const umdP = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("p")?.textContent);
  check("umd text", /^话说天下大势/.test(umdP || ""), umdP);

  const chm = await open("guide.chm");
  check("chm metadata and contents", chm.meta.format === "chm" && chm.meta.title === "帮助手册" && chm.meta.language === "zh-Hans" && chm.meta.toc.map((t) => t.label).join("|") === "第一章|第二章" && chm.meta.sections.length === 2, JSON.stringify({ format: chm.meta.format, title: chm.meta.title, language: chm.meta.language, toc: chm.meta.toc, n: chm.meta.sections.length }));
  await page.waitForTimeout(300);
  const page1 = await reader(() => {
    const d = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const img = d.querySelector("img");
    const h1 = d.querySelector("h1");
    return { p: d.querySelector("p")?.textContent, img: !!img && img.complete && img.naturalWidth > 0, color: h1 ? getComputedStyle(h1).color : "" };
  });
  check("chm GBK page with its image and stylesheet", page1.p === "这是第一章的内容。" && page1.img && page1.color === "rgb(200, 0, 0)", JSON.stringify(page1));
}

// 22c. MOBI 6 and KF8 (AZW3), converted to EPUB by the converter module.
{
  const mobi = await open("tale.mobi");
  check("mobi metadata", mobi.meta.format === "mobi" && mobi.meta.title === "A Tale of Two Cities" && mobi.meta.author === "Charles Dickens" && mobi.meta.sections.length === 2, JSON.stringify({ format: mobi.meta.format, title: mobi.meta.title, n: mobi.meta.sections.length }));
  check("mobi contents from the NCX", mobi.meta.toc.map((t) => t.label).join("|") === "Book the First|Book the Second", JSON.stringify(mobi.meta.toc));
  const link = await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.querySelector("a[href]")?.getAttribute("href"));
  check("mobi filepos link points at the next part", /part0001\.html#filepos\d+$/.test(link || ""), link);
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  let f = await frame();
  check("mobi recindex image loads", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));

  const azw = await open("moby.azw3");
  check("azw3 metadata", azw.meta.format === "mobi" && azw.meta.title === "Moby-Dick" && azw.meta.author === "Herman Melville" && azw.meta.sections.length === 2, JSON.stringify({ format: azw.meta.format, title: azw.meta.title, n: azw.meta.sections.length }));
  check("azw3 contents", azw.meta.toc.map((t) => t.label).join("|") === "Chapter One|Chapter Two", JSON.stringify(azw.meta.toc));
  const styled = await reader(() => {
    const doc = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    return { color: getComputedStyle(doc.querySelector("h1")).color, href: doc.querySelector("a[href]")?.getAttribute("href") };
  });
  check("azw3 stylesheet flow applies", styled.color === "rgb(30, 60, 120)", JSON.stringify(styled));
  check("azw3 kindle:pos link resolved", styled.href === "part0001.xhtml#aid-11", JSON.stringify(styled));
  await reader(() => document.querySelector("fumi-reader").goTo({ section: 1 }));
  await page.waitForTimeout(300);
  f = await frame();
  check("azw3 kindle:embed image loads", f.imgs.length === 1 && f.imgs[0].ok, JSON.stringify(f.imgs));
  const hits = await reader(() => document.querySelector("fumi-reader").search("Manhattoes"));
  check("azw3 is searchable", hits.length > 0 && hits[0].section === 1, `${hits.length}`);
}

// 22d. OPDS catalogs: navigation, paging, OpenSearch, OPDS 2, opening books.
{
  await page.goto(`${base}/demo/catalog.html?src=${encodeURIComponent(`${base}/test/fixtures/opds/root.xml`)}`);
  const cat = (fn, arg) => page.evaluate(fn, arg);
  const shown = () => cat(() => {
    const c = document.getElementById("catalog");
    const r = c.shadowRoot;
    return {
      title: r.querySelector(".title").textContent,
      nav: [...r.querySelectorAll(".nav a")].map((a) => a.firstChild.textContent),
      pubs: [...r.querySelectorAll(".pub .title")].map((t) => t.textContent),
      buttons: [...r.querySelectorAll(".pub button")].map((b) => b.textContent),
      back: !r.querySelector(".back").hidden,
      next: !r.querySelector(".next").hidden,
      prev: !r.querySelector(".prev").hidden,
      search: !r.querySelector(".search").hidden,
      status: r.querySelector(".status").textContent,
    };
  });
  const loaded = () => cat(() => new Promise((res) => {
    document.getElementById("catalog").addEventListener("fumi-catalog-load", () => res(true), { once: true });
    setTimeout(() => res(false), 5000);
  }));
  await page.waitForFunction(() => document.getElementById("catalog").catalog !== null, null, { timeout: 5000 }).catch(() => {});
  let v = await shown();
  check("opds root: navigation entries and search", v.title === "Test Library" && v.nav.join("|") === "New books|OPDS 2 shelf" && v.search && !v.back, JSON.stringify(v));
  let wait = loaded();
  await page.locator("fumi-catalog .nav a").first().click();
  await wait;
  v = await shown();
  check("opds acquisition feed: publications, formats, paging", v.title === "New books" && v.pubs.join("|") === "Eugene Onegin|A Tale of Two Cities" && v.buttons.join("|") === "Read|Read|MOBI" && v.back && v.next && !v.prev, JSON.stringify(v));
  wait = loaded();
  await page.locator("fumi-catalog .next").click();
  await wait;
  v = await shown();
  check("opds next page", v.pubs.join("|") === "Neko" && v.prev, JSON.stringify(v));
  wait = loaded();
  await page.locator("fumi-catalog .back").click();
  await wait;
  // The EPUB is preferred over the MOBI of the same book.
  const opened = await cat(async () => {
    const r = document.getElementById("reader");
    const ev = new Promise((res) => document.getElementById("catalog").addEventListener("fumi-catalog-open", (e) => res(e.detail.url), { once: true }));
    const ready = new Promise((res) => r.addEventListener("fumi-relocate", () => res(true), { once: true }));
    const buttons = [...document.getElementById("catalog").shadowRoot.querySelectorAll(".pub button")];
    buttons[1].click();
    const url = await ev;
    await ready;
    return { url, title: r.book?.title, format: r.book?.format };
  });
  check("opds Read opens the best format in the reader", opened.url.endsWith("/horizontal.epub") && opened.format === "epub", JSON.stringify(opened));
  wait = loaded();
  await page.locator("fumi-catalog input[type=search]").fill("whale");
  await page.locator("fumi-catalog .search button").click();
  await wait;
  v = await shown();
  const searched = await cat(() => document.getElementById("catalog").catalog.url);
  check("opds OpenSearch template", v.title === "Search results" && v.pubs.join("|") === "Moby-Dick" && /search\.xml\?q=whale&page=$/.test(searched), searched + " " + JSON.stringify(v));
  await cat(() => document.getElementById("catalog").load(new URL("../test/fixtures/opds/feed.json", location.href).href));
  v = await shown();
  const json = await cat(() => {
    const c = document.getElementById("catalog").catalog;
    return { groups: c.groups.map((g) => g.title), summary: c.groups[0].publications[0].summary, search: c.search };
  });
  check("opds 2 json: navigation, groups, templated search", v.title === "OPDS 2 shelf" && v.nav.join("|") === "New books" && v.pubs.join("|") === "縦書きテスト" && json.groups.join() === "Featured" && json.summary === "Vertical EPUB" && json.search?.templated, JSON.stringify({ v, json }));
  const url2 = await cat(async () => {
    const m = await import("../dist/fumi-catalog.js");
    return m.searchUrl(document.getElementById("catalog").catalog, "a b");
  });
  check("opds 2 search URL from the template", url2.endsWith("/opds/search.xml?query=a%20b"), url2);
  const bad = await cat(async () => {
    const c = document.getElementById("catalog");
    await c.load(new URL("../test/fixtures/opds/osd.xml", location.href).href).catch(() => {});
    return c.shadowRoot.querySelector(".status").textContent;
  });
  check("opds load errors are shown", /Could not load the catalog: not an OPDS feed/.test(bad), bad);
}

// 22e. Panel view: comic pages zoom panel by panel, in reading order.
{
  await open("panels.cbz");
  const state = () => reader(() => {
    const r = document.querySelector("fumi-reader");
    return { zoom: Math.round(r.zoom * 100) / 100, page: r.location.section ?? r.location.page, can: r.canPanelView };
  });
  const found = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    r.setAttribute("spread", "single");
    await new Promise((res) => setTimeout(res, 200));
    return r.panels(0);
  });
  // Right to left: the wide panel, then the right one, then the left one.
  const order = found.map((p) => `${Math.round(p.x * 100)},${Math.round(p.y * 100)}`).join(" ");
  check("panels detected in right-to-left order", found.length === 3 && found[1].x > found[2].x && found[0].w > 0.8, order);
  const steps = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    r.panelView = true;
    const seen = [];
    r.addEventListener("fumi-panel", (e) => seen.push(e.detail.panel));
    const out = [];
    for (let i = 0; i < 4; i++) {
      await r.next();
      await new Promise((res) => setTimeout(res, 450));
      const box = r.shadowRoot.querySelector(".spread").getBoundingClientRect();
      const host = r.getBoundingClientRect();
      out.push({ zoom: Math.round(r.zoom * 100) / 100, section: r.location.section, wide: Math.round(box.width / host.width * 10) / 10 });
    }
    return { out, seen };
  });
  const [a, b, c, d] = steps.out;
  check("panel view zooms into each panel, then turns the page", a.zoom > 1 && b.zoom > 1 && c.zoom > 1 && d.zoom === 1 && d.section === 1 && steps.seen.join() === "0,1,2", JSON.stringify(steps));
  const back = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    await r.prev();
    await new Promise((res) => setTimeout(res, 300));
    const s1 = { zoom: r.zoom, section: r.location.section };
    r.panelView = false;
    await r.next();
    await new Promise((res) => setTimeout(res, 300));
    return { s1, s2: { zoom: r.zoom, section: r.location.section } };
  });
  check("panel view goes back a page whole, and turns off", back.s1.zoom === 1 && back.s1.section === 0 && back.s2.zoom === 1 && back.s2.section === 1, JSON.stringify(back));
  const ui = await reader(() => {
    const r = document.querySelector("fumi-reader");
    return !r.shadowRoot.querySelector(".settings .panels")?.hidden;
  });
  check("settings offer panel view for comics", ui);
}

// 22f. Author-defined panels (fumi-panels.json): visited in the declared
// order, also where detection cannot split them; pages without an entry
// keep detection; invalid data falls back.
{
  await open("panels-author.cbz");
  const run = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    r.setAttribute("spread", "single");
    await new Promise((res) => setTimeout(res, 200));
    const round = (ps) => ps.map((p) => [p.x, p.y, p.w, p.h].map((v) => Math.round(v * 100)).join(",")).join(" ");
    const p0 = round(await r.panels(0));
    const p1 = (await r.panels(1)).length;
    r.panelView = true;
    const seen = [];
    r.addEventListener("fumi-panel", (e) => seen.push(`${e.detail.page}:${e.detail.panel}:${e.detail.source}`));
    const out = [];
    for (let i = 0; i < 5; i++) {
      await r.next();
      await new Promise((res) => setTimeout(res, 450));
      out.push({ zoom: Math.round(r.zoom * 100) / 100, section: r.location.section });
    }
    return { p0, p1, seen, out, book: "panelData" in r.book };
  });
  check("author panels: declared order, invalid panel ignored", run.p0 === "55,3,40,33 5,3,40,33 20,27,75,70", run.p0);
  check("author panels: a page without an entry is detected", run.p1 === 2, String(run.p1));
  check(
    "author panels: right-to-left panel view visits them in order, then the next page from its first panel",
    run.seen.join(" ") === "0:0:author 0:1:author 0:2:author 1:0:detected" && run.out[2].zoom > 1 && run.out[3].section === 1 && run.out[3].zoom === 1 && run.out[4].zoom > 1 && !run.book,
    JSON.stringify(run),
  );
  const swap = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    r.panelView = false;
    const round = async (i) => (await r.panels(i)).map((p) => Math.round(p.x * 100)).join(",");
    r.panelData = { fumiPanels: 1, pages: [{ page: 0, panels: [{ x: 0.5, y: 0, w: 0.5, h: 1 }, { x: 0, y: 0, w: 0.5, h: 1 }] }, { page: 1, panels: [] }] };
    const set = [await round(0), (await r.panels(1)).length];
    r.panelData = "{not json";
    const bad = await round(0);
    r.panelData = null;
    const back = await round(0);
    return { set, bad, back };
  });
  check("panelData overrides the book's file; unusable data and null fall back to it", swap.set.join() === "50,0,0" && swap.bad === "55,5,20" && swap.back === "55,5,20", JSON.stringify(swap));
  // A comic without metadata is as before, and open(…, { panels }) applies.
  await open("panels.cbz");
  const plain = await reader(async () => {
    const r = document.querySelector("fumi-reader");
    return { n: (await r.panels(0)).length, data: r.panelData };
  });
  check("a comic without fumi-panels.json is detected as before", plain.n === 3 && plain.data === null, JSON.stringify(plain));
}

// 23. Accessibility: axe-core finds no violations in the reader and its
// panels; the panel tabs work from the keyboard; pages have names.
{
  let axePath = null;
  try {
    axePath = require.resolve("axe-core/axe.min.js");
  } catch {
    console.log("skip accessibility audit (npm install axe-core to run it)");
  }
  if (axePath) {
    const axeSource = await fs.readFile(axePath, "utf8");
    const audit = async () => {
      await page.addScriptTag({ content: axeSource });
      return page.evaluate(async () => (await axe.run(document, { resultTypes: ["violations"] })).violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" >> ")).join(", ")}`));
    };
    for (const [file, theme] of [["horizontal.epub", ""], ["manga.cbz", "dark"], ["notes.epub", "sepia"], ["links.pdf", ""]]) {
      await open(file);
      if (theme) await page.evaluate((t) => document.querySelector("fumi-reader").setAttribute("theme", t), theme);
      const found = [...(await audit())];
      for (const act of ["toc", "settings"]) {
        await page.evaluate((a) => document.querySelector("fumi-reader").shadowRoot.querySelector(`[data-act="${a}"]`).click(), act);
        found.push(...(await audit()));
        await page.keyboard.press("Escape");
      }
      check(`no accessibility violations (${file}${theme ? `, ${theme}` : ""})`, found.length === 0, [...new Set(found)].join(" | "));
    }
    await page.goto(`${base}/demo/catalog.html?src=${encodeURIComponent(`${base}/test/fixtures/opds/new.xml`)}`);
    await page.waitForFunction(() => document.getElementById("catalog").catalog !== null, null, { timeout: 5000 }).catch(() => {});
    const found = await audit();
    check("no accessibility violations (catalog)", found.length === 0, [...new Set(found)].join(" | "));
  }
  await open("horizontal.epub");
  const tabs = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    r.shadowRoot.querySelector('[data-act="toc"]').click();
    await new Promise((res) => setTimeout(res, 50));
    return r.shadowRoot.activeElement?.dataset.tab;
  });
  await page.keyboard.press("ArrowRight");
  const after = await page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    const a = r.shadowRoot.activeElement;
    return { tab: a?.dataset.tab, selected: a?.getAttribute("aria-selected"), pane: [...r.shadowRoot.querySelectorAll("[data-pane]")].find((p) => !p.hidden)?.dataset.pane, loc: r.location.page };
  });
  check("panel tabs: focus, arrows move and select", tabs === "toc" && after.tab === "marks" && after.selected === "true" && after.pane === "marks" && after.loc === 0, JSON.stringify({ tabs, after }));
  await page.keyboard.press("Escape");
  await open("manga.cbz");
  const names = await page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    return { alt: r.shadowRoot.querySelector(".spread img")?.alt, frame: r.shadowRoot.querySelector("iframe:not(.back, .kept)").title, status: r.shadowRoot.querySelector(".status").getAttribute("aria-live") };
  });
  check("pages and the reader are named", names.alt === "Page 1" && names.frame === "Neko #1" && names.status === "polite", JSON.stringify(names));
}

// 24. Labels in the user's language: ui-lang picks Japanese, Chinese
// (Simplified / Traditional), Korean or English.
{
  await page.goto(`${base}/demo/index.html`);
  const labels = await page.evaluate(async () => {
    await customElements.whenDefined("fumi-reader");
    await import(new URL("../dist/fumi-catalog.js", location.href).href);
    const out = {};
    for (const lang of ["ja", "zh-CN", "zh-TW", "zh-Hant-HK", "ko-KR", "en", "fr"]) {
      const r = document.createElement("fumi-reader");
      r.setAttribute("ui-lang", lang);
      r.setAttribute("controls", "");
      document.body.append(r);
      const c = document.createElement("fumi-catalog");
      c.setAttribute("ui-lang", lang);
      document.body.append(c);
      const root = r.shadowRoot;
      out[lang] = [
        root.querySelector('[data-act="toc"]').getAttribute("aria-label"),
        root.querySelector('[data-attr="font-family"]').closest("label").firstChild.textContent.trim(),
        root.querySelector(".note-pop .close").textContent,
        c.shadowRoot.querySelector(".next").textContent,
      ].join("|");
      r.remove();
      c.remove();
    }
    return out;
  });
  const want = {
    ja: "目次|書体|閉じる|次へ ›",
    "zh-CN": "目录|字体|关闭|下一页 ›",
    "zh-TW": "目錄|字型|關閉|下一頁 ›",
    "zh-Hant-HK": "目錄|字型|關閉|下一頁 ›",
    "ko-KR": "목차|글꼴|닫기|다음 ›",
    en: "Contents|Font|Close|Next ›",
    fr: "Contents|Font|Close|Next ›",
  };
  check("labels follow ui-lang (ja, zh-Hans, zh-Hant, ko, en)", JSON.stringify(labels) === JSON.stringify(want), JSON.stringify(labels));
}

// 25. EPUBs behind other bytes (text, another ZIP) are still EPUBs, from a
// File and from a URL; a damaged one fails cleanly. CJK books first.
{
  await page.goto(`${base}/demo/index.html`);
  const openAs = (file, how, options) => page.evaluate(async ([src, how, options]) => {
    localStorage.clear();
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    try {
      const source = how === "file" ? new File([await (await fetch(src)).blob()], src.split("/").pop()) : src;
      await r.open(source, options);
    } catch (err) {
      return { error: String(err.message ?? err) };
    }
    // Let the page's resources finish loading before the next book replaces
    // them (their blob URLs are revoked then).
    let doc;
    for (let i = 0; i < 40; i++) {
      doc = r.shadowRoot.querySelector("iframe:not(.back, .kept)")?.contentDocument;
      if (doc?.readyState === "complete" && [...doc.images].every((img) => img.complete)) break;
      await new Promise((res) => setTimeout(res, 50));
    }
    await new Promise((res) => setTimeout(res, 100));
    const b = r.book;
    return {
      format: b.format,
      title: b.title,
      direction: b.direction,
      sections: b.sections.length,
      partial: !!b.partial,
      shown: !!doc?.body?.textContent.trim(),
      wm: doc?.body ? getComputedStyle(doc.body).writingMode : "",
    };
  }, [`${base}/test/fixtures/${file}`, how, options]);
  const want = {
    vertical: { title: "縦書きテスト", direction: "rtl", sections: 2, wm: "vertical-rl" },
    "zh-vertical": { title: "紅樓夢", direction: "rtl", sections: 2, wm: "vertical-rl" },
    horizontal: { title: "Horizontal test", sections: 2 },
    big: { title: "Big book", sections: 10 },
  };
  let passed = 0;
  let total = 0;
  for (const [book, w] of Object.entries(want)) {
    for (const file of [`${book}.epub`, `prefixed-text-${book}.epub`, `prefixed-zip-${book}.epub`]) {
      for (const how of ["file", "url"]) {
        const options = how === "url" && book === "big" ? { partial: true } : undefined;
        const got = await openAs(file, how, options);
        const ok = got.format === "epub" && got.shown && Object.entries(w).every(([k, v]) => got[k] === v) && (!options || got.partial);
        total++;
        if (ok) passed++;
        else check(`EPUB detected: ${file} (${how})`, false, JSON.stringify(got));
      }
    }
  }
  check("EPUBs behind other bytes open as EPUB, from a File and a URL", passed === total, `${passed}/${total}`);
  const broken = [await openAs("broken.epub", "file"), await openAs("broken.epub", "url")];
  check("a damaged EPUB fails with an error", broken.every((b) => b.error), JSON.stringify(broken));
  const after = await openAs("zh-vertical.epub", "url");
  check("the reader works after a damaged file", after.title === "紅樓夢" && after.shown, JSON.stringify(after));
}

// 26. A book's script never runs, even from an image opened on its own, and a
// URL with a stray "%" still opens.
{
  await fs.copyFile(path.join(pkg, "test/fixtures/hostile.epub"), path.join(pkg, "test/fixtures/100%.epub"));
  const { meta } = await open("100%25.epub");
  check("a URL with a stray % opens", meta.title === "Hostile", meta.title);
  const got = await page.evaluate(async () => {
    const doc = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument;
    const read = async (id) => {
      const res = await fetch(doc.getElementById(id).src);
      return { type: res.headers.get("content-type"), text: await res.text() };
    };
    return { svg: await read("svg"), html: await read("page"), href: doc.getElementById("js").getAttribute("href") };
  });
  check(
    "an SVG image keeps no script",
    got.svg.type === "image/svg+xml" && got.svg.text.includes("<rect") && !/script|onload|iframe|<set|xml-stylesheet/i.test(got.svg.text),
    JSON.stringify(got.svg),
  );
  check("an HTML resource is not served as a page", got.html.type === "application/octet-stream", got.html.type);
  check("javascript: links are removed", got.href === null, String(got.href));
  const src = await page.evaluate(() => document.querySelector("fumi-reader").shadowRoot.querySelector("iframe:not(.back, .kept)").contentDocument.getElementById("svg").src);
  await page.evaluate((u) => void (window.__tab = window.open(u)), src);
  await page.waitForTimeout(300);
  const ran = await page.evaluate(() => window.__tab.__pwned ?? window.__pwned ?? null);
  check("the SVG opened in a tab runs nothing", ran === null, String(ran));
  await page.evaluate(() => window.__tab.close());
}

// The next chapter is laid out in a hidden frame and swapped in.
{
  await page.goto(`${base}/demo/index.html`);
  await page.evaluate(() => localStorage.clear());
  const got = await page.evaluate(async () => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    r.setAttribute("animation", "none");
    const chapter = `［＃改ページ］\n${"　吾輩は猫である。名前はまだ無い。\n".repeat(120)}`;
    await r.open(new TextEncoder().encode(`題\n著者\n\n${chapter.repeat(4)}`), { format: "aozora" });
    const root = r.shadowRoot;
    const wait = (ms) => new Promise((f) => setTimeout(f, ms));
    const toEnd = async (section) => {
      await r.goTo({ section, page: "last" });
      for (let i = 0; i < 100 && !root.querySelector("iframe.back")?.contentDocument?.body?.textContent; i++) await wait(50);
      await wait(100);
    };
    await toEnd(1);
    const back = root.querySelector("iframe.back");
    const out = { hidden: back && getComputedStyle(back).visibility, first: root.querySelector("iframe:not(.back, .kept)") !== back };
    r.focus();
    await r.next();
    out.swapped = root.querySelector("iframe:not(.back, .kept)") === back && r.iframe === back;
    out.frames = root.querySelectorAll("iframe").length;
    out.at = [r.location.section, r.location.page];
    out.focus = root.activeElement === back || document.activeElement === r;
    out.wm = getComputedStyle(r.iframe.contentDocument.body).writingMode;
    await r.next();
    out.turned = r.location.page;
    // Turning back swaps the chapter before back in, still laid out.
    await r.prev();
    const kept = root.querySelector("iframe.kept");
    out.keptBefore = Boolean(kept);
    await r.prev();
    out.backAt = [r.location.section, r.location.page === r.location.pages - 1];
    out.backSwap = r.iframe === kept && root.querySelector("iframe:not(.back, .kept)") === kept;
    await r.next();
    out.again = [r.location.section, r.location.page];
    out.againSwap = r.iframe === back;
    // A new size drops the frame that was laid out for the old one.
    await toEnd(2);
    r.style.width = "600px";
    await wait(300);
    await r.next();
    const doc = r.iframe.contentDocument;
    out.resized = [r.location.section, r.location.page, Math.abs(doc.documentElement.clientWidth - r.iframe.clientWidth) <= 1];
    r.style.width = "";
    return out;
  });
  check("the next chapter is prepared out of sight", got.hidden === "hidden" && got.first, JSON.stringify(got));
  check("turning into it swaps the frames", got.swapped && got.frames === 2 && got.at[0] === 2 && got.at[1] === 0, JSON.stringify(got));
  check("the swapped frame keeps focus, layout and paging", got.focus && got.wm === "vertical-rl" && got.turned === 1, JSON.stringify(got));
  check("turning back into the chapter before swaps it in, and forward again", got.keptBefore && got.backSwap && got.backAt[0] === 1 && got.backAt[1] && got.again[0] === 2 && got.again[1] === 0 && got.againSwap, JSON.stringify(got));
  check("a resize drops the prepared chapter", got.resized[0] === 3 && got.resized[1] === 0 && got.resized[2], JSON.stringify(got));
}

// The published types (dist/*.d.ts) name only members the elements have.
{
  const members = async (file, cls) => {
    const dts = await fs.readFile(path.join(pkg, "dist", file), "utf8");
    const body = dts.slice(dts.indexOf(`export class ${cls} extends HTMLElement {`), dts.indexOf("\n}\n", dts.indexOf(`export class ${cls}`)));
    return [...new Set([...body.matchAll(/^ {2}(?:static |readonly )*(\w+)[?]?[(:<]/gm)].map((m) => m[1]))];
  };
  await page.goto(`${base}/demo/catalog.html`);
  const missing = await page.evaluate(
    ([reader, catalog]) => {
      const gone = (tag, names) => {
        const C = customElements.get(tag);
        const el = document.createElement(tag);
        return names.filter((n) => !(n in el) && !(n in C)).map((n) => `${tag}.${n}`);
      };
      return [...gone("fumi-reader", reader), ...gone("fumi-catalog", catalog)];
    },
    [await members("fumi-reader.d.ts", "FumiReader"), await members("fumi-catalog.d.ts", "FumiCatalog")],
  );
  check("typed members exist on the elements", missing.length === 0, missing.join(", "));
}

// Markup crafted to get past the sanitizer.
{
  // Only requests the page's policy lets out reach the route.
  const away = [];
  const elsewhere = "http://book.invalid/**";
  await page.route(elsewhere, (route) => {
    away.push(route.request().url());
    return route.fulfill({ contentType: "image/gif", body: Buffer.from("R0lGODlhAQABAAAAACw=", "base64") });
  });
  const before = errors.length;
  await open("crafted.epub");
  const current = () => page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    const doc = r.iframe.contentDocument;
    const handlers = [...doc.querySelectorAll("*")].flatMap((el) => Element.prototype.getAttributeNames.call(el)).filter((n) => /^on/i.test(n));
    return { handlers, csp: doc.head.firstElementChild?.getAttribute("content") ?? "", url: r.iframe.src };
  });
  const first = await current();
  check("HTML that changes when read again keeps no handler", first.handlers.length === 0 && first.csp.includes("script-src 'none'"), JSON.stringify(first));
  await page.evaluate(() => document.querySelector("fumi-reader").goTo({ section: 1, page: 0 }));
  const second = await current();
  check("a control named attributes hides no handler", second.handlers.length === 0, JSON.stringify(second));
  await page.evaluate(() => {
    const doc = document.querySelector("fumi-reader").iframe.contentDocument;
    doc.getElementById("svglink").dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
  await page.waitForTimeout(300);
  const after = await current();
  check("an SVG link does not move the frame", after.url === second.url, after.url);
  check("remote images load by default", away.includes("http://book.invalid/pixel.png"), away.join(" "));
  away.length = 0;
  await page.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    r.setAttribute("remote-content", "block");
    await r.open(src);
    await r.goTo({ section: 1, page: 0 });
  }, `${base}/test/fixtures/crafted.epub`);
  await page.waitForTimeout(300);
  check("remote-content=block loads nothing from outside", away.length === 0, away.join(" "));
  const ran = await page.evaluate(() => window.__pwned ?? null);
  check("the crafted book ran nothing", ran === null, String(ran));
  await page.unroute(elsewhere);
  // Blocked loads are logged as errors: those are the point.
  const rest = errors.splice(before).filter((e) => !/Content Security Policy/.test(e));
  errors.push(...rest);
}

// The whole text with its places.
{
  const all = () => page.evaluate(async () => {
    const out = [];
    for await (const b of document.querySelector("fumi-reader").textBlocks()) out.push(b);
    return out;
  });
  // What goTo(block) marks, and whether it is on screen.
  const mark = (block) => page.evaluate(async (b) => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(b);
    const win = r.iframe.contentWindow;
    const [range] = win.CSS.highlights.get("fumi-target") ?? [];
    const box = range?.getClientRects()[0];
    return {
      section: r.location.section,
      text: range?.toString() ?? "",
      visible: Boolean(box && box.left >= -1 && box.right <= win.innerWidth + 1 && box.top >= -1 && box.bottom <= win.innerHeight + 1),
    };
  }, block);

  await open("sds.docx");
  const docx = await all();
  const at = (t) => docx.find((b) => b.text === t);
  check("textBlocks: docx paragraphs and cells in order", docx.map((b) => b.text).join("|") === "3. 組成及び成分情報|成分名|CAS番号|濃度|エタノール|64-17-5|60%|水|7732-18-5|40%|以上", docx.map((b) => b.text).join("|"));
  check("textBlocks: cells of a row stay together", JSON.stringify(at("64-17-5")?.table) === '{"id":0,"row":1,"column":1}' && at("エタノール")?.table.row === 1 && !at("以上").table, JSON.stringify(at("64-17-5")));
  const cas = await mark(at("7732-18-5"));
  check("goTo(block) marks it", cas.text === "7732-18-5" && cas.visible, JSON.stringify(cas));
  const cleared = await page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    r.clearSearch();
    return r.iframe.contentWindow.CSS.highlights.has("fumi-target");
  });
  check("clearSearch() removes the mark", !cleared);

  const away = [];
  const elsewhere = "http://book.invalid/**";
  await page.route(elsewhere, (route) => {
    away.push(route.request().url());
    return route.abort();
  });
  const before = errors.length;
  await page.goto(`${base}/demo/index.html`);
  await page.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    r.setAttribute("remote-content", "block");
    await r.open(src);
  }, `${base}/test/fixtures/cells.html`);
  const html = await all();
  check("textBlocks: ruby readings left out, lines part at <br>", html[0]?.text === "硫酸を含む" && html[1]?.text === "二行目", JSON.stringify(html.slice(0, 2)));
  const cells = Object.fromEntries(html.filter((b) => b.table).map((b) => [b.text, `${b.table.row},${b.table.column}`]));
  check("textBlocks: rowspan and colspan counted", JSON.stringify(cells) === '{"甲":"0,0","乙":"0,1","丙":"1,1","丁":"1,2"}', JSON.stringify(cells));
  const ruby = await mark(html[0]);
  check("goTo(block) over ruby marks the whole line", ruby.text.startsWith("硫酸") && ruby.text.endsWith("を含む"), ruby.text);
  check("textBlocks fetches nothing from outside", away.length === 0, away.join(" "));
  await page.unroute(elsewhere);
  const rest = errors.splice(before).filter((e) => !/Content Security Policy/.test(e));
  errors.push(...rest);

  // Every block of a book leads back to its own text, also in later
  // sections, and in vertical writing.
  for (const file of ["neko-sjis.txt", "vertical.epub"]) {
    const { meta } = await open(file);
    const blocks = await all();
    const pick = [blocks[1], blocks[Math.floor(blocks.length / 2)], blocks.at(-1)];
    const marks = [];
    for (const b of pick) marks.push(await mark(b));
    const plain = (s) => s.replace(/\s+/g, "");
    check(`${file}: goTo(block) shows and marks each block`, blocks.length > 3 && marks.every((m, i) => m.section === pick[i].section && m.visible && plain(m.text).includes(plain(pick[i].text).slice(0, 2))), JSON.stringify({ n: blocks.length, sections: meta.sections.length, marks }));
  }

  await open("sample.pdf");
  const lines = await all();
  check("textBlocks: PDF lines with boxes", lines.length > 0 && lines.every((l) => l.text && l.rect.width > 0 && l.rect.x + l.rect.width <= 1.01) && lines.at(-1).section > 0, JSON.stringify(lines.slice(0, 2)));
  const last = lines.at(-1);
  const found = await page.evaluate(async (b) => {
    const r = document.querySelector("fumi-reader");
    await r.goTo(b);
    const marks = r.shadowRoot.querySelectorAll(".found").length;
    r.clearSearch();
    return { section: r.location.section, shown: r.location.shown, marks, left: r.shadowRoot.querySelectorAll(".found").length };
  }, last);
  check("goTo(block) marks a PDF line", found.shown.includes(last.section) && found.marks === 1 && found.left === 0, JSON.stringify(found));

  await open("manga.cbz");
  check("textBlocks: comics have no text", (await all()).length === 0);
}

// A worker or WASM file that cannot be loaded (a bundler left it out, the
// server answers with its HTML fallback) rejects open() rather than hanging.
{
  const context = await browser.newContext();
  const p = await context.newPage();
  const attempt = (src) => p.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    let events = 0;
    r.addEventListener("fumi-error", () => events++, { once: true });
    const hung = new Promise((resolve) => setTimeout(() => resolve("still open after 8 s"), 8000));
    const result = await Promise.race([r.open(src).then(() => "opened", (e) => e.message), hung]);
    return { result, events };
  }, src);
  const book = `${base}/test/fixtures/neko-sjis.txt`;
  for (const [name, pattern] of [["the worker", "**/dist/worker.js"], ["a worker module", "**/wasm/fumi_wasm.js"], ["the WASM file", "**/fumi_wasm_bg.wasm"]]) {
    await context.route(pattern, (route) => route.fulfill({ contentType: "text/html", body: "<!DOCTYPE html>" }));
    await p.goto(`${base}/demo/index.html`);
    await p.evaluate(() => customElements.whenDefined("fumi-reader"));
    const failed = await attempt(book);
    check(`open() rejects when ${name} cannot be loaded`, failed.result.startsWith("cannot load") && failed.events === 1, JSON.stringify(failed));
    await context.unroute(pattern);
    const again = await attempt(book);
    check(`and works once ${name} is there again`, again.result === "opened", JSON.stringify(again));
  }
  await context.close();
}

check("no page errors", errors.length === 0, errors.join(" | "));
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
