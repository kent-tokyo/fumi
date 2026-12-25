// @ts-check
// Aozora Bunko characters written as notes: 外字 by their JIS X 0213
// position, and accented Latin letters spelled in ASCII inside 〔〕.
import { PAIRS, RUNS } from "./gaiji-table.js";

/** ※［＃「…」、第3水準1-85-54］, also without the 水準 for signs. */
// (Spans are bounded so that unclosed notes cannot take quadratic time.)
const GAIJI = /※［＃[^［］]{0,200}?(?:水準|、)([12])-(\d{1,2})-(\d{1,2})(?![\d-])[^［］]{0,200}］/g;

/**
 * The character at a JIS X 0213 position (面区点), or "".
 * @param {number} plane @param {number} row @param {number} cell
 */
function character(plane, row, cell) {
  if (row < 1 || row > 94 || cell < 1 || cell > 94) return "";
  const at = (plane - 1) * 8836 + (row - 1) * 94 + cell - 1;
  if (PAIRS[at]) return PAIRS[at];
  // The last run starting at or before the position.
  let lo = 0;
  let hi = RUNS.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (RUNS[mid][0] <= at) lo = mid + 1;
    else hi = mid;
  }
  const run = RUNS[lo - 1];
  const found = run && [...run[1]][at - run[0]];
  if (found) return found;
  if (plane !== 1) return "";
  try {
    return new TextDecoder("euc-jp", { fatal: true }).decode(new Uint8Array([row + 0xa0, cell + 0xa0]));
  } catch {
    return "";
  }
}

/** Ligatures and letters that are no base letter and mark. */
const SPECIAL = /** @type {Record<string, string>} */ ({ "ae&": "æ", "AE&": "Æ", "oe&": "œ", "OE&": "Œ", "s&": "ß", "a&": "å", "A&": "Å", "o/": "ø", "O/": "Ø" });
const MARKS = /** @type {Record<string, string>} */ ({ "'": "\u0301", "`": "\u0300", "^": "\u0302", ":": "\u0308", "~": "\u0303", "_": "\u0304", ",": "\u0327" });
const ACCENTED = /ae&|AE&|oe&|OE&|[saA]&|[oO]\/|[aeiouyAEIOUY]['`^]|[aeiouyAEIOUY]:|[anoANO]~|[aeiouAEIOU]_|[cC],/g;

/** @param {string} text an Aozora Bunko text */
export function replaceNotes(text) {
  return text
    .replace(GAIJI, (all, plane, row, cell) => character(Number(plane), Number(row), Number(cell)) || all)
    .replace(/〔([\x20-\x7e]+)〕/g, (all, inner) => {
      const out = inner.replace(ACCENTED, (/** @type {string} */ m) => SPECIAL[m] ?? (m[0] + MARKS[m[1]]).normalize("NFC"));
      // Brackets that spell no accent stay as they are.
      return out === inner ? all : out;
    });
}
