// @ts-check
// Making a book's documents and images safe to show. A book is untrusted:
// nothing in it may run as script, whether in the reader's frame or, for
// SVG, when its blob: URL is opened in a tab of its own (which has the
// embedding page's origin).

const XSLT_NS = "http://www.w3.org/1999/XSL/Transform";
const ACTIVE_ELEMENTS = new Set(["script", "iframe", "frame", "frameset", "object", "embed", "applet", "portal", "handler"]);
const URL_ATTRS = new Set(["href", "src", "action", "formaction", "data"]);

/** Whether a URL attribute's value would run script. @param {string} value */
function runsScript(value) {
  // Browsers ignore white space and control characters inside the scheme.
  const v = value.replace(/[\u0000- ]/g, "").toLowerCase();
  return v.startsWith("javascript:") || v.startsWith("vbscript:") || v.startsWith("data:text/html") || v.startsWith("data:application/xhtml");
}

/**
 * Removes everything in a parsed document that could run script: scripts,
 * frames and plug-ins, event handler attributes, `javascript:` links, SVG
 * animations of links, XSLT and its stylesheet instructions.
 * @param {Document} doc
 */
export function sanitizeDocument(doc) {
  for (const n of [...doc.childNodes]) {
    if (n.nodeType === 7 && /** @type {ProcessingInstruction} */ (n).target === "xml-stylesheet" && !/text\/css/i.test(/** @type {ProcessingInstruction} */ (n).data)) n.remove();
  }
  for (const el of [...doc.querySelectorAll("*")]) {
    const tag = el.localName.toLowerCase();
    if (
      ACTIVE_ELEMENTS.has(tag) ||
      el.namespaceURI === XSLT_NS ||
      (tag === "meta" && el.hasAttribute("http-equiv")) ||
      ((tag === "animate" || tag === "set") && /(^|:)href$/i.test((el.getAttribute("attributeName") || "").trim()))
    ) {
      el.remove();
      continue;
    }
    for (const a of [...el.attributes]) {
      const name = a.localName.toLowerCase();
      // Declarative shadow roots hide content from the checks above.
      if (/^on/.test(name) || name === "shadowrootmode" || name === "shadowroot" || (URL_ATTRS.has(name) && runsScript(a.value))) el.removeAttributeNode(a);
    }
  }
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
  return new Blob([bytes], { type: PASSIVE.test(mime) ? type : "application/octet-stream" });
}
