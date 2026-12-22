import { test } from "node:test";
import assert from "node:assert/strict";
import { cfiEscape, cfiParse, cfiSplit } from "../src/positions.js";

test("a CFI splits outside assertions and escapes", () => {
  assert.deepEqual(cfiSplit("/6/4[a!b]!/4/1:3", "!"), ["/6/4[a!b]", "/4/1:3"]);
  assert.deepEqual(cfiSplit("a^,b,c", ","), ["a^,b", "c"]);
});

test("a CFI path parses into steps, ids and an offset", () => {
  assert.deepEqual(cfiParse("/4/2[intro^]x]/1:12"), {
    steps: [{ index: 4, id: "" }, { index: 2, id: "intro]x" }, { index: 1, id: "" }],
    offset: 12,
  });
});

test("ids are escaped for CFI", () => {
  assert.equal(cfiEscape("a[1];b"), "a^[1^]^;b");
});
