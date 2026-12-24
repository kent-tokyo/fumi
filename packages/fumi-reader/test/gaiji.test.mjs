import { test } from "node:test";
import assert from "node:assert/strict";
import { replaceNotes } from "../src/gaiji.js";

test("gaiji by their JIS X 0213 position", () => {
  const cases = [
    ["※［＃「てへん＋劣」、第3水準1-84-77］", "挘"],
    ["※［＃「言＋墟のつくり」、第4水準2-88-74］", "譃"],
    ["※［＃二の字点、1-2-22］", "〻"],
    ["※［＃半濁点付き平仮名か、1-4-87］", "か\u309a"],
    ["※［＃「亜」、第1水準1-16-1］", "亜"],
  ];
  for (const [note, char] of cases) assert.equal(replaceNotes(`前${note}後`), `前${char}後`);
  // Unknown positions, page references and U+ notes are left to the parser.
  for (const note of ["※［＃「x」、第3水準1-95-1］", "※［＃「山＋奇」、U+5D0E、12-3］"]) {
    assert.equal(replaceNotes(note), note);
  }
});

test("accented Latin letters inside 〔〕", () => {
  assert.equal(replaceNotes("〔Cafe' de la pe:che, fac,ade, ae&ther〕"), "Café de la pëche, façade, æther");
  assert.equal(replaceNotes("〔plain words〕と〔注〕"), "〔plain words〕と〔注〕");
});
