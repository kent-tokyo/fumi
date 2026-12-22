// @ts-check
// Comics and PDF as one vertical strip of pages (flow="scrolled"): pages
// load as they near the screen and are freed far from it.

/**
 * What the strip needs of the reader.
 * @typedef {object} StripHost
 * @property {HTMLElement} box the scrolling element
 * @property {any} book the open book
 * @property {boolean} wanted whether the book is to be shown as a strip
 * @property {number} section the current page
 * @property {() => void} clearSpread removes the paged view
 * @property {(shown: boolean) => void} shown the strip was built or removed
 * @property {(index: number) => Promise<unknown>} fontsFor loads the fonts a PDF page needs
 * @property {(index: number, width: number, height: number) => Promise<{ width: number, height: number, bitmap: ImageBitmap, missing: string[] }>} render a PDF page
 * @property {(families: string[]) => void} needFonts
 * @property {(el: HTMLElement) => Promise<void>} addTextLayers selection, links and search matches of a PDF page
 * @property {(index: number) => Promise<string>} imageUrl
 * @property {(index: number, settled: Promise<unknown>) => void} releaseUrls frees a page's image URLs once it is done with them
 * @property {(index: number) => void} located the current page changed
 * @property {(err: unknown) => void} failed
 * @property {number} keep how many pages stay loaded on each side
 */

export class Strip {
  /** @type {StripHost} */
  #host;

  /** @param {StripHost} host */
  constructor(host) {
    this.#host = host;
  }

  /** @type {IntersectionObserver | null} */
  #observer = null;
  /** Pages of the strip with an image or canvas, by index. @type {Set<number>} */
  #loaded = new Set();
  #timer = 0;
  #token = 0;

  get active() {
    return Boolean(this.#observer);
  }

  /** Builds or removes the strip to match the `flow` attribute. */
  setup() {
    if (this.#host.wanted === this.active) return;
    if (this.active) return this.teardown();
    this.#host.clearSpread();
    const sizes = this.#host.book.sizes || [];
    const box = this.#host.box;
    box.replaceChildren(
      ...this.#host.book.sections.map((/** @type {any} */ _, /** @type {number} */ i) => {
        const el = document.createElement("div");
        el.dataset.index = String(i);
        const w = sizes[2 * i];
        const h = sizes[2 * i + 1];
        if (w > 0 && h > 0) el.style.setProperty("--r", String(w / h));
        if (this.#host.book.format === "pdf") {
          el.className = "pdf-page";
          el.setAttribute("role", "img");
          el.setAttribute("aria-label", `Page ${i + 1}`);
        }
        return el;
      }),
    );
    this.#observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) this.#load(Number(/** @type {HTMLElement} */ (e.target).dataset.index));
      },
      { root: box, rootMargin: "150% 0px" },
    );
    for (const el of box.children) this.#observer.observe(el);
    this.#host.shown(true);
  }

  teardown() {
    this.#observer?.disconnect();
    this.#observer = null;
    ++this.#token;
    for (const i of this.#loaded) this.#release(i);
    this.#loaded.clear();
    this.#host.box.replaceChildren();
    this.#host.shown(false);
  }

  /** Puts a page's image into the strip. @param {number} index */
  async #load(index) {
    if (this.#loaded.has(index)) return;
    const el = /** @type {HTMLElement | undefined} */ (this.#host.box.children[index]);
    if (!el) return;
    this.#loaded.add(index);
    const token = this.#token;
    try {
      if (this.#host.book.format === "pdf") {
        const scale = Math.min(3, globalThis.devicePixelRatio || 1);
        const w = Math.max(1, Math.round(el.clientWidth * scale));
        const h = Math.max(1, Math.round(el.clientHeight * scale)) + 1;
        await this.#host.fontsFor(index);
        const { width, height, bitmap, missing } = await this.#host.render(index, w, h);
        if (missing.length) this.#host.needFonts(missing);
        if (token !== this.#token || !this.#loaded.has(index)) return bitmap.close();
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        canvas.getContext("2d")?.drawImage(bitmap, 0, 0);
        bitmap.close();
        el.replaceChildren(canvas);
        await this.#host.addTextLayers(el);
      } else {
        const img = new Image();
        img.alt = `Page ${index + 1}`;
        img.draggable = false;
        img.src = await this.#host.imageUrl(index);
        if (token !== this.#token || !this.#loaded.has(index)) return;
        el.replaceChildren(img);
        if (!el.style.getPropertyValue("--r")) {
          await img.decode().catch(() => {});
          if (img.naturalWidth) el.style.setProperty("--r", String(img.naturalWidth / img.naturalHeight));
        }
      }
    } catch (err) {
      this.#loaded.delete(index);
      this.#host.failed(err);
    }
  }

  /** Frees a page's image (its box keeps the page's size). @param {number} index */
  #release(index) {
    const el = this.#host.box.children[index];
    const img = el?.querySelector("img");
    el?.replaceChildren();
    // Revoke only once a still-loading image is done with its URL.
    const settled = img && !img.complete ? img.decode().catch(() => {}) : Promise.resolve();
    this.#host.releaseUrls(index, settled);
  }

  /** The first page whose bottom is below the top of the strip. */
  #top() {
    const top = this.#host.box.getBoundingClientRect().top + 1;
    const kids = /** @type {HTMLElement[]} */ ([...this.#host.box.children]);
    // Pages are stacked in order: binary search for the first one still on screen.
    let lo = 0;
    let hi = kids.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (kids[mid].getBoundingClientRect().bottom <= top) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  onScroll() {
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => {
      if (!this.active) return;
      const index = this.#top();
      // Release pages far from the screen; the observer loads them again.
      for (const i of [...this.#loaded]) {
        if (Math.abs(i - index) > 2 * this.#host.keep + 2) {
          this.#loaded.delete(i);
          this.#release(i);
          const el = this.#host.box.children[i];
          if (el) {
            this.#observer?.unobserve(el);
            this.#observer?.observe(el);
          }
        }
      }
      if (index !== this.#host.section) this.#host.located(index);
    }, 120);
  }

  /** Scrolls the strip to the top of a page. @param {number} index */
  goTo(index) {
    const el = /** @type {HTMLElement | undefined} */ (this.#host.box.children[index]);
    if (!el) return;
    this.#host.box.scrollTop = el.offsetTop;
    this.#host.located(index);
  }

  /** Whether the strip is scrolled to its start (-1) or end (1). @param {number} dir */
  atEdge(dir) {
    const b = this.#host.box;
    return dir > 0 ? b.scrollTop >= b.scrollHeight - b.clientHeight - 2 : b.scrollTop <= 2;
  }

  /** Scrolls the strip by about a screen. @param {number} dir */
  step(dir) {
    const b = this.#host.box;
    b.scrollTop += dir * Math.max(1, b.clientHeight - Math.min(48, Math.round(b.clientHeight * 0.08)));
    const index = this.#top();
    if (index !== this.#host.section) this.#host.located(index);
  }
}
