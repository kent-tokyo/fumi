// Embedding <fumi-catalog> from TypeScript (compiled, not run).
import "fumi-reader/catalog";
import { bestAcquisition, formatOf, loadCatalog, type Catalog, type FumiCatalogAttributes } from "fumi-reader/catalog";

const catalog = document.createElement("fumi-catalog");
const attrs: FumiCatalogAttributes = { src: "https://example.org/opds", reader: "reader", credentials: "include" };
for (const [k, v] of Object.entries(attrs)) catalog.setAttribute(k, String(v));
catalog.addEventListener("fumi-catalog-open", (e) => {
  if (e.detail.format === "pdf") e.preventDefault();
});
catalog.addEventListener("fumi-catalog-load", (e) => console.log(e.detail.catalog.publications.length));

async function browse(): Promise<void> {
  const c: Catalog = await loadCatalog("https://example.org/opds");
  const pub = c.publications[0];
  if (!pub) return;
  const link = bestAcquisition(pub);
  if (link) console.log(formatOf(link.type));
  await catalog.open(pub);
}
void browse;
