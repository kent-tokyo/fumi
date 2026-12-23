//! INDX records (the skeleton, fragment and NCX tables) with their TAGX
//! tag layout and CNCX string records.

use crate::Error;

/// One index entry: its name and its tags' values.
#[derive(Debug, Default, Clone)]
pub(crate) struct Entry {
    pub name: Vec<u8>,
    pub tags: Vec<(u8, Vec<u64>)>,
}

impl Entry {
    pub fn tag(&self, tag: u8) -> Option<&[u64]> {
        self.tags
            .iter()
            .find(|(t, _)| *t == tag)
            .map(|(_, v)| v.as_slice())
    }

    pub fn first(&self, tag: u8) -> Option<u64> {
        self.tag(tag).and_then(|v| v.first().copied())
    }
}

pub(crate) fn be32(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn be16(d: &[u8], at: usize) -> usize {
    d.get(at..at + 2)
        .map_or(0, |b| usize::from(u16::from_be_bytes([b[0], b[1]])))
}

/// A forward variable-width integer (the last byte has its high bit set).
pub(crate) fn decint(d: &[u8]) -> (u64, usize) {
    let mut val = 0u64;
    for (i, &b) in d.iter().take(4).enumerate() {
        val = (val << 7) | u64::from(b & 0x7F);
        if b & 0x80 != 0 {
            return (val, i + 1);
        }
    }
    (val, d.len().min(4))
}

/// Reads the index whose header is record `at` of `records`. Returns the
/// entries and the CNCX records that follow.
pub(crate) fn read<'a>(
    records: &[&'a [u8]],
    at: usize,
) -> Result<(Vec<Entry>, Vec<&'a [u8]>), Error> {
    let head = *records
        .get(at)
        .ok_or(Error::Malformed("index out of range"))?;
    if !head.starts_with(b"INDX") {
        return Err(Error::Malformed("bad INDX record"));
    }
    let header_len = be32(head, 4) as usize;
    let count = be32(head, 24) as usize;
    let ncncx = be32(head, 52) as usize;
    let tagx = head.get(header_len..).unwrap_or(&[]);
    if !tagx.starts_with(b"TAGX") {
        return Err(Error::Malformed("missing TAGX"));
    }
    let tagx_len = be32(tagx, 4) as usize;
    let control_bytes = be32(tagx, 8) as usize;
    let tags: Vec<[u8; 4]> = tagx
        .get(12..tagx_len.min(tagx.len()))
        .unwrap_or(&[])
        .as_chunks::<4>()
        .0
        .to_vec();
    let cncx: Vec<&[u8]> = (0..ncncx.min(records.len()))
        .filter_map(|i| records.get((at + 1 + i).saturating_add(count)).copied())
        .collect();

    let mut entries = Vec::new();
    for rec in records.iter().skip(at + 1).take(count) {
        if !rec.starts_with(b"INDX") {
            continue;
        }
        let idxt = be32(rec, 20) as usize;
        let n = (be32(rec, 24) as usize).min(rec.len() / 2);
        let mut starts: Vec<usize> = (0..n).map(|j| be16(rec, idxt + 4 + 2 * j)).collect();
        starts.push(idxt);
        for w in starts.windows(2) {
            let Some(raw) = rec.get(w[0]..w[1]) else {
                continue;
            };
            let Some((&len, rest)) = raw.split_first() else {
                continue;
            };
            let len = usize::from(len).min(rest.len());
            let name = rest[..len].to_vec();
            let rest = &rest[len..];
            entries.push(Entry {
                name,
                tags: tag_map(control_bytes, &tags, rest),
            });
        }
    }
    Ok((entries, cncx))
}

fn tag_map(control_bytes: usize, tags: &[[u8; 4]], data: &[u8]) -> Vec<(u8, Vec<u64>)> {
    let ctrl = &data[..control_bytes.min(data.len())];
    let mut pos = ctrl.len();
    let mut ci = 0usize;
    // (tag, value count, byte count, values per entry)
    let mut parsed: Vec<(u8, Option<u64>, Option<u64>, u8)> = Vec::new();
    for &[tag, per_entry, mask, end] in tags {
        if end == 1 {
            ci += 1;
            continue;
        }
        let Some(&c) = ctrl.get(ci) else { break };
        let mut value = c & mask;
        if value == 0 {
            continue;
        }
        if value == mask {
            if mask.count_ones() > 1 {
                let (v, used) = decint(data.get(pos..).unwrap_or(&[]));
                pos += used;
                parsed.push((tag, None, Some(v), per_entry));
            } else {
                parsed.push((tag, Some(1), None, per_entry));
            }
        } else {
            let mut m = mask;
            while m & 1 == 0 {
                m >>= 1;
                value >>= 1;
            }
            parsed.push((tag, Some(u64::from(value)), None, per_entry));
        }
    }
    let mut out = Vec::new();
    for (tag, count, bytes, per_entry) in parsed {
        let mut values = Vec::new();
        match (count, bytes) {
            (Some(n), _) => {
                for _ in 0..n * u64::from(per_entry) {
                    let (v, used) = decint(data.get(pos..).unwrap_or(&[]));
                    if used == 0 {
                        break;
                    }
                    pos += used;
                    values.push(v);
                }
            }
            (None, Some(total)) => {
                let mut consumed = 0u64;
                while consumed < total {
                    let (v, used) = decint(data.get(pos..).unwrap_or(&[]));
                    if used == 0 {
                        break;
                    }
                    pos += used;
                    consumed += used as u64;
                    values.push(v);
                }
            }
            _ => {}
        }
        out.push((tag, values));
    }
    out
}

/// A string from the CNCX records at `offset`.
pub(crate) fn cncx_string(cncx: &[&[u8]], offset: u64) -> String {
    let Some(rec) = cncx.get((offset >> 16) as usize) else {
        return String::new();
    };
    let at = (offset & 0xFFFF) as usize;
    let Some(d) = rec.get(at..) else {
        return String::new();
    };
    let (len, used) = decint(d);
    let end = (used + len as usize).min(d.len());
    String::from_utf8_lossy(&d[used..end]).into_owned()
}
