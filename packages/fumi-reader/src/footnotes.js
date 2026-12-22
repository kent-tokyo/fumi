// @ts-check
// Footnotes: telling note links apart and making a note safe to show.

const OPS_NS = "http://www.idpf.org/2007/ops";

/**
 * Whether a link points at a note: EPUB 3 `epub:type="noteref"` or ARIA
 * `doc-noteref`, or (for older books) a short marker such as 1, *1, [1] or
 * 注1, or any link in superscript.
 * @param {Element} a
 */
export function isNoteref(a) {
  const type = `${a.getAttributeNS(OPS_NS, "type") || a.getAttribute("epub:type") || ""} ${a.getAttribute("role") || ""}`;
  if (/(^|\s)(noteref|doc-noteref)(\s|$)/.test(type)) return true;
  if (!(a.getAttribute("href") || "").includes("#")) return false;
  const text = (a.textContent || "").trim();
  if (!text || text.length > 6) return false;
  return Boolean(a.closest("sup")) || /^[[(（［]?[*＊※]?\d{1,3}[\])）］]?$|^注\d{1,3}$/.test(text);
}

/**
 * The element holding a note, given the element a noteref points at: the
 * target itself, or for a bare anchor (often the note's back link) the
 * paragraph, list item or aside around it.
 * @param {Element} target
 */
export function noteOf(target) {
  const text = (target.textContent || "").trim();
  if (text.length >= 8 && !/^(a|span|sup|sub)$/.test(target.localName)) return target;
  const around = target.parentElement?.closest("aside, li, dd, p, div, section, td");
  return around && around.localName !== "body" ? around : target;
}

const NOTE_TAGS = new Set(["p", "span", "em", "strong", "i", "b", "u", "s", "small", "sup", "sub", "ruby", "rb", "rt", "rp", "br", "cite", "q", "code", "ol", "ul", "li", "blockquote", "dl", "dt", "dd"]);
const NOTE_DROP = new Set(["script", "style", "img", "svg", "video", "audio", "iframe", "object", "embed", "math", "template", "link", "meta"]);

/**
 * A copy of a note's content made of plain formatting elements without any
 * attributes, safe to put in the host page (book content may carry event
 * handler attributes that must never run there).
 * @param {Element} note
 */
export function sanitizeNote(note) {
  const frag = document.createDocumentFragment();
  /** @param {Node} from @param {Node} to */
  const copy = (from, to) => {
    for (const n of from.childNodes) {
      if (n.nodeType === Node.TEXT_NODE) to.appendChild(document.createTextNode(/** @type {Text} */ (n).data));
      else if (n.nodeType === Node.ELEMENT_NODE) {
        const tag = /** @type {Element} */ (n).localName;
        if (NOTE_DROP.has(tag)) continue;
        if (NOTE_TAGS.has(tag)) copy(n, to.appendChild(document.createElement(tag)));
        else copy(n, to);
      }
    }
  };
  copy(note, frag);
  return frag;
}
