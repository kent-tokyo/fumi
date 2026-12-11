// Records the results printed by run.mjs (lines starting "W3C-RESULTS ")
// into expected.json, e.g. from a CI log: node test/w3c/record.mjs < ci.log
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const file = path.join(path.dirname(fileURLToPath(import.meta.url)), "expected.json");
const expected = JSON.parse(await fs.readFile(file, "utf8").catch(() => "{}"));
let input = "";
for await (const chunk of process.stdin) input += chunk;
for (const m of input.matchAll(/W3C-RESULTS (\{.*\})\s*$/gm)) {
  const { engine, results, notes } = JSON.parse(m[1]);
  expected[engine] = results;
  expected.notes = { ...expected.notes, [engine]: notes };
  console.log(`recorded ${engine}`);
}
await fs.writeFile(file, JSON.stringify(expected, null, 2) + "\n");
