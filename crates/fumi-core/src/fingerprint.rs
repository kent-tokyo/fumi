//! A fast, stable content fingerprint for identifying books.
//!
//! Used as the key for saved reading positions and bookmarks: the same file
//! gives the same fingerprint on every device and every run, so a position
//! saved for one copy applies to another copy of the same file. It is not a
//! cryptographic hash.

const K0: u64 = 0xa076_1d64_78bd_642f;
const K1: u64 = 0xe703_7ed1_a0b4_28db;

#[inline]
fn mix(a: u64, b: u64) -> u64 {
    let r = u128::from(a) * u128::from(b);
    (r as u64) ^ ((r >> 64) as u64)
}

/// A 64-bit fingerprint of `data`. Processes 32 bytes per step in four
/// independent lanes, so hashing a whole book costs a few milliseconds.
pub fn fingerprint(data: &[u8]) -> u64 {
    let mut lanes = [K0, K1, K0 ^ K1, K0.rotate_left(32)];
    let (blocks, rest) = data.as_chunks::<32>();
    for block in blocks {
        let (words, _) = block.as_chunks::<8>();
        for (lane, w) in lanes.iter_mut().zip(words) {
            *lane = mix(*lane ^ u64::from_le_bytes(*w), K1);
        }
    }
    let mut h = mix(lanes[0] ^ lanes[2], lanes[1] ^ lanes[3] ^ K0);
    let (words, tail) = rest.as_chunks::<8>();
    for w in words {
        h = mix(h ^ u64::from_le_bytes(*w), K1);
    }
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    h = mix(h ^ u64::from_le_bytes(last), K0 ^ tail.len() as u64);
    mix(h ^ data.len() as u64, K1)
}

/// [`fingerprint`] as 16 lowercase hex digits.
pub fn fingerprint_hex(data: &[u8]) -> String {
    format!("{:016x}", fingerprint(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_sensitive() {
        let a: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut b = a.clone();
        b[999] ^= 1;
        assert_ne!(fingerprint(&a), fingerprint(&b));
        b[999] ^= 1;
        b[3] ^= 0x80;
        assert_ne!(fingerprint(&a), fingerprint(&b));
        assert_ne!(fingerprint(b"ab"), fingerprint(b"ab\0"));
        assert_ne!(fingerprint(&[0; 32]), fingerprint(&[0; 64]));
        assert_eq!(fingerprint_hex(b"x").len(), 16);
    }

    #[test]
    fn pins() {
        // Saved positions are keyed by these values: they must never change.
        assert_eq!(fingerprint_hex(b""), "85f658536f1909b6");
        assert_eq!(
            fingerprint_hex(b"fumi reader fingerprint test vector, longer than 32 bytes!"),
            "132d9e48cee7ad25"
        );
    }
}
