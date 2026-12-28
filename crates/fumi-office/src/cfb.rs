//! A minimal reader for Compound File Binary (OLE2) containers, the wrapper
//! of Word 97-2003 (`.doc`) and Hangul (`.hwp`) documents.

/// The eight bytes every compound file starts with.
pub(crate) const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

const END_OF_CHAIN: u32 = 0xFFFF_FFFE;
const NONE: u32 = 0xFFFF_FFFF;
/// The most bytes one stream may hold.
const MAX_STREAM: usize = 256 << 20;

struct Entry {
    name: String,
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
}

pub(crate) struct Cfb<'a> {
    data: &'a [u8],
    sector: usize,
    mini_sector: usize,
    cutoff: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini_stream: Vec<u8>,
    entries: Vec<Entry>,
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    d.get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl<'a> Cfb<'a> {
    pub fn open(data: &'a [u8]) -> Option<Self> {
        if data.get(..8)? != MAGIC {
            return None;
        }
        let shift = u16_at(data, 30);
        if !(shift == 9 || shift == 12) {
            return None;
        }
        let sector = 1usize << shift;
        let mut cfb = Self {
            data,
            sector,
            mini_sector: 1 << u16_at(data, 32).min(12),
            cutoff: u64::from(u32_at(data, 56)),
            fat: Vec::new(),
            mini_fat: Vec::new(),
            mini_stream: Vec::new(),
            entries: Vec::new(),
        };
        // The FAT's own sectors are listed in the header (109 of them) and
        // then in a chain of DIFAT sectors.
        let count = u32_at(data, 44) as usize;
        let limit = data.len() / sector + 1;
        if count > limit {
            return None;
        }
        let mut list: Vec<u32> = (0..109).map(|i| u32_at(data, 76 + 4 * i)).collect();
        let mut difat = u32_at(data, 68);
        let mut steps = 0;
        while difat != END_OF_CHAIN && difat != NONE && steps <= limit {
            let s = cfb.sector_data(difat)?;
            let per = sector / 4 - 1;
            list.extend((0..per).map(|i| u32_at(s, 4 * i)));
            difat = u32_at(s, 4 * per);
            steps += 1;
        }
        for &id in list.iter().take(count) {
            let s = cfb.sector_data(id)?;
            cfb.fat.extend((0..sector / 4).map(|i| u32_at(s, 4 * i)));
        }
        let directory = cfb.chain(u32_at(data, 48), MAX_STREAM)?;
        cfb.entries = directory
            .as_chunks::<128>()
            .0
            .iter()
            .map(|e| {
                let len = usize::from(u16_at(e, 64)).min(64).saturating_sub(2) / 2;
                let name: Vec<u16> = (0..len).map(|i| u16_at(e, 2 * i)).collect();
                Entry {
                    name: String::from_utf16_lossy(&name),
                    kind: e[66],
                    left: u32_at(e, 68),
                    right: u32_at(e, 72),
                    child: u32_at(e, 76),
                    start: u32_at(e, 116),
                    size: u64::from(u32_at(e, 120)),
                }
            })
            .collect();
        let mini_fat = cfb.chain(u32_at(data, 60), MAX_STREAM).unwrap_or_default();
        cfb.mini_fat = (0..mini_fat.len() / 4)
            .map(|i| u32_at(&mini_fat, 4 * i))
            .collect();
        let root = cfb.entries.first()?;
        let (start, size) = (root.start, usize::try_from(root.size).ok()?);
        cfb.mini_stream = cfb.chain(start, size).unwrap_or_default();
        Some(cfb)
    }

    fn sector_data(&self, id: u32) -> Option<&'a [u8]> {
        let start = (id as usize + 1).checked_mul(self.sector)?;
        // The last sector of a file may be short.
        let data = self.data;
        data.get(start..(start + self.sector).min(data.len()))
    }

    /// The bytes of the sector chain from `start`, at most `limit` of them.
    fn chain(&self, start: u32, limit: usize) -> Option<Vec<u8>> {
        let limit = limit.min(MAX_STREAM).min(self.data.len());
        let mut out = Vec::new();
        let mut id = start;
        while id != END_OF_CHAIN && id != NONE && out.len() < limit {
            out.extend_from_slice(self.sector_data(id)?);
            id = *self.fat.get(id as usize)?;
        }
        out.truncate(limit);
        Some(out)
    }

    fn mini_chain(&self, start: u32, size: usize) -> Option<Vec<u8>> {
        let size = size.min(self.mini_stream.len());
        let mut out = Vec::with_capacity(size);
        let mut id = start;
        while id != END_OF_CHAIN && id != NONE && out.len() < size {
            let at = (id as usize).checked_mul(self.mini_sector)?;
            out.extend_from_slice(
                self.mini_stream
                    .get(at..(at + self.mini_sector).min(self.mini_stream.len()))?,
            );
            id = *self.mini_fat.get(id as usize)?;
        }
        out.truncate(size);
        Some(out)
    }

    /// The entries directly inside the storage at `index`.
    fn children(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![self.entries.get(index).map_or(NONE, |e| e.child)];
        while let Some(id) = stack.pop() {
            let Some(e) = self.entries.get(id as usize) else {
                continue;
            };
            // A damaged tree may loop.
            if out.len() > self.entries.len() {
                break;
            }
            out.push(id as usize);
            stack.push(e.left);
            stack.push(e.right);
        }
        out
    }

    fn find(&self, path: &str) -> Option<&Entry> {
        let mut at = 0;
        for part in path.split('/') {
            at = self
                .children(at)
                .into_iter()
                .find(|&i| self.entries[i].name.eq_ignore_ascii_case(part))?;
        }
        self.entries.get(at)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.find(path).is_some()
    }

    /// The bytes of the stream `path` (storages separated by `/`).
    pub fn stream(&self, path: &str) -> Option<Vec<u8>> {
        let e = self.find(path)?;
        if e.kind != 2 {
            return None;
        }
        let size = usize::try_from(e.size).ok()?.min(MAX_STREAM);
        if e.size < self.cutoff {
            self.mini_chain(e.start, size)
        } else {
            self.chain(e.start, size)
        }
    }
}

/// The title and author from a `\u{5}SummaryInformation` property set.
/// Strings in code pages other than UTF-8 and UTF-16 are decoded by
/// `decode(label, bytes)`.
pub(crate) fn summary(data: &[u8], decode: &dyn Fn(&str, &[u8]) -> String) -> (String, String) {
    let section = u32_at(data, 44) as usize;
    let Some(set) = data.get(section..) else {
        return Default::default();
    };
    let count = (u32_at(set, 4) as usize).min(64);
    let props: Vec<(u32, usize)> = (0..count)
        .map(|i| (u32_at(set, 8 + 8 * i), u32_at(set, 12 + 8 * i) as usize))
        .collect();
    let codepage = props
        .iter()
        .find(|p| p.0 == 1)
        .map_or(1252, |p| u16_at(set, p.1 + 4));
    let string = |id: u32| -> String {
        let Some(&(_, at)) = props.iter().find(|p| p.0 == id) else {
            return String::new();
        };
        let kind = u32_at(set, at);
        let len = u32_at(set, at + 4) as usize;
        let text = match kind {
            // VT_LPSTR
            30 => set.get(at + 8..at + 8 + len.min(4096)).map(|b| {
                if codepage == 1200 {
                    utf16(b)
                } else {
                    let label = match codepage {
                        65001 => "utf-8",
                        932 => "shift_jis",
                        936 => "gbk",
                        949 => "euc-kr",
                        950 => "big5",
                        874 => "windows-874",
                        1250 => "windows-1250",
                        1251 => "windows-1251",
                        _ => "windows-1252",
                    };
                    decode(label, b)
                }
            }),
            // VT_LPWSTR
            31 => set.get(at + 8..at + 8 + len.min(2048) * 2).map(utf16),
            _ => None,
        };
        text.map(|t| t.trim_end_matches('\0').trim().to_owned())
            .unwrap_or_default()
    };
    (string(2), string(4))
}

/// Decodes UTF-16LE bytes.
pub(crate) fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .collect();
    String::from_utf16_lossy(&units)
}
