import { test } from "node:test";
import assert from "node:assert/strict";
import { glyphAt, spanRects, spanText, wordAt } from "../src/pdf-text.js";

// "ab c" on one line, then 中文 on the next.
const g = {
  text: ["a", "b", "c", "中", "文"],
  sep: "__ n_",
  vertical: [0, 0, 0, 0, 0],
  rects: new Float32Array([0, 0, 0.125, 0.125, 0.125, 0, 0.125, 0.125, 0.5, 0, 0.125, 0.125, 0, 0.25, 0.125, 0.125, 0.125, 0.25, 0.125, 0.125]),
};

test("the glyph at or near a point", () => {
  assert.equal(glyphAt(g, 0.15, 0.05, 0.1), 1);
  assert.equal(glyphAt(g, 0.9, 0.9, 0.1), -1);
});

test("text and boxes of a span", () => {
  assert.equal(spanText(g, 0, 4), "ab c\n中文");
  assert.deepEqual(spanRects(g, 0, 4), [
    [0, 0, 0.625, 0.125],
    [0, 0.25, 0.25, 0.125],
  ]);
});

test("a word, and a CJK character as a word of its own", () => {
  assert.deepEqual(wordAt(g, 1), [0, 1]);
  assert.deepEqual(wordAt(g, 3), [3, 3]);
});
