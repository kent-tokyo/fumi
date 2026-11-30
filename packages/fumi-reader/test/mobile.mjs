// Phone check: taps, swipes and the reader menu on a touch screen.
// Usage: node test/mobile.mjs [chromium|webkit] [screenshot-dir]
// WebKit is the engine of every iPhone browser, and it behaves differently
// from Chromium in ways that matter here (for one, it runs no event listeners
// in a frame sandboxed without allow-scripts).
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const playwright = require("playwright");
const engine = process.argv[2] || "chromium";
const shots = process.argv[3];
const pkg = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

const TYPES = { ".js": "text/javascript", ".wasm": "application/wasm", ".html": "text/html", ".epub": "application/epub+zip", ".txt": "text/plain" };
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
// An iPhone-sized touch screen, in Japanese.
const context = await browser.newContext({
  viewport: { width: 390, height: 664 },
  deviceScaleFactor: 2,
  hasTouch: true,
  isMobile: engine !== "firefox",
  locale: "ja-JP",
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

let failed = 0;
function check(name, cond, info = "") {
  console.log(`${cond ? "ok  " : "FAIL"} [${engine}] ${name}${info ? ` (${info})` : ""}`);
  if (!cond) failed++;
}

const reader = (fn, arg) => page.evaluate(fn, arg);
const loc = () => reader(() => document.querySelector("fumi-reader").location);
const settle = () => page.waitForTimeout(450);

await page.goto(`${base}/demo/index.html`);
await reader(() => localStorage.clear());
const meta = await reader(async (src) => {
  const r = document.querySelector("fumi-reader");
  await customElements.whenDefined("fumi-reader");
  await r.open(src);
  return r.book;
}, `${base}/test/fixtures/neko-sjis.txt`);
check("vertical book opens", meta.direction === "rtl");
// Input events seen by the book's frame, printed when a check fails.
const traceInput = () => reader(() => {
  const r = document.querySelector("fumi-reader");
  window.__input = [];
  const t0 = performance.now();
  const doc = r.shadowRoot.querySelector("iframe").contentDocument;
  for (const type of ["touchstart", "touchend", "click", "dblclick"]) doc.addEventListener(type, () => window.__input.push(`${type}@${Math.round(performance.now() - t0)}`), { capture: true });
  r.addEventListener("click", (e) => window.__input.push(`host-click(${Math.round(e.clientX)},${Math.round(e.clientY)})@${Math.round(performance.now() - t0)}`), { capture: true });
  r.addEventListener("fumi-relocate", (e) => window.__input.push(`relocate:${e.detail.page}@${Math.round(performance.now() - t0)}`));
});
const input = () => reader(() => (window.__input || []).join(" "));
await traceInput();
const box = await page.locator("fumi-reader").boundingBox();
const at = (fx, fy = 0.5) => [box.x + fx * box.width, box.y + fy * box.height];
if (shots) await page.screenshot({ path: `${shots}/mobile-${engine}-p1.png` });

// Tapping the sides turns pages (right-to-left book: left is next).
await page.touchscreen.tap(...at(0.12));
await settle();
let l = await loc();
check("tap on the left turns forward", l.page === 1, `${JSON.stringify(l)} ${await input()}`);
await page.touchscreen.tap(...at(0.88));
await settle();
l = await loc();
check("tap on the right turns back", l.page === 0, `${JSON.stringify(l)} ${await input()}`);

// The margins beside the text turn pages too.
await page.touchscreen.tap(...at(0.03));
await settle();
l = await loc();
check("tap on the left margin turns forward", l.page === 1, `${JSON.stringify(l)} ${await input()}`);
await page.touchscreen.tap(...at(0.97));
await settle();
l = await loc();
check("tap on the right margin turns back", l.page === 0, `${JSON.stringify(l)} ${await input()}`);

// Swipes: right to left reveals what is to the right (back), left to right
// goes forward. Touch events sent into the book's frame, as a finger would.
const swipe = (dx) =>
  page.evaluate(([x0, y0, dx]) => {
    const r = document.querySelector("fumi-reader");
    const frame = r.shadowRoot.querySelector("iframe");
    const doc = frame.contentDocument;
    const fr = frame.getBoundingClientRect();
    const target = doc.elementFromPoint(x0 - fr.left, y0 - fr.top) || doc.body;
    const win = doc.defaultView;
    let make;
    try {
      make = (x) => new win.Touch({ identifier: 1, target, clientX: x - fr.left, clientY: y0 - fr.top });
      make(0);
    } catch {
      return "no Touch constructor";
    }
    const send = (type, x, touches) => target.dispatchEvent(new win.TouchEvent(type, { bubbles: true, cancelable: true, touches, changedTouches: [make(x)] }));
    send("touchstart", x0, [make(x0)]);
    send("touchend", x0 + dx, []);
    return "sent";
  }, [...at(0.5), dx]);
const sent = await swipe(120);
if (sent === "sent") {
  await settle();
  l = await loc();
  check("swipe left to right turns forward", l.page === 1, JSON.stringify(l));
  await swipe(-120);
  await settle();
  l = await loc();
  check("swipe right to left turns back", l.page === 0, JSON.stringify(l));
} else {
  console.log(`skip [${engine}] swipe (${sent})`);
}

// The menu: a button that is always there, and a tap in the middle.
await reader(() => document.querySelector("fumi-reader").setAttribute("controls", ""));
const fab = page.locator("fumi-reader .fab");
check("menu button is visible", await fab.isVisible());
const fabBox = await fab.boundingBox();
check("menu button is big enough to tap", fabBox && fabBox.width >= 44 && fabBox.height >= 36, JSON.stringify(fabBox));
await fab.tap();
check("menu button opens the toolbar", await reader(() => document.querySelector("fumi-reader").hasAttribute("data-ui-open")));
const labels = await reader(() => {
  const root = document.querySelector("fumi-reader").shadowRoot;
  return { aa: root.querySelector('[data-act="settings"]').textContent.trim(), label: root.querySelector('[data-act="settings"]').getAttribute("aria-label") };
});
check("settings button reads Aa, labelled in Japanese", labels.aa === "Aa" && labels.label === "表示設定", JSON.stringify(labels));
await page.locator('fumi-reader [data-act="settings"]').tap();
const sheet = await reader(() => {
  const s = document.querySelector("fumi-reader").shadowRoot.querySelector(".settings");
  const r = s.getBoundingClientRect();
  const host = document.querySelector("fumi-reader").getBoundingClientRect();
  return { hidden: s.hidden, sheet: s.classList.contains("sheet"), bottom: Math.round(host.bottom - r.bottom), width: Math.round(r.width), hostWidth: Math.round(host.width), font: s.querySelector('select[data-attr="font-family"]')?.closest("label")?.textContent.trim().slice(0, 2) };
});
check("settings open as a bottom sheet", !sheet.hidden && sheet.sheet && sheet.bottom === 0 && sheet.width === sheet.hostWidth && sheet.font === "書体", JSON.stringify(sheet));
if (shots) await page.screenshot({ path: `${shots}/mobile-${engine}-settings.png` });
await page.locator('fumi-reader select[data-attr="font-family"]').selectOption("sans-serif");
await settle();
const font = await reader(() => {
  const r = document.querySelector("fumi-reader");
  return { attr: r.getAttribute("font-family"), body: getComputedStyle(r.shadowRoot.querySelector("iframe").contentDocument.body).fontFamily };
});
check("font setting applies", font.attr === "sans-serif" && /sans-serif/.test(font.body), JSON.stringify(font));
// Aa again closes the sheet; then a tap in the middle hides the menu.
await page.locator('fumi-reader [data-act="settings"]').tap();
check("Aa closes the sheet", await reader(() => document.querySelector("fumi-reader").shadowRoot.querySelector(".settings").hidden));
await page.touchscreen.tap(...at(0.5, 0.4));
await settle();
check("tap in the middle hides the menu", !(await reader(() => document.querySelector("fumi-reader").hasAttribute("data-ui-open"))));
await page.touchscreen.tap(...at(0.5, 0.4));
await settle();
check("tap in the middle shows the menu", await reader(() => document.querySelector("fumi-reader").hasAttribute("data-ui-open")));
if (shots) await page.screenshot({ path: `${shots}/mobile-${engine}-menu.png` });

// The book's own scripts stay blocked although the frame allows the reader's.
const blocked = await reader(async () => {
  const doc = document.querySelector("fumi-reader").shadowRoot.querySelector("iframe").contentDocument;
  const s = doc.createElement("script");
  s.textContent = "window.parent.__bookScriptRan = true";
  doc.head.append(s);
  const a = doc.createElement("a");
  a.href = "javascript:window.parent.__bookScriptRan=true";
  doc.body.append(a);
  a.click();
  await new Promise((r) => setTimeout(r, 100));
  a.remove();
  s.remove();
  return { ran: Boolean(window.__bookScriptRan), csp: Boolean(doc.querySelector('meta[http-equiv="Content-Security-Policy"]')) };
});
check("book scripts stay blocked", !blocked.ran && blocked.csp, JSON.stringify(blocked));

// Content security policy reports for the scripts tried above are expected.
const real = errors.filter((e) => !/Content Security Policy|Refused to execute|javascript:/i.test(e));
check("no page errors", real.length === 0, real.join(" | "));
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
