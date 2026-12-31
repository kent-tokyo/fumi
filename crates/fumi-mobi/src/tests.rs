//! Tests on small books built in memory.

use super::*;

/// A PalmDB file from records.
pub(crate) fn palmdb(kind: &[u8; 8], recs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0u8; 78];
    out[..4].copy_from_slice(b"test");
    out[60..68].copy_from_slice(kind);
    out[76..78].copy_from_slice(&(recs.len() as u16).to_be_bytes());
    let mut at = 78 + 8 * recs.len() + 2;
    for (i, r) in recs.iter().enumerate() {
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(i as u32 * 2).to_be_bytes());
        at += r.len();
    }
    out.extend_from_slice(&[0, 0]);
    for r in recs {
        out.extend_from_slice(r);
    }
    out
}

fn put32(r: &mut [u8], at: usize, v: u32) {
    r[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// Record 0: PalmDOC header, MOBI header (length 0x108) and EXTH.
fn header(
    text_len: usize,
    text_records: u16,
    version: u32,
    first_res: u32,
    exth: &[(u32, &[u8])],
    extra: [u32; 6],
) -> Vec<u8> {
    let mut r = vec![0u8; 16 + 0x108];
    r[0..2].copy_from_slice(&1u16.to_be_bytes()); // no compression
    put32(&mut r, 4, text_len as u32);
    r[8..10].copy_from_slice(&text_records.to_be_bytes());
    r[10..12].copy_from_slice(&4096u16.to_be_bytes());
    r[16..20].copy_from_slice(b"MOBI");
    put32(&mut r, 20, 0x108);
    put32(&mut r, 24, 2);
    put32(&mut r, 28, 65001);
    put32(&mut r, 0x68, version);
    put32(&mut r, 0x6C, first_res);
    put32(&mut r, 0x80, 0x40);
    let [fdst, fdst_count, ncx, frag, skel, _] = extra;
    put32(&mut r, 0xC0, fdst);
    put32(&mut r, 0xC4, fdst_count);
    put32(&mut r, 0xF4, ncx);
    put32(&mut r, 0xF8, frag);
    put32(&mut r, 0xFC, skel);
    // EXTH
    let mut e = Vec::new();
    for (k, v) in exth {
        e.extend_from_slice(&k.to_be_bytes());
        e.extend_from_slice(&(v.len() as u32 + 8).to_be_bytes());
        e.extend_from_slice(v);
    }
    let mut ex = b"EXTH".to_vec();
    ex.extend_from_slice(&(e.len() as u32 + 12).to_be_bytes());
    ex.extend_from_slice(&(exth.len() as u32).to_be_bytes());
    ex.extend_from_slice(&e);
    r.extend_from_slice(&ex);
    let name_off = r.len();
    r.extend_from_slice(b"Full Name");
    put32(&mut r, 0x54, name_off as u32);
    put32(&mut r, 0x58, 9);
    r
}

fn png() -> Vec<u8> {
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    p.extend_from_slice(&[0; 16]);
    p
}

/// An INDX header + one entry record with the given TAGX and entries.
fn indx(
    tagx: &[[u8; 4]],
    control_bytes: u32,
    entries: &[(&[u8], Vec<u8>)],
    cncx: Option<Vec<u8>>,
) -> Vec<Vec<u8>> {
    let mut head = vec![0u8; 0xC0];
    head[..4].copy_from_slice(b"INDX");
    put32(&mut head, 4, 0xC0);
    put32(&mut head, 24, 1);
    put32(&mut head, 52, u32::from(cncx.is_some()));
    head.extend_from_slice(b"TAGX");
    head.extend_from_slice(&(12 + 4 * tagx.len() as u32).to_be_bytes());
    head.extend_from_slice(&control_bytes.to_be_bytes());
    for t in tagx {
        head.extend_from_slice(t);
    }
    let mut rec = vec![0u8; 0xC0];
    rec[..4].copy_from_slice(b"INDX");
    let mut offsets = Vec::new();
    for (name, body) in entries {
        offsets.push(rec.len() as u16);
        rec.push(name.len() as u8);
        rec.extend_from_slice(name);
        rec.extend_from_slice(body);
    }
    let idxt = rec.len();
    put32(&mut rec, 20, idxt as u32);
    put32(&mut rec, 24, entries.len() as u32);
    rec.extend_from_slice(b"IDXT");
    for o in offsets {
        rec.extend_from_slice(&o.to_be_bytes());
    }
    let mut out = vec![head, rec];
    out.extend(cncx);
    out
}

/// Forward varint with the end bit on the last byte.
fn vint(v: u32) -> Vec<u8> {
    let mut b = vec![(v & 0x7F) as u8 | 0x80];
    let mut v = v >> 7;
    while v > 0 {
        b.insert(0, (v & 0x7F) as u8);
        v >>= 7;
    }
    b
}

#[test]
fn mobi6_book() {
    let tpl = "<html><head><guide></guide></head><body><p>Contents: <a filepos=0000000000>chapter two</a></p><mbp:pagebreak/><p>Two <img recindex=\"00001\"/></p></body></html>";
    let at = tpl.find("<mbp").unwrap();
    let text = tpl.replace("0000000000", &format!("{at:010}"));
    let text = text.as_bytes();
    let cncx = {
        let mut c = vint(3);
        c.extend_from_slice(b"Two");
        c
    };
    // NCX: tag 1 (filepos) and tag 3 (label offset), one control byte.
    let mut ncx_body = vec![0b0000_0101];
    ncx_body.extend(vint(at as u32));
    ncx_body.extend(vint(0));
    let ncx = indx(
        &[[1, 1, 1, 0], [3, 1, 4, 0], [0, 0, 0, 1]],
        1,
        &[(b"0", ncx_body)],
        Some(cncx),
    );
    let mut recs = vec![
        header(
            text.len(),
            1,
            6,
            2,
            &[
                (100, b"An Author"),
                (503, b"Title"),
                (524, b"en"),
                (201, &0u32.to_be_bytes()),
            ],
            [NULL, 0, 3, NULL, NULL, 0],
        ),
        text.to_vec(),
        png(),
    ];
    recs.extend(ncx);
    let epub = to_epub(&palmdb(b"BOOKMOBI", &recs)).unwrap();
    let book = fumi_epub::Epub::open(epub).unwrap();
    assert_eq!(book.package.metadata.title, "Title");
    assert_eq!(book.package.metadata.creators, ["An Author"]);
    assert_eq!(book.package.spine.len(), 2);
    let p0 = String::from_utf8(book.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(
        p0.contains(&format!(
            "<a href=\"part0001.html#filepos{at}\">chapter two</a>"
        )),
        "{p0}"
    );
    let p1 = String::from_utf8(book.read_spine(1).unwrap().into_owned()).unwrap();
    assert!(
        p1.contains(&format!("<a id=\"filepos{at}\"></a><mbp:pagebreak/>")),
        "{p1}"
    );
    assert!(p1.contains("<img src=\"res-00001.png\"/>"), "{p1}");
    assert!(book.read("OEBPS/res-00001.png").is_ok());
    assert_eq!(book.package.toc.len(), 1);
    assert_eq!(book.package.toc[0].label, "Two");
    assert_eq!(
        book.package.toc[0].href,
        format!("OEBPS/part0001.html#filepos{at}")
    );
    let opf = String::from_utf8(book.read("OEBPS/content.opf").unwrap().into_owned()).unwrap();
    assert!(opf.contains("properties=\"cover-image\""));
}

#[test]
fn kf8_book() {
    // Flow 0: one skeleton with one fragment; flow 1: CSS.
    let skel = b"<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><head><link href=\"kindle:flow:0001?mime=text/css\" rel=\"stylesheet\"/></head><body aid=\"0\"></body></html>";
    let frag = b"<p aid=\"1\">Hello <a href=\"kindle:pos:fid:0000:off:0000000000\">here</a> <img src=\"kindle:embed:0001?mime=image/png\"/></p>";
    let css = b"p { color: red; }";
    let insert = skel.windows(7).position(|w| w == b"</body>").unwrap();
    let mut text = skel.to_vec();
    text.extend_from_slice(frag);
    let flow0 = text.len();
    text.extend_from_slice(css);

    let mut fdst = b"FDST".to_vec();
    fdst.extend_from_slice(&12u32.to_be_bytes());
    fdst.extend_from_slice(&2u32.to_be_bytes());
    for v in [0, flow0 as u32, flow0 as u32, text.len() as u32] {
        fdst.extend_from_slice(&v.to_be_bytes());
    }
    // SKEL: tag 1 (fragment count), tag 6 (start, length: 2 values).
    let mut sk = vec![0b0000_0101];
    sk.extend(vint(1));
    sk.extend(vint(0));
    sk.extend(vint(skel.len() as u32));
    let skel_idx = indx(
        &[[1, 1, 1, 0], [6, 2, 4, 0], [0, 0, 0, 1]],
        1,
        &[(b"SKEL0000000000", sk)],
        None,
    );
    // FRAG: name = insert position, tag 6 (start, length).
    let mut fr = vec![0b0000_0001];
    fr.extend(vint(skel.len() as u32));
    fr.extend(vint(frag.len() as u32));
    let name = insert.to_string();
    let frag_idx = indx(
        &[[6, 2, 1, 0], [0, 0, 0, 1]],
        1,
        &[(name.as_bytes(), fr)],
        None,
    );
    // NCX: tag 3 (label), tag 6 (fid, off).
    let mut nc = vec![0b0000_0011];
    nc.extend(vint(0));
    nc.extend(vint(0));
    nc.extend(vint(0));
    let mut cncx = vint(5);
    cncx.extend_from_slice(b"Start");
    let ncx_idx = indx(
        &[[3, 1, 1, 0], [6, 2, 2, 0], [0, 0, 0, 1]],
        1,
        &[(b"0", nc)],
        Some(cncx),
    );

    // Records: 0 header, 1 text, 2 image, 3 FDST, 4-5 SKEL, 6-7 FRAG, 8-10 NCX.
    let mut recs = vec![
        header(
            text.len(),
            1,
            8,
            2,
            &[(503, b"KF8 Book")],
            [3, 2, 8, 6, 4, 0],
        ),
        text.clone(),
        png(),
        fdst,
    ];
    recs.extend(skel_idx);
    recs.extend(frag_idx);
    recs.extend(ncx_idx);
    let epub = to_epub(&palmdb(b"BOOKMOBI", &recs)).unwrap();
    let book = fumi_epub::Epub::open(epub).unwrap();
    assert_eq!(book.package.metadata.title, "KF8 Book");
    assert_eq!(book.package.spine.len(), 1);
    let part = String::from_utf8(book.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(
        part.contains("<body id=\"aid-0\" aid=\"0\"><p id=\"aid-1\" aid=\"1\">Hello"),
        "{part}"
    );
    assert!(part.contains("href=\"flow0001.css\""), "{part}");
    assert!(
        part.contains("<a href=\"part0000.xhtml#aid-1\">here</a>"),
        "{part}"
    );
    assert!(part.contains("<img src=\"res-00001.png\"/>"), "{part}");
    assert_eq!(book.read("OEBPS/flow0001.css").unwrap().as_ref(), css);
    assert_eq!(book.package.toc.len(), 1);
    assert_eq!(book.package.toc[0].label, "Start");
    assert_eq!(book.package.toc[0].href, "OEBPS/part0000.xhtml#aid-1");
}

#[test]
fn rejects_drm_and_other_files() {
    let mut h = header(4, 1, 6, NULL, &[], [NULL, 0, NULL, NULL, NULL, 0]);
    h[12..14].copy_from_slice(&2u16.to_be_bytes());
    let file = palmdb(b"BOOKMOBI", &[h, b"text".to_vec()]);
    assert_eq!(to_epub(&file), Err(Error::Encrypted));
    assert_eq!(to_epub(b"not a book"), Err(Error::NotMobi));
    assert!(is_mobi(&file));
}

#[test]
fn compressed_text() {
    // PalmDOC compression with a trailing multibyte entry.
    let mut h = header(10, 1, 6, NULL, &[], [NULL, 0, NULL, NULL, NULL, 0]);
    h[0..2].copy_from_slice(&2u16.to_be_bytes());
    h[0xF2..0xF4].copy_from_slice(&1u16.to_be_bytes());
    let rec = vec![
        b'<', b'b', b'o', b'd', b'y', b'>', b'a', b'b', b'c', 0x80, 0x18, b'<', 0,
    ];
    let epub = to_epub(&palmdb(b"BOOKMOBI", &[h, rec])).unwrap();
    let book = fumi_epub::Epub::open(epub).unwrap();
    let p = String::from_utf8(book.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(p.contains("<body>\nabcabc<\n</body>"), "{p}");
}

#[test]
fn damaged_files_are_errors() {
    let mut short = vec![0u8; 70];
    short[60..68].copy_from_slice(b"BOOKMOBI");
    assert!(to_epub(&short).is_err());
}

#[test]
fn contents_depth_is_limited() {
    use crate::package::{TocItem, tree};

    let items = (0..10_000usize)
        .map(|i| {
            let item = TocItem {
                label: i.to_string(),
                href: String::new(),
                children: Vec::new(),
            };
            (i.checked_sub(1), item)
        })
        .collect();
    let mut level = tree(items);
    let (mut depth, mut count) = (0, 0);
    while !level.is_empty() {
        depth += 1;
        count += level.len();
        level = level.into_iter().flat_map(|t| t.children).collect();
    }
    assert!(depth <= 34, "{depth}");
    assert_eq!(count, 10_000);
}

/// A HUFF record with 8-bit codes (byte `0xFF - n` is dictionary entry `n`)
/// and a CDIC record holding `entries` (bytes, already expanded).
fn huffman(entries: &[(&[u8], bool)]) -> (Vec<u8>, Vec<u8>) {
    let mut huff = b"HUFF\0\0\0\x18".to_vec();
    huff.extend_from_slice(&16u32.to_be_bytes());
    huff.extend_from_slice(&(16 + 1024u32).to_be_bytes());
    for i in 0..256u32 {
        // Byte 0xFD goes through the longer-code search: 7 bits, not final.
        let v: u32 = if i == 0xFD { 7 } else { (255 << 8) | 0x80 | 8 };
        huff.extend_from_slice(&v.to_be_bytes());
    }
    for len in 1..=32u32 {
        let (lo, hi): (u32, u32) = match len {
            7 => (0x7Fu32, 0),
            8 => (0, 255),
            _ => (0, 0),
        };
        huff.extend_from_slice(&lo.to_be_bytes());
        huff.extend_from_slice(&hi.to_be_bytes());
    }
    let mut cdic = b"CDIC\0\0\0\x10".to_vec();
    cdic.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    cdic.extend_from_slice(&8u32.to_be_bytes());
    let mut at = 2 * entries.len();
    for (e, _) in entries {
        cdic.extend_from_slice(&(at as u16).to_be_bytes());
        at += 2 + e.len();
    }
    for (e, done) in entries {
        let flag = if *done { 0x8000 } else { 0 };
        cdic.extend_from_slice(&(e.len() as u16 | flag).to_be_bytes());
        cdic.extend_from_slice(e);
    }
    (huff, cdic)
}

#[test]
fn huffman_dictionary() {
    let (h, c) = huffman(&[
        (b"ab", true),
        (&[0xFF, 0xFF], false),
        (&[0xFD], false),
        (b"z", true),
    ]);
    let mut huff = text::Huff::new(&h, &[&c]).unwrap();
    let mut out = Vec::new();
    // Entry 1 expands to entry 0 twice; the second use is cached.
    huff.unpack(&[0xFE, 0xFE, 0xFC], &mut out, 0).unwrap();
    assert_eq!(out, b"ababababz");
    // Entry 2 refers to itself, entry 255 does not exist.
    assert_eq!(
        huff.unpack(&[0xFD], &mut out, 0),
        Err(Error::Malformed("HUFF loop"))
    );
    assert_eq!(
        huff.unpack(&[0x00], &mut out, 0),
        Err(Error::Malformed("HUFF code out of range"))
    );
    assert_eq!(
        huff.unpack(&[0xFF], &mut out, 33),
        Err(Error::Malformed("HUFF recursion"))
    );
}

#[test]
fn damaged_huffman_records() {
    let (h, c) = huffman(&[(b"ab", true)]);
    let new = |h: &[u8], c: &[u8]| text::Huff::new(h, &[c]).err();
    assert_eq!(new(b"nope", &c), Some(Error::Malformed("bad HUFF record")));
    assert_eq!(
        new(&h[..20], &c),
        Some(Error::Malformed("truncated HUFF record"))
    );
    let mut zero = h.clone();
    put32(&mut zero, 16, 0);
    assert_eq!(
        new(&zero, &c),
        Some(Error::Malformed("bad HUFF code length"))
    );
    assert_eq!(new(&h, b"nope"), Some(Error::Malformed("bad CDIC record")));
    assert_eq!(new(&h, &c[..17]), Some(Error::Malformed("CDIC")));
    assert_eq!(new(&h, &c[..c.len() - 1]), Some(Error::Malformed("CDIC")));
}

#[test]
fn huffman_book() {
    let (huff, cdic) = huffman(&[(b"<body>", true), (b"hello", true), (b"</body>", true)]);
    let mut h = header(18, 1, 6, NULL, &[], [NULL, 0, NULL, NULL, NULL, 0]);
    h[0..2].copy_from_slice(&17480u16.to_be_bytes());
    put32(&mut h, 0x70, 2);
    put32(&mut h, 0x74, 2);
    // Byte 0xFD (entry 2) takes the longer-code path.
    let recs = [h.clone(), vec![0xFF, 0xFE, 0xFD], huff, cdic];
    let epub = to_epub(&palmdb(b"BOOKMOBI", &recs)).unwrap();
    let book = fumi_epub::Epub::open(epub).unwrap();
    let p = String::from_utf8(book.read_spine(0).unwrap().into_owned()).unwrap();
    assert!(p.contains("hello"), "{p}");

    put32(&mut h, 0x70, 9);
    let file = palmdb(b"BOOKMOBI", &[h.clone(), Vec::new()]);
    assert_eq!(to_epub(&file), Err(Error::Malformed("no HUFF record")));
    h[0..2].copy_from_slice(&3u16.to_be_bytes());
    let file = palmdb(b"BOOKMOBI", &[h, Vec::new()]);
    assert_eq!(to_epub(&file), Err(Error::UnsupportedCompression(3)));
}

#[test]
fn image_and_font_records() {
    let font = |flags: u32, key: &[u8], body: &[u8]| {
        let mut r = vec![0u8; 24];
        r[..4].copy_from_slice(b"FONT");
        put32(&mut r, 8, flags);
        put32(&mut r, 12, 24 + key.len() as u32);
        put32(&mut r, 16, key.len() as u32);
        put32(&mut r, 20, 24);
        r.extend_from_slice(key);
        let xored = body.iter().enumerate().map(|(i, b)| {
            if key.is_empty() {
                *b
            } else {
                b ^ key[i % key.len()]
            }
        });
        r.extend(xored);
        r
    };
    let zipped = miniz_oxide::deflate::compress_to_vec_zlib(b"wOFFdata", 6);
    let recs = [
        b"GIF89a".to_vec(),
        b"BM0123456789abcdef".to_vec(),
        b"\xFF\xD8\xFF\xE0".to_vec(),
        font(2, b"key", b"OTTOdata"),
        font(1, b"", &zipped),
        font(0, b"", b"\0\x01\0\0data"),
        font(1, b"", b"not zlib"),
        b"other".to_vec(),
    ];
    let recs: Vec<&[u8]> = recs.iter().map(Vec::as_slice).collect();
    let res = resources(&recs, 0, recs.len());
    let names: Vec<&str> = res.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "res-00001.gif",
            "res-00002.bmp",
            "res-00003.jpg",
            "res-00004.otf",
            "res-00005.woff",
            "res-00006.ttf",
        ]
    );
    assert_eq!(res[3].data, b"OTTOdata");
    assert_eq!(res[4].data, b"wOFFdata");
}

#[test]
fn print_replica_pdf() {
    let pdf = b"%PDF-1.7 body %%EOF";
    let mut text = b"%MOP table ".to_vec();
    text.extend_from_slice(pdf);
    text.extend_from_slice(b" tail");
    let h = header(text.len(), 1, 6, NULL, &[], [NULL, 0, NULL, NULL, NULL, 0]);
    let file = palmdb(b"BOOKMOBI", &[h.clone(), text]);
    assert_eq!(print_replica(&file).unwrap(), pdf);
    let file = palmdb(b"BOOKMOBI", &[h, b"<body>".to_vec()]);
    assert!(print_replica(&file).is_none());
}

#[test]
fn errors_and_text_helpers() {
    for (e, s) in [
        (Error::NotMobi, "not a MOBI / AZW3 book"),
        (Error::Encrypted, "the book is protected by DRM"),
        (
            Error::UnsupportedCompression(7),
            "unsupported text compression 7",
        ),
        (Error::Malformed("x"), "malformed MOBI: x"),
    ] {
        assert_eq!(e.to_string(), s);
    }
    assert_eq!(decode(b"\x93q\x94\xe9", false), "“q”é");
    assert_eq!(palmdoc_decompress(b"abc"), b"abc");
}
