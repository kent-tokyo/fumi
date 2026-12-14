// Author-defined comic panels for panel view: fumi's panel metadata, read
// from a `fumi-panels.json` sidecar in the comic (or beside loose page
// images) or set with `reader.panelData`. It is a fumi extension, not part
// of ComicInfo.xml.
//
// Version 1:
//
//   {
//     "fumiPanels": 1,
//     "pages": [
//       { "page": 0, "panels": [{ "x": 0.5, "y": 0, "w": 0.5, "h": 0.4 }, …] },
//       { "path": "vol1/p002.jpg", "panels": […] }
//     ]
//   }
//
// - A page is named by `page`, its zero-based index in reading order, or by
//   `path`, the image's path in the archive (or the file name of a loose
//   image; a bare file name also matches a page in a folder when no other
//   page has that name). An entry naming no page of the book is ignored, and so is a
//   later entry for a page already given.
// - `panels` are visited in the order listed. Each is a rectangle in
//   fractions of the page image: `x`, `y` from its top left corner, `w`, `h`
//   its size. Overlapping and gutter-crossing panels are fine.
// - A panel with coordinates that are not finite numbers, a size that is
//   not positive or that lies outside the page is ignored (values within
//   0.001 of the edge are clamped). A page whose panels are all ignored
//   falls back to detection; `"panels": []` shows the page whole.
// - Data of another version, or not an object of this shape, is ignored as
//   a whole: panels are detected from the images as without it.

/** At most this many page entries, and panels per page, are read. */
export const MAX_PAGES = 100000;
export const MAX_PANELS = 256;

const SLACK = 0.001;

/**
 * @typedef {{ x: number, y: number, w: number, h: number }} PanelRect
 */

/**
 * One validated rectangle, or null.
 * @param {unknown} p
 * @returns {PanelRect | null}
 */
function rect(p) {
  if (!p || typeof p !== "object") return null;
  let { x, y, w, h } = /** @type {Record<string, unknown>} */ (p);
  if (![x, y, w, h].every((v) => typeof v === "number" && Number.isFinite(v))) return null;
  let [px, py, pw, ph] = /** @type {number[]} */ ([x, y, w, h]);
  if (pw <= 0 || ph <= 0 || px < -SLACK || py < -SLACK || px + pw > 1 + SLACK || py + ph > 1 + SLACK) return null;
  px = Math.max(0, px);
  py = Math.max(0, py);
  pw = Math.min(pw, 1 - px);
  ph = Math.min(ph, 1 - py);
  if (pw <= 0 || ph <= 0) return null;
  return { x: px, y: py, w: pw, h: ph };
}

/**
 * Parses and validates panel metadata against a book's pages.
 * @param {unknown} data the JSON text or the parsed object
 * @param {string[]} paths each page's path, in reading order
 * @returns {Map<number, PanelRect[]> | null} the panels per page index, or
 *   null when the data is unusable as a whole
 */
export function parsePanelData(data, paths) {
  if (typeof data === "string") {
    try {
      data = JSON.parse(data);
    } catch {
      return null;
    }
  }
  if (!data || typeof data !== "object" || Array.isArray(data)) return null;
  const doc = /** @type {Record<string, unknown>} */ (data);
  if (doc.fumiPanels !== 1 || !Array.isArray(doc.pages)) return null;
  const byPath = new Map(paths.map((p, i) => [p, i]));
  /** @type {Map<string, number>} file name → page, -1 when not unique */
  const byName = new Map();
  paths.forEach((p, i) => {
    const n = p.slice(p.lastIndexOf("/") + 1);
    byName.set(n, byName.has(n) ? -1 : i);
  });
  /** @type {Map<number, PanelRect[]>} */
  const out = new Map();
  for (const entry of doc.pages.slice(0, MAX_PAGES)) {
    if (!entry || typeof entry !== "object") continue;
    const e = /** @type {Record<string, unknown>} */ (entry);
    let index = -1;
    if (typeof e.page === "number" && Number.isInteger(e.page) && e.page >= 0 && e.page < paths.length) index = e.page;
    else if (e.page === undefined && typeof e.path === "string") {
      const path = e.path.replace(/^\/+/, "");
      index = byPath.get(path) ?? (path.includes("/") ? -1 : (byName.get(path) ?? -1));
    }
    if (index < 0 || out.has(index) || !Array.isArray(e.panels)) continue;
    const panels = /** @type {PanelRect[]} */ (e.panels.slice(0, MAX_PANELS).map(rect).filter(Boolean));
    // Every panel invalid: leave the page to detection.
    if (e.panels.length && !panels.length) continue;
    out.set(index, panels);
  }
  return out;
}
