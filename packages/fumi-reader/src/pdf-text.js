// @ts-check
// The text layer of PDF pages: hit testing, spans and words.

/**
 * The text layer of a PDF page: each glyph's text, the separator before it
 * ("_" none, " " word space, "n" line break), whether it is vertical, and
 * its box as page fractions (flattened [left, top, width, height]).
 * @typedef {{ text: string[], sep: string, vertical: number[], rects: Float32Array }} PdfGlyphs
 */

/** @type {Record<string, string>} */
export const SEPARATORS = { _: "", " ": " ", n: "\n" };

/**
 * The glyph at or nearest to a point (page fractions), or -1 when none is
 * within `near`.
 * @param {PdfGlyphs} g @param {number} fx @param {number} fy @param {number} near
 */
export function glyphAt(g, fx, fy, near) {
  const r = g.rects;
  let best = -1;
  let bestD = Infinity;
  for (let i = 0; i < g.text.length; i++) {
    const x = r[4 * i];
    const y = r[4 * i + 1];
    const w = r[4 * i + 2];
    const h = r[4 * i + 3];
    const dx = fx < x ? x - fx : fx > x + w ? fx - x - w : 0;
    const dy = fy < y ? y - fy : fy > y + h ? fy - y - h : 0;
    // Prefer the line the point is on over a closer glyph of another line.
    const d = g.vertical[i] ? 3 * dx + dy : dx + 3 * dy;
    if (d === 0) return i;
    if (d < bestD) {
      bestD = d;
      best = i;
    }
  }
  return bestD <= near ? best : -1;
}

/**
 * Glyphs `from..=to` of a page as one box per line (page fractions).
 * @param {PdfGlyphs} g @param {number} from @param {number} to
 */
export function spanRects(g, from, to) {
  const r = g.rects;
  const out = [];
  /** @type {number[] | null} */
  let cur = null;
  for (let i = Math.max(0, from); i <= Math.min(to, g.text.length - 1); i++) {
    const x = r[4 * i];
    const y = r[4 * i + 1];
    const x1 = x + r[4 * i + 2];
    const y1 = y + r[4 * i + 3];
    if (cur && i > from && g.sep[i] !== "n") {
      const l = Math.min(cur[0], x);
      const t = Math.min(cur[1], y);
      cur = [l, t, Math.max(cur[0] + cur[2], x1) - l, Math.max(cur[1] + cur[3], y1) - t];
    } else {
      if (cur) out.push(cur);
      cur = [x, y, x1 - x, y1 - y];
    }
  }
  if (cur) out.push(cur);
  return out;
}

/** The text of glyphs `from..=to`. @param {PdfGlyphs} g @param {number} from @param {number} to */
export function spanText(g, from, to) {
  let out = "";
  for (let i = Math.max(0, from); i <= Math.min(to, g.text.length - 1); i++) out += (i > from ? SEPARATORS[g.sep[i]] ?? "" : "") + g.text[i];
  return out;
}

/**
 * The word around glyph `i`, as [first, last]: letters and digits not
 * parted by a space or line break. A CJK character is a word of its own.
 * @param {PdfGlyphs} g @param {number} i
 */
export function wordAt(g, i) {
  const isWord = (/** @type {number} */ k) => /^[\p{L}\p{N}\p{M}'’_-]+$/u.test(g.text[k]) && !/[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Hangul}]/u.test(g.text[k]);
  if (!isWord(i)) return [i, i];
  let a = i;
  let b = i;
  while (a > 0 && g.sep[a] === "_" && isWord(a - 1)) a--;
  while (b + 1 < g.text.length && g.sep[b + 1] === "_" && isWord(b + 1)) b++;
  return [a, b];
}

/** Chinese and Korean PDF font families, and the Japanese one drawn in their place without a font of their own. */
export const GENERIC_PDF_FONT = /** @type {Record<string, string>} */ ({
  "song-sc": "mincho",
  "ming-tc": "mincho",
  "batang-kr": "mincho",
  "hei-sc": "gothic",
  "hei-tc": "gothic",
  "gothic-kr": "gothic",
});
