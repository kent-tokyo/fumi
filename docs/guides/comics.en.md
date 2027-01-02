# A web viewer for CBZ and manga (CBR, CB7 too)

```html
<script type="module" src="https://cdn.jsdelivr.net/npm/fumi-reader@0.1.13/dist/fumi-reader.js"></script>
<fumi-reader src="/comics/vol1.cbz" controls direction="rtl" style="height: 80vh"></fumi-reader>
```

- Formats: CBZ or ZIP of images, CBR, CB7, CBT, LZH, or a folder of images.
  Pages are in natural order (`p2` before `p10`).
- Right-to-left reading comes from `ComicInfo.xml`, or set `direction="rtl"`.
- Two-page spreads: `spread="auto"`, `"single"` or `"double"`; landscape
  scans are shown alone.
- `flow="scrolled"` shows one vertical strip (webtoon style).
- `panel-view` steps through a page panel by panel. Panels are found along the
  gutters, or given by a `fumi-panels.json` in the archive.
- A large CBZ from a URL is read in parts when the server answers range
  requests.

It does not open DRM-protected files.
