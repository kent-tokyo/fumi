// @ts-check
// Making a book's documents and images safe to show. A book is untrusted:
// nothing in it may run as script, whether in the reader's frame or, for
// SVG, when its blob: URL is opened in a tab of its own (which has the
// embedding page's origin).

const XSLT_NS = "http://www.w3.org/1999/XSL/Transform";
const ACTIVE_ELEMENTS = new Set(["script", "iframe", "frame", "frameset", "object", "embed", "applet", "portal", "handler"]);
const URL_ATTRS = new Set(["href", "src", "action", "formaction", "data"]);
const MATHML_NS = "http://www.w3.org/1998/Math/MathML";
const XHTML_NS = "http://www.w3.org/1999/xhtml";
/** Elements whose `name` or `id` can hide a property of a form or of the document. */
const NAMING_ELEMENTS = new Set(["button", "embed", "fieldset", "form", "img", "input", "object", "output", "select", "textarea"]);
/** `<link>` types that only make the browser connect or fetch ahead. */
const HINTS = /(^|\s)(dns-prefetch|preconnect|prefetch|prerender|preload|modulepreload)(\s|$)/i;

/** Whether a URL attribute's value would run script. @param {string} value */
function runsScript(value) {
  // Browsers ignore white space and control characters inside the scheme.
  const v = value.replace(/[\u0000- ]/g, "").toLowerCase();
  return v.startsWith("javascript:") || v.startsWith("vbscript:") || v.startsWith("data:text/html") || v.startsWith("data:application/xhtml");
}

/**
 * Removes `name` and `id` values that would replace a property of a form or
 * of the document (DOM clobbering): a control named `attributes` would hide
 * its form's attributes from the checks below. Uses the prototypes' own
 * methods, which the names cannot replace.
 * @param {Document} doc
 */
function unclobber(doc) {
  const proto = Element.prototype;
  let changed = false;
  for (const el of Document.prototype.querySelectorAll.call(doc, "button, embed, fieldset, form, img, input, object, output, select, textarea")) {
    for (const key of ["name", "id"]) {
      const value = proto.getAttribute.call(el, key);
      if (value && (value in HTMLFormElement.prototype || value in HTMLDocument.prototype)) {
        proto.removeAttribute.call(el, key);
        changed = true;
      }
    }
  }
  return changed;
}

/**
 * Removes everything in a parsed document that could run script: scripts,
 * frames and plug-ins, event handler attributes, `javascript:` links, SVG
 * animations of links, XSLT and its stylesheet instructions. Links are kept
 * from moving the frame (the reader follows them itself).
 * @param {Document} doc
 * @returns {boolean} whether anything had to change
 */
export function sanitizeDocument(doc) {
  let changed = unclobber(doc);
  const remove = (/** @type {ChildNode | Attr} */ node) => {
    changed = true;
    if (node.nodeType === 2) /** @type {Attr} */ (node).ownerElement?.removeAttributeNode(/** @type {Attr} */ (node));
    else /** @type {ChildNode} */ (node).remove();
  };
  for (const n of [...doc.childNodes]) {
    if (n.nodeType === 7 && /** @type {ProcessingInstruction} */ (n).target === "xml-stylesheet") {
      const type = /(?:^|\s)type\s*=\s*(["'])([^"']*)\1/.exec(/** @type {ProcessingInstruction} */ (n).data)?.[2];
      if (type?.trim().toLowerCase() !== "text/css") remove(n);
    }
  }
  for (const el of [...Document.prototype.querySelectorAll.call(doc, "*")]) {
    const tag = el.localName.toLowerCase();
    if (
      ACTIVE_ELEMENTS.has(tag) ||
      el.namespaceURI === XSLT_NS ||
      (tag === "meta" && (el.hasAttribute("http-equiv") || (el.getAttribute("name")?.toLowerCase() === "referrer" && el.getAttribute("content") !== "no-referrer"))) ||
      (tag === "link" && HINTS.test(el.getAttribute("rel") || "")) ||
      ((tag === "animate" || tag === "set") && /(^|:)href$/i.test((el.getAttribute("attributeName") || "").trim()))
    ) {
      remove(el);
      continue;
    }
    for (const a of [...el.attributes]) {
      const name = a.localName.toLowerCase();
      // Declarative shadow roots hide content from the checks above.
      if (/^on/.test(name) || name === "shadowrootmode" || name === "shadowroot" || name === "ping" || (URL_ATTRS.has(name) && runsScript(a.value))) remove(a);
      else if (name === "referrerpolicy" && a.value !== "no-referrer") remove(a);
      // MathML links would not reach the reader's click handling.
      else if (name === "href" && el.namespaceURI === MATHML_NS) remove(a);
    }
    // The sandbox lets no link open a window, so a link the reader does not
    // handle goes nowhere instead of replacing the page shown.
    if ((tag === "a" || tag === "area") && el.getAttribute("target") !== "_blank") {
      el.setAttribute("target", "_blank");
      changed = true;
    }
  }
  return changed;
}

/** Elements the frame would read as text, not markup. @param {Document} doc */
export function emptyNoscripts(doc) {
  let changed = false;
  for (const n of doc.querySelectorAll("noscript")) {
    if (!n.firstChild) continue;
    n.replaceChildren();
    changed = true;
  }
  return changed;
}

/** @param {Document} doc @param {[string, string][]} attrs */
function meta(doc, attrs) {
  const el = doc.createElementNS(XHTML_NS, "meta");
  for (const [k, v] of attrs) el.setAttribute(k, v);
  return el;
}

/**
 * Puts the content security policy, and no referrer for what the book loads,
 * first in the head.
 * @param {Document} doc @param {string} csp
 */
export function addPolicy(doc, csp) {
  const head = doc.head || doc.documentElement.insertBefore(doc.createElementNS(XHTML_NS, "head"), doc.documentElement.firstChild);
  head.prepend(meta(doc, [["http-equiv", "Content-Security-Policy"], ["content", csp]]), meta(doc, [["name", "referrer"], ["content", "no-referrer"]]));
}

/**
 * A sanitized HTML document as text that reads back as what was checked.
 * HTML, unlike XML, can parse differently once written out (mutation XSS),
 * so the text is parsed and checked again until it is stable.
 * @param {Document} doc a document after `addPolicy`
 * @param {string} csp
 */
export function serializeHtml(doc, csp) {
  const write = (/** @type {Document} */ d) => `<!DOCTYPE html>\n${d.documentElement.outerHTML}`;
  let text = write(doc);
  for (let i = 0; i < 4; i++) {
    const again = new DOMParser().parseFromString(text, "text/html");
    const first = again.head?.firstElementChild;
    const ours = first?.getAttribute("http-equiv") === "Content-Security-Policy" && first.getAttribute("content") === csp;
    if (ours) first.remove();
    const changed = [sanitizeDocument(again), emptyNoscripts(again)].includes(true);
    addPolicy(again, csp);
    if (ours && !changed) return text;
    // `addPolicy` adds its referrer again.
    again.head.querySelectorAll('meta[name="referrer"]').forEach((m, n) => n && m.remove());
    text = write(again);
  }
  // Still changing: only the words are safe to show.
  const words = new DOMParser().parseFromString(text, "text/html").body?.textContent ?? "";
  const safe = document.implementation.createHTMLDocument("");
  safe.body.style.whiteSpace = "pre-wrap";
  safe.body.textContent = words;
  addPolicy(safe, csp);
  return write(safe);
}

/** Resource types that a browser shows without running anything. */
const PASSIVE = /^(?:image\/(?!svg)|audio\/|video\/|font\/|text\/(?:css|vtt|plain)$|application\/(?:x-)?font|application\/vnd\.ms-(?:opentype|fontobject))/i;

/** Text of an XML file, by its byte order mark or declaration. @param {Uint8Array} bytes */
function xmlText(bytes) {
  let label = "utf-8";
  if (bytes[0] === 0xff && bytes[1] === 0xfe) label = "utf-16le";
  else if (bytes[0] === 0xfe && bytes[1] === 0xff) label = "utf-16be";
  else label = /^\s*(?:\xef\xbb\xbf)?<\?xml[^>]*\sencoding\s*=\s*["']([\w.-]+)["']/.exec(String.fromCharCode(...bytes.subarray(0, 200)))?.[1] ?? label;
  try {
    return new TextDecoder(label).decode(bytes);
  } catch {
    return new TextDecoder().decode(bytes);
  }
}

/**
 * A book resource as a blob that is safe to open: SVG images are rewritten
 * without their scripts, and types a browser would run as a page are given
 * as plain bytes.
 * @param {BlobPart & ArrayBuffer} bytes @param {string} type
 */
export function safeBlob(bytes, type) {
  const mime = type.split(";")[0].trim().toLowerCase();
  if (mime === "image/svg+xml") {
    const doc = new DOMParser().parseFromString(xmlText(new Uint8Array(bytes)).replace(/^\ufeff?\s*<\?xml\s[^>]*\?>/, ""), "image/svg+xml");
    // Not well-formed: it would not have shown as an image either.
    if (doc.getElementsByTagName("parsererror").length) return new Blob([bytes], { type: "application/octet-stream" });
    sanitizeDocument(doc);
    // Always written out again (as UTF-8), so that what the browser reads is what was checked.
    return new Blob([new XMLSerializer().serializeToString(doc)], { type: mime });
  }
  // XML types (`…+xml`) can render as a page with its own scripts.
  return new Blob([bytes], { type: PASSIVE.test(mime) && !/[+/]xml$/.test(mime) ? type : "application/octet-stream" });
}
