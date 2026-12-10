// Type definitions for fumi-reader/catalog: <fumi-catalog> and the OPDS helpers.

import type { BookFormat } from "./fumi-reader.js";

export interface Link {
  href: string;
  type: string;
  rel: string;
  title: string;
}

export interface Navigation {
  title: string;
  href: string;
  type: string;
  summary: string;
  count?: number;
}

export interface Publication {
  id: string;
  title: string;
  authors: string[];
  summary: string;
  language: string;
  published: string;
  cover: string;
  thumbnail: string;
  /** Links the reader can open (not buy or subscribe). */
  acquisitions: Link[];
  links: Link[];
}

export interface Group {
  title: string;
  navigation: Navigation[];
  publications: Publication[];
}

export interface CatalogSearch {
  href: string;
  type: string;
  templated: boolean;
  base: string;
  /** Kept from the feed this one was reached from. */
  inherited?: boolean;
}

/** An OPDS 1.x (Atom) or 2.0 (JSON) feed, in one shape. */
export interface Catalog {
  url: string;
  title: string;
  subtitle: string;
  navigation: Navigation[];
  publications: Publication[];
  groups: Group[];
  next: string;
  previous: string;
  first: string;
  last: string;
  start: string;
  up: string;
  search: CatalogSearch | null;
  links: Link[];
}

export interface CatalogOpenDetail {
  url: string;
  format: BookFormat | undefined;
  publication: Publication;
  link: Link;
}

export interface FumiCatalogEventMap {
  "fumi-catalog-load": CustomEvent<{ catalog: Catalog }>;
  /** Cancel it to open the book another way. */
  "fumi-catalog-open": CustomEvent<CatalogOpenDetail>;
  "fumi-catalog-error": CustomEvent<{ error: unknown }>;
}

export interface FumiCatalogAttributes {
  /** The catalog's URL. */
  src?: string;
  /** id of the `<fumi-reader>` that opens books. */
  reader?: string;
  /** fetch credentials mode, e.g. `include`. */
  credentials?: RequestCredentials;
  /** Language of the labels; omit to follow the browser. */
  "ui-lang"?: string;
}

export class FumiCatalog extends HTMLElement {
  static observedAttributes: string[];
  /** The catalog shown, or null. */
  readonly catalog: Catalog | null;
  /** Shows the feed at `url`; `push: false` does not remember the current one for Back. */
  load(url: string, options?: { push?: boolean }): Promise<Catalog>;
  back(): Promise<void>;
  search(terms: string): Promise<Catalog>;
  /** Fires `fumi-catalog-open`, then (unless canceled) opens the publication in the reader. */
  open(publication: Publication, link?: Link): Promise<void>;

  connectedCallback(): void;
  attributeChangedCallback(name: string, old: string | null, value: string | null): void;

  addEventListener<K extends keyof FumiCatalogEventMap>(type: K, listener: (this: FumiCatalog, ev: FumiCatalogEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener<K extends keyof HTMLElementEventMap>(type: K, listener: (this: FumiCatalog, ev: HTMLElementEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
  removeEventListener<K extends keyof FumiCatalogEventMap>(type: K, listener: (this: FumiCatalog, ev: FumiCatalogEventMap[K]) => unknown, options?: boolean | EventListenerOptions): void;
  removeEventListener<K extends keyof HTMLElementEventMap>(type: K, listener: (this: FumiCatalog, ev: HTMLElementEventMap[K]) => unknown, options?: boolean | EventListenerOptions): void;
  removeEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | EventListenerOptions): void;
}

export function parseOpds(body: string, url: string): Catalog;
export function loadCatalog(url: string | URL, init?: RequestInit): Promise<Catalog>;
export function searchUrl(catalog: Catalog, terms: string, init?: RequestInit): Promise<string>;
export function searchCatalog(catalog: Catalog, terms: string, init?: RequestInit): Promise<Catalog>;
/** The reader format for a media type, or undefined to let the reader detect it. */
export function formatOf(type: string): BookFormat | undefined;
/** The acquisition the reader opens best (EPUB first), or undefined. */
export function bestAcquisition(pub: Publication): Link | undefined;

declare global {
  interface HTMLElementTagNameMap {
    "fumi-catalog": FumiCatalog;
  }
}
