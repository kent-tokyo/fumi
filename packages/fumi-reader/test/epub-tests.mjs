// EPUB rendering checks after the W3C EPUB Reading Systems tests
// (https://w3c.github.io/epub-tests/), rebuilt by make_fixtures.py into
// test/fixtures/w3c/ and named after the tests they follow. The expected
// results are fixed here and checked in every engine.
// Usage: node test/epub-tests.mjs [chromium|webkit|firefox]
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const playwright = require("playwright");
const engine = process.argv[2] || "chromium";
const pkg = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip" };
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

const browser = await playwright[engine].launch();
const page = await browser.newPage({ viewport: { width: 900, height: 640 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

let failed = 0;
function check(name, cond, info = "") {
  console.log(`${cond ? "ok  " : "FAIL"} [${engine}] ${name}${info ? ` (${info})` : ""}`);
  if (!cond) failed++;
}

async function open(name, viewport = { width: 900, height: 640 }) {
  await page.setViewportSize(viewport);
  await page.goto(`${base}/demo/index.html`);
  await page.evaluate(() => localStorage.clear());
  return page.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    await r.open(src);
    return r.book;
  }, `${base}/test/fixtures/w3c/${name}.epub`);
}

/** Runs `fn(doc, reader)` against the shown section's document. */
const inFrame = (fn) =>
  page.evaluate(`(${fn})(document.querySelector("fumi-reader").shadowRoot.querySelector("iframe").contentDocument, document.querySelector("fumi-reader"))`);

const shown = () =>
  page.evaluate(() => {
    const r = document.querySelector("fumi-reader");
    const kids = [...r.shadowRoot.querySelector(".spread").children].filter((e) => !e.classList.contains("pending"));
    return { shown: r.location.shown, xs: kids.map((e) => Math.round(e.getBoundingClientRect().left)) };
  });

// ---- OCF: font obfuscation ----
for (const [name, want] of [
  ["ocf-font_obfuscation", "loaded"],
  ["ocf-font_obfuscation-adobe", "loaded"],
  ["ocf-font_obfuscation-bis", "error"],
]) {
  await open(name);
  const st = await inFrame(async (doc) => {
    await doc.fonts.ready;
    const face = [...doc.fonts].find((f) => f.family.replace(/"/g, "") === "Obf");
    if (face && face.status === "unloaded") await face.load().catch(() => {});
    return face?.status ?? "missing";
  });
  check(`${name}: font ${want}`, st === want, st);
}

// ---- CJK vertical writing with the prefixed -epub- / -webkit- properties ----
for (const [name, lang] of [
  ["css-epub-vertical-ja", "ja"],
  ["css-webkit-vertical-zh", "zh-Hant"],
]) {
  const meta = await open(name);
  check(`${name}: right-to-left without page-progression-direction`, meta.direction === "rtl", meta.direction);
  const st = await inFrame((doc) => {
    const cs = (id) => (doc.getElementById(id) ? getComputedStyle(doc.getElementById(id)) : null);
    const prop = (id, p) => cs(id)?.getPropertyValue(p) || cs(id)?.getPropertyValue(`-webkit-${p}`) || "";
    const tcy = doc.getElementById("tcy").getBoundingClientRect();
    const em = doc.getElementById("boten").getBoundingClientRect();
    return {
      wm: getComputedStyle(doc.body).writingMode,
      // WebKit may report only its own -webkit-text-combine.
      combine: prop("tcy", "text-combine-upright") || (cs("tcy")?.getPropertyValue("-webkit-text-combine") === "horizontal" ? "all" : ""),
      // Tate-chu-yoko sets the digits across a single em of the column.
      tcy: [Math.round(tcy.width), Math.round(tcy.height)],
      em: [Math.round(em.width), Math.round(em.height)],
      inline: prop("tcy-inline", "text-combine-upright") || (cs("tcy-inline")?.getPropertyValue("-webkit-text-combine") === "horizontal" ? "all" : "absent"),
      emphasis: prop("boten", "text-emphasis-style"),
      orientation: prop("upright", "text-orientation") || "absent",
      lang: doc.documentElement.lang,
    };
  });
  check(`${name}: css-epub-writing-mode`, st.wm === "vertical-rl", st.wm);
  check(`${name}: css-epub-text-combine-horizontal`, st.combine === "all" && st.tcy[1] < st.tcy[0] * 1.6, JSON.stringify(st));
  check(`${name}: css-epub-text-emphasis`, /sesame|dot/.test(st.emphasis), st.emphasis);
  check(`${name}: lang`, st.lang === lang, st.lang);
  if (name === "css-epub-vertical-ja") {
    check(`${name}: tate-chu-yoko from a style attribute`, st.inline === "all", st.inline);
    check(`${name}: css-epub-text-orientation`, st.orientation === "upright", st.orientation);
    // Ruby sits to the right of its base in vertical-rl text.
    const ruby = await inFrame((doc) => {
      const r = doc.querySelector("ruby");
      const rt = r.querySelector("rt").getBoundingClientRect();
      const base = r.firstChild;
      const range = doc.createRange();
      range.selectNodeContents(base);
      const b = range.getBoundingClientRect();
      // Centres: engines differ in how far the text boxes' leading overlaps.
      return { rt: Math.round(rt.left + rt.width / 2), base: Math.round(b.left + b.width / 2), half: Math.round(b.width / 2) };
    });
    check(`${name}: ruby to the right of the base`, ruby.rt > ruby.base + ruby.half / 2, JSON.stringify(ruby));
    // nav-activation: a TOC link to a fragment deep in the chapter shows it.
    await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[1].href);
    await page.waitForTimeout(200);
    const nav = await inFrame((doc, r) => {
      const t = doc.getElementById("deep").getBoundingClientRect();
      const w = doc.defaultView.innerWidth;
      const h = doc.defaultView.innerHeight;
      return { loc: r.location, inView: t.right > 0 && t.left < w && t.top >= 0 && t.top < h };
    });
    check(`${name}: nav-activation shows the fragment`, nav.loc.section === 0 && nav.loc.page > 0 && nav.inView, JSON.stringify(nav));
    await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[2].href);
    const next = await inFrame((doc, r) => ({ section: r.location.section, page: r.location.page, wm: getComputedStyle(doc.body).writingMode }));
    check(`${name}: nav-activation into another section`, next.section === 1 && next.page === 0 && next.wm === "vertical-rl", JSON.stringify(next));
  }
}

// ---- Package: page progression ----
for (const [name, want] of [
  ["pkg-spine-progression-default", "rtl"],
  ["pkg-spine-progression_ltr", "ltr"],
  ["pkg-spine-progression_rtl", "rtl"],
]) {
  const meta = await open(name);
  check(`${name}: ${want}`, meta.direction === want, meta.direction);
}

// ---- Fixed layout: rendition:spread and page-spread-* ----
const portrait = { width: 700, height: 900 };
const landscape = { width: 1000, height: 640 };
for (const [name, view, wantSecond] of [
  ["lay-fxl-spread-none", landscape, [1]],
  ["lay-fxl-spread-both", portrait, [1, 2]],
  ["lay-fxl-spread-landscape", portrait, [1]],
  ["lay-fxl-spread-landscape", landscape, [1, 2]],
  ["lay-fxl-spread-default", landscape, [1, 2]],
]) {
  await open(name, view);
  const first = await shown();
  await page.evaluate(() => document.querySelector("fumi-reader").next());
  const second = await shown();
  const label = `${name} ${view.width > view.height ? "landscape" : "portrait"}`;
  check(`${label}: cover alone`, JSON.stringify(first.shown) === "[0]", JSON.stringify(first));
  check(`${label}: then ${JSON.stringify(wantSecond)}`, JSON.stringify(second.shown) === JSON.stringify(wantSecond), JSON.stringify(second));
  if (wantSecond.length === 2) check(`${label}: right page first (rtl)`, second.xs[0] > second.xs[1], JSON.stringify(second.xs));
}
{
  await open("fxl-page-spread-center", landscape);
  const seen = [];
  for (let i = 0; i < 4; i++) {
    seen.push((await shown()).shown);
    await page.evaluate(() => document.querySelector("fumi-reader").next());
  }
  check("fxl-page-spread-center: centered page alone", JSON.stringify(seen) === "[[0],[1],[2],[3,4]]", JSON.stringify(seen));
}

// ---- Navigation ----
{
  const meta = await open("nav-spine_in-spine");
  check("nav-spine_in-spine: toc reachable", meta.toc.length === 1 && meta.toc[0].label === "One", JSON.stringify(meta.toc));
  await page.evaluate((h) => document.querySelector("fumi-reader").goTo(h), meta.toc[0].href);
  const loc = await inFrame((doc, r) => ({ section: r.location.section, h1: doc.querySelector("h1")?.textContent }));
  check("nav-spine_in-spine: toc link activates", loc.section === 1 && loc.h1 === "One", JSON.stringify(loc));
}

check("no page errors", errors.length === 0, errors.join(" | "));
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
