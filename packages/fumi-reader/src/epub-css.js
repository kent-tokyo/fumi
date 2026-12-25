// @ts-check
// EPUB 3 and older Japanese books style vertical text with prefixed
// properties: `-epub-writing-mode`, `-epub-text-combine` (tate-chu-yoko),
// `-epub-text-emphasis` (boten) and `-webkit-` forms that only some engines
// know. Each such declaration is kept and followed by its standard form.
const EPUB_PREFIXED =
  /(^|[{;\s])(-(?:epub|webkit)-(writing-mode|text-orientation|text-combine(?:-horizontal|-upright)?|text-emphasis(?:-style|-color|-position)?|text-align-last|hyphens|line-break|word-break|text-underline-position|ruby-position)\s*:\s*([^;{}]*))/gi;
// (No lazy value and lookahead: they made a long unclosed value quadratic.)
const EPUB_FULLWIDTH = /text-transform\s*:[^;{}]*/gi;
/** @type {Record<string, string>} */
const OLD_WRITING_MODES = { "tb-rl": "vertical-rl", tb: "vertical-rl", "tb-lr": "vertical-lr", "lr-tb": "horizontal-tb", "rl-tb": "horizontal-tb", lr: "horizontal-tb", rl: "horizontal-tb" };
/** @type {Record<string, string>} */
const OLD_ORIENTATIONS = { "vertical-right": "mixed", "rotate-right": "sideways", "sideways-right": "sideways", "sideways-left": "sideways" };

/**
 * Adds the standard form after each prefixed EPUB declaration.
 * @param {string} css
 */
export function epubCss(css) {
  if (!/-(?:epub|webkit)-/i.test(css)) return css;
  return css
    .replace(EPUB_PREFIXED, (all, lead, decl, prop, raw, /** @type {number} */ at, /** @type {string} */ text) => {
      // A selector, not a declaration.
      if (text[at + all.length] === "{") return all;
      decl = decl.trimEnd();
      raw = raw.trimEnd();
      const important = /!\s*important\s*$/i.test(raw) ? " !important" : "";
      const value = raw.replace(/!\s*important\s*$/i, "").trim();
      const v = value.toLowerCase();
      prop = prop.toLowerCase();
      /** @type {string[]} */
      let out;
      if (prop === "writing-mode") out = [`writing-mode: ${OLD_WRITING_MODES[v] ?? value}`];
      else if (prop === "text-orientation") out = [`text-orientation: ${OLD_ORIENTATIONS[v] ?? value}`];
      else if (prop.startsWith("text-combine")) {
        const all = v === "horizontal" || v === "all" || v === "upright";
        out = v === "none" ? ["text-combine-upright: none"] : all ? ["text-combine-upright: all", "-webkit-text-combine: horizontal"] : [`text-combine-upright: ${value}`];
      } else if (prop.startsWith("text-emphasis")) out = [`${prop}: ${value}`, `-webkit-${prop}: ${value}`];
      else if (prop === "ruby-position") out = [`ruby-position: ${v === "before" ? "over" : v === "after" ? "under" : value}`];
      else out = [`${prop}: ${value}`];
      return `${lead}${decl}; ${out.map((d) => d + important).join("; ")}`;
    })
    .replace(EPUB_FULLWIDTH, (decl) => decl.replace(/-epub-fullwidth/gi, "full-width"));
}
