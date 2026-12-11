#!/usr/bin/env python3
"""Fetches the W3C EPUB Reading Systems tests (https://w3c.github.io/epub-tests/)
at the pinned commit and packs each test directory into an .epub the way the
W3C's own generator does (generate/src/lib/epub.ts): `mimetype` stored first,
every other file deflated, `.DS_Store` left out. The test content is not
changed, so the books are the ones the W3C publishes.

Usage: python3 test/w3c/fetch.py [--large]
  --large  also fetches the eight image-heavy lay-pp-*/lay-roll-* books
           (about 220 MB); CI skips them.
Output: test/fixtures/w3c-suite/<test-id>.epub and COMMIT.
"""
import json, os, shutil, subprocess, sys, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "fixtures", "w3c-suite")
SUITE = json.load(open(os.path.join(HERE, "suite.json")))
COMMIT = SUITE["commit"]
LARGE = set(SUITE["large"])
REPO = "https://github.com/w3c/epub-tests.git"


def run(*args, cwd=None):
    subprocess.run(args, cwd=cwd, check=True)


def main():
    large = "--large" in sys.argv
    stamp = os.path.join(OUT, "COMMIT")
    want = f"{COMMIT}{' large' if large else ''}"
    if os.path.exists(stamp) and open(stamp).read().strip() == want:
        print(f"w3c-suite: up to date ({want})")
        return
    shutil.rmtree(OUT, ignore_errors=True)
    src = os.path.join(OUT, "src")
    os.makedirs(src)
    # Partial clone: only the blobs of the checked-out tests are downloaded.
    run("git", "init", "-q", src)
    run("git", "remote", "add", "origin", REPO, cwd=src)
    run("git", "config", "core.sparseCheckout", "true", cwd=src)
    patterns = ["/tests/"] + ([] if large else [f"!/tests/{t}/" for t in sorted(LARGE)])
    with open(os.path.join(src, ".git", "info", "sparse-checkout"), "w") as f:
        f.write("\n".join(patterns) + "\n")
    run("git", "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", COMMIT, cwd=src)
    run("git", "checkout", "-q", "FETCH_HEAD", cwd=src)
    tests = os.path.join(src, "tests")
    n = 0
    for name in sorted(os.listdir(tests)):
        d = os.path.join(tests, name)
        if not os.path.isdir(d):
            continue
        with zipfile.ZipFile(os.path.join(OUT, f"{name}.epub"), "w") as z:
            z.writestr(zipfile.ZipInfo("mimetype"), "application/epub+zip", compress_type=zipfile.ZIP_STORED)
            for root, dirs, files in os.walk(d):
                dirs.sort()
                for fn in sorted(files):
                    if fn in (".DS_Store", "mimetype"):
                        continue
                    p = os.path.join(root, fn)
                    z.write(p, os.path.relpath(p, d), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
        n += 1
    shutil.rmtree(src)
    open(stamp, "w").write(want + "\n")
    print(f"w3c-suite: packed {n} books from w3c/epub-tests@{COMMIT[:7]}")


main()
