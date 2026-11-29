# Security policy

fumi opens files from untrusted sources (EPUB, ZIP/CBZ, PDF and text), so
bugs in its parsers can matter. Reports are welcome.

## Supported versions

fumi has not been released yet. Fixes go to the `main` branch; once
versions are published, the latest release will receive security fixes.

## Reporting a vulnerability

Please do not open a public issue. Report privately through GitHub:
**Security** tab → **Report a vulnerability** on
[kent-tokyo/fumi](https://github.com/kent-tokyo/fumi/security/advisories/new).

Include the affected crate or package, a description, and if possible a
file that reproduces the problem. You should hear back within a week.

Examples of what is in scope:

- Crashes, hangs or unbounded memory use on crafted files (ZIP bombs,
  malformed EPUB, CBZ or PDF)
- Script in a book escaping the sandboxed iframe of `<fumi-reader>`, or
  reaching the embedding page
- Path traversal or reading outside an archive

Issues in [harumi](https://github.com/kent-tokyo/harumi) itself are best
reported there.
