// Prints a Markdown table of the W3C EPUB test results per engine.
// Usage: node test/w3c/report.mjs           (this run: test/w3c/results/*.json)
//        node test/w3c/report.mjs --expected (the recorded expected.json, for RESULTS.md)
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const ENGINES = ["chromium", "webkit", "firefox"];
const NAMES = { chromium: "Chromium", webkit: "WebKit", firefox: "Firefox" };
const suite = JSON.parse(await fs.readFile(path.join(here, "suite.json"), "utf8"));

const runs = {};
const notes = {};
if (process.argv.includes("--expected")) {
  const expected = JSON.parse(await fs.readFile(path.join(here, "expected.json"), "utf8"));
  for (const e of ENGINES) {
    if (!expected[e]) continue;
    runs[e] = expected[e];
    for (const [id, n] of Object.entries(expected.notes?.[e] || {})) if (!(id in notes)) notes[id] = n;
  }
} else {
  for (const e of ENGINES) {
    const r = await fs.readFile(path.join(here, "results", `${e}.json`), "utf8").catch(() => null);
    if (!r) continue;
    const j = JSON.parse(r);
    runs[e] = j.tests;
    for (const [id, n] of Object.entries(j.notes || {})) if (!(id in notes)) notes[id] = n;
  }
}
const engines = ENGINES.filter((e) => runs[e]);
const ids = [...new Set(engines.flatMap((e) => Object.keys(runs[e])))].sort();
const mark = (v) => (v === true ? "✅" : v === false ? "❌" : "—");
const GROUPS = [
  ["css-", "CSS (EPUB prefixed properties, CJK typesetting)"],
  ["cnt-", "Content documents and fonts"],
  ["ocf-", "Container (OCF), font obfuscation"],
  ["nav-", "Navigation"],
  ["lay-", "Layout (fixed layout, spreads)"],
  ["fxl-", "Layout (fixed layout, spreads)"],
  ["pkg-", "Package document"],
  ["pub-", "Publication resources"],
  ["pss-", "Structural semantics"],
  ["mol-", "Media overlays"],
  ["scr-", "Scripting"],
  ["sec-", "Security"],
];

const out = [];
out.push(`## W3C EPUB tests (w3c/epub-tests@${suite.commit.slice(0, 7)})\n`);
out.push(`| | ${engines.map((e) => NAMES[e]).join(" | ")} |`);
out.push(`|---|${engines.map(() => "---:").join("|")}|`);
for (const [label, v] of [["passed", true], ["failed", false], ["not checked by machine", null]]) {
  out.push(`| ${label} | ${engines.map((e) => Object.values(runs[e]).filter((x) => x === v).length).join(" | ")} |`);
}
out.push("");
out.push("✅ pass · ❌ fail · — not applicable or not checked by machine (reason in the last column)\n");
let group = "";
for (const id of ids) {
  const g = GROUPS.find(([p]) => id.startsWith(p))?.[1] || "Other";
  if (g !== group) {
    out.push(`\n### ${g}\n`);
    out.push(`| Test | ${engines.map((e) => NAMES[e]).join(" | ")} | Note |`);
    out.push(`|---|${engines.map(() => ":---:").join("|")}|---|`);
    group = g;
  }
  const allNull = engines.every((e) => runs[e][id] === null);
  const allPass = engines.every((e) => runs[e][id] === true);
  const note = allPass ? "" : (notes[id] || "").replace(/\|/g, "\\|").slice(0, 140);
  out.push(`| [${id}](https://w3c.github.io/epub-tests/#${id}) | ${engines.map((e) => mark(runs[e][id])).join(" | ")} | ${allNull || !allPass ? note : ""} |`);
}
console.log(out.join("\n"));
