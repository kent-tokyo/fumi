//! The members of a tar archive (`.cbt`): ustar, with GNU and PAX long
//! names.

/// Whether a file starts with a ustar or GNU tar header.
pub(crate) fn is_tar(data: &[u8]) -> bool {
    data.get(257..262) == Some(b"ustar")
}

/// A number field: octal digits, or base-256 with the top bit set.
fn number(field: &[u8]) -> Option<usize> {
    if field.first()? & 0x80 != 0 {
        return field[1..].iter().try_fold(0usize, |n, &b| {
            n.checked_mul(256)?.checked_add(usize::from(b))
        });
    }
    let digits = std::str::from_utf8(field).ok()?;
    let digits = digits.trim_matches(['\0', ' ']);
    if digits.is_empty() {
        Some(0)
    } else {
        usize::from_str_radix(digits, 8).ok()
    }
}

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
}

/// Each regular file `(name, contents)`; stops at the first damaged header.
pub(crate) fn members(data: &[u8]) -> impl Iterator<Item = (String, &[u8])> {
    let mut at = 0;
    let mut long_name: Option<String> = None;
    std::iter::from_fn(move || {
        loop {
            let header = data.get(at..at + 512)?;
            if header[0] == 0 {
                return None;
            }
            let size = number(&header[124..136])?;
            let body = data.get(at + 512..(at + 512).checked_add(size)?)?;
            at += 512 + size.checked_next_multiple_of(512)?;
            match header[156] {
                b'L' => long_name = Some(text(body)),
                b'x' => {
                    // PAX records: "length key=value\n".
                    let records = String::from_utf8_lossy(body);
                    long_name = records
                        .lines()
                        .find_map(|l| Some(l.split_once(' ')?.1.strip_prefix("path=")?.to_owned()));
                }
                b'0' | 0 => {
                    let name = long_name.take().unwrap_or_else(|| {
                        let (prefix, name) = (text(&header[345..500]), text(&header[..100]));
                        if prefix.is_empty() {
                            name
                        } else {
                            format!("{prefix}/{name}")
                        }
                    });
                    return Some((name, body));
                }
                _ => long_name = None,
            }
        }
    })
}
