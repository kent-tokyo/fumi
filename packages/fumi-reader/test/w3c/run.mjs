// Runs fumi against the W3C EPUB Reading Systems tests
// Results are recorded in expected.json and listed in RESULTS.md (node test/w3c/report.mjs --expected).
// (https://w3c.github.io/epub-tests/) as published: the books that
// fetch.py packs from w3c/epub-tests, unchanged. Each test ID gets
// true (pass), false (fail) or null (not applicable or not checked by a
// machine: audio, consent dialogs, scripting, EPUBCheck-only tests…), in
// the W3C implementation report format.
//
// Usage: node test/w3c/run.mjs <chromium|webkit|firefox> [--update] [test-id-prefix…]
//   Writes test/w3c/results/<engine>.json. Fails when a test that
//   expected.json records as passing in this engine no longer passes;
//   --update records the results as the new expectations instead.
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const playwright = require("playwright");
const args = process.argv.slice(2);
const engine = args.find((a) => !a.startsWith("-")) || "chromium";
const update = args.includes("--update");
const only = args.filter((a) => !a.startsWith("-") && a !== engine);
const here = path.dirname(fileURLToPath(import.meta.url));
const pkg = path.resolve(here, "../..");
const books = path.join(pkg, "test/fixtures/w3c-suite");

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
// Books must never reach the network (some tests link to w3.org).
const context = await browser.newContext({ viewport: { width: 1000, height: 640 } });
await context.route(/^https?:\/\/(?!127\.0\.0\.1)/, (route) => route.abort());
const page = await context.newPage();
let errors = [];
// "ResizeObserver loop completed with undelivered notifications" is the
// browser's benign notice that a relayout resized the page again within one
// frame; WebKit reports it now and then. It is no error of the book or fumi.
page.on("pageerror", (e) => {
  if (!/^ResizeObserver loop/.test(e.message)) errors.push(e.message);
});

const LANDSCAPE = { width: 1000, height: 640 };
const PORTRAIT = { width: 640, height: 900 };

/** Opens a test book; resolves to its metadata, or `{ error }`. */
async function open(name, viewport = LANDSCAPE) {
  await page.setViewportSize(viewport);
  await page.goto(`${base}/demo/index.html`);
  await page.evaluate(() => localStorage.clear());
  return page.evaluate(async (src) => {
    const r = document.querySelector("fumi-reader");
    await customElements.whenDefined("fumi-reader");
    try {
      await r.open(src);
    } catch (e) {
      return { error: String(e?.message || e) };
    }
    const b = r.book;
    return { ...b, sections: b.sections.map((s) => s.href ?? s.path ?? s) };
  }, `${base}/test/fixtures/w3c-suite/${name}.epub`);
}

const reader = (fn, arg) => page.evaluate(`(${fn})(document.querySelector("fumi-reader"), ${JSON.stringify(arg ?? null)})`);
/** Runs `fn(doc, win, reader)` in the shown section (reflowable books). */
async function inFrame(fn, arg) {
  await page.waitForFunction(() => {
    const d = document.querySelector("fumi-reader").shadowRoot.querySelector(".page iframe")?.contentDocument;
    return d && d.readyState === "complete" && (d.body || d.documentElement.localName === "svg");
  });
  return page.evaluate(
    `(async () => { const r = document.querySelector("fumi-reader"); const f = r.shadowRoot.querySelector(".page iframe"); await f.contentDocument.fonts.ready; return (${fn})(f.contentDocument, f.contentWindow, r, ${JSON.stringify(arg ?? null)}); })()`,
  );
}
const goTo = async (target) => {
  await reader((r, t) => r.goTo(t), target);
  await page.waitForTimeout(50);
};
/** Fixed layout: the spreads, each the sections on it with their left x and frame size. */
async function spreads(n) {
  const out = [];
  for (let i = 0; i < n; i++) {
    // Let resize observers settle (the page area shrinks once the status line shows).
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 50)))));
    out.push(
      await reader(async (r) => {
        const kids = [...r.shadowRoot.querySelector(".spread").children].filter((e) => !e.classList.contains("pending"));
        const frames = kids.map((k) => k.querySelector("iframe"));
        return {
          shown: r.location.shown,
          xs: kids.map((e) => Math.round(e.getBoundingClientRect().left)),
          rects: kids.map((e) => {
            const b = e.getBoundingClientRect();
            return [Math.round(b.width), Math.round(b.height)];
          }),
          inner: frames.map((f) => (f?.contentWindow ? [f.contentWindow.innerWidth, f.contentWindow.innerHeight] : null)),
          box: [r.spreadBox.clientWidth, r.spreadBox.clientHeight],
          left: Math.round(r.spreadBox.getBoundingClientRect().left),
        };
      }),
    );
    if (out.at(-1).shown.includes(n - 1)) break;
    await reader((r) => r.next());
  }
  return out;
}
const paired = (ss) => ss.some((s) => s.shown.length === 2);
/** Where section `i` is shown: "left" or "right" of its spread, or "center" alone in the middle. */
function side(ss, i) {
  const s = ss.find((x) => x.shown.includes(i));
  if (!s) return "missing";
  const k = s.shown.indexOf(i);
  if (s.shown.length === 2) return s.xs[k] < s.xs[1 - k] ? "left" : "right";
  const mid = s.xs[k] - s.left + s.rects[k][0] / 2;
  return Math.abs(mid - s.box[0] / 2) < 16 ? "center" : mid < s.box[0] / 2 ? "left" : "right";
}

// ---- Checks, by test ID. Each returns true / false / null and a note. ----
const N = (note) => ({ result: null, note });
const ok = (cond, info) => ({ result: !!cond, note: (typeof info === "string" ? info : JSON.stringify(info) ?? "").replace(/\s+/g, " ").trim() });

/** The book opens and its first section shows text matching `re`. */
const opensWith = (re) => async (meta) => {
  if (meta.error) return ok(false, meta.error);
  const text = meta.fixedLayout ? await fxlText(0) : await inFrame((d) => d.body.textContent);
  return ok(re.test(text), text.slice(0, 80));
};
const fxlText = (i) => reader((r, i) => r.shadowRoot.querySelectorAll(".spread iframe")[i]?.contentDocument?.body?.textContent || "", i);

/** An `@font-face` from the book is used: loaded (`want` "loaded") or rejected ("error"). */
const fontFace = (want) => async () => {
  const st = await inFrame(async (doc) => {
    const own = [...doc.fonts];
    for (const f of own) if (f.status === "unloaded") await f.load().catch(() => {});
    return own.map((f) => `${f.family}:${f.status}`);
  });
  return ok(st.length > 0 && st.every((s) => s.endsWith(`:${want}`)), st.join(","));
};

/** An image in the first section decoded. */
const imageShown = async () => {
  const imgs = await inFrame(async (doc) => {
    const list = [...doc.images];
    await Promise.all(list.map((i) => i.decode().catch(() => {})));
    return list.map((i) => i.naturalWidth);
  });
  return ok(imgs.length > 0 && imgs.every((w) => w > 0), imgs);
};

/** Fixed-layout page size from the viewport meta: page `i` laid out at w×h. */
const icb = (sizes) => async (meta) => {
  if (!meta.fixedLayout) return ok(false, "not fixed layout");
  const ss = await spreads(meta.sections.length);
  const inner = [];
  for (const s of ss) s.shown.forEach((sec, k) => (inner[sec] = s.inner[k]));
  return ok(sizes.every((want, i) => (want === "box" ? inner[i] && Math.abs(inner[i][0] - ss[0].box[0]) < 4 && Math.abs(inner[i][1] - ss[0].box[1]) < 4 : JSON.stringify(inner[i]) === JSON.stringify(want))), { inner, box: ss[0].box });
};

/** Mixed layouts: section `i` shown fixed (`true`) or reflowable (`false`). */
const layoutOf = (expect) => async (meta) => {
  const got = [];
  for (const [i] of expect) {
    await goTo({ section: i });
    got.push(await reader((r) => "spread" in r.location));
  }
  return ok(expect.every(([, want], k) => got[k] === want), { want: expect, got });
};

const CHECKS = {
  // ---- Content documents and fonts ----
  "cnt-css-fonts_ot": fontFace("loaded"),
  "cnt-css-fonts_tt": fontFace("loaded"),
  "cnt-css-fonts_woff": fontFace("loaded"),
  "cnt-css-fonts_woff2": fontFace("loaded"),
  "ocf-font_obfuscation": fontFace("loaded"),
  "ocf-font_obfuscation_bis": fontFace("error"),
  "cnt-mathml-support": async () => {
    const r = await inFrame((doc) => {
      const sup = doc.getElementsByTagNameNS("http://www.w3.org/1998/Math/MathML", "msup")[0];
      if (!sup) return null;
      const [b, e] = [...sup.children].map((c) => c.getBoundingClientRect());
      return { raised: e.top < b.top, w: b.width };
    });
    return ok(r && r.raised && r.w > 0, r);
  },
  "cnt-svg-embedded": async () => {
    const w = await inFrame((doc) => doc.querySelector("svg")?.getBoundingClientRect().width || 0);
    return ok(w > 0, `width ${w}`);
  },
  "cnt-svg-support": async () => svgSpine(),
  "cnt-svg-css": async () => {
    const r = await svgSpine();
    if (!r.result) return r;
    const fill = await inFrame((doc) => [...doc.querySelectorAll("[class]")].map((e) => getComputedStyle(e).fill).join(","));
    return ok(/rgb/.test(fill), fill);
  },
  "cnt-svg-css-inclusion": async () => {
    const fill = await inFrame((doc) => getComputedStyle(doc.querySelector(".fil0")).fill);
    return ok(/url\(/.test(fill), fill);
  },
  "cnt-svg-css-reference": imageShown,
  "cnt-xhtml-support": opensWith(/Test passes if you see this/),

  // ---- Prefixed EPUB CSS (CJK typesetting first) ----
  "css-epub-writing-mode": async () => {
    const got = [];
    for (const i of [0, 1, 2]) {
      await goTo({ section: i });
      got.push(await inFrame((doc) => getComputedStyle(doc.querySelector("p")).writingMode));
    }
    return ok(got.join() === "horizontal-tb,vertical-rl,vertical-lr", got);
  },
  "css-epub-text-combine-horizontal": async () => {
    const r = await inFrame((doc) => {
      const one = (sel) => {
        const el = doc.querySelector(sel);
        const b = el.getBoundingClientRect();
        const cs = getComputedStyle(el);
        const v = cs.getPropertyValue("text-combine-upright") || (cs.getPropertyValue("-webkit-text-combine") === "horizontal" ? "all" : "none");
        return { v, tall: b.height > b.width * 1.6 };
      };
      return {
        wm: getComputedStyle(doc.body).writingMode,
        none: one(".epub-text-combine-horizontal-none"),
        all: one(".epub-text-combine-horizontal-all"),
        oldNone: one(".epub-text-combine-none"),
        old: one(".epub-text-combine-horizontal"),
      };
    });
    const combined = (x) => x.v === "all" && !x.tall;
    const separate = (x) => x.v === "none" && x.tall;
    return ok(r.wm === "vertical-rl" && combined(r.all) && combined(r.old) && separate(r.none) && separate(r.oldNone), r);
  },
  "css-epub-text-emphasis": async () => {
    const r = await inFrame((doc) => {
      const s = (c, p) => {
        const cs = getComputedStyle(doc.querySelector(`.${c}`));
        return cs.getPropertyValue(`text-emphasis-${p}`) || cs.getPropertyValue(`-webkit-text-emphasis-${p}`);
      };
      return {
        dot: s("emphasis-filled-dot", "style"),
        sesame: s("emphasis-filled-sesame", "style"),
        circle: s("emphasis-filled-double-circle", "style"),
        open: s("emphasis-open-dot", "style"),
        str: s("emphasis-a", "style"),
        blue: s("emphasis-filled-dot-blue", "color"),
        under: s("emphasis-filled-dot-under", "position"),
      };
    });
    await goTo({ section: 1 });
    const left = await inFrame((doc) => ({
      wm: getComputedStyle(doc.body).writingMode,
      pos: getComputedStyle(doc.querySelector(".emphasis-filled-dot-over-left")).getPropertyValue("text-emphasis-position") || getComputedStyle(doc.querySelector(".emphasis-filled-dot-over-left")).getPropertyValue("-webkit-text-emphasis-position"),
    }));
    return ok(
      /dot/.test(r.dot) && /sesame/.test(r.sesame) && /double-circle/.test(r.circle) && /open/.test(r.open) && /"a"/.test(r.str) && r.blue === "rgb(0, 0, 255)" && /under/.test(r.under) && left.wm === "vertical-lr" && /left/.test(left.pos),
      { ...r, left },
    );
  },
  "css-epub-text-orientation": async () => {
    await goTo({ section: 1 });
    const r = await inFrame((doc) => {
      const o = (c) => {
        const cs = getComputedStyle(doc.querySelector(`.text-orientation-${c}`));
        return cs.getPropertyValue("text-orientation") || cs.getPropertyValue("-webkit-text-orientation");
      };
      return { wm: getComputedStyle(doc.body).writingMode, mixed: o("mixed"), upright: o("upright"), sideways: o("sideways"), right: o("sideways-right") };
    });
    return ok(r.wm === "vertical-rl" && r.mixed === "mixed" && r.upright === "upright" && /sideways/.test(r.sideways) && /sideways/.test(r.right), r);
  },
  "css-epub-text-transform": async () => {
    const r = await inFrame((doc) => {
      const p = [...doc.querySelectorAll("p")].at(-1);
      return { tt: getComputedStyle(p).textTransform, wm: getComputedStyle(p).writingMode };
    });
    return ok(/full-width/.test(r.tt) && r.wm === "vertical-rl", r);
  },
  "css-epub-text-underline-position": async () => {
    const got = [];
    for (const i of [0, 1, 2, 4]) {
      await goTo({ section: i });
      got.push(await inFrame((doc) => getComputedStyle(doc.documentElement).getPropertyValue("text-underline-position") || getComputedStyle(doc.documentElement).getPropertyValue("-webkit-text-underline-position")));
    }
    return ok(/auto/.test(got[0]) && /under/.test(got[1]) && /left/.test(got[2]) && /right/.test(got[3]), got);
  },
  "css-epub-hyphens": async () => {
    const r = await inFrame((doc) => [...doc.querySelectorAll("p[style]")].map((p) => getComputedStyle(p).getPropertyValue("hyphens") || getComputedStyle(p).getPropertyValue("-webkit-hyphens")));
    return ok(r.join() === "none,manual,auto", r);
  },
  "css-epub-line-break": async () => {
    const r = await inFrame((doc) => ["auto", "loose", "normal", "strict"].map((c) => getComputedStyle(doc.querySelector(`p.${c}`)).getPropertyValue("line-break")));
    return ok(r.join() === "auto,loose,normal,strict", r);
  },
  "css-epub-word-break": async () => {
    const r = await inFrame((doc) => [...doc.querySelectorAll("p[style]")].map((p) => getComputedStyle(p).wordBreak));
    return ok(r.join() === "normal,keep-all,break-all", r);
  },
  "css-epub-text-align-last": async () => {
    const r = await inFrame((doc) => [...doc.querySelectorAll("p[style]")].map((p) => getComputedStyle(p).textAlignLast));
    return ok(r.join() === "auto,start,end,left,right,center,justify", r);
  },

  // ---- Fixed layout: spreads and the initial containing block ----
  "lay-fxl-layout-default": async (m) => ok(!m.fixedLayout, `fixedLayout ${m.fixedLayout}`),
  "lay-pp-layout-default": async (m) => ok(!m.fixedLayout, `fixedLayout ${m.fixedLayout}`),
  "lay-fxl-layout-pre-paginated": async (m) => ok(m.fixedLayout, `fixedLayout ${m.fixedLayout}`),
  "lay-pp-layout-pre-paginated": async (m) => ok(m.fixedLayout, `fixedLayout ${m.fixedLayout}`),
  "lay-fxl-layout-pre-paginated-spreads": async (m) => ok(m.fixedLayout && paired(await spreads(m.sections.length)), "spreads in landscape"),
  "lay-pp-layout-pre-paginated-spreads": async (m) => ok(m.fixedLayout && paired(await spreads(m.sections.length)), "spreads in landscape"),
  "lay-fxl-spread-none": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(!paired(ss), ss.map((s) => s.shown));
  },
  "lay-pp-spread-none": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(!paired(ss), ss.map((s) => s.shown));
  },
  "lay-fxl-spread-auto": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(paired(ss), ss.map((s) => s.shown));
  },
  "lay-fxl-spread-default": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(paired(ss), ss.map((s) => s.shown));
  },
  "lay-fxl-spread-both": {
    viewport: PORTRAIT,
    run: async (m) => {
      const ss = await spreads(m.sections.length);
      return ok(paired(ss), ss.map((s) => s.shown));
    },
  },
  "lay-fxl-spread-landscape": async (m) => {
    const wide = await spreads(m.sections.length);
    const narrow = await open("lay-fxl-spread-landscape", PORTRAIT).then(() => spreads(m.sections.length));
    return ok(paired(wide) && !paired(narrow), { landscape: wide.map((s) => s.shown), portrait: narrow.map((s) => s.shown) });
  },
  "lay-fxl-page-spread-left": async (m) => ok(side(await spreads(m.sections.length), 1) === "left", "page 2"),
  "lay-pp-page-spread-left": async (m) => ok(side(await spreads(m.sections.length), 1) === "left", "page 2"),
  "lay-fxl-page-spread-right": async (m) => ok(side(await spreads(m.sections.length), 0) === "right", "page 1"),
  "lay-pp-page-spread-right": async (m) => ok(side(await spreads(m.sections.length), 0) === "right", "page 1"),
  "lay-fxl-page-spread-combined": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(side(ss, 1) === "left" && side(ss, 2) === "right" && ss.some((s) => s.shown.join() === "1,2"), ss.map((s) => s.shown));
  },
  "lay-pp-page-spread-combined": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(side(ss, 1) === "left" && side(ss, 2) === "right" && ss.some((s) => s.shown.join() === "1,2"), ss.map((s) => s.shown));
  },
  "fxl-page-spread-center": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(side(ss, 0) === "center", { spreads: ss.map((s) => s.shown), first: side(ss, 0) });
  },
  "fxl-page-spread-break": async (m) => {
    const ss = await spreads(m.sections.length);
    return ok(JSON.stringify(ss.map((s) => s.shown)) === "[[0,1],[2,3]]" && side(ss, 0) === "left", ss.map((s) => s.shown));
  },
  "pkg-spine-progression-pre-paginated": async (m) => {
    const ss = await spreads(m.sections.length);
    const two = ss.find((s) => s.shown.length === 2);
    return ok(m.direction === "ltr" && two && side(ss, two.shown[0]) === "left", ss.map((s) => s.shown));
  },
  "lay-fxl-xhtml-icb": icb([[900, 600], [900, 600]]),
  "lay-pp-xhtml-icb": icb([[900, 600], [900, 600]]),
  "lay-fxl-xhtml-icb_multi": icb([[900, 600], [1400, 600]]),
  "lay-pp-xhtml-icb_multi": icb([[900, 600], [1400, 600]]),
  "lay-fxl-xhtml-icb_multi_declarations": icb([[1000, 600], [1000, 600]]),
  "lay-pp-xhtml-icb_multi_declarations": icb([[1000, 600], [1000, 600]]),
  "lay-fxl-xhtml-icb_repeated-in-meta": icb([[900, 600], [900, 600]]),
  "lay-pp-xhtml-icb_repeated-in-meta": icb([[900, 600], [900, 600]]),
  "lay-fxl-xhtml-icb_units": icb([[1000, 600], [1000, 600]]),
  "lay-pp-xhtml-icb_units": icb([[1000, 600], [1000, 600]]),
  "lay-fxl-xhtml-icb_invalid_meta": icb([[900, 600], [900, 600]]),
  "lay-pp-xhtml-icb_invalid_meta": icb([[900, 600], [900, 600]]),
  "lay-fxl-xhtml-icb_device_sizes": icb(["box"]),
  "lay-viewport-meta-prop": icb([[900, 600], [900, 600], [900, 600], [900, 600]]),
  // Mixed layouts: one spine item overrides the book's rendition:layout.
  "fxl-spine-overrides_behave-as-global": layoutOf([[0, true], [1, false]]),
  "lay-pp-spine-overrides_behave-as-global": layoutOf([[0, true], [1, false]]),
  "fxl-spine-overrides_behave-as-global-bis": layoutOf([[0, false], [1, true], [2, false]]),
  "lay-pp-spine-overrides_behave-as-global-bis": layoutOf([[0, false], [1, true], [2, false]]),
  "fxl-spine-overrides_duplicate": layoutOf([[0, true], [1, false]]),
  "lay-pp-spine-overrides_image-only-pp": layoutOf([[0, true], [1, false]]),
  "lay-pp-spine-overrides_image-only-reflow": layoutOf([[0, false], [1, true], [2, false]]),
  "lay-pp-spine-overrides_image-spine-pp": layoutOf([[0, true], [1, false]]),
  "lay-pp-spine-overrides_image-spine-reflow": layoutOf([[0, false], [1, true], [2, false]]),
  "lay-page-layout-both": layoutOf([[0, true], [1, false], [2, true]]),
  "lay-page-layout-both-spread": layoutOf([[0, true], [1, false], [2, true], [3, false], [4, true]]),
  "lay-rendition-flow-pre-pag": layoutOf([[0, false], [1, true], [2, true], [3, false]]),

  // ---- Navigation ----
  "nav-access": async (m) => ok(m.toc.length === 1 && /see this link/.test(m.toc[0].label), m.toc),
  "nav-activation": async (m) => {
    await goTo(m.toc[1].href);
    const r = await inFrame((doc, win, r) => ({ section: r.location.section, text: doc.body.textContent.trim() }));
    return ok(r.section === 2 && /navigation link leads here/.test(r.text), r);
  },
  "nav-non-text_img": async (m) => ok(m.toc.map((t) => t.label).join("|") === "Start page|Description of the Abbey of Sénanque", m.toc.map((t) => t.label)),
  "nav-non-text_img_title": async (m) => ok(m.toc.map((t) => t.label).join("|") === "Start page|Description of the Abbey of Sénanque", m.toc.map((t) => t.label)),
  "nav-spine_in-spine": async (m) => ok(m.toc.length === 2 && m.sections.length === 3, m.toc),
  "nav-spine_not-in-spine": async (m) => ok(m.toc.length === 2 && m.sections.length === 2, m.toc),
  "nav-spine_in-spine-hidden-toc-css": async (m) => ok(m.toc.length === 2, m.toc),
  "nav-spine_in-spine-hidden-toc-html": async (m) => ok(m.toc.length === 2, m.toc),
  "nav-spine_in-spine-no-list-style": async (m) => ok(m.toc.length === 2, m.toc),

  // ---- Container ----
  "ocf-metainf-inc": opensWith(/accessed without any error/),
  "ocf-metainf-manifest": async (m) => ok(!m.error && m.sections.length === 1, m.sections),
  "ocf-package_arbitrary": opensWith(/Test passes if you see this/),
  "ocf-package_multiple": opensWith(/Test passes if you see this/),
  "ocf-url_link-relative": imageShown,
  "ocf-url_link-leaking-relative": imageShown,
  "ocf-url_link-path-absolute": imageShown,
  "ocf-url_manifest": opensWith(/Test passes if this page opens/),
  "ocf-url_relative": opensWith(/Test passes if this page opens/),
  "ocf-zip-comp": N("the W3C builds this book from the same sources with Deflate, so it carries no error to raise"),
  "ocf-zip-mult": N("the W3C builds this book from the same sources as one segment, so it carries no error to raise"),

  // ---- Package ----
  "pkg-collections-unknown": opensWith(/Test passes if the EPUB opens/),
  "pkg-manifest-unknown": opensWith(/Test passes if the EPUB opens/),
  "pkg-meta-unknown": opensWith(/Test passes if the EPUB opens/),
  "pkg-spine-unknown": opensWith(/Test passes if the EPUB opens/),
  "pkg-version-backward": opensWith(/Test passes if the EPUB opens/),
  "pkg-creator-order": async (m) => ok(/^Dave Cramer\b/.test(m.author), m.author),
  // The first dc:title in the package is "pkg-title-order".
  "pkg-title-order": async (m) => ok(m.title === "pkg-title-order", m.title),
  "pkg-meta-whitespace": async (m) => ok(m.title === m.title.trim().replace(/\s+/g, " ") && m.author === m.author.trim().replace(/\s+/g, " ") && m.title.length > 0, { title: m.title, author: m.author }),
  "pkg-linked-records": async (m) => ok(m.title === "Package metadata title!", m.title),
  "pkg-spine-order": async (m) => ok(m.sections.map((s) => s.split("/").pop()[0]).join("") === "dcba", m.sections),
  "pkg-spine-order-svg": async (m) => ok(m.sections.map((s) => s.split("/").pop()).join() === "1.svg,2.svg,3.svg,4.svg", m.sections),
  "pkg-spine-progression-default": async (m) => ok(m.direction === "rtl", `${m.direction} (language ${m.language})`),
  "pkg-spine-progression_ltr": async (m) => ok(m.direction === "ltr", m.direction),
  "pkg-spine-progression_rtl": async (m) => ok(m.direction === "rtl", m.direction),
  "pkg-spine-duplicate-item-rendering": async (m) => ok(m.sections.length === 4, m.sections),
  "pkg-spine-nonlinear-activation": async (m) => {
    await goTo(m.sections[1]);
    const r = await inFrame((doc, win, r) => ({ section: r.location.section, text: doc.body.textContent.trim() }));
    return ok(r.section === 1 && /opens this page/.test(r.text), r);
  },
  "pkg-lang_but_not_content": async () => {
    const lang = await inFrame((doc) => doc.documentElement.getAttribute("lang") || doc.documentElement.getAttributeNS("http://www.w3.org/XML/1998/namespace", "lang") || "");
    return ok(!/^fr/.test(lang), `lang "${lang}"`);
  },
  "pkg-dir_but_not_content": async () => {
    const r = await inFrame((doc) => ({ lang: doc.documentElement.getAttribute("lang") || "", dir: getComputedStyle(doc.querySelector("li")).direction }));
    return ok(r.dir === "ltr" && !/^he/.test(r.lang), r);
  },
  "pkg-manifest-unlisted-resource": async () => {
    const w = await inFrame(async (doc) => {
      const i = doc.images[0];
      await i?.decode().catch(() => {});
      return i?.naturalWidth ?? 0;
    });
    return ok(w === 0, `red image width ${w}`);
  },

  // ---- Publication resources ----
  "pub-cmt-gif": imageShown,
  "pub-cmt-jpeg": imageShown,
  "pub-cmt-png": imageShown,
  "pub-cmt-svg": imageShown,
  "pub-cmt-webp": imageShown,
  "pub-cmt-avif": imageShown,
  "pub-cmt-jxl": N("JPEG XL decodes only where the browser does"),
  "pub-foreign_image": imageShown,
  "pub-foreign_json-spine": opensWith(/Test passes if you see this text/),
  "pub-foreign_xml-spine": opensWith(/Test passes if you see this text/),
  "pub-foreign_xml-suffix-spine": opensWith(/Test passes if you see this text/),
  "pub-foreign_bad-fallback": async (m) => ok(!!m.error, m.error || `opened with ${m.sections.length} section(s)`),
  "pub-xml-non-validating_comment": async (m) => ok(m.sections.length === 2 && !m.sections.some((s) => /nav/.test(s)), m.sections),
  "pss-support": async () => {
    const shown = await inFrame(async (doc, win, r) => {
      doc.querySelector('a[href="#the_note"]').click();
      await new Promise((res) => setTimeout(res, 100));
      const pop = r.shadowRoot.querySelector(".note-pop");
      return !pop.hidden && /meant to appear as a footnote/.test(pop.textContent);
    });
    return ok(shown, `popup ${shown}`);
  },
};

/** SVG spine document shown. */
async function svgSpine() {
  const r = await inFrame((doc) => ({ root: doc.documentElement.localName, w: doc.documentElement.getBoundingClientRect().width }));
  return ok(r.root === "svg" && r.w > 0, r);
}

// Tests not listed above: why a machine does not decide them.
const NOT_CHECKED = [
  [/^mol-/, "media overlays: audio playback is checked in test/e2e.mjs, not against these books"],
  [/^scr-|^ocf-url_(origin|parse)|^sec-untrusted-consent_scripting/, "fumi never runs a book's scripts"],
  [/^pub-cmt-(mp3|mp4|opus)/, "audio playback"],
  [/^pub-(external-links|file-urls|data-urls)|^sec-untrusted-consent_network/, "links and network consent: needs a person"],
  [/^pkg-dir|^pkg-unique-id|^pkg-spine-duplicate-item-(hyperlink|ui)/, "reading system interface: needs a person"],
  [/-layout-duplication$|^pub-xml-(names|non-validating_unclosed|external-id)/, "authoring errors (EPUBCheck); a reader may show the book"],
  [/orientation|align-x-center|^lay-pkg-flow|^lay-(fxl|pp)-svg-icb/, "optional rendering hint, or judged by eye"],
  [/^lay-(pp|roll)-.*images/, "large books, run with fetch.py --large"],
];

const suite = JSON.parse(await fs.readFile(path.join(here, "suite.json"), "utf8"));
const ids = (await fs.readdir(books))
  .filter((f) => f.endsWith(".epub"))
  .map((f) => f.slice(0, -5))
  .filter((id) => !id.startsWith("xx-") && (!only.length || only.some((o) => id.startsWith(o))))
  .sort();
const all = only.length ? ids : [...new Set([...ids, ...suite.large])].sort();

const results = {};
const notes = {};
for (const id of all) {
  let check = CHECKS[id];
  const viewport = check?.viewport || LANDSCAPE;
  if (check?.run) check = check.run;
  let res;
  if (check && "result" in check) res = check;
  else if (!check) res = N(NOT_CHECKED.find(([re]) => re.test(id))?.[1] || "not checked");
  else if (!ids.includes(id)) res = N("book not fetched");
  else {
    errors = [];
    try {
      const meta = await open(id, viewport);
      res = meta.error && !/bad-fallback/.test(id) ? ok(false, meta.error) : await check(meta);
    } catch (e) {
      res = ok(false, `error: ${String(e.message || e).split("\n")[0]}`);
    }
    if (errors.length && res.result) res = ok(false, `page error: ${errors.join(" | ")}`);
  }
  results[id] = res.result;
  notes[id] = res.note;
  const mark = res.result === true ? "ok  " : res.result === false ? "FAIL" : "n/a ";
  console.log(`${mark} [${engine}] ${id}${res.note ? ` (${res.note.slice(0, 160)})` : ""}`);
}
await browser.close();
server.close();

// ---- Report ----
const NAMES = { chromium: "Chromium", webkit: "WebKit", firefox: "Firefox" };
const version = JSON.parse(await fs.readFile(path.join(pkg, "package.json"), "utf8")).version;
await fs.mkdir(path.join(here, "results"), { recursive: true });
await fs.writeFile(
  path.join(here, "results", `${engine}.json`),
  JSON.stringify({ name: `fumi-reader ${version} (${NAMES[engine]}, w3c/epub-tests@${suite.commit.slice(0, 7)})`, tests: results, notes }, null, 2) + "\n",
);

const expectedFile = path.join(here, "expected.json");
const expected = JSON.parse(await fs.readFile(expectedFile, "utf8").catch(() => "{}"));
const before = expected[engine] || {};
const regressions = Object.keys(results).filter((id) => before[id] === true && results[id] !== true);
const fixed = Object.keys(results).filter((id) => results[id] === true && before[id] !== true);
const count = (v) => Object.values(results).filter((x) => x === v).length;
console.log(`\n[${engine}] ${count(true)} passed, ${count(false)} failed, ${count(null)} not checked by machine`);
if (fixed.length && !update) console.log(`[${engine}] newly passing (run with --update to record): ${fixed.join(", ")}`);
if (update && !only.length) {
  expected[engine] = results;
  expected.notes = { ...expected.notes, [engine]: Object.fromEntries(Object.entries(notes).filter(([id]) => results[id] !== true)) };
  await fs.writeFile(expectedFile, JSON.stringify(expected, null, 2) + "\n");
  console.log(`[${engine}] recorded in expected.json`);
}
// One line with this run's results, to record them from a CI log:
// node test/w3c/record.mjs < log
console.log(`W3C-RESULTS ${JSON.stringify({ engine, results, notes: Object.fromEntries(Object.entries(notes).filter(([id]) => results[id] !== true)) })}`);
if (regressions.length && !update) {
  console.log(`[${engine}] REGRESSIONS: ${regressions.join(", ")}`);
  process.exit(1);
}
