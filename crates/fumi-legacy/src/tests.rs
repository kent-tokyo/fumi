use super::*;

fn spine(epub: &fumi_epub::Epub<Vec<u8>>) -> Vec<String> {
    (0..epub.package.spine.len())
        .map(|i| String::from_utf8(epub.read_spine(i).unwrap().into_owned()).unwrap())
        .collect()
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// A Palm database with the given type/creator and records.
fn pdb(name: &str, kind: &[u8; 8], records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0u8; 78];
    out[..name.len()].copy_from_slice(name.as_bytes());
    out[60..68].copy_from_slice(kind);
    out[76..78].copy_from_slice(&(records.len() as u16).to_be_bytes());
    let mut at = 78 + 8 * records.len() + 2;
    for (i, r) in records.iter().enumerate() {
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(i as u32).to_be_bytes());
        at += r.len();
    }
    out.extend_from_slice(&[0, 0]);
    for r in records {
        out.extend_from_slice(r);
    }
    out
}

#[test]
fn palmdoc() {
    let text = b"CHAPTER I\n\nIt was the best of times.\n";
    for compression in [1u16, 2] {
        let mut header = vec![0u8; 16];
        header[..2].copy_from_slice(&compression.to_be_bytes());
        header[4..8].copy_from_slice(&(text.len() as u32).to_be_bytes());
        header[8..10].copy_from_slice(&1u16.to_be_bytes());
        header[10..12].copy_from_slice(&4096u16.to_be_bytes());
        // Plain ASCII is stored as literals by PalmDOC compression.
        let book = pdb("A Tale", b"TEXtREAd", &[header, text.to_vec()]);
        assert!(is_text_pdb(&book));
        assert_eq!(pdb_name(&book), b"A Tale");
        assert_eq!(pdb_text(&book).unwrap(), text);
    }
    // A Mobipocket book is not plain text.
    let mut header = vec![0u8; 32];
    header[16..20].copy_from_slice(b"MOBI");
    assert!(!is_text_pdb(&pdb("Mobi", b"BOOKMOBI", &[header.clone()])));
    assert!(!is_text_pdb(&pdb("Mobi", b"TEXtREAd", &[header])));
}

#[test]
fn ztxt() {
    let text = "第一回 宴桃园豪杰三结义\n\n话说天下大势，分久必合，合久必分。\n".repeat(40);
    let z = miniz_oxide::deflate::compress_to_vec_zlib(text.as_bytes(), 6);
    let (a, b) = z.split_at(z.len() / 2);
    let mut header = vec![0u8; 24];
    header[..2].copy_from_slice(&0x012Cu16.to_be_bytes());
    header[2..4].copy_from_slice(&2u16.to_be_bytes());
    header[4..8].copy_from_slice(&(text.len() as u32).to_be_bytes());
    let book = pdb("Sanguo", b"zTXTGPlm", &[header, a.to_vec(), b.to_vec()]);
    assert!(is_text_pdb(&book));
    assert_eq!(pdb_text(&book).unwrap(), text.as_bytes());
}

#[test]
fn tcr() {
    let mut book = b"!!8-Bit!!".to_vec();
    for i in 0..=255u8 {
        if i == 0x80 {
            book.push(4);
            book.extend_from_slice(b"the ");
        } else {
            book.extend_from_slice(&[1, i]);
        }
    }
    book.extend_from_slice(b"In \x80beginning");
    assert!(is_tcr(&book));
    assert_eq!(tcr_text(&book).unwrap(), b"In the beginning");
    assert!(tcr_text(b"!!8-Bit!!\x05ab").is_err());
}

fn umd_chunk(out: &mut Vec<u8>, id: u16, data: &[u8]) {
    out.push(b'#');
    out.extend_from_slice(&id.to_le_bytes());
    out.push(0);
    out.push(5 + data.len() as u8);
    out.extend_from_slice(data);
}

fn umd_block(out: &mut Vec<u8>, check: u32, data: &[u8]) {
    out.push(b'$');
    out.extend_from_slice(&check.to_le_bytes());
    out.extend_from_slice(&(9 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
}

#[test]
fn umd() {
    let chapters = [
        ("第一回", "话说天下大势，分久必合，合久必分。"),
        ("第二回", "且说董卓字仲颖。"),
    ];
    let mut text = String::new();
    let mut offsets = Vec::new();
    for (title, body) in chapters {
        offsets.push(utf16(&text).len() as u32);
        text.push_str(&format!("{title}\u{2029}\u{3000}\u{3000}{body}\u{2029}"));
    }
    let raw = utf16(&text);
    let (a, b) = raw.split_at((raw.len() / 2) & !1);
    let mut f = vec![0x89, 0x9B, 0x9A, 0xDE];
    umd_chunk(&mut f, 0x01, &[1, 0, 0]);
    umd_chunk(&mut f, 0x02, &utf16("三国演义"));
    umd_chunk(&mut f, 0x03, &utf16("罗贯中"));
    umd_chunk(&mut f, 0x0B, &(raw.len() as u32).to_le_bytes());
    umd_chunk(&mut f, 0x83, &0x3001u32.to_le_bytes());
    umd_block(
        &mut f,
        0x3001,
        &offsets
            .iter()
            .flat_map(|o| o.to_le_bytes())
            .collect::<Vec<_>>(),
    );
    umd_chunk(&mut f, 0x84, &0x3002u32.to_le_bytes());
    let mut titles = Vec::new();
    for (t, _) in chapters {
        let t = utf16(t);
        titles.push(t.len() as u8);
        titles.extend(t);
    }
    umd_block(&mut f, 0x3002, &titles);
    // Text blocks, stored out of order.
    umd_block(
        &mut f,
        0x2002,
        &miniz_oxide::deflate::compress_to_vec_zlib(b, 6),
    );
    umd_block(
        &mut f,
        0x2001,
        &miniz_oxide::deflate::compress_to_vec_zlib(a, 6),
    );
    umd_chunk(&mut f, 0x81, &0x3003u32.to_le_bytes());
    umd_block(
        &mut f,
        0x3003,
        &[0x2001u32.to_le_bytes(), 0x2002u32.to_le_bytes()].concat(),
    );
    umd_chunk(&mut f, 0x82, &[1, 0x04, 0x30, 0, 0]);
    umd_block(&mut f, 0x3004, b"\xFF\xD8\xFF fake jpeg");
    let len = f.len() as u32 + 9;
    umd_chunk(&mut f, 0x0C, &len.to_le_bytes());

    assert!(is_umd(&f));
    let epub = fumi_epub::Epub::open(umd_to_epub(&f).unwrap()).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "三国演义");
    assert_eq!(m.creators, ["罗贯中"]);
    assert_eq!(m.language, "zh-Hans");
    let s = spine(&epub);
    assert_eq!(s.len(), 3, "{s:#?}");
    assert!(s[0].contains("images/cover.jpg"));
    assert!(s[1].contains("<h2 id=\"fumi-c1\">第一回</h2>"));
    assert!(s[1].contains("<p>话说天下大势，分久必合，合久必分。</p>"));
    assert!(!s[1].contains("董卓"));
    assert!(s[2].contains("<p>且说董卓字仲颖。</p>"));
    let toc: Vec<_> = epub.package.toc.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(toc, ["第一回", "第二回"]);

    // Picture books are refused.
    let mut comic = vec![0x89, 0x9B, 0x9A, 0xDE];
    umd_chunk(&mut comic, 0x01, &[2, 0, 0]);
    assert!(umd_to_epub(&comic).is_err());
}

fn encint(out: &mut Vec<u8>, mut v: u64) {
    let mut groups = vec![(v & 0x7F) as u8];
    v >>= 7;
    while v > 0 {
        groups.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.extend(groups.iter().rev());
}

/// A CHM with the given files; section-1 files are LZX-compressed with a
/// reset every two frames.
fn chm(lcid: u32, files0: &[(&str, Vec<u8>)], files1: &[(&str, Vec<u8>)]) -> Vec<u8> {
    // Section 1.
    let mut plain = Vec::new();
    let mut entries: Vec<(String, u64, u64, u64)> = Vec::new();
    for (name, data) in files1 {
        entries.push(((*name).into(), 1, plain.len() as u64, data.len() as u64));
        plain.extend_from_slice(data);
    }
    let mut compressed = Vec::new();
    let mut table = Vec::new();
    let mut enc = lzxc::Encoder::new(lzxc::WindowSize::KB64);
    for (i, slab) in plain.chunks(0x8000).enumerate() {
        if i > 0 && i % 2 == 0 {
            enc = lzxc::Encoder::new(lzxc::WindowSize::KB64);
        }
        table.push(compressed.len() as u64);
        compressed.extend(enc.encode_chunk(slab));
    }
    let mut control = Vec::new();
    for v in [6u32, u32::from_le_bytes(*b"LZXC"), 2, 2, 2, 1, 0] {
        control.extend_from_slice(&v.to_le_bytes());
    }
    let mut reset = Vec::new();
    for v in [2u32, table.len() as u32, 8, 0x28] {
        reset.extend_from_slice(&v.to_le_bytes());
    }
    for v in [plain.len() as u64, compressed.len() as u64, 0x8000] {
        reset.extend_from_slice(&v.to_le_bytes());
    }
    for v in &table {
        reset.extend_from_slice(&v.to_le_bytes());
    }
    // Section 0.
    let mut section0 = Vec::new();
    let mut add0 = |name: String, data: &[u8], section0: &mut Vec<u8>| {
        entries.push((name, 0, section0.len() as u64, data.len() as u64));
        section0.extend_from_slice(data);
    };
    for (name, data) in files0 {
        add0((*name).into(), data, &mut section0);
    }
    add0(
        "::DataSpace/Storage/MSCompressed/ControlData".into(),
        &control,
        &mut section0,
    );
    add0(
        "::DataSpace/Storage/MSCompressed/Content".into(),
        &compressed,
        &mut section0,
    );
    add0(
        "::DataSpace/Storage/MSCompressed/Transform/{7FC28940-9D31-11D0-9B27-00A0C91E9C7C}/InstanceData/ResetTable".into(),
        &reset,
        &mut section0,
    );
    // Directory: one listing chunk.
    let mut list = Vec::new();
    for (name, section, offset, length) in &entries {
        encint(&mut list, name.len() as u64);
        list.extend_from_slice(name.as_bytes());
        encint(&mut list, *section);
        encint(&mut list, *offset);
        encint(&mut list, *length);
    }
    let chunk = 0x1000usize;
    assert!(list.len() + 0x14 <= chunk);
    let mut pmgl = b"PMGL".to_vec();
    pmgl.extend_from_slice(&((chunk - 0x14 - list.len()) as u32).to_le_bytes());
    pmgl.extend_from_slice(&0u32.to_le_bytes());
    pmgl.extend_from_slice(&(-1i32).to_le_bytes());
    pmgl.extend_from_slice(&(-1i32).to_le_bytes());
    pmgl.extend(list);
    pmgl.resize(chunk, 0);
    let mut itsp = b"ITSP".to_vec();
    for v in [
        1u32,
        0x54,
        0x0A,
        chunk as u32,
        2,
        1,
        u32::MAX,
        0,
        0,
        u32::MAX,
        1,
    ] {
        itsp.extend_from_slice(&v.to_le_bytes());
    }
    itsp.resize(0x54, 0);
    let dir_len = itsp.len() + pmgl.len();
    let mut out = b"ITSF".to_vec();
    for v in [3u32, 0x60, 1, 0, lcid] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.resize(0x38, 0);
    for v in [0x60u64, 0, 0x60, dir_len as u64, (0x60 + dir_len) as u64] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend(itsp);
    out.extend(pmgl);
    out.extend(section0);
    out
}

fn system(entries: &[(u16, &[u8])]) -> Vec<u8> {
    let mut out = 3u32.to_le_bytes().to_vec();
    for (code, data) in entries {
        let mut d = data.to_vec();
        d.push(0);
        out.extend_from_slice(&code.to_le_bytes());
        out.extend_from_slice(&(d.len() as u16).to_le_bytes());
        out.extend(d);
    }
    out
}

#[test]
fn chm_book() {
    // GBK: 你好 (the test decoder knows only these two characters).
    let hhc = br#"<HTML><BODY><UL>
<LI><OBJECT type="text/sitemap"><param name="Name" value="&#20320;&#22909;"><param name="Local" value="html/a.htm"></OBJECT>
<UL><LI><OBJECT type="text/sitemap"><param name="Name" value="Part"><param name="Local" value="html/a.htm#p2"></OBJECT></UL>
<LI><OBJECT type="text/sitemap"><param name="Name" value="Folder"></OBJECT>
<UL><LI><OBJECT type="text/sitemap"><param name="Name" value="B"><param name="Local" value="ms-its:book.chm::/html/B.HTM"></OBJECT></UL>
</UL></BODY></HTML>"#;
    let mut a = b"<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=gb2312\"><link rel=stylesheet href=\"s.css\"></head><body><h1>\xC4\xE3\xBA\xC3</h1>".to_vec();
    // Enough text for three LZX frames, with a reset after the second.
    for i in 0..3000 {
        a.extend_from_slice(format!("<p>Line {i} of the first page.</p>\n").as_bytes());
    }
    a.extend_from_slice(b"<p id=\"p2\">end</p></body></html>");
    let b = b"<html><body><p>Second page <img src=\"pic.gif\"></p></body></html>".to_vec();
    let book = chm(
        0x0804,
        &[(
            "/#SYSTEM",
            system(&[
                (0, b"index.hhc"),
                (2, b"html/a.htm"),
                (3, b"\xC4\xE3\xBA\xC3"),
            ]),
        )],
        &[
            ("/index.hhc", hhc.to_vec()),
            ("/html/a.htm", a.clone()),
            ("/html/b.htm", b),
            ("/html/s.css", b"p{margin:0}".to_vec()),
            ("/html/pic.gif", b"GIF89a".to_vec()),
        ],
    );
    assert!(is_chm(&book));
    let decode = |label: &str, bytes: &[u8]| -> String {
        assert_eq!(label, "gb2312");
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i..].starts_with(b"\xC4\xE3\xBA\xC3") {
                out.extend_from_slice("你好".as_bytes());
                i += 4;
            } else {
                out.push(if bytes[i] < 0x80 { bytes[i] } else { b'?' });
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    };
    let decode_gbk = |label: &str, bytes: &[u8]| -> String {
        if label == "gbk" {
            decode("gb2312", bytes)
        } else {
            decode(label, bytes)
        }
    };
    let epub = fumi_epub::Epub::open(chm_to_epub(&book, &decode_gbk).unwrap()).unwrap();
    let m = &epub.package.metadata;
    assert_eq!(m.title, "你好");
    assert_eq!(m.language, "zh-Hans");
    let s = spine(&epub);
    assert_eq!(s.len(), 2);
    assert!(s[0].contains("charset=utf-8\""), "{}", &s[0][..200]);
    assert!(s[0].contains("<h1>你好</h1>"));
    assert!(s[0].contains("Line 2999 of the first page."));
    assert!(s[1].contains("Second page"));
    let toc = &epub.package.toc;
    assert_eq!(toc.len(), 2);
    assert_eq!(toc[0].label, "你好");
    assert_eq!(toc[0].children[0].href, "html/a.htm#p2");
    assert_eq!(toc[1].label, "Folder");
    assert_eq!(toc[1].href, "html/b.htm");
    let names: Vec<_> = epub
        .package
        .manifest
        .iter()
        .map(|m| m.path.as_str())
        .collect();
    assert!(
        names.contains(&"html/s.css") && names.contains(&"html/pic.gif"),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n.ends_with(".hhc")));
}

#[test]
fn damaged_tables_are_errors() {
    // A CHM whose directory offset overflows.
    let mut chm = vec![0u8; 0x60];
    chm[..4].copy_from_slice(b"ITSF");
    chm[8] = 0x60;
    chm[0x48..0x50].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(chm_to_epub(&chm, &|_, _| String::new()).is_err());

    // Palm records that are out of order would repeat the text.
    let mut book = pdb(
        "x",
        b"TEXtREAd",
        &[vec![0; 16], vec![b'a'; 4], vec![b'b'; 4]],
    );
    let second = book[78 + 8..78 + 12].to_vec();
    book[78 + 16..78 + 20].copy_from_slice(&second);
    book[78 + 8..78 + 12].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(pdb_text(&book).is_err());
}
