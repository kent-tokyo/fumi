// @ts-check
// The element's own CSS and the CSS it puts inside book pages.

export const STYLE = `
:host { display: block; position: relative; overflow: hidden; height: 100%; min-height: 240px; touch-action: manipulation;
  background: var(--fumi-background, #fff); color: var(--fumi-color, #111); outline: none; }
.page { position: absolute; inset: var(--fumi-margin, 32px 40px); }
iframe { border: 0; width: 100%; height: 100%; display: block; background: transparent; }
/* The next section, laid out out of sight. */
iframe.back, iframe.kept { position: absolute; left: 0; top: 0; visibility: hidden; pointer-events: none; }
.status { position: absolute; inset: auto 0 8px 0; text-align: center; pointer-events: none;
  font: 12px/1 system-ui, sans-serif; color: var(--fumi-muted, #6b6b6b); }
:host([no-status]) .status { display: none; }
:host([data-ui-open]) .status { visibility: hidden; }
:host([theme="sepia"]) { --fumi-background: #f4ecd8; --fumi-color: #4b3b2a; --fumi-muted: #6b5c49; }
:host([theme="dark"]) { --fumi-background: #16171a; --fumi-color: #d6d6d6; --fumi-muted: #9a9ea6; color-scheme: dark; }
@media (prefers-color-scheme: dark) {
  :host([theme="auto"]) { --fumi-background: #16171a; --fumi-color: #d6d6d6; --fumi-muted: #9a9ea6; color-scheme: dark; }
}
.spread { position: absolute; inset: var(--fumi-spread-margin, 8px 8px 28px); display: none;
  flex-direction: row; justify-content: center; align-items: center; user-select: none; }
:host([no-status]) .spread { bottom: 8px; }
:host([data-paged]) .spread { display: flex; }
:host([data-paged]) .page { display: none; }
.spread.rtl { flex-direction: row-reverse; }
.spread > .pending { display: none; }
:host([data-paged]) .spread { touch-action: none; transform-origin: 50% 50%; }
:host([data-zoomed]) .spread { cursor: grab; }
:host([data-zoomed]) .spread.dragging { cursor: grabbing; }
.spread img { display: block; flex: none; }
.pdf-page { position: relative; flex: none; background: #fff; }
.pdf-page canvas { display: block; width: 100%; height: 100%; }
.pdf-page :is(.hit, .found) { position: absolute; background: rgba(255, 196, 0, 0.45); mix-blend-mode: multiply; pointer-events: none; }
/* PDF pages follow the theme on the GPU, with no re-render: sepia tints the
   paper (white becomes the page colour, ink stays), dark inverts lightness
   and turns the hues back so colours keep their meaning. */
:host([data-theme="sepia"]:not([pdf-colors="original"])) .pdf-page { background: var(--fumi-background); }
:host([data-theme="sepia"]:not([pdf-colors="original"])) .pdf-page canvas { mix-blend-mode: multiply; }
:host([data-theme="dark"]:not([pdf-colors="original"])) .pdf-page { background: #000; }
:host([data-theme="dark"]:not([pdf-colors="original"])) .pdf-page canvas { filter: var(--fumi-pdf-dark-filter, invert(0.9) hue-rotate(180deg)); }
:host([data-theme="dark"]:not([pdf-colors="original"])) .pdf-page :is(.hit, .found) { mix-blend-mode: screen; background: rgba(255, 196, 0, 0.4); }
.pdf-page { -webkit-user-select: none; user-select: none; -webkit-touch-callout: none; }
.pdf-page .marks { position: absolute; inset: 0; pointer-events: none; }
.pdf-page .mark, .pdf-page .sel { position: absolute; mix-blend-mode: multiply; }
.pdf-page .mark.noted { box-shadow: inset 0 -2px 0 rgba(0, 0, 0, 0.45); }
.pdf-page .sel { background: rgba(56, 132, 255, 0.32); }
:host([data-theme="dark"]:not([pdf-colors="original"])) .pdf-page :is(.mark, .sel) { mix-blend-mode: screen; }
.pdf-page a.link { position: absolute; z-index: 1; border-radius: 2px; }
.pdf-page a.link:hover { background: rgba(56, 132, 255, 0.12); }
.pdf-page a.link:focus-visible { outline: 2px solid #3884ff; outline-offset: 1px; }
.pdf-page .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: pre-wrap; }
.fxl-page { position: relative; overflow: hidden; flex: none; }
.note-pop { position: absolute; z-index: 5; box-sizing: border-box; width: max-content; max-width: min(440px, calc(100% - 24px));
  max-height: 45%; overflow: auto; padding: 12px 14px 8px; border-radius: 10px; font: 15px/1.65 serif;
  background: var(--fumi-background, #fff); color: var(--fumi-color, #111);
  border: 1px solid color-mix(in srgb, var(--fumi-color, #111) 18%, transparent); box-shadow: 0 8px 28px rgba(0,0,0,.22); }
.note-pop[hidden] { display: none; }
.note-pop .body > :first-child { margin-top: 0; }
.note-pop .body > :last-child { margin-bottom: 0; }
.note-pop .actions { display: flex; justify-content: end; gap: 4px; margin-top: 6px; font: 13px/1.2 system-ui, sans-serif; }
.note-pop button { font: inherit; color: var(--fumi-muted, #6b6b6b); background: none; border: 0; border-radius: 6px; padding: 5px 8px; cursor: pointer; }
.note-pop button:hover { color: inherit; background: color-mix(in srgb, var(--fumi-color, #111) 10%, transparent); }
.strip { position: absolute; inset: 0; overflow: hidden auto; display: none; overscroll-behavior: contain; }
:host([data-strip]) .strip { display: block; }
:host([data-strip]) .spread { display: none; }
.strip > div { width: var(--fumi-strip-width, min(100%, 820px)); aspect-ratio: var(--r, 0.7); margin: 0 auto; position: relative; }
.strip > div > img, .strip > div > canvas { display: block; width: 100%; height: 100%; }
.fxl-page iframe { position: absolute; left: 0; top: 0; transform-origin: 0 0; pointer-events: none; background: #fff; }
`;

/** Text colours applied inside book pages for each theme. */
export const THEMES = /** @type {Record<string, { color: string, link: string }>} */ ({
  sepia: { color: "#4b3b2a", link: "#7a4b12" },
  dark: { color: "#d6d6d6", link: "#8ab4f8" },
});

/** Font stacks for the `font-family` presets, CJK faces first. */
const FONT_STACKS = /** @type {Record<string, string>} */ ({
  serif: '"Hiragino Mincho ProN", "Yu Mincho", YuMincho, "Noto Serif CJK JP", "Noto Serif JP", "Source Han Serif", "Songti SC", "Noto Serif CJK SC", "Noto Serif KR", serif',
  "sans-serif": '"Hiragino Sans", "Hiragino Kaku Gothic ProN", "Yu Gothic", YuGothic, Meiryo, "Noto Sans CJK JP", "Noto Sans JP", "Source Han Sans", "PingFang SC", "Noto Sans CJK SC", "Noto Sans KR", sans-serif',
});

/** Page margins for the `margin` presets. */
export const MARGINS = /** @type {Record<string, string>} */ ({ narrow: "16px 20px", normal: "", wide: "48px 72px" });
/** Elements whose font the reader's font choice must not replace. */
const KEEP_FONT = "code, pre, kbd, samp, tt, var, math";

/**
 * The CSS that applies the reader's typography settings inside a book.
 * Values are checked so that an attribute cannot inject other CSS.
 * @param {HTMLElement} host
 */
export function typographyCss(host) {
  let css = "";
  const family = (host.getAttribute("font-family") || "").trim();
  const stack = FONT_STACKS[family] ?? (/^[\w\s"',.-]+$/u.test(family) ? family : "");
  if (stack) css += `body, body :not(${KEEP_FONT}):not(:is(${KEEP_FONT}) *) { font-family: ${stack} !important; }\n`;
  const lh = Number(host.getAttribute("line-height"));
  if (lh >= 1 && lh <= 4) css += `body, body :is(p, div, li, dd, dt, blockquote, td, th, span, a, em, strong) { line-height: ${lh} !important; }\n`;
  const align = host.getAttribute("text-align");
  if (align === "justify" || align === "start") css += `body :is(p, div, li, dd, blockquote) { text-align: ${align} !important; }\n`;
  // Hyphenation follows the document's language (lang), which the reader
  // fills in from the book's metadata when a document lacks it.
  const hyphens = host.getAttribute("hyphens");
  if (hyphens === "auto" || hyphens === "none") css += `body :is(p, div, li, dd, blockquote) { hyphens: ${hyphens} !important; -webkit-hyphens: ${hyphens} !important; }\n`;
  return css;
}
