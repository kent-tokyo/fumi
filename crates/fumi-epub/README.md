# fumi-epub

EPUB 2/3 parser for the fumi reader (OPF, NAV, spine, fixed layout, page-progression-direction).

Part of [fumi](https://github.com/kent-tokyo/fumi). Reads `container.xml`,
the OPF (metadata, manifest, spine with `page-progression-direction`,
`rendition:layout` and `page-spread-*`, cover image) and the table of
contents from the EPUB 3 nav document or the EPUB 2 NCX. Content is read
lazily from the archive. Also extracts plain body text (without ruby
readings) for full-text search.
