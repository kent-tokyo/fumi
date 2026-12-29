// @ts-check
// The text of a section as blocks in reading order, for `textBlocks()`.

import { nodePath } from "./positions.js";

/** Elements whose start and end part one block of text from the next. */
const BLOCKS = new Set(
  "address article aside blockquote body br caption center dd details dialog dir div dl dt fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 header hgroup hr li main menu nav ol p pre section summary table tbody td tfoot th thead tr ul".split(" "),
);
/** Ruby readings (as in search) and what is never shown as text. */
const SKIPPED = new Set("rt rp script style template noscript title desc".split(" "));

/**
 * @typedef {{ id: number, row: number, column: number }} Cell
 * @typedef {{ path: number[], offset: number }} Point
 * @typedef {{ start: Point, end: Point, text: string, table?: Cell }} Block
 */

/**
 * The blocks of a section's document. `start` and `end` are like a
 * highlight's: the path of child indices from `<body>` and the DOM offset.
 * @param {Document} doc
 * @param {{ tables: number }} count tables seen so far in the book, for their ids
 * @returns {Block[]}
 */
export function textBlocks(doc, count) {
  /** @type {Block[]} */
  const blocks = [];
  if (!doc.body) return blocks;
  const body = doc.body;
  let text = "";
  /** @type {[Text, number] | null} */
  let first = null;
  /** @type {[Text, number] | null} */
  let last = null;
  /** @type {Cell | undefined} */
  let cell;

  const flush = () => {
    const words = text.replace(/\s+/g, " ").trim();
    if (words && first && last) {
      const start = nodePath(body, first[0]);
      const end = nodePath(body, last[0]);
      if (start && end) blocks.push({ start: { path: start, offset: first[1] }, end: { path: end, offset: last[1] }, text: words, ...(cell && { table: { ...cell } }) });
    }
    text = "";
    first = last = null;
  };

  /** @param {Element} table */
  const gridOf = (table) => {
    /** Columns each row has taken by cells reaching down from above. @type {Set<number>[]} */
    const taken = [];
    /** @type {Map<Element, { row: number, column: number }>} */
    const at = new Map();
    const rows = [...table.getElementsByTagName("*")].filter((el) => el.localName === "tr" && el.closest("table") === table);
    rows.forEach((tr, row) => {
      let column = 0;
      for (const el of tr.children) {
        if (el.localName !== "td" && el.localName !== "th") continue;
        while (taken[row]?.has(column)) column++;
        at.set(el, { row, column });
        const span = (/** @type {string} */ name, /** @type {number} */ max) => Math.min(max, Math.max(1, Number.parseInt(el.getAttribute(name) ?? "", 10) || 1));
        const width = span("colspan", 1000);
        const height = Math.min(span("rowspan", 65534), rows.length - row);
        for (let r = 1; r < height; r++) {
          const set = (taken[row + r] ??= new Set());
          for (let c = 0; c < width; c++) set.add(column + c);
        }
        column += width;
      }
    });
    return at;
  };

  /** @param {Node} node @param {{ id: number, at: Map<Element, { row: number, column: number }> } | null} table */
  const walk = (node, table) => {
    for (const child of node.childNodes) {
      if (child.nodeType === Node.TEXT_NODE || child.nodeType === Node.CDATA_SECTION_NODE) {
        const data = /** @type {Text} */ (child).data;
        text += data;
        const from = data.search(/\S/);
        if (from < 0) continue;
        first ??= [/** @type {Text} */ (child), from];
        last = [/** @type {Text} */ (child), data.trimEnd().length];
        continue;
      }
      if (child.nodeType !== Node.ELEMENT_NODE) continue;
      const el = /** @type {Element} */ (child);
      const tag = el.localName.toLowerCase();
      if (SKIPPED.has(tag)) continue;
      const parts = BLOCKS.has(tag);
      if (parts) flush();
      const outer = cell;
      const inner = tag === "table" ? { id: count.tables++, at: gridOf(el) } : table;
      const place = table?.at.get(el);
      if (table && place) cell = { id: table.id, ...place };
      walk(el, inner);
      if (parts) flush();
      cell = outer;
    }
  };

  walk(body, null);
  flush();
  return blocks;
}
