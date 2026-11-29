//! Natural ("human") ordering of file names, so that `page2.jpg` sorts before
//! `page10.jpg`. Comic archives rarely zero-pad their page numbers.
//!
//! The comparison works on bytes and never allocates.

use std::cmp::Ordering;

/// Compares two strings in natural order.
///
/// Runs of ASCII digits are compared by numeric value (leading zeros are
/// ignored, then the shorter run wins on a tie); everything else is compared
/// byte by byte, ASCII case-insensitively.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let (si, sj) = (i, j);
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let ord = cmp_digits(&a[si..i], &b[sj..j]);
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let ord = a[i].to_ascii_lowercase().cmp(&b[j].to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j)).then_with(|| a.cmp(b))
}

fn cmp_digits(x: &[u8], y: &[u8]) -> Ordering {
    let tx = trim_zeros(x);
    let ty = trim_zeros(y);
    tx.len()
        .cmp(&ty.len())
        .then_with(|| tx.cmp(ty))
        .then_with(|| x.len().cmp(&y.len()))
}

fn trim_zeros(d: &[u8]) -> &[u8] {
    let n = d.iter().take_while(|&&c| c == b'0').count();
    &d[n..]
}

/// Sorts a slice of names in natural order (stable, in place).
pub fn sort_natural<S: AsRef<str>>(names: &mut [S]) {
    names.sort_by(|a, b| natural_cmp(a.as_ref(), b.as_ref()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_by_value() {
        let mut v = ["p10.jpg", "p2.jpg", "p1.jpg", "P3.jpg"];
        sort_natural(&mut v);
        assert_eq!(v, ["p1.jpg", "p2.jpg", "P3.jpg", "p10.jpg"]);
    }

    #[test]
    fn leading_zeros() {
        assert_eq!(natural_cmp("001", "1"), Ordering::Greater);
        assert_eq!(natural_cmp("002", "10"), Ordering::Less);
    }

    #[test]
    fn prefix_and_paths() {
        assert_eq!(natural_cmp("vol1/p9", "vol1/p10"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("x", "x"), Ordering::Equal);
    }

    #[test]
    fn non_ascii() {
        assert_eq!(natural_cmp("第2話", "第10話"), Ordering::Less);
    }

    #[test]
    fn huge_numbers_do_not_overflow() {
        assert_eq!(
            natural_cmp("99999999999999999999999", "100000000000000000000000"),
            Ordering::Less
        );
    }
}
