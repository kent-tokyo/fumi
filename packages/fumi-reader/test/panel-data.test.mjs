// Unit tests for author-defined panel metadata: node --test test/
import { test } from "node:test";
import assert from "node:assert/strict";
import { parsePanelData, MAX_PANELS } from "../src/panel-data.js";

const paths = ["vol/p1.png", "vol/p2.png", "vol/p3.png"];
const r = (x, y, w, h) => ({ x, y, w, h });

test("pages by index and by path, panels in the order listed", () => {
  const m = parsePanelData(
    {
      fumiPanels: 1,
      pages: [
        { page: 0, panels: [r(0.5, 0, 0.5, 0.4), r(0, 0, 0.5, 0.4), r(0.1, 0.3, 0.8, 0.7)] },
        { path: "vol/p3.png", panels: [r(0, 0, 1, 1)] },
      ],
    },
    paths,
  );
  assert.deepEqual([...m.keys()], [0, 2]);
  assert.deepEqual(m.get(0), [r(0.5, 0, 0.5, 0.4), r(0, 0, 0.5, 0.4), r(0.1, 0.3, 0.8, 0.7)]);
  assert.deepEqual(m.get(2), [r(0, 0, 1, 1)]);
});

test("JSON text, a bare file name and a leading slash", () => {
  const m = parsePanelData('{"fumiPanels":1,"pages":[{"path":"p2.png","panels":[{"x":0,"y":0,"w":1,"h":0.5}]},{"path":"/vol/p1.png","panels":[]}]}', paths);
  assert.deepEqual(m.get(1), [r(0, 0, 1, 0.5)]);
  // An empty list shows the page whole.
  assert.deepEqual(m.get(0), []);
  // A file name shared by two pages names neither.
  assert.equal(parsePanelData({ fumiPanels: 1, pages: [{ path: "p.png", panels: [r(0, 0, 1, 1)] }] }, ["a/p.png", "b/p.png"]).size, 0);
});

test("unusable data as a whole: null, so panels are detected", () => {
  for (const bad of ["", "{", "null", "[]", 42, null, {}, { fumiPanels: 2, pages: [] }, { fumiPanels: "1", pages: [] }, { fumiPanels: 1, pages: {} }]) {
    assert.equal(parsePanelData(bad, paths), null, JSON.stringify(bad));
  }
});

test("malformed entries and panels are ignored, the rest kept", () => {
  const m = parsePanelData(
    {
      fumiPanels: 1,
      pages: [
        null,
        "x",
        { page: 9, panels: [r(0, 0, 1, 1)] },
        { page: -1, panels: [r(0, 0, 1, 1)] },
        { page: 0.5, panels: [r(0, 0, 1, 1)] },
        { path: "missing.png", panels: [r(0, 0, 1, 1)] },
        { page: 1 },
        {
          page: 0,
          panels: [
            r(0, 0, 0, 1),
            r(0, 0, 1, -1),
            r(NaN, 0, 1, 1),
            r(0, 0, Infinity, 1),
            { x: "0", y: 0, w: 1, h: 1 },
            r(0.5, 0.5, 0.6, 0.5),
            r(-0.0005, 0, 1.0005, 0.5),
            r(0.2, 0.5, 0.3, 0.5),
          ],
        },
        // A later entry for the same page is ignored.
        { page: 0, panels: [r(0, 0, 1, 1)] },
        // Every panel invalid: the page keeps detection.
        { page: 2, panels: [r(2, 2, 1, 1)] },
      ],
    },
    paths,
  );
  assert.deepEqual([...m.keys()], [0]);
  assert.deepEqual(m.get(0), [r(0, 0, 1, 0.5), r(0.2, 0.5, 0.3, 0.5)]);
});

test("entry counts are capped", () => {
  const many = Array.from({ length: MAX_PANELS + 10 }, () => r(0, 0, 1, 1));
  const m = parsePanelData({ fumiPanels: 1, pages: [{ page: 0, panels: many }] }, paths);
  assert.equal(m.get(0).length, MAX_PANELS);
});
