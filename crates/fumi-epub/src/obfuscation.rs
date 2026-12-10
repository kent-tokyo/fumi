//! Font obfuscation (OCF): `META-INF/encryption.xml` lists fonts whose first
//! bytes are XORed with a key derived from the package's unique identifier.
//!
//! Two algorithms are in use:
//! - IDPF (`http://www.idpf.org/2008/embedding`): the key is the SHA-1 of the
//!   unique identifier with white space removed; the first 1040 bytes are
//!   XORed with it.
//! - Adobe (`http://ns.adobe.com/pdf/enc#RC`): the key is the 16 bytes of the
//!   UUID in the identifier; the first 1024 bytes are XORed with it.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::resolve;
use crate::xml::{attr, local};

const IDPF: &str = "http://www.idpf.org/2008/embedding";
const ADOBE: &str = "http://ns.adobe.com/pdf/enc#RC";

/// How an obfuscated resource was obfuscated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// IDPF font obfuscation.
    Idpf,
    /// Adobe font obfuscation.
    Adobe,
}

/// Resources listed in `encryption.xml` with a font obfuscation algorithm:
/// `(full path, algorithm)`. Other encryption (DRM) is left alone.
pub(crate) fn parse(xml: &str) -> Vec<(String, Algorithm)> {
    let mut r = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut method: Option<Algorithm> = None;
    let mut uri: Option<String> = None;
    loop {
        match r.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => match local(e.name().into_inner()) {
                b"EncryptedData" => {
                    method = None;
                    uri = None;
                }
                b"EncryptionMethod" => {
                    method = match attr(&e, "Algorithm").as_deref().map(str::trim) {
                        Some(IDPF) => Some(Algorithm::Idpf),
                        Some(ADOBE) => Some(Algorithm::Adobe),
                        _ => None,
                    };
                }
                b"CipherReference" => uri = attr(&e, "URI"),
                _ => {}
            },
            Ok(Event::End(e)) if local(e.name().into_inner()) == b"EncryptedData" => {
                if let (Some(m), Some(u)) = (method.take(), uri.take()) {
                    out.push((resolve("", &u), m));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// The key for `algorithm` from the package's unique identifier.
pub(crate) fn key(algorithm: Algorithm, identifier: &str) -> Vec<u8> {
    match algorithm {
        Algorithm::Idpf => {
            let id: String = identifier
                .chars()
                .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
                .collect();
            sha1(id.as_bytes()).to_vec()
        }
        Algorithm::Adobe => {
            let hex: Vec<u8> = identifier
                .trim()
                .trim_start_matches("urn:uuid:")
                .bytes()
                .filter(u8::is_ascii_hexdigit)
                .collect();
            hex.as_chunks::<2>()
                .0
                .iter()
                .take(16)
                .map(|&[hi, lo]| (nibble(hi) << 4) | nibble(lo))
                .collect()
        }
    }
}

fn nibble(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => c - b'A' + 10,
    }
}

/// Undoes the obfuscation in place.
pub(crate) fn deobfuscate(data: &mut [u8], algorithm: Algorithm, key: &[u8]) {
    if key.is_empty() {
        return;
    }
    let n = match algorithm {
        Algorithm::Idpf => 1040,
        Algorithm::Adobe => 1024,
    };
    for (b, k) in data.iter_mut().take(n).zip(key.iter().cycle()) {
        *b ^= k;
    }
}

/// SHA-1 (FIPS 180-4). Small and used once per book, for the IDPF key.
pub(crate) fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    let mut w = [0u32; 80];
    for block in msg.as_chunks::<64>().0 {
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_vectors() {
        let hex = |d: [u8; 20]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            hex(sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(sha1(&[b'a'; 1000])),
            "291e9a6c66994949b57ba5e650361e98fc36b1ba"
        );
    }

    #[test]
    fn parses_encryption_xml() {
        let xml = r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
<enc:CipherData><enc:CipherReference URI="OEBPS/fonts/a%20b.otf"/></enc:CipherData></enc:EncryptedData>
<enc:EncryptedData><enc:EncryptionMethod Algorithm="http://ns.adobe.com/pdf/enc#RC"/>
<enc:CipherData><enc:CipherReference URI="OEBPS/fonts/c.ttf"/></enc:CipherData></enc:EncryptedData>
<enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
<enc:CipherData><enc:CipherReference URI="OEBPS/text/drm.xhtml"/></enc:CipherData></enc:EncryptedData>
</encryption>"#;
        assert_eq!(
            parse(xml),
            [
                ("OEBPS/fonts/a b.otf".to_owned(), Algorithm::Idpf),
                ("OEBPS/fonts/c.ttf".to_owned(), Algorithm::Adobe)
            ]
        );
    }

    #[test]
    fn keys() {
        assert_eq!(key(Algorithm::Idpf, " urn:uuid:x \n"), sha1(b"urn:uuid:x"));
        assert_eq!(
            key(
                Algorithm::Adobe,
                "urn:uuid:01234567-89ab-cdef-0123-456789ABCDEF"
            ),
            [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef
            ]
        );
    }

    #[test]
    fn round_trip() {
        let font: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
        let k = key(Algorithm::Idpf, "id");
        let mut x = font.clone();
        deobfuscate(&mut x, Algorithm::Idpf, &k);
        assert_ne!(x[..1040], font[..1040]);
        assert_eq!(x[1040..], font[1040..]);
        deobfuscate(&mut x, Algorithm::Idpf, &k);
        assert_eq!(x, font);
    }
}
