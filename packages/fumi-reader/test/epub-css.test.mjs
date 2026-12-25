// Unit tests for the prefixed EPUB CSS properties: node --test test/
import { test } from "node:test";
import assert from "node:assert/strict";
import { epubCss } from "../src/epub-css.js";

test("prefixed writing modes gain the standard property", () => {
  assert.equal(epubCss("html { -epub-writing-mode: vertical-rl; }"), "html { -epub-writing-mode: vertical-rl; writing-mode: vertical-rl; }");
  assert.equal(epubCss("body{-webkit-writing-mode:vertical-rl}"), "body{-webkit-writing-mode:vertical-rl; writing-mode: vertical-rl}");
  assert.equal(epubCss("p { -epub-writing-mode: tb-rl !important }"), "p { -epub-writing-mode: tb-rl !important; writing-mode: vertical-rl !important}");
  assert.equal(epubCss("-epub-writing-mode: vertical-rl"), "-epub-writing-mode: vertical-rl; writing-mode: vertical-rl");
});

test("tate-chu-yoko, emphasis dots, orientation and ruby", () => {
  assert.equal(epubCss(".tcy { -epub-text-combine: horizontal; }"), ".tcy { -epub-text-combine: horizontal; text-combine-upright: all; -webkit-text-combine: horizontal; }");
  assert.equal(epubCss(".tcy { -epub-text-combine-horizontal: all }"), ".tcy { -epub-text-combine-horizontal: all; text-combine-upright: all; -webkit-text-combine: horizontal}");
  assert.equal(epubCss(".em { -epub-text-emphasis-style: filled sesame; }"), ".em { -epub-text-emphasis-style: filled sesame; text-emphasis-style: filled sesame; -webkit-text-emphasis-style: filled sesame; }");
  assert.equal(epubCss(".u { -epub-text-orientation: upright; }"), ".u { -epub-text-orientation: upright; text-orientation: upright; }");
  assert.equal(epubCss(".s { -epub-text-orientation: sideways-right; }"), ".s { -epub-text-orientation: sideways-right; text-orientation: sideways; }");
  assert.equal(epubCss("ruby { -webkit-ruby-position: after; }"), "ruby { -webkit-ruby-position: after; ruby-position: under; }");
  assert.equal(epubCss("p { -epub-line-break: strict; -epub-word-break: keep-all; }"), "p { -epub-line-break: strict; line-break: strict; -epub-word-break: keep-all; word-break: keep-all; }");
  assert.equal(epubCss("p { -epub-text-align-last: center; }"), "p { -epub-text-align-last: center; text-align-last: center; }");
  assert.equal(epubCss(".fw { text-transform: -epub-fullwidth; }"), ".fw { text-transform: full-width; }");
});

test("leaves the rest alone", () => {
  const css = "@supports (-epub-writing-mode: vertical-rl) { a::-webkit-scrollbar { color: red } } p { writing-mode: horizontal-tb; -webkit-user-select: none }";
  assert.equal(epubCss(css), css);
  assert.equal(epubCss("p { color: red }"), "p { color: red }");
});

test("selectors are no declarations, and long unclosed values stay quick", () => {
  assert.equal(epubCss("p { a:-webkit-hyphens: auto {} }"), "p { a:-webkit-hyphens: auto {} }");
  const start = Date.now();
  for (const part of ["-epub-word-break:a ", "-epub-word-break: ", "text-transform:-webkit-", " "]) epubCss(`-webkit-${part.repeat(20000)}`);
  assert.ok(Date.now() - start < 2000);
});
