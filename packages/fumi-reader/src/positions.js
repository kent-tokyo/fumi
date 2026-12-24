// @ts-check
// Finding places in a section: search matches and EPUB CFI.

/** Ordinary characters of the vertical presentation forms U+FE10–FE19 and U+FE30–FE48 (as in the Rust search). */
const VERTICAL_FORMS = new Map([
  ..."，、。：；！？〖〗…".split("").map((c, i) => [0xfe10 + i, c]),
  ..."‥—–＿＿（）｛｝〔〕【】《》〈〉「」『』".split("").map((c, i) => [0xfe30 + i, c]),
  [0xfe47, "［"],
  [0xfe48, "］"],
]);

/**
 * Folds a character the way the Rust search does: vertical punctuation to
 * its ordinary form, CJK compatibility ideographs to unified ones, full-width
 * ASCII to half-width, every space to a space, then lower case when that
 * keeps one character.
 * @param {string} c
 */
function fold(c) {
  const cp = c.codePointAt(0) ?? 0;
  c = VERTICAL_FORMS.get(cp) ?? c;
  if ((cp >= 0xf900 && cp <= 0xfaff) || (cp >= 0x2f800 && cp <= 0x2fa1f)) c = c.normalize("NFC");
  const code = c.codePointAt(0) ?? 0;
  if (code >= 0xff01 && code <= 0xff5e) c = String.fromCodePoint(code - 0xfee0);
  else if (code === 0x3000 || code === 0xa0 || (code >= 0x2000 && code <= 0x200a)) c = " ";
  const lower = c.toLowerCase();
  return [...lower].length === 1 ? lower : c;
}

/**
 * The first `limit` non-overlapping matches of `query` in a document's body
 * text (ruby readings, scripts and styles excluded, as in the Rust search),
 * in one pass over the text.
 * @param {Document} doc
 * @param {string} query
 * @param {number} limit
 * @returns {Range[]}
 */
export function findMatches(doc, query, limit) {
  /** @type {Range[]} */
  const found = [];
  const needle = [...query.trim()].map(fold);
  if (!needle.length || !doc.body || limit <= 0) return found;
  const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) =>
      n.parentElement?.closest("rt, rp, script, style") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
  });
  /** @type {{ node: Text, offset: number }[]} */
  const at = [];
  const chars = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const text = /** @type {Text} */ (n);
    let offset = 0;
    for (const ch of text.data) {
      chars.push(fold(ch));
      at.push({ node: text, offset });
      offset += ch.length;
    }
  }
  for (let i = 0; i + needle.length <= chars.length && found.length < limit; ) {
    let ok = true;
    for (let j = 0; j < needle.length; j++) {
      if (chars[i + j] !== needle[j]) {
        ok = false;
        break;
      }
    }
    if (!ok) {
      i++;
      continue;
    }
    const end = at[i + needle.length - 1];
    const range = doc.createRange();
    range.setStart(at[i].node, at[i].offset);
    range.setEnd(end.node, end.offset + ((end.node.data.codePointAt(end.offset) ?? 0) > 0xffff ? 2 : 1));
    found.push(range);
    i += needle.length;
  }
  return found;
}

/**
 * The child-index path from `root` to `node`, or null if `node` is not inside.
 * @param {Node} root @param {Node} node
 */
export function nodePath(root, node) {
  /** @type {number[]} */
  const path = [];
  for (let n = node; n !== root; ) {
    const parent = n.parentNode;
    if (!parent) return null;
    path.unshift(Array.prototype.indexOf.call(parent.childNodes, n));
    n = parent;
  }
  return path;
}

/** @param {Node} root @param {number[]} path */
export function nodeAt(root, path) {
  /** @type {Node | null} */
  let node = root;
  for (const i of path) node = node?.childNodes[i] ?? null;
  return node;
}

// ---- EPUB CFI (https://idpf.org/epub/linking/cfi/) ----

/** @param {string} s */
export const cfiEscape = (s) => s.replace(/[\^[\](),;=]/g, "^$&");

/** @param {Node} n */
const isText = (n) => n.nodeType === Node.TEXT_NODE || n.nodeType === Node.CDATA_SECTION_NODE;

/**
 * CFI steps from the document element down to a point: an element, or a
 * character in a text node (adjacent text nodes count as one chunk).
 * @param {Node} node @param {number} offset
 * @returns {{ steps: string[], offset: number | null }}
 */
export function cfiSteps(node, offset) {
  /** @type {string[]} */
  const steps = [];
  /** @type {Node | null} */
  let n = node;
  let chars = null;
  if (n.nodeType === Node.ELEMENT_NODE && n.childNodes.length && offset > 0) {
    // A boundary inside an element: the child after it.
    const child = n.childNodes[Math.min(offset, n.childNodes.length) - 1];
    if (offset < n.childNodes.length) {
      n = n.childNodes[offset];
      offset = 0;
    } else if (isText(child)) {
      n = child;
      offset = /** @type {Text} */ (child).length;
    }
  }
  if (isText(n)) {
    let before = 0;
    for (let p = n.previousSibling; p && isText(p); p = p.previousSibling) before += /** @type {Text} */ (p).length;
    let elements = 0;
    for (let p = n.previousSibling; p; p = p.previousSibling) if (p.nodeType === Node.ELEMENT_NODE) elements++;
    steps.push(`/${2 * elements + 1}`);
    chars = before + offset;
    n = n.parentNode;
  }
  for (; n && n.nodeType === Node.ELEMENT_NODE && n.parentNode?.nodeType === Node.ELEMENT_NODE; n = n.parentNode) {
    const el = /** @type {Element} */ (n);
    let k = 1;
    for (let p = el.previousElementSibling; p; p = p.previousElementSibling) k++;
    steps.push(`/${2 * k}${el.id ? `[${cfiEscape(el.id)}]` : ""}`);
  }
  return { steps: steps.reverse(), offset: chars };
}

/**
 * Splits a CFI on a separator outside assertions and escapes.
 * @param {string} s @param {string} sep
 */
export function cfiSplit(s, sep) {
  const out = [""];
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "^") {
      out[out.length - 1] += c + (s[++i] ?? "");
      continue;
    }
    if (c === "[") depth++;
    if (c === "]") depth--;
    if (c === sep && !depth) out.push("");
    else out[out.length - 1] += c;
  }
  return out;
}

/**
 * Parses a path such as `/4/2[intro]/1:12` into steps and a character offset.
 * Spatial and temporal offsets and side bias are ignored.
 * @param {string} path
 */
export function cfiParse(path) {
  /** @type {{ index: number, id: string }[]} */
  const steps = [];
  let offset = 0;
  const re = /\/(\d+)(?:\[((?:\^.|[^\]])*)\])?|:(\d+)(?:\[(?:\^.|[^\]])*\])?|[~@][\d.:]+/gy;
  let m;
  while ((m = re.exec(path))) {
    if (m[1] !== undefined) steps.push({ index: Number(m[1]), id: (m[2] ?? "").split(";")[0].replace(/\^(.)/g, "$1") });
    else if (m[3] !== undefined) offset = Number(m[3]);
    if (re.lastIndex === path.length) break;
  }
  return { steps, offset };
}

/**
 * Finds the point a CFI path names in a document.
 * @param {Document} doc @param {{ index: number, id: string }[]} steps @param {number} offset
 * @returns {{ node: Node, offset: number } | null}
 */
export function cfiResolve(doc, steps, offset) {
  /** @type {Node | null} */
  let node = doc.documentElement;
  for (const step of steps) {
    if (!node) return null;
    if (step.index % 2 === 0) {
      const el = /** @type {Element} */ (node).children[step.index / 2 - 1];
      // The id assertion wins when the structure has drifted.
      node = el && (!step.id || el.id === step.id) ? el : (step.id && doc.getElementById(step.id)) || el || null;
      continue;
    }
    // A text chunk: after the ((index - 1) / 2)th element child.
    let elements = (step.index - 1) / 2;
    /** @type {Node | null} */
    let n = node.firstChild;
    while (n && elements > 0) {
      if (n.nodeType === Node.ELEMENT_NODE) elements--;
      n = n.nextSibling;
    }
    /** @type {Text | null} */
    let last = null;
    for (; n && n.nodeType !== Node.ELEMENT_NODE; n = n.nextSibling) {
      if (!isText(n)) continue;
      last = /** @type {Text} */ (n);
      if (offset <= last.length) return { node: last, offset };
      offset -= last.length;
    }
    return last ? { node: last, offset: last.length } : { node, offset: 0 };
  }
  return node ? { node, offset: 0 } : null;
}

/**
 * The text of a range as a reader sees it: ruby readings (<rt>, <rp>)
 * left out, runs of white space collapsed.
 * @param {Range} range
 */
export function rangeText(range) {
  const frag = range.cloneContents();
  for (const el of frag.querySelectorAll("rt, rp, script, style")) el.remove();
  return (frag.textContent || "").replace(/\s+/g, " ").trim();
}
