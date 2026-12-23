//! Text record decompression: PalmDOC (LZ77) and HUFF/CDIC, and the
//! trailing entries appended to each record.

use crate::{Error, MAX_TEXT};

/// Bytes at the end of a text record that are not text (`extra_flags` from
/// the MOBI header).
pub(crate) fn trailing_size(data: &[u8], extra_flags: u16) -> usize {
    let entry = |end: usize| {
        let (mut bitpos, mut result, mut size) = (0u32, 0usize, end);
        loop {
            if size == 0 {
                return result;
            }
            let v = data[size - 1];
            result |= usize::from(v & 0x7F) << bitpos;
            bitpos += 7;
            size -= 1;
            if v & 0x80 != 0 || bitpos >= 28 || size == 0 {
                return result;
            }
        }
    };
    let mut num = 0usize;
    let mut flags = extra_flags >> 1;
    while flags != 0 {
        if flags & 1 != 0 && num < data.len() {
            num += entry(data.len() - num);
        }
        flags >>= 1;
    }
    if extra_flags & 1 != 0 && num < data.len() {
        num += usize::from(data[data.len() - num - 1] & 3) + 1;
    }
    num.min(data.len())
}

/// PalmDOC LZ77 decompression.
pub(crate) fn palmdoc(data: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < data.len() {
        let c = data[i];
        i += 1;
        match c {
            1..=8 => {
                let end = (i + usize::from(c)).min(data.len());
                out.extend_from_slice(&data[i..end]);
                i = end;
            }
            0x80..=0xBF => {
                let Some(&next) = data.get(i) else { break };
                i += 1;
                let pair = (u16::from(c) << 8) | u16::from(next);
                let dist = usize::from((pair >> 3) & 0x7FF);
                let len = usize::from(pair & 7) + 3;
                if dist == 0 || dist > out.len() {
                    continue;
                }
                let start = out.len() - dist;
                for k in 0..len {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            0xC0..=0xFF => {
                out.push(b' ');
                out.push(c ^ 0x80);
            }
            _ => out.push(c),
        }
    }
}

/// HUFF/CDIC decompression (Mobipocket's Huffman dictionary coding).
pub(crate) struct Huff {
    dict1: Vec<(u32, bool, u64)>,
    mincode: [u64; 33],
    maxcode: [u64; 33],
    dictionary: Vec<Option<(Vec<u8>, bool)>>,
    /// Bytes of dictionary entries expanded so far.
    expanded: usize,
}

/// The most one dictionary phrase, and all of them together, may expand to.
const MAX_PHRASE: usize = 64 << 10;
const MAX_EXPANDED: usize = 64 << 20;

fn be32(d: &[u8], at: usize) -> Result<u32, Error> {
    d.get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(Error::Malformed("truncated HUFF record"))
}

impl Huff {
    pub(crate) fn new(huff: &[u8], cdics: &[&[u8]]) -> Result<Huff, Error> {
        if !huff.starts_with(b"HUFF\0\0\0\x18") {
            return Err(Error::Malformed("bad HUFF record"));
        }
        let off1 = be32(huff, 8)? as usize;
        let off2 = be32(huff, 12)? as usize;
        let mut dict1 = Vec::with_capacity(256);
        for i in 0..256 {
            let v = be32(huff, off1 + 4 * i)?;
            let codelen = v & 0x1F;
            let term = v & 0x80 != 0;
            let maxcode = u64::from(v >> 8);
            if codelen == 0 {
                return Err(Error::Malformed("bad HUFF code length"));
            }
            let maxcode = ((maxcode + 1) << (32 - codelen)) - 1;
            dict1.push((codelen, term, maxcode));
        }
        let mut mincode = [0u64; 33];
        let mut maxcode = [0u64; 33];
        maxcode[0] = (1u64 << 32) - 1;
        for codelen in 1..33usize {
            let lo = u64::from(be32(huff, off2 + 8 * (codelen - 1))?);
            let hi = u64::from(be32(huff, off2 + 8 * (codelen - 1) + 4)?);
            mincode[codelen] = lo << (32 - codelen);
            maxcode[codelen] = ((hi + 1) << (32 - codelen)).wrapping_sub(1);
        }
        let mut dictionary = Vec::new();
        for cdic in cdics {
            if !cdic.starts_with(b"CDIC\0\0\0\x10") {
                return Err(Error::Malformed("bad CDIC record"));
            }
            let phrases = be32(cdic, 8)? as usize;
            let bits = be32(cdic, 12)?;
            let n = (1usize << bits.min(31)).min(phrases.saturating_sub(dictionary.len()));
            for i in 0..n {
                let off = usize::from(u16::from_be_bytes([
                    *cdic.get(16 + 2 * i).ok_or(Error::Malformed("CDIC"))?,
                    *cdic.get(17 + 2 * i).ok_or(Error::Malformed("CDIC"))?,
                ]));
                let blen = u16::from_be_bytes([
                    *cdic.get(16 + off).ok_or(Error::Malformed("CDIC"))?,
                    *cdic.get(17 + off).ok_or(Error::Malformed("CDIC"))?,
                ]);
                let len = usize::from(blen & 0x7FFF);
                let slice = cdic
                    .get(18 + off..18 + off + len)
                    .ok_or(Error::Malformed("CDIC"))?;
                dictionary.push(Some((slice.to_vec(), blen & 0x8000 != 0)));
            }
        }
        Ok(Huff {
            dict1,
            mincode,
            maxcode,
            dictionary,
            expanded: 0,
        })
    }

    pub(crate) fn unpack(
        &mut self,
        data: &[u8],
        out: &mut Vec<u8>,
        depth: u32,
    ) -> Result<(), Error> {
        if depth > 32 {
            return Err(Error::Malformed("HUFF recursion"));
        }
        let mut padded = data.to_vec();
        padded.extend_from_slice(&[0; 8]);
        let q = |pos: usize| {
            let b = &padded[pos..pos + 8];
            u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        };
        let mut bitsleft = data.len() as i64 * 8;
        let mut pos = 0usize;
        let mut x = q(pos);
        let mut n: i32 = 32;
        loop {
            if n <= 0 {
                pos += 4;
                if pos + 8 > padded.len() {
                    break;
                }
                x = q(pos);
                n += 32;
            }
            let code = (x >> n) & 0xFFFF_FFFF;
            let (mut codelen, term, mut maxcode) = self.dict1[(code >> 24) as usize];
            if !term {
                while codelen < 32 && code < self.mincode[codelen as usize] {
                    codelen += 1;
                }
                maxcode = self.maxcode[codelen as usize];
            }
            n -= codelen as i32;
            bitsleft -= i64::from(codelen);
            if bitsleft < 0 {
                break;
            }
            let r = (maxcode.wrapping_sub(code) >> (32 - codelen)) as usize;
            let Some(entry) = self.dictionary.get_mut(r) else {
                return Err(Error::Malformed("HUFF code out of range"));
            };
            let Some((slice, done)) = entry.take() else {
                return Err(Error::Malformed("HUFF loop"));
            };
            let slice = if done {
                slice
            } else {
                let mut inner = Vec::new();
                self.unpack(&slice, &mut inner, depth + 1)?;
                self.expanded += inner.len();
                if self.expanded > MAX_EXPANDED {
                    return Err(Error::Malformed("HUFF dictionary is too large"));
                }
                inner
            };
            out.extend_from_slice(&slice);
            self.dictionary[r] = Some((slice, true));
            let max = if depth == 0 { MAX_TEXT } else { MAX_PHRASE };
            if out.len() > max {
                return Err(Error::Malformed("the text is too large"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palmdoc_decodes() {
        let mut out = Vec::new();
        // "abc", a back-reference (distance 3, length 3), " x" as one byte, a literal run.
        palmdoc(
            &[b'a', b'b', b'c', 0x80, 0x18, 0xF8, 2, 0xFF, b'!'],
            &mut out,
        );
        assert_eq!(out, b"abcabc x\xFF!");
    }

    #[test]
    fn trailing_entries() {
        // One trailing entry of size 3 (backward varint 0x83), then a
        // multibyte byte saying 1 extra byte.
        let rec = [b'h', b'i', 0xE2, 0x00, 0x00, 0x83];
        assert_eq!(trailing_size(&rec, 0b10), 3);
        let rec = [b'h', b'i', 0x00, 0x00, 0x00, 0x83];
        assert_eq!(trailing_size(&rec, 0b11), 3 + 1);
        assert_eq!(trailing_size(b"plain", 0), 0);
    }
}
