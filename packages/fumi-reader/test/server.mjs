// The static file server shared by the browser tests and the benchmark.
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";

export const TYPES = {
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".html": "text/html",
  ".epub": "application/epub+zip",
  ".cbz": "application/zip",
  ".zip": "application/zip",
  ".txt": "text/plain",
  ".pdf": "application/pdf",
  ".ttf": "font/ttf",
  ".xml": "application/atom+xml",
  ".json": "application/opds+json",
};

export const typeOf = (file) => TYPES[path.extname(file)] || "application/octet-stream";

/** The `[first, last]` bytes a `Range` header asks of `length` bytes, or null. */
export function rangeOf(req, length) {
  const m = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range ?? "");
  if (!m) return null;
  return [Number(m[1]), Math.min(length - 1, m[2] ? Number(m[2]) : length - 1)];
}

/** Listens on a free local port; resolves to the server and its base URL. */
export async function listen(handler) {
  const server = http.createServer(handler);
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, base: `http://127.0.0.1:${server.address().port}` };
}

/**
 * Serves the files under `root`. With `onRange`, range requests are answered
 * (and reported to it), except for URLs containing "norange".
 */
export function serve(root, { onRange } = {}) {
  return listen(async (req, res) => {
    const file = path.join(root, decodeURIComponent(new URL(req.url, "http://x").pathname));
    try {
      const body = await fs.readFile(file);
      const type = typeOf(file);
      const range = onRange && !req.url.includes("norange") && rangeOf(req, body.length);
      if (range) {
        const [a, b] = range;
        onRange({ file: path.basename(file), a, b });
        res.writeHead(206, { "content-type": type, "content-range": `bytes ${a}-${b}/${body.length}` });
        res.end(body.subarray(a, b + 1));
        return;
      }
      res.writeHead(200, { "content-type": type });
      res.end(body);
    } catch {
      res.writeHead(404).end();
    }
  });
}
